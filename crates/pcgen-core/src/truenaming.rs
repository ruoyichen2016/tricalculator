//! Truenaming (Tome of Magic): Utterance definitions and Truenamer progression.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UtteranceLexicon {
    #[default]
    EvolvingMind,
    CraftedTool,
    PerfectedMap,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UtteranceDefinition {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub lexicon: UtteranceLexicon,
    pub level: u32,
    #[serde(default)]
    pub classes: Vec<String>,
    #[serde(default)]
    pub range: Option<String>,
    #[serde(default)]
    pub duration: Option<String>,
    #[serde(default)]
    pub saving_throw: Option<String>,
    #[serde(default)]
    pub spell_resistance: bool,
    #[serde(default)]
    pub normal_effect: String,
    #[serde(default)]
    pub reversed_effect: Option<String>,
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub page: Option<u32>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TruenamingClass {
    #[serde(default)]
    pub ability: String,
    #[serde(default)]
    pub evolving_mind_known_by_level: BTreeMap<String, u32>,
    #[serde(default)]
    pub crafted_tool_known_by_level: BTreeMap<String, u32>,
    #[serde(default)]
    pub perfected_map_known_by_level: BTreeMap<String, u32>,
    #[serde(default)]
    pub max_level_by_lexicon_and_level: BTreeMap<String, BTreeMap<String, u32>>,
    #[serde(default)]
    pub law_of_resistance: bool,
    #[serde(default)]
    pub law_of_sequence: bool,
}
