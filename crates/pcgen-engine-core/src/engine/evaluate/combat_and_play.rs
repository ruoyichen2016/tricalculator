//! Stages 7-13: HP, saves, BAB, skills, afflictions, attack/insight bonuses, casting/psionics,
//! progression/pools, and spell catalog/prohibitions.

use super::super::stats::{normalized_name, save_ability_modifier};
use super::super::Engine;
use super::core_stats::{CoreStatsContext, PreparedEvaluation};
use super::typed_bonuses::{
    attack_bonus_targets, save_bonus_components, skill_bonus_components,
    stacked_components_with_amplifiers, EvaluatedBonuses,
};
use crate::bonuses::{stacked_components, BonusPolicy};
use crate::derived::DiagnosticSink;
use crate::draft::{CharacterDraft, ClassLevelSummary};
use crate::effects::EffectState;
use crate::snapshot::{AbilityPoolUsage, ClassInteraction, SnapshotDomain, SpellEffectApplication};
use pcgen_core::{DomainSpell, GestaltPlan, ProhibitedSpell, SaveKind};
use std::collections::BTreeMap;

pub(super) struct CastingPsionicsOutcome {
    pub(super) caster_levels: BTreeMap<String, i32>,
    pub(super) spell_dcs: BTreeMap<String, i32>,
    pub(super) spell_slots: BTreeMap<String, u32>,
    pub(super) known_limits: BTreeMap<String, u32>,
    pub(super) prepared_spells: BTreeMap<String, u32>,
    pub(super) power_points: BTreeMap<String, i32>,
    pub(super) manifester_levels: BTreeMap<String, i32>,
    pub(super) powers_known: BTreeMap<String, Vec<String>>,
    pub(super) powers_unavailable: BTreeMap<String, Vec<String>>,
}

pub(super) struct ProgressionAndPoolsOutcome {
    pub(super) skill_points: i32,
    pub(super) feat_slots: u32,
    pub(super) class_interactions: Vec<ClassInteraction>,
    pub(super) prohibited_costs: BTreeMap<String, i32>,
    pub(super) ability_lists: BTreeMap<String, Vec<String>>,
    pub(super) ability_pools: BTreeMap<String, i32>,
    pub(super) ability_pool_usage: BTreeMap<String, AbilityPoolUsage>,
    pub(super) repeatable_abilities: Vec<String>,
    pub(super) languages: Vec<String>,
    pub(super) class_choices: BTreeMap<String, String>,
}

pub(super) struct ProgressionAndPoolsInput<'a> {
    pub(super) draft: &'a CharacterDraft,
    pub(super) effect_state: &'a EffectState,
    pub(super) class_levels: &'a [ClassLevelSummary],
    pub(super) gestalt: Option<&'a GestaltPlan>,
    pub(super) stat_mods: &'a BTreeMap<String, i32>,
    pub(super) total_level: u32,
}

pub(super) struct SpellAccessInput<'a> {
    pub(super) draft: &'a CharacterDraft,
    pub(super) effect_state: &'a EffectState,
    pub(super) domain_spells: &'a BTreeMap<String, Vec<DomainSpell>>,
    pub(super) prepared_spells: &'a BTreeMap<String, u32>,
    pub(super) spell_bonuses: &'a [SpellEffectApplication],
    pub(super) caster_levels: &'a BTreeMap<String, i32>,
}

pub(super) struct SpellAccessOutcome {
    pub(super) spell_effects: Vec<String>,
    pub(super) applied_spell_effects: BTreeMap<String, Vec<SpellEffectApplication>>,
    pub(super) prohibited_spells: Vec<ProhibitedSpell>,
    pub(super) spell_access: BTreeMap<String, Vec<crate::magic::AccessibleSpell>>,
}

