//! Source-bound declaration and committed outcome for defensive spellcasting.
use serde::{Deserialize, Serialize};
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DefensiveCastingDeclaration {
    pub class_id: String,
    pub spell: String,
    pub die: u32,
    pub declared: u64,
    pub source: String,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DefensiveCastingOutcome {
    pub declaration: DefensiveCastingDeclaration,
    pub seconds: u64,
    pub total: i64,
    pub dc: i64,
    pub passed: bool,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OrdinaryCastingInjury {
    pub class_id: String,
    pub spell: String,
    pub hit_id: String,
    pub die: u32,
    pub seconds: u64,
    pub source: String,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OrdinaryInjuryOutcome {
    pub injury: OrdinaryCastingInjury,
    pub identity: String,
    pub damage: i64,
    pub continuous: bool,
    pub total: i64,
    pub dc: i64,
    pub passed: bool,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OrdinaryDistractionKind {
    VigorousMotion,
    ViolentMotion,
    ExtraordinaryMotion,
    BlindingWindRain,
    WindDrivenDebris,
    Entangled,
    NondamagingSpell,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OrdinaryDistraction {
    pub class_id: String,
    pub spell: String,
    pub event: String,
    pub kind: OrdinaryDistractionKind,
    pub die: u32,
    pub seconds: u64,
    pub source: String,
    pub source_spell: Option<(String, u32)>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OrdinaryDistractionOutcome {
    pub input: OrdinaryDistraction,
    pub total: i64,
    pub dc: i64,
    pub passed: bool,
}
