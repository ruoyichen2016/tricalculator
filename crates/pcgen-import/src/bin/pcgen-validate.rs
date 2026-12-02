//! Zero-recompile, ultra-low-memory validator for RAW TOML books, source catalogs,
//! and campaign profiles.
//!
//! Links ONLY `pcgen-core` + `pcgen-import` (avoiding `pcgen-engine`, `tokio`, and `axum`),
//! allowing iterative book authoring and integrity/trap validation in <100 ms and <50 MiB RSS
//! without invoking `rustc` or the linker on every book edit.

use pcgen_import::books::{
    discover_book_manifests, read_book_manifest_with_modules, validate_catalog_parity,
    SourceCatalogFile,
};
use pcgen_import::load_or_compile_rule_source;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

fn validate_single_target(path: &Path) -> Result<(), String> {
    if path.is_dir() {
        let book_toml = path.join("book.toml");
        if book_toml.is_file() {
            let (book, deps) = read_book_manifest_with_modules(&book_toml)?;
            let pack = load_or_compile_rule_source(&book_toml, None)?.pack;
            println!(
                "OK  book {:24} ({} files, {} classes, {} feats, {} spells, {} races, {} items)",
                book.id,
                deps.len(),
                pack.classes.len(),
                pack.abilities.len(),
                pack.spells.len(),
                pack.races.len(),
                pack.equipment.len()
            );
            return Ok(());
        }
    }
    let loaded = load_or_compile_rule_source(path, None)?;
    let p = &loaded.pack;
    println!(
        "OK  {:36} (books={}, classes={}, feats={}, spells={}, maneuvers={}, races={}, items={}, variants={})",
        path.display(),
        p.books.len(),
        p.classes.len(),
        p.abilities.len(),
        p.spells.len(),
        p.maneuvers.len(),
        p.races.len(),
        p.equipment.len(),
        p.variants.len()
    );
    Ok(())
}

fn validate_workspace_data(root: &Path) -> Result<(), String> {
    let catalog_path = root.join("data/catalog/bahamut_sources.toml");
    let catalog_raw = fs::read_to_string(&catalog_path)
        .map_err(|e| format!("{}: {e}", catalog_path.display()))?;
    let catalog: SourceCatalogFile =
        toml::from_str(&catalog_raw).map_err(|e| format!("{}: {e}", catalog_path.display()))?;

    let books_dir = root.join("data/books");
    let manifests = discover_book_manifests(&books_dir)?;
    let mut loaded_books = Vec::with_capacity(manifests.len());
    for manifest_path in &manifests {
        let (book, deps) = read_book_manifest_with_modules(manifest_path)?;
        println!(
            "OK  book {:24} [stage={:?}, tier={:?}, modules={}]",
            book.id,
            book.stage,
            book.tier,
            deps.len().saturating_sub(1)
        );
        loaded_books.push((manifest_path.clone(), book));
    }

    validate_catalog_parity(&catalog.books, &loaded_books)?;
    println!(
        "OK  catalog parity verified ({} catalog entries, {} authored book directories)",
        catalog.books.len(),
        loaded_books.len()
    );

    let profiles_dir = root.join("data/profiles");
    if profiles_dir.is_dir() {
        let mut profiles: Vec<PathBuf> = fs::read_dir(&profiles_dir)
            .map_err(|e| format!("{}: {e}", profiles_dir.display()))?
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| {
                p.extension()
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("toml"))
            })
            .collect();
        profiles.sort();
        for prof in profiles {
            validate_single_target(&prof)?;
        }
    }
    Ok(())
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    let res = if args.is_empty() {
        validate_workspace_data(Path::new("."))
    } else {
        args.iter()
            .try_for_each(|arg| validate_single_target(Path::new(arg)))
    };

    match res {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("VALIDATION FAILED: {err}");
            ExitCode::FAILURE
        }
    }
}
