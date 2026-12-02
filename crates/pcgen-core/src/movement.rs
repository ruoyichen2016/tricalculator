//! Explicit movement constraints; carried-weight classification is a scene fact.
use serde::{Deserialize, Serialize};
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FiveFootStepRequest {
    pub event: String,
    pub x: i32,
    pub y: i32,
    pub no_other_movement: bool,
    pub unhampered_land: bool,
    pub destination_clear: bool,
    pub source: String,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FiveFootStep {
    pub request: FiveFootStepRequest,
    pub turn: u64,
    pub seconds: u64,
    pub from: [i32; 2],
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SpiderClimbSource {
    DraconicAdaptation,
    WarlockSpiderwalk,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SpiderClimbSurface {
    Wall,
    Ceiling,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpiderClimbTraversal {
    pub source: SpiderClimbSource,
    pub surface: SpiderClimbSurface,
    pub distance_feet: u32,
    pub own_turn: u64,
    pub seconds: u64,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LoadCategory {
    Light,
    Medium,
    Heavy,
    Overloaded,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ArmorWeight {
    None,
    Light,
    Medium,
    Heavy,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PermanentWingFlight {
    pub speed_feet: u32,
    pub good_maneuverability: bool,
    pub load_prevents_flight: bool,
    pub appearance: Option<String>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DraconicFlight {
    pub speed_feet: u32,
    pub good_maneuverability: bool,
    pub heavy_load_prevents_flight: bool,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LandMovementContext {
    pub load: LoadCategory,
    /// For speeds absent from the SRD carrying-load table, a sourced ruling.
    pub standard_reduced_speed: Option<u32>,
    pub effective_armor_override: Option<ArmorWeight>,
    pub ignores_armor_slowing: bool,
    pub ignores_load_slowing: bool,
    pub other_speed_cap: Option<u32>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LandMovementResult {
    pub unencumbered_speed: u32,
    pub effective_armor: ArmorWeight,
    pub armor_mastery_applies: bool,
    pub armor_reduces_speed: bool,
    pub load_reduces_speed: bool,
    pub speed: u32,
    pub run_multiplier: u32,
    pub overloaded_full_round: bool,
}
