//! Native ongoing performances and listener-specific persistence.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
fn normal_linger_seconds() -> u64 {
    30
}
/// One actual lore check. This is distinct from a stateless preview and from
/// the GM's eventual answer to the question.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BardicKnowledgeEvent {
    pub question: String,
    pub die: u32,
    pub difficulty: u32,
    pub bard_level: u32,
    pub intelligence_modifier: i32,
    pub history_synergy: i32,
    pub other_insight: i32,
    pub competing_insight: i32,
    pub fate_increase: i32,
    #[serde(default)]
    pub fate_mantle_increase: i32,
    pub total: i64,
    pub passed: bool,
    pub seconds: u64,
    pub source: String,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GreatnessPerformance {
    #[serde(default = "normal_linger_seconds")]
    pub linger_seconds: u64,
    pub performing: bool,
    pub listeners: BTreeMap<String, Option<u64>>,
}
/// Explicit source facts for one Break Enchantment check.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FreedomReleaseCheck {
    pub effect_name: String,
    pub enchantment_transmutation_or_curse: bool,
    pub caster_level: u32,
    pub spell_level: u32,
    pub dispellable: bool,
    pub cursed_item: bool,
    pub roll: u32,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FreedomReleaseResult {
    pub effect_name: String,
    pub total: u32,
    pub difficulty: u32,
    pub eligible: bool,
    pub released: bool,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FreedomPerformance {
    pub target: String,
    pub caster_level: u32,
    pub completes_at: u64,
    pub concentration_until: u64,
}
/// SRD Bard, Inspire Heroics: one full round of hearing before benefits.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HeroicsListener {
    pub ready_at: u64,
    pub expires: Option<u64>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HeroicsPerformance {
    #[serde(default = "normal_linger_seconds")]
    pub linger_seconds: u64,
    pub performing: bool,
    pub listeners: BTreeMap<String, HeroicsListener>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CouragePerformance {
    #[serde(default = "normal_linger_seconds")]
    pub linger_seconds: u64,
    pub bonus: i32,
    pub performing: bool,
    /// None while hearing the performance; otherwise expiration after five rounds.
    pub listeners: BTreeMap<String, Option<u64>>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CompetencePerformance {
    pub target: String,
    pub skill: String,
    pub maximum_until: u64,
    pub concentration_until: u64,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CountersongPerformance {
    pub perform_skill: String,
    pub check_total: i64,
    pub round_until: u64,
    pub maximum_until: u64,
    pub listeners: Vec<String>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FascinatePerformance {
    pub targets: Vec<String>,
    pub maximum_until: u64,
    pub concentration_until: u64,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FascinateRequest {
    pub perform_skill: String,
    pub perform_roll: u32,
    /// Targets confirmed to see, hear, and pay attention to the bard.
    pub will_rolls: BTreeMap<String, u32>,
    #[serde(default)]
    pub penetration_rolls: BTreeMap<String, u32>,
    pub peaceful_and_mutually_visible: bool,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BardSuggestion {
    #[serde(default)]
    pub resistance: Option<SuggestionResistance>,
    pub target: String,
    pub instruction: String,
    pub expires: u64,
    pub completed: bool,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SuggestionResistance {
    pub caster_level: u32,
    pub lowered_on_delivery: bool,
    /// None means no original resistance check while resistance was lowered.
    pub resisted: Option<bool>,
    pub die: Option<u32>,
}
/// Original successful music-SLA parameters, separate from its mutable task state.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BardSuggestionSource {
    pub target: String,
    pub started: u64,
    pub bard_level: u32,
    pub native_hit_dice: u32,
    pub baseline_caster_level: u32,
    pub caster_level: u32,
    pub save_dc: i32,
    pub mass: bool,
    pub duration_seconds: u64,
    pub expires: u64,
    pub hamper: Option<crate::spelltheft::HamperMagicEffect>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SuggestionTarget {
    pub will_roll: u32,
    pub penetration_roll: Option<u32>,
    pub understands_language: bool,
    pub reasonable_save_penalty: u32,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BardSuggestionRequest {
    pub instruction: String,
    pub reasonable_and_not_obviously_harmful: bool,
    pub mass: bool,
    pub targets: BTreeMap<String, SuggestionTarget>,
}

/// Damage events awaiting a check for the current concentrating performance.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PerformanceInjury {
    pub damage: i64,
    pub continuous: bool,
}
