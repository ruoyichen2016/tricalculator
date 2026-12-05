//! Lens-projected evaluation for `FacetMask(u64)` cuts, 2D `(h, c)` skills,
//! symbolic BAB/save progressions, Abelian `delta_feat` accrual, keyed fractional
//! FCBs, `D20Mult`, `CritProfile`, and `ContestLens`.

pub mod combat;
pub mod fcb;
pub mod progression;
pub mod skills;

pub use combat::{
    evaluate_concentration, evaluate_crit_profile, evaluate_d20_mult, evaluate_dr_bypass,
    evaluate_maneuver_check, evaluate_maneuver_defense, project_maneuver_mod,
    special_size_modifier, ActionSlotQuery, CritEvaluation, D20MultBreakdown, ManeuverBlockReason,
    ManeuverCheckEvaluation, ManeuverCheckInput, ManeuverDefenseEvaluation, ManeuverDefenseInput,
    ManeuverLegality, NamedD20Mult, TargetConditionState,
};
pub use fcb::{
    accumulate_keyed_fcbs, evaluate_fcbs, FcbDiagnostic, FcbEvalResult, FcbKey, FcbKeySummary,
    FcbSelection, FcbSlopes, FcbTarget,
};
pub use progression::{
    delta_feat_for_cadence, evaluate_abelian_feat_accrual, evaluate_frame_feat_accrual,
    evaluate_progression, evaluate_raw_delta_feat_sum, AbelianFeatAccrual, FrameTrack,
    ProgressionFrame, ProgressionProjection,
};
pub use skills::{
    advance_skill_coord, fold_skill_frames, lift_rank_for_model, project_cut, project_cut_entry,
    project_rank_for_model, FrameSkillInvestment, LeafSkillState, OpenSubTrackKey, ProjectedSkill,
    ProjectedSkillTable, SituationalSkillBonus, SkillAdvancementFrame, SkillEvalContext,
    SkillModifier,
};

use pcgen_core::abstract_values::{BypassFormula, CritProfile, D20Mult};
use pcgen_core::coords::ClassFamilyId;
use pcgen_core::facet_mask::CutSpec;
use pcgen_core::rule_lens::{resolve_horizon_lens, HorizonLens, RuleLens};
use std::collections::{BTreeMap, BTreeSet};

/// Unified facade projecting abstract character kernel values through an 8-axis [`RuleLens`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LensEvaluator {
    lens: RuleLens,
}

impl LensEvaluator {
    pub fn new(lens: RuleLens) -> Self {
        Self { lens }
    }

    /// Construct an evaluator combining `campaign_lens` with an optional per-character
    /// [`HorizonLens`] override per the locked-in v8 precedence law.
    pub fn with_horizon_override(
        campaign_lens: &RuleLens,
        character_override: Option<&HorizonLens>,
    ) -> Self {
        let horizon = resolve_horizon_lens(&campaign_lens.horizon, character_override).clone();
        Self {
            lens: RuleLens {
                id: campaign_lens.id.clone(),
                frame: campaign_lens.frame,
                horizon,
            },
        }
    }

    pub fn lens(&self) -> &RuleLens {
        &self.lens
    }

    /// Project leaf `(h, c)` skill state through `cut` under this lens's [`pcgen_core::rule_lens::SkillRankModel`].
    pub fn project_skills(
        &self,
        cut: &CutSpec,
        state: &LeafSkillState,
        modifiers: &[SkillModifier],
        ability_mods: BTreeMap<String, i32>,
        armor_check_penalty: i32,
    ) -> ProjectedSkillTable {
        let ctx = SkillEvalContext {
            rank_model: self.lens.frame.skill_rank_model,
            ability_mods,
            armor_check_penalty,
        };
        project_cut(cut, state, modifiers, &ctx)
    }

    /// Project BAB and base saving throws under this lens's `AggLens` and `PrCSaveLens`.
    pub fn evaluate_progression(&self, frames: &[ProgressionFrame]) -> ProgressionProjection {
        evaluate_progression(
            frames,
            self.lens.horizon.aggregation,
            Some(self.lens.frame.prc_save),
        )
    }

    /// Evaluate general character feats across frames via strictly Abelian `delta_feat` accrual.
    pub fn evaluate_feats(&self, frames: &[ProgressionFrame]) -> AbelianFeatAccrual {
        evaluate_frame_feat_accrual(frames)
    }