impl Engine {
    /// Stage 7a: Compute total hit points including racial HD, Gestalt/per-level rolls,
    /// template `HitDieTransform` overrides, and negative-level HP loss.
    pub(super) fn compute_hit_points(
        &self,
        draft: &CharacterDraft,
        prepared: &PreparedEvaluation,
        core: &CoreStatsContext,
        gestalt: Option<&GestaltPlan>,
        negative_levels: i32,
    ) -> i32 {
        let effect_state = &prepared.effect_state;
        let class_levels = &prepared.class_levels;
        let total_level = core.total_level;
        let hp_con_mod = core.hp_con_mod;
        // Hit points are resolved per class level so PCGen's per-level
        // minimum of 1 HP is preserved.  Classes with zero HD/zero rolls stay
        // at 0, matching PCGen test/monster class records.
        let has_monster_class = class_levels
            .iter()
            .any(|entry| self.class(&entry.class_id).is_some_and(|c| c.is_monster));
        let racial_hp = if has_monster_class {
            0
        } else if let Some(body) = effect_state
            .creature_body
            .as_ref()
            .filter(|b| b.racial_hd > 0)
        {
            let hd = body.effective_racial_hit_die().unwrap_or(8) as i32;
            body.racial_hd as i32 * ((hd / 2 + 1) + hp_con_mod).max(1)
        } else if let Some(race) = self.race(&draft.race_id).filter(|r| r.racial_hd > 0) {
            let hd = race.racial_hit_die.unwrap_or(8) as i32;
            race.racial_hd as i32 * ((hd / 2 + 1) + hp_con_mod).max(1)
        } else {
            0
        };
        let hit_points = if let Some(plan) = gestalt {
            (plan
                .frames
                .iter()
                .map(|frame| frame.hit_points)
                .sum::<i32>()
                + hp_con_mod * total_level as i32
                + racial_hp)
                .max(1)
        } else if class_levels.is_empty() {
            if racial_hp > 0 {
                racial_hp
            } else {
                1
            }
        } else {
            class_levels
                .iter()
                .map(|entry| self.hit_points_for_entry(draft, entry, hp_con_mod))
                .sum::<i32>()
                + racial_hp
        };
        hit_points - negative_levels * 5
    }

    /// Stage 7b: Compute base saves (Gestalt or standard progression) plus stacked typed bonuses.
    pub(super) fn compute_saves(
        &self,
        draft: &CharacterDraft,
        effect_state: &EffectState,
        gestalt: Option<&GestaltPlan>,
        stat_mods: &BTreeMap<String, i32>,
        bonuses: &EvaluatedBonuses<'_>,
        diagnostics: &mut DiagnosticSink,
    ) -> BTreeMap<String, i32> {
        let fort_ability = effect_state
            .creature_body
            .as_ref()
            .map(|body| body.effective_fort_ability())
            .unwrap_or(Some("CON"));
        let save_mod_for = |kind: SaveKind| -> i32 {
            if kind == SaveKind::Fortitude {
                fort_ability
                    .and_then(|stat| stat_mods.get(stat).copied())
                    .unwrap_or(0)
            } else {
                save_ability_modifier(stat_mods, kind)
            }
        };
        let mut saves = if let Some(plan) = gestalt {
            let mut saves = BTreeMap::new();
            for (kind, key) in [
                (SaveKind::Fortitude, "Fortitude"),
                (SaveKind::Reflex, "Reflex"),
                (SaveKind::Will, "Will"),
            ] {
                let total = plan
                    .frames
                    .iter()
                    .map(|frame| match kind {
                        SaveKind::Fortitude => frame.fortitude_increment,
                        SaveKind::Reflex => frame.reflex_increment,
                        SaveKind::Will => frame.will_increment,
                    })
                    .sum::<i32>()
                    + save_mod_for(kind);
                saves.insert(key.to_string(), total);
            }
            saves
        } else {
            let mut fort = save_mod_for(SaveKind::Fortitude);
            let mut reflex = save_mod_for(SaveKind::Reflex);
            let mut will = save_mod_for(SaveKind::Will);
            if let Some(base) = crate::derived::report_in(
                crate::bab::derive_base_saves(&self.pack, draft, &effect_state.variables),
                diagnostics,
                SnapshotDomain::Combat,
            ) {
                fort += base.get(&SaveKind::Fortitude).copied().unwrap_or_default();
                reflex += base.get(&SaveKind::Reflex).copied().unwrap_or_default();
                will += base.get(&SaveKind::Will).copied().unwrap_or_default();
            }
            let mut saves = BTreeMap::new();
            saves.insert("Fortitude".to_string(), fort);
            saves.insert("Reflex".to_string(), reflex);
            saves.insert("Will".to_string(), will);
            saves
        };
        for (save, total) in stacked_components_with_amplifiers(
            bonuses.typed,
            bonuses.amplifiers,
            "save",
            save_bonus_components,
        ) {
            *saves.entry(save).or_insert(0) += total;
        }
        saves
    }

