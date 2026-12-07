//! Early evaluation stages: effect pipeline, core stats, equipment defense, gestalt, and faith/spell buffs.

use super::super::equipment_and_skills::equipment_totals_with_topology;
use super::super::stats::{effective_class_levels, size_modifier_from_rank};
use super::super::validation::collect_divine_tracks;
use super::super::Engine;
use crate::derived::DiagnosticSink;
use crate::draft::{CharacterDraft, ClassLevelSummary};
use crate::effects::{apply_effects_with_index, EffectState, TypedBonus};
use crate::progression::ProgressSource;
use crate::snapshot::{DomainValidity, SnapshotDomain, SpellEffectApplication};
use pcgen_core::domain::EquipmentDefinition;
use pcgen_core::{
    evaluate_faith, plan_gestalt, DomainSpell, FaithDecision, FaithPolicy, GestaltPlan,
    GestaltPolicy,
};
use std::collections::BTreeMap;

pub(super) struct PreparedEvaluation {
    pub(super) effect_state: EffectState,
    pub(super) class_levels: Vec<ClassLevelSummary>,
}

pub(in crate::engine) struct CoreStatsContext {
    pub(in crate::engine) stats: BTreeMap<String, i32>,
    /// Pre-spell ability modifiers used for HP, saves, AC, casting, psionics,
    /// skill points, attack calculations, and turning.
    pub(in crate::engine) stat_mods: BTreeMap<String, i32>,
    pub(in crate::engine) size_rank: usize,
    pub(in crate::engine) size_modifier: i32,
    pub(in crate::engine) total_level: u32,
    pub(in crate::engine) hp_con_mod: i32,
    pub(in crate::engine) dex_mod: i32,
}

pub(in crate::engine) struct EquipmentDefenseContext {
    pub(in crate::engine) equipment: Vec<EquipmentDefinition>,
    pub(in crate::engine) armor_bonus: i32,
    pub(in crate::engine) shield_bonus: i32,
    pub(in crate::engine) armor_check_penalty: i32,
    pub(in crate::engine) dex_bonus: i32,
    pub(in crate::engine) spirit_form: bool,
    pub(in crate::engine) running_denies_dex: bool,
}

pub(super) struct FaithAndSpellsContext {
    pub(super) faith_decisions: Vec<FaithDecision>,
    pub(super) domain_spells: BTreeMap<String, Vec<DomainSpell>>,
    pub(super) spell_bonuses: Vec<SpellEffectApplication>,
    pub(super) all_spell_typed_bonuses: Vec<TypedBonus>,
}

impl Engine {
    /// Stage 1: Validate class choices/replacements/feats/spells and run the effect pipeline.
    pub(super) fn prepare_effect_state(
        &self,
        draft: &CharacterDraft,
        diagnostics: &mut DiagnosticSink,
    ) -> PreparedEvaluation {
        let pack_index = self.effect_index();
        diagnostics.extend(
            SnapshotDomain::General,
            crate::play_queries::class_features::validate_class_choices(
                &self.pack, pack_index, draft,
            ),
        );
        let effect_state = apply_effects_with_index(&self.pack, draft, pack_index);
        diagnostics.merge_effect_state(&effect_state);
        if let Err(error) = crate::play_queries::class_features::validate_replacements(
            &self.pack, pack_index, draft,
        ) {
            diagnostics.push(SnapshotDomain::General, error.to_string());
        }
        if let Err(error) = crate::play_queries::class_features::validate_sudden_feats(
            &self.pack, pack_index, draft,
        ) {
            diagnostics.push(SnapshotDomain::General, error.to_string());
        }
        for class in effective_class_levels(&self.pack, draft) {
            if let Err(error) = crate::play_queries::class_features::learned_spells(
                &self.pack,
                pack_index,
                draft,
                &class.class_id,
            ) {
                diagnostics.push(SnapshotDomain::Spellcasting, error.to_string());
            }
        }
        let class_levels = effective_class_levels(&self.pack, draft);
        PreparedEvaluation {
            effect_state,
            class_levels,
        }
    }

