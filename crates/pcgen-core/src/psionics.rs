//! RSRD psionic power-point tables.
//!
//! PCGen encodes these as conditional `BONUS:VAR|BasePowerPoints` rows.
//! The tables below are the effective RSRD values after those conditional
//! bonuses are accumulated.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Repertoire mode for a psionic manifesting class.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PsionicRepertoireMode {
    #[default]
    ClassList,
    KnownList,
    Discipline,
    Mantle,
}

/// Declarative psionic power definition (`[[powers]]` in RAW TOML).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PowerDefinition {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub discipline: String,
    #[serde(default)]
    pub subdiscipline: Option<String>,
    #[serde(default)]
    pub descriptors: Vec<String>,
    #[serde(default)]
    pub classes: BTreeMap<String, u32>,
    #[serde(default)]
    pub display: String,
    #[serde(default)]
    pub manifesting_time: String,
    #[serde(default)]
    pub range: String,
    #[serde(default)]
    pub target_or_area: String,
    #[serde(default)]
    pub duration: String,
    #[serde(default)]
    pub saving_throw: Option<String>,
    #[serde(default)]
    pub power_resistance: bool,
    #[serde(default)]
    pub power_points: u32,
    #[serde(default)]
    pub augment: Option<String>,
    #[serde(default)]
    pub xp_cost: Option<String>,
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub page: Option<u32>,
}

/// Declarative psionic progression metadata on `ClassMagic`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PsionicClass {
    #[serde(default)]
    pub ability: String,
    #[serde(default)]
    pub power_points_by_level: BTreeMap<String, u32>,
    #[serde(default)]
    pub powers_known_by_level: BTreeMap<String, u32>,
    #[serde(default)]
    pub max_power_level_by_level: BTreeMap<String, u32>,
    #[serde(default)]
    pub manifester_level_offset: u32,
    #[serde(default)]
    pub bonus_pp_wild_talent: bool,
    #[serde(default)]
    pub repertoire_mode: PsionicRepertoireMode,
}

const PSION_WILDER: [i32; 20] = [
    2, 6, 11, 17, 25, 35, 46, 58, 72, 88, 106, 126, 147, 170, 195, 221, 250, 280, 311, 343,
];

const PSYCHIC_WARRIOR: [i32; 20] = [
    0, 1, 3, 5, 7, 11, 15, 19, 23, 27, 35, 43, 51, 59, 67, 79, 91, 103, 115, 127,
];
// Complete Psionic p.15, Table 1-5. The first two entries differ from
// Psychic Warrior; keep the class's actual table rather than aliasing it.
const LURK: [i32; 20] = [
    1, 2, 3, 5, 7, 11, 15, 19, 23, 27, 35, 43, 51, 59, 67, 79, 91, 103, 115, 127,
];

const PSIONIC_FIST: [i32; 10] = [1, 3, 6, 10, 15, 23, 31, 43, 55, 71];

const WAR_MIND: [i32; 10] = [2, 5, 9, 14, 20, 28, 37, 47, 58, 70];

/// Base power points for a manifester class at a class level.
pub fn base_power_points(class_id: &str, class_level: u32) -> i32 {
    if class_level == 0 {
        return 0;
    }
    let level = class_level as usize;
    let key = class_id.trim().to_ascii_lowercase();
    let table: &[i32] = match key.as_str() {
        // Complete Psionic Table 1-2 and the Erudite variant (pp.153-154)
        // use the Psion's base power-point allotments.
        "psion" | "wilder" | "ardent" | "erudite" => &PSION_WILDER,
        "psychic warrior" => &PSYCHIC_WARRIOR,
        "lurk" => &LURK,
        "psionic fist" => &PSIONIC_FIST,
        "war mind" | "warmind" => &WAR_MIND,
        // CPsi p.9 prose explicitly withholds class points at levels 1–4,
        // despite conflicting numbers in Table 1–3's first four rows.
        "divine mind" | "divine_mind" => &[
            0, 0, 0, 0, 4, 6, 8, 10, 12, 14, 18, 22, 26, 30, 35, 40, 45, 50, 55, 62,
        ],
        _ => return 0,
    };
    table.get(level - 1).copied().unwrap_or(0)
}

/// Standard bonus power points: key ability modifier * manifester level / 2.
pub fn ability_bonus_power_points(ability_modifier: i32, manifester_level: u32) -> i32 {
    ((ability_modifier * manifester_level as i32) / 2).max(0)
}

/// Total power points for one class track.
pub fn total_power_points(
    class_id: &str,
    class_level: u32,
    ability_modifier: i32,
    misc_bonus: i32,
) -> i32 {
    let divine_mind =
        ["divine mind", "divine_mind"].contains(&class_id.trim().to_ascii_lowercase().as_str());
    let manifester_level = if divine_mind {
        class_level.saturating_sub(4)
    } else {
        class_level
    };
    // Divine Mind's native Wild Talent grant adds two once, even before it
    // can manifest. No ability bonus is gained before class level five.
    let wild_talent = if divine_mind && class_level > 0 { 2 } else { 0 };
    base_power_points(class_id, class_level)
        + ability_bonus_power_points(ability_modifier, manifester_level)
        + wild_talent
        + misc_bonus
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rsrd_tables_match_known_values() {
        assert_eq!(base_power_points("Psion", 1), 2);
        assert_eq!(base_power_points("Psion", 5), 25);
        assert_eq!(base_power_points("Psion", 20), 343);
        assert_eq!(base_power_points("Wilder", 10), 88);
        assert_eq!(base_power_points("Psychic Warrior", 1), 0);
        assert_eq!(base_power_points("Psychic Warrior", 6), 11);
        assert_eq!(base_power_points("Psychic Warrior", 20), 127);
        assert_eq!(base_power_points("Psionic Fist", 10), 71);
        assert_eq!(base_power_points("War Mind", 10), 70);
        assert_eq!(base_power_points("Soulknife", 10), 0);
    }

    #[test]
    fn ability_bonus_uses_half_level_rule() {
        assert_eq!(ability_bonus_power_points(4, 5), 10);
        assert_eq!(total_power_points("Psion", 5, 4, 2), 37);
    }
}

/// CPsi Table 1–3 capacities; these do not grant individual powers.
pub fn divine_mind_power_limits(class_level: u32) -> (u32, u32, u32) {
    if class_level < 5 || class_level > 20 {
        return (0, 0, 0);
    }
    let index = (class_level - 1) as usize;
    let known = [0, 0, 0, 0, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9][index];
    let maximum = 1 + (class_level - 5) / 3;
    (class_level - 4, known, maximum)
}