    /// Stage 7c: Compute Base Attack Bonus.
    pub(super) fn compute_base_attack_bonus(
        &self,
        draft: &CharacterDraft,
        effect_state: &EffectState,
        diagnostics: &mut DiagnosticSink,
    ) -> i32 {
        crate::derived::report_in(
            crate::bab::compute_bab(
                &self.pack,
                draft,
                &effect_state.variables,
                &effect_state.external_modifiers,
            ),
            diagnostics,
            SnapshotDomain::Combat,
        )
        .unwrap_or_default()
    }

    /// Stage 8: Compute skills using post-spell ability modifiers, typed skill bonuses,
    /// untrained skill materialization, and Nature Sense.
    pub(super) fn compute_skills_with_bonuses(
        &self,
        draft: &CharacterDraft,
        effect_state: &EffectState,
        stats: &BTreeMap<String, i32>,
        armor_check_penalty: i32,
        bonuses: &EvaluatedBonuses<'_>,
        diagnostics: &mut DiagnosticSink,
    ) -> BTreeMap<String, i32> {
        // Recompute ability modifiers for skill math using post-spell stats:
        // `stat_mods` was computed before spell STAT bonuses were folded.
        let mut skill_stat_mods = diagnostics.record_for(SnapshotDomain::CoreStats, |diags| {
            self.ability_modifiers(stats, diags)
        });
        if let Some(body) = &effect_state.creature_body {
            for nonability in &body.nonabilities {
                skill_stat_mods.insert(nonability.clone(), 0);
            }
        }
        let concentration_override = effect_state
            .creature_body
            .as_ref()
            .and_then(|body| body.concentration_ability_override.as_deref());
        let mut skills = diagnostics.record_for(SnapshotDomain::Skills, |diags| {
            self.skills_with_concentration_override(
                draft,
                &skill_stat_mods,
                armor_check_penalty,
                concentration_override,
                diags,
            )
        });
        for (skill, total) in stacked_components_with_amplifiers(
            bonuses.typed,
            bonuses.amplifiers,
            "skill",
            skill_bonus_components,
        ) {
            // Apply typed skill bonuses.  Skills already tracked by the draft
            // are updated in place; untrained-but-usable skills that only
            // receive a typed bonus are materialized with their 0-rank base
            // (ability modifier + armor check), unless they are trained-only.
            if let Some(entry) = skills
                .iter_mut()
                .find(|(name, _)| name.eq_ignore_ascii_case(&skill))
            {
                *entry.1 += total;
                continue;
            }
            if let Some(base) =
                self.untrained_skill_base(&skill, &skill_stat_mods, armor_check_penalty)
            {
                skills.insert(skill.clone(), base + total);
            }
        }
        // Nature Sense is a native class rule; its legacy grant carries only
        // descriptive text. Keep ranks unchanged and preserve trained-only
        // skill availability when materializing zero-rank bonuses.
        if effect_state
            .active_abilities
            .iter()
            .any(|id| id == "druid_~_nature_sense")
        {
            for name in ["Knowledge (Nature)", "Survival"] {
                if let Some((_, value)) = skills
                    .iter_mut()
                    .find(|(key, _)| key.eq_ignore_ascii_case(name))
                {
                    *value += 2;
                } else if let Some(base) =
                    self.untrained_skill_base(name, &skill_stat_mods, armor_check_penalty)
                {
                    skills.insert(name.into(), base + 2);
                }
            }
        }
        skills
    }

