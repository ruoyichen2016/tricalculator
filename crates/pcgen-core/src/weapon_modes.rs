//! Multi-modal weapon specifications, wield topology, and 4-step base-die calculus.
//!
//! Represents weapons natively with all legal usage modes (`MeleeOneHanded`,
//! `MeleeTwoHanded`, `MeleeDouble`, `Thrown`, `Projectile`) so off-turn reactions
//! (e.g. *Opportune Parry*) and delivery-scoped features (e.g. *Finesse Training*
//! filtering on `AttackDelivery::Melee`) evaluate directly without blueprint cloning
//! or off-turn item swapping.

use crate::abstract_values::{CritProfile, D20Mult, DiceTerm};
use serde::{Deserialize, Serialize};

/// Action required to draw a thrown weapon before each attack.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum DrawAction {
    /// Standard thrown weapon draw (Move action unless *Quick Draw*).
    #[default]
    MoveUnlessQuickDraw,
    /// Drawn as a free action like ammunition (e.g. Shuriken).
    FreeLikeAmmo,
}

/// Physical location / recovery state of a thrown weapon after an attack.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum PostThrowState {
    /// Remains at the target square until retrieved.
    #[default]
    DroppedAtTarget,
    /// Returns to the thrower at the start of their next turn (*Returning*).
    ReturnNextTurnStart,
    /// Returns immediately after each attack (*Blinkback Belt* / *Ricochet Toss*).
    ImmediateReturn,
}

/// Statistics for one end of a double weapon (e.g. Quarterstaff, Gnome Hooked Hammer).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct DoubleWeaponEnd {
    pub label: String,
    pub base_damage: DiceTerm,
    pub crit_profile: CritProfile,
    pub crit_multiplier: D20Mult,
    pub damage_types: Vec<String>,
    pub counts_as_light: bool,
}

/// Delivery channel used for a single attack roll.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AttackDelivery {
    Melee,
    Thrown,
    Projectile,
}

/// One legal physical usage mode of a multi-modal [`WeaponSpec`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "snake_case")]
pub enum WeaponUsageMode {
    MeleeOneHanded,
    MeleeTwoHanded {
        /// `false` for Light weapons, Rapier, Whip (denies `1.5x STR` and `+50%` Power Attack).
        two_hand_power_eligible: bool,
    },
    MeleeDouble {
        end_a: DoubleWeaponEnd,
        end_b: DoubleWeaponEnd,
    },
    Thrown {
        range_increment: u32,
        draw_action: DrawAction,
        post_throw_state: PostThrowState,
    },
    Projectile {
        range_increment: u32,
        composite_cap: Option<i32>,
    },
}

impl WeaponUsageMode {
    /// Attack delivery category for this usage mode.
    pub const fn delivery(&self) -> AttackDelivery {
        match self {
            Self::MeleeOneHanded | Self::MeleeTwoHanded { .. } | Self::MeleeDouble { .. } => {
                AttackDelivery::Melee
            }
            Self::Thrown { .. } => AttackDelivery::Thrown,
            Self::Projectile { .. } => AttackDelivery::Projectile,
        }
    }

    /// True if wielding in this mode grants two-handed `1.5x STR` and `+50%` Power Attack.
    pub const fn is_two_hand_power_eligible(&self) -> bool {
        match self {
            Self::MeleeTwoHanded {
                two_hand_power_eligible,
            } => *two_hand_power_eligible,
            Self::MeleeOneHanded
            | Self::MeleeDouble { .. }
            | Self::Thrown { .. }
            | Self::Projectile { .. } => false,
        }
    }
}

/// Multi-modal weapon specification holding all legal usage modes on a single record.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct WeaponSpec {
    pub id: String,
    pub name: String,
    pub base_damage: DiceTerm,
    pub base_size: CreatureSize,
    pub crit_profile: CritProfile,
    pub crit_multiplier: D20Mult,
    pub is_light: bool,
    pub is_finesseable: bool,
    pub damage_types: Vec<String>,
    pub modes: Vec<WeaponUsageMode>,
}

impl WeaponSpec {
    /// True if this weapon supports at least one mode with the requested [`AttackDelivery`].
    pub fn supports_delivery(&self, delivery: AttackDelivery) -> bool {
        self.modes.iter().any(|mode| mode.delivery() == delivery)
    }

