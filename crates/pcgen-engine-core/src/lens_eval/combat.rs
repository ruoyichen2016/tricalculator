//! `D20Mult`, `CritProfile`, `ContestLens`, `ConcentrationLens`, and `DrClosureLens` evaluation.
//!
//! Enforces:
//! - Additive d20 multiplier law `1 + sum(m_i - 1)`;
//! - Critical threat doubling stacking under `CritStackLens` (`true` in 3.0e, `false` in 3.5e/PF1);
//! - Two-component `ManeuverMod { grades, flat }` projected through `ContestLens`;
//! - 3.5e vs PF1 `Grapple`/`Sunder` `ReplaceMeleeAttack` vs `StandardAction` flip;
//! - Weapon bonus inheritance (`Disarm`/`Sunder`/`Trip` inheriting `combat.weapon[w].attack_delta`
//!   vs `BodyOnly` maneuvers);
//! - `!target.has_condition(Prone)` Trip guard blocking standing-up AoO re-trip loops.

use pcgen_core::abstract_values::{BypassFormula, CritProfile, D20Mult, ManeuverMod};
use pcgen_core::rule_lens::{
    CombatManeuverKind, ConcentrationLens, ContestLens, CritStackLens, DrClosureLens,
    ManeuverActionRule, ManeuverSlotMode, ManeuverWeaponUsage,
};
use pcgen_core::weapon_modes::CreatureSize;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// One named multiplier source contributing to an additive [`D20Mult`] roll.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct NamedD20Mult {
    pub source: String,
    pub multiplier: D20Mult,
}

impl NamedD20Mult {
    pub fn new(source: impl Into<String>, multiplier: D20Mult) -> Self {
        Self {
            source: source.into(),
            multiplier,
        }
    }
}

/// Audit breakdown of an additive `D20Mult` fold (`1 + sum(m_i - 1)`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct D20MultBreakdown {
    pub sources: Vec<NamedD20Mult>,
    pub combined: D20Mult,
}

impl D20MultBreakdown {
    /// Apply the combined additive multiplier to a base integer value.
    pub const fn apply_to(&self, base: i32) -> i32 {
        self.combined.apply(base)
    }
}

/// Combine multiplier sources under the additive d20 multiplier law `1 + sum(m_i - 1)`.
pub fn evaluate_d20_mult(sources: &[NamedD20Mult]) -> D20MultBreakdown {
    let combined = D20Mult::combine_all(sources.iter().map(|entry| entry.multiplier));
    D20MultBreakdown {
        sources: sources.to_vec(),
        combined,
    }
}

/// Resolved critical threat profile and multiplier under a [`CritStackLens`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct CritEvaluation {
    pub lens: CritStackLens,
    pub stack_threat_doublers: bool,
    pub base_span: u32,
    pub threat_doublers: u32,
    pub post_double_flat: u32,
    pub effective_span: u32,
    pub min_threat_roll: Option<u32>,
    pub crit_multiplier: D20Mult,
}

impl CritEvaluation {
    /// True if `natural_d20` (1..=20) threatens a critical hit under this profile.
    pub const fn threatens_on(self, natural_d20: u32) -> bool {
        if natural_d20 == 0 || natural_d20 > 20 {
            return false;
        }
        match self.min_threat_roll {
            Some(min_roll) => natural_d20 >= min_roll,
            None => false,
        }
    }
}

/// Evaluate a [`CritProfile`] and critical multiplier under `lens`.
pub const fn evaluate_crit_profile(
    profile: CritProfile,
    crit_multiplier: D20Mult,
    lens: CritStackLens,
) -> CritEvaluation {
    let stack = lens.allows_stacking();
    CritEvaluation {
        lens,
        stack_threat_doublers: stack,
        base_span: profile.base_span,
        threat_doublers: profile.threat_doublers,
        post_double_flat: profile.post_double_flat,
        effective_span: profile.effective_span(stack),
        min_threat_roll: profile.min_threat_roll(stack),
        crit_multiplier,
    }
}

