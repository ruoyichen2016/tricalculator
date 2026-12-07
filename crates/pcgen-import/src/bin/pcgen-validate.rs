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
use pcgen_import::{
    load_or_compile_rule_source, precompile_portable_snapshot, sibling_portable_snapshot_path,
    ImportError,
};
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const USAGE: &str = "\
pcgen-validate — validate RAW TOML books/profiles and precompile portable .gladpack snapshots

Usage:
  pcgen-validate                                   Validate workspace catalog, books, and profiles
  pcgen-validate <TARGET>...                       Validate specific book dir(s), .toml, .pcc, or .rules.json
  pcgen-validate --precompile <ENTRY> [--out <OUT>]
                                                   Precompile a portable .gladpack snapshot
                                                   (defaults --out to sibling <stem>.gladpack)
  pcgen-validate --precompile-all [--out-dir <DIR>]
                                                   Precompile all data/profiles/*.toml into sibling
                                                   .gladpack files (or into <DIR>)
  pcgen-validate --precompile-dir <DIR>            Precompile all *.toml profiles in <DIR> (or
                                                   <DIR>/data/profiles) into sibling .gladpack files
  pcgen-validate -h | --help                       Print this message
";

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
enum ArgError {
    #[error("{0}")]
    Invalid(String),
}

#[derive(Debug, thiserror::Error)]
enum ValidateError {
    #[error("{path}: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("{path}: {source}")]
    Toml {
        path: PathBuf,
        #[source]
        source: toml::de::Error,
    },
    #[error("{0}")]
    Import(#[from] ImportError),
    #[error("{0}")]
    InvalidTarget(String),
}

#[derive(Debug, PartialEq, Eq)]
enum CliAction {
    Help,
    ValidateWorkspace(PathBuf),
    ValidateTargets(Vec<PathBuf>),
    PrecompileOne {
        entry: PathBuf,
        out: Option<PathBuf>,
    },
    PrecompileAll {
        out_dir: Option<PathBuf>,
    },
    PrecompileDir(PathBuf),
}

fn parse_args<I>(args: I) -> Result<CliAction, ArgError>
where
    I: IntoIterator<Item = String>,
{
    let raw: Vec<String> = args.into_iter().collect();
    if raw.is_empty() {
        return Ok(CliAction::ValidateWorkspace(PathBuf::from(".")));
    }

    let mut targets = Vec::new();
    let mut precompile_entry: Option<PathBuf> = None;
    let mut out_path: Option<PathBuf> = None;
    let mut precompile_all = false;
    let mut precompile_dir: Option<PathBuf> = None;
    let mut out_dir: Option<PathBuf> = None;

    let mut iter = raw.into_iter();
    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "-h" | "--help" => return Ok(CliAction::Help),
            "--precompile" => {
                let value = iter.next().ok_or_else(|| {
                    ArgError::Invalid("--precompile requires a target path".to_string())
                })?;
                if precompile_entry.is_some() {
                    return Err(ArgError::Invalid(
                        "--precompile may only be specified once".to_string(),
                    ));
                }
                precompile_entry = Some(PathBuf::from(value));
            }
            "--out" => {
                let value = iter.next().ok_or_else(|| {
                    ArgError::Invalid("--out requires an output .gladpack path".to_string())
                })?;
                if out_path.is_some() {
                    return Err(ArgError::Invalid(
                        "--out may only be specified once".to_string(),
                    ));
                }
                out_path = Some(PathBuf::from(value));
            }
            "--precompile-all" => {
                precompile_all = true;
            }
            "--precompile-dir" => {
                let value = iter.next().ok_or_else(|| {
                    ArgError::Invalid("--precompile-dir requires a directory path".to_string())
                })?;
                if precompile_dir.is_some() {
                    return Err(ArgError::Invalid(
                        "--precompile-dir may only be specified once".to_string(),
                    ));
                }
                precompile_dir = Some(PathBuf::from(value));
            }
            "--out-dir" => {
                let value = iter.next().ok_or_else(|| {
                    ArgError::Invalid("--out-dir requires a directory path".to_string())
                })?;
                if out_dir.is_some() {
                    return Err(ArgError::Invalid(
                        "--out-dir may only be specified once".to_string(),
                    ));
                }
                out_dir = Some(PathBuf::from(value));
            }
            other if other.starts_with('-') => {
                return Err(ArgError::Invalid(format!("unknown option: {other}")));
            }
            other => targets.push(PathBuf::from(other)),
        }
    }

    let mode_count = usize::from(precompile_entry.is_some())
        + usize::from(precompile_all)
        + usize::from(precompile_dir.is_some());
    if mode_count > 1 {
        return Err(ArgError::Invalid(
            "--precompile, --precompile-all, and --precompile-dir are mutually exclusive"
                .to_string(),
        ));
    }

    if let Some(entry) = precompile_entry {
        if !targets.is_empty() || out_dir.is_some() {
            return Err(ArgError::Invalid(
                "--precompile only accepts an optional --out <path.gladpack> (no extra positional arguments or --out-dir)"
                    .to_string(),
            ));
        }
        return Ok(CliAction::PrecompileOne {
            entry,
            out: out_path,
        });
    }

    if precompile_all {
        if !targets.is_empty() || out_path.is_some() {
            return Err(ArgError::Invalid(
                "--precompile-all does not accept positional targets or --out (use --out-dir <dir> instead)"
                    .to_string(),
            ));
        }
        return Ok(CliAction::PrecompileAll { out_dir });
    }

    if let Some(dir) = precompile_dir {
        if !targets.is_empty() || out_path.is_some() || out_dir.is_some() {
            return Err(ArgError::Invalid(
                "--precompile-dir does not accept positional targets, --out, or --out-dir"
                    .to_string(),
            ));
        }
        return Ok(CliAction::PrecompileDir(dir));
    }

    if out_path.is_some() || out_dir.is_some() {
        return Err(ArgError::Invalid(
            "--out / --out-dir require a precompile flag".to_string(),
        ));
    }

    Ok(CliAction::ValidateTargets(targets))
}

fn discover_profile_tomls(profiles_dir: &Path) -> Result<Vec<PathBuf>, ValidateError> {
    if !profiles_dir.is_dir() {
        return Ok(Vec::new());
    }
    let mut profiles: Vec<PathBuf> = fs::read_dir(profiles_dir)
        .map_err(|source| ValidateError::Io {
            path: profiles_dir.to_path_buf(),
            source,
        })?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| {
            p.is_file()
                && p.extension()
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("toml"))
        })
        .collect();
    profiles.sort();
    Ok(profiles)
}

fn precompile_one(entry: &Path, explicit_out: Option<&Path>) -> Result<(), ValidateError> {
    let out_path = match explicit_out {
        Some(path) => path.to_path_buf(),
        None => sibling_portable_snapshot_path(entry).ok_or_else(|| {
            ValidateError::InvalidTarget(format!(
                "{}: cannot derive sibling .gladpack output path (pass --out explicitly)",
                entry.display()
            ))
        })?,
    };
    let loaded = precompile_portable_snapshot(entry, &out_path).map_err(ValidateError::Import)?;
    let bytes = fs::metadata(&out_path).map(|m| m.len()).unwrap_or(0);
    let p = &loaded.pack;
    println!(
        "OK  precompiled {} -> {} ({} bytes, {} deps, books={}, classes={}, feats={}, spells={})",
        entry.display(),
        out_path.display(),
        bytes,
        loaded.dependencies.len(),
        p.books.len(),
        p.classes.len(),
        p.abilities.len(),
        p.spells.len(),
    );
    Ok(())
}

fn precompile_profiles_in_dir(
    profiles_dir: &Path,
    out_dir: Option<&Path>,
) -> Result<(), ValidateError> {
    let profiles = discover_profile_tomls(profiles_dir)?;
    if profiles.is_empty() {
        return Err(ValidateError::InvalidTarget(format!(
            "no *.toml profile files found in {}",
            profiles_dir.display()
        )));
    }
    for prof in profiles {
        let explicit_out = match out_dir {
            Some(dir) => {
                let stem = prof.file_stem().ok_or_else(|| {
                    ValidateError::InvalidTarget(format!(
                        "{}: profile has no filename stem",
                        prof.display()
                    ))
                })?;
                let mut file_name = stem.to_os_string();
                file_name.push(".gladpack");
                Some(dir.join(file_name))
            }
            None => None,
        };
        precompile_one(&prof, explicit_out.as_deref())?;
    }
    Ok(())
}

fn precompile_staging_dir(dir: &Path) -> Result<(), ValidateError> {
    let direct = discover_profile_tomls(dir)?;
    if !direct.is_empty() {
        return precompile_profiles_in_dir(dir, None);
    }
    let nested = dir.join("data/profiles");
    let nested_profiles = discover_profile_tomls(&nested)?;
    if !nested_profiles.is_empty() {
        return precompile_profiles_in_dir(&nested, None);
    }
    Err(ValidateError::InvalidTarget(format!(
        "no *.toml profiles found in {} or {}",
        dir.display(),
        nested.display()
    )))
}

fn validate_single_target(path: &Path) -> Result<(), ValidateError> {
    if path.is_dir() {
        let book_toml = path.join("book.toml");
        if book_toml.is_file() {
            let (book, deps) =
                read_book_manifest_with_modules(&book_toml).map_err(ValidateError::Import)?;
            let pack = load_or_compile_rule_source(&book_toml, None)
                .map_err(ValidateError::Import)?
                .pack;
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
    let loaded = load_or_compile_rule_source(path, None).map_err(ValidateError::Import)?;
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

fn validate_workspace_data(root: &Path) -> Result<(), ValidateError> {
    let catalog_path = root.join("data/catalog/bahamut_sources.toml");
    let catalog_raw = fs::read_to_string(&catalog_path).map_err(|source| ValidateError::Io {
        path: catalog_path.clone(),
        source,
    })?;
    let catalog: SourceCatalogFile =
        toml::from_str(&catalog_raw).map_err(|source| ValidateError::Toml {
            path: catalog_path.clone(),
            source,
        })?;

    let books_dir = root.join("data/books");
    let manifests = discover_book_manifests(&books_dir).map_err(ValidateError::Import)?;
    let mut loaded_books = Vec::with_capacity(manifests.len());
    for manifest_path in &manifests {
        let (book, deps) =
            read_book_manifest_with_modules(manifest_path).map_err(ValidateError::Import)?;
        println!(
            "OK  book {:24} [stage={:?}, tier={:?}, modules={}]",
            book.id,
            book.stage,
            book.tier,
            deps.len().saturating_sub(1)
        );
        loaded_books.push((manifest_path.clone(), book));
    }

    validate_catalog_parity(&catalog.books, &loaded_books).map_err(ValidateError::Import)?;
    println!(
        "OK  catalog parity verified ({} catalog entries, {} authored book directories)",
        catalog.books.len(),
        loaded_books.len()
    );

    let profiles_dir = root.join("data/profiles");
    for prof in discover_profile_tomls(&profiles_dir)? {
        validate_single_target(&prof)?;
    }
    Ok(())
}

fn main() -> ExitCode {
    let action = match parse_args(env::args().skip(1)) {
        Ok(action) => action,
        Err(err) => {
            eprintln!("ARGUMENT ERROR: {err}\n\n{USAGE}");
            return ExitCode::from(2);
        }
    };

    let res = match action {
        CliAction::Help => {
            print!("{USAGE}");
            return ExitCode::SUCCESS;
        }
        CliAction::ValidateWorkspace(root) => validate_workspace_data(&root),
        CliAction::ValidateTargets(targets) => targets
            .iter()
            .try_for_each(|target| validate_single_target(target)),
        CliAction::PrecompileOne { entry, out } => precompile_one(&entry, out.as_deref()),
        CliAction::PrecompileAll { out_dir } => {
            precompile_profiles_in_dir(Path::new("data/profiles"), out_dir.as_deref())
        }
        CliAction::PrecompileDir(dir) => precompile_staging_dir(&dir),
    };

    match res {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("VALIDATION FAILED: {err}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vec_args(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| (*s).to_string()).collect()
    }

    #[test]
    fn parse_zero_args_defaults_to_workspace_validation() {
        assert_eq!(
            parse_args(Vec::<String>::new()),
            Ok(CliAction::ValidateWorkspace(PathBuf::from(".")))
        );
    }

    #[test]
    fn parse_positional_targets_remains_backward_compatible() {
        assert_eq!(
            parse_args(vec_args(&[
                "data/profiles/wotc_official.toml",
                "data/books/phb"
            ])),
            Ok(CliAction::ValidateTargets(vec![
                PathBuf::from("data/profiles/wotc_official.toml"),
                PathBuf::from("data/books/phb"),
            ]))
        );
    }

    #[test]
    fn parse_precompile_modes_and_rejects_conflicts() {
        assert_eq!(
            parse_args(vec_args(&[
                "--precompile",
                "data/profiles/wotc_official.toml"
            ])),
            Ok(CliAction::PrecompileOne {
                entry: PathBuf::from("data/profiles/wotc_official.toml"),
                out: None,
            })
        );
        assert_eq!(
            parse_args(vec_args(&[
                "--precompile",
                "p.toml",
                "--out",
                "/tmp/p.gladpack"
            ])),
            Ok(CliAction::PrecompileOne {
                entry: PathBuf::from("p.toml"),
                out: Some(PathBuf::from("/tmp/p.gladpack")),
            })
        );
        assert_eq!(
            parse_args(vec_args(&["--precompile-all"])),
            Ok(CliAction::PrecompileAll { out_dir: None })
        );
        assert_eq!(
            parse_args(vec_args(&["--precompile-all", "--out-dir", "/tmp/snaps"])),
            Ok(CliAction::PrecompileAll {
                out_dir: Some(PathBuf::from("/tmp/snaps")),
            })
        );
        assert_eq!(
            parse_args(vec_args(&[
                "--precompile-dir",
                "/tmp/staging/data/profiles"
            ])),
            Ok(CliAction::PrecompileDir(PathBuf::from(
                "/tmp/staging/data/profiles"
            )))
        );
        assert_eq!(parse_args(vec_args(&["--help"])), Ok(CliAction::Help));

        assert!(parse_args(vec_args(&["--precompile"])).is_err());
        assert!(parse_args(vec_args(&["--precompile-all", "--precompile", "p.toml"])).is_err());
        assert!(parse_args(vec_args(&["--out", "foo.gladpack"])).is_err());
        assert!(parse_args(vec_args(&["--unknown-flag"])).is_err());
    }
}