    /// Stage 2: Resolve base/racial/external/minimum/encounter ability scores, size,
    /// total level, pre-spell stat modifiers, and natural-form HP Constitution modifier.
    pub(super) fn resolve_core_stats(
        &self,
        draft: &CharacterDraft,
        effect_state: &EffectState,
        class_levels: &[ClassLevelSummary],
        diagnostics: &mut DiagnosticSink,
    ) -> CoreStatsContext {
        let mut stats = crate::play_queries::feature_resolution::encounter_base_stats(draft);
        if let Some(race) = self.race(&draft.race_id) {
            for (stat, adjustment) in &race.ability_adjustments {
                if crate::play_queries::druid_actions::replaces_physical(draft, stat) {
                    continue;
                }
                *stats.entry(stat.clone()).or_insert(10) += adjustment;
            }
        }
        // Template/class STAT modifiers are resolved through the effect
        // pipeline, then folded into the ability scores before derived values
        // (HP, saves, AC, skills) are computed.
        for (target, value) in &effect_state.external_modifiers {
            if let Some(stats_part) = target.strip_prefix("STAT.") {
                for stat in stats_part.split(',') {
                    let stat = stat.trim().to_ascii_uppercase();
                    if matches!(stat.as_str(), "STR" | "DEX" | "CON" | "INT" | "WIS" | "CHA") {
                        *stats.entry(stat).or_insert(10) += value;
                    }
                }
            }
        }
        self.apply_stat_minimums(&mut stats, draft, effect_state);
        for (key, n) in &mut stats {
            *n = crate::play_queries::combat::modified_score_for_character(draft, "self", key, *n);
        }
        let size_rank = crate::play_queries::druid_actions::active_shape(draft).map_or_else(
            || {
                effect_state
                    .creature_body
                    .as_ref()
                    .map(|body| body.size_rank)
                    .unwrap_or_else(|| self.size_rank(&draft.race_id))
            },
            |shape| match shape.form.size {
                pcgen_core::druid::ShapeSize::Tiny => 2,
                pcgen_core::druid::ShapeSize::Small => 3,
                pcgen_core::druid::ShapeSize::Medium => 4,
                pcgen_core::druid::ShapeSize::Large => 5,
                pcgen_core::druid::ShapeSize::Huge => 6,
            },
        );
        let size_modifier = size_modifier_from_rank(size_rank);
        let total_level = if draft.is_gestalt() {
            draft.total_level()
        } else {
            class_levels.iter().map(|entry| entry.level).sum()
        };
        let mut stat_mods = diagnostics.record_for(SnapshotDomain::CoreStats, |diags| {
            self.ability_modifiers(&stats, diags)
        });
        if let Some(body) = &effect_state.creature_body {
            for nonability in &body.nonabilities {
                stat_mods.insert(nonability.clone(), 0);
            }
        }
        let hp_con_mod = self.resolve_hp_ability_mod(draft, effect_state, &stat_mods, diagnostics);
        let dex_mod = stat_mods.get("DEX").copied().unwrap_or(0);
        CoreStatsContext {
            stats,
            stat_mods,
            size_rank,
            size_modifier,
            total_level,
            hp_con_mod,
            dex_mod,
        }
    }

    /// Resolve the per-HD bonus HP ability modifier through [`pcgen_core::CreatureBody`],
    /// honoring 3.5e vs PF1e Undead lens projection (`None` -> 0 vs `Some("CHA")`) and
    /// preserving natural-form Constitution during Druid Wild Shape / Alternate Form.
    fn resolve_hp_ability_mod(
        &self,
        draft: &CharacterDraft,
        effect_state: &EffectState,
        stat_mods: &BTreeMap<String, i32>,
        diagnostics: &mut DiagnosticSink,
    ) -> i32 {
        let hp_ability = effect_state
            .creature_body
            .as_ref()
            .map(|body| body.effective_hp_ability())
            .unwrap_or(Some("CON"));
        let Some(ability) = hp_ability else {
            return 0;
        };
        if !ability.eq_ignore_ascii_case("CON") {
            return stat_mods.get(ability).copied().unwrap_or(0);
        }
        let con_mod = stat_mods.get("CON").copied().unwrap_or(0);
        if !crate::play_queries::druid_actions::replaces_physical(draft, "CON") {
            return con_mod;
        }
        let mut natural = draft.clone();
        natural.class_play.divine.wild_shape = None;
        let original = self.evaluate(&natural);
        if let DomainValidity::Unavailable { reasons } =
            original.domain_validity(SnapshotDomain::CoreStats)
        {
            for message in reasons {
                diagnostics.push(
                    SnapshotDomain::Combat,
                    format!("Wild Shape natural-form HP: {message}"),
                );
            }
        }
        let score = original.stats.get("CON").copied().unwrap_or(10);
        self.ability_modifiers(&BTreeMap::from([("CON".into(), score)]), &mut Vec::new())
            .get("CON")
            .copied()
            .unwrap_or(0)
    }

    /// Stage 3: Resolve equipped armor/shields, spirit-form incorporeal rules,
    /// force shield effects, and Dexterity AC caps.
    pub(super) fn resolve_equipment_defense(
        &self,
        draft: &CharacterDraft,
        dex_mod: i32,
        diagnostics: &mut DiagnosticSink,
    ) -> EquipmentDefenseContext {
        let equipment = diagnostics
            .record_for_many(&[SnapshotDomain::Combat, SnapshotDomain::Skills], |diags| {
                self.resolve_equipment(draft, diags)
            });
        let (armor_bonus, shield_bonus, max_dex, armor_check_penalty) =
            equipment_totals_with_topology(&equipment, draft);
        let spirit_form = crate::play_queries::spirit_form::active(&draft.class_play);
        // Ordinary material armor/shields provide no incorporeal defense.
        // Native Shield is a force effect and retains its independent bonus.
        let armor_bonus = if spirit_form { 0 } else { armor_bonus };
        let shield_bonus = (if spirit_form { 0 } else { shield_bonus })
            .max(
                if crate::play_queries::shield::active(&draft.class_play, "self") {
                    4
                } else {
                    0
                },
            )
            .max(crate::play_queries::native_powers::force_screen_bonus(
                &draft.class_play,
                "self",
            ));
        let dex_bonus = match if spirit_form { None } else { max_dex } {
            Some(cap) => dex_mod.min(cap),
            None => dex_mod,
        };
        let running_denies_dex =
            crate::play_queries::confusion_movement::running_denies_dex(&draft.class_play, "self");
        let dex_bonus = if running_denies_dex {
            dex_bonus.min(0)
        } else {
            dex_bonus
        };
        EquipmentDefenseContext {
            equipment,
            armor_bonus,
            shield_bonus,
            armor_check_penalty,
            dex_bonus,
            spirit_form,
            running_denies_dex,
        }
    }

