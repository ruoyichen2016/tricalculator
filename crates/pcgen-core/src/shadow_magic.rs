//! Shadow Magic (Tome of Magic): Mystery definitions and Shadowcaster progression.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MysteryGrade {
    #[default]
    Fundamental,
    Apprentice,
    Initiate,
    Master,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MysteryDefinition {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub path: String,
    #[serde(default)]
    pub grade: MysteryGrade,
    pub level: u32,
    #[serde(default)]
    pub school: String,
    #[serde(default)]
    pub subschool: Option<String>,
    #[serde(default)]
    pub descriptors: Vec<String>,
    #[serde(default)]
    pub classes: Vec<String>,
    #[serde(default)]
    pub casting_time: Option<String>,
    #[serde(default)]
    pub range: Option<String>,
    #[serde(default)]
    pub duration: Option<String>,
    #[serde(default)]
    pub saving_throw: Option<String>,
    #[serde(default)]
    pub spell_resistance: Option<bool>,
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub page: Option<u32>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShadowMagicClass {
    #[serde(default)]
    pub ability: String,
    #[serde(default)]
    pub fundamentals_known_by_level: BTreeMap<String, u32>,
    #[serde(default)]
    pub mysteries_known_by_level: BTreeMap<String, u32>,
    #[serde(default)]
    pub uses_per_mystery_by_level: BTreeMap<String, u32>,
    #[serde(default)]
    pub max_mystery_level_by_level: BTreeMap<String, u32>,
    #[serde(default)]
    pub grade_cast_mode: BTreeMap<String, String>,
}
