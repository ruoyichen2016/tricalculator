//! Complete Psionic pp.65–66: source membership, independent of power effects.
//! Printed list names are retained; no spell or executable effect is synthesized.
use serde::{Deserialize, Serialize};
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AugmentSelection {
    #[serde(default)]
    pub stygian_points: Option<u32>,
    /// None omits drain; Some(false) selects Power Drain, Some(true) Greater.
    #[serde(default)]
    pub power_drain: Option<bool>,
    #[serde(default)]
    pub additional_sneak_points: Option<u32>,
    #[serde(default)]
    pub unfocusing_points: Option<u32>,
    #[serde(default)]
    pub stunning_points: Option<u32>,
    #[serde(default)]
    pub synaptic_points: Option<u32>,
    pub solid_points: Option<u32>,
    pub mental_assault: Option<(u32, String)>,
    pub ghost_touch: bool,
    #[serde(default)]
    pub ignore_concealment: bool,
    #[serde(default)]
    pub deceptive_strike: bool,
    #[serde(default)]
    pub planar_attack: Option<(u32, String)>,
    #[serde(default)]
    pub aligned_attack: Option<String>,
    #[serde(default)]
    pub sneak_attack_undead: bool,
    #[serde(default)]
    pub sneak_attack_constructs: bool,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PowerAcquisition {
    pub power: String,
    pub power_level: u32,
    pub class_level: u32,
    pub character_level: u32,
    pub intelligence: i32,
    pub source: String,
}
pub const FIRST_LEVEL_POWERS: &[&str] = &[
    "Adrenaline Boost",
    "Burst",
    "Catfall",
    "Chameleon",
    "Compression",
    "Conceal Thoughts",
    "Deaden Blow",
    "Detect Psionics",
    "Dimensional Pocket",
    "Distract",
    "Empty Mind",
    "Extend Range",
    "Far Hand",
    "Float",
    "Grease, Psionic",
    "Know Direction and Location",
    "Mighty Spring",
    "Precognition, Defensive",
    "Precognition, Offensive",
    "Prescience, Offensive",
    "Sensory Gloom",
    "Skate",
    "Synesthete",
];
pub const SECOND_LEVEL_POWERS: &[&str] = &[
    "Animal Affinity",
    "Biofeedback",
    "Body Equilibrium",
    "Cloud Mind",
    "Concealing Amorpha",
    "Detect Hostile Intent",
    "Elfsight",
    "Energy Adaptation, Specified",
    "Evade Attack",
    "Extend Reach",
    "Identify, Psionic",
    "Knock, Psionic",
    "Levitate, Psionic",
    "Moment of Insight",
    "Prowess",
    "Psionic Lock",
    "See Invisibility, Psionic",
    "Stygian Weapon",
    "Thought Shield",
    "Tongues, Psionic",
    "Zone of Alertness",
];
pub const THIRD_LEVEL_POWERS: &[&str] = &[
    "Concealing Amorpha, Greater",
    "Danger Sense",
    "Darkvision, Psionic",
    "Eradicate Invisibility",
    "Escape Detection",
    "Evade Burst",
    "Keen Edge, Psionic",
    "Mental Barrier",
    "Speak with Dead, Psionic",
    "Touchsight",
    "Ubiquitous Vision",
];
pub const FOURTH_LEVEL_POWERS: &[&str] = &[
    "Aura Sight",
    "Death Urge",
    "Detect Remote Viewing",
    "Dimension Door, Psionic",
    "Freedom of Movement, Psionic",
    "Mindwipe",
    "Steadfast Perception",
    "Trace Teleport",
    "Wall of Ectoplasm",
];
pub const FIFTH_LEVEL_POWERS: &[&str] = &[
    "Adapt Body",
    "Catapsi",
    "Ethereal Agent",
    "Power Resistance",
    "Psychofeedback",
    "True Seeing, Psionic",
];
pub const SIXTH_LEVEL_POWERS: &[&str] = &[
    "Aura Alteration",
    "Cloud Mind, Mass",
    "Contingency, Psionic",
    "Dispelling Buffer",
    "Mind Blank, Personal",
    "Retrieve",
    "Suspend Life",
    "Temporal Acceleration",
];
pub fn power_catalog() -> impl Iterator<Item = (&'static str, u32)> {
    [
        FIRST_LEVEL_POWERS,
        SECOND_LEVEL_POWERS,
        THIRD_LEVEL_POWERS,
        FOURTH_LEVEL_POWERS,
        FIFTH_LEVEL_POWERS,
        SIXTH_LEVEL_POWERS,
    ]
    .into_iter()
    .enumerate()
    .flat_map(|(index, names)| names.iter().map(move |name| (*name, index as u32 + 1)))
}
/// Table 1–5, printed p.15; prestige advancement is not inferred.
pub fn maximum_power_level(class_level: u32) -> u32 {
    if class_level == 0 {
        0
    } else {
        (1 + (class_level.min(20) - 1) / 3).min(6)
    }
}
/// Only transcribed source membership is returned. Unknown is not permission.
pub fn power_level(name: &str) -> Option<u32> {
    power_catalog()
        .find(|(power, _)| power.eq_ignore_ascii_case(name.trim()))
        .map(|(_, level)| level)
}
