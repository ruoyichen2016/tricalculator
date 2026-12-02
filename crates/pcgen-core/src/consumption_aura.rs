//! Complete Psionic p.10: paid power attempts and the Consumption reaction.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PowerManifesterResources {
    pub available: u32,
    pub maximum: u32,
    pub manifester_level: u32,
    pub registered: u64,
    pub source: String,
    pub known: BTreeMap<String, ManifestationPowerResource>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ManifestationPowerResource {
    /// Canonical native power identity, not a spell or a psi-like ability.
    pub power: String,
    pub power_level: u32,
    /// Explicit source input: the current power catalog has no PP-cost field.
    pub base_cost: u32,
    pub source: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PaidPowerStatus {
    /// Resources paid and native aura checks passed; no power effect created.
    PaidEffectsPending,
    FailedConcentration,
    FailedOtherCircumstances,
    PreventedByConsumption,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ConsumptionReaction {
    pub amount: u32,
    pub stolen: u32,
    pub gained: u32,
    pub prevented: bool,
    pub own_reserve_before: u32,
    pub own_reserve_after: u32,
    pub own_maximum: u32,
    pub aura_started: u64,
    pub aura_source: String,
    pub focus_source: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PaidPowerAttempt {
    #[serde(default)]
    pub baseline_manifester_level: Option<u32>,
    #[serde(default)]
    pub negative_level_penalty: u32,
    pub actor: String,
    pub resource: String,
    pub power: ManifestationPowerResource,
    pub manifester_level: u32,
    pub seconds: u64,
    pub cost: u32,
    pub paid: u32,
    pub reserve_before: u32,
    pub reserve_after: u32,
    pub corruption_passed: bool,
    pub other_circumstances_passed: bool,
    pub consumption_requested: bool,
    pub consumption: Option<ConsumptionReaction>,
    pub status: PaidPowerStatus,
    pub source: String,
}
