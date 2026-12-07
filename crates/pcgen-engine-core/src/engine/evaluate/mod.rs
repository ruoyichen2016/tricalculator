//! Top-level character snapshot evaluation pipeline and finalization helpers.

mod combat_and_play;
pub(in crate::engine) mod core_stats;
pub(in crate::engine) mod typed_bonuses;
pub use self::typed_bonuses::{collect_active_amplifiers, natural_armor_breakdown};

use self::combat_and_play::{
    compute_attack_and_insight_bonuses, CastingPsionicsOutcome, ProgressionAndPoolsInput,
    ProgressionAndPoolsOutcome, SpellAccessInput, SpellAccessOutcome,
};
use self::core_stats::{
    CoreStatsContext, EquipmentDefenseContext, FaithAndSpellsContext, PreparedEvaluation,
};
use self::typed_bonuses::{
    can_retain_dex_flat_footed, compute_armor_class, stacked_components_with_amplifiers,
    ArmorClassSummary, EvaluatedBonuses, TypedBonusContext,
};
use super::casting::is_prepared_book;
use super::creature_traits::CreatureTraitAccumulator;
use super::stats::grapple_size_modifier_from_rank;
use super::Engine;
use crate::derived::DiagnosticSink;
use crate::draft::{CharacterDraft, ClassLevelSummary};
use crate::effects::{EffectState, TypedBonus};
use crate::snapshot::{CharacterSnapshot, CompanionSnapshot, SnapshotDomain};
use pcgen_core::stat_dag::{AmplifyBonusType, StatDagOverlay};
use pcgen_core::GestaltPlan;
use std::collections::BTreeMap;

struct TraitsCompanionsContext<'a> {
    draft: &'a CharacterDraft,
    stats: &'a BTreeMap<String, i32>,
    equipment: &'a [pcgen_core::domain::EquipmentDefinition],
    base_attack_bonus: i32,
}

struct FinalizeDerived {
    explanations: BTreeMap<String, Vec<pcgen_core::Contribution>>,
    explicit_prepared_count: u32,
    melee_attack: i32,
    ranged_attack: i32,
    grapple_attack: i32,
    caster_level_bonus: i32,
    turning: Option<crate::snapshot::TurningSnapshot>,
    uncanny_dodge: Option<crate::snapshot::UncannyDodgeSnapshot>,
    non_vancian: crate::non_vancian::evaluate::NonVancianSnapshots,
    rule_gaps: BTreeMap<String, String>,
    body_immunities: Vec<pcgen_core::class_play::BodyImmunity>,
    initiative: i32,
    active_states: Vec<String>,
    stat_provenance: BTreeMap<String, crate::engine::provenance::StatProvenance>,
}

struct LensSnapshotMetadata {
    active_rule_lens: pcgen_core::rule_lens::RuleLens,
    horizon_lens_overridden: bool,
    projected_skills: Option<crate::lens_eval::ProjectedSkillTable>,
    multi_modal_weapons: Vec<pcgen_core::weapon_modes::WeaponSpec>,
    missing_extensions: Vec<pcgen_core::extensions::ExtensionDiagnostic>,
}

struct SnapshotInputs {
    prepared: PreparedEvaluation,
    core: CoreStatsContext,
    defense: EquipmentDefenseContext,
    gestalt: Option<GestaltPlan>,
    faith_spells: FaithAndSpellsContext,
    all_typed_bonuses: Vec<TypedBonus>,
    active_amplifiers: Vec<AmplifyBonusType>,
    ac: ArmorClassSummary,
    retain_dex_flat_footed: bool,
    variant_effects: BTreeMap<String, Vec<String>>,
    negative_levels: i32,
    hit_points: i32,
    saves: BTreeMap<String, i32>,
    base_attack_bonus: i32,
    skills: BTreeMap<String, i32>,
    condition_penalty: i32,
    attack_bonuses: BTreeMap<String, i32>,
    insight_bonuses: BTreeMap<String, i32>,
    casting: CastingPsionicsOutcome,
    pools: ProgressionAndPoolsOutcome,
    traits: CreatureTraitAccumulator,
    movement: BTreeMap<String, u32>,
    companions: Vec<CompanionSnapshot>,
    spell_access_out: SpellAccessOutcome,
    lens_meta: LensSnapshotMetadata,
    diagnostics: DiagnosticSink,
}

