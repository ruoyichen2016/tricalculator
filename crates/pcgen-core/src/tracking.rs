//! Native overland trail and tracking requests.
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TrackingPace {
    Half,
    Normal,
    Double,
}
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TrackSurface {
    VerySoft,
    Soft,
    Firm,
    Hard,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TrackSize {
    Fine,
    Diminutive,
    Tiny,
    Small,
    Medium,
    Large,
    Huge,
    Gargantuan,
    Colossal,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TrailPresence {
    Present,
    TracklessStep,
    PassWithoutTrace,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TrailConditions {
    pub presence: TrailPresence,
    pub surface: TrackSurface,
    /// Largest creature in the tracked group.
    pub largest_size: TrackSize,
    pub creatures: u32,
    pub age_hours: u32,
    pub rain_hours: u32,
    pub fresh_snow: bool,
    pub moonless_or_overcast_night: bool,
    pub moonlight: bool,
    pub fog_or_precipitation: bool,
    /// The tracked group hides its trail while traveling at half speed.
    pub hidden_trail: bool,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TrackingRequest {
    #[serde(default)]
    pub tracked_enemy: Option<crate::favored_enemy::EnemyIdentity>,
    pub trail: TrailConditions,
    pub pace: TrackingPace,
    pub die: u32,
    /// Finding signs does not require Track even above DC 10.
    pub following: bool,
    pub indoors: bool,
}
#[derive(Debug, Clone, Serialize)]
pub struct TrackingResult {
    pub difficulty: i64,
    pub survival_bonus: i32,
    pub favored_enemy_bonus: i32,
    pub pace_penalty: i32,
    pub total: i64,
    pub success: bool,
    pub retry_search_seconds: u32,
    pub reason: Option<String>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TrackingAttempt {
    #[serde(default)]
    pub roll: Option<TrackingRollSnapshot>,
    pub event: String,
    pub seconds: u64,
    pub difficulty: i64,
    pub total: i64,
    pub success: bool,
    pub blocked: Option<String>,
    pub retry_search_seconds: u32,
    pub completed_retry_search_seconds: u32,
    pub previous_attempt: Option<String>,
    pub source: String,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TrackingRollSnapshot {
    pub die: u32,
    pub survival_bonus: i32,
    pub favored_enemy_bonus: i32,
    pub pace_penalty: i32,
    pub pace: TrackingPace,
    pub following: bool,
    pub indoors: bool,
    pub ranger_level: u32,
    pub track_granted: bool,
    pub swift_tracker_granted: bool,
    pub enemy_type: Option<String>,
    pub enemy_subtypes: Vec<String>,
}

/// Physical terrain facts supplied by the scene, not inferred from a class.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UndergrowthPassage {
    pub undergrowth: bool,
    pub magically_impedes_movement: bool,
    pub ordinary_movement_cost: u32,
    pub ordinary_damage: u32,
    pub ordinary_impairments: Vec<String>,
}
#[derive(Debug, Clone, Serialize)]
pub struct UndergrowthResolution {
    pub woodland_stride: bool,
    pub movement_cost: u32,
    pub damage: u32,
    pub impairments: Vec<String>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WoodlandStrideMove {
    #[serde(default)]
    pub trail: Option<WoodlandTrailSnapshot>,
    pub own_turn: u64,
    pub seconds: u64,
    pub from: [i32; 2],
    pub steps: Vec<[i32; 2]>,
    pub movement_cost: u32,
    pub diagonal_steps: u32,
    pub source: String,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WoodlandTrailChoice {
    #[serde(default)]
    pub conceal_trail: Option<bool>,
    pub natural_surroundings: bool,
    pub deliberately_leave_trail: bool,
    pub pass_without_trace_source: Option<String>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WoodlandTrailSnapshot {
    #[serde(default)]
    pub size: Option<TrackSize>,
    pub choice: WoodlandTrailChoice,
    pub presence: TrailPresence,
    pub druid_level: u32,
    pub scout_level: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HideContext {
    pub natural_terrain: bool,
    pub cover_or_concealment: bool,
    pub observed: bool,
    /// A successful diversion has already been resolved for this observer.
    pub diversion: bool,
    pub hiding_place_reachable: bool,
}
#[derive(Debug, Clone, Serialize)]
pub struct HideEligibility {
    pub allowed: bool,
    pub camouflage: bool,
    pub hide_in_plain_sight: bool,
    pub diversion_penalty: i32,
    pub reason: Option<String>,
}
