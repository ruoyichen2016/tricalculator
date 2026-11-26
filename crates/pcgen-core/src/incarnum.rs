//! Incarnum progression is neither spellcasting nor martial advancement.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IncarnumClass {
    #[serde(default)]
    pub entry_essentia: u32,
    pub levels: BTreeMap<String, IncarnumLevel>,
    #[serde(default)]
    pub investments: BTreeMap<String, u32>,
}
impl IncarnumClass {
    pub fn at_level(&self, level: u32) -> Option<&IncarnumLevel> {
        self.levels.get(&level.to_string())
    }
}
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IncarnumLevel {
    pub essentia: u32,
    #[serde(default)]
    pub soulmelds: u32,
    #[serde(default)]
    pub binds: u32,
    #[serde(default)]
    pub chakras: Vec<String>,
    #[serde(default)]
    pub totem_capacity_bonus: u32,
}

/// Declarative soulmeld definition (`[[soulmelds]]` in RAW TOML).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SoulmeldDefinition {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub classes: Vec<String>,
    #[serde(default)]
    pub descriptors: Vec<String>,
    #[serde(default)]
    pub chakras: Vec<String>,
    #[serde(default)]
    pub alignment_restrictions: Vec<String>,
    #[serde(default)]
    pub saving_throw: Option<String>,
    #[serde(default)]
    pub spell_resistance: bool,
    #[serde(default)]
    pub essentia_capacity_note: Option<String>,
    #[serde(default)]
    pub essentia_effect: String,
    #[serde(default)]
    pub chakra_effects: BTreeMap<String, String>,
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub page: Option<u32>,
}
