//! Native actual experience balance and paid-cost events.
use serde::{Deserialize, Serialize};
/// Actual XP accounting, never inferred by summing gestalt advancement lanes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NativeExperience {
    pub balance: u64,
    pub effective_level: u32,
    pub character_levels: u32,
    pub hit_dice: u32,
    pub race_id: String,
    pub source: String,
    pub entries: Vec<ExperienceEntry>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExperienceEntry {
    pub event: String,
    pub seconds: u64,
    pub change: i64,
    pub source: String,
}
