//! Native requests for environmental checks.
use serde::{Deserialize, Serialize};
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExternalEnduranceTreatment {
    NotPresent,
    AlreadyIncluded,
    AddFeatBonus,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EnduranceSituation {
    SwimmingNonlethal,
    ContinueRunning,
    ForcedMarchNonlethal,
    HoldBreath,
    StarvationOrThirstNonlethal,
    HeatOrColdNonlethal,
    SuffocationDamage,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EnvironmentalCheckRequest {
    pub situation: EnduranceSituation,
    pub die: u32,
    /// The environment determines the DC, including any repeated-check increase.
    pub difficulty: u32,
}

#[derive(Debug, Clone, Serialize)]
pub struct EnvironmentalCheckResult {
    pub base_bonus: i32,
    pub endurance_bonus: i32,
    pub total: i64,
    pub saving_throw: bool,
    pub success: bool,
}
