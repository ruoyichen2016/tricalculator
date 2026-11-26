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

use crate::native::{
    power_name, CastingAdvance, ClassFeatPool, FeatChoice, NativeCasting,
};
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
    pub maneuvers: Vec<TomlManeuver>,
    #[serde(default)]
    pub classes: Vec<TomlClass>,
    #[serde(default)]
    pub variants: Vec<TomlVariantPatch>,
    #[serde(default)]
    pub domains: Vec<TomlDomain>,
    #[serde(default)]
    pub deities: Vec<TomlDeity>,
    #[serde(default)]
    pub equipment: Vec<TomlEquipment>,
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
    pub maneuvers: Vec<TomlManeuver>,
    #[serde(default)]
    pub classes: Vec<TomlClass>,
    #[serde(default)]
    pub variants: Vec<TomlVariantPatch>,
    #[serde(default)]
    pub domains: Vec<TomlDomain>,
    #[serde(default)]
    pub deities: Vec<TomlDeity>,
    #[serde(default)]
    pub equipment: Vec<TomlEquipment>,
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
    #[serde(default = "default_true")]
    pub playable: bool,
    #[serde(default)]
    pub level_adjustment: i32,
    #[serde(default)]
    pub effects: Vec<Effect>,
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
fn default_true() -> bool {
    true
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
    pub slot: pcgen_core::equipment::EquipSlot,
    #[serde(default)]
    pub proficiency: Option<String>,
    #[serde(default)]
    pub page: Option<u32>,
}

fn resolve_rel(anchor_file: &Path, rel: &str) -> PathBuf {
    anchor_file
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .join(rel)
}

fn read_book_manifest_with_modules(book_toml: &Path) -> Result<(BookManifestFile, Vec<PathBuf>), String> {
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
        book.maneuvers.extend(module.maneuvers);
        book.classes.extend(module.classes);
        book.variants.extend(module.variants);
        book.domains.extend(module.domains);
        book.deities.extend(module.deities);
        book.equipment.extend(module.equipment);
    }
    Ok((book, deps))
}

