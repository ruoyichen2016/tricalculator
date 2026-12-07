//! Top-level TOML manifest, campaign profile, catalog, and edition-conversion schemas.

use super::entity_schema::{
    TomlClass, TomlCompanionMod, TomlDeity, TomlDomain, TomlEquipMod, TomlEquipment, TomlFeat,
    TomlInvocation, TomlManeuver, TomlMystery, TomlParametricSpecies, TomlPower, TomlRace,
    TomlSkill, TomlSoulmeld, TomlSpell, TomlSpellListExtension, TomlTemplate, TomlTieredSpecies,
    TomlTrueDragonSpecies, TomlUtterance, TomlVariantPatch, TomlVestige,
};
use pcgen_core::{LegacyPolicy, RewriteStage, SourceTier};
use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize)]
pub(super) struct FormatProbe {
    pub(super) format: String,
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
    /// Optional default core tabletop [`pcgen_core::coords::LensId`] for this campaign profile.
    #[serde(default)]
    pub default_lens: Option<String>,
    /// Optional relative directory containing core tabletop lens presets (`data/lenses`).
    #[serde(default)]
    pub lenses_dir: Option<String>,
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
    /// Optional explicit sourcebook lift dialect (`"dnd30"`, `"dnd35"`, `"pf1"`).
    /// When omitted, inferred deterministically from `edition`.
    #[serde(default)]
    pub dialect: Option<String>,
    #[serde(default)]
    pub includes: Vec<String>,
    #[serde(default)]
    pub skills: Vec<TomlSkill>,
    #[serde(default)]
    pub races: Vec<TomlRace>,
    #[serde(default)]
    pub true_dragons: Vec<TomlTrueDragonSpecies>,
    #[serde(default)]
    pub tiered_species: Vec<TomlTieredSpecies>,
    #[serde(default)]
    pub parametric_species: Vec<TomlParametricSpecies>,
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
    pub true_dragons: Vec<TomlTrueDragonSpecies>,
    #[serde(default)]
    pub tiered_species: Vec<TomlTieredSpecies>,
    #[serde(default)]
    pub parametric_species: Vec<TomlParametricSpecies>,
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
