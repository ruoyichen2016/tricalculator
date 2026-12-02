//! Source-qualified external Frightful Presence events, not spell fear tags.
use serde::{Deserialize, Serialize};
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FrightfulPresenceRequest {
    pub event: String,
    pub origin: String,
    pub target: String,
    pub source: String,
    pub trigger_and_eligibility_confirmed: bool,
    pub radius_feet: u32,
    pub dc: i32,
    pub save_die: Option<u32>,
    pub failed_condition: String,
    pub duration_rounds: u32,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FrightfulPresenceEvent {
    pub origin: String,
    pub recipients: std::collections::BTreeSet<String>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FearEscalation {
    pub severity: u32,
    pub sources: std::collections::BTreeSet<String>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FearSaveSource {
    pub target: String,
    pub condition_source: String,
    pub event: String,
    pub dc: i32,
    pub expires: u64,
    pub ambiguous: bool,
}
