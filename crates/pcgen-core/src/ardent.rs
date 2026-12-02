//! Complete Psionic pp.5-8: explicit Ardent learning and mantle acquisition.
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ArdentHistoricalLearning {
    pub character_level: u32,
    pub wisdom: i32,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ArdentLearningLevel {
    pub class_level: u32,
    pub character_level: u32,
    pub wisdom: i32,
    pub manifester_level: u32,
    pub historical: bool,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ArdentMantle {
    pub mantle: String,
    pub acquisition_class_level: u32,
    pub character_level: u32,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ArdentPower {
    pub power: String,
    pub power_name: String,
    pub mantle: String,
    pub power_level: u32,
    pub minimum_power_points: u32,
    pub acquisition_class_level: u32,
    pub character_level: u32,
    pub exhausted_choice: bool,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ArdentPriorityDecision {
    pub class_level: u32,
    pub demoted: Option<String>,
    pub promoted: Option<String>,
    pub catch_up_required: bool,
    pub catch_up_completed: Option<u32>,
    pub source: String,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ArdentSense {
    pub sense: crate::magic::LightDarknessSense,
    pub mantle_slot: u32,
    pub acquisition_class_level: u32,
    pub mantle_source: String,
}

pub const MANTLE_LEVELS: [u32; 6] = [1, 1, 2, 5, 10, 15];

pub fn powers_known(class_level: u32) -> u32 {
    if (1..=20).contains(&class_level) {
        class_level + 1
    } else {
        0
    }
}

pub fn power_acquisition_level(slot: u32) -> Option<u32> {
    match slot {
        1 | 2 => Some(1),
        3..=21 => Some(slot - 1),
        _ => None,
    }
}
