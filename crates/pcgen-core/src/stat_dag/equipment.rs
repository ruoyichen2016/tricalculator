//! 3-Branch Equipment Topology (`equip.armor`, `equip.shield`, `equip.load`).
//!
//! Keeps worn armor, equipped shields (including Tower Shields), and carrying
//! load strictly partitioned so class features such as Fighter *Armor Training*
//! mutate only `equip.armor` without cross-contaminating Tower Shield ACP/Max-Dex
//! or Medium/Heavy Load encumbrance penalties, and standing guards query each
//! branch independently.

use crate::weapon_modes::WieldTopology;
use serde::{Deserialize, Serialize};

/// Worn body armor weight class (`equip.armor` branch).
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum ArmorCategory {
    #[default]
    None,
    Light,
    Medium,
    Heavy,
}

impl ArmorCategory {
    /// True if this armor category incurs a base speed reduction before exemptions.
    pub const fn slows_base_speed(self) -> bool {
        matches!(self, Self::Medium | Self::Heavy)
    }

    /// True if this armor category reduces run speed multiplier from x4 to x3.
    pub const fn reduces_run_multiplier(self) -> bool {
        matches!(self, Self::Heavy)
    }
}

/// Equipped shield classification (`equip.shield` branch).
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum ShieldKind {
    #[default]
    None,
    Buckler,
    Light,
    Heavy,
    Tower,
}

/// Encumbrance carrying-load category (`equip.load` branch).
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum LoadCategory {
    #[default]
    Light,
    Medium,
    Heavy,
    Overloaded,
}

impl LoadCategory {
    /// RAW d20 / PF1 Max-Dex cap imposed by carrying load alone.
    pub const fn default_max_dex(self) -> Option<i32> {
        match self {
            Self::Light => None,
            Self::Medium => Some(3),
            Self::Heavy => Some(1),
            Self::Overloaded => Some(0),
        }
    }

    /// RAW d20 / PF1 check penalty imposed by carrying load alone (`<= 0`).
    pub const fn default_acp(self) -> i32 {
        match self {
            Self::Light => 0,
            Self::Medium => -3,
            Self::Heavy | Self::Overloaded => -6,
        }
    }

    /// True if this carrying load slows movement speed before racial exemptions.
    pub const fn slows_base_speed(self) -> bool {
        matches!(self, Self::Medium | Self::Heavy | Self::Overloaded)
    }

    /// True if this carrying load reduces run multiplier from x4 to x3.
    pub const fn reduces_run_multiplier(self) -> bool {
        matches!(self, Self::Heavy | Self::Overloaded)
    }
}

/// Specification for the `equip.armor` branch.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub struct ArmorBranchSpec {
    pub category: ArmorCategory,
    /// Base armor AC bonus (before enhancement).
    pub base_ac: i32,
    /// Armor enhancement bonus (stacks into total armor AC bonus).
    pub enhancement_bonus: i32,
    /// Base armor check penalty (`<= 0`, e.g., `-6` for Full Plate).
    pub base_acp: i32,
    /// Base maximum Dexterity bonus (`None` if uncapped).
    pub base_max_dex: Option<i32>,
    /// Positive ACP reduction applied strictly to armor (e.g., Fighter *Armor Training*).
    pub acp_reduction: i32,
    /// Positive Max-Dex increase applied strictly to armor (e.g., Fighter *Armor Training*).
    pub max_dex_increase: i32,
    /// True if the creature ignores armor speed penalties (e.g., Fighter *Armor Training*, Dwarf).
    pub ignore_speed_penalty: bool,
}

impl ArmorBranchSpec {
    /// Resolve the `equip.armor` branch independently of shields and carrying load.
    pub const fn resolve(&self) -> ArmorBranchSnapshot {
        if matches!(self.category, ArmorCategory::None) {
            return ArmorBranchSnapshot {
                category: ArmorCategory::None,
                ac_total: 0,
                effective_acp: 0,
                effective_max_dex: None,
                slows_speed: false,
                reduces_run: false,
            };
        }
        let ac_total = self.base_ac.saturating_add(self.enhancement_bonus);
        let normalized_acp = if self.base_acp > 0 { 0 } else { self.base_acp };
        let reduced_acp = normalized_acp.saturating_add(if self.acp_reduction < 0 {
            0
        } else {
            self.acp_reduction
        });
        let effective_acp = if reduced_acp > 0 { 0 } else { reduced_acp };
        let effective_max_dex = match self.base_max_dex {
            Some(cap) => Some(cap.saturating_add(if self.max_dex_increase < 0 {
                0
            } else {
                self.max_dex_increase
            })),
            None => None,
        };
        let slows_speed = self.category.slows_base_speed() && !self.ignore_speed_penalty;
        let reduces_run = self.category.reduces_run_multiplier() && !self.ignore_speed_penalty;

        ArmorBranchSnapshot {
            category: self.category,
            ac_total,
            effective_acp,
            effective_max_dex,
            slows_speed,
            reduces_run,
        }
    }
}

