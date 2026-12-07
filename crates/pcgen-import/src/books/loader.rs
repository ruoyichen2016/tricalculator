//! Book manifest, module, campaign profile, and dependency path loading.

use super::compile::{compile_books_into_pack, empty_d20_pack, seed_standard_d20_frame};
use super::manifest_schema::{
    BookManifestFile, BookModuleFile, CampaignProfileFile, CatalogBookEntry, ConversionTableFile,
    FormatProbe, SourceCatalogFile,
};
use super::validate::{validate_book_integrity_typed, validate_catalog_parity_typed};
use crate::error::ImportError;
use pcgen_core::{stable_fingerprint, BookSummary, CompiledRulePack, LegacyPolicy, SourceTier};
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

fn resolve_rel(anchor_file: &Path, rel: &str) -> PathBuf {
    anchor_file
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .join(rel)
}

fn merge_module_into_book(book: &mut BookManifestFile, module: BookModuleFile) {
    book.skills.extend(module.skills);
    book.races.extend(module.races);
    book.true_dragons.extend(module.true_dragons);
    book.tiered_species.extend(module.tiered_species);
    book.parametric_species.extend(module.parametric_species);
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

pub(super) fn read_book_manifest_with_modules_typed(
    book_toml: &Path,
) -> Result<(BookManifestFile, Vec<PathBuf>), ImportError> {
    let raw = fs::read_to_string(book_toml).map_err(|e| ImportError::io(book_toml, e))?;
    let mut book: BookManifestFile =
        toml::from_str(&raw).map_err(|e| ImportError::toml(book_toml, e))?;
    if book.format != "gladius.book" {
        return Err(ImportError::unsupported_format(
            book_toml,
            format!("expected format = \"gladius.book\", found {}", book.format),
        ));
    }
    let mut deps = vec![book_toml.to_path_buf()];
    for inc in book.includes.clone() {
        let mod_path = resolve_rel(book_toml, &inc);
        let mod_raw = fs::read_to_string(&mod_path).map_err(|e| ImportError::io(&mod_path, e))?;
        let module: BookModuleFile =
            toml::from_str(&mod_raw).map_err(|e| ImportError::toml(&mod_path, e))?;
        if module.format != "gladius.module" {
            return Err(ImportError::unsupported_format(
                &mod_path,
                format!(
                    "expected format = \"gladius.module\", found {}",
                    module.format
                ),
            ));
        }
        deps.push(mod_path);
        merge_module_into_book(&mut book, module);
    }
    validate_book_integrity_typed(&book, &deps)?;
    Ok((book, deps))
}

pub fn read_book_manifest_with_modules(
    book_toml: &Path,
) -> Result<(BookManifestFile, Vec<PathBuf>), ImportError> {
    read_book_manifest_with_modules_typed(book_toml)
}

pub(super) fn discover_book_manifests_typed(books_dir: &Path) -> Result<Vec<PathBuf>, ImportError> {
    if !books_dir.exists() {
        return Ok(Vec::new());
    }
    let mut out = Vec::new();
    let entries = fs::read_dir(books_dir).map_err(|e| ImportError::io(books_dir, e))?;
    for entry in entries {
        let entry = entry.map_err(|e| ImportError::io(books_dir, e))?;
        let candidate = entry.path().join("book.toml");
        if candidate.is_file() {
            out.push(candidate);
        }
    }
    out.sort();
    Ok(out)
}

pub fn discover_book_manifests(books_dir: &Path) -> Result<Vec<PathBuf>, ImportError> {
    discover_book_manifests_typed(books_dir)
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
        if profile.include_books.is_empty() {
            tier.is_official_focus()
        } else {
            false
        }
    } else {
        profile.include_tiers.contains(&tier)
    }
}

fn collect_profile_paths(
    entry_toml: &Path,
    profile: &CampaignProfileFile,
    paths: &mut BTreeSet<PathBuf>,
) -> Result<(), ImportError> {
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
            for p in crate::native::database_paths_typed(&base_path)? {
                paths.insert(p);
            }
        } else if base_path.exists() {
            let graph = crate::PccGraph::load(&base_path)?;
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
    for book_toml in discover_book_manifests_typed(&books_dir)? {
        let (_, deps) = read_book_manifest_with_modules_typed(&book_toml)?;
        paths.extend(deps);
    }
    Ok(())
}

