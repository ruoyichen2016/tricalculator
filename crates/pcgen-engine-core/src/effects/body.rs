//! Unified `CreatureBody` resolution adapter for `pcgen-engine-core`.
//!
//! Bridges `CompiledRulePack` + `CharacterDraft` (race, inherent templates,
//! `draft.templates`, chronological `draft.acquired_templates`, `draft.racial_trait_patches`,
//! runtime Dread Necromancer lich overlay, and active `RuleLens`) into
//! [`pcgen_core::creature_body::resolve_creature_body`].

use super::state::normalized;
use crate::draft::CharacterDraft;
use crate::error::{EngineError, EngineResult};
use pcgen_core::creature_body::{
    partition_ordered_templates, resolve_creature_body, resolve_race_art_patches,
    runtime_dread_lich_overlay, CreatureBody,
};
use pcgen_core::domain::{RaceDefinition, TemplateDefinition};
pub use pcgen_core::monster_progression::apply_monster_advancement;
use pcgen_core::monster_progression::MonsterAdvancement;
use pcgen_core::CompiledRulePack;
use std::collections::BTreeSet;

/// Outcome of resolving a draft's unified [`CreatureBody`].
pub(crate) struct DraftCreatureBodyResolution {
    pub(crate) body: Option<CreatureBody>,
    pub(crate) has_explicit_creature_type: bool,
    pub(crate) diagnostics: Vec<String>,
}

/// Look up a [`RaceDefinition`] in `pack` by exact key or case-insensitive ID/name.
pub(crate) fn find_race_definition<'a>(
    pack: &'a CompiledRulePack,
    race_id: &str,
) -> Option<&'a RaceDefinition> {
    pack.races.get(race_id).or_else(|| {
        let wanted = normalized(race_id);
        pack.races.values().find(|race| {
            race.id.eq_ignore_ascii_case(race_id)
                || race.name.eq_ignore_ascii_case(race_id)
                || normalized(&race.id) == wanted
        })
    })
}

/// Look up a [`TemplateDefinition`] in `pack` by exact key or case-insensitive ID/name.
pub(crate) fn find_template_definition<'a>(
    pack: &'a CompiledRulePack,
    name: &str,
) -> Option<&'a TemplateDefinition> {
    let wanted = normalized(name);
    pack.templates.get(name).or_else(|| {
        pack.templates
            .iter()
            .find(|(key, tmpl)| {
                key.eq_ignore_ascii_case(name)
                    || tmpl.id.eq_ignore_ascii_case(name)
                    || tmpl.name.eq_ignore_ascii_case(name)
                    || normalized(key) == wanted
            })
            .map(|(_, tmpl)| tmpl)
    })
}

/// Collect all template identifiers referenced by `draft` (race inherent templates,
/// `draft.templates`, and chronologically sorted `draft.acquired_templates`),
/// preserving declaration order while deduplicating case-insensitively.
pub(crate) fn draft_all_template_names(
    pack: &CompiledRulePack,
    draft: &CharacterDraft,
) -> Vec<String> {
    let mut out = Vec::new();
    let mut seen = BTreeSet::new();
    let mut push = |name: &str| {
        let key = name.trim().to_ascii_lowercase();
        if !key.is_empty() && seen.insert(key) {
            out.push(name.trim().to_string());
        }
    };

    if let Some(race) = find_race_definition(pack, &draft.race_id) {
        for tmpl in &race.templates {
            push(tmpl);
        }
    }
    for tmpl in &draft.templates {
        push(tmpl);
    }
    let mut acquired_sorted = draft.acquired_templates.clone();
    acquired_sorted.sort_by_key(|step| step.acquired_at_level);
    for step in &acquired_sorted {
        push(&step.template_id);
    }
    out
}