    /// Stage 9: Apply negative levels, condition penalties, curses, painful strike,
    /// dazzled, and blinded penalties to saves and skills. Returns the shared
    /// `condition_penalty` (sickened + fear) for reuse by initiative.
    pub(super) fn apply_save_and_skill_afflictions(
        &self,
        draft: &CharacterDraft,
        negative_levels: i32,
        saves: &mut BTreeMap<String, i32>,
        skills: &mut BTreeMap<String, i32>,
    ) -> i32 {
        let condition_penalty = compute_condition_penalty(draft);
        for n in saves.values_mut() {
            *n -= negative_levels
                + condition_penalty
                + crate::play_queries::spellthief::cursed_blow_penalty(&draft.class_play, "self")
                + crate::play_queries::hexblade::curse_penalty(&draft.class_play, "self");
        }
        for n in skills.values_mut() {
            *n -= negative_levels
                + condition_penalty
                + crate::play_queries::spellthief::cursed_blow_penalty(&draft.class_play, "self")
                + crate::play_queries::hexblade::curse_penalty(&draft.class_play, "self")
                + crate::play_queries::painful_strike::penalty(&draft.class_play, "self");
        }
        if crate::play_queries::combat::condition(&draft.class_play, "self", "dazzled") {
            for (name, total) in skills.iter_mut() {
                let definition = self.pack.skills.values().find(|skill| {
                    skill.name.eq_ignore_ascii_case(name) || skill.id.eq_ignore_ascii_case(name)
                });
                if ["Spot", "Search"]
                    .iter()
                    .any(|skill| name.eq_ignore_ascii_case(skill))
                    || definition.is_some_and(|skill| {
                        ["Spot", "Search"]
                            .iter()
                            .any(|name| skill.name.eq_ignore_ascii_case(name))
                    })
                {
                    *total -= 1;
                }
            }
        }
        if crate::play_queries::combat::blinded(&draft.class_play, "self") {
            for (name, total) in skills.iter_mut() {
                let definition = self.pack.skills.values().find(|skill| {
                    skill.name.eq_ignore_ascii_case(name) || skill.id.eq_ignore_ascii_case(name)
                });
                if name.eq_ignore_ascii_case("Search")
                    || definition.is_some_and(|skill| {
                        skill.name.eq_ignore_ascii_case("Search")
                            || skill.key_stat.as_deref().is_some_and(|stat| {
                                stat.eq_ignore_ascii_case("STR") || stat.eq_ignore_ascii_case("DEX")
                            })
                    })
                {
                    *total -= 4;
                }
            }
        }
        condition_penalty
    }

    /// Stage 11: Evaluate arcane/divine spellcasting and psionics, applying necromancy
    /// negative-level slot/CL/ML losses and psionic power drain blocks.
    pub(super) fn evaluate_casting_and_psionics(
        &self,
        draft: &CharacterDraft,
        class_levels: &[ClassLevelSummary],
        stat_mods: &BTreeMap<String, i32>,
        negative_levels: i32,
        diagnostics: &mut DiagnosticSink,
    ) -> CastingPsionicsOutcome {
        let (mut caster_levels, spell_dcs, mut spell_slots, known_limits, prepared_spells) =
            diagnostics.record_for(SnapshotDomain::Spellcasting, |diags| {
                self.spellcasting(draft, class_levels, stat_mods, diags)
            });
        for loss in draft
            .class_play
            .divine
            .necromancy
            .negative_levels
            .iter()
            .filter(|n| n.target == "self")
        {
            if let Some(key) = &loss.lost_slot {
                if let Some(cap) = spell_slots.get_mut(key) {
                    *cap = cap.saturating_sub(1);
                }
            }
        }
        for loss in draft
            .class_play
            .divine
            .necromancy
            .timed_negative_levels
            .iter()
            .filter(|loss| {
                loss.target == "self"
                    && loss.slot_loss_after_refresh
                    && loss.expires > draft.class_play.scene.encounter.seconds
            })
        {
            if let Some(key) = &loss.lost_slot {
                if let Some(capacity) = spell_slots.get_mut(key) {
                    *capacity = capacity.saturating_sub(1);
                }
            }
        }
        for n in caster_levels.values_mut() {
            *n = (*n - negative_levels).max(0);
        }
        let (power_points, mut manifester_levels, powers_known) =
            self.psionics(draft, class_levels, stat_mods);
        for level in manifester_levels.values_mut() {
            *level = (*level - negative_levels).max(0);
        }
        let powers_unavailable = self.compute_powers_unavailable(draft, &powers_known);
        CastingPsionicsOutcome {
            caster_levels,
            spell_dcs,
            spell_slots,
            known_limits,
            prepared_spells,
            power_points,
            manifester_levels,
            powers_known,
            powers_unavailable,
        }
    }

