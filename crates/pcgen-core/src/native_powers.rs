//! Native power mechanics and source-bound class manifestations.
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NativePower {
    ForceScreen,
    Vigor,
    Burst,
    Chameleon,
    OffensivePrecognition,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NativePowerClass {
    /// Before class selection was introduced, every stored native attempt and
    /// effect came from the Divine Mind entry point.
    #[default]
    DivineMind,
    Ardent,
    Lurk,
}

impl NativePowerClass {
    pub fn name(self) -> &'static str {
        match self {
            Self::DivineMind => "Divine Mind",
            Self::Ardent => "Ardent",
            Self::Lurk => "Lurk",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NativePowerDatabase {
    pub format: String,
    pub powers: Vec<NativePowerDefinition>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NativePowerDefinition {
    pub power: NativePower,
    pub name: String,
    pub mantle: String,
    pub level: u32,
    pub base_cost: u32,
    pub duration_seconds_per_level: u32,
    #[serde(default)]
    pub fixed_duration_seconds: Option<u32>,
    pub display: String,
    pub source: String,
    pub effect: NativePowerMechanics,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum NativePowerMechanics {
    ForceShield {
        base_bonus: u32,
        additional_points_per_bonus: u32,
    },
    Vigor {
        base_temporary_hp: u32,
        temporary_hp_per_additional_point: u32,
    },
    LandSpeed {
        feet: u32,
    },
    HideEnhancement {
        bonus: u32,
    },
    AttackInsight {
        base_bonus: u32,
        points_per_bonus: u32,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum PowerConcentrationRoll {
    Die { die: u32 },
    ExpendFocus,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum PowerDistraction {
    Defensive,
    Grappled,
    Entangled,
    SuppressDisplay,
    Injury { damage_event: usize },
    VigorousMotion,
    ViolentMotion,
    ExtraordinaryMotion,
    BlindingWindRain,
    WindDrivenDebris,
    NondamagingSpell { casting: String, round: u32 },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PowerConcentrationInput {
    pub distraction: PowerDistraction,
    pub roll: PowerConcentrationRoll,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PowerManifestRequest {
    pub attempt: String,
    pub power: NativePower,
    #[serde(default)]
    pub additional_points: u32,
    #[serde(default)]
    pub checks: Vec<PowerConcentrationInput>,
    pub source: String,
    pub actual_opportunities_and_other_distractions_resolved: bool,
}

/// The class is mandatory for new generic manifestations. The older request
/// remains intact for callers of the Divine Mind compatibility entry point.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ClassPowerManifestRequest {
    pub class: NativePowerClass,
    pub manifestation: PowerManifestRequest,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NativePowerAcquisition {
    pub native_power_id: String,
    pub learned_slot: u32,
    pub mantle: String,
    pub acquisition_class_level: u32,
    pub character_level: u32,
    pub source: String,
    pub mantle_source: String,
    /// Present for Ardent's explicit live or historical learning context.
    pub learning_source: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PowerConcentrationOutcome {
    pub input: PowerConcentrationInput,
    pub dc: i64,
    pub total: i64,
    pub passed: bool,
    pub combat_manifestation_bonus: i32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NativePowerAttempt {
    #[serde(default)]
    pub swift_action: bool,
    #[serde(default)]
    pub class: NativePowerClass,
    /// Legacy attempts keep absent acquisition evidence; it is not invented.
    #[serde(default)]
    pub acquisition: Option<NativePowerAcquisition>,
    pub request: PowerManifestRequest,
    pub native_power_id: String,
    pub learned_slot: u32,
    pub seconds: u64,
    pub manifester_level: u32,
    pub wisdom: i32,
    pub save_dc: i32,
    pub cost: u32,
    pub reserve_before: u32,
    pub reserve_after: u32,
    pub checks: Vec<PowerConcentrationOutcome>,
    pub manifested: bool,
    pub effect: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NativePowerEffect {
    #[serde(default)]
    pub class: NativePowerClass,
    #[serde(default)]
    pub acquisition: Option<NativePowerAcquisition>,
    #[serde(default)]
    pub manifestation_source: Option<String>,
    pub power: NativePower,
    pub amount: u32,
    pub manifester_level: u32,
    pub started: u64,
    pub expires: u64,
    pub source: String,
    pub ended: Option<(u64, String)>,
    /// Only remaining Vigor HP are withheld during actual suppression.
    pub suppressed_temporary_hp: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NativePowerSuppression {
    pub started: u64,
    pub ended: Option<u64>,
    pub source: String,
}