impl Engine {
    pub fn evaluate(&self, draft: &CharacterDraft) -> CharacterSnapshot {
        self.evaluate_spellgrace_context(draft, false)
    }

    pub fn evaluate_spellgrace_context(
        &self,
        draft: &CharacterDraft,
        against_spell: bool,
    ) -> CharacterSnapshot {
        self.evaluate_class_spell_save_context(draft, against_spell, false)
    }

    pub fn evaluate_class_spell_save_context(
        &self,
        draft: &CharacterDraft,
        against_spell: bool,
        elemental_mastery: bool,
    ) -> CharacterSnapshot {
        if draft.build_history.is_some() {
            return match draft.materialized() {
                Ok(d) => {
                    self.evaluate_class_spell_save_context(&d, against_spell, elemental_mastery)
                }
                Err(error) => {
                    let mut snapshot = CharacterSnapshot::default();
                    snapshot.record_diagnostic(SnapshotDomain::CoreStats, error.to_string());
                    snapshot
                }
            };
        }
        let freedom_context = self.scout_freedom_context(draft);
        let draft = freedom_context.as_ref().unwrap_or(draft);
        let mut diagnostics = DiagnosticSink::default();

        let mut prepared = self.prepare_effect_state(draft, &mut diagnostics);
        let mut core = self.resolve_core_stats(
            draft,
            &prepared.effect_state,
            &prepared.class_levels,
            &mut diagnostics,
        );
        let defense = self.resolve_equipment_defense(draft, core.dex_mod, &mut diagnostics);
        let gestalt = self.resolve_gestalt_plan(
            draft,
            &prepared.effect_state,
            &core.stat_mods,
            core.total_level,
            &mut diagnostics,
        );
        let faith_spells = self.resolve_faith_and_spell_bonuses(
            draft,
            &prepared.effect_state,
            &prepared.class_levels,
            &mut core.stats,
            &mut diagnostics,
        );

        let retain_dex_flat_footed = can_retain_dex_flat_footed(draft, &prepared.effect_state);
        let active_amplifiers = collect_active_amplifiers(draft, &prepared.effect_state);
        let all_typed_bonuses = self.collect_all_typed_bonuses(&TypedBonusContext {
            draft,
            effect_state: &prepared.effect_state,
            stats: &core.stats,
            equipment: &defense.equipment,
            all_spell_typed_bonuses: &faith_spells.all_spell_typed_bonuses,
            against_spell,
            elemental_mastery,
            spirit_form: defense.spirit_form,
            running_denies_dex: defense.running_denies_dex,
        });
        let evaluated_bonuses = EvaluatedBonuses {
            typed: &all_typed_bonuses,
            amplifiers: &active_amplifiers,
        };
        let ac = compute_armor_class(
            draft,
            &core,
            &defense,
            &evaluated_bonuses,
            retain_dex_flat_footed,
        );
        let variant_effects = self.collect_variant_effects(draft);
        let lens_meta =
            self.resolve_lens_snapshot_metadata(draft, &core.stat_mods, &defense, &mut diagnostics);

        let negative_levels =
            crate::play_queries::necromancy::negative_levels(&draft.class_play, "self");
        let mut hit_points =
            self.compute_hit_points(draft, &prepared, &core, gestalt.as_ref(), negative_levels);
        let mut saves = self.compute_saves(
            draft,
            &prepared.effect_state,
            gestalt.as_ref(),
            &core.stat_mods,
            &evaluated_bonuses,
            &mut diagnostics,
        );
        let base_attack_bonus =
            self.compute_base_attack_bonus(draft, &prepared.effect_state, &mut diagnostics);
        let mut skills = self.compute_skills_with_bonuses(
            draft,
            &prepared.effect_state,
            &core.stats,
            defense.armor_check_penalty,
            &evaluated_bonuses,
            &mut diagnostics,
        );
        let condition_penalty =
            self.apply_save_and_skill_afflictions(draft, negative_levels, &mut saves, &mut skills);
        let (attack_bonuses, insight_bonuses) =
            compute_attack_and_insight_bonuses(draft, &evaluated_bonuses, negative_levels);
        let casting = self.evaluate_casting_and_psionics(
            draft,
            &prepared.class_levels,
            &core.stat_mods,
            negative_levels,
            &mut diagnostics,
        );
        let pools = self.evaluate_progression_and_pools(
            ProgressionAndPoolsInput {
                draft,
                effect_state: &prepared.effect_state,
                class_levels: &prepared.class_levels,
                gestalt: gestalt.as_ref(),
                stat_mods: &core.stat_mods,
                total_level: core.total_level,
            },
            &mut diagnostics,
        );
        let (traits, movement, companions) = self.evaluate_traits_movement_and_companions(
            TraitsCompanionsContext {
                draft,
                stats: &core.stats,
                equipment: &defense.equipment,
                base_attack_bonus,
            },
            &mut prepared.effect_state,
            &mut hit_points,
            &mut diagnostics,
        );
        let spell_access_out = self.collect_spell_effects_and_access(
            SpellAccessInput {
                draft,
                effect_state: &prepared.effect_state,
                domain_spells: &faith_spells.domain_spells,
                prepared_spells: &casting.prepared_spells,
                spell_bonuses: &faith_spells.spell_bonuses,
                caster_levels: &casting.caster_levels,
            },
            &mut diagnostics,
        );
        let inputs = SnapshotInputs {
            prepared,
            core,
            defense,
            gestalt,
            faith_spells,
            all_typed_bonuses,
            active_amplifiers,
            ac,
            retain_dex_flat_footed,
            variant_effects,
            negative_levels,
            hit_points,
            saves,
            base_attack_bonus,
            skills,
            condition_penalty,
            attack_bonuses,
            insight_bonuses,
            casting,
            pools,
            traits,
            movement,
            companions,
            spell_access_out,
            lens_meta,
            diagnostics,
        };
        self.finalize_snapshot(draft, inputs)
    }