/// Requested action slot when testing combat maneuver legality.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ActionSlotQuery {
    /// Replacing a single melee attack (iterative strike or attack of opportunity).
    MeleeAttackReplacement,
    /// Spending a dedicated Standard Action.
    StandardAction,
}

/// Condition set active on a maneuver target for standing guard evaluation.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct TargetConditionState {
    conditions: BTreeSet<String>,
}

impl TargetConditionState {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_condition(mut self, condition: impl Into<String>) -> Self {
        self.add_condition(condition);
        self
    }

    pub fn add_condition(&mut self, condition: impl Into<String>) {
        let normalized = condition.into().trim().to_ascii_lowercase();
        if !normalized.is_empty() {
            self.conditions.insert(normalized);
        }
    }

    /// Case-insensitive condition predicate (e.g. `target.has_condition("Prone")`).
    pub fn has_condition(&self, condition: &str) -> bool {
        let normalized = condition.trim().to_ascii_lowercase();
        self.conditions.contains(&normalized)
    }

    pub fn is_prone(&self) -> bool {
        self.has_condition("prone")
    }
}

/// Reason why a combat maneuver attempt is blocked by [`ContestLens`] guards.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ManeuverBlockReason {
    /// Maneuver requires a dedicated Standard Action and cannot replace a melee attack / AoO.
    RequiresStandardAction,
    /// Target already has the `Prone` condition (`!target.has_condition(Prone)` guard failed).
    TargetAlreadyProne,
}

/// Legality outcome for attempting a combat maneuver in a requested action slot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "status", content = "reason", rename_all = "snake_case")]
pub enum ManeuverLegality {
    Allowed,
    Blocked(ManeuverBlockReason),
}

impl ManeuverLegality {
    pub const fn is_allowed(self) -> bool {
        matches!(self, Self::Allowed)
    }
}

/// Input parameters for projecting a combat maneuver check under [`ContestLens`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ManeuverCheckInput {
    pub maneuver: CombatManeuverKind,
    pub requested_slot: ActionSlotQuery,
    pub bab: i32,
    pub ability_mod: i32,
    pub size: CreatureSize,
    pub maneuver_mod: ManeuverMod,
    /// Active melee weapon's `combat.weapon[w].attack_delta` (inherited only when
    /// the maneuver uses `ManeuverWeaponUsage::InheritsWeaponDelta`).
    pub weapon_attack_delta: i32,
    pub misc_bonus: i32,
    pub target_conditions: TargetConditionState,
}

/// Resolved combat maneuver check under [`ContestLens`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ManeuverCheckEvaluation {
    pub contest: ContestLens,
    pub maneuver: CombatManeuverKind,
    pub rule: ManeuverActionRule,
    pub legality: ManeuverLegality,
    pub special_size_mod: i32,
    pub resolved_maneuver_mod: i32,
    pub inherited_weapon_delta: i32,
    pub total_check_bonus: i32,
}

/// Project a two-component [`ManeuverMod`] under `contest` (`+4`/grade in 3.5e, `+2`/grade in PF1).
pub const fn project_maneuver_mod(mod_val: ManeuverMod, contest: ContestLens) -> i32 {
    match contest {
        ContestLens::Dnd35Opposed => mod_val.resolve_35(),
        ContestLens::Pf1CmbCmd => mod_val.resolve_pf1(),
    }
}

/// Special size modifier for combat maneuvers under `contest`.
///
/// - `ContestLens::Dnd35Opposed`: `+/-4` per size step from `Medium` (`-16..=+16`).
/// - `ContestLens::Pf1CmbCmd`: Paizo CMB/CMD ladder (`-8, -4, -2, -1, 0, +1, +2, +4, +8`).
pub const fn special_size_modifier(size: CreatureSize, contest: ContestLens) -> i32 {
    match contest {
        ContestLens::Dnd35Opposed => size.step_index().saturating_sub(4).saturating_mul(4),
        ContestLens::Pf1CmbCmd => match size {
            CreatureSize::Fine => -8,
            CreatureSize::Diminutive => -4,
            CreatureSize::Tiny => -2,
            CreatureSize::Small => -1,
            CreatureSize::Medium => 0,
            CreatureSize::Large => 1,
            CreatureSize::Huge => 2,
            CreatureSize::Gargantuan => 4,
            CreatureSize::Colossal => 8,
        },
    }
}

