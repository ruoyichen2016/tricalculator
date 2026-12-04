//! Dragon Shaman auras, draconic adaptations, ventriloquism, and Dragon Commune.
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

define_play_section! {
    /// Dragon Shaman auras, draconic adaptations, ventriloquism, and Dragon Commune.
    pub struct DraconicPlay {
        pub draconic_aura: Option<crate::dragon_aura::DraconicAura>,
        pub draconic_vigor_last_turn: Option<u64>,
        pub shared_draconic_adaptation: Option<crate::dragon_aura::SharedDraconicAdaptation>,
        pub draconic_adaptation_effects: BTreeMap<String, crate::dragon_aura::DraconicAdaptationEffect>,
        pub draconic_adaptation_activations: Vec<crate::dragon_aura::DraconicAdaptationActivation>,
        pub draconic_feather_descents: Vec<crate::dragon_aura::DraconicFeatherDescent>,
        pub draconic_adaptation_magic_suppressed: bool,
        pub draconic_adaptation_suppression_sources: BTreeMap<String, BTreeSet<String>>,
        pub draconic_ventriloquism: BTreeMap<String, crate::dragon_aura::VentriloquismProjection>,
        pub dragon_commune: Option<DragonCommune>,
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DragonCommune {
    #[serde(default)]
    pub distractions: Vec<DragonCommuneDistraction>,
    #[serde(default)]
    pub casting_maintained_until: u64,
    #[serde(default)]
    pub injuries: Vec<DragonCommuneInjury>,
    #[serde(default)]
    pub end_reason: Option<String>,
    pub ready_at: u64,
    pub expires: u64,
    pub question_limit: u32,
    pub ended: bool,
    pub answers: Vec<DragonCommuneAnswer>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DragonCommuneDistractionKind {
    VigorousMotion,
    ViolentMotion,
    WindRain,
    WindDebris,
    Grappling,
    Entangled,
    DistractingSpell { save_dc: u32 },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DragonCommuneDistraction {
    pub kind: DragonCommuneDistractionKind,
    pub source: String,
    pub seconds: u64,
    pub die: u32,
    pub total: i64,
    pub difficulty: i64,
    pub passed: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DragonCommuneInjury {
    pub damage: i64,
    pub continuous: bool,
    pub die: Option<u32>,
    pub total: Option<i64>,
    pub passed: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DragonCommuneAnswer {
    pub question: String,
    pub answer: String,
    pub source: String,
}
