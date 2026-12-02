//! Complete Warrior curse consequences, separate from spell curses.
use serde::{Deserialize, Serialize};
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FamiliarGrowthBinding {
    pub master: String,
    pub effective_level: u32,
    pub intelligence_base: i32,
    pub natural_armor_adjustment: i32,
    pub registered_intelligence: i32,
    pub registered_armor_class: i32,
    pub source: String,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FamiliarFinesseFact {
    pub has_weapon_finesse: bool,
    pub source: String,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FamiliarTouchAttackTerms {
    pub master: String,
    pub master_base_attack: i32,
    pub strength_modifier: i32,
    pub dexterity_modifier: i32,
    pub uses_weapon_finesse: bool,
    pub size_modifier: i32,
    pub melee_touch_attack: i32,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FamiliarTouchAction {
    pub familiar: String,
    pub target: String,
    pub seconds: u64,
    pub source: String,
    #[serde(default)]
    pub attack: Option<FamiliarTouchAttackOutcome>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FamiliarTouchAttack {
    #[serde(default)]
    pub incorporeal_die: Option<u32>,
    pub die: u32,
    pub confirmation: Option<u32>,
    pub use_finesse: bool,
    pub shield_check_penalty: u32,
    pub other_attack_bonus: i32,
    pub other_touch_ac: i32,
    pub miss_chance: u32,
    pub percentile: Option<u32>,
    pub ordinary_context: bool,
    pub source: String,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FamiliarTouchAttackOutcome {
    pub die: u32,
    pub bonus: i64,
    pub touch_ac: i64,
    pub hit: bool,
    pub critical: bool,
    pub confirmation: Option<u32>,
    pub miss_chance: u32,
    pub percentile: Option<u32>,
    pub source: String,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FamiliarTouchDesignation {
    pub casting: String,
    pub familiar: String,
    pub seconds: u64,
    /// Eligibility/status diagnostic; it does not transfer or erase a charge.
    #[serde(default)]
    pub unavailable: Option<String>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FamiliarTouchContact {
    pub familiar: String,
    pub object: String,
    pub casting: String,
    pub seconds: u64,
    pub source: String,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FamiliarMasterLevel {
    pub effective_level: u32,
    pub source: String,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FamiliarBaseSaveBinding {
    pub master: String,
    pub included_base: [i32; 3],
    pub save_totals: [i32; 3],
    pub source: String,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FamiliarMasterBaseSaves {
    pub base: [i32; 3],
    pub source: String,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FamiliarSaveTerms {
    pub master: String,
    pub master_base: [i32; 3],
    pub familiar_base: [i32; 3],
    pub selected_base: [i32; 3],
    pub own_ability_modifiers: [i32; 3],
    pub base_plus_ability: [i32; 3],
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FamiliarNaturalAttackTerms {
    pub master: String,
    pub master_base_attack: i32,
    pub strength_modifier: i32,
    pub dexterity_modifier: i32,
    pub selected_ability: String,
    pub size_modifier: i32,
    pub melee_natural_attack: i32,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HexbladeFamiliarBinding {
    pub ritual_index: usize,
    pub actor: String,
    pub source: String,
    pub class_level: u32,
    pub retired: bool,
    pub death_pending: Option<HexbladeFamiliarDeath>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HexbladeFamiliarDeath {
    pub seconds: u64,
    pub class_level: u32,
    pub source: String,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OrdinaryFamiliarHealth {
    pub master: String,
    pub source: String,
    pub master_maximum_at_sync: i64,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FamiliarEnhancementBaseline {
    pub included: [u32; 3],
    pub scores: [i32; 3],
    pub source: String,
}
/// Resistance already present in the registered totals, excluding this spell.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FamiliarResistanceBaseline {
    pub included: [u32; 3],
    pub save_totals: [i32; 3],
    pub source: String,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AugmentFamiliarSession {
    #[serde(default)]
    pub guide_source: Option<String>,
    pub target: String,
    pub caster: String,
    pub concentration_until: u64,
    pub tail_seconds: u64,
    pub tail_until: Option<u64>,
    #[serde(default)]
    pub injuries: Vec<AugmentFamiliarInjury>,
    #[serde(default)]
    pub distractions: std::collections::BTreeMap<String, AugmentFamiliarDistraction>,
    #[serde(default)]
    pub grapple_maintenance: Vec<AugmentFamiliarGrappleMaintenance>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AugmentFamiliarGrappleMaintenance {
    pub turn: u64,
    pub seconds: u64,
    pub pinned: bool,
    pub die: u32,
    pub total: i64,
    pub dc: i64,
    pub passed: bool,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AugmentFamiliarDistraction {
    pub kind: crate::tactics::DetectionEnvironment,
    pub source: String,
    pub seconds: u64,
    pub die: u32,
    pub total: i64,
    pub dc: i64,
    pub passed: bool,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AugmentFamiliarInjury {
    pub seconds: u64,
    pub damage: i64,
    pub continuous: bool,
    pub die: Option<u32>,
    pub total: Option<i64>,
    pub passed: Option<bool>,
}
/// CW p.7. Payment is a sourced external transaction, not an invented purse.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HexbladeFamiliarRitual {
    pub species: String,
    pub material_payment_source: String,
    pub started: u64,
    pub completes_at: u64,
    pub ended: Option<u64>,
    pub completed: bool,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HexbladeFamiliarLoss {
    pub ritual_index: usize,
    pub died: bool,
    pub event_source: String,
    pub occurred: u64,
    pub fortitude_die: u32,
    pub saved: bool,
    pub save_facts: Vec<String>,
    pub experience_before: i64,
    pub experience_lost: u32,
    pub replacement_not_before: u64,
    pub calendar_source: String,
    pub days_per_year: u32,
    pub restored: Option<(u64, String)>,
}
/// Ex-Hexblade conversion is neither death nor voluntary dismissal.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HexbladeFamiliarDeparture {
    pub ritual_index: usize,
    pub species: String,
    pub converted_at: u64,
    pub departed: Option<(u64, String)>,
}
/// Complete Warrior pp.7–8: one exchange at a class-level acquisition.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HexbladeSpellReplacement {
    pub old_spell: String,
    pub new_spell: String,
    pub spell_level: u32,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HexbladeCurse {
    pub target: String,
    pub penalty: u32,
    pub dc: i64,
    pub expires: u64,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HexbladeCurseEnd {
    pub target: String,
    pub seconds: u64,
    pub removed: Vec<HexbladeCurse>,
    pub source: String,
}
