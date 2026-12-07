//! Entity-level TOML schemas for RAW rulebook definitions.

use crate::native::{CastingAdvance, ClassFeatPool, FeatChoice, NativeCasting};
use pcgen_core::build::CoverageState;
use pcgen_core::magic::{ClassMagic, MetamagicCost, SpellProfile, SpellRule};
use pcgen_core::{
    AbilityRule, AlternateRacialTrait, AttackProgression, CompanionBonus, DamageReduction, Effect,
    HitDieTransform, MonsterChassisKind, MovementTransform, MysteryGrade, NaturalAttack, Predicate,
    RaceBranchAxis, RacePlayability, RacialTraitSlot, SaveProgression, SizeTransform, TemplateKind,
    UtteranceLexicon,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TomlSkill {
    pub id: String,
    pub name: String,
    pub key_stat: String,
    #[serde(default)]
    pub trained_only: bool,
    #[serde(default)]
    pub armor_check: bool,
    #[serde(default)]
    pub type_tags: Vec<String>,
    #[serde(default)]
    pub page: Option<u32>,
    #[serde(default)]
    pub supersedes: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum TomlDamageReduction {
    Simple(String),
    Conditional {
        value: String,
        #[serde(default)]
        condition: Option<Predicate>,
    },
}

impl TomlDamageReduction {
    pub(super) fn to_damage_reduction(&self) -> DamageReduction {
        match self {
            Self::Simple(value) => DamageReduction {
                value: value.clone(),
                condition: None,
            },
            Self::Conditional { value, condition } => DamageReduction {
                value: value.clone(),
                condition: condition.clone(),
            },
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TomlRace {
    pub id: String,
    pub name: String,
    #[serde(default = "default_medium_size")]
    pub size: String,
    #[serde(default = "default_speed_30")]
    pub speed_feet: i32,
    #[serde(default = "default_humanoid")]
    pub creature_type: String,
    #[serde(default)]
    pub subtypes: Vec<String>,
    #[serde(default)]
    pub ability_adjustments: BTreeMap<String, i32>,
    #[serde(default)]
    pub favored_class: Option<String>,
    #[serde(default)]
    pub extra_skill_points_per_level: Option<u32>,
    #[serde(default)]
    pub skill_multiplier: Option<u32>,
    #[serde(default)]
    pub bonus_first_level_feat: bool,
    #[serde(default)]
    pub vision: Vec<String>,
    #[serde(default)]
    pub playable: Option<bool>,
    #[serde(default)]
    pub playability: Option<RacePlayability>,
    #[serde(default)]
    pub level_adjustment: Option<i32>,
    #[serde(default)]
    pub racial_hd: Option<u32>,
    #[serde(default)]
    pub racial_hit_die: Option<u32>,
    #[serde(default)]
    pub damage_reduction: Vec<TomlDamageReduction>,
    #[serde(default)]
    pub requirements: Vec<Predicate>,
    #[serde(default)]
    pub effects: Vec<Effect>,
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub page: Option<u32>,
    #[serde(default)]
    pub supersedes: Vec<String>,
    /// Canonical parent species family for derived branches (`None` for base/root species).
    #[serde(default)]
    pub species_family: Option<String>,
    /// Structured race-branch axis (`base`, `subrace`, `environmental`, `dragonblood`, ...).
    #[serde(default)]
    pub branch_axis: RaceBranchAxis,
    /// Explicit ancestry eligibility tags (e.g. `["Elf", "Human"]`, `["Elf", "Dragonblood"]`).
    #[serde(default)]
    pub counts_as: Vec<String>,
    /// Structured racial ability rules (e.g. PF1 Human flexible ability bonus).
    #[serde(default)]
    pub ability_rules: BTreeMap<String, AbilityRule>,
    /// Named, addressable racial trait nodes feeding the Racial `SlotTree` (`traits.*`).
    #[serde(default)]
    pub racial_traits: Vec<RacialTraitSlot>,
    /// Named Alternate Racial Trait (ART) patches targeting `traits.*` slots.
    #[serde(default)]
    pub alternate_racial_traits: Vec<AlternateRacialTrait>,
}

fn default_medium_size() -> String {
    "M".to_string()
}

fn default_speed_30() -> i32 {
    30
}

fn default_humanoid() -> String {
    "Humanoid".to_string()
}

/// Age-range-gated species effect declared on a `[[true_dragons]]` entry.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TomlDragonAgeEffect {
    pub min_age_index: u32,
    #[serde(default)]
    pub max_age_index: Option<u32>,
    pub effect: Effect,
}

/// Compact per-age override row inside a `[[true_dragons]]` species block.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TomlDragonAgeTierSpec {
    #[serde(default)]
    pub id: Option<String>,
    #[serde(default)]
    pub name: Option<String>,
    pub size: String,
    #[serde(default)]
    pub racial_hd: Option<u32>,
    #[serde(default)]
    pub natural_armor: Option<i32>,
    #[serde(default)]
    pub speed_feet: Option<i32>,
    #[serde(default)]
    pub playable: Option<bool>,
    #[serde(default)]
    pub playability: Option<RacePlayability>,
    #[serde(default)]
    pub level_adjustment: Option<i32>,
    #[serde(default)]
    pub page: Option<u32>,
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub damage_reduction: Vec<TomlDamageReduction>,
    #[serde(default)]
    pub ability_adjustments: BTreeMap<String, i32>,
    #[serde(default)]
    pub extra_effects: Vec<Effect>,
    #[serde(default)]
    pub requirements: Vec<Predicate>,
}

/// Parametric 12-age True Dragon species declaration (`[[true_dragons]]`).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TomlTrueDragonSpecies {
    #[serde(default)]
    pub species_id: Option<String>,
    pub species_name: String,
    pub id_prefix: String,
    #[serde(default = "default_dragon_family")]
    pub species_family: String,
    #[serde(default = "default_dragon_counts_as")]
    pub counts_as: Vec<String>,
    #[serde(default = "default_dragon_type")]
    pub creature_type: String,
    #[serde(default)]
    pub subtypes: Vec<String>,
    pub speed_feet: i32,
    #[serde(default = "default_dragon_vision")]
    pub vision: Vec<String>,
    pub base_hd: u32,
    #[serde(default = "default_dragon_hit_die")]
    pub racial_hit_die: u32,
    #[serde(default = "default_true_flag")]
    pub emit_standard_dragon_traits: bool,
    #[serde(default)]
    pub natural_armor_reason: Option<String>,
    #[serde(default)]
    pub page: Option<u32>,
    #[serde(default)]
    pub source_book: Option<String>,
    #[serde(default)]
    pub base_effects: Vec<Effect>,
    #[serde(default)]
    pub age_effects: Vec<TomlDragonAgeEffect>,
    pub tiers: Vec<TomlDragonAgeTierSpec>,
}

/// Tier-index-gated effect shared across a range of tiers in a `[[tiered_species]]` block.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TomlTierScopedEffect {
    #[serde(default)]
    pub min_tier: u32,
    #[serde(default)]
    pub max_tier: Option<u32>,
    pub effect: Effect,
}

/// Compact per-tier delta entry inside a `[[tiered_species]]` block.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TomlMonsterTierEntry {
    pub id: String,
    pub name: String,
    pub tier_label: String,
    pub size: String,
    pub racial_hd: u32,
    #[serde(default)]
    pub racial_hit_die: Option<u32>,
    #[serde(default)]
    pub speed_feet: Option<i32>,
    #[serde(default)]
    pub vision: Option<Vec<String>>,
    #[serde(default)]
    pub subtypes: Option<Vec<String>>,
    #[serde(default)]
    pub natural_armor: Option<i32>,
    #[serde(default)]
    pub playable: Option<bool>,
    #[serde(default)]
    pub playability: Option<RacePlayability>,
    #[serde(default)]
    pub level_adjustment: Option<i32>,
    #[serde(default)]
    pub page: Option<u32>,
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub damage_reduction: Vec<TomlDamageReduction>,
    #[serde(default)]
    pub ability_adjustments: BTreeMap<String, i32>,
    #[serde(default)]
    pub extra_effects: Vec<Effect>,
    #[serde(default)]
    pub requirements: Vec<Predicate>,
}

