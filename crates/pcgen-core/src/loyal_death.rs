//! PHB II p.27: explicit intact-body injury and paid survival rounds.
use serde::{Deserialize, Serialize};
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LoyalDeathClosedDeclaration {
    pub declaration: LoyalDeathDeclaration,
    pub closed: u64,
    pub reason: String,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KnightSurvivalOrder {
    DefeatFirst,
    SurvivalFirst,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LoyalDeathDeclaration {
    #[serde(default)]
    pub redirect: Option<LoyalDeathRedirect>,
    pub hit: String,
    pub seconds: u64,
    pub source: String,
    #[serde(default)]
    pub spell: Option<LoyalDeathSpell>,
    #[serde(default)]
    pub challenge_order: Option<KnightSurvivalOrder>,
    #[serde(default)]
    pub order_source: Option<String>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LoyalDeathSpell {
    pub casting: String,
    pub event: String,
    pub spell: String,
    pub round: u32,
    pub contact_sequence: u32,
    pub caster_level: i32,
    pub save_dc: i32,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LoyalDeathRedirect {
    pub hit: String,
    pub attacker: String,
    pub ally: String,
    pub absorption: crate::tactics::ShieldAllyAbsorption,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LoyalDeathUse {
    #[serde(default)]
    pub redirect: Option<LoyalDeathRedirect>,
    #[serde(default)]
    pub spell: Option<LoyalDeathSpell>,
    #[serde(default)]
    pub challenge_order: Option<KnightSurvivalOrder>,
    #[serde(default)]
    pub order_source: Option<String>,
    pub hit: String,
    pub source: String,
    pub activated: u64,
    pub expires: u64,
    pub payments: Vec<(u64, String)>,
    pub ended: Option<(u64, String)>,
}