    fn resolve_lens_snapshot_metadata(
        &self,
        draft: &CharacterDraft,
        stat_mods: &BTreeMap<String, i32>,
        defense: &EquipmentDefenseContext,
        diagnostics: &mut DiagnosticSink,
    ) -> LensSnapshotMetadata {
        let missing_extensions = self.validate_into_sink(draft, diagnostics);
        let active_rule_lens = self.effective_rule_lens(draft);
        let horizon_lens_overridden = draft.horizon_lens.is_some();
        let multi_modal_weapons = self.resolve_multi_modal_weapons(&defense.equipment);
        let skills_available = diagnostics
            .domain_messages(SnapshotDomain::Skills)
            .is_empty()
            && diagnostics
                .domain_messages(SnapshotDomain::CoreStats)
                .is_empty();
        let projected_skills = if skills_available {
            self.evaluate_skills_for_active_lens(draft, stat_mods, defense.armor_check_penalty, &[])
        } else {
            None
        };
        LensSnapshotMetadata {
            active_rule_lens,
            horizon_lens_overridden,
            projected_skills,
            multi_modal_weapons,
            missing_extensions,
        }
    }

    fn compute_finalize_derived(
        &self,
        draft: &CharacterDraft,
        inputs: &mut SnapshotInputs,
    ) -> FinalizeDerived {
        let explanations = build_explanations(
            inputs.base_attack_bonus,
            inputs.defense.armor_bonus,
            inputs.defense.shield_bonus,
            inputs.defense.dex_bonus,
            inputs.core.size_modifier,
        );
        let explicit_prepared_count = draft
            .spells
            .iter()
            .filter(|spell| spell.times_memorized > 0 && is_prepared_book(&spell.book))
            .map(|spell| spell.times_memorized)
            .sum();
        let strength_mod = inputs.core.stat_mods.get("STR").copied().unwrap_or(0);
        let melee_attack = inputs.base_attack_bonus + strength_mod + inputs.core.size_modifier;
        let ranged_attack =
            inputs.base_attack_bonus + inputs.core.dex_mod + inputs.core.size_modifier;
        let grapple_attack = inputs.base_attack_bonus
            + strength_mod
            + grapple_size_modifier_from_rank(inputs.core.size_rank)
            + crate::play_queries::divine_mind::basic_aura_bonus(
                draft,
                "self",
                pcgen_core::magic::DivineMindAura::PhysicalPower,
            );
        let caster_level_bonus = self.domain_caster_level_bonus(draft);
        let turning = self.turning(
            draft,
            &inputs.prepared.effect_state.variables,
            &inputs.core.stat_mods,
        );
        let uncanny_dodge = self.uncanny_dodge(
            &inputs.prepared.effect_state.active_abilities,
            &inputs.prepared.effect_state.variables,
        );
        let non_vancian = crate::non_vancian::evaluate_non_vancian(
            self,
            &crate::non_vancian::NonVancianEvalContext {
                draft,
                class_levels: &inputs.prepared.class_levels,
                effect_state: &inputs.prepared.effect_state,
                stats: &inputs.core.stats,
                stat_mods: &inputs.core.stat_mods,
                skills: &inputs.skills,
                total_level: inputs.core.total_level,
            },
        );
        if non_vancian.truenaming.is_some() {
            let skill_reasons = inputs
                .diagnostics
                .domain_messages(SnapshotDomain::Skills)
                .to_vec();
            inputs
                .diagnostics
                .extend(SnapshotDomain::NonVancian, skill_reasons);
        }
        let rule_gaps = self.collect_rule_gaps(draft, &inputs.prepared.class_levels);
        let body_immunities = self.collect_body_immunities(draft, &inputs.prepared.effect_state);
        let initiative = compute_initiative(
            draft,
            inputs.core.dex_mod,
            &EvaluatedBonuses {
                typed: &inputs.all_typed_bonuses,
                amplifiers: &inputs.active_amplifiers,
            },
            inputs.negative_levels,
            inputs.condition_penalty,
        );
        let active_states = collect_active_states(draft);
        let stat_provenance =
            self.build_stat_provenance(&crate::engine::provenance::ProvenanceBuildContext {
                draft,
                effect_state: &inputs.prepared.effect_state,
                class_levels: &inputs.prepared.class_levels,
                core: &inputs.core,
                defense: &inputs.defense,
                gestalt: inputs.gestalt.as_ref(),
                bonuses: EvaluatedBonuses {
                    typed: &inputs.all_typed_bonuses,
                    amplifiers: &inputs.active_amplifiers,
                },
                ac: &inputs.ac,
                retain_dex_flat_footed: inputs.retain_dex_flat_footed,
                base_attack_bonus: inputs.base_attack_bonus,
                grapple_attack,
                initiative,
                saves: &inputs.saves,
                skills: &inputs.skills,
                spell_dcs: &inputs.casting.spell_dcs,
                negative_levels: inputs.negative_levels,
                condition_penalty: inputs.condition_penalty,
                active_rule_lens: &inputs.lens_meta.active_rule_lens,
            });

        FinalizeDerived {
            explanations,
            explicit_prepared_count,
            melee_attack,
            ranged_attack,
            grapple_attack,
            caster_level_bonus,
            turning,
            uncanny_dodge,
            non_vancian,
            rule_gaps,
            body_immunities,
            initiative,
            active_states,
            stat_provenance,
        }
    }