    fn compute_powers_unavailable(
        &self,
        draft: &CharacterDraft,
        powers_known: &BTreeMap<String, Vec<String>>,
    ) -> BTreeMap<String, Vec<String>> {
        let mut powers_unavailable = BTreeMap::new();
        if let Some(known) = powers_known.get("Lurk") {
            let blocked = known
                .iter()
                .filter(|power| {
                    crate::play_queries::psionic_drain::blocked(&draft.class_play, "self", power)
                })
                .cloned()
                .collect::<Vec<_>>();
            if !blocked.is_empty() {
                powers_unavailable.insert("Lurk".into(), blocked);
            }
        }
        if let Some(known) = powers_known.get("Ardent") {
            let blocked = known
                .iter()
                .filter(|name| {
                    draft.ardent_powers.values().any(|record| {
                        &record.power_name == *name
                            && crate::play_queries::psionic_drain::blocked(
                                &draft.class_play,
                                "self",
                                &record.power,
                            )
                    })
                })
                .cloned()
                .collect::<Vec<_>>();
            if !blocked.is_empty() {
                powers_unavailable.insert("Ardent".into(), blocked);
            }
        }
        if let Some(known) = powers_known.get("Divine Mind") {
            let blocked = known
                .iter()
                .filter(|name| {
                    draft.divine_mind_powers.values().any(|record| {
                        self.find_psionic_power(&record.power)
                            .is_some_and(|(_, pname)| &pname == *name)
                            && crate::play_queries::psionic_drain::blocked(
                                &draft.class_play,
                                "self",
                                &record.power,
                            )
                    })
                })
                .cloned()
                .collect::<Vec<_>>();
            if !blocked.is_empty() {
                powers_unavailable.insert("Divine Mind".into(), blocked);
            }
        }
        powers_unavailable
    }

