//! 8-axis orthogonal `RuleLens` (`FrameLens` x `HorizonLens`).
//!
//! Pure tabletop lens vocabulary covering D&D 3.0e, D&D 3.5e, Pathfinder 1e Core,
//! and Pathfinder 1e Unchained. External extension lenses deserialize cleanly via
//! opaque [`LensId`] and [`CutId`] handles with zero hardcoding in `pcgen-core`.

use crate::abstract_values::BypassFormula;
use crate::coords::{CutId, LensId};
use crate::weapon_modes::DieSizeChart;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// Skill cut selection referencing a [`crate::facet_mask::CutSpec`] by opaque [`CutId`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(transparent)]
pub struct SkillCutLens {
    pub cut_id: CutId,
}

impl SkillCutLens {
    pub fn new(cut_id: impl Into<CutId>) -> Self {
        Self {
            cut_id: cut_id.into(),
        }
    }
}

/// Skill rank purchase and class-skill bonus model.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum SkillRankModel {
    /// D&D 3.0e / 3.5e: `4x` skill points at level 1, class max `TL + 3`, cross-class `0.5/pt`.
    #[default]
    Dnd35QuadFirst,
    /// Pathfinder 1e: `1:1` rank purchase, max `TL`, `+3` class skill bonus at `>= 1` rank.
    Pf1ClassBonus,
}

/// Character-level general feat cadence.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum FeatCadence {
    /// 3.0e / 3.5e: levels `1, 3, 6, 9, 12, 15, 18, ...`
    #[default]
    Every3Levels,
    /// Pathfinder 1e: every odd level (`1, 3, 5, 7, 9, 11, 13, 15, 17, 19, ...`)
    Every2Levels,
}

impl FeatCadence {
    /// True if advancing to `character_level` grants a general character feat slot.
    pub const fn grants_general_feat_at(self, character_level: u32) -> bool {
        if character_level == 0 {
            return false;
        }
        match self {
            Self::Every3Levels => character_level == 1 || character_level.is_multiple_of(3),
            Self::Every2Levels => character_level % 2 == 1,
        }
    }

    /// Cumulative number of general character feat slots earned by `character_level`.
    pub const fn general_feat_count(self, character_level: u32) -> u32 {
        if character_level == 0 {
            return 0;
        }
        match self {
            Self::Every3Levels => 1 + character_level / 3,
            Self::Every2Levels => character_level.div_ceil(2),
        }
    }
}

/// Favored class rule axis.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "snake_case")]
pub enum FavoredClassLens {
    /// D&D 3.0e / 3.5e multiclass XP penalty exemption.
    #[default]
    Dnd35XpPenalty,
    /// Pathfinder 1e favored class bonus (`allowed_count` = 1 standard, 2 for Half-Elf *Multitalented*).
    Pf1Bonus { allowed_count: u8 },
}

/// Prestige class base saving throw startup axis.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum PrCSaveLens {
    /// D&D 3.0e / 3.5e: Prestige classes use the same `2 + L/2` and `L/3` tables as base classes.
    #[default]
    SameAsBase,
    /// Pathfinder 1e: Prestige classes use reduced startup (`(L + 1) / 2` good, `(L + 1) / 3` poor).
    ReducedStartup,
}

/// Multiclass BAB and saving throw aggregation axis.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum AggLens {
    /// Standard tabular sum across classes.
    #[default]
    TabularPerClass,
    /// Unearthed Arcana / Pathfinder Unchained fractional BAB and save progression.
    FractionalUnified,
    /// Gestalt per-frame maximum across concurrent advancement tracks.
    GestaltFrameMax,
}

/// Canonical tabletop combat maneuver kinds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CombatManeuverKind {
    BullRush,
    DirtyTrick,
    Disarm,
    Drag,
    Grapple,
    Overrun,
    Reposition,
    Steal,
    Sunder,
    Trip,
}

/// Action-slot legality for a combat maneuver under [`ContestLens`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ManeuverSlotMode {
    /// May replace any single melee attack (iteratives, attacks of opportunity).
    ReplaceMeleeAttack,
    /// Requires a dedicated Standard Action.
    StandardAction,
}

/// Whether a combat maneuver inherits equipped melee weapon attack deltas.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ManeuverWeaponUsage {
    /// Inherits `combat.weapon[w].attack_delta`.
    InheritsWeaponDelta,
    /// Body/unarmed only (does not inherit held weapon bonuses).
    BodyOnly,
}