    fn finalize_snapshot(
        &self,
        draft: &CharacterDraft,
        mut inputs: SnapshotInputs,
    ) -> CharacterSnapshot {
        let derived = self.compute_finalize_derived(draft, &mut inputs);
        let SnapshotInputs {
            prepared,
            core,
            defense,
            gestalt,
            faith_spells,
            all_typed_bonuses: _,
            active_amplifiers: _,
            ac,
            retain_dex_flat_footed: _,
            variant_effects,
            negative_levels: _,
            hit_points,
            saves,
            base_attack_bonus,
            skills,
            condition_penalty: _,
            attack_bonuses,
            insight_bonuses,
            casting,
            pools,
            traits,
            movement,
            companions,
            spell_access_out,
            lens_meta,
            diagnostics,
        } = inputs;

        let mut snapshot = CharacterSnapshot {
            creature_type: prepared.effect_state.race_creature_type.clone(),
            creature_body: prepared.effect_state.creature_body,
            body_immunities: derived.body_immunities,
            rule_gaps: derived.rule_gaps,
            spell_access: spell_access_out.spell_access,
            draft_id: draft.id.clone(),
            name: draft.name.clone(),
            race_id: draft.race_id.clone(),
            total_level: core.total_level,
            size_rank: core.size_rank,
            stats: core.stats,
            hit_points,
            skill_points: pools.skill_points,
            feat_slots: pools.feat_slots,
            base_attack_bonus,
            melee_attack: derived.melee_attack,
            ranged_attack: derived.ranged_attack,
            grapple_attack: derived.grapple_attack,
            class_interactions: pools.class_interactions,
            prohibited_costs: pools.prohibited_costs,
            ability_lists: pools.ability_lists,
            ability_pools: pools.ability_pools,
            ability_pool_usage: pools.ability_pool_usage,
            repeatable_abilities: pools.repeatable_abilities,
            languages: pools.languages,
            class_choices: pools.class_choices,
            deity_domains: draft.deity_domains.clone(),
            initiative: derived.initiative,
            armor_class: ac.armor_class,
            armor_bonus: defense.armor_bonus,
            shield_bonus: defense.shield_bonus,
            touch_ac: ac.touch_ac,
            flat_footed_ac: ac.flat_footed_ac,
            saves,
            skills,
            attack_bonuses,
            insight_bonuses,
            caster_levels: casting.caster_levels,
            caster_level_bonus: derived.caster_level_bonus,
            explicit_prepared_count: derived.explicit_prepared_count,
            spell_dcs: casting.spell_dcs,
            spell_slots: casting.spell_slots,
            known_limits: casting.known_limits,
            prepared_spells: casting.prepared_spells,
            spell_power_types: prepared.effect_state.spell_powers.clone(),
            max_spell_level: prepared.effect_state.max_spell_level.clone(),
            has_spellbook: prepared.effect_state.has_spellbook,
            prohibited_spells: spell_access_out.prohibited_spells,
            power_points: casting.power_points,
            manifester_levels: casting.manifester_levels,
            powers_known: casting.powers_known,
            powers_unavailable: casting.powers_unavailable,
            vision: traits.vision,
            damage_reduction: traits.damage_reduction,
            spell_resistance: traits.spell_resistance,
            // Rendered here: the sheet shows an attack routine, not PCGen's
            // `Name,Weapon.Natural...,*1,1d6` encoding.
            natural_attacks: traits
                .natural_attacks
                .iter()
                .map(pcgen_core::NaturalAttack::render)
                .collect(),
            reach_feet: traits.reach_feet,
            reach_mult: traits.reach_mult,
            unarmed_damage: traits.unarmed_damage,
            unarmed_mult: traits.unarmed_mult,
            attack_cycle: traits.attack_cycle,
            movement,
            equipment: defense.equipment,
            companions,
            gestalt,
            faith_decisions: faith_spells.faith_decisions,
            domain_spells: faith_spells.domain_spells,
            spell_effects: spell_access_out.spell_effects,
            applied_spell_effects: spell_access_out.applied_spell_effects,
            variant_effects,
            explanations: derived.explanations,
            diagnostics: diagnostics.diagnostics,
            domain_diagnostics: diagnostics.domain_diagnostics,
            variables: prepared.effect_state.variables,
            external_modifiers: prepared.effect_state.external_modifiers,
            active_abilities: prepared.effect_state.active_abilities.into_iter().collect(),
            choices: prepared.effect_state.choices,
            choice_bindings: prepared.effect_state.choice_bindings,
            active_states: derived.active_states,
            unresolved_choices: prepared.effect_state.unresolved_choices,
            applied_effects: prepared.effect_state.applied_effects,
            provenance: pcgen_core::BuildProvenance::new(
                self.pack.header.rules_fingerprint.clone(),
                self.pack.header.data_ref.clone(),
                self.pack.header.game_mode.clone(),
            ),
            turning: derived.turning,
            uncanny_dodge: derived.uncanny_dodge,
            pact_binding: derived.non_vancian.pact_binding,
            shadow_magic: derived.non_vancian.shadow_magic,
            truenaming: derived.non_vancian.truenaming,
            martial_adept: derived.non_vancian.martial_adept,
            incarnum: derived.non_vancian.incarnum,
            active_rule_lens: lens_meta.active_rule_lens,
            horizon_lens_overridden: lens_meta.horizon_lens_overridden,
            projected_skills: lens_meta.projected_skills,
            multi_modal_weapons: lens_meta.multi_modal_weapons,
            missing_extensions: lens_meta.missing_extensions,
            stat_provenance: derived.stat_provenance,
        };
        let external_modifiers = snapshot.external_modifiers.clone();
        apply_external_modifiers(&mut snapshot, &external_modifiers);
        snapshot
    }