/// Resolved `equip.armor` branch snapshot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub struct ArmorBranchSnapshot {
    pub category: ArmorCategory,
    pub ac_total: i32,
    pub effective_acp: i32,
    pub effective_max_dex: Option<i32>,
    pub slows_speed: bool,
    pub reduces_run: bool,
}

/// Specification for the `equip.shield` branch.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub struct ShieldBranchSpec {
    pub kind: ShieldKind,
    /// Base shield AC bonus (before enhancement).
    pub base_ac: i32,
    /// Shield enhancement bonus.
    pub enhancement_bonus: i32,
    /// Base shield check penalty (`<= 0`, e.g., `-10` for Tower Shield).
    pub base_acp: i32,
    /// Base maximum Dexterity bonus (e.g., `Some(2)` for Tower Shield, `None` for others).
    pub base_max_dex: Option<i32>,
    /// Positive ACP reduction applied strictly to shields (never inherited from armor training).
    pub acp_reduction: i32,
    /// Positive Max-Dex increase applied strictly to shields.
    pub max_dex_increase: i32,
    /// True if Tower Shield `-2` attack penalty is waived (e.g., *Tower Shield Specialist*).
    pub waive_tower_attack_penalty: bool,
}

impl ShieldBranchSpec {
    /// Resolve the `equip.shield` branch independently of body armor and carrying load.
    pub const fn resolve(&self, wield_topology: WieldTopology) -> ShieldBranchSnapshot {
        let raw_ac = self.base_ac.saturating_add(self.enhancement_bonus);
        let ac_suppressed = wield_topology.shield_ac_suppressed();
        let ac_total = if matches!(self.kind, ShieldKind::None) || ac_suppressed {
            0
        } else {
            raw_ac
        };

        let normalized_acp = if self.base_acp > 0 { 0 } else { self.base_acp };
        let reduced_acp = normalized_acp.saturating_add(if self.acp_reduction < 0 {
            0
        } else {
            self.acp_reduction
        });
        let effective_acp = if matches!(self.kind, ShieldKind::None) || reduced_acp > 0 {
            0
        } else {
            reduced_acp
        };

        let effective_max_dex = if matches!(self.kind, ShieldKind::None) {
            None
        } else {
            match self.base_max_dex {
                Some(cap) => Some(cap.saturating_add(if self.max_dex_increase < 0 {
                    0
                } else {
                    self.max_dex_increase
                })),
                None => None,
            }
        };

        let tower_attack_penalty =
            if matches!(self.kind, ShieldKind::Tower) && !self.waive_tower_attack_penalty {
                -2
            } else {
                0
            };

        ShieldBranchSnapshot {
            kind: self.kind,
            ac_total,
            ac_suppressed,
            effective_acp,
            effective_max_dex,
            tower_attack_penalty,
        }
    }
}

/// Resolved `equip.shield` branch snapshot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub struct ShieldBranchSnapshot {
    pub kind: ShieldKind,
    pub ac_total: i32,
    pub ac_suppressed: bool,
    pub effective_acp: i32,
    pub effective_max_dex: Option<i32>,
    pub tower_attack_penalty: i32,
}

/// Specification for the `equip.load` branch.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub struct LoadBranchSpec {
    pub category: LoadCategory,
    /// True if the creature ignores load speed penalties (e.g., Dwarf *Slow and Steady*).
    pub ignore_speed_penalty: bool,
}

impl LoadBranchSpec {
    /// Resolve the `equip.load` branch independently of body armor and shields.
    pub const fn resolve(&self) -> LoadBranchSnapshot {
        let slows_speed = self.category.slows_base_speed() && !self.ignore_speed_penalty;
        let reduces_run = self.category.reduces_run_multiplier() && !self.ignore_speed_penalty;
        LoadBranchSnapshot {
            category: self.category,
            effective_acp: self.category.default_acp(),
            effective_max_dex: self.category.default_max_dex(),
            slows_speed,
            reduces_run,
        }
    }
}

/// Resolved `equip.load` branch snapshot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub struct LoadBranchSnapshot {
    pub category: LoadCategory,
    pub effective_acp: i32,
    pub effective_max_dex: Option<i32>,
    pub slows_speed: bool,
    pub reduces_run: bool,
}