    /// Stage 12: Evaluate skill points, feat slots, class interactions, ability pools
    /// (including overspend and non-MULT diagnostics), and languages.
    pub(super) fn evaluate_progression_and_pools(
        &self,
        input: ProgressionAndPoolsInput<'_>,
        diagnostics: &mut DiagnosticSink,
    ) -> ProgressionAndPoolsOutcome {
        let ProgressionAndPoolsInput {
            draft,
            effect_state,
            class_levels,
            gestalt,
            stat_mods,
            total_level,
        } = input;
        let pack_index = self.effect_index();
        let skill_points = if let Some(plan) = gestalt {
            plan.frames
                .iter()
                .map(|frame| frame.skill_points as i32)
                .sum()
        } else {
            self.total_skill_points(draft, class_levels, stat_mods)
        };
        let feat_slots = self.feat_slots(draft, total_level, class_levels);
        let class_interactions = class_levels
            .iter()
            .filter_map(|entry| {
                let progression = self.progression(&entry.class_id)?;
                if progression.excluded_class.is_none() && progression.exchange_level.is_none() {
                    return None;
                }
                Some(ClassInteraction {
                    class_id: entry.class_id.clone(),
                    excluded_class: progression.excluded_class.clone(),
                    exchange_level: progression.exchange_level.clone(),
                })
            })
            .collect();
        let prohibited_costs: BTreeMap<String, i32> = pack_index.prohibited_costs.clone();
        let ability_lists: BTreeMap<String, Vec<String>> = pack_index.ability_lists.clone();
        let ability_pools = diagnostics.record_for(SnapshotDomain::General, |diags| {
            crate::pools::ability_pools(
                &self.pack,
                pack_index,
                effect_state,
                draft,
                feat_slots,
                diags,
            )
        });
        let ability_pool_usage =
            crate::pools::ability_pool_usage(&self.pack, draft, &ability_pools);
        for (category_id, usage) in &ability_pool_usage {
            if usage.spent > usage.pool {
                diagnostics.push(
                    SnapshotDomain::General,
                    format!(
                        "ability pool `{}` overspent: spent {} of {}",
                        category_id, usage.spent, usage.pool
                    ),
                );
            }
            for (ability, count) in &usage.selection_counts {
                if *count > 1 {
                    let multi = self
                        .pack
                        .abilities
                        .get(&normalized_name(ability))
                        .and_then(|definition| definition.multi)
                        .unwrap_or(false);
                    let native_repeatable = category_id == "rogue_special_ability"
                        && matches!(
                            normalized_name(ability).as_str(),
                            "rogue_special_ability_~_skill_mastery" | "skill_mastery"
                        );
                    if !multi && !native_repeatable {
                        diagnostics.push(
                            SnapshotDomain::General,
                            format!("ability `{ability}` selected {count} times without MULT"),
                        );
                    }
                }
            }
        }
        let repeatable_abilities: Vec<String> = pack_index.repeatable_abilities.clone();
        let mut languages: Vec<String> = effect_state.languages.iter().cloned().collect();
        languages.sort();
        languages.dedup();
        let class_choices: BTreeMap<String, String> = pack_index.class_choices.clone();
        ProgressionAndPoolsOutcome {
            skill_points,
            feat_slots,
            class_interactions,
            prohibited_costs,
            ability_lists,
            ability_pools,
            ability_pool_usage,
            repeatable_abilities,
            languages,
            class_choices,
        }
    }

    /// Stage 13: Collect spell effect summaries, prohibited schools (including native
    /// specialist/Focused Studies checks), and per-track spell access catalogs.
    pub(super) fn collect_spell_effects_and_access(
        &self,
        input: SpellAccessInput<'_>,
        diagnostics: &mut DiagnosticSink,
    ) -> SpellAccessOutcome {
        let SpellAccessInput {
            draft,
            effect_state,
            domain_spells,
            prepared_spells,
            spell_bonuses,
            caster_levels,
        } = input;
        let mut spell_effects = Vec::new();
        for (domain, spells) in domain_spells {
            for spell in spells {
                spell_effects.push(format!(
                    "domain:{}:level {}:{}",
                    domain, spell.level, spell.name
                ));
            }
        }
        for (spell, count) in prepared_spells {
            spell_effects.push(format!("prepared:{}:x{}", spell, count));
        }
        spell_effects.sort();
        spell_effects.dedup();
        let applied_spell_effects: BTreeMap<String, Vec<SpellEffectApplication>> = spell_bonuses
            .iter()
            .fold(BTreeMap::new(), |mut acc, bonus| {
                acc.entry(format!("{}:{}", bonus.target, bonus.spell))
                    .or_default()
                    .push(bonus.clone());
                acc
            });
        let mut prohibited_spells = self.prohibited_spells(draft, effect_state);
        match crate::magic::native_prohibited_schools(&self.pack, draft) {
            Ok(schools) => {
                for school in schools {
                    if prohibited_spells.iter().any(|p| {
                        matches!(
                            &p.target,
                            pcgen_core::ProhibitionTarget::School(s)
                                if s.eq_ignore_ascii_case(&school)
                        )
                    }) {
                        diagnostics.push(
                            SnapshotDomain::Spellcasting,
                            format!("Focused Studies must add a new prohibited school: {school}"),
                        );
                    } else {
                        prohibited_spells.push(ProhibitedSpell {
                            target: pcgen_core::ProhibitionTarget::School(school),
                            condition: None,
                        });
                    }
                }
            }
            Err(error) => diagnostics.push(SnapshotDomain::Spellcasting, error.to_string()),
        }
        let mut spell_access = BTreeMap::new();
        for track in caster_levels
            .keys()
            .filter(|id| self.class_magic(id).is_some())
        {
            if track.eq_ignore_ascii_case("Cleric")
                && !crate::play_queries::cleric_faith::active(draft)
            {
                continue;
            }
            match self.spell_catalog_checked(draft, track) {
                Ok(catalog) => {
                    spell_access.insert(track.clone(), catalog);
                }
                Err(error) => diagnostics.push(
                    SnapshotDomain::Spellcasting,
                    format!("{track} spell access: {error}"),
                ),
            }
        }
        SpellAccessOutcome {
            spell_effects,
            applied_spell_effects,
            prohibited_spells,
            spell_access,
        }
    }
}

