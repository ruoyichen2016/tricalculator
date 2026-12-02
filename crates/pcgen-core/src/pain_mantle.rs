//! CPsi p.71: paid next-damaging-melee feedback, separate from psychic auras.
use serde::{Deserialize, Serialize};
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PainMantleUse {
    pub activated: u64,
    pub source: String,
    pub sources: Vec<(String, String)>,
    pub massive_die: Option<u32>,
    pub hit: Option<String>,
    pub attacker: Option<String>,
    pub incoming_damage: Option<i64>,
    pub reflected_damage: Option<i64>,
    pub resolved: Option<u64>,
}