    /// Return the `MeleeOneHanded` mode if supported (e.g. for off-turn *Opportune Parry*).
    pub fn melee_one_handed_mode(&self) -> Option<&WeaponUsageMode> {
        self.modes
            .iter()
            .find(|mode| matches!(mode, WeaponUsageMode::MeleeOneHanded))
    }

    /// Return the first `Thrown` usage mode if supported.
    pub fn thrown_mode(&self) -> Option<&WeaponUsageMode> {
        self.modes
            .iter()
            .find(|mode| matches!(mode, WeaponUsageMode::Thrown { .. }))
    }

    /// True if this weapon has a two-handed mode eligible for `1.5x STR` / `+50%` Power Attack.
    /// Light weapons are never eligible even if gripped with two hands.
    pub fn two_hand_power_eligible(&self) -> bool {
        if self.is_light {
            return false;
        }
        self.modes
            .iter()
            .any(WeaponUsageMode::is_two_hand_power_eligible)
    }
}

/// Active hand/shield grip configuration on a creature's turn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(tag = "topology", rename_all = "snake_case")]
pub enum WieldTopology {
    #[default]
    OneHanded,
    TwoHanded,
    TwoWeaponFighting,
    DoubleWeaponTwf,
    BucklerSharedHand {
        suppress_shield_ac_until_next_turn: bool,
        unhindering: bool,
    },
    ShieldBashOffHand {
        retain_shield_ac: bool,
    },
}

impl WieldTopology {
    /// True if the active topology currently suppresses the wielded shield/buckler AC bonus.
    pub const fn shield_ac_suppressed(self) -> bool {
        match self {
            Self::BucklerSharedHand {
                suppress_shield_ac_until_next_turn,
                unhindering,
            } => suppress_shield_ac_until_next_turn && !unhindering,
            Self::ShieldBashOffHand { retain_shield_ac } => !retain_shield_ac,
            Self::OneHanded | Self::TwoHanded | Self::TwoWeaponFighting | Self::DoubleWeaponTwf => {
                false
            }
        }
    }

    /// True if this topology uses a two-handed grip on the primary weapon.
    pub const fn is_two_handed_grip(self) -> bool {
        matches!(self, Self::TwoHanded)
    }

    /// True if this topology incurs two-weapon fighting attack structure.
    pub const fn is_two_weapon_fighting(self) -> bool {
        matches!(
            self,
            Self::TwoWeaponFighting | Self::DoubleWeaponTwf | Self::ShieldBashOffHand { .. }
        )
    }
}

/// Weapon damage die-size progression chart axis (`pi_die_chart`).
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum DieSizeChart {
    /// D&D 3.5e DMG Table 2-2 / 2-3 size-scaling progression.
    #[default]
    Dnd35Dmg,
    /// Paizo 2015 FAQ Unified Damage Dice Progression Chart.
    Pf1Unified2015,
}

/// Canonical 9-step d20 creature size ladder (`Fine` through `Colossal`).
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum CreatureSize {
    Fine,
    Diminutive,
    Tiny,
    Small,
    #[default]
    Medium,
    Large,
    Huge,
    Gargantuan,
    Colossal,
}

impl CreatureSize {
    /// Zero-based size rank (`Fine = 0`, `Medium = 4`, `Colossal = 8`).
    pub const fn step_index(self) -> i32 {
        match self {
            Self::Fine => 0,
            Self::Diminutive => 1,
            Self::Tiny => 2,
            Self::Small => 3,
            Self::Medium => 4,
            Self::Large => 5,
            Self::Huge => 6,
            Self::Gargantuan => 7,
            Self::Colossal => 8,
        }
    }

    /// Convert an integer rank to a [`CreatureSize`], clamping to `[Fine, Colossal]`.
    pub const fn from_step_index(index: i32) -> Self {
        match index {
            i if i <= 0 => Self::Fine,
            1 => Self::Diminutive,
            2 => Self::Tiny,
            3 => Self::Small,
            4 => Self::Medium,
            5 => Self::Large,
            6 => Self::Huge,
            7 => Self::Gargantuan,
            _ => Self::Colossal,
        }
    }

    /// Shift size by `delta` categories, clamping at `Fine` and `Colossal`.
    pub const fn shift(self, delta: i32) -> Self {
        Self::from_step_index(self.step_index().saturating_add(delta))
    }

