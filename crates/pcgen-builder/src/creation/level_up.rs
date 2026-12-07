//! Character level-up application and multi-lane advancement validation.

use super::ancestry::{
    resolve_acquired_templates, resolve_and_validate_arts, validate_draft_creature_body,
};
use super::archetypes::{
    collect_draft_archetypes_by_class, slugify_segment, validate_archetype_stack,
    validate_draft_archetypes,
};
use super::fcb::{validate_and_merge_fcb_choices, FcbValidationContext};
use super::{
    average_hit_die_for_variants, canonical_ability_category, canonical_class, canonical_skill,
    canonical_spell, canonical_template, resolve_substitution_level, resolve_variant,
    spell_display_name, spell_level_for_class, CreateSpell, LevelUpLane, LevelUpRequest,
};
use crate::BuilderError;
use pcgen_core::coords::SlotPath;
use pcgen_core::decisions::{DecisionBinding, DecisionRecord};
use pcgen_core::{AdvancementFrame, AdvancementLane, CompiledRulePack, LaneId};
use pcgen_engine_core::{CharacterDraft, DraftSpell};
use std::collections::BTreeMap;

/// Apply one character level to `draft`.
///
/// `advancement` overrides the per-level lane choices when non-empty (used for
/// application and preview); otherwise the request's single-class fields and
/// `lanes` are used. Failed commands leave the original draft unchanged.
pub fn apply_level_up(
    pack: &CompiledRulePack,
    draft: &mut CharacterDraft,
    request: &LevelUpRequest,
    advancement: Option<AdvancementFrame>,
) -> Result<(), BuilderError> {
    let mut next = draft.clone();
    apply_level_up_inner(pack, &mut next, request, advancement)?;
    *draft = next;
    Ok(())
}

/// Apply one level to an existing draft in place.
pub fn level_up_draft(
    pack: &CompiledRulePack,
    draft: &mut CharacterDraft,
    request: &LevelUpRequest,
) -> Result<(), BuilderError> {
    apply_level_up(pack, draft, request, None)
}

fn apply_level_up_inner(
    pack: &CompiledRulePack,
    draft: &mut CharacterDraft,
    request: &LevelUpRequest,
    advancement: Option<AdvancementFrame>,
) -> Result<(), BuilderError> {
    if draft.total_level() >= 20 {
        return Err(BuilderError::InvalidLevel(draft.total_level() + 1));
    }
    let frame = build_level_up_frame(pack, draft, request, advancement)?;
    for lane in &frame.lanes {
        if let Some(subclass) = &lane.subclass {
            draft
                .class_subclasses
                .insert(lane.class_id.clone(), subclass.clone());
        }
    }
    draft.advancement.push(frame);

    // Skills, abilities and spells are shared across all lanes; attribute them
    // to the primary class for spell-list validation.
    let primary_class_id = canonical_class(pack, &request.class_id)
        .or_else(|| {
            request
                .lanes
                .iter()
                .find_map(|lane| canonical_class(pack, &lane.class_id))
        })
        .ok_or_else(|| BuilderError::UnknownClass(request.class_id.clone()))?;

    apply_level_up_skills(pack, draft, &request.skills)?;
    apply_level_up_abilities(pack, draft, &request.abilities)?;
    apply_level_up_spells(pack, draft, &request.spells, &primary_class_id)?;
    apply_level_up_templates(pack, draft, &request.templates, request.replace_templates)?;
    apply_level_up_ancestry(pack, draft, request)?;

    if !request.additional_archetypes.is_empty() {
        let mut combined = collect_draft_archetypes_by_class(
            draft,
            Some(&primary_class_id),
            &request.additional_archetypes,
        )
        .into_iter()
        .find(|(class_key, _)| class_key.eq_ignore_ascii_case(&primary_class_id))
        .map(|(_, arches)| arches)
        .unwrap_or_default();
        if combined.is_empty() {
            combined = request.additional_archetypes.clone();
        }
        let preview = validate_archetype_stack(pack, &primary_class_id, &combined)?;
        record_multi_archetype_decision(draft, &primary_class_id, &preview);
    }
    validate_draft_archetypes(pack, draft)?;

    if !request.fcb_choices.is_empty() {
        let new_level = draft.total_level();
        let fcb_ctx = FcbValidationContext {
            pack,
            active_lens_id: draft.active_lens_id.as_ref(),
            race_id: &draft.race_id,
            abilities: &draft.abilities,
            advancement: &draft.advancement,
        };
        draft.fcb_choices = validate_and_merge_fcb_choices(
            &fcb_ctx,
            &draft.fcb_choices,
            &request.fcb_choices,
            new_level,
        )?;
    }

    draft.required_extensions = crate::extension_quarantine::compute_minimal_extension_pins(
        draft,
        &pack.mounted_extensions,
    );
    Ok(())
}