    fn evaluate_traits_movement_and_companions(
        &self,
        ctx: TraitsCompanionsContext<'_>,
        effect_state: &mut EffectState,
        hit_points: &mut i32,
        diagnostics: &mut DiagnosticSink,
    ) -> (
        CreatureTraitAccumulator,
        BTreeMap<String, u32>,
        Vec<CompanionSnapshot>,
    ) {
        let traits = diagnostics.record_for(SnapshotDomain::Combat, |diags| {
            self.creature_traits(ctx.draft, effect_state, diags)
        });
        let movement = diagnostics.record_for(SnapshotDomain::Combat, |diags| {
            self.evaluate_movement(
                ctx.draft,
                effect_state,
                ctx.equipment,
                &traits.move_clone,
                ctx.stats,
                diags,
            )
        });
        let mut master_variables = effect_state.variables.clone();
        if !effect_state.unresolved_derived.contains("BAB") {
            master_variables.insert("BAB".into(), ctx.base_attack_bonus);
        }
        let mut companions = diagnostics.record_for(SnapshotDomain::Companions, |diags| {
            self.companions(ctx.draft, &master_variables, diags)
        });
        self.apply_three_stratum_subordinates(
            ctx.draft,
            effect_state,
            hit_points,
            &mut companions,
            diagnostics,
        );
        (traits, movement, companions)
    }

