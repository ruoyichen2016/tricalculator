//! Original Dragon 344 p.103; susceptibility and its later fatigue are distinct.
use crate::ambush::AmbushPrecisionPool;
use serde::{Deserialize, Serialize};
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WeakenHeartAttack {
    pub target: String,
    pub precision: AmbushPrecisionPool,
    pub fortitude_die: u32,
    pub dc_class: String,
    pub dc_class_source: String,
    pub declared: u64,
    pub source: String,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WeakenHeartEffect {
    pub attack: WeakenHeartAttack,
    pub forgone_dice: [u32; 2],
    pub started: u64,
    pub expires: u64,
    pub class_level: u32,
    pub intelligence_modifier: i32,
    pub save_bonus: i32,
    pub dc: i64,
    pub saved: bool,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WeakenHeartAttempt {
    pub event: String,
    pub target: String,
    pub seconds: u64,
    pub condition: Option<String>,
    pub immune: bool,
    pub source: String,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WeakenHeartCheck {
    pub event: String,
    pub target: String,
    pub check: String,
    pub ability: String,
    pub die: u32,
    pub total: i64,
    pub difficulty: u32,
    pub passed: bool,
    pub seconds: u64,
    pub source: String,
}