/// Evaluate a combat maneuver check, enforcing slot-mode legality, weapon-delta
/// inheritance vs `BodyOnly`, and the `!target.has_condition(Prone)` Trip guard.
pub fn evaluate_maneuver_check(
    contest: ContestLens,
    input: &ManeuverCheckInput,
) -> ManeuverCheckEvaluation {
    let rule = contest.maneuver_rule(input.maneuver);
    let legality = check_maneuver_legality(rule, input.requested_slot, &input.target_conditions);

    let special_size_mod = special_size_modifier(input.size, contest);
    let resolved_maneuver_mod = project_maneuver_mod(input.maneuver_mod, contest);
    let inherited_weapon_delta = match rule.weapon_usage {
        ManeuverWeaponUsage::InheritsWeaponDelta => input.weapon_attack_delta,
        ManeuverWeaponUsage::BodyOnly => 0,
    };

    let total_check_bonus = input
        .bab
        .saturating_add(input.ability_mod)
        .saturating_add(special_size_mod)
        .saturating_add(resolved_maneuver_mod)
        .saturating_add(inherited_weapon_delta)
        .saturating_add(input.misc_bonus);

    ManeuverCheckEvaluation {
        contest,
        maneuver: input.maneuver,
        rule,
        legality,
        special_size_mod,
        resolved_maneuver_mod,
        inherited_weapon_delta,
        total_check_bonus,
    }
}

fn check_maneuver_legality(
    rule: ManeuverActionRule,
    requested_slot: ActionSlotQuery,
    target_conditions: &TargetConditionState,
) -> ManeuverLegality {
    if matches!(
        (rule.slot_mode, requested_slot),
        (
            ManeuverSlotMode::StandardAction,
            ActionSlotQuery::MeleeAttackReplacement
        )
    ) {
        return ManeuverLegality::Blocked(ManeuverBlockReason::RequiresStandardAction);
    }
    if !rule.is_target_eligible(target_conditions.is_prone()) {
        return ManeuverLegality::Blocked(ManeuverBlockReason::TargetAlreadyProne);
    }
    ManeuverLegality::Allowed
}

/// Input parameters for evaluating PF1 Combat Maneuver Defense (CMD) or 3.5e opposed defense.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub struct ManeuverDefenseInput {
    pub bab: i32,
    pub str_mod: i32,
    pub dex_mod: i32,
    pub size: CreatureSize,
    pub deflection_bonus: i32,
    pub dodge_bonus: i32,
    pub misc_ac_cmd_bonus: i32,
    pub maneuver_defense_mod: ManeuverMod,
}

/// Resolved maneuver defense value (`CMD` in PF1, opposed check modifier in 3.5e).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ManeuverDefenseEvaluation {
    pub contest: ContestLens,
    pub special_size_mod: i32,
    pub resolved_defense_mod: i32,
    /// Standard CMD (PF1) or opposed check modifier (3.5e).
    pub defense: i32,
    /// Flat-footed CMD (PF1, drops positive DEX and Dodge) or opposed check modifier (3.5e).
    pub flat_footed_defense: i32,
}