/// Parametric tiered monster species declaration (`[[tiered_species]]`).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TomlTieredSpecies {
    pub species_id: String,
    pub species_family: String,
    pub chassis: MonsterChassisKind,
    pub creature_type: String,
    #[serde(default)]
    pub subtypes: Vec<String>,
    #[serde(default)]
    pub counts_as: Vec<String>,
    pub speed_feet: i32,
    pub racial_hit_die: u32,
    #[serde(default)]
    pub vision: Vec<String>,
    #[serde(default)]
    pub natural_armor_reason: Option<String>,
    #[serde(default)]
    pub page: Option<u32>,
    #[serde(default)]
    pub source_book: Option<String>,
    #[serde(default)]
    pub base_effects: Vec<Effect>,
    #[serde(default)]
    pub scoped_effects: Vec<TomlTierScopedEffect>,
    #[serde(default)]
    pub post_effects: Vec<Effect>,
    pub tiers: Vec<TomlMonsterTierEntry>,
}

/// Parametric Hydra species payload inside `[[parametric_species]]` (`kind = "hydra"`).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TomlParametricHydra {
    pub species_id: String,
    #[serde(default = "default_hydra_family")]
    pub species_family: String,
    #[serde(default = "default_hydra_counts_as")]
    pub counts_as: Vec<String>,
    #[serde(default = "default_hydra_type")]
    pub creature_type: String,
    #[serde(default)]
    pub subtypes: Vec<String>,
    #[serde(default = "default_hydra_size")]
    pub size: String,
    #[serde(default = "default_hydra_speed")]
    pub speed_feet: i32,
    #[serde(default = "default_hydra_hit_die")]
    pub racial_hit_die: u32,
    #[serde(default = "default_hydra_vision")]
    pub vision: Vec<String>,
    #[serde(default = "default_hydra_min_heads")]
    pub min_heads: u32,
    #[serde(default = "default_hydra_max_heads")]
    pub max_heads: u32,
    #[serde(default = "default_hydra_base_str")]
    pub base_str_delta: i32,
    #[serde(default = "default_hydra_na_offset")]
    pub natural_armor_offset: i32,
    #[serde(default = "default_hydra_fh_base")]
    pub fast_healing_base: u32,
    #[serde(default)]
    pub playable: Option<bool>,
    #[serde(default)]
    pub playability: Option<RacePlayability>,
    #[serde(default)]
    pub level_adjustment: Option<i32>,
    #[serde(default)]
    pub natural_armor_reason: Option<String>,
    #[serde(default)]
    pub fast_healing_reason: Option<String>,
    #[serde(default)]
    pub page: Option<u32>,
    #[serde(default)]
    pub source_book: Option<String>,
    #[serde(default = "default_hydra_ability_adjustments")]
    pub base_ability_adjustments: BTreeMap<String, i32>,
    #[serde(default)]
    pub page_by_heads: BTreeMap<String, u32>,
    #[serde(default)]
    pub summary_overrides: BTreeMap<String, String>,
    #[serde(default)]
    pub base_effects: Vec<Effect>,
    #[serde(default)]
    pub post_effects: Vec<Effect>,
}

