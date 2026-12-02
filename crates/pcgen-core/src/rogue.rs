//! Persistent delayed class defenses.
use serde::{Deserialize, Serialize};
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SlipperyMindRetry {
    pub casting: String,
    pub save: crate::magic::SaveKind,
    pub dc: i32,
    pub due_seconds: u64,
    pub resolved: bool,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AbilityRecoveryDay {
    #[serde(default)]
    pub care: Option<AbilityRecoveryCare>,
    pub target: String,
    pub started: u64,
    pub completed: u64,
    pub complete_bed_rest: bool,
    pub restored: std::collections::BTreeMap<String, u32>,
    pub source: String,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AbilityRecoveryCare {
    pub healer: String,
    pub die: u32,
    pub total: i64,
    pub passed: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TrapRecord {
    pub search_dc: u32,
    pub disable_dc: u32,
    pub magical: bool,
    /// Spike growth/stones and other explicitly nondisarmable hazards.
    pub disarmable: bool,
    pub discovered: bool,
    pub disabled: bool,
    pub party_can_bypass: bool,
    pub triggered: bool,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TrapWeaponAttackRequest {
    pub event: String,
    pub trap: String,
    pub source_actor: String,
    pub source: String,
    pub die: u32,
    pub attack_modifier: i32,
    /// Actual AC after all other situational effects, excluding Trap Sense.
    pub baseline_ac: i32,
    pub denied_dexterity: bool,
    pub delivery: crate::tactics::PhysicalWeaponSource,
    pub traits: Vec<crate::combat::WeaponTrait>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TrapWeaponAttack {
    pub request: TrapWeaponAttackRequest,
    pub trap_snapshot: TrapRecord,
    pub seconds: u64,
    pub attack_total: i32,
    pub trap_sense_dodge: i32,
    pub armor_class: i32,
    pub hit: bool,
}
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TrapAction {
    Search,
    Disable,
    Bypass,
}
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TrapTools {
    Improvised,
    Ordinary,
    Masterwork,
}
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DeviceComplexity {
    Simple,
    Tricky,
    Difficult,
    Wicked,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TrapWork {
    pub tools: TrapTools,
    pub included_tool_modifier: i32,
    pub complexity: DeviceComplexity,
    pub time_dice: Vec<u32>,
    pub leave_no_trace: bool,
    pub uninterrupted: bool,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IncomingDamageSource {
    WeaponOrBlow,
    Spell,
    SpecialAbility,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DefensiveRollRequest {
    /// Damage after DR/resistance, before temporary HP absorption.
    pub damage: i64,
    pub source: IncomingDamageSource,
    pub aware: bool,
    pub denied_dexterity: bool,
    pub reflex_roll: u32,
    pub massive_damage_roll: Option<u32>,
}