    fn apply_three_stratum_subordinates(
        &self,
        draft: &CharacterDraft,
        effect_state: &mut EffectState,
        hit_points: &mut i32,
        companions: &mut Vec<CompanionSnapshot>,
        diagnostics: &mut DiagnosticSink,
    ) {
        if draft.subordinates.is_empty() {
            return;
        }
        match self.evaluate_subordinates_three_stratum(draft, &StatDagOverlay::default()) {
            Ok(eval) => {
                let hp_grant_delta = eval
                    .stratum_3_master_effective_hp
                    .saturating_sub(eval.stratum_1_master_base.master_base_hp);
                *hit_points = hit_points.saturating_add(hp_grant_delta);
                for flag in &eval.stratum_3_master_final.active_flags {
                    effect_state.active_abilities.insert(flag.clone());
                }
                for sub_snap in eval.stratum_2_subordinates.values() {
                    if sub_snap.is_active {
                        companions.push(
                            crate::subordinate_eval::project_subordinate_to_companion_snapshot(
                                sub_snap,
                            ),
                        );
                    }
                }
            }
            Err(error) => {
                diagnostics.push(SnapshotDomain::Companions, error.to_string());
            }
        }
    }

    fn collect_variant_effects(&self, draft: &CharacterDraft) -> BTreeMap<String, Vec<String>> {
        let mut effects = BTreeMap::new();
        for frame in &draft.advancement {
            for lane in &frame.lanes {
                for variant in self.variants_for(lane, &lane.class_id) {
                    if !variant.bonus_tags.is_empty() {
                        effects.insert(variant.id.clone(), variant.bonus_tags.clone());
                    }
                }
            }
        }
        effects
    }