/// Tagged parametric monster species declaration (`[[parametric_species]]`).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum TomlParametricSpecies {
    Hydra(TomlParametricHydra),
}

fn default_true_flag() -> bool {
    true
}

fn default_dragon_family() -> String {
    "Dragon".to_string()
}

fn default_dragon_counts_as() -> Vec<String> {
    vec!["Dragon".to_string()]
}

fn default_dragon_type() -> String {
    "Dragon".to_string()
}

fn default_dragon_vision() -> Vec<String> {
    vec![
        "Blindsense (60 ft.)".to_string(),
        "Darkvision (120 ft.)".to_string(),
        "Low-Light".to_string(),
    ]
}

fn default_dragon_hit_die() -> u32 {
    12
}

fn default_hydra_family() -> String {
    "Hydra".to_string()
}

fn default_hydra_counts_as() -> Vec<String> {
    vec!["Hydra".to_string()]
}

fn default_hydra_type() -> String {
    "Magical Beast".to_string()
}

fn default_hydra_size() -> String {
    "H".to_string()
}

fn default_hydra_speed() -> i32 {
    20
}

fn default_hydra_hit_die() -> u32 {
    10
}

fn default_hydra_vision() -> Vec<String> {
    vec![
        "Darkvision (60 ft.)".to_string(),
        "Low-Light".to_string(),
        "Scent".to_string(),
    ]
}