pub(crate) fn collect_toml_paths_typed(entry_toml: &Path) -> Result<Vec<PathBuf>, ImportError> {
    let text = fs::read_to_string(entry_toml).map_err(|e| ImportError::io(entry_toml, e))?;
    let probe: FormatProbe = toml::from_str(&text).map_err(|e| ImportError::toml(entry_toml, e))?;

    let mut paths = BTreeSet::new();
    paths.insert(entry_toml.to_path_buf());

    match probe.format.as_str() {
        "gladius.book" => {
            let (_, deps) = read_book_manifest_with_modules_typed(entry_toml)?;
            paths.extend(deps);
        }
        "gladius.profile" => {
            let profile: CampaignProfileFile =
                toml::from_str(&text).map_err(|e| ImportError::toml(entry_toml, e))?;
            collect_profile_paths(entry_toml, &profile, &mut paths)?;
        }
        other => {
            return Err(ImportError::unsupported_format(
                entry_toml,
                format!(
                    "unsupported TOML rule format '{other}' (expected 'gladius.profile' or 'gladius.book')"
                ),
            ));
        }
    }

    Ok(paths.into_iter().collect())
}

/// Collects every transitive file participating in a `.toml` profile or book manifest
/// so `.gladpack` snapshots invalidate accurately whenever any book or module changes.
pub fn collect_toml_paths(entry_toml: &Path) -> Result<Vec<PathBuf>, ImportError> {
    collect_toml_paths_typed(entry_toml)
}

fn load_conversion_table(
    entry_toml: &Path,
    conv_rel: Option<&str>,
) -> Result<ConversionTableFile, ImportError> {
    let Some(conv_rel) = conv_rel else {
        return Ok(ConversionTableFile::default());
    };
    let conv_path = resolve_rel(entry_toml, conv_rel);
    let conv_raw = fs::read_to_string(&conv_path).map_err(|e| ImportError::io(&conv_path, e))?;
    let parsed: ConversionTableFile =
        toml::from_str(&conv_raw).map_err(|e| ImportError::toml(&conv_path, e))?;
    if parsed.format != "gladius.conversion" {
        return Err(ImportError::unsupported_format(
            &conv_path,
            "expected format = \"gladius.conversion\"",
        ));
    }
    Ok(parsed)
}

fn load_source_catalog(
    entry_toml: &Path,
    cat_rel: Option<&str>,
) -> Result<Vec<CatalogBookEntry>, ImportError> {
    let Some(cat_rel) = cat_rel else {
        return Ok(Vec::new());
    };
    let cat_path = resolve_rel(entry_toml, cat_rel);
    let cat_raw = fs::read_to_string(&cat_path).map_err(|e| ImportError::io(&cat_path, e))?;
    let parsed: SourceCatalogFile =
        toml::from_str(&cat_raw).map_err(|e| ImportError::toml(&cat_path, e))?;
    if parsed.format != "gladius.catalog" {
        return Err(ImportError::unsupported_format(
            &cat_path,
            "expected format = \"gladius.catalog\"",
        ));
    }
    Ok(parsed.books)
}

fn compile_single_book_source(
    entry_toml: &Path,
    text: &str,
) -> Result<CompiledRulePack, ImportError> {
    let (book, _) = read_book_manifest_with_modules_typed(entry_toml)?;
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
        stable_fingerprint([pack.header.rules_fingerprint.as_str(), text]);
    Ok(pack)
}

fn compile_campaign_profile_source(
    entry_toml: &Path,
    text: &str,
    mut load_base: impl FnMut(&Path) -> Result<CompiledRulePack, ImportError>,
) -> Result<CompiledRulePack, ImportError> {
    let profile: CampaignProfileFile =
        toml::from_str(text).map_err(|e| ImportError::toml(entry_toml, e))?;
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

    let conv = load_conversion_table(entry_toml, profile.conversion.as_deref())?;
    let catalog_entries = load_source_catalog(entry_toml, profile.catalog.as_deref())?;

    let books_dir = resolve_rel(entry_toml, &profile.books_dir);
    let mut discovered = Vec::new();
    for book_toml in discover_book_manifests_typed(&books_dir)? {
        let (book, _) = read_book_manifest_with_modules_typed(&book_toml)?;
        discovered.push((book_toml, book));
    }
    if !catalog_entries.is_empty() {
        validate_catalog_parity_typed(&catalog_entries, &discovered)?;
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
    if let Some(dir) = &profile.lenses_dir {
        let loaded = super::presets::load_core_lenses_dir(&resolve_rel(entry_toml, dir))?;
        for (lens_id, preset) in loaded {
            pack.skill_cuts.insert(preset.cut.id.clone(), preset.cut);
            pack.rule_lenses.insert(lens_id, preset.lens);
        }
    }
    if let Some(lens_id) = &profile.default_lens {
        pack.default_lens_id = Some(pcgen_core::coords::LensId::new(lens_id.clone()));
    }

    pack.header.sources.push(entry_toml.display().to_string());
    Ok(pack)
}

pub(crate) fn compile_toml_source_typed(path: &Path) -> Result<CompiledRulePack, ImportError> {
    compile_toml_source_with_loader(path, |base| {
        if base
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("json"))
        {
            crate::native::compile_database_typed(base)
        } else {
            crate::compile_pcc(base).map(|(pack, _)| pack)
        }
    })
}