fn record_multi_archetype_decision(
    draft: &mut CharacterDraft,
    class_id: &str,
    preview: &super::archetypes::ArchetypeStackPreview,
) {
    if preview.archetypes.len() < 2 {
        return;
    }
    let slot_path = SlotPath::new(format!("features.{}.archetypes", slugify_segment(class_id)));
    let chain: Vec<String> = preview.archetypes.iter().map(|e| e.id.clone()).collect();
    if let Some(existing) = draft
        .decisions
        .iter_mut()
        .find(|rec| rec.slot_path == slot_path)
    {
        existing.binding = DecisionBinding::BoundChain(chain);
        existing.owner_class_id = Some(class_id.to_string());
    } else {
        let mut rec =
            DecisionRecord::permanent(slot_path, draft.total_level().max(1), String::new())
                .with_owner_class(class_id.to_string());
        rec.binding = DecisionBinding::BoundChain(chain);
        draft.decisions.push(rec);
    }
}

fn build_level_up_frame(
    pack: &CompiledRulePack,
    draft: &mut CharacterDraft,
    request: &LevelUpRequest,
    advancement: Option<AdvancementFrame>,
) -> Result<AdvancementFrame, BuilderError> {
    let frame_level = draft.total_level() + 1;
    if let Some(mut frame) = advancement {
        if frame.character_level != frame_level || frame.lanes.is_empty() {
            return Err(BuilderError::InvalidLevel(frame.character_level));
        }
        for lane in &mut frame.lanes {
            lane.class_id = canonical_class(pack, &lane.class_id)
                .ok_or_else(|| BuilderError::UnknownClass(lane.class_id.clone()))?;
            if lane.class_level != draft.level_in_class(&lane.class_id) + 1 {
                return Err(BuilderError::InvalidLevel(lane.class_level));
            }
        }
        return Ok(frame);
    }

    let mut frame_lanes = Vec::new();
    for (index, lane) in collect_level_up_lanes(request).iter().enumerate() {
        let (class_id, next_level, gained) = bump_class_level(pack, draft, lane)?;
        let lane_id = if index == 0 {
            LaneId::primary()
        } else {
            LaneId::new(format!("lane-{}", index + 1))
        };
        frame_lanes.push(build_advancement_lane(
            pack, lane, lane_id, &class_id, next_level, gained,
        )?);
    }
    Ok(AdvancementFrame::new(frame_level, frame_lanes))
}

/// Resolve the ordered list of lanes to advance for a level-up request.
///
/// `request.class_id` is always the primary lane; any extra `lanes` are
/// appended for parallel progression. Every level is recorded as a frame.
fn collect_level_up_lanes(request: &LevelUpRequest) -> Vec<LevelUpLane> {
    let mut lanes = Vec::new();
    if !request.class_id.trim().is_empty() || request.lanes.is_empty() {
        lanes.push(LevelUpLane {
            class_id: request.class_id.clone(),
            hp_gained: request.hp_gained,
            archetype: request.archetype.clone(),
            substitution_level: request.substitution_level.clone(),
            subclass: request.subclass.clone(),
        });
    }
    for lane in &request.lanes {
        lanes.push(lane.clone());
    }
    lanes
}

/// Advance one lane's class-level totals, returning the canonical class id,
/// resulting class level, and HP gained.
fn bump_class_level(
    pack: &CompiledRulePack,
    draft: &mut CharacterDraft,
    lane: &LevelUpLane,
) -> Result<(String, u32, i32), BuilderError> {
    let class_id = canonical_class(pack, &lane.class_id)
        .ok_or_else(|| BuilderError::UnknownClass(lane.class_id.clone()))?;
    let gained = lane.hp_gained.unwrap_or_else(|| {
        average_hit_die_for_variants(
            pack,
            &class_id,
            lane.archetype.as_deref(),
            lane.substitution_level.as_deref(),
        )
    });

    let next_level = draft.level_in_class(&class_id) + 1;
    if pack
        .classes
        .get(&class_id)
        .is_some_and(|class| class.max_level > 0 && next_level > class.max_level)
    {
        return Err(BuilderError::InvalidLevel(next_level));
    }

    if let Some(archetype) = &lane.archetype {
        let variant = resolve_variant(pack, archetype)?;
        if let Some(applies_to) = &variant.applies_to {
            if !applies_to.eq_ignore_ascii_case(&class_id) {
                return Err(BuilderError::UnknownVariant(archetype.clone()));
            }
        }
    }
    Ok((class_id, next_level, gained))
}