fn default_hydra_min_heads() -> u32 {
    5
}

fn default_hydra_max_heads() -> u32 {
    12
}

fn default_hydra_base_str() -> i32 {
    6
}

fn default_hydra_na_offset() -> i32 {
    1
}

fn default_hydra_fh_base() -> u32 {
    10
}

fn default_hydra_ability_adjustments() -> BTreeMap<String, i32> {
    BTreeMap::from([
        ("DEX".to_string(), 2),
        ("CON".to_string(), 10),
        ("INT".to_string(), -8),
        ("CHA".to_string(), -2),
    ])
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TomlFeat {
    pub id: String,
    pub name: String,
    #[serde(default = "default_general_feat_types")]
    pub feat_types: Vec<String>,
    #[serde(default)]
    pub repeatable: bool,
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub requirements: Vec<Predicate>,
    #[serde(default)]
    pub effects: Vec<Effect>,
    #[serde(default)]
    pub choice: Option<FeatChoice>,
    #[serde(default)]
    pub spell_rule: Option<SpellRule>,
    #[serde(default)]
    pub metamagic_cost: Option<MetamagicCost>,
    #[serde(default)]
    pub sudden_rule: Option<SpellRule>,
    #[serde(default)]
    pub pending: Vec<String>,
    #[serde(default)]
    pub page: Option<u32>,
    #[serde(default)]
    pub supersedes: Vec<String>,
}

fn default_general_feat_types() -> Vec<String> {
    vec!["General".to_string()]
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TomlSpell {
    pub id: String,
    pub name: String,
    pub school: String,
    #[serde(default)]
    pub subschool: Option<String>,
    #[serde(default)]
    pub descriptors: Vec<String>,
    #[serde(default)]
    pub class_levels: BTreeMap<String, u32>,
    #[serde(default)]
    pub domains: Vec<String>,
    #[serde(default)]
    pub is_psionic: bool,
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub profile: SpellProfile,
    #[serde(default)]
    pub page: Option<u32>,
    #[serde(default)]
    pub supersedes: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TomlManeuver {
    pub id: String,
    pub name: String,
    pub discipline: String,
    pub level: u32,
    #[serde(default)]
    pub stance: bool,
    pub action: String,
    #[serde(default)]
    pub prerequisite_count: u32,
    #[serde(default)]
    pub teleportation: bool,
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub page: Option<u32>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TomlClassKind {
    #[default]
    Base,
    Npc,
    Prestige,
    RacialParagon,
    MonsterProgression,
}

impl TomlClassKind {
    pub fn is_prestige(self) -> bool {
        matches!(self, Self::Prestige)
    }

    pub fn type_tags(self) -> Vec<String> {
        match self {
            Self::Base => vec!["Base".into(), "PC".into()],
            Self::Npc => vec!["Base".into(), "NPC".into()],
            Self::Prestige => vec!["Prestige".into(), "PC".into()],
            Self::RacialParagon => vec!["Base".into(), "PC".into(), "RacialParagon".into()],
            Self::MonsterProgression => vec!["MonsterProgression".into(), "PC".into()],
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TomlClassFeature {
    pub level: u32,
    #[serde(default)]
    pub anchor: Option<String>,
    pub name: String,
    pub summary: String,
    #[serde(default = "default_recorded_state")]
    pub data: CoverageState,
    #[serde(default)]
    pub qualification: CoverageState,
    #[serde(default)]
    pub execution: CoverageState,
    #[serde(default)]
    pub note: String,
    /// Optional UI series continuity group attached to the lifted `SlotNode`.
    #[serde(default)]
    pub slot_tree_group: Option<String>,
}

fn default_recorded_state() -> CoverageState {
    CoverageState::Recorded
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TomlBonusFeatTrack {
    pub id: String,
    #[serde(default)]
    pub name: String,
    pub levels: Vec<u32>,
    #[serde(default)]
    pub allowed_types: Vec<String>,
    #[serde(default)]
    pub allowed_feats: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TomlClass {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub zh_name: Option<String>,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub kind: TomlClassKind,
    pub hit_die: u32,
    pub max_level: u32,
    #[serde(default)]
    pub psionic: bool,
    #[serde(default)]
    pub requires_spellbook: bool,
    #[serde(default)]
    pub spell_resistance: Option<String>,
    pub attack: AttackProgression,
    pub fortitude: SaveProgression,
    pub reflex: SaveProgression,
    pub will: SaveProgression,
    pub skill_points: u32,
    #[serde(default)]
    pub class_skills: Vec<String>,
    #[serde(default)]
    pub requirements: Vec<Predicate>,
    #[serde(default)]
    pub effects: Vec<Effect>,
    #[serde(default)]
    pub feat_pools: Vec<ClassFeatPool>,
    #[serde(default)]
    pub bonus_feat_tracks: Vec<TomlBonusFeatTrack>,
    #[serde(default)]
    pub casting: Option<NativeCasting>,
    #[serde(default)]
    pub advancement: Vec<CastingAdvance>,
    #[serde(default)]
    pub magic: ClassMagic,
    #[serde(default)]
    pub features: Vec<TomlClassFeature>,
    #[serde(default)]
    pub pending: Vec<String>,
    #[serde(default)]
    pub page: Option<u32>,
    #[serde(default)]
    pub supersedes: Vec<String>,
    /// Optional explicit favored-class family ID (defaults to normalized class ID).
    #[serde(default)]
    pub class_family: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TomlVariantGrant {
    pub level: u32,
    pub name: String,
    #[serde(default)]
    pub summary: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TomlVariantPatch {
    pub id: String,
    pub name: String,
    pub target_class: String,
    #[serde(default = "default_acf_kind")]
    pub kind: String,
    #[serde(default)]
    pub replaces: Vec<String>,
    #[serde(default)]
    pub grants: Vec<TomlVariantGrant>,
    #[serde(default)]
    pub add_class_skills: Vec<String>,
    #[serde(default)]
    pub override_hit_die: Option<u32>,
    #[serde(default)]
    pub override_attack: Option<AttackProgression>,
    #[serde(default)]
    pub override_skill_points: Option<u32>,
    #[serde(default)]
    pub spellcaster_advance: bool,
    #[serde(default)]
    pub effects: Vec<Effect>,
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub page: Option<u32>,
}

fn default_acf_kind() -> String {
    "acf".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TomlDomain {
    pub id: String,
    pub name: String,
    pub granted_power: String,
    #[serde(default)]
    pub spells: BTreeMap<String, String>,
    #[serde(default)]
    pub page: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TomlDeity {
    pub id: String,
    pub name: String,
    pub alignment: String,
    #[serde(default)]
    pub domains: Vec<String>,
    #[serde(default)]
    pub favored_weapon: Option<String>,
    #[serde(default)]
    pub pantheon: Option<String>,
    #[serde(default)]
    pub page: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TomlEquipment {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub cost_gp: f64,
    #[serde(default)]
    pub weight_lb: f64,
    #[serde(default)]
    pub armor_bonus: i32,
    #[serde(default)]
    pub max_dex_bonus: Option<i32>,
    #[serde(default)]
    pub armor_check_penalty: i32,
    #[serde(default)]
    pub arcane_failure_percent: Option<u32>,
    #[serde(default)]
    pub type_tags: Vec<String>,
    #[serde(default)]
    pub damage: Option<String>,
    #[serde(default)]
    pub crit_mult: Option<String>,
    #[serde(default)]
    pub crit_range: Option<i32>,
    #[serde(default)]
    pub wield: Option<String>,
    #[serde(default)]
    pub base_item: Option<String>,
    #[serde(default)]
    pub slots: Option<i32>,
    #[serde(default)]
    pub slot: pcgen_core::equipment::EquipSlot,
    #[serde(default)]
    pub proficiency: Option<String>,
    #[serde(default)]
    pub material: Option<String>,
    #[serde(default)]
    pub composition: Option<String>,
    #[serde(default)]
    pub equipment_mods: Vec<String>,
    #[serde(default)]
    pub alternate_equipment_mods: Vec<String>,
    #[serde(default)]
    pub effects: Vec<Effect>,
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub page: Option<u32>,
    #[serde(default)]
    pub supersedes: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TomlEquipMod {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub cost_gp: f64,
    #[serde(default)]
    pub weight_lb: f64,
    #[serde(default)]
    pub armor_bonus: i32,
    #[serde(default)]
    pub plus: Option<i32>,
    #[serde(default)]
    pub max_dex_bonus_delta: Option<i32>,
    #[serde(default)]
    pub armor_check_penalty_delta: Option<i32>,
    #[serde(default)]
    pub arcane_failure_delta: Option<i32>,
    #[serde(default)]
    pub type_tags: Vec<String>,
    #[serde(default)]
    pub item_types: Vec<String>,
    #[serde(default)]
    pub armor_types: Vec<String>,
    #[serde(default)]
    pub replaces: Vec<String>,
    #[serde(default)]
    pub charges: Option<String>,
    #[serde(default)]
    pub damage_reduction: Vec<TomlDamageReduction>,
    #[serde(default)]
    pub spell_resistance: Option<String>,
    #[serde(default)]
    pub requirements: Vec<Predicate>,
    #[serde(default)]
    pub effects: Vec<Effect>,
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub page: Option<u32>,
    #[serde(default)]
    pub supersedes: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TomlTemplate {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub kind: TemplateKind,
    #[serde(default)]
    pub playable: Option<bool>,
    #[serde(default)]
    pub playability: Option<RacePlayability>,
    #[serde(default)]
    pub level_adjustment: Option<i32>,
    #[serde(default)]
    pub cr_adjustment: Option<i32>,
    #[serde(default)]
    pub ability_adjustments: BTreeMap<String, i32>,
    #[serde(default)]
    pub stat_minimums: BTreeMap<String, i32>,
    #[serde(default)]
    pub hit_die_override: Option<String>,
    #[serde(default)]
    pub racial_hd: Option<u32>,
    #[serde(default)]
    pub type_override: Option<String>,
    #[serde(default)]
    pub type_rewrite: Option<String>,
    #[serde(default)]
    pub ability_rules: BTreeMap<String, AbilityRule>,
    #[serde(default)]
    pub size_transform: SizeTransform,
    #[serde(default)]
    pub hit_die_transform: HitDieTransform,
    #[serde(default)]
    pub movement_transforms: Vec<MovementTransform>,
    #[serde(default)]
    pub cr_formula_hint: Option<String>,
    #[serde(default)]
    pub requires_living: bool,
    #[serde(default)]
    pub allowed_base_types: Vec<String>,
    #[serde(default)]
    pub subtypes: Vec<String>,
    #[serde(default)]
    pub vision: Vec<String>,
    #[serde(default)]
    pub damage_reduction: Vec<TomlDamageReduction>,
    #[serde(default)]
    pub spell_resistance: Option<String>,
    #[serde(default)]
    pub natural_attacks: Vec<NaturalAttack>,
    #[serde(default)]
    pub add_levels: BTreeMap<String, u32>,
    #[serde(default)]
    pub type_tags: Vec<String>,
    #[serde(default)]
    pub requirements: Vec<Predicate>,
    #[serde(default)]
    pub effects: Vec<Effect>,
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub page: Option<u32>,
    #[serde(default)]
    pub supersedes: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TomlCompanionMod {
    pub id: String,
    pub companion_type: String,
    #[serde(default)]
    pub master_variable: String,
    #[serde(default)]
    pub master_level: u32,
    #[serde(default)]
    pub hit_dice_bonus: i32,
    #[serde(default)]
    pub spell_resistance: Option<String>,
    #[serde(default)]
    pub abilities: Vec<String>,
    #[serde(default)]
    pub races: Vec<String>,
    #[serde(default)]
    pub vision: Vec<String>,
    #[serde(default)]
    pub damage_reduction: Vec<TomlDamageReduction>,
    #[serde(default)]
    pub natural_attacks: Vec<NaturalAttack>,
    #[serde(default)]
    pub bonuses: Vec<CompanionBonus>,
    #[serde(default)]
    pub page: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TomlSpellListExtension {
    pub spell: String,
    #[serde(default)]
    pub source_book: Option<String>,
    #[serde(default)]
    pub class_levels: BTreeMap<String, u32>,
    #[serde(default)]
    pub domains: Vec<String>,
    #[serde(default)]
    pub page: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TomlPower {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub discipline: String,
    #[serde(default)]
    pub subdiscipline: Option<String>,
    #[serde(default)]
    pub descriptors: Vec<String>,
    #[serde(default)]
    pub classes: BTreeMap<String, u32>,
    #[serde(default)]
    pub display: String,
    #[serde(default)]
    pub manifesting_time: String,
    #[serde(default)]
    pub range: String,
    #[serde(default)]
    pub target_or_area: String,
    #[serde(default)]
    pub duration: String,
    #[serde(default)]
    pub saving_throw: Option<String>,
    #[serde(default)]
    pub power_resistance: bool,
    #[serde(default)]
    pub power_points: u32,
    #[serde(default)]
    pub augment: Option<String>,
    #[serde(default)]
    pub xp_cost: Option<String>,
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub page: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TomlSoulmeld {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub classes: Vec<String>,
    #[serde(default)]
    pub descriptors: Vec<String>,
    #[serde(default)]
    pub chakras: Vec<String>,
    #[serde(default)]
    pub alignment_restrictions: Vec<String>,
    #[serde(default)]
    pub saving_throw: Option<String>,
    #[serde(default)]
    pub spell_resistance: bool,
    #[serde(default)]
    pub essentia_capacity_note: Option<String>,
    #[serde(default)]
    pub essentia_effect: String,
    #[serde(default)]
    pub chakra_effects: BTreeMap<String, String>,
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub page: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TomlInvocation {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub classes: Vec<String>,
    pub grade: pcgen_core::warlock::InvocationGrade,
    #[serde(default)]
    pub equivalent_level: u32,
    #[serde(default)]
    pub blast_shape: Option<pcgen_core::warlock::BlastShape>,
    #[serde(default)]
    pub blast_essence: Option<pcgen_core::warlock::BlastEssence>,
    #[serde(default)]
    pub breath_effect: bool,
    #[serde(default)]
    pub duration: String,
    #[serde(default)]
    pub saving_throw: Option<String>,
    #[serde(default)]
    pub spell_resistance: bool,
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub page: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TomlVestige {
    pub id: String,
    pub name: String,
    pub level: u32,
    pub binding_dc: u32,
    #[serde(default)]
    pub special_requirement: Option<String>,
    #[serde(default)]
    pub sign: String,
    #[serde(default)]
    pub influence: String,
    #[serde(default)]
    pub granted_abilities: Vec<String>,
    #[serde(default)]
    pub alignment_note: Option<String>,
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub page: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TomlMystery {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub path: String,
    #[serde(default)]
    pub grade: MysteryGrade,
    pub level: u32,
    #[serde(default)]
    pub school: String,
    #[serde(default)]
    pub subschool: Option<String>,
    #[serde(default)]
    pub descriptors: Vec<String>,
    #[serde(default)]
    pub classes: Vec<String>,
    #[serde(default)]
    pub casting_time: Option<String>,
    #[serde(default)]
    pub range: Option<String>,
    #[serde(default)]
    pub duration: Option<String>,
    #[serde(default)]
    pub saving_throw: Option<String>,
    #[serde(default)]
    pub spell_resistance: Option<bool>,
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub page: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TomlUtterance {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub lexicon: UtteranceLexicon,
    pub level: u32,
    #[serde(default)]
    pub classes: Vec<String>,
    #[serde(default)]
    pub range: Option<String>,
    #[serde(default)]
    pub duration: Option<String>,
    #[serde(default)]
    pub saving_throw: Option<String>,
    #[serde(default)]
    pub spell_resistance: bool,
    #[serde(default)]
    pub normal_effect: String,
    #[serde(default)]
    pub reversed_effect: Option<String>,
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub page: Option<u32>,
}