/// Complete 3-branch equipment input (`equip.armor`, `equip.shield`, `equip.load`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct EquipmentTopology {
    pub armor: ArmorBranchSpec,
    pub shield: ShieldBranchSpec,
    pub load: LoadBranchSpec,
    /// Unencumbered base land speed in feet (e.g., `30`, `20`).
    pub base_land_speed: i32,
    /// Active hand/shield wield topology (controls buckler / shield-bash AC retention).
    pub wield_topology: WieldTopology,
}

impl Default for EquipmentTopology {
    fn default() -> Self {
        Self {
            armor: ArmorBranchSpec::default(),
            shield: ShieldBranchSpec::default(),
            load: LoadBranchSpec::default(),
            base_land_speed: 30,
            wield_topology: WieldTopology::OneHanded,
        }
    }
}

impl EquipmentTopology {
    /// Evaluate all three independent branches and combine into ACP, Max-Dex, and Speed.
    pub const fn evaluate(&self) -> EquipmentSnapshot {
        let armor = self.armor.resolve();
        let shield = self.shield.resolve(self.wield_topology);
        let load = self.load.resolve();

        // RAW: Armor ACP and Shield ACP stack with each other; Load ACP does NOT stack with
        // worn gear ACP — take the worse (more negative) of (armor + shield) vs load.
        let worn_acp = armor.effective_acp.saturating_add(shield.effective_acp);
        let effective_acp = if worn_acp < load.effective_acp {
            worn_acp
        } else {
            load.effective_acp
        };

        // Effective Max-Dex is the minimum across all three branches.
        let effective_max_dex = min_opt(
            min_opt(armor.effective_max_dex, shield.effective_max_dex),
            load.effective_max_dex,
        );

        let effective_speed = if matches!(load.category, LoadCategory::Overloaded)
            && !self.load.ignore_speed_penalty
        {
            if self.base_land_speed < 5 {
                self.base_land_speed
            } else {
                5
            }
        } else if armor.slows_speed || load.slows_speed {
            encumbered_land_speed(self.base_land_speed)
        } else {
            self.base_land_speed
        };

        let run_multiplier = if armor.reduces_run || load.reduces_run {
            3
        } else {
            4
        };

        EquipmentSnapshot {
            armor,
            shield,
            load,
            effective_acp,
            effective_max_dex,
            effective_speed,
            run_multiplier,
        }
    }
}

/// Complete resolved snapshot of the 3-branch equipment topology.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub struct EquipmentSnapshot {
    pub armor: ArmorBranchSnapshot,
    pub shield: ShieldBranchSnapshot,
    pub load: LoadBranchSnapshot,
    pub effective_acp: i32,
    pub effective_max_dex: Option<i32>,
    pub effective_speed: i32,
    pub run_multiplier: i32,
}

const fn min_opt(a: Option<i32>, b: Option<i32>) -> Option<i32> {
    match (a, b) {
        (Some(x), Some(y)) => {
            if x < y {
                Some(x)
            } else {
                Some(y)
            }
        }
        (Some(x), None) => Some(x),
        (None, Some(y)) => Some(y),
        (None, None) => None,
    }
}

