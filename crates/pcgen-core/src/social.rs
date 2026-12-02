//! Native social attitudes and class interaction requests.
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpokenCommunication {
    pub shared_languages: Vec<String>,
    pub tongue_of_sun_and_moon: bool,
    pub mutual_hearing: bool,
    pub can_converse: bool,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RushedDiplomacyRequest {
    pub event: String,
    pub target: String,
    pub die: u32,
    pub initial: Attitude,
    pub target_languages: Vec<String>,
    pub audible: bool,
    pub actual_context: bool,
    pub source: String,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RushedDiplomacyOutcome {
    pub event: String,
    pub target: String,
    pub die: u32,
    pub total: i64,
    pub initial: Attitude,
    pub result: Attitude,
    pub seconds: u64,
    pub source: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Attitude {
    Hostile,
    Unfriendly,
    Indifferent,
    Friendly,
    Helpful,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WildEmpathyClass {
    Druid,
    Ranger,
    SpiritShaman,
    DivineMind,
    Ardent,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WildEmpathyOutcome {
    #[serde(default)]
    pub fate_bonus: i32,
    pub class_id: String,
    pub target: String,
    pub level_contribution: u32,
    pub die: u32,
    pub charisma: i32,
    pub target_adjustment: i32,
    pub synergy: i32,
    pub companion_link: i32,
    pub condition_penalty: i32,
    pub total: i64,
    pub initial: Attitude,
    pub result: Attitude,
    pub seconds: u64,
    pub interaction_seconds: u32,
    pub acquisition_source: Option<String>,
    #[serde(default)]
    pub timing_source: Option<String>,
    #[serde(default)]
    pub level_components: std::collections::BTreeMap<String, u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WildEmpathyRequest {
    pub class: WildEmpathyClass,
    pub target: String,
    pub initial_attitude: Attitude,
    pub die: u32,
    /// Environmental observation: both participants can study one another.
    pub mutual_observation: bool,
    /// Completed uninterrupted interaction, with time already accounted for by the caller.
    pub interaction_seconds: u32,
    #[serde(default)]
    pub timing_source: Option<String>,
}
