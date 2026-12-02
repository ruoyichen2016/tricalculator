//! Dragon #344 pp.102-103, independent of later similarly named feats.
use crate::ambush::AmbushPrecisionPool;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DazzlingIllumination {
    /// Sourced ambient light is consulted only if no native bright light
    /// establishes this position; it cannot override unresolved darkness.
    pub ambient_bright_self: bool,
    pub ambient_bright_target: bool,
    pub native_paths_uncovered: bool,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DazzlingStrikeAttack {
    pub target: String,
    pub precision: AmbushPrecisionPool,
    pub dice_forgone: u32,
    pub illumination: DazzlingIllumination,
    pub positions: [[i32; 2]; 2],
    pub planes: [crate::class_play::EncounterPlane; 2],
    pub native_light_anchors:
        std::collections::BTreeMap<String, ([i32; 2], crate::class_play::EncounterPlane)>,
    pub declared: u64,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RingTheEarAttack {
    pub target: String,
    pub precision: AmbushPrecisionPool,
    pub fortitude_die: u32,
    /// The magazine says class level without identifying a multiclass rule.
    /// This names one actual class, selected under the recorded adjudication.
    pub dc_class: String,
    pub dc_class_source: String,
    pub declared: u64,
    pub source: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SensoryAmbushKind {
    DazzlingStrike,
    RingTheEar,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SensoryAmbushSave {
    pub die: u32,
    pub bonus: i32,
    pub dc: i64,
    pub passed: bool,
    pub dc_class: String,
    pub class_level: u32,
    pub strength_modifier: i32,
    pub source: String,
}

/// Every paid qualified application persists independently. A saved Ring
/// application is retained as payment evidence but never causes deafness.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SensoryAmbushEffect {
    pub kind: SensoryAmbushKind,
    pub target: String,
    pub precision: AmbushPrecisionPool,
    pub forgone_dice: Vec<u32>,
    pub started: u64,
    pub expires: u64,
    pub save: Option<SensoryAmbushSave>,
    pub ended: Option<(u64, String)>,
    pub source: String,
}