fn discover_book_manifests(books_dir: &Path) -> Result<Vec<PathBuf>, String> {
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

fn book_is_selected(profile: &CampaignProfileFile, id: &str, tier: SourceTier, umbrella: bool) -> bool {
    if umbrella {
        return false;
    }
    if profile.exclude_books.iter().any(|b| b.eq_ignore_ascii_case(id)) {
        return false;
    }
    if profile.include_books.iter().any(|b| b.eq_ignore_ascii_case(id)) {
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
    let text = fs::read_to_string(entry_toml).map_err(|e| format!("{}: {e}", entry_toml.display()))?;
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
                let p = resolve_rel(entry_toml, cat_rel);
                if p.exists() {
                    paths.insert(p);
                }
            }
            if let Some(conv_rel) = &profile.conversion {
                let p = resolve_rel(entry_toml, conv_rel);
                if p.exists() {
                    paths.insert(p);
                }
            }
            if let Some(base_rel) = &profile.base_campaign {
                let base_path = resolve_rel(entry_toml, base_rel);
                if base_path.extension().is_some_and(|e| e.eq_ignore_ascii_case("json")) {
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
                }
            }
            let books_dir = resolve_rel(entry_toml, &profile.books_dir);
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
        if base.extension().is_some_and(|e| e.eq_ignore_ascii_case("json")) {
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
    let text = fs::read_to_string(entry_toml).map_err(|e| format!("{}: {e}", entry_toml.display()))?;
    let probe: FormatProbe =
        toml::from_str(&text).map_err(|e| format!("{}: {e}", entry_toml.display()))?;

    match probe.format.as_str() {
        "gladius.book" => {
            let (book, _) = read_book_manifest_with_modules(entry_toml)?;
            let mut pack = empty_d20_pack(&book.title, LegacyPolicy::SupersedeToVariant, vec![book.tier]);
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
                let parsed: SourceCatalogFile = toml::from_str(&cat_raw)
                    .map_err(|e| format!("{}: {e}", cat_path.display()))?;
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
            let mut active_books = Vec::new();
            for book_toml in discover_book_manifests(&books_dir)? {
                let (book, _) = read_book_manifest_with_modules(&book_toml)?;
                if book_is_selected(&profile, &book.id, book.tier, false) {
                    active_books.push(book);
                }
            }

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
        pack.stats.entry(abbr.into()).or_insert_with(|| StatDefinition {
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
        pack.sizes.entry(abbr.into()).or_insert_with(|| SizeDefinition {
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

fn migrate_skill_list(
    skills: &[String],
    book_edition: &str,
    legacy_policy: LegacyPolicy,
    skill_map: &BTreeMap<String, Option<String>>,
) -> Vec<String> {
    if legacy_policy == LegacyPolicy::LegacyPrimary || !book_edition.starts_with("3.0") {
        return skills.to_vec();
    }
    let mut out = Vec::new();
    let mut seen = BTreeSet::new();
    for raw in skills {
        let mapped = match skill_map.get(&raw.to_ascii_lowercase()) {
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

    let mut skill_map: BTreeMap<String, Option<String>> = BTreeMap::new();
    for rule in &conv.skill_migrations {
        let target = if rule.canonical_name.trim().is_empty() {
            None
        } else {
            Some(rule.canonical_name.clone())
        };
        skill_map.insert(rule.legacy_name.to_ascii_lowercase(), target);
    }

    // Pre-collect all explicitly declared supersession targets (`<book>:<kind>:<id>`)
    let mut superseded_targets = BTreeMap::<String, String>::new();
    if legacy_policy != LegacyPolicy::LegacyPrimary {
        for book in &books {
            for s in &book.skills {
                for old in &s.supersedes {
                    superseded_targets.insert(old.to_ascii_lowercase(), format!("{}:skill:{}", book.id, s.id));
                }
            }
            for r in &book.races {
                for old in &r.supersedes {
                    superseded_targets.insert(old.to_ascii_lowercase(), format!("{}:race:{}", book.id, r.id));
                }
            }
            for f in &book.feats {
                for old in &f.supersedes {
                    superseded_targets.insert(old.to_ascii_lowercase(), format!("{}:feat:{}", book.id, f.id));
                }
            }
            for sp in &book.spells {
                for old in &sp.supersedes {
                    superseded_targets.insert(old.to_ascii_lowercase(), format!("{}:spell:{}", book.id, sp.id));
                }
            }
            for c in &book.classes {
                for old in &c.supersedes {
                    superseded_targets.insert(old.to_ascii_lowercase(), format!("{}:class:{}", book.id, c.id));
                }
            }
        }
    }

    let mut fingerprint_parts = vec![pack.header.rules_fingerprint.clone()];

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
                    && skill_map.contains_key(&skill.id.to_ascii_lowercase()));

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
            let qualified = format!("{}:race:{}", book.id, race.id);
            let citation = format_citation(book, race.page);
            let is_superseded = superseded_targets.contains_key(&qualified.to_ascii_lowercase())
                || pack.races.contains_key(&race.id);
            let effective_id = if is_superseded {
                if legacy_policy == LegacyPolicy::StrictCanonical {
                    continue;
                }
                let canonical_id = superseded_targets
                    .get(&qualified.to_ascii_lowercase())
                    .cloned()
                    .unwrap_or_else(|| format!("canonical:race:{}", race.id));
                pack.edition_variants.push(EditionVariantRecord {
                    variant_id: qualified.clone(),
                    canonical_id,
                    kind: "race".into(),
                    name: format!("{} ({edition_badge})", race.name),
                    edition_label: edition_badge.into(),
                    book_id: book.id.clone(),
                    citation: citation.clone(),
                    summary: format!("Size {} · Speed {} ft. · LA +{}", race.size, race.speed_feet, race.level_adjustment),
                });
                format!("{} ({edition_badge})", race.id)
            } else {
                race.id.clone()
            };

            let mut def = RaceDefinition::new(&effective_id, &effective_id);
            def.size = race.size.clone();
            def.speed_feet = race.speed_feet;
            def.level_adjustment = race.level_adjustment;
            def.ability_adjustments = race.ability_adjustments.clone();
            def.favored_class = race.favored_class.clone();
            def.extra_skill_points_per_level = race.extra_skill_points_per_level;
            def.skill_multiplier = race.skill_multiplier;
            def.traits.race_type = Some(race.creature_type.clone());
            def.traits.subtypes = race.subtypes.clone();
            def.traits.vision = race.vision.clone();
            def.type_tags = if race.playable {
                vec!["PC".into(), race.creature_type.clone()]
            } else {
                vec!["NonPlayable".into(), "Monster".into(), race.creature_type.clone()]
            };

            let mut entity = CompiledEntity {
                id: EntityId::new(ruleset, &book.id, "race", &effective_id),
                category: EntityCategory::Race,
                name: effective_id.clone(),
                type_tags: def.type_tags.clone(),
                effects: race.effects.clone(),
                requirements: Vec::new(),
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
                entity.facts.insert("BonusFirstLevelFeat".into(), "1".into());
            }
            pack.entity_books
                .insert(format!("race:{effective_id}"), book.id.clone());
            pack.entity_citations
                .insert(format!("race:{effective_id}"), citation);
            pack.races.insert(effective_id, def);
            pack.entities.push(entity);
            entity_count += 1;
        }

        // 3. Domains & Deities & Equipment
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
            let citation = format_citation(book, item.page);
            let mut def = EquipmentDefinition::new(&item.id, &item.name);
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
            def.slot = item.slot;
            def.proficiency = item.proficiency.clone();
            pack.entity_books
                .insert(format!("equipment:{}", item.id), book.id.clone());
            pack.entity_citations
                .insert(format!("equipment:{}", item.id), citation);
            pack.equipment.insert(item.id.clone(), def);
            entity_count += 1;
        }

        // 4. Spells & Powers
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
            def.is_psionic = spell.is_psionic;
            def.profile = spell.profile.clone();
            pack.entity_books
                .insert(format!("spell:{effective_id}"), book.id.clone());
            pack.entity_citations
                .insert(format!("spell:{effective_id}"), citation);
            pack.spells.insert(effective_id, def);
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

            let category = if feat.feat_types.iter().any(|t| t == "Flaw") {
                "Flaw"
            } else {
                "FEAT"
            };
            let entity_id = EntityId::new(ruleset, &book.id, "feat", &effective_id);
            let mut entity = CompiledEntity {
                id: entity_id.clone(),
                category: EntityCategory::Feat,
                name: effective_name.clone(),
                type_tags: feat.feat_types.clone(),
                effects: feat.effects.clone(),
                requirements: feat.requirements.clone(),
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
            if !feat.summary.is_empty() {
                entity.facts.insert("Summary".into(), feat.summary.clone());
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
                    choose: feat.choice.as_ref().map(|choice| {
                        format!("ABILITY|{}|TYPE={}", choice.category, choice.types.join(","))
                    }),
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
                pack.edition_variants.push(EditionVariantRecord {
                    variant_id: qualified.clone(),
                    canonical_id,
                    kind: "class".into(),
                    name: var_name.clone(),
                    edition_label: edition_badge.into(),
                    book_id: book.id.clone(),
                    citation: citation.clone(),
                    summary: if cls.description.is_empty() {
                        format!("d{} HD · {} skill pts/lvl · {:?} BAB", cls.hit_die, cls.skill_points, cls.attack)
                    } else {
                        cls.description.clone()
                    },
                });
                // Also register as an inspectable VariantDefinition linked to the canonical class!
                let mut vdef = VariantDefinition::new(
                    format!("{}:edition_variant:{}", book.id, cls.id.to_ascii_lowercase().replace(' ', "_")),
                    format!("{} ({edition_badge} Printing)", cls.name),
                );
                vdef.applies_to = Some(canonical_short.clone());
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
                migrate_skill_list(&cls.class_skills, &book.edition, legacy_policy, &skill_skills_lookup(&skill_map));

            let mut class = ClassDefinition::new(&effective_id, &effective_name);
            class.description = cls.description.clone();
            class.hit_die = format!("d{}", cls.hit_die);
            class.max_level = cls.max_level;
            class.is_prestige = cls.kind.is_prestige();
            class.is_psionic = cls.psionic;
            class.serves_as = serves_as_canonical;
            class.attack_progression = cls.attack;
            class.fortitude = cls.fortitude;
            class.reflex = cls.reflex;
            class.will = cls.will;
            class.skill_points_per_level = cls.skill_points;
            class.class_skills = migrated_skills;
            class.type_tags = cls.kind.type_tags();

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

            let mut magic = cls.magic.clone();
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
                effects: cls.effects.clone(),
                requirements: cls.requirements.clone(),
                legacy_tags: Vec::new(),
                unsupported_tags: Vec::new(),
                source: citation.clone(),
                ability_category: None,
                temporary_value: None,
                facts: BTreeMap::new(),
                traits: Default::default(),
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
                let variable = format!("NativePool_{pool_id}");
                let class_variable = formula_vocab::class_level_variable(&effective_id);
                let expression = pool
                    .levels
                    .iter()
                    .map(|level| format!("if({class_variable}>={level},1,0)"))
                    .collect::<Vec<_>>()
                    .join("+");
                pack.ability_categories.insert(
                    pool_id.clone(),
                    AbilityCategoryDefinition {
                        choice_restrictions: pool.choice_restrictions.clone(),
                        id: pool_id,
                        name: pool.name.clone(),
                        category: Some("FEAT".into()),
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

            for grant in &magic.bonus_feats {
                if let Some(feat_entity) = pack.entities.iter().find(|e| {
                    e.name.eq_ignore_ascii_case(&grant.feat)
                        && matches!(e.category, EntityCategory::Feat | EntityCategory::Ability)
                }) {
                    let feat_id = feat_entity.id.clone();
                    entity.effects.push(Effect {
                        phase: EffectPhase::Class,
                        condition: Some(Predicate::ClassRequirement {
                            specs: vec![ClassSpec::Class {
                                class_id: effective_id.clone(),
                                min_level: grant.level,
                            }],
                            min_count: 1,
                        }),
                        action: EffectAction::Grant {
                            entity: feat_id,
                            ignore_prerequisites: true,
                        },
                        source: Provenance::new(&citation, "Automatic class bonus feat"),
                    });
                }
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
            vdef.class_skills = migrate_skill_list(
                &var.add_class_skills,
                &book.edition,
                legacy_policy,
                &skill_skills_lookup(&skill_map),
            );
            vdef.effects = var.effects.clone();
            vdef.spellcaster_advance = var.spellcaster_advance;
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
            existing.stage = RewriteStage::Rewritten;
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
                stage: RewriteStage::Rewritten,
                authored_entities: entity_count,
                active_in_profile: true,
            });
        }
    }

    summaries.sort_by(|a, b| a.tier.cmp(&b.tier).then_with(|| a.title.cmp(&b.title)));
    pack.books = summaries;
    let refs: Vec<&str> = fingerprint_parts.iter().map(String::as_str).collect();
    pack.header.rules_fingerprint = stable_fingerprint(refs);
    Ok(())
}

fn skill_skills_lookup(map: &BTreeMap<String, Option<String>>) -> BTreeMap<String, Option<String>> {
    map.clone()
}
