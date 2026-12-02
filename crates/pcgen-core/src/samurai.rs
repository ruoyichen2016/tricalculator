//! Independent facts for Complete Warrior Samurai intimidation.
use serde::{Deserialize, Serialize};
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StaredownOpponent {
    pub target: String,
    pub level_die: u32,
    /// Fear-specific save modifiers only, not the full Will save total.
    pub fear_save_modifier: i32,
    pub can_see_samurai: bool,
    pub threatened_in_melee: bool,
    pub source: String,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SamuraiBladeDraw {
    pub equipment: String,
    pub source: String,
    pub seconds: u64,
    pub dc: i32,
    #[serde(default)]
    pub next_resolution_revision: Option<u64>,
    pub recipients: std::collections::BTreeMap<String, u32>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SamuraiAtonement {
    pub dishonor: String,
    pub source: String,
    pub seconds: u64,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SamuraiPrestigePermission {
    pub source: String,
    pub recorded_at: u64,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DaishoStrike {
    pub off_hand: bool,
    pub strike: crate::tactics::MeleeStrike,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SamuraiBladeReadiness {
    pub drawn: bool,
    #[serde(default)]
    pub daisho_confirmed: bool,
    pub source: String,
}