    /// Parse a canonical size name or single-letter abbreviation.
    pub fn parse_name(text: &str) -> Option<Self> {
        match text.trim().to_ascii_lowercase().as_str() {
            "f" | "fine" => Some(Self::Fine),
            "d" | "diminutive" => Some(Self::Diminutive),
            "t" | "tiny" => Some(Self::Tiny),
            "s" | "small" => Some(Self::Small),
            "m" | "medium" => Some(Self::Medium),
            "l" | "large" => Some(Self::Large),
            "h" | "huge" => Some(Self::Huge),
            "g" | "gargantuan" => Some(Self::Gargantuan),
            "c" | "colossal" => Some(Self::Colossal),
            _ => None,
        }
    }
}

/// Step 1 physical size state resolving `[Polymorph]` priority over non-polymorph
/// size buffs and supporting oversized/undersized weapon offsets (e.g. *Titan Mauler*).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub struct RealSize {
    pub base_size: CreatureSize,
    /// Active `[Polymorph]` target size; suppresses `non_polymorph_delta` when `Some`.
    pub polymorph_size: Option<CreatureSize>,
    /// Non-polymorph physical size delta (e.g. *Enlarge Person* `+1`, *Reduce Person* `-1`).
    pub non_polymorph_delta: i32,
    /// Oversized/undersized weapon offset relative to `creature_size` (e.g. *Titan Mauler* `+1`).
    pub weapon_size_offset: i32,
}

impl RealSize {
    pub const fn new(
        base_size: CreatureSize,
        polymorph_size: Option<CreatureSize>,
        non_polymorph_delta: i32,
        weapon_size_offset: i32,
    ) -> Self {
        Self {
            base_size,
            polymorph_size,
            non_polymorph_delta,
            weapon_size_offset,
        }
    }

    /// Effective real creature size (`[Polymorph]` suppresses non-polymorph size changes).
    pub const fn creature_size(self) -> CreatureSize {
        match self.polymorph_size {
            Some(poly) => poly,
            None => self.base_size.shift(self.non_polymorph_delta),
        }
    }

    /// Effective real weapon size (`creature_size` shifted by `weapon_size_offset`).
    pub const fn weapon_size(self) -> CreatureSize {
        self.creature_size().shift(self.weapon_size_offset)
    }
}

/// Non-stacking effective (virtual) size changes (e.g. *Impact* / *Lead Blades* `+1`,
/// *Strong Jaw* / *Bashing* `+2`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub struct VirtualSize {
    pub max_pos_virtual: u32,
    pub max_neg_virtual: u32,
}

impl VirtualSize {
    pub const NONE: Self = Self {
        max_pos_virtual: 0,
        max_neg_virtual: 0,
    };

    pub const fn new(max_pos_virtual: u32, max_neg_virtual: u32) -> Self {
        Self {
            max_pos_virtual,
            max_neg_virtual,
        }
    }

    /// Collapse an iterator of signed virtual size deltas using non-stacking max magnitude.
    pub fn from_deltas(deltas: impl IntoIterator<Item = i32>) -> Self {
        let mut max_pos = 0u32;
        let mut max_neg = 0u32;
        for delta in deltas {
            if delta > 0 {
                let mag = delta as u32;
                if mag > max_pos {
                    max_pos = mag;
                }
            } else if delta < 0 {
                let mag = delta.unsigned_abs();
                if mag > max_neg {
                    max_neg = mag;
                }
            }
        }
        Self {
            max_pos_virtual: max_pos,
            max_neg_virtual: max_neg,
        }
    }

    /// Net virtual size step delta: `max_pos_virtual - max_neg_virtual`.
    pub const fn delta(self) -> i32 {
        let pos = if self.max_pos_virtual > i32::MAX as u32 {
            i32::MAX
        } else {
            self.max_pos_virtual as i32
        };
        let neg = if self.max_neg_virtual > i32::MAX as u32 {
            i32::MAX
        } else {
            self.max_neg_virtual as i32
        };
        pos.saturating_sub(neg)
    }
}

/// Complete specification for the exact 4-step weapon base-die calculus:
/// 1. Resolve `(real_creature_size, real_weapon_size)` from `real_size`;
/// 2. Step `natural_die` from `natural_base_size` to `real_weapon_size` along `chart`;
/// 3. Take `max_expected(natural_at_real_weapon_size, sacred_at_real_creature_size)`;
/// 4. Step by `virtual_size.delta()` along `chart`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct BaseDieSpec {
    pub natural_die: DiceTerm,
    pub natural_base_size: CreatureSize,
    /// Optional *Sacred Weapon* / *Focused Weapon* replacement die (given at `sacred_base_size`).
    pub sacred_weapon_die: Option<DiceTerm>,
    pub sacred_base_size: CreatureSize,
    pub real_size: RealSize,
    pub virtual_size: VirtualSize,
    pub chart: DieSizeChart,
}