    /// Evaluate keyed fractional FCBs under this lens's `FavoredClassLens`.
    pub fn evaluate_fcbs(
        &self,
        designated_favored_classes: &[ClassFamilyId],
        selections: &[FcbSelection],
    ) -> FcbEvalResult {
        evaluate_fcbs(
            self.lens.frame.favored_class,
            designated_favored_classes,
            selections,
        )
    }

    /// Evaluate a critical threat profile under this lens's `CritStackLens`.
    pub const fn evaluate_crit(
        &self,
        profile: CritProfile,
        crit_multiplier: D20Mult,
    ) -> CritEvaluation {
        evaluate_crit_profile(profile, crit_multiplier, self.lens.horizon.crit_stack)
    }

    /// Evaluate a combat maneuver check under this lens's `ContestLens`.
    pub fn evaluate_maneuver(&self, input: &ManeuverCheckInput) -> ManeuverCheckEvaluation {
        evaluate_maneuver_check(self.lens.horizon.contest, input)
    }

    /// Evaluate combat maneuver defense under this lens's `ContestLens`.
    pub const fn evaluate_maneuver_defense(
        &self,
        input: ManeuverDefenseInput,
    ) -> ManeuverDefenseEvaluation {
        evaluate_maneuver_defense(self.lens.horizon.contest, input)
    }

    /// Evaluate concentration check modifier under this lens's `ConcentrationLens`.
    pub const fn evaluate_concentration(
        &self,
        skill_check_bonus: i32,
        caster_level: i32,
        casting_ability_mod: i32,
        misc_bonus: i32,
    ) -> i32 {
        evaluate_concentration(
            self.lens.horizon.concentration,
            skill_check_bonus,
            caster_level,
            casting_ability_mod,
            misc_bonus,
        )
    }

    /// Evaluate DR bypass under this lens's `DrClosureLens`.
    pub fn evaluate_dr_bypass(
        &self,
        formula: &BypassFormula,
        weapon_traits: &BTreeSet<String>,
        enhancement_bonus: i32,
    ) -> bool {
        evaluate_dr_bypass(
            self.lens.horizon.dr_closure,
            formula,
            weapon_traits,
            enhancement_bonus,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pcgen_core::abstract_values::{BabGrade, ContainerKind, ManeuverMod, SaveGrade};
    use pcgen_core::rule_lens::{CombatManeuverKind, FeatCadence, PrCSaveLens};
    use pcgen_core::weapon_modes::CreatureSize;

    #[test]
    fn lens_evaluator_facade_projects_end_to_end_across_35_and_pf1() {
        let eval_35 = LensEvaluator::new(RuleLens::dnd35());
        let eval_pf1 = LensEvaluator::new(RuleLens::pf1_core());

        let prc_frame = ProgressionFrame::single(
            1,
            FrameTrack::new(
                "loremaster",
                ContainerKind::PrestigeClass,
                BabGrade::Poor,
                SaveGrade::Poor,
                SaveGrade::Poor,
                SaveGrade::Good,
                PrCSaveLens::SameAsBase,
            ),
            FeatCadence::Every3Levels,
        );
        assert_eq!(
            eval_35
                .evaluate_progression(std::slice::from_ref(&prc_frame))
                .will,
            2
        );
        assert_eq!(
            eval_pf1
                .evaluate_progression(std::slice::from_ref(&prc_frame))
                .will,
            1
        );

        let sunder_query = ManeuverCheckInput {
            maneuver: CombatManeuverKind::Sunder,
            requested_slot: ActionSlotQuery::MeleeAttackReplacement,
            bab: 5,
            ability_mod: 3,
            size: CreatureSize::Medium,
            maneuver_mod: ManeuverMod::new(1, 0),
            weapon_attack_delta: 2,
            misc_bonus: 0,
            target_conditions: TargetConditionState::new(),
        };
        assert!(!eval_35
            .evaluate_maneuver(&sunder_query)
            .legality
            .is_allowed());
        assert!(eval_pf1
            .evaluate_maneuver(&sunder_query)
            .legality
            .is_allowed());

        // Per-character HorizonLens override keeps FrameLens while overriding HorizonLens
        let pf1_horizon = HorizonLens::pf1_core();
        let hybrid = LensEvaluator::with_horizon_override(&RuleLens::dnd35(), Some(&pf1_horizon));
        assert!(hybrid
            .evaluate_maneuver(&sunder_query)
            .legality
            .is_allowed());
        assert_eq!(
            hybrid.lens().frame.skill_rank_model,
            RuleLens::dnd35().frame.skill_rank_model
        );
    }
}
