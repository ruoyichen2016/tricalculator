//! Dragon #344 p.103 Hinder: a source-specific Skirmish ambush feat.
use crate::{ambush::AmbushPrecisionPool, class_play::TargetBody};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HinderAttack {
    pub target: String,
    pub precision: AmbushPrecisionPool,
    pub reduction_feet: u32,
    pub declared: u64,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HinderEffect {
    pub target: String,
    pub precision: AmbushPrecisionPool,
    pub reduction_feet: u32,
    pub started: u64,
    pub expires: u64,
    pub forgone_die: u32,
    pub source: String,
}

/// An external actor's sourced, unhindered base land speed. This is separate
/// from the timed reductions and cannot overwrite them through registration.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HinderLandProfile {
    pub base_land_speed: u32,
    pub body: TargetBody,
    pub creature_type: String,
    pub seconds: u64,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HinderLandMoveRequest {
    pub target: String,
    pub event: String,
    pub x: i32,
    pub y: i32,
    pub path_feet: u32,
    pub move_action_available: bool,
    pub ordinary_land_conditions: bool,
    pub opportunities_resolved: bool,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HinderMove {
    #[serde(default)]
    pub movement_cost: Option<u32>,
    pub target: String,
    pub from: [i32; 2],
    pub to: [i32; 2],
    pub path_feet: u32,
    pub base_land_speed: u32,
    pub effective_land_speed: u32,
    pub seconds: u64,
    pub source: String,
}