impl BaseDieSpec {
    /// Execute all 4 steps and return the final effective base damage [`DiceTerm`].
    pub fn resolve(self) -> DiceTerm {
        let real_creature_size = self.real_size.creature_size();
        let real_weapon_size = self.real_size.weapon_size();

        let natural_stepped = step_damage_die(
            self.natural_die,
            self.natural_base_size,
            real_weapon_size,
            self.chart,
        );

        let (chosen_die, chosen_size) = match self.sacred_weapon_die {
            Some(sacred_base) => {
                let sacred_stepped = step_damage_die(
                    sacred_base,
                    self.sacred_base_size,
                    real_creature_size,
                    self.chart,
                );
                if sacred_stepped.expected_value() > natural_stepped.expected_value() {
                    (sacred_stepped, real_creature_size)
                } else {
                    (natural_stepped, real_weapon_size)
                }
            }
            None => (natural_stepped, real_weapon_size),
        };

        step_damage_die_by_delta(
            chosen_die,
            chosen_size,
            self.virtual_size.delta(),
            self.chart,
        )
    }
}

/// Paizo 2015 FAQ Unified Damage Dice Progression Chart (`(count, sides)`).
const PF1_UNIFIED_CHART: &[(u32, u32)] = &[
    (1, 1),
    (1, 2),
    (1, 3),
    (1, 4),
    (1, 6),
    (1, 8),
    (1, 10),
    (2, 6),
    (2, 8),
    (3, 6),
    (3, 8),
    (4, 6),
    (4, 8),
    (6, 6),
    (6, 8),
    (8, 6),
    (8, 8),
    (12, 6),
    (12, 8),
    (16, 6),
    (16, 8),
];

fn normalize_to_unified_index(die: DiceTerm) -> Option<usize> {
    let canonical = match (die.count, die.sides) {
        (1, 12) => (2, 6),
        (2, 4) => (1, 8),
        (2, 10) => (2, 8),
        other => other,
    };
    PF1_UNIFIED_CHART
        .iter()
        .position(|&entry| entry == canonical)
}

fn step_once_pf1(die: DiceTerm, current_size: CreatureSize, grow: bool) -> DiceTerm {
    // Special Paizo FAQ rule: 2d10 increases to 4d8 (or decreases to 2d8).
    if die.count == 2 && die.sides == 10 {
        return if grow {
            DiceTerm::new(4, 8, die.flat_attached)
        } else {
            DiceTerm::new(2, 8, die.flat_attached)
        };
    }

    let Some(idx) = normalize_to_unified_index(die) else {
        return die;
    };

    let next_idx = if grow {
        let small_or_less = current_size <= CreatureSize::Small;
        let die_le_1d6 = idx <= 4; // index 4 is (1, 6)
        let steps = if small_or_less || die_le_1d6 { 1 } else { 2 };
        let last = PF1_UNIFIED_CHART.len() - 1;
        let candidate = idx.saturating_add(steps);
        if candidate > last {
            last
        } else {
            candidate
        }
    } else {
        let med_or_less = current_size <= CreatureSize::Medium;
        let die_le_1d8 = idx <= 5; // index 5 is (1, 8)
        let steps = if med_or_less || die_le_1d8 { 1 } else { 2 };
        idx.saturating_sub(steps)
    };

    let (count, sides) = PF1_UNIFIED_CHART[next_idx];
    DiceTerm::new(count, sides, die.flat_attached)
}

