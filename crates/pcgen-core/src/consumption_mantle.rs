//! Consumption granted ability; separate from the Divine Mind PP-stealing aura.
use serde::{Deserialize, Serialize};
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ConsumptionMantleSource {
    pub class_id: String,
    pub acquisition_source: String,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ConsumptionWoundUse {
    pub damage_event: usize,
    pub wounded: String,
    pub wound: crate::combat::NativeWound,
    pub started: u64,
    pub expires: u64,
    pub source: String,
    pub sources: Vec<ConsumptionMantleSource>,
    pub ended: Option<(u64, String)>,
    pub suppressed_hp: Option<i64>,
}