/// Evaluate combat maneuver defense under `contest`.
pub const fn evaluate_maneuver_defense(
    contest: ContestLens,
    input: ManeuverDefenseInput,
) -> ManeuverDefenseEvaluation {
    let special_size_mod = special_size_modifier(input.size, contest);
    let resolved_defense_mod = project_maneuver_mod(input.maneuver_defense_mod, contest);

    match contest {
        ContestLens::Pf1CmbCmd => {
            let base = 10i32
                .saturating_add(input.bab)
                .saturating_add(input.str_mod)
                .saturating_add(special_size_mod)
                .saturating_add(input.deflection_bonus)
                .saturating_add(input.misc_ac_cmd_bonus)
                .saturating_add(resolved_defense_mod);
            let defense = base
                .saturating_add(input.dex_mod)
                .saturating_add(input.dodge_bonus);
            let ff_dex = if input.dex_mod < 0 { input.dex_mod } else { 0 };
            let flat_footed_defense = base.saturating_add(ff_dex);
            ManeuverDefenseEvaluation {
                contest,
                special_size_mod,
                resolved_defense_mod,
                defense,
                flat_footed_defense,
            }
        }
        ContestLens::Dnd35Opposed => {
            let best_ability = if input.str_mod >= input.dex_mod {
                input.str_mod
            } else {
                input.dex_mod
            };
            let defense = input
                .bab
                .saturating_add(best_ability)
                .saturating_add(special_size_mod)
                .saturating_add(resolved_defense_mod)
                .saturating_add(input.misc_ac_cmd_bonus);
            ManeuverDefenseEvaluation {
                contest,
                special_size_mod,
                resolved_defense_mod,
                defense,
                flat_footed_defense: defense,
            }
        }
    }
}

/// Evaluate a concentration check modifier under [`ConcentrationLens`].
pub const fn evaluate_concentration(
    lens: ConcentrationLens,
    skill_check_bonus: i32,
    caster_level: i32,
    casting_ability_mod: i32,
    misc_bonus: i32,
) -> i32 {
    match lens {
        ConcentrationLens::SkillOnDemand => skill_check_bonus.saturating_add(misc_bonus),
        ConcentrationLens::CasterCheck => caster_level
            .saturating_add(casting_ability_mod)
            .saturating_add(misc_bonus),
    }
}