    fn collect_rule_gaps(
        &self,
        draft: &CharacterDraft,
        class_levels: &[ClassLevelSummary],
    ) -> BTreeMap<String, String> {
        let pack_index = self.effect_index();
        let mut rule_gaps: BTreeMap<String, String> = pack_index
            .pending_rule_entities
            .iter()
            .filter_map(|&idx| {
                let entity = &self.pack.entities[idx];
                let pending = entity.facts.get("NativeRulePending")?;
                let selected = match entity.category {
                    pcgen_core::EntityCategory::Class => class_levels
                        .iter()
                        .any(|level| level.class_id.eq_ignore_ascii_case(&entity.name)),
                    pcgen_core::EntityCategory::Feat | pcgen_core::EntityCategory::Ability => {
                        draft.abilities.iter().any(|(_, key)| {
                            key.eq_ignore_ascii_case(&entity.name)
                                || key.eq_ignore_ascii_case(&entity.id.key)
                        })
                    }
                    _ => false,
                };
                selected.then(|| (entity.id.as_string(), pending.clone()))
            })
            .collect();
        if draft.level_in_class("Swashbuckler") >= 2
            && draft.class_play.combat.land_movement.is_none()
        {
            rule_gaps.insert(
                "Swashbuckler equipment eligibility".into(),
                "Record current armor/load movement facts before native Grace and other equipment-dependent Swashbuckler features apply".into(),
            );
        }
        if draft.level_in_class("Dragon Shaman") > 0
            && !crate::play_queries::dragon_aura::compatible_totem(&self.pack, draft)
        {
            rule_gaps.insert(
                "Dragon Shaman class standing".into(),
                "Current totem/alignment does not permit Dragon Shaman powers. Class chassis and independent sources remain; use the week-long mentor ritual to change an established totem. Historical loss/restoration and unrecognized compatibility sources remain partial.".into(),
            );
        }
        rule_gaps
    }

    fn collect_body_immunities(
        &self,
        draft: &CharacterDraft,
        effect_state: &EffectState,
    ) -> Vec<pcgen_core::class_play::BodyImmunity> {
        let mut immunities = if effect_state.race_creature_type.as_deref() == Some("undead") {
            pcgen_core::class_play::TargetBody::Undead
                .immunities()
                .to_vec()
        } else {
            vec![]
        };
        for kind in [
            pcgen_core::class_play::BodyImmunity::Sleep,
            pcgen_core::class_play::BodyImmunity::Paralysis,
        ] {
            if crate::play_queries::dragon_aura::body_immune(&self.pack, draft, "self", kind)
                && !immunities.contains(&kind)
            {
                immunities.push(kind);
            }
        }
        immunities
    }
}

fn build_explanations(
    base_attack_bonus: i32,
    armor_bonus: i32,
    shield_bonus: i32,
    dex_bonus: i32,
    size_modifier: i32,
) -> BTreeMap<String, Vec<pcgen_core::Contribution>> {
    BTreeMap::from([
        (
            "base_attack_bonus".to_string(),
            vec![pcgen_core::Contribution::included(
                "class progression",
                base_attack_bonus,
                "class BAB progression + external BASEAB modifiers",
            )],
        ),
        (
            "armor_class".to_string(),
            vec![
                pcgen_core::Contribution::included("base", 10, "base armor class"),
                pcgen_core::Contribution::included("armor", armor_bonus, "worn armor"),
                pcgen_core::Contribution::included("shield", shield_bonus, "worn shield"),
                pcgen_core::Contribution::included("DEX", dex_bonus, "dexterity modifier"),
                pcgen_core::Contribution::included("size", size_modifier, "size modifier"),
            ],
        ),
    ])
}

fn compute_initiative(
    draft: &CharacterDraft,
    dex_mod: i32,
    bonuses: &EvaluatedBonuses<'_>,
    negative_levels: i32,
    condition_penalty: i32,
) -> i32 {
    dex_mod
        + stacked_components_with_amplifiers(bonuses.typed, bonuses.amplifiers, "combat", |bonus| {
            if ["INIT", "INITIATIVE", "COMBAT.INITIATIVE"]
                .contains(&bonus.target.to_ascii_uppercase().as_str())
            {
                vec!["initiative".into()]
            } else {
                vec![]
            }
        })
        .get("initiative")
        .copied()
        .unwrap_or(0)
        - negative_levels
        - condition_penalty
        - crate::play_queries::painful_strike::penalty(&draft.class_play, "self")
        - if crate::play_queries::combat::condition(&draft.class_play, "self", "deafened")
            || crate::play_queries::combat::condition(&draft.class_play, "self", "deaf")
        {
            4
        } else {
            0
        }
}