/// Resolved action-slot and guard rule for a single combat maneuver.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ManeuverActionRule {
    pub slot_mode: ManeuverSlotMode,
    pub weapon_usage: ManeuverWeaponUsage,
    /// When `true`, blocked if the target already has the `Prone` condition
    /// (prevents standing-up AoO re-trip loops).
    pub requires_target_not_prone: bool,
}

impl ManeuverActionRule {
    /// True if the target satisfies this maneuver's standing-condition guard.
    pub const fn is_target_eligible(self, target_is_prone: bool) -> bool {
        !(self.requires_target_not_prone && target_is_prone)
    }
}

/// Combat maneuver resolution axis (`pi_contest`).
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum ContestLens {
    /// D&D 3.0e / 3.5e opposed checks (`Disarm`, `Trip`, `Grapple` = `ReplaceMeleeAttack`;
    /// `Sunder` = `StandardAction`).
    #[default]
    Dnd35Opposed,
    /// Pathfinder 1e unified CMB vs CMD (`Disarm`, `Sunder`, `Trip` = `ReplaceMeleeAttack`;
    /// `Grapple` / `BullRush` / `Overrun` / `DirtyTrick` = `StandardAction`).
    Pf1CmbCmd,
}

impl ContestLens {
    /// Full action-slot, weapon-delta inheritance, and `!Prone` guard rule for `maneuver`.
    pub const fn maneuver_rule(self, maneuver: CombatManeuverKind) -> ManeuverActionRule {
        match (self, maneuver) {
            (Self::Dnd35Opposed, CombatManeuverKind::Disarm) => ManeuverActionRule {
                slot_mode: ManeuverSlotMode::ReplaceMeleeAttack,
                weapon_usage: ManeuverWeaponUsage::InheritsWeaponDelta,
                requires_target_not_prone: false,
            },
            (Self::Dnd35Opposed, CombatManeuverKind::Trip) => ManeuverActionRule {
                slot_mode: ManeuverSlotMode::ReplaceMeleeAttack,
                weapon_usage: ManeuverWeaponUsage::InheritsWeaponDelta,
                requires_target_not_prone: true,
            },
            (Self::Dnd35Opposed, CombatManeuverKind::Grapple) => ManeuverActionRule {
                slot_mode: ManeuverSlotMode::ReplaceMeleeAttack,
                weapon_usage: ManeuverWeaponUsage::BodyOnly,
                requires_target_not_prone: false,
            },
            (Self::Dnd35Opposed, CombatManeuverKind::Sunder) => ManeuverActionRule {
                slot_mode: ManeuverSlotMode::StandardAction,
                weapon_usage: ManeuverWeaponUsage::InheritsWeaponDelta,
                requires_target_not_prone: false,
            },
            (Self::Pf1CmbCmd, CombatManeuverKind::Disarm | CombatManeuverKind::Sunder) => {
                ManeuverActionRule {
                    slot_mode: ManeuverSlotMode::ReplaceMeleeAttack,
                    weapon_usage: ManeuverWeaponUsage::InheritsWeaponDelta,
                    requires_target_not_prone: false,
                }
            }
            (Self::Pf1CmbCmd, CombatManeuverKind::Trip) => ManeuverActionRule {
                slot_mode: ManeuverSlotMode::ReplaceMeleeAttack,
                weapon_usage: ManeuverWeaponUsage::InheritsWeaponDelta,
                requires_target_not_prone: true,
            },
            (Self::Pf1CmbCmd, CombatManeuverKind::Grapple)
            | (
                Self::Dnd35Opposed | Self::Pf1CmbCmd,
                CombatManeuverKind::BullRush
                | CombatManeuverKind::DirtyTrick
                | CombatManeuverKind::Drag
                | CombatManeuverKind::Overrun
                | CombatManeuverKind::Reposition
                | CombatManeuverKind::Steal,
            ) => ManeuverActionRule {
                slot_mode: ManeuverSlotMode::StandardAction,
                weapon_usage: ManeuverWeaponUsage::BodyOnly,
                requires_target_not_prone: false,
            },
        }
    }

    /// Convenience accessor for a maneuver's [`ManeuverSlotMode`].
    pub const fn slot_mode(self, maneuver: CombatManeuverKind) -> ManeuverSlotMode {
        self.maneuver_rule(maneuver).slot_mode
    }
}

/// Critical threat-range doubling stacking axis.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum CritStackLens {
    /// D&D 3.5e / PF1 RAW: threat doublers (*Keen*, *Improved Critical*) do not stack.
    #[default]
    NonStacking,
    /// D&D 3.0e / additive d20 stacking: multiple doublers combine via [`crate::abstract_values::D20Mult`].
    AdditiveD20Mult,
}