fn step_once_dnd35(die: DiceTerm, grow: bool) -> DiceTerm {
    let next = if grow {
        match (die.count, die.sides) {
            (1, 1) => (1, 2),
            (1, 2) => (1, 3),
            (1, 3) => (1, 4),
            (1, 4) => (1, 6),
            (1, 6) => (1, 8),
            (1, 8) | (2, 4) => (2, 6),
            (1, 10) => (2, 8),
            (1, 12) | (2, 6) => (3, 6),
            (2, 8) => (3, 8),
            (2, 10) => (4, 8),
            (3, 6) => (4, 6),
            (3, 8) => (4, 8),
            (4, 6) => (6, 6),
            (4, 8) => (6, 8),
            (6, 6) => (8, 6),
            (6, 8) => (8, 8),
            (8, 6) => (12, 6),
            (8, 8) => (12, 8),
            (12, 6) => (16, 6),
            (12, 8) => (16, 8),
            other => other,
        }
    } else {
        match (die.count, die.sides) {
            (1, 2) => (1, 1),
            (1, 3) => (1, 2),
            (1, 4) => (1, 3),
            (1, 6) => (1, 4),
            (1, 8) | (2, 4) => (1, 6),
            (1, 10) => (1, 8),
            (1, 12) | (2, 6) => (1, 10),
            (2, 8) => (2, 6),
            (2, 10) => (2, 8),
            (3, 6) => (2, 6),
            (3, 8) => (2, 8),
            (4, 6) => (3, 6),
            (4, 8) => (3, 8),
            (6, 6) => (4, 6),
            (6, 8) => (4, 8),
            (8, 6) => (6, 6),
            (8, 8) => (6, 8),
            (12, 6) => (8, 6),
            (12, 8) => (8, 8),
            (16, 6) => (12, 6),
            (16, 8) => (12, 8),
            other => other,
        }
    };
    DiceTerm::new(next.0, next.1, die.flat_attached)
}

/// Step a weapon damage die from `from_size` to `to_size` along `chart`.
pub fn step_damage_die(
    die: DiceTerm,
    from_size: CreatureSize,
    to_size: CreatureSize,
    chart: DieSizeChart,
) -> DiceTerm {
    let delta = to_size.step_index() - from_size.step_index();
    step_damage_die_by_delta(die, from_size, delta, chart)
}