/// Compiles a `.toml` campaign profile or single book manifest into a [`CompiledRulePack`].
pub fn compile_toml_source(path: &Path) -> Result<CompiledRulePack, ImportError> {
    compile_toml_source_typed(path)
}

pub(crate) fn compile_toml_source_with_loader(
    entry_toml: &Path,
    load_base: impl FnMut(&Path) -> Result<CompiledRulePack, ImportError>,
) -> Result<CompiledRulePack, ImportError> {
    let text = fs::read_to_string(entry_toml).map_err(|e| ImportError::io(entry_toml, e))?;
    let probe: FormatProbe = toml::from_str(&text).map_err(|e| ImportError::toml(entry_toml, e))?;

    match probe.format.as_str() {
        "gladius.book" => compile_single_book_source(entry_toml, &text),
        "gladius.profile" => compile_campaign_profile_source(entry_toml, &text, load_base),
        other => Err(ImportError::unsupported_format(
            entry_toml,
            format!("unsupported TOML format '{other}'"),
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn minimal_profile(
        include_tiers: Vec<SourceTier>,
        include_books: Vec<&str>,
    ) -> CampaignProfileFile {
        CampaignProfileFile {
            format: "gladius.profile".to_string(),
            id: "test_selection".to_string(),
            title: "Test Selection".to_string(),
            description: String::new(),
            ruleset: "pf1".to_string(),
            legacy_policy: LegacyPolicy::StrictCanonical,
            include_tiers,
            include_books: include_books.into_iter().map(String::from).collect(),
            exclude_books: Vec::new(),
            catalog: None,
            conversion: None,
            books_dir: "../books".to_string(),
            base_campaign: None,
            default_lens: None,
            lenses_dir: None,
        }
    }

    #[test]
    fn book_is_selected_honors_explicit_book_only_profiles_and_official_fallback() {
        // Explicit include_books with empty include_tiers selects ONLY listed books!
        let pf1_only = minimal_profile(Vec::new(), vec!["pf1_crb"]);
        assert!(book_is_selected(
            &pf1_only,
            "pf1_crb",
            SourceTier::ThirdParty,
            false
        ));
        assert!(!book_is_selected(
            &pf1_only,
            "phb",
            SourceTier::WotcCore,
            false
        ));
        assert!(!book_is_selected(
            &pf1_only,
            "dmg",
            SourceTier::WotcCore,
            false
        ));

        // Empty include_tiers AND empty include_books retains official-focus fallback!
        let default_official = minimal_profile(Vec::new(), Vec::new());
        assert!(book_is_selected(
            &default_official,
            "phb",
            SourceTier::WotcCore,
            false
        ));
        assert!(!book_is_selected(
            &default_official,
            "pf1_crb",
            SourceTier::ThirdParty,
            false
        ));

        // Hybrid profile with both include_tiers and include_books selects union minus excludes!
        let mut hybrid = minimal_profile(vec![SourceTier::WotcCore], vec!["pf1_crb"]);
        hybrid.exclude_books.push("mm".to_string());
        assert!(book_is_selected(
            &hybrid,
            "phb",
            SourceTier::WotcCore,
            false
        ));
        assert!(book_is_selected(
            &hybrid,
            "pf1_crb",
            SourceTier::ThirdParty,
            false
        ));
        assert!(!book_is_selected(
            &hybrid,
            "mm",
            SourceTier::WotcCore,
            false
        ));
        assert!(!book_is_selected(
            &hybrid,
            "umbrella_book",
            SourceTier::WotcCore,
            true
        ));
    }
}
