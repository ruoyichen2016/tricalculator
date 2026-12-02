//! Source-bound inanimate objects and native single-attack sunder resolution.
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SunderObjectKind {
    HeldWeapon,
    HeldShield,
    CarriedOrWornItem,
    WornArmor,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SunderGrip {
    Light,
    OneHanded,
    TwoHanded,
}

/// Explicit table adjudication of CPsi's "as part of" timing; neither choice
/// permits waiting for the outcome before deciding whether to spend focus.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SunderFocusTiming {
    BeforeAttack,
    AfterAttackRoll,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SunderDestructionFocus {
    pub timing: SunderFocusTiming,
    pub declared_before_roll: bool,
    pub source: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SunderHardnessOperation {
    DestructionAura,
    DestructionFocus,
    Adamantine,
}

/// Required when more than one hardness operation applies. It records an
/// actual sourced table adjudication, not a claimed universal rules ordering.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SunderHardnessOrder {
    pub operations: Vec<SunderHardnessOperation>,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SunderHardnessStep {
    pub operation: SunderHardnessOperation,
    pub before: u32,
    pub after: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SunderDefendingWeapon {
    pub equipment: String,
    pub grip: SunderGrip,
    /// Complete current ordinary weapon attack modifier. Excludes the
    /// sunder-specific grip modifier and relative creature-size bonus.
    pub attack_modifier: i32,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SunderObject {
    pub name: String,
    #[serde(default)]
    pub equipment: Option<String>,
    pub holder: String,
    pub kind: SunderObjectKind,
    pub size: crate::tactics::CreatureSize,
    /// Actual normal hardness, including material and enhancement increases.
    /// Destruction never changes this stored baseline.
    pub hardness: u32,
    pub maximum_hp: u32,
    pub current_hp: u32,
    pub defending_weapon: Option<SunderDefendingWeapon>,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NativeSunderRequest {
    pub event: String,
    pub object: String,
    pub die: u32,
    pub opposed_die: Option<u32>,
    /// Actual attacker/defender d20 pairs, used only after an exact tie.
    #[serde(default)]
    pub tie_rerolls: Vec<[u32; 2]>,
    pub damage_dice: Vec<u32>,
    pub concealment: u32,
    pub concealment_die: Option<u32>,
    pub concealment_retry: Option<u32>,
    #[serde(default)]
    pub destruction_focus: Option<SunderDestructionFocus>,
    #[serde(default)]
    pub hardness_order: Option<SunderHardnessOrder>,
    pub opportunities_resolved: bool,
    pub weapon_effective: bool,
    pub actual_context: bool,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SunderOutcome {
    #[serde(default)]
    pub monk_unarmed: bool,
    #[serde(default)]
    pub ki_adamantine: bool,
    /// Actual resolved dice, not the catalog's ordinary unarmed damage entry.
    #[serde(default)]
    pub damage_profile: Option<(usize, u32)>,
    #[serde(default)]
    pub destruction_mantle_sources: Vec<SunderMantleSource>,
    pub request: NativeSunderRequest,
    pub seconds: u64,
    pub weapon: crate::combat::WeaponSetup,
    pub object_before: SunderObject,
    pub attack_modifier: i32,
    pub opposed_modifier: Option<i32>,
    pub attack_total: i64,
    pub opposed_total: Option<i64>,
    pub armor_class: Option<i32>,
    pub improved_sunder: bool,
    pub hit: bool,
    pub rolled_damage: i64,
    pub damage_modifier: i32,
    pub damage_before_hardness: i64,
    pub normal_hardness: u32,
    pub effective_hardness: u32,
    pub adamantine_bypassed: bool,
    pub destruction_aura: Option<crate::magic::DivineMindAuraState>,
    #[serde(default)]
    pub spent_destruction_focus: Option<crate::magic::PsionicFocus>,
    #[serde(default)]
    pub hardness_steps: Vec<SunderHardnessStep>,
    pub hp_lost: u32,
    pub remaining_hp: u32,
    pub destroyed: bool,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SunderMantleSource {
    pub class_id: String,
    pub acquisition_source: String,
}