fn collect_active_states(draft: &CharacterDraft) -> Vec<String> {
    let mut states = draft.active_states.clone();
    if draft.class_play.scene.encounter.rage.is_some() {
        states.push("Raging".into());
    }
    if crate::play_queries::divine_mind::fatigue_severity(draft, "self") == 2 {
        states.push("Exhausted".into());
    }
    if crate::play_queries::divine_mind::fatigue_severity(draft, "self") == 1 {
        states.push("Fatigued".into());
    }
    states.sort();
    states.dedup();
    states
}

fn apply_external_modifiers(snapshot: &mut CharacterSnapshot, modifiers: &BTreeMap<String, i32>) {
    for (target, value) in modifiers {
        if *value == 0 {
            continue;
        }
        let upper = target.to_ascii_uppercase();
        if upper == "HP" || upper.starts_with("HP.") {
            // PCGen class-level `BONUS:HP|CURRENTMAX|N` is a hit-point
            // modifier; normalize it to the snapshot HP field.
            snapshot.hit_points += value;
        } else if upper == "BAB" || upper.contains("BASEAB") {
            // Already included by `bab::compute_bab` before snapshot creation.
        } else if upper.contains("SAVE") {
            for component in target.split([',', '|']) {
                let component = component.trim().to_ascii_lowercase();
                if component.contains("fort") {
                    *snapshot.saves.entry("Fortitude".to_string()).or_insert(0) += value;
                    crate::engine::provenance::record_external_term(
                        &mut snapshot.stat_provenance,
                        "Fortitude",
                        "External",
                        *value,
                        target,
                    );
                } else if component.contains("ref") {
                    *snapshot.saves.entry("Reflex".to_string()).or_insert(0) += value;
                    crate::engine::provenance::record_external_term(
                        &mut snapshot.stat_provenance,
                        "Reflex",
                        "External",
                        *value,
                        target,
                    );
                } else if component.contains("will") {
                    *snapshot.saves.entry("Will".to_string()).or_insert(0) += value;
                    crate::engine::provenance::record_external_term(
                        &mut snapshot.stat_provenance,
                        "Will",
                        "External",
                        *value,
                        target,
                    );
                }
            }
        } else if upper == "AC" || upper == "COMBAT.AC" {
            snapshot.armor_class += value;
            snapshot.touch_ac += value;
            snapshot.flat_footed_ac += value;
            for metric in ["AC", "Touch AC", "Flat-Footed AC"] {
                crate::engine::provenance::record_external_term(
                    &mut snapshot.stat_provenance,
                    metric,
                    "External",
                    *value,
                    target,
                );
            }
        } else if upper.contains("INIT") {
            snapshot.initiative += value;
            crate::engine::provenance::record_external_term(
                &mut snapshot.stat_provenance,
                "Initiative",
                "External",
                *value,
                target,
            );
        } else if upper.starts_with("SKILL") {
            for skill in target.split(['.', ',']) {
                let skill = skill.trim();
                if skill.is_empty() || skill.eq_ignore_ascii_case("SKILL") {
                    continue;
                }
                if let Some((name, entry)) = snapshot
                    .skills
                    .iter_mut()
                    .find(|(name, _)| name.eq_ignore_ascii_case(skill))
                {
                    *entry += value;
                    let metric = format!("Skill: {name}");
                    crate::engine::provenance::record_external_term(
                        &mut snapshot.stat_provenance,
                        &metric,
                        "External",
                        *value,
                        target,
                    );
                }
            }
        } else if upper.starts_with("SPELLDC") {
            let dc_keys: Vec<String> = snapshot.spell_dcs.keys().cloned().collect();
            for dc in snapshot.spell_dcs.values_mut() {
                *dc += value;
            }
            for key in dc_keys {
                let metric = format!("Spell DC: {key}");
                crate::engine::provenance::record_external_term(
                    &mut snapshot.stat_provenance,
                    &metric,
                    "External",
                    *value,
                    target,
                );
            }
        }
    }
}
