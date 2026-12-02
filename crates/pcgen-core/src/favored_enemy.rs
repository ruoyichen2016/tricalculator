//! Native Ranger favored-enemy acquisition history and target classification.
use serde::{Deserialize, Serialize};
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RangerCombatStyle {
    Archery,
    TwoWeaponFighting,
}
impl RangerCombatStyle {
    pub fn ability_name(self) -> &'static str {
        match self {
            Self::Archery => "Archery Combat Style",
            Self::TwoWeaponFighting => "Two-Weapon Fighting Combat Style",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EnemyCategory {
    pub creature_type: String,
    pub subtype: Option<String>,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FavoredEnemyAcquisition {
    pub ranger_level: u32,
    pub new_enemy: EnemyCategory,
    /// Required at levels 5/10/15/20; may name the newly selected enemy.
    pub increased_enemy: Option<EnemyCategory>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EnemyIdentity {
    pub creature_type: String,
    pub subtypes: Vec<String>,
}