impl CritStackLens {
    pub const fn allows_stacking(self) -> bool {
        matches!(self, Self::AdditiveD20Mult)
    }
}

/// Concentration check mechanics axis.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum ConcentrationLens {
    /// D&D 3.0e / 3.5e: Concentration is a CON-based skill check.
    #[default]
    SkillOnDemand,
    /// Pathfinder 1e: `d20 + caster_level + casting_ability_mod` check.
    CasterCheck,
}

/// Damage-reduction enhancement bonus closure axis.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum DrClosureLens {
    /// D&D 3.5e strict: `+1` bypasses `magic`, `+6` bypasses `epic` (no material/alignment closure).
    #[default]
    Dnd35Strict,
    /// Pathfinder 1e enhancement closure: `+1` magic, `+3` cold_iron/silver,
    /// `+4` adamantine, `+5` good/evil/lawful/chaotic, `+6` epic.
    Pf1EnhancementClosure,
}

impl DrClosureLens {
    /// Return all DR bypass atoms implied solely by a weapon's `enhancement_bonus`.
    pub fn implied_bypass_atoms(self, enhancement_bonus: i32) -> Vec<&'static str> {
        let mut atoms = Vec::new();
        if enhancement_bonus >= 1 {
            atoms.push("magic");
        }
        if matches!(self, Self::Pf1EnhancementClosure) {
            if enhancement_bonus >= 3 {
                atoms.push("cold_iron");
                atoms.push("silver");
            }
            if enhancement_bonus >= 4 {
                atoms.push("adamantine");
            }
            if enhancement_bonus >= 5 {
                atoms.push("good");
                atoms.push("evil");
                atoms.push("lawful");
                atoms.push("chaotic");
            }
        }
        if enhancement_bonus >= 6 {
            atoms.push("epic");
        }
        atoms
    }

    /// Evaluate whether a weapon with `base_traits` and `enhancement_bonus` bypasses `formula`.
    pub fn is_bypassed(
        self,
        formula: &BypassFormula,
        base_traits: &BTreeSet<String>,
        enhancement_bonus: i32,
    ) -> bool {
        let mut effective: BTreeSet<String> =
            base_traits.iter().map(|t| t.to_ascii_lowercase()).collect();
        for atom in self.implied_bypass_atoms(enhancement_bonus) {
            effective.insert(atom.to_string());
        }
        formula.is_bypassed_by(&effective)
    }
}

/// Per-level advancement frame rules (`FrameLens[t]`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub struct FrameLens {
    pub skill_rank_model: SkillRankModel,
    pub favored_class: FavoredClassLens,
    pub prc_save: PrCSaveLens,
}

/// Encounter-wide / sheet-wide projection and combat resolution rules (`HorizonLens`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct HorizonLens {
    pub skill_cut: SkillCutLens,
    pub feat_cadence: FeatCadence,
    pub aggregation: AggLens,
    pub contest: ContestLens,
    pub crit_stack: CritStackLens,
    pub die_size_chart: DieSizeChart,
    pub concentration: ConcentrationLens,
    pub dr_closure: DrClosureLens,
}

impl Default for HorizonLens {
    fn default() -> Self {
        Self::dnd35()
    }
}

impl HorizonLens {
    pub fn dnd30() -> Self {
        Self {
            skill_cut: SkillCutLens::new("dnd30"),
            feat_cadence: FeatCadence::Every3Levels,
            aggregation: AggLens::TabularPerClass,
            contest: ContestLens::Dnd35Opposed,
            crit_stack: CritStackLens::AdditiveD20Mult,
            die_size_chart: DieSizeChart::Dnd35Dmg,
            concentration: ConcentrationLens::SkillOnDemand,
            dr_closure: DrClosureLens::Dnd35Strict,
        }
    }

    pub fn dnd35() -> Self {
        Self {
            skill_cut: SkillCutLens::new("dnd35"),
            feat_cadence: FeatCadence::Every3Levels,
            aggregation: AggLens::TabularPerClass,
            contest: ContestLens::Dnd35Opposed,
            crit_stack: CritStackLens::NonStacking,
            die_size_chart: DieSizeChart::Dnd35Dmg,
            concentration: ConcentrationLens::SkillOnDemand,
            dr_closure: DrClosureLens::Dnd35Strict,
        }
    }

