//! PHB II p.28: one actual source-bound check avoiding this knight's AoO.
use serde::{Deserialize, Serialize};
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KnightTumbleSpeed {
    Half,
    Full,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KnightTumbleTask {
    AvoidOpportunity,
    ThroughKnightSpace,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KnightPathStep {
    pub x: i32,
    pub y: i32,
    pub threatened: bool,
    pub difficult: bool,
    #[serde(default)]
    pub tumble: Option<bool>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct KnightPathPlan {
    pub opponent: String,
    pub turn_id: String,
    pub seconds: u64,
    pub from: [i32; 2],
    pub knight_position: [i32; 2],
    pub plane: crate::class_play::EncounterPlane,
    pub start_threatened: bool,
    pub steps: Vec<KnightPathStep>,
    pub speed: KnightTumbleSpeed,
    pub task: KnightTumbleTask,
    pub source: String,
    pub diagonal_before: u32,
    pub movement_cost_at_declaration: u32,
    pub speed_at_declaration: u32,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct KnightLandMove {
    #[serde(default)]
    pub plan_source: Option<String>,
    #[serde(default)]
    pub stopped_before_occupied: Option<[i32; 2]>,
    #[serde(default)]
    pub executed_steps: Option<u32>,
    #[serde(default)]
    pub tumble_speed: Option<KnightTumbleSpeed>,
    #[serde(default)]
    pub terrain_cost: Option<u32>,
    pub opponent: String,
    pub turn_id: String,
    pub steps: Vec<KnightPathStep>,
    pub from: [i32; 2],
    pub to: [i32; 2],
    pub knight_position: [i32; 2],
    pub base_cost: u32,
    pub movement_cost: u32,
    pub diagonal_steps: u32,
    pub diagonal_before: u32,
    pub seconds: u64,
    pub source: String,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct KnightTumbleCheck {
    #[serde(default)]
    pub task: Option<KnightTumbleTask>,
    #[serde(default)]
    pub speed: Option<KnightTumbleSpeed>,
    #[serde(default)]
    pub speed_penalty: i32,
    pub opponent: String,
    pub turn_id: String,
    pub seconds: u64,
    pub base_dc: u32,
    pub knight_level: u32,
    pub dc: u32,
    pub die: u32,
    pub modifier: i32,
    pub ranks: f64,
    pub total: i64,
    pub passed: bool,
    pub knight_position: [i32; 2],
    pub opponent_position: [i32; 2],
    pub plane: crate::class_play::EncounterPlane,
    pub source: String,
}
