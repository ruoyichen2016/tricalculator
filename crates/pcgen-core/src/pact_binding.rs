//! Pact Magic (Tome of Magic): Vestige definitions and Binder class progression.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VestigeDefinition {
    pub id: String,
    pub name: String,
    pub level: u32,
    pub binding_dc: u32,
    #[serde(default)]
    pub special_requirement: Option<String>,
    #[serde(default)]
    pub sign: String,
    #[serde(default)]
    pub influence: String,
    #[serde(default)]
    pub granted_abilities: Vec<String>,
    #[serde(default)]
    pub alignment_note: Option<String>,
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub page: Option<u32>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PactBindingClass {
    #[serde(default)]
    pub max_vestige_level_by_level: BTreeMap<String, u32>,
    #[serde(default)]
    pub simultaneous_vestiges_by_level: BTreeMap<String, u32>,
    #[serde(default)]
    pub pact_augmentations_by_level: BTreeMap<String, u32>,
    #[serde(default)]
    pub soul_guardian_immunities: BTreeMap<String, Vec<String>>,
}