    pub fn pf1_core() -> Self {
        Self {
            skill_cut: SkillCutLens::new("pf1_core"),
            feat_cadence: FeatCadence::Every2Levels,
            aggregation: AggLens::TabularPerClass,
            contest: ContestLens::Pf1CmbCmd,
            crit_stack: CritStackLens::NonStacking,
            die_size_chart: DieSizeChart::Pf1Unified2015,
            concentration: ConcentrationLens::CasterCheck,
            dr_closure: DrClosureLens::Pf1EnhancementClosure,
        }
    }

    pub fn pf1_unchained() -> Self {
        Self {
            skill_cut: SkillCutLens::new("pf1_unchained"),
            feat_cadence: FeatCadence::Every2Levels,
            aggregation: AggLens::FractionalUnified,
            contest: ContestLens::Pf1CmbCmd,
            crit_stack: CritStackLens::NonStacking,
            die_size_chart: DieSizeChart::Pf1Unified2015,
            concentration: ConcentrationLens::CasterCheck,
            dr_closure: DrClosureLens::Pf1EnhancementClosure,
        }
    }
}

/// Complete 8-axis orthogonal ruleset projection tuple (`FrameLens` + `HorizonLens`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct RuleLens {
    pub id: LensId,
    pub frame: FrameLens,
    pub horizon: HorizonLens,
}

impl Default for RuleLens {
    fn default() -> Self {
        Self::dnd35()
    }
}

impl RuleLens {
    pub fn dnd30() -> Self {
        Self {
            id: LensId::new("dnd30"),
            frame: FrameLens {
                skill_rank_model: SkillRankModel::Dnd35QuadFirst,
                favored_class: FavoredClassLens::Dnd35XpPenalty,
                prc_save: PrCSaveLens::SameAsBase,
            },
            horizon: HorizonLens::dnd30(),
        }
    }

    pub fn dnd35() -> Self {
        Self {
            id: LensId::new("dnd35"),
            frame: FrameLens {
                skill_rank_model: SkillRankModel::Dnd35QuadFirst,
                favored_class: FavoredClassLens::Dnd35XpPenalty,
                prc_save: PrCSaveLens::SameAsBase,
            },
            horizon: HorizonLens::dnd35(),
        }
    }

    pub fn pf1_core() -> Self {
        Self {
            id: LensId::new("pf1_core"),
            frame: FrameLens {
                skill_rank_model: SkillRankModel::Pf1ClassBonus,
                favored_class: FavoredClassLens::Pf1Bonus { allowed_count: 1 },
                prc_save: PrCSaveLens::ReducedStartup,
            },
            horizon: HorizonLens::pf1_core(),
        }
    }

    pub fn pf1_unchained() -> Self {
        Self {
            id: LensId::new("pf1_unchained"),
            frame: FrameLens {
                skill_rank_model: SkillRankModel::Pf1ClassBonus,
                favored_class: FavoredClassLens::Pf1Bonus { allowed_count: 1 },
                prc_save: PrCSaveLens::ReducedStartup,
            },
            horizon: HorizonLens::pf1_unchained(),
        }
    }

    /// Return a copy of this `RuleLens` with an optional per-character [`HorizonLens`] override.
    pub fn with_horizon_override(&self, character_override: Option<&HorizonLens>) -> Self {
        Self {
            id: self.id.clone(),
            frame: self.frame,
            horizon: resolve_horizon_lens(&self.horizon, character_override).clone(),
        }
    }
}

