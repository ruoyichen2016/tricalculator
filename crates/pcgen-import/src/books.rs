//! Native RAW TOML rulebook, campaign-profile, edition-conversion, and variant compiler.
//!
//! Compiles modular per-book TOML definitions (`gladius.book` + `gladius.module`) and
//! source-tiered campaign profiles (`gladius.profile`) directly into [`CompiledRulePack`].
//!
//! Core guarantees:
//! - Source governance distinguishes Official WotC 3.5e/3.0e & Dragon Magazine from
//!   Licensed, Third-Party OGL, and Homebrew sources without excluding opt-in profiles.
//! - Official 3.0e -> 3.5e skill/DR migrations apply automatically unless running in
//!   `LegacyPrimary` mode.
//! - Superseded 3.0e or pre-compendium printings are preserved under `SupersedeToVariant`
//!   as explicit edition variants rather than silently overwriting or disappearing.

use crate::native::{power_name, CastingAdvance, ClassFeatPool, FeatChoice, NativeCasting};
use pcgen_core::build::{CoverageState, FeatureCoverage};
use pcgen_core::magic::{ClassMagic, FeatureLevel, MetamagicCost, SpellProfile, SpellRule};
use pcgen_core::martial::Maneuver;
use pcgen_core::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Deserialize)]
struct FormatProbe {
    format: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CampaignProfileFile {
    pub format: String,
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub description: String,
    #[serde(default = "default_ruleset")]
    pub ruleset: String,
    #[serde(default)]
    pub legacy_policy: LegacyPolicy,
    #[serde(default)]
    pub include_tiers: Vec<SourceTier>,
    #[serde(default)]
    pub include_books: Vec<String>,
    #[serde(default)]
    pub exclude_books: Vec<String>,
    #[serde(default)]
    pub catalog: Option<String>,
    #[serde(default)]
    pub conversion: Option<String>,
    #[serde(default = "default_books_dir")]
    pub books_dir: String,
    #[serde(default)]
    pub base_campaign: Option<String>,
}

fn default_ruleset() -> String {
    "dnd35".to_string()
}

fn default_books_dir() -> String {
    "../books".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SourceCatalogFile {
    pub format: String,
    pub dataset: String,
    #[serde(default)]
    pub books: Vec<CatalogBookEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CatalogBookEntry {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub zh_title: Option<String>,
    pub publisher: String,
    pub edition: String,
    pub tier: SourceTier,
    #[serde(default)]
    pub setting: Option<String>,
    #[serde(default)]
    pub umbrella: bool,
    #[serde(default)]
    pub bahamut_pcc: Option<String>,
    #[serde(default)]
    pub lst_files: usize,
    #[serde(default)]
    pub stage: RewriteStage,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConversionTableFile {
    #[serde(default)]
    pub format: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub authority: String,
    #[serde(default)]
    pub skill_migrations: Vec<SkillMigrationRule>,
    #[serde(default)]
    pub damage_reduction_migrations: Vec<DrMigrationRule>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SkillMigrationRule {
    pub legacy_name: String,
    pub canonical_name: String,
    pub disposition: String,
    #[serde(default)]
    pub replacement_feature: Option<String>,
    #[serde(default)]
    pub notes: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DrMigrationRule {
    pub legacy_bypass: String,
    pub canonical_bypass: String,
    #[serde(default)]
    pub notes: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BookManifestFile {
    pub format: String,
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub zh_title: Option<String>,
    pub publisher: String,
    pub edition: String,
    pub tier: SourceTier,
    #[serde(default)]
    pub setting: Option<String>,
    #[serde(default)]
    pub errata: Option<String>,
    #[serde(default)]
    pub bahamut_pcc: Option<String>,
    #[serde(default)]
    pub stage: Option<RewriteStage>,
    #[serde(default = "default_ruleset")]
    pub ruleset: String,
    #[serde(default)]
    pub includes: Vec<String>,
    #[serde(default)]
    pub skills: Vec<TomlSkill>,
    #[serde(default)]
    pub races: Vec<TomlRace>,
    #[serde(default)]
    pub feats: Vec<TomlFeat>,
    #[serde(default)]
    pub spells: Vec<TomlSpell>,
    #[serde(default)]
    pub spell_list_extensions: Vec<TomlSpellListExtension>,
    #[serde(default)]
    pub powers: Vec<TomlPower>,
    #[serde(default)]
    pub soulmelds: Vec<TomlSoulmeld>,
    #[serde(default)]
    pub invocations: Vec<TomlInvocation>,
    #[serde(default)]
    pub vestiges: Vec<TomlVestige>,
    #[serde(default)]
    pub mysteries: Vec<TomlMystery>,
    #[serde(default)]
    pub utterances: Vec<TomlUtterance>,
    #[serde(default)]
    pub maneuvers: Vec<TomlManeuver>,
    #[serde(default)]
    pub classes: Vec<TomlClass>,
    #[serde(default)]
    pub variants: Vec<TomlVariantPatch>,
    #[serde(default)]
    pub templates: Vec<TomlTemplate>,
    #[serde(default)]
    pub domains: Vec<TomlDomain>,
    #[serde(default)]
    pub deities: Vec<TomlDeity>,
    #[serde(default)]
    pub equipment: Vec<TomlEquipment>,
    #[serde(default)]
    pub equipment_modifiers: Vec<TomlEquipMod>,
    #[serde(default)]
    pub companion_mods: Vec<TomlCompanionMod>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BookModuleFile {
    pub format: String,
    #[serde(default)]
    pub skills: Vec<TomlSkill>,
    #[serde(default)]
    pub races: Vec<TomlRace>,
    #[serde(default)]
    pub feats: Vec<TomlFeat>,
    #[serde(default)]
    pub spells: Vec<TomlSpell>,
    #[serde(default)]
    pub spell_list_extensions: Vec<TomlSpellListExtension>,
    #[serde(default)]
    pub powers: Vec<TomlPower>,
    #[serde(default)]
    pub soulmelds: Vec<TomlSoulmeld>,
    #[serde(default)]
    pub invocations: Vec<TomlInvocation>,
    #[serde(default)]
    pub vestiges: Vec<TomlVestige>,
    #[serde(default)]
    pub mysteries: Vec<TomlMystery>,
    #[serde(default)]
    pub utterances: Vec<TomlUtterance>,
    #[serde(default)]
    pub maneuvers: Vec<TomlManeuver>,
    #[serde(default)]
    pub classes: Vec<TomlClass>,
    #[serde(default)]
    pub variants: Vec<TomlVariantPatch>,
    #[serde(default)]
    pub templates: Vec<TomlTemplate>,
    #[serde(default)]
    pub domains: Vec<TomlDomain>,
    #[serde(default)]
    pub deities: Vec<TomlDeity>,
    #[serde(default)]
    pub equipment: Vec<TomlEquipment>,
    #[serde(default)]
    pub equipment_modifiers: Vec<TomlEquipMod>,
    #[serde(default)]
    pub companion_mods: Vec<TomlCompanionMod>,
}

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
    fn to_damage_reduction(&self) -> DamageReduction {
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

fn resolve_rel(anchor_file: &Path, rel: &str) -> PathBuf {
    anchor_file
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .join(rel)
}

fn has_version_suffix(value: &str) -> bool {
    value
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|tok| !tok.is_empty())
        .any(|tok| {
            let lower = tok.to_ascii_lowercase();
            lower == "v1" || lower == "v2" || lower.ends_with("v1") || lower.ends_with("v2")
        })
}

fn contains_lst_header_or_dummy(value: &str) -> bool {
    let lower = value.to_ascii_lowercase();
    lower.contains("sourcelong:")
        || lower.contains("sourceshort:")
        || lower.contains("sourcepage:")
        || lower.contains("a dummy entry")
}

fn contains_name_placeholder(value: &str) -> bool {
    value.to_ascii_lowercase().contains("[name]")
}

fn check_clean_text(context: &str, value: &str) -> Result<(), String> {
    if contains_lst_header_or_dummy(value) {
        return Err(format!(
            "{context}: raw PCGen .lst header/dummy artifact detected in '{value}'"
        ));
    }
    if contains_name_placeholder(value) {
        return Err(format!(
            "{context}: unexpanded [NAME] placeholder detected in '{value}'"
        ));
    }
    Ok(())
}

fn is_monster_hd_pseudo_class(name: &str) -> bool {
    let lower = name.trim().to_ascii_lowercase();
    matches!(
        lower.as_str(),
        "aberration"
            | "animal"
            | "construct"
            | "dragon"
            | "elemental"
            | "fey"
            | "giant"
            | "humanoid"
            | "magical beast"
            | "monstrous humanoid"
            | "ooze"
            | "outsider"
            | "plant"
            | "undead"
            | "vermin"
            | "<none>"
    ) || lower.starts_with("companion (")
}

fn is_hidden_spell_carrier(name: &str) -> bool {
    let trimmed = name.trim();
    let lower = trimmed.to_ascii_lowercase();
    matches!(
        lower.as_str(),
        "precocious spells" | "corrupted spells" | "epic spells" | "psispell" | "ardent mantle"
    ) || lower.starts_with("ex-")
        || lower.starts_with("ex ")
        || lower.starts_with("companion (")
        || lower.contains("spells (")
        || lower.ends_with(" spells")
        || trimmed.contains('<')
        || trimmed.contains('>')
}

fn is_non_vancian_subsystem_spell(spell: &TomlSpell) -> Option<&'static str> {
    if spell.is_psionic {
        return Some(
            "is_psionic = true is forbidden in [[spells]]; move psionic powers to [[powers]]",
        );
    }
    let school_lower = spell.school.trim().to_ascii_lowercase();
    if matches!(
        school_lower.as_str(),
        "maneuver"
            | "stance"
            | "vestige"
            | "mystery"
            | "shadow mystery"
            | "utterance"
            | "invocation"
            | "soulmeld"
            | "psionic"
            | "psionics"
            | "clairsentience"
            | "metacreativity"
            | "psychokinesis"
            | "psychometabolism"
            | "psychoportation"
            | "telepathy"
            | "desert wind"
            | "devoted spirit"
            | "diamond mind"
            | "iron heart"
            | "setting sun"
            | "shadow hand"
            | "stone dragon"
            | "tiger claw"
            | "white raven"
            | "evolving mind"
            | "crafted tool"
            | "perfected map"
    ) {
        return Some("non-Vancian subsystem school is forbidden in [[spells]]");
    }
    if spell.descriptors.iter().any(|d| {
        matches!(
            d.trim().to_ascii_lowercase().as_str(),
            "vestige"
                | "mystery"
                | "shadow mystery"
                | "utterance"
                | "invocation"
                | "soulmeld"
                | "maneuver"
                | "stance"
                | "psionic"
                | "incarnum"
        )
    }) {
        return Some("non-Vancian subsystem descriptor is forbidden in [[spells]]");
    }
    if spell.class_levels.keys().any(|k| {
        matches!(
            k.trim().to_ascii_lowercase().as_str(),
            "crusader"
                | "swordsage"
                | "warblade"
                | "binder"
                | "shadowcaster"
                | "truenamer"
                | "warlock"
                | "dragonfire adept"
                | "incarnate"
                | "soulborn"
                | "totemist"
                | "psion"
                | "wilder"
                | "psychic warrior"
                | "lurk"
                | "ardent"
                | "divine mind"
                | "erudite"
        )
    }) {
        return Some("non-Vancian subsystem class list is forbidden in [[spells]]");
    }
    None
}

fn resolve_playability(
    kind: &str,
    id: &str,
    playability: Option<RacePlayability>,
    playable: Option<bool>,
) -> Result<RacePlayability, String> {
    if let (Some(explicit), Some(playable)) = (playability, playable) {
        match (explicit, playable) {
            (RacePlayability::Playable, false) => {
                return Err(format!(
                    "{kind} '{id}': playability = 'playable' conflicts with playable = false"
                ));
            }
            (RacePlayability::NonPlayable, true) => {
                return Err(format!(
                    "{kind} '{id}': playability = 'non_playable' conflicts with playable = true"
                ));
            }
            _ => {}
        }
    }
    Ok(playability.unwrap_or(if playable == Some(false) {
        RacePlayability::NonPlayable
    } else {
        RacePlayability::Playable
    }))
}

fn resolve_race_playability(race: &TomlRace) -> Result<RacePlayability, String> {
    resolve_playability("race", &race.id, race.playability, race.playable)
}

fn has_non_playable_la_marker(name: &str, summary: &str) -> bool {
    let combined = format!("{name} {summary}").to_ascii_lowercase();
    combined.contains("la: —")
        || combined.contains("la —")
        || combined.contains("la:—")
        || combined.contains("la: -")
        || combined.contains("la:-")
        || combined.contains("non-playable")
        || combined.contains("nonplayable")
}

/// Validates a parsed [`BookManifestFile`] and its constituent TOML file paths against
/// known `.lst` conversion traps, race playability invariants, and versionless naming rules.
pub fn validate_book_integrity(
    book: &BookManifestFile,
    file_paths: &[PathBuf],
) -> Result<(), String> {
    if has_version_suffix(&book.format) || book.format.contains("/1") || book.format.contains("/2")
    {
        return Err(format!(
            "book '{}': versioned format '{}' is forbidden (must be versionless)",
            book.id, book.format
        ));
    }
    if has_version_suffix(&book.id) {
        return Err(format!(
            "book '{}': version suffix (v1/v2) is forbidden in book id",
            book.id
        ));
    }
    for path in file_paths {
        if let Some(name) = path.file_name().and_then(|s| s.to_str()) {
            if has_version_suffix(name) {
                return Err(format!(
                    "book '{}': version suffix (v1/v2) is forbidden in file '{}'",
                    book.id,
                    path.display()
                ));
            }
            if name == "book.toml" {
                if let Some(dir_name) = path
                    .parent()
                    .and_then(|p| p.file_name())
                    .and_then(|s| s.to_str())
                {
                    if has_version_suffix(dir_name) {
                        return Err(format!(
                            "book '{}': version suffix (v1/v2) is forbidden in directory '{}'",
                            book.id, dir_name
                        ));
                    }
                }
            }
        }
    }
    check_clean_text("book.id", &book.id)?;
    check_clean_text("book.title", &book.title)?;

    let check_entity = |kind: &str, id: &str, name: &str, summary: &str| -> Result<(), String> {
        if has_version_suffix(id) {
            return Err(format!(
                "book '{}' {kind} '{}': version suffix (v1/v2) is forbidden in id",
                book.id, id
            ));
        }
        check_clean_text(&format!("book '{}' {kind} '{id}' id", book.id), id)?;
        check_clean_text(&format!("book '{}' {kind} '{id}' name", book.id), name)?;
        check_clean_text(
            &format!("book '{}' {kind} '{id}' summary", book.id),
            summary,
        )?;
        Ok(())
    };

    for s in &book.skills {
        check_entity("skill", &s.id, &s.name, "")?;
    }
    for r in &book.races {
        check_entity("race", &r.id, &r.name, &r.summary)?;
        let playability = resolve_race_playability(r)?;
        if playability == RacePlayability::NonPlayable && r.level_adjustment.is_some() {
            return Err(format!(
                "book '{}' race '{}': NonPlayable race must not set level_adjustment (omit for LA: —)",
                book.id, r.id
            ));
        }
        if let Some(la) = r.level_adjustment {
            if la < 0 {
                return Err(format!(
                    "book '{}' race '{}': negative level_adjustment ({la}) is invalid",
                    book.id, r.id
                ));
            }
        }
        if playability == RacePlayability::Playable
            && r.level_adjustment.unwrap_or(0) == 0
            && has_non_playable_la_marker(&r.name, &r.summary)
        {
            return Err(format!(
                "book '{}' race '{}': LA: — / NonPlayable marker cannot be paired with Playable LA 0",
                book.id, r.id
            ));
        }
        let rhd = r.racial_hd.unwrap_or(0);
        if rhd > 0 {
            match r.racial_hit_die {
                Some(4 | 6 | 8 | 10 | 12) => {}
                other => {
                    return Err(format!(
                        "book '{}' race '{}': racial_hd = {rhd} requires valid racial_hit_die (4/6/8/10/12), found {:?}",
                        book.id, r.id, other
                    ));
                }
            }
        } else if r.racial_hit_die.is_some() {
            return Err(format!(
                "book '{}' race '{}': racial_hit_die set without positive racial_hd",
                book.id, r.id
            ));
        }
    }
    for f in &book.feats {
        check_entity("feat", &f.id, &f.name, &f.summary)?;
    }
    for sp in &book.spells {
        check_entity("spell", &sp.id, &sp.name, &sp.summary)?;
        if let Some(reason) = is_non_vancian_subsystem_spell(sp) {
            return Err(format!("book '{}' spell '{}': {reason}", book.id, sp.id));
        }
    }
    for p in &book.powers {
        check_entity("power", &p.id, &p.name, &p.summary)?;
    }
    for sm in &book.soulmelds {
        check_entity("soulmeld", &sm.id, &sm.name, &sm.summary)?;
    }
    for inv in &book.invocations {
        check_entity("invocation", &inv.id, &inv.name, &inv.summary)?;
    }
    for v in &book.vestiges {
        check_entity("vestige", &v.id, &v.name, &v.summary)?;
    }
    for m in &book.mysteries {
        check_entity("mystery", &m.id, &m.name, &m.summary)?;
    }
    for u in &book.utterances {
        check_entity("utterance", &u.id, &u.name, &u.summary)?;
    }
    for m in &book.maneuvers {
        check_entity("maneuver", &m.id, &m.name, &m.summary)?;
    }
    for c in &book.classes {
        check_entity("class", &c.id, &c.name, &c.description)?;
        if matches!(
            c.kind,
            TomlClassKind::Base | TomlClassKind::Npc | TomlClassKind::Prestige
        ) && (is_monster_hd_pseudo_class(&c.id) || is_monster_hd_pseudo_class(&c.name))
        {
            return Err(format!(
                "book '{}' class '{}': monster HD pseudo-class is forbidden in base/npc/prestige classes",
                book.id, c.id
            ));
        }
        if is_hidden_spell_carrier(&c.id) || is_hidden_spell_carrier(&c.name) {
            return Err(format!(
                "book '{}' class '{}': hidden spell-list carrier is forbidden in [[classes]]",
                book.id, c.id
            ));
        }
    }
    for v in &book.variants {
        check_entity("variant", &v.id, &v.name, &v.summary)?;
    }
    for t in &book.templates {
        check_entity("template", &t.id, &t.name, &t.summary)?;
        let playability = resolve_playability("template", &t.id, t.playability, t.playable)?;
        if playability == RacePlayability::NonPlayable && t.level_adjustment.is_some() {
            return Err(format!(
                "book '{}' template '{}': NonPlayable template must not set level_adjustment (omit for LA: —)",
                book.id, t.id
            ));
        }
        if let Some(la) = t.level_adjustment {
            if la < 0 {
                return Err(format!(
                    "book '{}' template '{}': negative level_adjustment ({la}) is invalid",
                    book.id, t.id
                ));
            }
        }
        if playability == RacePlayability::Playable
            && t.level_adjustment.unwrap_or(0) == 0
            && has_non_playable_la_marker(&t.name, &t.summary)
        {
            return Err(format!(
                "book '{}' template '{}': LA: — / NonPlayable marker cannot be paired with Playable LA 0",
                book.id, t.id
            ));
        }
    }
    for d in &book.domains {
        check_entity("domain", &d.id, &d.name, "")?;
    }
    for d in &book.deities {
        check_entity("deity", &d.id, &d.name, "")?;
    }
    for eq in &book.equipment {
        check_entity("equipment", &eq.id, &eq.name, &eq.summary)?;
    }
    for em in &book.equipment_modifiers {
        check_entity("equipment_modifier", &em.id, &em.name, &em.summary)?;
    }
    for cm in &book.companion_mods {
        check_entity("companion_mod", &cm.id, &cm.companion_type, "")?;
    }
    for ext in &book.spell_list_extensions {
        check_clean_text(
            &format!("book '{}' spell_list_extension", book.id),
            &ext.spell,
        )?;
    }
    Ok(())
}

fn count_book_authored_entities(book: &BookManifestFile) -> usize {
    book.skills.len()
        + book.races.len()
        + book.feats.len()
        + book.spells.len()
        + book.powers.len()
        + book.soulmelds.len()
        + book.invocations.len()
        + book.vestiges.len()
        + book.mysteries.len()
        + book.utterances.len()
        + book.maneuvers.len()
        + book.classes.len()
        + book.variants.len()
        + book.templates.len()
        + book.domains.len()
        + book.deities.len()
        + book.equipment.len()
        + book.equipment_modifiers.len()
        + book.companion_mods.len()
        + book.spell_list_extensions.len()
}

/// Validates parity between `bahamut_sources.toml` catalog entries and discovered `data/books/*/book.toml` manifests.
pub fn validate_catalog_parity(
    catalog: &[CatalogBookEntry],
    books: &[(PathBuf, BookManifestFile)],
) -> Result<(), String> {
    let catalog_by_id: BTreeMap<&str, &CatalogBookEntry> =
        catalog.iter().map(|c| (c.id.as_str(), c)).collect();
    let mut seen_books: BTreeMap<&str, &BookManifestFile> = BTreeMap::new();

    for (path, book) in books {
        if path.file_name().and_then(|n| n.to_str()) == Some("book.toml") {
            if let Some(dir_name) = path
                .parent()
                .and_then(|p| p.file_name())
                .and_then(|s| s.to_str())
            {
                if dir_name != book.id {
                    return Err(format!(
                        "{}: book.id '{}' does not match parent directory '{}'",
                        path.display(),
                        book.id,
                        dir_name
                    ));
                }
            }
        }
        let cat = catalog_by_id.get(book.id.as_str()).ok_or_else(|| {
            format!(
                "{}: book '{}' is missing from source catalog",
                path.display(),
                book.id
            )
        })?;
        if book.tier != cat.tier {
            return Err(format!(
                "book '{}': tier {:?} mismatches catalog tier {:?}",
                book.id, book.tier, cat.tier
            ));
        }
        if book.edition != cat.edition {
            return Err(format!(
                "book '{}': edition '{}' mismatches catalog edition '{}'",
                book.id, book.edition, cat.edition
            ));
        }
        if book.publisher != cat.publisher {
            return Err(format!(
                "book '{}': publisher '{}' mismatches catalog publisher '{}'",
                book.id, book.publisher, cat.publisher
            ));
        }
        if let Some(book_stage) = book.stage {
            if book_stage != cat.stage {
                return Err(format!(
                    "book '{}': stage {:?} mismatches catalog stage {:?}",
                    book.id, book_stage, cat.stage
                ));
            }
        }
        let authored = count_book_authored_entities(book);
        if authored > 0 && cat.stage == RewriteStage::Indexed {
            return Err(format!(
                "book '{}': has {authored} authored entities but catalog stage is still 'indexed'",
                book.id
            ));
        }

        let check_supersedes = |owner: &str, list: &[String]| -> Result<(), String> {
            for target in list {
                let parts: Vec<&str> = target.split(':').collect();
                if parts.len() != 3 || parts.iter().any(|p| p.trim().is_empty()) {
                    return Err(format!(
                        "book '{}' {owner}: malformed supersedes target '{target}' (expected '<book>:<kind>:<id>')",
                        book.id
                    ));
                }
                if !catalog_by_id.contains_key(parts[0]) {
                    return Err(format!(
                        "book '{}' {owner}: supersedes target '{target}' references unknown catalog book '{}'",
                        book.id, parts[0]
                    ));
                }
            }
            Ok(())
        };
        for s in &book.skills {
            check_supersedes(&format!("skill '{}'", s.id), &s.supersedes)?;
        }
        for r in &book.races {
            check_supersedes(&format!("race '{}'", r.id), &r.supersedes)?;
        }
        for f in &book.feats {
            check_supersedes(&format!("feat '{}'", f.id), &f.supersedes)?;
        }
        for sp in &book.spells {
            check_supersedes(&format!("spell '{}'", sp.id), &sp.supersedes)?;
        }
        for c in &book.classes {
            check_supersedes(&format!("class '{}'", c.id), &c.supersedes)?;
        }
        for t in &book.templates {
            check_supersedes(&format!("template '{}'", t.id), &t.supersedes)?;
        }
        for eq in &book.equipment {
            check_supersedes(&format!("equipment '{}'", eq.id), &eq.supersedes)?;
        }
        for em in &book.equipment_modifiers {
            check_supersedes(&format!("equipment_modifier '{}'", em.id), &em.supersedes)?;
        }

        seen_books.insert(book.id.as_str(), book);
    }

    for cat in catalog {
        if matches!(
            cat.stage,
            RewriteStage::Rewritten | RewriteStage::InProgress
        ) {
            let book = seen_books.get(cat.id.as_str()).ok_or_else(|| {
                format!(
                    "catalog entry '{}' has stage {:?} but no data/books/{}/book.toml exists",
                    cat.id, cat.stage, cat.id
                )
            })?;
            if count_book_authored_entities(book) == 0 {
                return Err(format!(
                    "catalog entry '{}' has stage {:?} but zero authored entities",
                    cat.id, cat.stage
                ));
            }
        }
    }

    Ok(())
}

pub fn read_book_manifest_with_modules(
    book_toml: &Path,
) -> Result<(BookManifestFile, Vec<PathBuf>), String> {
    let raw = fs::read_to_string(book_toml).map_err(|e| format!("{}: {e}", book_toml.display()))?;
    let mut book: BookManifestFile =
        toml::from_str(&raw).map_err(|e| format!("{}: {e}", book_toml.display()))?;
    if book.format != "gladius.book" {
        return Err(format!(
            "{}: expected format = \"gladius.book\", found {}",
            book_toml.display(),
            book.format
        ));
    }
    let mut deps = vec![book_toml.to_path_buf()];
    for inc in book.includes.clone() {
        let mod_path = resolve_rel(book_toml, &inc);
        let mod_raw =
            fs::read_to_string(&mod_path).map_err(|e| format!("{}: {e}", mod_path.display()))?;
        let module: BookModuleFile =
            toml::from_str(&mod_raw).map_err(|e| format!("{}: {e}", mod_path.display()))?;
        if module.format != "gladius.module" {
            return Err(format!(
                "{}: expected format = \"gladius.module\", found {}",
                mod_path.display(),
                module.format
            ));
        }
        deps.push(mod_path);
        book.skills.extend(module.skills);
        book.races.extend(module.races);
        book.feats.extend(module.feats);
        book.spells.extend(module.spells);
        book.spell_list_extensions
            .extend(module.spell_list_extensions);
        book.powers.extend(module.powers);
        book.soulmelds.extend(module.soulmelds);
        book.invocations.extend(module.invocations);
        book.vestiges.extend(module.vestiges);
        book.mysteries.extend(module.mysteries);
        book.utterances.extend(module.utterances);
        book.maneuvers.extend(module.maneuvers);
        book.classes.extend(module.classes);
        book.variants.extend(module.variants);
        book.templates.extend(module.templates);
        book.domains.extend(module.domains);
        book.deities.extend(module.deities);
        book.equipment.extend(module.equipment);
        book.equipment_modifiers.extend(module.equipment_modifiers);
        book.companion_mods.extend(module.companion_mods);
    }
    validate_book_integrity(&book, &deps)?;
    Ok((book, deps))
}

pub fn discover_book_manifests(books_dir: &Path) -> Result<Vec<PathBuf>, String> {
    if !books_dir.exists() {
        return Ok(Vec::new());
    }
    let mut out = Vec::new();
    let entries = fs::read_dir(books_dir).map_err(|e| format!("{}: {e}", books_dir.display()))?;
    for entry in entries {
        let entry = entry.map_err(|e| e.to_string())?;
        let candidate = entry.path().join("book.toml");
        if candidate.is_file() {
            out.push(candidate);
        }
    }
    out.sort();
    Ok(out)
}

fn book_is_selected(
    profile: &CampaignProfileFile,
    id: &str,
    tier: SourceTier,
    umbrella: bool,
) -> bool {
    if umbrella {
        return false;
    }
    if profile
        .exclude_books
        .iter()
        .any(|b| b.eq_ignore_ascii_case(id))
    {
        return false;
    }
    if profile
        .include_books
        .iter()
        .any(|b| b.eq_ignore_ascii_case(id))
    {
        return true;
    }
    if profile.include_tiers.is_empty() {
        tier.is_official_focus()
    } else {
        profile.include_tiers.contains(&tier)
    }
}

/// Collects every transitive file participating in a `.toml` profile or book manifest
/// so `.gladpack` snapshots invalidate accurately whenever any book or module changes.
pub fn collect_toml_paths(entry_toml: &Path) -> Result<Vec<PathBuf>, String> {
    let text =
        fs::read_to_string(entry_toml).map_err(|e| format!("{}: {e}", entry_toml.display()))?;
    let probe: FormatProbe =
        toml::from_str(&text).map_err(|e| format!("{}: {e}", entry_toml.display()))?;

    let mut paths = BTreeSet::new();
    paths.insert(entry_toml.to_path_buf());

    match probe.format.as_str() {
        "gladius.book" => {
            let (_, deps) = read_book_manifest_with_modules(entry_toml)?;
            paths.extend(deps);
        }
        "gladius.profile" => {
            let profile: CampaignProfileFile =
                toml::from_str(&text).map_err(|e| format!("{}: {e}", entry_toml.display()))?;
            if let Some(cat_rel) = &profile.catalog {
                paths.insert(resolve_rel(entry_toml, cat_rel));
            }
            if let Some(conv_rel) = &profile.conversion {
                paths.insert(resolve_rel(entry_toml, conv_rel));
            }
            if let Some(base_rel) = &profile.base_campaign {
                let base_path = resolve_rel(entry_toml, base_rel);
                if base_path
                    .extension()
                    .is_some_and(|e| e.eq_ignore_ascii_case("json"))
                {
                    for p in crate::native::database_paths(&base_path)? {
                        paths.insert(p);
                    }
                } else if base_path.exists() {
                    let graph = crate::PccGraph::load(&base_path).map_err(|e| e.to_string())?;
                    paths.insert(base_path);
                    for file in graph.files {
                        paths.insert(file.path);
                        paths.extend(file.data_files.into_iter().map(|df| df.resolved_path));
                    }
                } else {
                    paths.insert(base_path);
                }
            }
            let books_dir = resolve_rel(entry_toml, &profile.books_dir);
            paths.insert(books_dir.clone());
            if books_dir.is_dir() {
                if let Ok(entries) = fs::read_dir(&books_dir) {
                    for entry in entries.flatten() {
                        let child = entry.path();
                        if child.is_dir() {
                            paths.insert(child.join("book.toml"));
                            paths.insert(child);
                        }
                    }
                }
            }
            for book_toml in discover_book_manifests(&books_dir)? {
                let (_, deps) = read_book_manifest_with_modules(&book_toml)?;
                paths.extend(deps);
            }
        }
        other => {
            return Err(format!(
                "{}: unsupported TOML rule format '{other}' (expected 'gladius.profile' or 'gladius.book')",
                entry_toml.display()
            ));
        }
    }

    Ok(paths.into_iter().collect())
}

/// Compiles a `.toml` campaign profile or single book manifest into a [`CompiledRulePack`].
pub fn compile_toml_source(path: &Path) -> Result<CompiledRulePack, String> {
    compile_toml_source_with_loader(path, |base| {
        if base
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("json"))
        {
            crate::native::compile_database(base)
        } else {
            crate::compile_pcc(base)
                .map(|(pack, _)| pack)
                .map_err(|e| e.to_string())
        }
    })
}

pub(crate) fn compile_toml_source_with_loader(
    entry_toml: &Path,
    mut load_base: impl FnMut(&Path) -> Result<CompiledRulePack, String>,
) -> Result<CompiledRulePack, String> {
    let text =
        fs::read_to_string(entry_toml).map_err(|e| format!("{}: {e}", entry_toml.display()))?;
    let probe: FormatProbe =
        toml::from_str(&text).map_err(|e| format!("{}: {e}", entry_toml.display()))?;

    match probe.format.as_str() {
        "gladius.book" => {
            let (book, _) = read_book_manifest_with_modules(entry_toml)?;
            let mut pack = empty_d20_pack(
                &book.title,
                LegacyPolicy::SupersedeToVariant,
                vec![book.tier],
            );
            let conv = ConversionTableFile::default();
            let ruleset = book.ruleset.clone();
            compile_books_into_pack(
                &mut pack,
                &ruleset,
                LegacyPolicy::SupersedeToVariant,
                &conv,
                vec![book],
                Vec::new(),
            )?;
            pack.header.sources.push(entry_toml.display().to_string());
            pack.header.rules_fingerprint =
                stable_fingerprint([pack.header.rules_fingerprint.as_str(), text.as_str()]);
            Ok(pack)
        }
        "gladius.profile" => {
            let profile: CampaignProfileFile =
                toml::from_str(&text).map_err(|e| format!("{}: {e}", entry_toml.display()))?;
            let active_tiers = if profile.include_tiers.is_empty() {
                vec![
                    SourceTier::WotcCore,
                    SourceTier::WotcSupplement,
                    SourceTier::WotcSetting,
                    SourceTier::WotcLegacy,
                    SourceTier::DragonMagazine,
                ]
            } else {
                profile.include_tiers.clone()
            };

            let mut pack = if let Some(base_rel) = &profile.base_campaign {
                let base_path = resolve_rel(entry_toml, base_rel);
                let mut loaded = load_base(&base_path)?;
                loaded.header.profile_title = Some(profile.title.clone());
                loaded.header.legacy_policy = profile.legacy_policy;
                loaded.header.active_tiers = active_tiers.clone();
                seed_standard_d20_frame(&mut loaded);
                loaded
            } else {
                empty_d20_pack(&profile.title, profile.legacy_policy, active_tiers.clone())
            };

            let conv = if let Some(conv_rel) = &profile.conversion {
                let conv_path = resolve_rel(entry_toml, conv_rel);
                let conv_raw = fs::read_to_string(&conv_path)
                    .map_err(|e| format!("{}: {e}", conv_path.display()))?;
                let parsed: ConversionTableFile = toml::from_str(&conv_raw)
                    .map_err(|e| format!("{}: {e}", conv_path.display()))?;
                if parsed.format != "gladius.conversion" {
                    return Err(format!(
                        "{}: expected format = \"gladius.conversion\"",
                        conv_path.display()
                    ));
                }
                parsed
            } else {
                ConversionTableFile::default()
            };

            let catalog_entries = if let Some(cat_rel) = &profile.catalog {
                let cat_path = resolve_rel(entry_toml, cat_rel);
                let cat_raw = fs::read_to_string(&cat_path)
                    .map_err(|e| format!("{}: {e}", cat_path.display()))?;
                let parsed: SourceCatalogFile =
                    toml::from_str(&cat_raw).map_err(|e| format!("{}: {e}", cat_path.display()))?;
                if parsed.format != "gladius.catalog" {
                    return Err(format!(
                        "{}: expected format = \"gladius.catalog\"",
                        cat_path.display()
                    ));
                }
                parsed.books
            } else {
                Vec::new()
            };

            let books_dir = resolve_rel(entry_toml, &profile.books_dir);
            let mut discovered = Vec::new();
            for book_toml in discover_book_manifests(&books_dir)? {
                let (book, _) = read_book_manifest_with_modules(&book_toml)?;
                discovered.push((book_toml, book));
            }
            if !catalog_entries.is_empty() {
                validate_catalog_parity(&catalog_entries, &discovered)?;
            }
            let active_books: Vec<BookManifestFile> = discovered
                .into_iter()
                .map(|(_, book)| book)
                .filter(|book| book_is_selected(&profile, &book.id, book.tier, false))
                .collect();

            let summaries: Vec<BookSummary> = catalog_entries
                .into_iter()
                .map(|c| {
                    let active = book_is_selected(&profile, &c.id, c.tier, c.umbrella);
                    BookSummary {
                        id: c.id,
                        title: c.title,
                        zh_title: c.zh_title,
                        publisher: c.publisher,
                        edition: c.edition,
                        tier: c.tier,
                        setting: c.setting,
                        umbrella: c.umbrella,
                        bahamut_pcc: c.bahamut_pcc,
                        lst_files: c.lst_files,
                        stage: c.stage,
                        authored_entities: 0,
                        active_in_profile: active,
                    }
                })
                .collect();

            compile_books_into_pack(
                &mut pack,
                &profile.ruleset,
                profile.legacy_policy,
                &conv,
                active_books,
                summaries,
            )?;

            pack.header.sources.push(entry_toml.display().to_string());
            Ok(pack)
        }
        other => Err(format!(
            "{}: unsupported TOML format '{other}'",
            entry_toml.display()
        )),
    }
}

fn empty_d20_pack(
    profile_title: &str,
    legacy_policy: LegacyPolicy,
    active_tiers: Vec<SourceTier>,
) -> CompiledRulePack {
    let mut pack = CompiledRulePack {
        maneuvers: BTreeMap::new(),
        header: CompiledPackHeader {
            game_mode: Some("35e".into()),
            sources: Vec::new(),
            rules_fingerprint: "gladius-raw".into(),
            data_ref: None,
            campaigns: vec![CampaignSource {
                name: profile_title.to_string(),
                key: Some(profile_title.to_string()),
                book_types: vec!["Core Rules".into(), "Supplement".into()],
                is_root: true,
            }],
            profile_title: Some(profile_title.to_string()),
            legacy_policy,
            active_tiers,
        },
        entities: Vec::new(),
        coverage: Default::default(),
        races: BTreeMap::new(),
        classes: BTreeMap::new(),
        skills: BTreeMap::new(),
        spells: BTreeMap::new(),
        equipment: BTreeMap::new(),
        equipment_modifiers: BTreeMap::new(),
        deities: BTreeMap::new(),
        domains: BTreeMap::new(),
        variants: BTreeMap::new(),
        kits: BTreeMap::new(),
        templates: BTreeMap::new(),
        abilities: BTreeMap::new(),
        ability_categories: BTreeMap::new(),
        creature_trait_records: BTreeMap::new(),
        companion_mods: BTreeMap::new(),
        sizes: BTreeMap::new(),
        stats: BTreeMap::new(),
        alignments: BTreeMap::new(),
        progressions: BTreeMap::new(),
        books: Vec::new(),
        edition_variants: Vec::new(),
        entity_books: BTreeMap::new(),
        entity_citations: BTreeMap::new(),
        powers: BTreeMap::new(),
        soulmelds: BTreeMap::new(),
        invocations: BTreeMap::new(),
        vestiges: BTreeMap::new(),
        mysteries: BTreeMap::new(),
        utterances: BTreeMap::new(),
        runtime_cache: Default::default(),
    };
    seed_standard_d20_frame(&mut pack);
    pack
}

fn seed_standard_d20_frame(pack: &mut CompiledRulePack) {
    for (abbr, name) in [
        ("STR", "Strength"),
        ("DEX", "Dexterity"),
        ("CON", "Constitution"),
        ("INT", "Intelligence"),
        ("WIS", "Wisdom"),
        ("CHA", "Charisma"),
    ] {
        pack.stats
            .entry(abbr.into())
            .or_insert_with(|| StatDefinition {
                id: abbr.into(),
                name: name.into(),
                modifier_formula: Some("floor((SCORE-10)/2)".into()),
            });
    }
    for (abbr, name) in [
        ("LG", "Lawful Good"),
        ("NG", "Neutral Good"),
        ("CG", "Chaotic Good"),
        ("LN", "Lawful Neutral"),
        ("TN", "True Neutral"),
        ("CN", "Chaotic Neutral"),
        ("LE", "Lawful Evil"),
        ("NE", "Neutral Evil"),
        ("CE", "Chaotic Evil"),
    ] {
        pack.alignments
            .entry(abbr.into())
            .or_insert_with(|| AlignmentDefinition {
                id: abbr.into(),
                name: name.into(),
                valid_for_deity: Some(true),
                valid_for_follower: Some(true),
            });
    }
    for (idx, (abbr, name)) in [
        ("F", "Fine"),
        ("D", "Diminutive"),
        ("T", "Tiny"),
        ("S", "Small"),
        ("M", "Medium"),
        ("L", "Large"),
        ("H", "Huge"),
        ("G", "Gargantuan"),
        ("C", "Colossal"),
    ]
    .into_iter()
    .enumerate()
    {
        pack.sizes
            .entry(abbr.into())
            .or_insert_with(|| SizeDefinition {
                id: abbr.into(),
                name: name.into(),
                size_number: Some(format!("{:03}", (idx + 1) * 10)),
            });
    }
    pack.ability_categories
        .entry("feat".into())
        .or_insert_with(|| AbilityCategoryDefinition {
            choice_restrictions: Default::default(),
            id: "feat".into(),
            name: "FEAT".into(),
            category: Some("FEAT".into()),
            type_tags: Vec::new(),
            ability_list: Vec::new(),
            pool: None,
        });
}

fn book_sort_rank(tier: SourceTier, legacy_policy: LegacyPolicy) -> u8 {
    if legacy_policy == LegacyPolicy::LegacyPrimary && tier == SourceTier::WotcLegacy {
        return 0;
    }
    match tier {
        SourceTier::WotcCore => 1,
        SourceTier::WotcSupplement => 2,
        SourceTier::WotcSetting => 3,
        SourceTier::DragonMagazine => 4,
        SourceTier::WotcLegacy => 5,
        SourceTier::LicensedSetting => 6,
        SourceTier::ThirdParty => 7,
        SourceTier::Homebrew => 8,
    }
}

struct MigrationTables<'a> {
    skill_rules: BTreeMap<String, &'a SkillMigrationRule>,
    skill_map: BTreeMap<String, Option<String>>,
    dr_map: BTreeMap<String, String>,
}

impl<'a> MigrationTables<'a> {
    fn from_conversion(conv: &'a ConversionTableFile) -> Self {
        let mut skill_rules = BTreeMap::new();
        let mut skill_map = BTreeMap::new();
        for rule in &conv.skill_migrations {
            let key = rule.legacy_name.to_ascii_lowercase();
            let target = if rule.canonical_name.trim().is_empty() {
                None
            } else {
                Some(rule.canonical_name.clone())
            };
            skill_rules.insert(key.clone(), rule);
            skill_map.insert(key, target);
        }
        let mut dr_map = BTreeMap::new();
        for rule in &conv.damage_reduction_migrations {
            dr_map.insert(
                rule.legacy_bypass.trim().to_ascii_lowercase(),
                rule.canonical_bypass.clone(),
            );
        }
        Self {
            skill_rules,
            skill_map,
            dr_map,
        }
    }

    fn should_migrate(book_edition: &str, legacy_policy: LegacyPolicy) -> bool {
        legacy_policy != LegacyPolicy::LegacyPrimary && book_edition.starts_with("3.0")
    }

    fn migrate_skill_list(
        &self,
        skills: &[String],
        book_edition: &str,
        legacy_policy: LegacyPolicy,
    ) -> Vec<String> {
        if !Self::should_migrate(book_edition, legacy_policy) {
            return skills.to_vec();
        }
        let mut out = Vec::new();
        let mut seen = BTreeSet::new();
        for raw in skills {
            let mapped = match self.skill_map.get(&raw.to_ascii_lowercase()) {
                Some(Some(canonical)) => canonical.clone(),
                Some(None) => continue,
                None => raw.clone(),
            };
            if seen.insert(mapped.to_ascii_lowercase()) {
                out.push(mapped);
            }
        }
        out
    }

    fn migrate_dr_bypass(&self, bypass: &str) -> String {
        let key = bypass.trim().to_ascii_lowercase();
        self.dr_map
            .get(&key)
            .cloned()
            .unwrap_or_else(|| bypass.to_string())
    }

    fn migrate_dr_value(&self, value: &str) -> String {
        if let Some((amt, bypass)) = value.rsplit_once('/') {
            format!("{}/{}", amt.trim(), self.migrate_dr_bypass(bypass))
        } else {
            self.migrate_dr_bypass(value)
        }
    }

    fn migrate_damage_reduction(
        &self,
        dr: &DamageReduction,
        book_edition: &str,
        legacy_policy: LegacyPolicy,
    ) -> DamageReduction {
        if !Self::should_migrate(book_edition, legacy_policy) {
            return dr.clone();
        }
        DamageReduction {
            value: self.migrate_dr_value(&dr.value),
            condition: dr
                .condition
                .as_ref()
                .and_then(|pred| self.migrate_predicate(pred, book_edition, legacy_policy)),
        }
    }

    fn migrate_predicate(
        &self,
        pred: &Predicate,
        book_edition: &str,
        legacy_policy: LegacyPolicy,
    ) -> Option<Predicate> {
        if !Self::should_migrate(book_edition, legacy_policy) {
            return Some(pred.clone());
        }
        match pred {
            Predicate::All(items) => {
                let migrated: Vec<Predicate> = items
                    .iter()
                    .filter_map(|p| self.migrate_predicate(p, book_edition, legacy_policy))
                    .collect();
                if migrated.is_empty() {
                    None
                } else {
                    Some(Predicate::All(migrated))
                }
            }
            Predicate::Any(items) => {
                let migrated: Vec<Predicate> = items
                    .iter()
                    .filter_map(|p| self.migrate_predicate(p, book_edition, legacy_policy))
                    .collect();
                if migrated.is_empty() {
                    None
                } else {
                    Some(Predicate::Any(migrated))
                }
            }
            Predicate::Not(inner) => self
                .migrate_predicate(inner, book_edition, legacy_policy)
                .map(|m| Predicate::Not(Box::new(m))),
            Predicate::AtLeast { n, items } => {
                let migrated: Vec<Predicate> = items
                    .iter()
                    .filter_map(|p| self.migrate_predicate(p, book_edition, legacy_policy))
                    .collect();
                let new_n = (*n).min(migrated.len() as u32);
                if new_n == 0 || migrated.is_empty() {
                    None
                } else {
                    Some(Predicate::AtLeast {
                        n: new_n,
                        items: migrated,
                    })
                }
            }
            Predicate::SkillRanks { specs, min_count } => {
                let mut kept: Vec<SkillRequirement> = Vec::new();
                let mut extra = Vec::new();
                let mut seen_kept: BTreeMap<String, usize> = BTreeMap::new();
                for spec in specs {
                    if spec.is_type {
                        kept.push(spec.clone());
                        continue;
                    }
                    match self.skill_rules.get(&spec.name.to_ascii_lowercase()) {
                        Some(rule) => {
                            if !rule.canonical_name.trim().is_empty() {
                                let key = rule.canonical_name.to_ascii_lowercase();
                                if let Some(&idx) = seen_kept.get(&key) {
                                    kept[idx].min_ranks = kept[idx].min_ranks.max(spec.min_ranks);
                                } else {
                                    seen_kept.insert(key, kept.len());
                                    let mut updated = spec.clone();
                                    updated.name = rule.canonical_name.clone();
                                    kept.push(updated);
                                }
                            } else if let Some(feat) = &rule.replacement_feature {
                                extra.push(Predicate::SpecialAbility {
                                    prefixes: vec![feat.clone()],
                                    min_count: 1,
                                });
                            }
                        }
                        None => {
                            let key = spec.name.to_ascii_lowercase();
                            if let Some(&idx) = seen_kept.get(&key) {
                                kept[idx].min_ranks = kept[idx].min_ranks.max(spec.min_ranks);
                            } else {
                                seen_kept.insert(key, kept.len());
                                kept.push(spec.clone());
                            }
                        }
                    }
                }
                if kept.is_empty() && extra.is_empty() {
                    None
                } else if extra.is_empty() {
                    Some(Predicate::SkillRanks {
                        min_count: (*min_count).min(kept.len() as u32).max(1),
                        specs: kept,
                    })
                } else if kept.is_empty() {
                    if extra.len() == 1 && *min_count <= 1 {
                        Some(extra.into_iter().next().unwrap())
                    } else if *min_count <= 1 {
                        Some(Predicate::Any(extra))
                    } else {
                        let new_n = (*min_count).min(extra.len() as u32);
                        Some(Predicate::AtLeast {
                            n: new_n,
                            items: extra,
                        })
                    }
                } else if *min_count <= 1 {
                    let mut all_options = vec![Predicate::SkillRanks {
                        specs: kept,
                        min_count: 1,
                    }];
                    all_options.extend(extra);
                    Some(Predicate::Any(all_options))
                } else {
                    let mut all_options: Vec<Predicate> = kept
                        .into_iter()
                        .map(|spec| Predicate::SkillRanks {
                            specs: vec![spec],
                            min_count: 1,
                        })
                        .collect();
                    all_options.extend(extra);
                    let new_n = (*min_count).min(all_options.len() as u32);
                    Some(Predicate::AtLeast {
                        n: new_n,
                        items: all_options,
                    })
                }
            }
            Predicate::SkillTotal { specs, total } => {
                let mut kept = Vec::new();
                let mut extra = Vec::new();
                let mut seen_kept = BTreeSet::new();
                for spec in specs {
                    if spec.is_type {
                        kept.push(spec.clone());
                        continue;
                    }
                    match self.skill_rules.get(&spec.name.to_ascii_lowercase()) {
                        Some(rule) => {
                            if !rule.canonical_name.trim().is_empty() {
                                if seen_kept.insert(rule.canonical_name.to_ascii_lowercase()) {
                                    let mut updated = spec.clone();
                                    updated.name = rule.canonical_name.clone();
                                    kept.push(updated);
                                }
                            } else if let Some(feat) = &rule.replacement_feature {
                                extra.push(Predicate::SpecialAbility {
                                    prefixes: vec![feat.clone()],
                                    min_count: 1,
                                });
                            }
                        }
                        None => {
                            if seen_kept.insert(spec.name.to_ascii_lowercase()) {
                                kept.push(spec.clone());
                            }
                        }
                    }
                }
                if kept.is_empty() && extra.is_empty() {
                    None
                } else if extra.is_empty() {
                    Some(Predicate::SkillTotal {
                        specs: kept,
                        total: *total,
                    })
                } else if kept.is_empty() {
                    if extra.len() == 1 {
                        Some(extra.into_iter().next().unwrap())
                    } else {
                        Some(Predicate::Any(extra))
                    }
                } else {
                    let mut all_options = vec![Predicate::SkillTotal {
                        specs: kept,
                        total: *total,
                    }];
                    all_options.extend(extra);
                    Some(Predicate::Any(all_options))
                }
            }
            Predicate::ClassSkill { specs, min_count } => {
                let mut kept = Vec::new();
                let mut extra = Vec::new();
                let mut seen_kept = BTreeSet::new();
                for spec in specs {
                    if spec.is_type {
                        kept.push(spec.clone());
                        continue;
                    }
                    match self.skill_rules.get(&spec.name.to_ascii_lowercase()) {
                        Some(rule) => {
                            if !rule.canonical_name.trim().is_empty() {
                                if seen_kept.insert(rule.canonical_name.to_ascii_lowercase()) {
                                    let mut updated = spec.clone();
                                    updated.name = rule.canonical_name.clone();
                                    kept.push(updated);
                                }
                            } else if let Some(feat) = &rule.replacement_feature {
                                extra.push(Predicate::SpecialAbility {
                                    prefixes: vec![feat.clone()],
                                    min_count: 1,
                                });
                            }
                        }
                        None => {
                            if seen_kept.insert(spec.name.to_ascii_lowercase()) {
                                kept.push(spec.clone());
                            }
                        }
                    }
                }
                if kept.is_empty() && extra.is_empty() {
                    None
                } else if extra.is_empty() {
                    Some(Predicate::ClassSkill {
                        min_count: (*min_count).min(kept.len() as u32).max(1),
                        specs: kept,
                    })
                } else if kept.is_empty() {
                    if extra.len() == 1 && *min_count <= 1 {
                        Some(extra.into_iter().next().unwrap())
                    } else if *min_count <= 1 {
                        Some(Predicate::Any(extra))
                    } else {
                        let new_n = (*min_count).min(extra.len() as u32);
                        Some(Predicate::AtLeast {
                            n: new_n,
                            items: extra,
                        })
                    }
                } else if *min_count <= 1 {
                    let mut all_options = vec![Predicate::ClassSkill {
                        specs: kept,
                        min_count: 1,
                    }];
                    all_options.extend(extra);
                    Some(Predicate::Any(all_options))
                } else {
                    let mut all_options: Vec<Predicate> = kept
                        .into_iter()
                        .map(|spec| Predicate::ClassSkill {
                            specs: vec![spec],
                            min_count: 1,
                        })
                        .collect();
                    all_options.extend(extra);
                    let new_n = (*min_count).min(all_options.len() as u32);
                    Some(Predicate::AtLeast {
                        n: new_n,
                        items: all_options,
                    })
                }
            }
            Predicate::DamageReduction { specs, min_count } => {
                let migrated_specs = specs
                    .iter()
                    .map(|spec| DamageReductionSpec {
                        kind: self.migrate_dr_bypass(&spec.kind),
                        min: spec.min,
                    })
                    .collect();
                Some(Predicate::DamageReduction {
                    specs: migrated_specs,
                    min_count: *min_count,
                })
            }
            other => Some(other.clone()),
        }
    }

    fn migrate_target(&self, target: &str) -> Option<String> {
        if target.len() >= 6 && target[..6].eq_ignore_ascii_case("SKILL.") {
            let suffix = &target[6..];
            let mut mapped = Vec::new();
            let mut seen = BTreeSet::new();
            for part in suffix.split(',') {
                let name = part.trim();
                let next = match self.skill_map.get(&name.to_ascii_lowercase()) {
                    Some(Some(canonical)) => canonical.clone(),
                    Some(None) => continue,
                    None => name.to_string(),
                };
                if seen.insert(next.to_ascii_lowercase()) {
                    mapped.push(next);
                }
            }
            if mapped.is_empty() {
                None
            } else {
                Some(format!("SKILL.{}", mapped.join(",")))
            }
        } else if target.len() >= 3
            && (target[..3].eq_ignore_ascii_case("DR.") || target[..3].eq_ignore_ascii_case("DR/"))
        {
            let prefix = &target[..3];
            let suffix = &target[3..];
            Some(format!("{prefix}{}", self.migrate_dr_bypass(suffix)))
        } else {
            Some(target.to_string())
        }
    }

    fn migrate_effect(
        &self,
        eff: &Effect,
        book_edition: &str,
        legacy_policy: LegacyPolicy,
    ) -> Option<Effect> {
        if !Self::should_migrate(book_edition, legacy_policy) {
            return Some(eff.clone());
        }
        let mut cloned = eff.clone();
        cloned.condition = cloned
            .condition
            .as_ref()
            .and_then(|c| self.migrate_predicate(c, book_edition, legacy_policy));
        match &mut cloned.action {
            EffectAction::Modify { modifier } => {
                modifier.condition = modifier
                    .condition
                    .as_ref()
                    .and_then(|c| self.migrate_predicate(c, book_edition, legacy_policy));
                modifier.target = self.migrate_target(&modifier.target)?;
            }
            EffectAction::ModifyFormula {
                target, condition, ..
            } => {
                *condition = condition
                    .as_ref()
                    .and_then(|c| self.migrate_predicate(c, book_edition, legacy_policy));
                *target = self.migrate_target(target)?;
            }
            EffectAction::ModifyVariable { condition, .. } => {
                *condition = condition
                    .as_ref()
                    .and_then(|c| self.migrate_predicate(c, book_edition, legacy_policy));
            }
            EffectAction::Choose { spec }
                if spec.len() >= 6 && spec[..6].eq_ignore_ascii_case("SKILL|") =>
            {
                let parts: Vec<&str> = spec[6..].split('|').collect();
                let mut mapped = Vec::new();
                let mut seen = BTreeSet::new();
                for part in parts {
                    let name = part.trim();
                    if name.is_empty() {
                        continue;
                    }
                    let next = match self.skill_map.get(&name.to_ascii_lowercase()) {
                        Some(Some(canonical)) => canonical.clone(),
                        Some(None) => continue,
                        None => name.to_string(),
                    };
                    if seen.insert(next.to_ascii_lowercase()) {
                        mapped.push(next);
                    }
                }
                if mapped.is_empty() {
                    return None;
                }
                *spec = format!("SKILL|{}", mapped.join("|"));
            }
            _ => {}
        }
        Some(cloned)
    }

    fn migrate_effects(
        &self,
        effects: &[Effect],
        book_edition: &str,
        legacy_policy: LegacyPolicy,
    ) -> Vec<Effect> {
        if !Self::should_migrate(book_edition, legacy_policy) {
            return effects.to_vec();
        }
        effects
            .iter()
            .filter_map(|e| self.migrate_effect(e, book_edition, legacy_policy))
            .collect()
    }

    fn migrate_predicates(
        &self,
        preds: &[Predicate],
        book_edition: &str,
        legacy_policy: LegacyPolicy,
    ) -> Vec<Predicate> {
        if !Self::should_migrate(book_edition, legacy_policy) {
            return preds.to_vec();
        }
        preds
            .iter()
            .filter_map(|p| self.migrate_predicate(p, book_edition, legacy_policy))
            .collect()
    }

    fn migrate_class_magic(
        &self,
        magic: &ClassMagic,
        book_edition: &str,
        legacy_policy: LegacyPolicy,
    ) -> ClassMagic {
        let mut out = magic.clone();
        if !Self::should_migrate(book_edition, legacy_policy) {
            return out;
        }
        for choice in &mut out.choices {
            for opt in &mut choice.options {
                opt.class_skills =
                    self.migrate_skill_list(&opt.class_skills, book_edition, legacy_policy);
            }
        }
        out
    }
}

fn format_citation(book: &BookManifestFile, page: Option<u32>) -> String {
    SourceCitation {
        book: book.id.clone(),
        page,
        errata: book.errata.clone(),
        notes: None,
    }
    .display_with_title(&book.title)
}

fn compile_books_into_pack(
    pack: &mut CompiledRulePack,
    ruleset: &str,
    legacy_policy: LegacyPolicy,
    conv: &ConversionTableFile,
    mut books: Vec<BookManifestFile>,
    mut summaries: Vec<BookSummary>,
) -> Result<(), String> {
    books.sort_by(|a, b| {
        book_sort_rank(a.tier, legacy_policy)
            .cmp(&book_sort_rank(b.tier, legacy_policy))
            .then_with(|| a.id.cmp(&b.id))
    });

    let migrations = MigrationTables::from_conversion(conv);

    // Pre-collect all explicitly declared supersession targets (`<book>:<kind>:<id>`)
    let mut superseded_targets = BTreeMap::<String, String>::new();
    if legacy_policy != LegacyPolicy::LegacyPrimary {
        for book in &books {
            for s in &book.skills {
                for old in &s.supersedes {
                    superseded_targets.insert(
                        old.to_ascii_lowercase(),
                        format!("{}:skill:{}", book.id, s.id),
                    );
                }
            }
            for r in &book.races {
                for old in &r.supersedes {
                    superseded_targets.insert(
                        old.to_ascii_lowercase(),
                        format!("{}:race:{}", book.id, r.id),
                    );
                }
            }
            for f in &book.feats {
                for old in &f.supersedes {
                    superseded_targets.insert(
                        old.to_ascii_lowercase(),
                        format!("{}:feat:{}", book.id, f.id),
                    );
                }
            }
            for sp in &book.spells {
                for old in &sp.supersedes {
                    superseded_targets.insert(
                        old.to_ascii_lowercase(),
                        format!("{}:spell:{}", book.id, sp.id),
                    );
                }
            }
            for c in &book.classes {
                for old in &c.supersedes {
                    superseded_targets.insert(
                        old.to_ascii_lowercase(),
                        format!("{}:class:{}", book.id, c.id),
                    );
                }
            }
            for t in &book.templates {
                for old in &t.supersedes {
                    superseded_targets.insert(
                        old.to_ascii_lowercase(),
                        format!("{}:template:{}", book.id, t.id),
                    );
                }
            }
            for eq in &book.equipment {
                for old in &eq.supersedes {
                    superseded_targets.insert(
                        old.to_ascii_lowercase(),
                        format!("{}:equipment:{}", book.id, eq.id),
                    );
                }
            }
            for em in &book.equipment_modifiers {
                for old in &em.supersedes {
                    superseded_targets.insert(
                        old.to_ascii_lowercase(),
                        format!("{}:equipmod:{}", book.id, em.id),
                    );
                }
            }
        }
    }

    let mut fingerprint_parts = vec![pack.header.rules_fingerprint.clone()];
    let mut pending_spell_extensions: Vec<(String, String, &TomlSpellListExtension)> = Vec::new();

    for book in &books {
        let mut entity_count = 0usize;
        let edition_badge = if book.edition.starts_with("3.0") {
            "3.0e"
        } else {
            book.edition.as_str()
        };

        // 1. Skills
        for skill in &book.skills {
            let qualified = format!("{}:skill:{}", book.id, skill.id);
            let citation = format_citation(book, skill.page);
            let is_superseded = superseded_targets.contains_key(&qualified.to_ascii_lowercase())
                || pack.skills.contains_key(&skill.id)
                || (legacy_policy != LegacyPolicy::LegacyPrimary
                    && book.edition.starts_with("3.0")
                    && migrations
                        .skill_map
                        .contains_key(&skill.id.to_ascii_lowercase()));

            if is_superseded {
                match legacy_policy {
                    LegacyPolicy::StrictCanonical => continue,
                    LegacyPolicy::SupersedeToVariant | LegacyPolicy::LegacyPrimary => {
                        let canonical_id = superseded_targets
                            .get(&qualified.to_ascii_lowercase())
                            .cloned()
                            .unwrap_or_else(|| format!("canonical:skill:{}", skill.id));
                        pack.edition_variants.push(EditionVariantRecord {
                            variant_id: qualified,
                            canonical_id,
                            kind: "skill".into(),
                            name: format!("{} ({edition_badge})", skill.name),
                            edition_label: edition_badge.into(),
                            book_id: book.id.clone(),
                            citation,
                            summary: format!(
                                "Key ability: {} · Trained only: {} · Armor check: {}",
                                skill.key_stat, skill.trained_only, skill.armor_check
                            ),
                        });
                        entity_count += 1;
                        continue;
                    }
                }
            }

            let mut def = SkillDefinition::new(&skill.id, &skill.name);
            def.key_stat = Some(skill.key_stat.clone());
            def.trained_only = skill.trained_only;
            def.armor_check = skill.armor_check;
            def.type_tags = skill.type_tags.clone();
            pack.entity_books
                .insert(format!("skill:{}", skill.id), book.id.clone());
            pack.entity_citations
                .insert(format!("skill:{}", skill.id), citation);
            pack.skills.insert(skill.id.clone(), def);
            entity_count += 1;
        }

        // 2. Races
        for race in &book.races {
            let playability = resolve_race_playability(race)?;
            let effective_la = match playability {
                RacePlayability::Playable => Some(race.level_adjustment.unwrap_or(0)),
                RacePlayability::CohortOnly => race.level_adjustment,
                RacePlayability::NonPlayable => None,
            };
            let la_label = match effective_la {
                Some(la) => format!("LA +{la}"),
                None => "LA: —".to_string(),
            };
            let qualified = format!("{}:race:{}", book.id, race.id);
            let citation = format_citation(book, race.page);
            let is_superseded = superseded_targets.contains_key(&qualified.to_ascii_lowercase())
                || pack.races.contains_key(&race.id);
            let (effective_id, effective_name) = if is_superseded {
                if legacy_policy == LegacyPolicy::StrictCanonical {
                    continue;
                }
                let canonical_id = superseded_targets
                    .get(&qualified.to_ascii_lowercase())
                    .cloned()
                    .unwrap_or_else(|| format!("canonical:race:{}", race.id));
                let rhd_note = race
                    .racial_hd
                    .filter(|&n| n > 0)
                    .map(|n| format!(" · {n} RHD"))
                    .unwrap_or_default();
                pack.edition_variants.push(EditionVariantRecord {
                    variant_id: qualified.clone(),
                    canonical_id,
                    kind: "race".into(),
                    name: format!("{} ({edition_badge})", race.name),
                    edition_label: edition_badge.into(),
                    book_id: book.id.clone(),
                    citation: citation.clone(),
                    summary: format!(
                        "Size {} · Speed {} ft. · {la_label}{rhd_note}",
                        race.size, race.speed_feet
                    ),
                });
                (
                    format!("{} ({edition_badge})", race.id),
                    format!("{} ({edition_badge})", race.name),
                )
            } else {
                (race.id.clone(), race.name.clone())
            };

            let mut def = RaceDefinition::new(&effective_id, &effective_name);
            def.size = race.size.clone();
            def.speed_feet = race.speed_feet;
            def.playability = playability;
            def.level_adjustment = effective_la;
            def.racial_hd = race.racial_hd.unwrap_or(0);
            def.racial_hit_die = race.racial_hit_die;
            def.ability_adjustments = race.ability_adjustments.clone();
            def.favored_class = race.favored_class.clone();
            def.extra_skill_points_per_level = race.extra_skill_points_per_level;
            def.skill_multiplier = race.skill_multiplier;
            def.traits.race_type = Some(race.creature_type.clone());
            def.traits.subtypes = race.subtypes.clone();
            def.traits.vision = race.vision.clone();
            def.traits.damage_reduction = race
                .damage_reduction
                .iter()
                .map(|dr| {
                    migrations.migrate_damage_reduction(
                        &dr.to_damage_reduction(),
                        &book.edition,
                        legacy_policy,
                    )
                })
                .collect();
            def.type_tags = match playability {
                RacePlayability::Playable => vec!["PC".into(), race.creature_type.clone()],
                RacePlayability::CohortOnly => {
                    vec!["CohortOnly".into(), race.creature_type.clone()]
                }
                RacePlayability::NonPlayable => {
                    vec![
                        "NonPlayable".into(),
                        "Monster".into(),
                        race.creature_type.clone(),
                    ]
                }
            };

            let mut entity = CompiledEntity {
                id: EntityId::new(ruleset, &book.id, "race", &effective_id),
                category: EntityCategory::Race,
                name: effective_name.clone(),
                type_tags: def.type_tags.clone(),
                effects: migrations.migrate_effects(&race.effects, &book.edition, legacy_policy),
                requirements: migrations.migrate_predicates(
                    &race.requirements,
                    &book.edition,
                    legacy_policy,
                ),
                legacy_tags: Vec::new(),
                unsupported_tags: Vec::new(),
                source: citation.clone(),
                ability_category: None,
                temporary_value: None,
                facts: BTreeMap::new(),
                traits: def.traits.clone(),
                metadata: Default::default(),
            };
            if race.bonus_first_level_feat {
                entity
                    .facts
                    .insert("BonusFirstLevelFeat".into(), "1".into());
            }
            pack.entity_books
                .insert(format!("race:{effective_id}"), book.id.clone());
            pack.entity_citations
                .insert(format!("race:{effective_id}"), citation);
            pack.races.insert(effective_id, def);
            pack.entities.push(entity);
            entity_count += 1;
        }

        // 3. Domains, Deities, Equipment, Equipment Modifiers, Templates, Companion Mods
        for dom in &book.domains {
            let citation = format_citation(book, dom.page);
            let mut def = DomainDefinition::new(&dom.id, &dom.name);
            def.granted_power = Some(dom.granted_power.clone());
            for (lvl_str, spell_name) in &dom.spells {
                let lvl = lvl_str
                    .parse::<u32>()
                    .map_err(|_| format!("{}: invalid domain spell level '{lvl_str}'", dom.id))?;
                def.domain_spells.push(DomainSpell {
                    level: lvl,
                    name: spell_name.clone(),
                });
                def.spell_list.push(spell_name.clone());
            }
            def.domain_spells.sort_by_key(|s| s.level);
            pack.entity_books
                .insert(format!("domain:{}", dom.id), book.id.clone());
            pack.entity_citations
                .insert(format!("domain:{}", dom.id), citation);
            pack.domains.insert(dom.id.clone(), def);
            entity_count += 1;
        }

        for deity in &book.deities {
            let citation = format_citation(book, deity.page);
            let mut def = DeityDefinition::new(&deity.id, &deity.name);
            def.alignment = Some(deity.alignment.clone());
            def.domains = deity.domains.clone();
            def.favored_weapon = deity.favored_weapon.clone();
            def.pantheon = deity.pantheon.clone();
            def.valid_for_deity = Some(true);
            def.valid_for_follower = Some(true);
            pack.entity_books
                .insert(format!("deity:{}", deity.id), book.id.clone());
            pack.entity_citations
                .insert(format!("deity:{}", deity.id), citation);
            pack.deities.insert(deity.id.clone(), def);
            entity_count += 1;
        }

        for item in &book.equipment {
            let qualified = format!("{}:equipment:{}", book.id, item.id);
            let citation = format_citation(book, item.page);
            let is_superseded = superseded_targets.contains_key(&qualified.to_ascii_lowercase())
                || pack.equipment.contains_key(&item.id);
            let (effective_id, effective_name) = if is_superseded {
                if legacy_policy == LegacyPolicy::StrictCanonical {
                    continue;
                }
                let canonical_id = superseded_targets
                    .get(&qualified.to_ascii_lowercase())
                    .cloned()
                    .unwrap_or_else(|| format!("canonical:equipment:{}", item.id));
                pack.edition_variants.push(EditionVariantRecord {
                    variant_id: qualified.clone(),
                    canonical_id,
                    kind: "equipment".into(),
                    name: format!("{} ({edition_badge})", item.name),
                    edition_label: edition_badge.into(),
                    book_id: book.id.clone(),
                    citation: citation.clone(),
                    summary: item.summary.clone(),
                });
                (
                    format!("{} ({edition_badge})", item.id),
                    format!("{} ({edition_badge})", item.name),
                )
            } else {
                (item.id.clone(), item.name.clone())
            };

            let mut def = EquipmentDefinition::new(&effective_id, &effective_name);
            def.cost_gp = item.cost_gp;
            def.weight_lb = item.weight_lb;
            def.armor_bonus = item.armor_bonus;
            def.max_dex_bonus = item.max_dex_bonus;
            def.armor_check_penalty = item.armor_check_penalty;
            def.arcane_failure_percent = item.arcane_failure_percent;
            def.type_tags = item.type_tags.clone();
            def.damage = item.damage.clone();
            def.crit_mult = item.crit_mult.clone();
            def.crit_range = item.crit_range;
            def.wield = item.wield.clone();
            def.base_item = item.base_item.clone();
            def.slots = item.slots;
            def.slot = item.slot;
            def.proficiency = item.proficiency.clone();
            def.material = item.material.clone();
            def.composition = item.composition.clone();
            def.equipment_mods = item.equipment_mods.clone();
            def.alternate_equipment_mods = item.alternate_equipment_mods.clone();
            let migrated_effects =
                migrations.migrate_effects(&item.effects, &book.edition, legacy_policy);
            if !migrated_effects.is_empty() {
                pack.entities.push(CompiledEntity {
                    id: EntityId::new(ruleset, &book.id, "equipment", &effective_id),
                    category: EntityCategory::Equipment,
                    name: effective_name.clone(),
                    type_tags: def.type_tags.clone(),
                    effects: migrated_effects,
                    requirements: Vec::new(),
                    legacy_tags: Vec::new(),
                    unsupported_tags: Vec::new(),
                    source: citation.clone(),
                    ability_category: None,
                    temporary_value: None,
                    facts: BTreeMap::new(),
                    traits: Default::default(),
                    metadata: Default::default(),
                });
            }
            pack.entity_books
                .insert(format!("equipment:{effective_id}"), book.id.clone());
            pack.entity_citations
                .insert(format!("equipment:{effective_id}"), citation);
            pack.equipment.insert(effective_id, def);
            entity_count += 1;
        }

        for em in &book.equipment_modifiers {
            let qualified = format!("{}:equipmod:{}", book.id, em.id);
            let citation = format_citation(book, em.page);
            let is_superseded = superseded_targets.contains_key(&qualified.to_ascii_lowercase())
                || pack.equipment_modifiers.contains_key(&em.id);
            let (effective_id, effective_name) = if is_superseded {
                if legacy_policy == LegacyPolicy::StrictCanonical {
                    continue;
                }
                let canonical_id = superseded_targets
                    .get(&qualified.to_ascii_lowercase())
                    .cloned()
                    .unwrap_or_else(|| format!("canonical:equipmod:{}", em.id));
                pack.edition_variants.push(EditionVariantRecord {
                    variant_id: qualified.clone(),
                    canonical_id,
                    kind: "equipmod".into(),
                    name: format!("{} ({edition_badge})", em.name),
                    edition_label: edition_badge.into(),
                    book_id: book.id.clone(),
                    citation: citation.clone(),
                    summary: em.summary.clone(),
                });
                (
                    format!("{} ({edition_badge})", em.id),
                    format!("{} ({edition_badge})", em.name),
                )
            } else {
                (em.id.clone(), em.name.clone())
            };

            let mut def = EquipmentModifierDefinition::new(&effective_id, &effective_name);
            def.cost_gp = em.cost_gp;
            def.weight_lb = em.weight_lb;
            def.armor_bonus = em.armor_bonus;
            def.plus = em.plus;
            def.max_dex_bonus_delta = em.max_dex_bonus_delta;
            def.armor_check_penalty_delta = em.armor_check_penalty_delta;
            def.arcane_failure_delta = em.arcane_failure_delta;
            def.type_tags = em.type_tags.clone();
            def.item_types = em.item_types.clone();
            def.armor_types = em.armor_types.clone();
            def.replaces = em.replaces.clone();
            def.charges = em.charges.clone();
            def.summary = em.summary.clone();
            def.traits.spell_resistance = em.spell_resistance.clone();
            def.traits.damage_reduction = em
                .damage_reduction
                .iter()
                .map(|dr| {
                    migrations.migrate_damage_reduction(
                        &dr.to_damage_reduction(),
                        &book.edition,
                        legacy_policy,
                    )
                })
                .collect();
            let migrated_effects =
                migrations.migrate_effects(&em.effects, &book.edition, legacy_policy);
            let migrated_reqs =
                migrations.migrate_predicates(&em.requirements, &book.edition, legacy_policy);
            if !migrated_effects.is_empty() || !migrated_reqs.is_empty() {
                pack.entities.push(CompiledEntity {
                    id: EntityId::new(ruleset, &book.id, "equipmod", &effective_id),
                    category: EntityCategory::Equipment,
                    name: effective_name.clone(),
                    type_tags: def.type_tags.clone(),
                    effects: migrated_effects,
                    requirements: migrated_reqs,
                    legacy_tags: Vec::new(),
                    unsupported_tags: Vec::new(),
                    source: citation.clone(),
                    ability_category: None,
                    temporary_value: None,
                    facts: BTreeMap::new(),
                    traits: def.traits.clone(),
                    metadata: Default::default(),
                });
            }
            pack.entity_books
                .insert(format!("equipmod:{effective_id}"), book.id.clone());
            pack.entity_citations
                .insert(format!("equipmod:{effective_id}"), citation);
            pack.equipment_modifiers.insert(effective_id, def);
            entity_count += 1;
        }

        for tmpl in &book.templates {
            let playability = tmpl.playability.unwrap_or(if tmpl.playable == Some(false) {
                RacePlayability::NonPlayable
            } else {
                RacePlayability::Playable
            });
            let qualified = format!("{}:template:{}", book.id, tmpl.id);
            let citation = format_citation(book, tmpl.page);
            let is_superseded = superseded_targets.contains_key(&qualified.to_ascii_lowercase())
                || pack.templates.contains_key(&tmpl.id);
            let (effective_id, effective_name) = if is_superseded {
                if legacy_policy == LegacyPolicy::StrictCanonical {
                    continue;
                }
                let canonical_id = superseded_targets
                    .get(&qualified.to_ascii_lowercase())
                    .cloned()
                    .unwrap_or_else(|| format!("canonical:template:{}", tmpl.id));
                pack.edition_variants.push(EditionVariantRecord {
                    variant_id: qualified.clone(),
                    canonical_id,
                    kind: "template".into(),
                    name: format!("{} ({edition_badge})", tmpl.name),
                    edition_label: edition_badge.into(),
                    book_id: book.id.clone(),
                    citation: citation.clone(),
                    summary: tmpl.summary.clone(),
                });
                (
                    format!("{} ({edition_badge})", tmpl.id),
                    format!("{} ({edition_badge})", tmpl.name),
                )
            } else {
                (tmpl.id.clone(), tmpl.name.clone())
            };

            let mut def = TemplateDefinition::new(&effective_id, &effective_name);
            def.kind = tmpl.kind;
            def.playability = playability;
            def.level_adjustment = match playability {
                RacePlayability::NonPlayable => None,
                _ => tmpl.level_adjustment,
            };
            def.ability_adjustments = tmpl.ability_adjustments.clone();
            def.cr_adjustment = tmpl.cr_adjustment;
            def.racial_hd = tmpl.racial_hd;
            def.type_override = tmpl.type_override.clone();
            def.summary = tmpl.summary.clone();
            def.type_tags = tmpl.type_tags.clone();
            def.hit_die_override = tmpl.hit_die_override.clone();
            def.add_levels = tmpl.add_levels.clone();
            def.stat_minimums = tmpl.stat_minimums.clone();
            def.traits.race_type = tmpl.type_override.clone();
            def.traits.subtypes = tmpl.subtypes.clone();
            def.traits.vision = tmpl.vision.clone();
            def.traits.spell_resistance = tmpl.spell_resistance.clone();
            def.traits.natural_attacks = tmpl.natural_attacks.clone();
            def.traits.damage_reduction = tmpl
                .damage_reduction
                .iter()
                .map(|dr| {
                    migrations.migrate_damage_reduction(
                        &dr.to_damage_reduction(),
                        &book.edition,
                        legacy_policy,
                    )
                })
                .collect();

            let mut effects =
                migrations.migrate_effects(&tmpl.effects, &book.edition, legacy_policy);
            for (stat, adj) in &tmpl.ability_adjustments {
                if *adj != 0 {
                    effects.push(Effect {
                        phase: EffectPhase::Template,
                        condition: None,
                        action: EffectAction::Modify {
                            modifier: Modifier::add(
                                format!("STAT.{}", stat.trim().to_ascii_uppercase()),
                                *adj,
                            )
                            .with_source(Provenance::new(
                                &citation,
                                format!("{} ability adjustment", effective_name),
                            )),
                        },
                        source: Provenance::new(&citation, format!("{} template", effective_name)),
                    });
                }
            }

            let entity = CompiledEntity {
                id: EntityId::new(ruleset, &book.id, "template", &effective_id),
                category: EntityCategory::Template,
                name: effective_name.clone(),
                type_tags: def.type_tags.clone(),
                effects,
                requirements: migrations.migrate_predicates(
                    &tmpl.requirements,
                    &book.edition,
                    legacy_policy,
                ),
                legacy_tags: Vec::new(),
                unsupported_tags: Vec::new(),
                source: citation.clone(),
                ability_category: None,
                temporary_value: None,
                facts: BTreeMap::new(),
                traits: def.traits.clone(),
                metadata: Default::default(),
            };

            pack.entity_books
                .insert(format!("template:{effective_id}"), book.id.clone());
            pack.entity_citations
                .insert(format!("template:{effective_id}"), citation);
            pack.templates.insert(effective_id, def);
            pack.entities.push(entity);
            entity_count += 1;
        }

        for cm in &book.companion_mods {
            let citation = format_citation(book, cm.page);
            let mut def = CompanionModDefinition::new(&cm.id, &cm.companion_type);
            def.master_variable = cm.master_variable.clone();
            def.master_level = cm.master_level;
            def.hit_dice_bonus = cm.hit_dice_bonus;
            def.spell_resistance = cm.spell_resistance.clone();
            def.abilities = cm.abilities.clone();
            def.race_names = cm.races.clone();
            def.traits.vision = cm.vision.clone();
            def.traits.natural_attacks = cm.natural_attacks.clone();
            def.traits.damage_reduction = cm
                .damage_reduction
                .iter()
                .map(|dr| {
                    migrations.migrate_damage_reduction(
                        &dr.to_damage_reduction(),
                        &book.edition,
                        legacy_policy,
                    )
                })
                .collect();
            def.bonuses = cm.bonuses.clone();

            pack.entity_books
                .entry(format!("companion_mod:{}", cm.id))
                .or_insert_with(|| book.id.clone());
            pack.entity_citations
                .entry(format!("companion_mod:{}", cm.id))
                .or_insert(citation);
            pack.companion_mods
                .entry(cm.id.clone())
                .or_default()
                .push(def);
            entity_count += 1;
        }

        // 4. Spells (pure Vancian) + Subsystem Collections (Powers, Soulmelds, Invocations, Vestiges, Mysteries, Utterances)
        for spell in &book.spells {
            let qualified = format!("{}:spell:{}", book.id, spell.id);
            let citation = format_citation(book, spell.page);
            let is_superseded = superseded_targets.contains_key(&qualified.to_ascii_lowercase())
                || pack.spells.contains_key(&spell.id);
            let (effective_id, effective_name) = if is_superseded {
                if legacy_policy == LegacyPolicy::StrictCanonical {
                    continue;
                }
                let canonical_id = superseded_targets
                    .get(&qualified.to_ascii_lowercase())
                    .cloned()
                    .unwrap_or_else(|| format!("canonical:spell:{}", spell.id));
                pack.edition_variants.push(EditionVariantRecord {
                    variant_id: qualified.clone(),
                    canonical_id,
                    kind: "spell".into(),
                    name: format!("{} ({edition_badge})", spell.name),
                    edition_label: edition_badge.into(),
                    book_id: book.id.clone(),
                    citation: citation.clone(),
                    summary: spell.summary.clone(),
                });
                (
                    format!("{} ({edition_badge})", spell.id),
                    format!("{} ({edition_badge})", spell.name),
                )
            } else {
                (spell.id.clone(), spell.name.clone())
            };

            let mut def = SpellDefinition::new(&effective_id, &effective_name);
            def.school = spell.school.clone();
            def.subschool = spell.subschool.clone();
            def.descriptors = spell.descriptors.clone();
            def.class_levels = spell.class_levels.clone();
            def.level = spell.class_levels.values().copied().min().unwrap_or(0);
            def.domains = spell.domains.clone();
            def.is_psionic = false;
            def.profile = spell.profile.clone();
            pack.entity_books
                .insert(format!("spell:{effective_id}"), book.id.clone());
            pack.entity_citations
                .insert(format!("spell:{effective_id}"), citation);
            pack.spells.insert(effective_id, def);
            entity_count += 1;
        }

        for ext in &book.spell_list_extensions {
            pending_spell_extensions.push((book.id.clone(), format_citation(book, ext.page), ext));
        }

        for power in &book.powers {
            let citation = format_citation(book, power.page);
            let def = PowerDefinition {
                id: power.id.clone(),
                name: power.name.clone(),
                discipline: power.discipline.clone(),
                subdiscipline: power.subdiscipline.clone(),
                descriptors: power.descriptors.clone(),
                classes: power.classes.clone(),
                display: power.display.clone(),
                manifesting_time: power.manifesting_time.clone(),
                range: power.range.clone(),
                target_or_area: power.target_or_area.clone(),
                duration: power.duration.clone(),
                saving_throw: power.saving_throw.clone(),
                power_resistance: power.power_resistance,
                power_points: power.power_points,
                augment: power.augment.clone(),
                xp_cost: power.xp_cost.clone(),
                summary: power.summary.clone(),
                page: power.page,
            };
            pack.entity_books
                .insert(format!("power:{}", power.id), book.id.clone());
            pack.entity_citations
                .insert(format!("power:{}", power.id), citation);
            pack.powers.insert(power.id.clone(), def);
            entity_count += 1;
        }

        for sm in &book.soulmelds {
            let citation = format_citation(book, sm.page);
            let def = SoulmeldDefinition {
                id: sm.id.clone(),
                name: sm.name.clone(),
                classes: sm.classes.clone(),
                descriptors: sm.descriptors.clone(),
                chakras: sm.chakras.clone(),
                alignment_restrictions: sm.alignment_restrictions.clone(),
                saving_throw: sm.saving_throw.clone(),
                spell_resistance: sm.spell_resistance,
                essentia_capacity_note: sm.essentia_capacity_note.clone(),
                essentia_effect: sm.essentia_effect.clone(),
                chakra_effects: sm.chakra_effects.clone(),
                summary: sm.summary.clone(),
                page: sm.page,
            };
            pack.entity_books
                .insert(format!("soulmeld:{}", sm.id), book.id.clone());
            pack.entity_citations
                .insert(format!("soulmeld:{}", sm.id), citation);
            pack.soulmelds.insert(sm.id.clone(), def);
            entity_count += 1;
        }

        for inv in &book.invocations {
            let citation = format_citation(book, inv.page);
            let def = InvocationDefinition {
                id: inv.id.clone(),
                name: inv.name.clone(),
                classes: inv.classes.clone(),
                grade: inv.grade,
                equivalent_level: inv.equivalent_level,
                blast_shape: inv.blast_shape,
                blast_essence: inv.blast_essence,
                breath_effect: inv.breath_effect,
                duration: inv.duration.clone(),
                saving_throw: inv.saving_throw.clone(),
                spell_resistance: inv.spell_resistance,
                summary: inv.summary.clone(),
                page: inv.page,
            };
            pack.entity_books
                .insert(format!("invocation:{}", inv.id), book.id.clone());
            pack.entity_citations
                .insert(format!("invocation:{}", inv.id), citation);
            pack.invocations.insert(inv.id.clone(), def);
            entity_count += 1;
        }

        for v in &book.vestiges {
            let citation = format_citation(book, v.page);
            let def = VestigeDefinition {
                id: v.id.clone(),
                name: v.name.clone(),
                level: v.level,
                binding_dc: v.binding_dc,
                special_requirement: v.special_requirement.clone(),
                sign: v.sign.clone(),
                influence: v.influence.clone(),
                granted_abilities: v.granted_abilities.clone(),
                alignment_note: v.alignment_note.clone(),
                summary: v.summary.clone(),
                page: v.page,
            };
            pack.entity_books
                .insert(format!("vestige:{}", v.id), book.id.clone());
            pack.entity_citations
                .insert(format!("vestige:{}", v.id), citation);
            pack.vestiges.insert(v.id.clone(), def);
            entity_count += 1;
        }

        for m in &book.mysteries {
            let citation = format_citation(book, m.page);
            let def = MysteryDefinition {
                id: m.id.clone(),
                name: m.name.clone(),
                path: m.path.clone(),
                grade: m.grade,
                level: m.level,
                school: m.school.clone(),
                subschool: m.subschool.clone(),
                descriptors: m.descriptors.clone(),
                classes: m.classes.clone(),
                casting_time: m.casting_time.clone(),
                range: m.range.clone(),
                duration: m.duration.clone(),
                saving_throw: m.saving_throw.clone(),
                spell_resistance: m.spell_resistance,
                summary: m.summary.clone(),
                page: m.page,
            };
            pack.entity_books
                .insert(format!("mystery:{}", m.id), book.id.clone());
            pack.entity_citations
                .insert(format!("mystery:{}", m.id), citation);
            pack.mysteries.insert(m.id.clone(), def);
            entity_count += 1;
        }

        for u in &book.utterances {
            let citation = format_citation(book, u.page);
            let def = UtteranceDefinition {
                id: u.id.clone(),
                name: u.name.clone(),
                lexicon: u.lexicon,
                level: u.level,
                classes: u.classes.clone(),
                range: u.range.clone(),
                duration: u.duration.clone(),
                saving_throw: u.saving_throw.clone(),
                spell_resistance: u.spell_resistance,
                normal_effect: u.normal_effect.clone(),
                reversed_effect: u.reversed_effect.clone(),
                summary: u.summary.clone(),
                page: u.page,
            };
            pack.entity_books
                .insert(format!("utterance:{}", u.id), book.id.clone());
            pack.entity_citations
                .insert(format!("utterance:{}", u.id), citation);
            pack.utterances.insert(u.id.clone(), def);
            entity_count += 1;
        }

        // 5. Martial Maneuvers & Stances (never stuffed into spells!)
        for man in &book.maneuvers {
            let citation = format_citation(book, man.page);
            let def = Maneuver {
                name: man.name.clone(),
                discipline: man.discipline.clone(),
                level: man.level,
                stance: man.stance,
                action: man.action.clone(),
                prerequisite_count: man.prerequisite_count,
                teleportation: man.teleportation,
                source: citation.clone(),
            };
            pack.entity_books
                .insert(format!("maneuver:{}", man.id), book.id.clone());
            pack.entity_citations
                .insert(format!("maneuver:{}", man.id), citation);
            pack.maneuvers.insert(man.name.clone(), def);
            entity_count += 1;
        }

        // 6. Feats
        for feat in &book.feats {
            let qualified = format!("{}:feat:{}", book.id, feat.id);
            let citation = format_citation(book, feat.page);
            let is_superseded = superseded_targets.contains_key(&qualified.to_ascii_lowercase())
                || pack.abilities.contains_key(&feat.id)
                || pack.entities.iter().any(|e| {
                    matches!(e.category, EntityCategory::Feat | EntityCategory::Ability)
                        && e.name.eq_ignore_ascii_case(&feat.name)
                });
            let (effective_id, effective_name) = if is_superseded {
                if legacy_policy == LegacyPolicy::StrictCanonical {
                    continue;
                }
                let canonical_id = superseded_targets
                    .get(&qualified.to_ascii_lowercase())
                    .cloned()
                    .unwrap_or_else(|| format!("canonical:feat:{}", feat.id));
                pack.edition_variants.push(EditionVariantRecord {
                    variant_id: qualified.clone(),
                    canonical_id,
                    kind: "feat".into(),
                    name: format!("{} ({edition_badge})", feat.name),
                    edition_label: edition_badge.into(),
                    book_id: book.id.clone(),
                    citation: citation.clone(),
                    summary: feat.summary.clone(),
                });
                (
                    format!("{} ({edition_badge})", feat.id),
                    format!("{} ({edition_badge})", feat.name),
                )
            } else {
                (feat.id.clone(), feat.name.clone())
            };

            let (category, entity_cat) = if feat.feat_types.iter().any(|t| t == "Flaw") {
                ("Flaw", EntityCategory::Feat)
            } else if feat.feat_types.iter().any(|t| t == "SpecialAbility") {
                ("Special Ability", EntityCategory::Ability)
            } else if feat.feat_types.iter().any(|t| t == "RogueSpecialAbility") {
                ("rogue_special_ability", EntityCategory::Ability)
            } else {
                ("FEAT", EntityCategory::Feat)
            };
            if category == "Flaw" {
                pack.ability_categories
                    .entry("flaw".into())
                    .or_insert_with(|| AbilityCategoryDefinition {
                        choice_restrictions: Default::default(),
                        id: "flaw".into(),
                        name: "Flaw".into(),
                        category: Some("Flaw".into()),
                        type_tags: vec!["Flaw".into()],
                        ability_list: Vec::new(),
                        pool: Some("2".into()),
                    });
            } else if category == "Special Ability" {
                pack.ability_categories
                    .entry("special_ability".into())
                    .or_insert_with(|| AbilityCategoryDefinition {
                        choice_restrictions: Default::default(),
                        id: "special_ability".into(),
                        name: "Special Ability".into(),
                        category: Some("Special Ability".into()),
                        type_tags: vec!["SpecialAbility".into()],
                        ability_list: Vec::new(),
                        pool: None,
                    });
            }
            let entity_id = EntityId::new(
                ruleset,
                &book.id,
                if entity_cat == EntityCategory::Ability {
                    "ability"
                } else {
                    "feat"
                },
                &effective_id,
            );
            let choose_spec = feat.choice.as_ref().map(|choice| {
                if matches!(
                    choice.category.to_ascii_uppercase().as_str(),
                    "SCHOOLS"
                        | "SPELLS"
                        | "SKILLS"
                        | "WEAPONPROF"
                        | "ARMORPROF"
                        | "SHIELDPROF"
                        | "DOMAIN"
                ) {
                    format!("{}|{}", choice.category, choice.types.join(","))
                } else {
                    format!(
                        "ABILITY|{}|TYPE={}",
                        choice.category,
                        choice.types.join(",")
                    )
                }
            });
            let mut effects =
                migrations.migrate_effects(&feat.effects, &book.edition, legacy_policy);
            let needs_list_choice = effects.iter().any(|e| match &e.action {
                EffectAction::Modify { modifier } => modifier.target.contains("%LIST"),
                EffectAction::ModifyFormula {
                    target, expression, ..
                } => target.contains("%LIST") || expression.contains("%LIST"),
                EffectAction::ModifyVariable {
                    names, expression, ..
                } => names.iter().any(|n| n.contains("%LIST")) || expression.contains("%LIST"),
                EffectAction::DefineVariable { name, expression } => {
                    name.contains("%LIST") || expression.contains("%LIST")
                }
                _ => false,
            });
            if needs_list_choice {
                if let Some(spec) = &choose_spec {
                    if !effects
                        .iter()
                        .any(|e| matches!(e.action, EffectAction::Choose { .. }))
                    {
                        effects.insert(
                            0,
                            Effect {
                                phase: EffectPhase::Feat,
                                condition: None,
                                action: EffectAction::Choose { spec: spec.clone() },
                                source: Provenance::new(
                                    &citation,
                                    format!("{effective_name} choice"),
                                ),
                            },
                        );
                    }
                }
            }
            let mut entity = CompiledEntity {
                id: entity_id.clone(),
                category: entity_cat,
                name: effective_name.clone(),
                type_tags: feat.feat_types.clone(),
                effects,
                requirements: migrations.migrate_predicates(
                    &feat.requirements,
                    &book.edition,
                    legacy_policy,
                ),
                legacy_tags: Vec::new(),
                unsupported_tags: Vec::new(),
                source: citation.clone(),
                ability_category: Some(category.into()),
                temporary_value: None,
                facts: BTreeMap::new(),
                traits: Default::default(),
                metadata: Default::default(),
            };
            entity.metadata.spell_rule = feat.spell_rule;
            entity.metadata.metamagic_cost = feat.metamagic_cost;
            entity.metadata.sudden_rule = feat.sudden_rule;
            if category != "Special Ability" {
                entity.facts.insert("NativeRuleId".into(), qualified);
            }
            if !feat.summary.is_empty() {
                entity.facts.insert("Summary".into(), feat.summary.clone());
            }
            if !feat.pending.is_empty() {
                entity
                    .facts
                    .insert("NativeRulePending".into(), feat.pending.join("; "));
            }

            pack.abilities.insert(
                entity_id.key.clone(),
                AbilityDefinition {
                    id: entity_id.key.clone(),
                    name: effective_name.clone(),
                    category: Some(category.into()),
                    type_tags: feat.feat_types.clone(),
                    stack: Some(feat.repeatable),
                    multi: Some(feat.repeatable),
                    choose: choose_spec,
                },
            );
            pack.entity_books
                .insert(format!("feat:{effective_id}"), book.id.clone());
            pack.entity_citations
                .insert(format!("feat:{effective_id}"), citation);
            pack.entities.push(entity);
            entity_count += 1;
        }

        // 7. Classes (Base, NPC, Prestige, Racial Paragon, Monster Progression + Edition Variants)
        for cls in &book.classes {
            if cls.hit_die == 0 || cls.max_level == 0 {
                return Err(format!("{}: invalid class hit_die or max_level", cls.id));
            }
            let qualified = format!("{}:class:{}", book.id, cls.id);
            let citation = format_citation(book, cls.page);
            let is_superseded = superseded_targets.contains_key(&qualified.to_ascii_lowercase())
                || pack.classes.contains_key(&cls.id);

            let (effective_id, effective_name, serves_as_canonical) = if is_superseded {
                if legacy_policy == LegacyPolicy::StrictCanonical {
                    continue;
                }
                let canonical_id = superseded_targets
                    .get(&qualified.to_ascii_lowercase())
                    .cloned()
                    .unwrap_or_else(|| format!("canonical:class:{}", cls.id));
                let canonical_short = canonical_id
                    .rsplit_once(':')
                    .map(|(_, s)| s.to_string())
                    .unwrap_or_else(|| cls.id.clone());
                let var_name = format!("{} ({edition_badge})", cls.name);
                let summary_text = if cls.description.is_empty() {
                    format!(
                        "d{} HD · {} skill pts/lvl · {:?} BAB",
                        cls.hit_die, cls.skill_points, cls.attack
                    )
                } else {
                    cls.description.clone()
                };
                pack.edition_variants.push(EditionVariantRecord {
                    variant_id: qualified.clone(),
                    canonical_id,
                    kind: "class".into(),
                    name: var_name.clone(),
                    edition_label: edition_badge.into(),
                    book_id: book.id.clone(),
                    citation: citation.clone(),
                    summary: summary_text.clone(),
                });
                // Also register as an inspectable VariantDefinition linked to the canonical class!
                let mut vdef = VariantDefinition::new(
                    format!(
                        "{}:edition_variant:{}",
                        book.id,
                        cls.id.to_ascii_lowercase().replace(' ', "_")
                    ),
                    format!("{} ({edition_badge} Printing)", cls.name),
                );
                vdef.applies_to = Some(canonical_short.clone());
                vdef.kind = Some("edition_variant".into());
                vdef.summary = summary_text;
                vdef.grants = cls
                    .features
                    .iter()
                    .map(|f| format!("{}|PRECLASS:1,{canonical_short}={}", f.name, f.level))
                    .collect();
                pack.variants.insert(vdef.id.clone(), vdef);

                (
                    format!("{} ({edition_badge})", cls.id),
                    var_name,
                    Some(canonical_short),
                )
            } else {
                (cls.id.clone(), cls.name.clone(), None)
            };

            let migrated_skills =
                migrations.migrate_skill_list(&cls.class_skills, &book.edition, legacy_policy);

            let mut class = ClassDefinition::new(&effective_id, &effective_name);
            class.description = cls.description.clone();
            class.hit_die = format!("d{}", cls.hit_die);
            class.max_level = cls.max_level;
            class.is_prestige = cls.kind.is_prestige();
            class.is_psionic = cls.psionic || cls.magic.psionic.is_some();
            class.requires_spellbook = cls.requires_spellbook;
            class.serves_as = serves_as_canonical;
            class.attack_progression = cls.attack;
            class.fortitude = cls.fortitude;
            class.reflex = cls.reflex;
            class.will = cls.will;
            class.skill_points_per_level = cls.skill_points;
            class.class_skills = migrated_skills;
            class.type_tags = cls.kind.type_tags();
            if let Some(psionic_meta) = &cls.magic.psionic {
                if !psionic_meta.ability.is_empty() && class.spellcasting_ability.is_none() {
                    class.spellcasting_ability = Some(psionic_meta.ability.clone());
                }
            }

            if let Some(casting) = &cls.casting {
                class.spellcasting_ability = Some(casting.ability.clone());
                class.casting_type = casting.mode;
                class.spell_power = casting.power;
                class.spell_type = power_name(casting.power).into();
                class.spell_slots = casting
                    .slots
                    .iter()
                    .map(|row| (row.level, row.slots.clone()))
                    .collect();
                class.spells_known = casting
                    .known
                    .iter()
                    .map(|row| (row.level, row.slots.clone()))
                    .collect();
            }
            for row in &cls.advancement {
                class
                    .level_spellcaster_advance
                    .entry(row.level)
                    .or_default()
                    .push(row.scope.name().into());
            }

            let mut magic =
                migrations.migrate_class_magic(&cls.magic, &book.edition, legacy_policy);
            if !cls.features.is_empty() {
                let mut prog: Vec<FeatureLevel> = cls
                    .features
                    .iter()
                    .map(|f| FeatureLevel {
                        level: f.level,
                        name: f.name.clone(),
                        summary: f.summary.clone(),
                        coverage: FeatureCoverage {
                            data: f.data,
                            qualification: f.qualification,
                            execution: f.execution,
                            note: f.note.clone(),
                        },
                    })
                    .collect();
                prog.sort_by(|a, b| a.level.cmp(&b.level).then_with(|| a.name.cmp(&b.name)));
                magic.progression.extend(prog);
            }
            let mut anchor_by_level_name = BTreeMap::<(u32, String), String>::new();
            for f in &cls.features {
                if let Some(anc) = &f.anchor {
                    anchor_by_level_name.insert((f.level, f.name.clone()), anc.clone());
                }
            }
            for fl in &magic.progression {
                let anc = anchor_by_level_name.get(&(fl.level, fl.name.clone()));
                class
                    .level_abilities
                    .entry(fl.level)
                    .or_default()
                    .push(ClassGrant {
                        pool: Some(format!("{effective_name} Class Feature")),
                        feature: format!("{effective_name} ~ {}", fl.name),
                        mode: GrantMode::Automatic,
                        unless_replaced: anc.into_iter().cloned().collect(),
                        unless_category: anc.map(|_| "ACF".into()),
                        guards: Vec::new(),
                    });
            }

            let entity_id = EntityId::new(ruleset, &book.id, "class", &effective_id);
            let mut entity = CompiledEntity {
                id: entity_id,
                category: EntityCategory::Class,
                name: effective_name.clone(),
                type_tags: class.type_tags.clone(),
                effects: migrations.migrate_effects(&cls.effects, &book.edition, legacy_policy),
                requirements: migrations.migrate_predicates(
                    &cls.requirements,
                    &book.edition,
                    legacy_policy,
                ),
                legacy_tags: Vec::new(),
                unsupported_tags: Vec::new(),
                source: citation.clone(),
                ability_category: None,
                temporary_value: None,
                facts: BTreeMap::new(),
                traits: CreatureTraits {
                    spell_resistance: cls.spell_resistance.clone(),
                    ..Default::default()
                },
                metadata: Default::default(),
            };
            entity.facts.insert("NativeRuleId".into(), qualified);
            entity.facts.insert("SourceBookId".into(), book.id.clone());
            entity
                .facts
                .insert("SourceTier".into(), book.tier.short_badge().into());
            if let Some(zh) = &cls.zh_name {
                entity.facts.insert("ZhName".into(), zh.clone());
            }
            if !cls.pending.is_empty() {
                entity
                    .facts
                    .insert("NativeRulePending".into(), cls.pending.join("; "));
            }

            for pool in &cls.feat_pools {
                let pool_id = if is_superseded {
                    format!("{}_{}", pool.id, edition_badge.replace('.', ""))
                } else {
                    pool.id.clone()
                };
                let mut track_levels = pool.levels.clone();
                track_levels.sort_unstable();
                track_levels.dedup();
                class.bonus_feat_tracks.push(BonusFeatTrack {
                    id: pool_id.clone(),
                    name: pool.name.clone(),
                    levels: track_levels,
                    allowed_types: pool.allowed_types.clone(),
                    allowed_feats: pool.allowed_feats.clone(),
                });
                let variable = format!("NativePool_{pool_id}");
                let class_variable = formula_vocab::class_level_variable(&effective_id);
                let expression = pool
                    .levels
                    .iter()
                    .map(|level| format!("if({class_variable}>={level},1,0)"))
                    .collect::<Vec<_>>()
                    .join("+");
                let pool_category = if pool.id == "rogue_special_ability"
                    || pool
                        .allowed_types
                        .iter()
                        .any(|t| t == "RogueSpecialAbility")
                {
                    "rogue_special_ability"
                } else {
                    "FEAT"
                };
                pack.ability_categories.insert(
                    pool_id.clone(),
                    AbilityCategoryDefinition {
                        choice_restrictions: pool.choice_restrictions.clone(),
                        id: pool_id,
                        name: pool.name.clone(),
                        category: Some(pool_category.into()),
                        type_tags: pool.allowed_types.clone(),
                        ability_list: pool.allowed_feats.clone(),
                        pool: Some(variable.clone()),
                    },
                );
                entity.effects.push(Effect {
                    phase: EffectPhase::Class,
                    condition: None,
                    action: EffectAction::DefineVariable {
                        name: variable,
                        expression,
                    },
                    source: Provenance::new(&citation, format!("{effective_name} feat pool")),
                });
            }

            for track in &cls.bonus_feat_tracks {
                if track.id.trim().is_empty() {
                    return Err(format!(
                        "{}: bonus_feat_tracks entry on class `{}` has an empty id",
                        book.id, effective_id
                    ));
                }
                if track
                    .levels
                    .iter()
                    .any(|level| *level == 0 || *level > cls.max_level)
                {
                    return Err(format!(
                        "{}: bonus_feat_tracks `{}` on class `{}` has level outside 1..={}",
                        book.id, track.id, effective_id, cls.max_level
                    ));
                }
                let unique: BTreeSet<u32> = track.levels.iter().copied().collect();
                if unique.len() != track.levels.len() {
                    return Err(format!(
                        "{}: bonus_feat_tracks `{}` on class `{}` contains duplicate levels",
                        book.id, track.id, effective_id
                    ));
                }
                let track_id = if is_superseded {
                    format!("{}_{}", track.id, edition_badge.replace('.', ""))
                } else {
                    track.id.clone()
                };
                if class
                    .bonus_feat_tracks
                    .iter()
                    .any(|existing| existing.id.eq_ignore_ascii_case(&track_id))
                {
                    return Err(format!(
                        "{}: duplicate bonus_feat_tracks id `{}` on class `{}`",
                        book.id, track_id, effective_id
                    ));
                }
                class.bonus_feat_tracks.push(BonusFeatTrack {
                    id: track_id,
                    name: track.name.clone(),
                    levels: unique.into_iter().collect(),
                    allowed_types: track.allowed_types.clone(),
                    allowed_feats: track.allowed_feats.clone(),
                });
            }

            for grant in &magic.sudden_grants {
                let id = format!(
                    "{}_sudden_{}",
                    effective_id.to_lowercase().replace(' ', "_"),
                    grant.level
                );
                pack.ability_categories.insert(
                    id.clone(),
                    AbilityCategoryDefinition {
                        choice_restrictions: Default::default(),
                        id,
                        name: format!("{effective_name} {} replacement", grant.level),
                        category: Some("FEAT".into()),
                        type_tags: vec!["Metamagic".into()],
                        ability_list: Vec::new(),
                        pool: Some("0".into()),
                    },
                );
            }

            entity.metadata.class_magic = Some(magic);
            pack.progressions
                .insert(effective_id.clone(), ClassProgression::from_class(&class));
            pack.entity_books
                .insert(format!("class:{effective_id}"), book.id.clone());
            pack.entity_citations
                .insert(format!("class:{effective_id}"), citation);
            pack.classes.insert(effective_id, class);
            pack.entities.push(entity);
            entity_count += 1;
        }

        // 8. Declarative Class Variants / ACFs / Substitution Levels
        for var in &book.variants {
            let citation = format_citation(book, var.page);
            let mut vdef = VariantDefinition::new(&var.id, &var.name);
            vdef.applies_to = Some(var.target_class.clone());
            vdef.replaces = var.replaces.clone();
            vdef.grants = var
                .grants
                .iter()
                .map(|g| format!("{}|PRECLASS:1,{}={}", g.name, var.target_class, g.level))
                .collect();
            vdef.class_skills =
                migrations.migrate_skill_list(&var.add_class_skills, &book.edition, legacy_policy);
            vdef.effects = migrations.migrate_effects(&var.effects, &book.edition, legacy_policy);
            vdef.spellcaster_advance = var.spellcaster_advance;
            vdef.kind = Some(var.kind.clone());
            vdef.summary = var.summary.clone();
            vdef.override_hit_die = var.override_hit_die;
            vdef.override_attack = var.override_attack;
            vdef.override_skill_points = var.override_skill_points;
            pack.entity_books
                .insert(format!("variant:{}", var.id), book.id.clone());
            pack.entity_citations
                .insert(format!("variant:{}", var.id), citation);
            pack.variants.insert(var.id.clone(), vdef);
            entity_count += 1;
        }

        let serialized_book = toml::to_string(book).map_err(|e| e.to_string())?;
        fingerprint_parts.push(serialized_book);

        if let Some(existing) = summaries.iter_mut().find(|s| s.id == book.id) {
            if let Some(book_stage) = book.stage {
                if book_stage != existing.stage {
                    return Err(format!(
                        "book '{}': stage {:?} mismatches catalog stage {:?}",
                        book.id, book_stage, existing.stage
                    ));
                }
            }
            existing.authored_entities = entity_count;
            existing.active_in_profile = true;
            if existing.zh_title.is_none() {
                existing.zh_title = book.zh_title.clone();
            }
        } else {
            summaries.push(BookSummary {
                id: book.id.clone(),
                title: book.title.clone(),
                zh_title: book.zh_title.clone(),
                publisher: book.publisher.clone(),
                edition: book.edition.clone(),
                tier: book.tier,
                setting: book.setting.clone(),
                umbrella: false,
                bahamut_pcc: book.bahamut_pcc.clone(),
                lst_files: 0,
                stage: book.stage.unwrap_or(RewriteStage::InProgress),
                authored_entities: entity_count,
                active_in_profile: true,
            });
        }
    }

    // Second pass: resolve cross-book class bonus_feats after all books' feats are loaded.
    let pending_bonus_feats: Vec<_> = pack
        .entities
        .iter()
        .enumerate()
        .filter_map(|(index, entity)| {
            if entity.category != EntityCategory::Class {
                return None;
            }
            entity
                .metadata
                .class_magic
                .as_ref()
                .filter(|magic| !magic.bonus_feats.is_empty())
                .map(|magic| (index, entity.name.clone(), magic.bonus_feats.clone()))
        })
        .collect();
    for (index, class_name, grants) in pending_bonus_feats {
        for grant in grants {
            let Some(feat_id) = pack
                .entities
                .iter()
                .find(|e| {
                    e.name.eq_ignore_ascii_case(&grant.feat)
                        && matches!(e.category, EntityCategory::Feat | EntityCategory::Ability)
                })
                .map(|e| e.id.clone())
            else {
                continue;
            };
            let class_entity = &mut pack.entities[index];
            let source = class_entity.source.clone();
            class_entity.effects.push(Effect {
                phase: EffectPhase::Class,
                condition: Some(Predicate::ClassRequirement {
                    specs: vec![ClassSpec::Class {
                        class_id: class_name.clone(),
                        min_level: grant.level,
                    }],
                    min_count: 1,
                }),
                action: EffectAction::Grant {
                    entity: feat_id,
                    ignore_prerequisites: true,
                },
                source: Provenance::new(&source, "Automatic class bonus feat"),
            });
        }
    }

    // Second pass: apply [[spell_list_extensions]] after all books' spells are loaded.
    for (book_id, _citation, ext) in pending_spell_extensions {
        let target_key = if pack.spells.contains_key(&ext.spell) {
            Some(ext.spell.clone())
        } else {
            pack.spells
                .iter()
                .find(|(id, def)| {
                    id.eq_ignore_ascii_case(&ext.spell) || def.name.eq_ignore_ascii_case(&ext.spell)
                })
                .map(|(id, _)| id.clone())
        };
        let Some(key) = target_key else {
            // Gracefully skip missing target spells in partial profiles or standalone compiles.
            continue;
        };
        if let Some(spell) = pack.spells.get_mut(&key) {
            for (cls, &lvl) in &ext.class_levels {
                spell.class_levels.insert(cls.clone(), lvl);
            }
            for dom in &ext.domains {
                if !spell
                    .domains
                    .iter()
                    .any(|existing| existing.eq_ignore_ascii_case(dom))
                {
                    spell.domains.push(dom.clone());
                }
            }
            if let Some(min_lvl) = spell.class_levels.values().copied().min() {
                spell.level = min_lvl;
            }
            if let Some(summary) = summaries.iter_mut().find(|s| s.id == book_id) {
                summary.authored_entities += 1;
            }
        }
    }

    summaries.sort_by(|a, b| a.tier.cmp(&b.tier).then_with(|| a.title.cmp(&b.title)));
    pack.books = summaries;
    let refs: Vec<&str> = fingerprint_parts.iter().map(String::as_str).collect();
    pack.header.rules_fingerprint = stable_fingerprint(refs);
    Ok(())
}