/// Build the `AdvancementLane` for one level-up lane, including any variants.
fn build_advancement_lane(
    pack: &CompiledRulePack,
    lane: &LevelUpLane,
    lane_id: LaneId,
    class_id: &str,
    class_level: u32,
    gained: i32,
) -> Result<AdvancementLane, BuilderError> {
    let mut advancement_lane =
        AdvancementLane::new(lane_id, class_id.to_string(), class_level, gained, 0);
    if let Some(archetype) = &lane.archetype {
        advancement_lane = advancement_lane.with_archetype(archetype.clone());
    }
    if let Some(substitution) = &lane.substitution_level {
        let variant_id = resolve_substitution_level(pack, class_id, class_level, substitution)?;
        advancement_lane = advancement_lane.with_substitution_level(variant_id);
    }
    if let Some(subclass) = &lane.subclass {
        advancement_lane = advancement_lane.with_subclass(subclass.clone());
    }
    Ok(advancement_lane)
}

fn apply_level_up_skills(
    pack: &CompiledRulePack,
    draft: &mut CharacterDraft,
    skills: &BTreeMap<String, f64>,
) -> Result<(), BuilderError> {
    for (name, ranks) in skills {
        if *ranks < 0.0 {
            return Err(BuilderError::InvalidSkillRank(name.clone()));
        }
        let key =
            canonical_skill(pack, name).ok_or_else(|| BuilderError::UnknownSkill(name.clone()))?;
        *draft.skills.entry(key).or_insert(0.0) += *ranks;
    }
    Ok(())
}

fn apply_level_up_abilities(
    pack: &CompiledRulePack,
    draft: &mut CharacterDraft,
    abilities: &[(String, String)],
) -> Result<(), BuilderError> {
    for (category, key) in abilities {
        if category.trim().is_empty() || key.trim().is_empty() {
            return Err(BuilderError::InvalidAbility(key.clone()));
        }
        let category =
            canonical_ability_category(pack, category).unwrap_or_else(|| category.clone());
        draft.abilities.push((category, key.clone()));
    }
    Ok(())
}

fn apply_level_up_spells(
    pack: &CompiledRulePack,
    draft: &mut CharacterDraft,
    spells: &[CreateSpell],
    primary_class_id: &str,
) -> Result<(), BuilderError> {
    for spell in spells {
        let name = canonical_spell(pack, &spell.name)
            .ok_or_else(|| BuilderError::UnknownSpell(spell.name.clone()))?;
        let class_level =
            spell_level_for_class(pack, &name, primary_class_id).ok_or_else(|| {
                BuilderError::SpellNotOnClassList(name.clone(), primary_class_id.to_string())
            })?;
        let level = if spell.level > 0 {
            spell.level
        } else {
            class_level
        };
        draft.spells.push(DraftSpell {
            name: spell_display_name(pack, &name),
            level,
            class_id: Some(primary_class_id.to_string()),
            times_memorized: spell.times_memorized,
            book: spell.book.clone(),
        });
    }
    Ok(())
}

fn apply_level_up_templates(
    pack: &CompiledRulePack,
    draft: &mut CharacterDraft,
    templates: &[String],
    replace_templates: bool,
) -> Result<(), BuilderError> {
    let mut resolved_templates = Vec::new();
    for template in templates {
        let template_id = canonical_template(pack, template)
            .ok_or_else(|| BuilderError::UnknownTemplate(template.clone()))?;
        if !resolved_templates
            .iter()
            .any(|existing: &String| existing.eq_ignore_ascii_case(&template_id))
        {
            resolved_templates.push(template_id);
        }
    }
    if replace_templates {
        draft.templates = resolved_templates;
    } else {
        for template_id in resolved_templates {
            if !draft
                .templates
                .iter()
                .any(|existing| existing.eq_ignore_ascii_case(&template_id))
            {
                draft.templates.push(template_id);
            }
        }
    }
    Ok(())
}

fn apply_level_up_ancestry(
    pack: &CompiledRulePack,
    draft: &mut CharacterDraft,
    request: &LevelUpRequest,
) -> Result<(), BuilderError> {
    if !request.racial_trait_patches.is_empty() {
        let mut combined = draft.racial_trait_patches.clone();
        combined.extend(request.racial_trait_patches.iter().cloned());
        draft.racial_trait_patches = resolve_and_validate_arts(pack, &draft.race_id, &combined)?;
    }
    if !request.acquired_templates.is_empty() {
        let resolved =
            resolve_acquired_templates(pack, &request.acquired_templates, draft.total_level())?;
        for step in resolved {
            if !draft.acquired_templates.iter().any(|existing| {
                existing.template_id.eq_ignore_ascii_case(&step.template_id)
                    && existing.acquired_at_level == step.acquired_at_level
            }) {
                draft.acquired_templates.push(step);
            }
        }
        draft.acquired_templates.sort_by(|left, right| {
            left.acquired_at_level
                .cmp(&right.acquired_at_level)
                .then_with(|| left.template_id.cmp(&right.template_id))
        });
    }
    if !draft.racial_trait_patches.is_empty()
        || !draft.acquired_templates.is_empty()
        || !request.templates.is_empty()
        || request.replace_templates
    {
        validate_draft_creature_body(pack, draft)?;
    }
    Ok(())
}
