//! Dragon #344 p.103 Painful Strike, separate from later publication versions.
use crate::{ambush::AmbushPrecisionPool, class_play::TargetBody};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LacerateHands {
    pub body: TargetBody,
    pub creature_type: String,
    pub hands: std::collections::BTreeMap<String, Option<String>>,
    pub recorded: u64,
    pub source: String,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LacerateAttack {
    pub target: String,
    pub hand: String,
    pub precision: AmbushPrecisionPool,
    pub fortitude_die: u32,
    pub dc_source: String,
    pub declared: u64,
    pub source: String,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LacerateOutcome {
    pub target: String,
    pub hand: String,
    pub started: u64,
    pub expires: u64,
    pub damage: i64,
    pub dc: i64,
    pub saved: bool,
    pub forgone_dice: [u32; 3],
    pub dropped: Option<String>,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PainfulStrikeTarget {
    pub body: TargetBody,
    pub creature_type: String,
    pub can_feel_pain: bool,
    pub recorded: u64,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PainfulStrikeAttack {
    pub target: String,
    pub precision: AmbushPrecisionPool,
    pub declared: u64,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PainfulStrikeEffect {
    pub target: String,
    pub precision: AmbushPrecisionPool,
    pub forgone_dice: [u32; 2],
    pub started: u64,
    pub expires: u64,
    pub pain_source: PainfulStrikeTarget,
    pub source: String,
}