pub(super) fn compute_condition_penalty(draft: &CharacterDraft) -> i32 {
    let sickened = if crate::play_queries::combat::condition(&draft.class_play, "self", "sickened")
    {
        2
    } else {
        0
    };
    let fear = if ["shaken", "frightened", "panicked"]
        .iter()
        .any(|name| crate::play_queries::combat::condition(&draft.class_play, "self", name))
    {
        2
    } else {
        0
    };
    sickened + fear
}

/// Stage 10: Stack attack bonuses and competing positive Insight bonuses, then fold
/// Knight Fighting Challenge morale bonuses and negative-level attack penalties.
pub(super) fn compute_attack_and_insight_bonuses(
    draft: &CharacterDraft,
    bonuses: &EvaluatedBonuses<'_>,
    negative_levels: i32,
) -> (BTreeMap<String, i32>, BTreeMap<String, i32>) {
    let mut attack_bonuses = stacked_components_with_amplifiers(
        bonuses.typed,
        bonuses.amplifiers,
        "attack",
        attack_bonus_targets,
    );
    let competing_insight = bonuses
        .typed
        .iter()
        .filter(|bonus| {
            let kind = bonus
                .bonus_type
                .as_deref()
                .unwrap_or("")
                .to_ascii_lowercase();
            bonus.value > 0
                && kind
                    .trim_end_matches(".replace")
                    .trim_end_matches(".stack")
                    .trim()
                    == "insight"
                && matches!(
                    BonusPolicy::of(bonus.stack_key.as_deref(), &kind),
                    BonusPolicy::Standard | BonusPolicy::Replace
                )
        })
        .cloned()
        .collect::<Vec<_>>();
    let mut insight_bonuses = stacked_components(&competing_insight, attack_bonus_targets);
    insight_bonuses.extend(
        stacked_components(&competing_insight, save_bonus_components)
            .into_iter()
            .map(|(key, value)| (format!("SAVE.{key}"), value)),
    );
    insight_bonuses.extend(
        stacked_components(&competing_insight, skill_bonus_components)
            .into_iter()
            .map(|(key, value)| (format!("SKILL.{key}"), value)),
    );
    insight_bonuses.extend(stacked_components(&competing_insight, |bonus| {
        if ["INIT", "INITIATIVE", "COMBAT.INITIATIVE"]
            .contains(&bonus.target.to_ascii_uppercase().as_str())
        {
            vec!["INITIATIVE".into()]
        } else {
            vec![]
        }
    }));
    if let Some(c) = draft
        .class_play
        .combat
        .tactics
        .fighting
        .as_ref()
        .filter(|c| {
            crate::play_queries::knight_defense::lawful(draft)
                && c.expires > draft.class_play.scene.encounter.seconds
        })
    {
        attack_bonuses.insert(format!("TARGET.{}.TOHIT.MORALE", c.target), c.bonus);
        attack_bonuses.insert(format!("TARGET.{}.DAMAGE.MORALE", c.target), c.bonus);
    }
    if negative_levels > 0 {
        *attack_bonuses.entry("ALL".into()).or_default() -= negative_levels;
    }
    (attack_bonuses, insight_bonuses)
}