/// Evaluate whether a weapon's traits and enhancement bonus bypass a [`BypassFormula`]
/// under [`DrClosureLens`].
pub fn evaluate_dr_bypass(
    lens: DrClosureLens,
    formula: &BypassFormula,
    weapon_traits: &BTreeSet<String>,
    enhancement_bonus: i32,
) -> bool {
    lens.is_bypassed(formula, weapon_traits, enhancement_bonus)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn d20_mult_additive_law_and_crit_profile_stacking_lens() {
        let breakdown = evaluate_d20_mult(&[
            NamedD20Mult::new("Lance Charge", D20Mult::DOUBLE),
            NamedD20Mult::new("Spirited Charge", D20Mult::TRIPLE),
        ]);
        // 1 + (2 - 1) + (3 - 1) = 4 (not 6!)
        assert_eq!(breakdown.combined, D20Mult::QUADRUPLE);
        assert_eq!(breakdown.apply_to(12), 48);

        let scimitar = CritProfile::new(3, 2, 1); // 18-20 base + Keen + Improved Crit + +1 post-double flat
        let eval_30 =
            evaluate_crit_profile(scimitar, D20Mult::DOUBLE, CritStackLens::AdditiveD20Mult);
        assert!(eval_30.stack_threat_doublers);
        // 3 * (1 + 2) + 1 = 10 -> 11-20
        assert_eq!(eval_30.effective_span, 10);
        assert_eq!(eval_30.min_threat_roll, Some(11));
        assert!(eval_30.threatens_on(11));
        assert!(!eval_30.threatens_on(10));

        let eval_35 = evaluate_crit_profile(scimitar, D20Mult::DOUBLE, CritStackLens::NonStacking);
        assert!(!eval_35.stack_threat_doublers);
        // 3 * 2 + 1 = 7 -> 14-20
        assert_eq!(eval_35.effective_span, 7);
        assert_eq!(eval_35.min_threat_roll, Some(14));
        assert!(eval_35.threatens_on(14));
        assert!(!eval_35.threatens_on(13));
    }

    #[test]
    fn contest_lens_enforces_grapple_sunder_flip_weapon_inheritance_and_prone_trip_guard() {
        // 1. Grapple as MeleeAttackReplacement:
        //    - 3.5e: ALLOWED (ReplaceMeleeAttack), BodyOnly (ignores +4 weapon delta!), +4 per grade
        //    - PF1: BLOCKED (RequiresStandardAction), BodyOnly (ignores +4 weapon delta!), +2 per grade
        let grapple_replace = ManeuverCheckInput {
            maneuver: CombatManeuverKind::Grapple,
            requested_slot: ActionSlotQuery::MeleeAttackReplacement,
            bab: 6,
            ability_mod: 4,
            size: CreatureSize::Large,
            maneuver_mod: ManeuverMod::new(1, 1),
            weapon_attack_delta: 4,
            misc_bonus: 0,
            target_conditions: TargetConditionState::new(),
        };
        let g35 = evaluate_maneuver_check(ContestLens::Dnd35Opposed, &grapple_replace);
        assert_eq!(g35.legality, ManeuverLegality::Allowed);
        assert_eq!(g35.inherited_weapon_delta, 0);
        assert_eq!(g35.special_size_mod, 4);
        assert_eq!(g35.resolved_maneuver_mod, 5); // 1*4 + 1
        assert_eq!(g35.total_check_bonus, 6 + 4 + 4 + 5);

        let gpf1 = evaluate_maneuver_check(ContestLens::Pf1CmbCmd, &grapple_replace);
        assert_eq!(
            gpf1.legality,
            ManeuverLegality::Blocked(ManeuverBlockReason::RequiresStandardAction)
        );
        assert_eq!(gpf1.inherited_weapon_delta, 0);
        assert_eq!(gpf1.special_size_mod, 1);
        assert_eq!(gpf1.resolved_maneuver_mod, 3); // 1*2 + 1
        assert_eq!(gpf1.total_check_bonus, 6 + 4 + 1 + 3);

        // 2. Sunder as MeleeAttackReplacement:
        //    - 3.5e: BLOCKED (RequiresStandardAction)
        //    - PF1: ALLOWED (ReplaceMeleeAttack) AND inherits +4 weapon_attack_delta!
        let sunder_replace = ManeuverCheckInput {
            maneuver: CombatManeuverKind::Sunder,
            requested_slot: ActionSlotQuery::MeleeAttackReplacement,
            bab: 6,
            ability_mod: 4,
            size: CreatureSize::Medium,
            maneuver_mod: ManeuverMod::new(2, 0),
            weapon_attack_delta: 4,
            misc_bonus: 0,
            target_conditions: TargetConditionState::new(),
        };
        let s35 = evaluate_maneuver_check(ContestLens::Dnd35Opposed, &sunder_replace);
        assert_eq!(
            s35.legality,
            ManeuverLegality::Blocked(ManeuverBlockReason::RequiresStandardAction)
        );
        assert_eq!(s35.inherited_weapon_delta, 4);
        assert_eq!(s35.resolved_maneuver_mod, 8); // 2*4

        let spf1 = evaluate_maneuver_check(ContestLens::Pf1CmbCmd, &sunder_replace);
        assert_eq!(spf1.legality, ManeuverLegality::Allowed);
        assert_eq!(spf1.inherited_weapon_delta, 4);
        assert_eq!(spf1.resolved_maneuver_mod, 4); // 2*2
        assert_eq!(spf1.total_check_bonus, 6 + 4 + 4 + 4);

        // 3. Disarm inherits weapon_attack_delta; BullRush is BodyOnly (ignores weapon_attack_delta)
        let disarm = ManeuverCheckInput {
            maneuver: CombatManeuverKind::Disarm,
            requested_slot: ActionSlotQuery::MeleeAttackReplacement,
            bab: 5,
            ability_mod: 3,
            size: CreatureSize::Medium,
            maneuver_mod: ManeuverMod::new(1, 0),
            weapon_attack_delta: 3,
            misc_bonus: 0,
            target_conditions: TargetConditionState::new(),
        };
        let dpf1 = evaluate_maneuver_check(ContestLens::Pf1CmbCmd, &disarm);
        assert_eq!(dpf1.legality, ManeuverLegality::Allowed);
        assert_eq!(dpf1.inherited_weapon_delta, 3);
        assert_eq!(dpf1.total_check_bonus, 5 + 3 + 2 + 3);

        let bull_rush = ManeuverCheckInput {
            maneuver: CombatManeuverKind::BullRush,
            requested_slot: ActionSlotQuery::StandardAction,
            bab: 5,
            ability_mod: 3,
            size: CreatureSize::Medium,
            maneuver_mod: ManeuverMod::new(1, 0),
            weapon_attack_delta: 3,
            misc_bonus: 0,
            target_conditions: TargetConditionState::new(),
        };
        let br_pf1 = evaluate_maneuver_check(ContestLens::Pf1CmbCmd, &bull_rush);
        assert_eq!(br_pf1.legality, ManeuverLegality::Allowed);
        assert_eq!(br_pf1.inherited_weapon_delta, 0);
        assert_eq!(br_pf1.total_check_bonus, 5 + 3 + 2);

        // 4. PF1 !target.has_condition(Prone) Trip guard blocks standing-up AoO re-trip loops!
        let trip_standing = ManeuverCheckInput {
            maneuver: CombatManeuverKind::Trip,
            requested_slot: ActionSlotQuery::MeleeAttackReplacement,
            bab: 5,
            ability_mod: 3,
            size: CreatureSize::Medium,
            maneuver_mod: ManeuverMod::new(1, 0),
            weapon_attack_delta: 2,
            misc_bonus: 0,
            target_conditions: TargetConditionState::new(),
        };
        let trip_ok = evaluate_maneuver_check(ContestLens::Pf1CmbCmd, &trip_standing);
        assert_eq!(trip_ok.legality, ManeuverLegality::Allowed);
        assert_eq!(trip_ok.inherited_weapon_delta, 2);

        let trip_prone = ManeuverCheckInput {
            target_conditions: TargetConditionState::new().with_condition("Prone"),
            ..trip_standing
        };
        let trip_blocked = evaluate_maneuver_check(ContestLens::Pf1CmbCmd, &trip_prone);
        assert_eq!(
            trip_blocked.legality,
            ManeuverLegality::Blocked(ManeuverBlockReason::TargetAlreadyProne)
        );
    }

    #[test]
    fn cmd_concentration_and_dr_closure_project_accurately() {
        let def = evaluate_maneuver_defense(
            ContestLens::Pf1CmbCmd,
            ManeuverDefenseInput {
                bab: 6,
                str_mod: 3,
                dex_mod: 2,
                size: CreatureSize::Medium,
                deflection_bonus: 1,
                dodge_bonus: 1,
                misc_ac_cmd_bonus: 2,
                maneuver_defense_mod: ManeuverMod::new(1, 0),
            },
        );
        // 10 + 6 + 3 + 2 + 0 + 1 + 1 + 2 + 2 = 27; flat-footed drops +2 DEX and +1 Dodge -> 24
        assert_eq!(def.defense, 27);
        assert_eq!(def.flat_footed_defense, 24);

        assert_eq!(
            evaluate_concentration(ConcentrationLens::SkillOnDemand, 11, 5, 4, 2),
            13
        );
        assert_eq!(
            evaluate_concentration(ConcentrationLens::CasterCheck, 11, 5, 4, 2),
            11
        );

        let adamantine = BypassFormula::atom("adamantine");
        let empty = BTreeSet::new();
        assert!(!evaluate_dr_bypass(
            DrClosureLens::Dnd35Strict,
            &adamantine,
            &empty,
            4
        ));
        assert!(evaluate_dr_bypass(
            DrClosureLens::Pf1EnhancementClosure,
            &adamantine,
            &empty,
            4
        ));
    }
}