    /// Stage 4: Plan Gestalt advancement frames when the draft uses Gestalt lanes.
    pub(super) fn resolve_gestalt_plan(
        &self,
        draft: &CharacterDraft,
        effect_state: &EffectState,
        stat_mods: &BTreeMap<String, i32>,
        total_level: u32,
        diagnostics: &mut DiagnosticSink,
    ) -> Option<GestaltPlan> {
        if !draft.is_gestalt() {
            return None;
        }
        let mut frames = draft.advancement.clone();
        for lane in frames.iter_mut().flat_map(|frame| &mut frame.lanes) {
            if lane.hit_points_gained.is_none() {
                lane.hit_points_gained = Some(self.hit_points_for_entry(
                    draft,
                    &ClassLevelSummary {
                        class_id: lane.class_id.clone(),
                        level: 1,
                        hit_points_by_level: vec![None],
                        experience_gained: 0,
                    },
                    0,
                ));
            }
        }
        let source = ProgressSource {
            draft,
            pack: &self.pack,
            race_id: &draft.race_id,
            variables: &effect_state.variables,
            total_level,
            diagnostics: Default::default(),
        };
        let plan = plan_gestalt(
            &frames,
            &source,
            stat_mods.get("INT").copied().unwrap_or(0),
            &GestaltPolicy::default(),
        );
        for message in source.diagnostics.into_inner() {
            diagnostics.push_many(
                &[
                    SnapshotDomain::Combat,
                    SnapshotDomain::Skills,
                    SnapshotDomain::General,
                ],
                message,
            );
        }
        Some(plan)
    }

    /// Stage 5: Evaluate divine faith decisions, resolve domain spells, collect
    /// numeric prepared spell buffs, and fold spell `STAT.*` bonuses into `stats`.
    pub(super) fn resolve_faith_and_spell_bonuses(
        &self,
        draft: &CharacterDraft,
        effect_state: &EffectState,
        class_levels: &[ClassLevelSummary],
        stats: &mut BTreeMap<String, i32>,
        diagnostics: &mut DiagnosticSink,
    ) -> FaithAndSpellsContext {
        let divine_tracks = collect_divine_tracks(draft);
        let faith_decisions = evaluate_faith(&divine_tracks, FaithPolicy::default());
        for decision in &faith_decisions {
            for error in &decision.errors {
                diagnostics.push(SnapshotDomain::Spellcasting, error.clone());
            }
            for warning in &decision.warnings {
                diagnostics.push(SnapshotDomain::Spellcasting, warning.clone());
            }
        }
        let mut domain_spells = BTreeMap::new();
        for track in &divine_tracks {
            for domain in &track.domains {
                if let Some(definition) = self.domain(domain) {
                    domain_spells.insert(definition.id.clone(), definition.domain_spells.clone());
                }
            }
        }
        for entry in class_levels {
            for domain in self.class_added_domains(&entry.class_id, draft, effect_state) {
                if let Some(definition) = self.domain(&domain) {
                    domain_spells.insert(definition.id.clone(), definition.domain_spells.clone());
                }
            }
        }
        // P5-8: fold numeric prepared/domain spell bonuses into the same
        // derived values the effect pipeline feeds.  The map is computed here
        // because it depends on deity/domain resolution above.
        let spell_bonuses = self.spell_numeric_bonuses(draft, &domain_spells);
        for bonus in &spell_bonuses {
            if let Some(stat) = bonus.target.to_ascii_uppercase().strip_prefix("STAT.") {
                let stat = stat.trim().to_ascii_uppercase();
                if matches!(stat.as_str(), "STR" | "DEX" | "CON" | "INT" | "WIS" | "CHA") {
                    *stats.entry(stat).or_insert(10) += bonus.value;
                }
            }
        }
        let all_spell_typed_bonuses: Vec<TypedBonus> = spell_bonuses
            .iter()
            .map(|bonus| TypedBonus {
                target: bonus.target.clone(),
                value: bonus.value,
                bonus_type: Some("spell".to_string()),
                stack_key: None,
                source: Some(format!("Spell: {}", bonus.spell)),
            })
            .collect();
        FaithAndSpellsContext {
            faith_decisions,
            domain_spells,
            spell_bonuses,
            all_spell_typed_bonuses,
        }
    }
}
