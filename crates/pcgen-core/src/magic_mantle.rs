//! Explicit original purchase evidence; no reconstructed reference-format data.
use serde::{Deserialize, Serialize};
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MagicSkillReconciliation {
    pub skill: String,
    pub original_ranks: f64,
    pub prior_cross_class_points: u32,
    pub additional_ranks: f64,
    pub resulting_ranks: f64,
    pub character_level: u32,
    pub source: String,
    pub mantle_sources: Vec<(String, String)>,
}