/// Step a weapon damage die starting at `start_size` by `delta` size categories along `chart`.
pub fn step_damage_die_by_delta(
    mut die: DiceTerm,
    mut size: CreatureSize,
    delta: i32,
    chart: DieSizeChart,
) -> DiceTerm {
    if delta == 0 {
        return die;
    }
    let grow = delta > 0;
    let steps = delta.unsigned_abs();
    for _ in 0..steps {
        die = match chart {
            DieSizeChart::Dnd35Dmg => step_once_dnd35(die, grow),
            DieSizeChart::Pf1Unified2015 => step_once_pf1(die, size, grow),
        };
        size = size.shift(if grow { 1 } else { -1 });
    }
    die
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn four_step_warpriest_enlarged_sacred_weapon_impact_dagger() {
        // Golden base-die test:
        // Enlarged Large Warpriest 1 with Impact Dagger:
        // 1d4 -> 1d6 (RealSize) -> 1d8 (Large Sacred Weapon) -> 2d6 (Impact VirtualSize)
        let spec = BaseDieSpec {
            natural_die: DiceTerm::dice_only(1, 4),
            natural_base_size: CreatureSize::Medium,
            sacred_weapon_die: Some(DiceTerm::dice_only(1, 6)),
            sacred_base_size: CreatureSize::Medium,
            real_size: RealSize::new(CreatureSize::Medium, None, 1, 0),
            virtual_size: VirtualSize::from_deltas([1]),
            chart: DieSizeChart::Pf1Unified2015,
        };
        assert_eq!(spec.resolve(), DiceTerm::dice_only(2, 6));
    }

    #[test]
    fn polymorph_suppresses_non_polymorph_real_size_buffs() {
        let size = RealSize::new(CreatureSize::Medium, Some(CreatureSize::Large), 2, 0);
        assert_eq!(size.creature_size(), CreatureSize::Large);
        assert_eq!(size.weapon_size(), CreatureSize::Large);

        // Titan Mauler oversized weapon (+1) stacks on top of real creature size
        let titan = RealSize::new(CreatureSize::Medium, None, 0, 1);
        assert_eq!(titan.creature_size(), CreatureSize::Medium);
        assert_eq!(titan.weapon_size(), CreatureSize::Large);
    }

    #[test]
    fn virtual_size_does_not_stack_same_sign_modifiers() {
        // Impact (+1) + Lead Blades (+1) => +1 (non-stacking); Strong Jaw (+2) => +2
        let vs1 = VirtualSize::from_deltas([1, 1]);
        assert_eq!(vs1.delta(), 1);
        let vs2 = VirtualSize::from_deltas([1, 2, -1]);
        assert_eq!(vs2.max_pos_virtual, 2);
        assert_eq!(vs2.max_neg_virtual, 1);
        assert_eq!(vs2.delta(), 1);
    }

    #[test]
    fn die_size_charts_capture_35_vs_pf1_small_1d8_difference() {
        // Small 1d8 -> Medium:
        // PF1 2015 FAQ: starting size <= Small moves 1 step -> 1d10.
        // 3.5e DMG Table 2-2: 1d8 -> 2d6.
        let d8 = DiceTerm::dice_only(1, 8);
        assert_eq!(
            step_damage_die(
                d8,
                CreatureSize::Small,
                CreatureSize::Medium,
                DieSizeChart::Pf1Unified2015
            ),
            DiceTerm::dice_only(1, 10)
        );
        assert_eq!(
            step_damage_die(
                d8,
                CreatureSize::Small,
                CreatureSize::Medium,
                DieSizeChart::Dnd35Dmg
            ),
            DiceTerm::dice_only(2, 6)
        );
    }

    #[test]
    fn multi_modal_dagger_and_rapier_two_hand_power_rules() {
        let dagger = WeaponSpec {
            id: "dagger".to_string(),
            name: "Dagger".to_string(),
            base_damage: DiceTerm::dice_only(1, 4),
            base_size: CreatureSize::Medium,
            crit_profile: CritProfile::new(2, 0, 0),
            crit_multiplier: D20Mult::DOUBLE,
            is_light: true,
            is_finesseable: true,
            damage_types: vec!["piercing".to_string(), "slashing".to_string()],
            modes: vec![
                WeaponUsageMode::MeleeOneHanded,
                WeaponUsageMode::Thrown {
                    range_increment: 10,
                    draw_action: DrawAction::MoveUnlessQuickDraw,
                    post_throw_state: PostThrowState::ImmediateReturn,
                },
            ],
        };
        assert!(dagger.supports_delivery(AttackDelivery::Melee));
        assert!(dagger.supports_delivery(AttackDelivery::Thrown));
        assert!(!dagger.supports_delivery(AttackDelivery::Projectile));
        assert!(dagger.melee_one_handed_mode().is_some());
        assert!(!dagger.two_hand_power_eligible());

        // Rapier can be gripped in two hands but denies 1.5x STR / +50% Power Attack
        let rapier = WeaponSpec {
            id: "rapier".to_string(),
            name: "Rapier".to_string(),
            base_damage: DiceTerm::dice_only(1, 6),
            base_size: CreatureSize::Medium,
            crit_profile: CritProfile::new(3, 0, 0),
            crit_multiplier: D20Mult::DOUBLE,
            is_light: false,
            is_finesseable: true,
            damage_types: vec!["piercing".to_string()],
            modes: vec![
                WeaponUsageMode::MeleeOneHanded,
                WeaponUsageMode::MeleeTwoHanded {
                    two_hand_power_eligible: false,
                },
            ],
        };
        assert!(!rapier.two_hand_power_eligible());

        // Longsword allows two-handed 1.5x STR / +50% Power Attack
        let longsword = WeaponSpec {
            id: "longsword".to_string(),
            name: "Longsword".to_string(),
            base_damage: DiceTerm::dice_only(1, 8),
            base_size: CreatureSize::Medium,
            crit_profile: CritProfile::new(2, 0, 0),
            crit_multiplier: D20Mult::DOUBLE,
            is_light: false,
            is_finesseable: false,
            damage_types: vec!["slashing".to_string()],
            modes: vec![
                WeaponUsageMode::MeleeOneHanded,
                WeaponUsageMode::MeleeTwoHanded {
                    two_hand_power_eligible: true,
                },
            ],
        };
        assert!(longsword.two_hand_power_eligible());
    }

    #[test]
    fn wield_topology_buckler_and_shield_bash_ac_suppression() {
        let buckler_used = WieldTopology::BucklerSharedHand {
            suppress_shield_ac_until_next_turn: true,
            unhindering: false,
        };
        assert!(buckler_used.shield_ac_suppressed());

        let buckler_unhindering = WieldTopology::BucklerSharedHand {
            suppress_shield_ac_until_next_turn: true,
            unhindering: true,
        };
        assert!(!buckler_unhindering.shield_ac_suppressed());

        let bash_no_feat = WieldTopology::ShieldBashOffHand {
            retain_shield_ac: false,
        };
        assert!(bash_no_feat.shield_ac_suppressed());
        assert!(bash_no_feat.is_two_weapon_fighting());

        let bash_improved = WieldTopology::ShieldBashOffHand {
            retain_shield_ac: true,
        };
        assert!(!bash_improved.shield_ac_suppressed());
    }
}
