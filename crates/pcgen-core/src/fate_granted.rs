//! CPsi p.68: granted Fate d20 benefit; distinct from psychic aura insight.
use serde::{Deserialize, Serialize};
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FateCheckChoice {
    pub class_id: String,
    pub event: String,
    pub source: String,
    pub before_roll: bool,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FateMeleeDeclaration {
    pub target: String,
    pub class_id: String,
    pub seconds: u64,
    pub source: String,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FateConcentrationDeclaration {
    pub class_id: String,
    pub seconds: u64,
    pub source: String,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FateMentalCheck {
    pub event: String,
    pub check: String,
    pub ability: String,
    pub die: u32,
    pub bonus: i32,
    pub total: i64,
    pub difficulty: u32,
    pub passed: bool,
    pub seconds: u64,
    pub source: String,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FateMantleUse {
    pub day: String,
    pub seconds: u64,
    pub event: String,
    pub die: u32,
    pub class_id: String,
    pub class_level: u32,
    pub mantle_source: String,
    pub source: String,
}