/// Canonical d20 / PF1 encumbered speed reduction table (30->20, 20->15, 40->30, 50->35, 60->40).
pub const fn encumbered_land_speed(base_speed: i32) -> i32 {
    if base_speed <= 5 {
        return base_speed;
    }
    if base_speed == 10 {
        return 5;
    }
    let squares = base_speed / 5;
    let reduced_squares = (squares * 2 + 2) / 3;
    reduced_squares * 5
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn three_branch_equipment_isolates_armor_training_from_tower_shield_and_medium_load() {
        // Fighter 7 (Armor Training 2: +2 armor max_dex, +2 armor ACP reduction, full speed in Heavy)
        // wearing Full Plate + Tower Shield + Medium Load:
        let topo = EquipmentTopology {
            armor: ArmorBranchSpec {
                category: ArmorCategory::Heavy,
                base_ac: 9,
                enhancement_bonus: 1,
                base_acp: -6,
                base_max_dex: Some(1),
                acp_reduction: 2,
                max_dex_increase: 2,
                ignore_speed_penalty: true,
            },
            shield: ShieldBranchSpec {
                kind: ShieldKind::Tower,
                base_ac: 4,
                enhancement_bonus: 1,
                base_acp: -10,
                base_max_dex: Some(2),
                acp_reduction: 0,
                max_dex_increase: 0,
                waive_tower_attack_penalty: false,
            },
            load: LoadBranchSpec {
                category: LoadCategory::Medium,
                ignore_speed_penalty: false,
            },
            base_land_speed: 30,
            wield_topology: WieldTopology::OneHanded,
        };

        let snap = topo.evaluate();
        // Armor branch benefits from Armor Training 2
        assert_eq!(snap.armor.ac_total, 10);
        assert_eq!(snap.armor.effective_acp, -4);
        assert_eq!(snap.armor.effective_max_dex, Some(3));
        assert!(!snap.armor.slows_speed);

        // Shield branch is NOT contaminated by Armor Training
        assert_eq!(snap.shield.ac_total, 5);
        assert_eq!(snap.shield.effective_acp, -10);
        assert_eq!(snap.shield.effective_max_dex, Some(2));
        assert_eq!(snap.shield.tower_attack_penalty, -2);

        // Load branch is NOT contaminated by Armor Training
        assert_eq!(snap.load.effective_acp, -3);
        assert_eq!(snap.load.effective_max_dex, Some(3));
        assert!(snap.load.slows_speed);

        // Combined: Max-Dex capped by Tower Shield (2), ACP = min(-4 + -10, -3) = -14,
        // Speed slowed to 20 ft by Medium Load despite Armor Training 2!
        assert_eq!(snap.effective_max_dex, Some(2));
        assert_eq!(snap.effective_acp, -14);
        assert_eq!(snap.effective_speed, 20);
        assert_eq!(snap.run_multiplier, 4);
    }

    #[test]
    fn load_acp_does_not_stack_with_armor_acp_and_buckler_suppression_keeps_acp() {
        // Full Plate (-6 ACP) + Medium Load (-3 ACP): worse is -6, NOT -9.
        let plate_and_load = EquipmentTopology {
            armor: ArmorBranchSpec {
                category: ArmorCategory::Heavy,
                base_ac: 8,
                base_acp: -6,
                base_max_dex: Some(1),
                ..ArmorBranchSpec::default()
            },
            load: LoadBranchSpec {
                category: LoadCategory::Medium,
                ignore_speed_penalty: false,
            },
            ..EquipmentTopology::default()
        };
        let snap1 = plate_and_load.evaluate();
        assert_eq!(snap1.effective_acp, -6);
        assert_eq!(snap1.effective_max_dex, Some(1));
        assert_eq!(snap1.run_multiplier, 3);

        // No Armor + Buckler (suppressed AC) + Medium Load (-3 ACP, Max-Dex 3):
        // Buckler AC drops to 0, Buckler ACP (-1) is superseded by Medium Load (-3) without stacking!
        let buckler_load = EquipmentTopology {
            shield: ShieldBranchSpec {
                kind: ShieldKind::Buckler,
                base_ac: 1,
                enhancement_bonus: 1,
                base_acp: -1,
                ..ShieldBranchSpec::default()
            },
            load: LoadBranchSpec {
                category: LoadCategory::Medium,
                ignore_speed_penalty: false,
            },
            wield_topology: WieldTopology::BucklerSharedHand {
                suppress_shield_ac_until_next_turn: true,
                unhindering: false,
            },
            ..EquipmentTopology::default()
        };
        let snap2 = buckler_load.evaluate();
        assert_eq!(snap2.armor.category, ArmorCategory::None);
        assert!(snap2.shield.ac_suppressed);
        assert_eq!(snap2.shield.ac_total, 0);
        assert_eq!(snap2.shield.effective_acp, -1);
        assert_eq!(snap2.effective_acp, -3);
        assert_eq!(snap2.effective_max_dex, Some(3));
        assert_eq!(snap2.effective_speed, 20);
    }

    #[test]
    fn encumbered_speed_matches_canonical_d20_table() {
        assert_eq!(encumbered_land_speed(0), 0);
        assert_eq!(encumbered_land_speed(10), 5);
        assert_eq!(encumbered_land_speed(15), 10);
        assert_eq!(encumbered_land_speed(20), 15);
        assert_eq!(encumbered_land_speed(30), 20);
        assert_eq!(encumbered_land_speed(40), 30);
        assert_eq!(encumbered_land_speed(50), 35);
        assert_eq!(encumbered_land_speed(60), 40);
        assert_eq!(encumbered_land_speed(70), 50);

        // Overloaded immobile creature (base_land_speed == 0) must stay 0 (never raised to 5),
        // while a 30 ft creature drops to 5 ft.
        let immobile_overloaded = EquipmentTopology {
            load: LoadBranchSpec {
                category: LoadCategory::Overloaded,
                ignore_speed_penalty: false,
            },
            base_land_speed: 0,
            ..EquipmentTopology::default()
        };
        assert_eq!(immobile_overloaded.evaluate().effective_speed, 0);

        let mobile_overloaded = EquipmentTopology {
            load: LoadBranchSpec {
                category: LoadCategory::Overloaded,
                ignore_speed_penalty: false,
            },
            base_land_speed: 30,
            ..EquipmentTopology::default()
        };
        assert_eq!(mobile_overloaded.evaluate().effective_speed, 5);
    }
}