/// Resolve the effective [`HorizonLens`] for a character (including mixed-edition
/// characters whose advancement frames span multiple [`FrameLens`] dialects).
///
/// Locked-in v8 precedence:
/// 1. Explicit per-character override (e.g. from `/build`), when present;
/// 2. Otherwise the active campaign profile's [`HorizonLens`].
pub fn resolve_horizon_lens<'a>(
    campaign_default: &'a HorizonLens,
    character_override: Option<&'a HorizonLens>,
) -> &'a HorizonLens {
    match character_override {
        Some(override_lens) => override_lens,
        None => campaign_default,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn contest_lens_captures_35_vs_pf1_grapple_sunder_flip_and_trip_prone_guard() {
        // 3.5e: Grapple = ReplaceMeleeAttack, Sunder = StandardAction
        assert_eq!(
            ContestLens::Dnd35Opposed.slot_mode(CombatManeuverKind::Grapple),
            ManeuverSlotMode::ReplaceMeleeAttack
        );
        assert_eq!(
            ContestLens::Dnd35Opposed.slot_mode(CombatManeuverKind::Sunder),
            ManeuverSlotMode::StandardAction
        );

        // PF1: Sunder = ReplaceMeleeAttack, Grapple = StandardAction (BodyOnly)
        let pf1_sunder = ContestLens::Pf1CmbCmd.maneuver_rule(CombatManeuverKind::Sunder);
        assert_eq!(pf1_sunder.slot_mode, ManeuverSlotMode::ReplaceMeleeAttack);
        assert_eq!(
            pf1_sunder.weapon_usage,
            ManeuverWeaponUsage::InheritsWeaponDelta
        );

        let pf1_grapple = ContestLens::Pf1CmbCmd.maneuver_rule(CombatManeuverKind::Grapple);
        assert_eq!(pf1_grapple.slot_mode, ManeuverSlotMode::StandardAction);
        assert_eq!(pf1_grapple.weapon_usage, ManeuverWeaponUsage::BodyOnly);

        // Trip carries !Prone guard in both editions (blocks standing-up AoO re-trip loops)
        let pf1_trip = ContestLens::Pf1CmbCmd.maneuver_rule(CombatManeuverKind::Trip);
        assert_eq!(pf1_trip.slot_mode, ManeuverSlotMode::ReplaceMeleeAttack);
        assert!(pf1_trip.requires_target_not_prone);
        assert!(pf1_trip.is_target_eligible(false));
        assert!(!pf1_trip.is_target_eligible(true));

        let dnd35_trip = ContestLens::Dnd35Opposed.maneuver_rule(CombatManeuverKind::Trip);
        assert!(dnd35_trip.requires_target_not_prone);
        assert!(!dnd35_trip.is_target_eligible(true));
    }

    #[test]
    fn feat_cadence_counts_match_35_and_pf1() {
        assert_eq!(FeatCadence::Every3Levels.general_feat_count(1), 1);
        assert_eq!(FeatCadence::Every3Levels.general_feat_count(3), 2);
        assert_eq!(FeatCadence::Every3Levels.general_feat_count(5), 2);
        assert_eq!(FeatCadence::Every3Levels.general_feat_count(6), 3);
        assert!(FeatCadence::Every3Levels.grants_general_feat_at(1));
        assert!(!FeatCadence::Every3Levels.grants_general_feat_at(5));
        assert!(FeatCadence::Every3Levels.grants_general_feat_at(6));

        assert_eq!(FeatCadence::Every2Levels.general_feat_count(1), 1);
        assert_eq!(FeatCadence::Every2Levels.general_feat_count(3), 2);
        assert_eq!(FeatCadence::Every2Levels.general_feat_count(5), 3);
        assert_eq!(FeatCadence::Every2Levels.general_feat_count(20), 10);
        assert!(FeatCadence::Every2Levels.grants_general_feat_at(5));
        assert!(!FeatCadence::Every2Levels.grants_general_feat_at(6));
    }

    #[test]
    fn dr_closure_lens_distinguishes_35_strict_and_pf1_enhancement() {
        let cold_iron_good = BypassFormula::All(vec![
            BypassFormula::atom("cold_iron"),
            BypassFormula::atom("good"),
        ]);
        let empty_traits = BTreeSet::new();

        // +5 weapon bypasses Cold Iron AND Good under PF1 closure, but NOT under 3.5e strict
        assert!(DrClosureLens::Pf1EnhancementClosure.is_bypassed(
            &cold_iron_good,
            &empty_traits,
            5
        ));
        assert!(!DrClosureLens::Dnd35Strict.is_bypassed(&cold_iron_good, &empty_traits, 5));

        // +3 weapon bypasses Cold Iron & Silver under PF1, but not Good
        assert!(DrClosureLens::Pf1EnhancementClosure.is_bypassed(
            &BypassFormula::atom("silver"),
            &empty_traits,
            3
        ));
        assert!(!DrClosureLens::Pf1EnhancementClosure.is_bypassed(
            &cold_iron_good,
            &empty_traits,
            3
        ));
    }

    #[test]
    fn mixed_level_horizon_lens_defaults_to_campaign_with_character_override() {
        let campaign = HorizonLens::dnd35();
        let override_pf1 = HorizonLens::pf1_core();

        assert_eq!(resolve_horizon_lens(&campaign, None), &campaign);
        assert_eq!(
            resolve_horizon_lens(&campaign, Some(&override_pf1)),
            &override_pf1
        );

        let mixed = RuleLens::dnd35().with_horizon_override(Some(&override_pf1));
        assert_eq!(mixed.frame.skill_rank_model, SkillRankModel::Dnd35QuadFirst);
        assert_eq!(mixed.horizon, override_pf1);
    }
}