/// Resolve the unified [`CreatureBody`] for `draft` under its effective [`pcgen_core::rule_lens::RuleLens`].
pub(crate) fn resolve_draft_creature_body(
    pack: &CompiledRulePack,
    draft: &CharacterDraft,
) -> DraftCreatureBodyResolution {
    let mut diagnostics = Vec::new();
    let race_opt = find_race_definition(pack, &draft.race_id);
    let fallback_race = build_fallback_race(&draft.race_id);
    let race = race_opt.unwrap_or(&fallback_race);
    let lens = crate::engine::effective_rule_lens_for_pack(pack, draft);

    let mut ordered_templates: Vec<(&TemplateDefinition, Option<u32>)> = Vec::new();
    if let Some(pack_race) = race_opt {
        for name in &pack_race.templates {
            if let Some(tmpl) = find_template_definition(pack, name) {
                ordered_templates.push((tmpl, None));
            }
        }
    }
    for name in &draft.templates {
        if let Some(tmpl) = find_template_definition(pack, name) {
            ordered_templates.push((tmpl, None));
        }
    }
    for step in &draft.acquired_templates {
        match find_template_definition(pack, &step.template_id) {
            Some(tmpl) => ordered_templates.push((tmpl, Some(step.acquired_at_level))),
            None => diagnostics.push(format!(
                "Unknown acquired template '{}' at level {}",
                step.template_id, step.acquired_at_level
            )),
        }
    }

    // Dread Necromancer 20 Lich Transformation live-play overlay flows through the
    // unified template pipeline rather than ad-hoc branches in seed/stats/traits.
    let dread_lich_overlay = draft
        .class_play
        .divine
        .necromancy
        .lich
        .then(runtime_dread_lich_overlay);
    let already_undead_by_template = ordered_templates.iter().any(|(tmpl, _)| {
        tmpl.effective_transform()
            .type_rewrite
            .as_deref()
            .is_some_and(|kind| kind.eq_ignore_ascii_case("Undead"))
    });
    if let Some(ref overlay) = dread_lich_overlay {
        if !already_undead_by_template {
            ordered_templates.push((overlay, Some(draft.total_level().max(1))));
        }
    }

    let has_explicit_creature_type = race_opt
        .and_then(|r| r.traits.race_type.as_deref())
        .is_some_and(|t| !t.trim().is_empty())
        || ordered_templates
            .iter()
            .any(|(tmpl, _)| tmpl.effective_transform().type_rewrite.is_some());

    let art_patches = match resolve_race_art_patches(race, &draft.racial_trait_patches) {
        Ok(patches) => patches,
        Err(err) => {
            diagnostics.push(err.to_string());
            Vec::new()
        }
    };

    let (inherited, acquired) = match partition_ordered_templates(&ordered_templates) {
        Ok(parts) => parts,
        Err(err) => {
            diagnostics.push(err.to_string());
            let fallback = resolve_creature_body(race, &[], &[], &[], &lens).ok();
            return DraftCreatureBodyResolution {
                body: fallback,
                has_explicit_creature_type,
                diagnostics,
            };
        }
    };

    match resolve_creature_body(race, &inherited, &acquired, &art_patches, &lens) {
        Ok(body) => DraftCreatureBodyResolution {
            body: Some(body),
            has_explicit_creature_type,
            diagnostics,
        },
        Err(err) => {
            diagnostics.push(err.to_string());
            let fallback = resolve_creature_body(race, &[], &[], &[], &lens).ok();
            DraftCreatureBodyResolution {
                body: fallback,
                has_explicit_creature_type,
                diagnostics,
            }
        }
    }
}

fn build_fallback_race(race_id: &str) -> RaceDefinition {
    let mut race = RaceDefinition::new(race_id, race_id);
    race.speed_feet = 0;
    race.size = "Medium".to_string();
    race
}

/// Resolve `draft`'s unified [`CreatureBody`] under its effective [`pcgen_core::rule_lens::RuleLens`]
/// and apply a [`MonsterAdvancement`] step (HD increase and optional size growth).
pub fn advance_draft_creature_body(
    pack: &CompiledRulePack,
    draft: &CharacterDraft,
    adv: &MonsterAdvancement,
) -> EngineResult<CreatureBody> {
    let lens = crate::engine::effective_rule_lens_for_pack(pack, draft);
    let resolved = resolve_draft_creature_body(pack, draft);
    let body = resolved.body.ok_or_else(|| {
        EngineError::missing_evidence(format!(
            "cannot resolve CreatureBody for race '{}'",
            draft.race_id
        ))
    })?;
    Ok(body.with_monster_advancement(adv, &lens)?)
}
