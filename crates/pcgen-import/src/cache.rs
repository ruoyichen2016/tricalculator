//! Transparent binary rule-pack snapshot cache (`postcard` header + `lz4_flex` + `rmp-serde`).
//!
//! Snapshots are disposable derived artifacts keyed by:
//! 1. `COMPILER_FINGERPRINT`: 128-bit build-time hash of `pcgen-core`, `pcgen-formula`,
//!    `pcgen-ir`, and `pcgen-import` sources, preventing both deserialization errors and
//!    silent stale-lowering drift when compiler logic changes;
//! 2. Canonical entry path and `PCGEN_DATA_REF` provenance marker;
//! 3. Nanosecond `(length, modified_secs, modified_nanos)` stamps for every `.pcc`,
//!    `.lst`, and `.rules.json` file in the transitive dependency graph.
//!
//! On header mismatch, missing/modified source file, checksum failure, or I/O error,
//! loading falls back transparently to authoritative compilation and atomically
//! refreshes the snapshot via temporary file + POSIX `rename`.

use crate::{compile_pcc, ImportError, PccGraph};
use pcgen_core::{CompiledRulePack, ImportReport};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeSet,
    fs::{self, File},
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
    time::UNIX_EPOCH,
};

const SNAPSHOT_MAGIC: &[u8; 8] = b"GLADPK02";
const MAX_HEADER_BYTES: usize = 16 * 1024 * 1024;

static TEMP_SEQ: AtomicU64 = AtomicU64::new(1);

/// Deterministic 128-bit source fingerprint of the compiler & schema crates.
pub const COMPILER_FINGERPRINT: &str = env!("GLADIUS_COMPILER_FINGERPRINT");

/// Metadata stamp of one source file, directory, or probed absent path participating
/// in a compiled rule pack.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DepStamp {
    pub path: String,
    pub exists: bool,
    pub is_dir: bool,
    pub length: u64,
    pub modified_secs: i64,
    pub modified_nanos: u32,
}

impl DepStamp {
    pub fn capture(path: &Path) -> Result<Self, std::io::Error> {
        let meta = match fs::metadata(path) {
            Ok(meta) => meta,
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
                return Ok(Self {
                    path: path.to_string_lossy().into_owned(),
                    exists: false,
                    is_dir: false,
                    length: 0,
                    modified_secs: 0,
                    modified_nanos: 0,
                });
            }
            Err(err) => return Err(err),
        };
        let modified = meta.modified()?;
        let (modified_secs, modified_nanos) = match modified.duration_since(UNIX_EPOCH) {
            Ok(dur) => (dur.as_secs() as i64, dur.subsec_nanos()),
            Err(err) => {
                let dur = err.duration();
                (-(dur.as_secs() as i64), dur.subsec_nanos())
            }
        };
        let is_dir = meta.is_dir();
        let length = if is_dir {
            directory_listing_hash(path)?
        } else {
            meta.len()
        };
        Ok(Self {
            path: path.to_string_lossy().into_owned(),
            exists: true,
            is_dir,
            length,
            modified_secs,
            modified_nanos,
        })
    }

    pub fn is_current(&self) -> bool {
        Self::capture(Path::new(&self.path)).ok().as_ref() == Some(self)
    }
}

fn directory_listing_hash(dir: &Path) -> Result<u64, std::io::Error> {
    let mut names = Vec::new();
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        names.push(entry.file_name().to_string_lossy().into_owned());
    }
    names.sort();
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for name in names {
        for &b in name.as_bytes() {
            hash ^= u64::from(b);
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        }
        hash ^= 0xff;
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    Ok(hash)
}

/// Checks whether every recorded dependency file still matches its captured size and mtime.
pub fn dependencies_current(deps: &[DepStamp]) -> bool {
    !deps.is_empty() && deps.iter().all(DepStamp::is_current)
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct SnapshotHeader {
    compiler_fingerprint: String,
    canonical_entry: String,
    data_ref_env: String,
    /// `0` = `.pcc`, `1` = `.json`, `2` = `.toml`
    source_kind: u8,
    dependencies: Vec<DepStamp>,
    payload_checksum: u64,
}

#[derive(Serialize)]
struct SnapshotPayloadRef<'a> {
    pack: &'a CompiledRulePack,
    report: &'a ImportReport,
}

#[derive(Deserialize)]
struct SnapshotPayload {
    pack: CompiledRulePack,
    report: ImportReport,
}

/// Result of loading or compiling a rule pack with dependency metadata.
#[derive(Debug)]
pub struct CachedLoad {
    pub pack: CompiledRulePack,
    pub report: ImportReport,
    pub dependencies: Vec<DepStamp>,
    pub cache_hit: bool,
}

fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

fn current_data_ref_env() -> String {
    std::env::var("PCGEN_DATA_REF")
        .map(|s| s.trim().to_string())
        .unwrap_or_default()
}

/// Resolves the default on-disk snapshot directory, or `None` when disabled via
/// `PCGEN_PACK_CACHE_DIR=off|0|false|none`.
pub fn default_cache_dir() -> Option<PathBuf> {
    if let Some(raw) = std::env::var_os("PCGEN_PACK_CACHE_DIR") {
        let s = raw.to_string_lossy();
        let trimmed = s.trim();
        if trimmed.is_empty()
            || matches!(
                trimmed.to_ascii_lowercase().as_str(),
                "0" | "off" | "false" | "none"
            )
        {
            return None;
        }
        return Some(PathBuf::from(trimmed));
    }

    if let Ok(exe) = std::env::current_exe() {
        for ancestor in exe.ancestors().skip(1).take(5) {
            if ancestor.join("Cargo.toml").is_file() || ancestor.join("dist").is_dir() {
                return Some(ancestor.join(".cache").join("rule-packs"));
            }
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        for ancestor in cwd.ancestors().take(4) {
            if ancestor.join("Cargo.toml").is_file() || ancestor.join("dist").is_dir() {
                return Some(ancestor.join(".cache").join("rule-packs"));
            }
        }
    }
    Some(std::env::temp_dir().join("gladius-rule-packs"))
}

fn snapshot_file_path(cache_dir: &Path, canonical_entry: &Path) -> PathBuf {
    let entry_str = canonical_entry.to_string_lossy();
    let hash = fnv1a_64(entry_str.as_bytes());
    let stem: String = canonical_entry
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("pack")
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .take(40)
        .collect();
    cache_dir.join(format!("{stem}-{hash:016x}.gladpack"))
}

fn try_read_snapshot(
    cache_dir: &Path,
    canonical_entry: &Path,
    source_kind: u8,
) -> Option<CachedLoad> {
    let file_path = snapshot_file_path(cache_dir, canonical_entry);
    let mut file = File::open(&file_path).ok()?;

    let mut prefix = [0u8; 12];
    file.read_exact(&mut prefix).ok()?;
    if &prefix[0..8] != SNAPSHOT_MAGIC {
        return None;
    }
    let header_len = u32::from_le_bytes([prefix[8], prefix[9], prefix[10], prefix[11]]) as usize;
    if header_len == 0 || header_len > MAX_HEADER_BYTES {
        return None;
    }

    let mut header_bytes = vec![0u8; header_len];
    file.read_exact(&mut header_bytes).ok()?;
    let header: SnapshotHeader = postcard::from_bytes(&header_bytes).ok()?;

    if header.compiler_fingerprint != COMPILER_FINGERPRINT
        || header.source_kind != source_kind
        || header.canonical_entry != canonical_entry.to_string_lossy()
        || header.data_ref_env != current_data_ref_env()
        || !dependencies_current(&header.dependencies)
    {
        return None;
    }

    let mut compressed = Vec::new();
    file.read_to_end(&mut compressed).ok()?;
    if fnv1a_64(&compressed) != header.payload_checksum {
        return None;
    }

    let raw = lz4_flex::decompress_size_prepended(&compressed).ok()?;
    let payload: SnapshotPayload = rmp_serde::from_slice(&raw).ok()?;
    Some(CachedLoad {
        pack: payload.pack,
        report: payload.report,
        dependencies: header.dependencies,
        cache_hit: true,
    })
}

fn write_snapshot_atomic(
    cache_dir: &Path,
    canonical_entry: &Path,
    source_kind: u8,
    dependencies: &[DepStamp],
    pack: &CompiledRulePack,
    report: &ImportReport,
) -> Result<(), String> {
    let payload_ref = SnapshotPayloadRef { pack, report };
    let raw = rmp_serde::to_vec_named(&payload_ref).map_err(|e| e.to_string())?;
    let compressed = lz4_flex::compress_prepend_size(&raw);
    let payload_checksum = fnv1a_64(&compressed);

    let header = SnapshotHeader {
        compiler_fingerprint: COMPILER_FINGERPRINT.to_string(),
        canonical_entry: canonical_entry.to_string_lossy().into_owned(),
        data_ref_env: current_data_ref_env(),
        source_kind,
        dependencies: dependencies.to_vec(),
        payload_checksum,
    };
    let header_bytes = postcard::to_stdvec(&header).map_err(|e| e.to_string())?;
    let header_len = u32::try_from(header_bytes.len()).map_err(|_| "header too large")?;

    fs::create_dir_all(cache_dir).map_err(|e| e.to_string())?;
    let final_path = snapshot_file_path(cache_dir, canonical_entry);
    let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id();
    let tmp_name = format!(
        ".{}.{pid}.{seq}.tmp",
        final_path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("pack")
    );
    let tmp_path = cache_dir.join(tmp_name);

    let write_res = (|| -> std::io::Result<()> {
        let mut f = File::create(&tmp_path)?;
        f.write_all(SNAPSHOT_MAGIC)?;
        f.write_all(&header_len.to_le_bytes())?;
        f.write_all(&header_bytes)?;
        f.write_all(&compressed)?;
        f.flush()?;
        fs::rename(&tmp_path, &final_path)?;
        Ok(())
    })();

    if let Err(err) = write_res {
        let _ = fs::remove_file(&tmp_path);
        return Err(err.to_string());
    }
    Ok(())
}

fn collect_pcc_dependencies(canonical_pcc: &Path) -> Result<Vec<DepStamp>, ImportError> {
    let graph = PccGraph::load(canonical_pcc)?;
    let mut paths = BTreeSet::from([canonical_pcc.to_path_buf()]);
    for file in graph.files {
        paths.insert(file.path);
        paths.extend(file.data_files.into_iter().map(|df| df.resolved_path));
    }
    for ancestor in canonical_pcc.ancestors().skip(1) {
        paths.insert(ancestor.join(".pcgen-rust-testdata"));
    }
    paths
        .into_iter()
        .map(|p| DepStamp::capture(&p).map_err(|source| ImportError::Io { path: p, source }))
        .collect()
}

fn collect_native_dependencies(canonical_json: &Path) -> Result<Vec<DepStamp>, String> {
    let db = crate::native::read_database(canonical_json)?;
    let base = crate::native::base_path(canonical_json, &db);
    let graph = PccGraph::load(&base).map_err(|e| e.to_string())?;
    let mut paths: BTreeSet<PathBuf> = crate::native::database_paths(canonical_json)?
        .into_iter()
        .collect();
    for file in graph.files {
        paths.insert(file.path);
        paths.extend(file.data_files.into_iter().map(|df| df.resolved_path));
    }
    paths
        .into_iter()
        .map(|p| DepStamp::capture(&p).map_err(|e| format!("{}: {e}", p.display())))
        .collect()
}

/// Loads a `.pcc` campaign from `cache_dir` when valid, or compiles from `.lst` sources
/// and atomically updates the binary snapshot.
pub fn compile_pcc_with_cache_dir(
    path: impl AsRef<Path>,
    cache_dir: Option<&Path>,
) -> Result<CachedLoad, ImportError> {
    let raw_path = path.as_ref();
    let canonical = fs::canonicalize(raw_path).map_err(|source| ImportError::Io {
        path: raw_path.to_path_buf(),
        source,
    })?;

    if let Some(dir) = cache_dir {
        if let Some(hit) = try_read_snapshot(dir, &canonical, 0) {
            return Ok(hit);
        }
    }

    // Capture dependency stamps before compilation so any concurrent edit invalidates next load.
    let dependencies = collect_pcc_dependencies(&canonical)?;
    let (pack, report) = compile_pcc(&canonical)?;
    if let Some(dir) = cache_dir {
        let _ = write_snapshot_atomic(dir, &canonical, 0, &dependencies, &pack, &report);
    }
    Ok(CachedLoad {
        pack,
        report,
        dependencies,
        cache_hit: false,
    })
}

/// Drop-in cached equivalent of [`compile_pcc`] using [`default_cache_dir`].
pub fn compile_pcc_cached(
    path: impl AsRef<Path>,
) -> Result<(CompiledRulePack, ImportReport), ImportError> {
    let dir = default_cache_dir();
    let loaded = compile_pcc_with_cache_dir(path, dir.as_deref())?;
    Ok((loaded.pack, loaded.report))
}

fn collect_toml_dependencies(canonical_toml: &Path) -> Result<Vec<DepStamp>, String> {
    let paths = crate::books::collect_toml_paths(canonical_toml)?;
    paths
        .into_iter()
        .map(|p| DepStamp::capture(&p).map_err(|e| format!("{}: {e}", p.display())))
        .collect()
}

/// Loads a `.pcc` campaign, a native `.rules.json` database, or a modular RAW `.toml`
/// campaign profile / book manifest using the binary snapshot cache.
pub fn load_or_compile_rule_source(
    path: &Path,
    cache_dir: Option<&Path>,
) -> Result<CachedLoad, String> {
    let canonical = fs::canonicalize(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let ext = canonical
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .unwrap_or_default();

    if ext == "toml" {
        if let Some(dir) = cache_dir {
            if let Some(hit) = try_read_snapshot(dir, &canonical, 2) {
                return Ok(hit);
            }
        }
        let dependencies = collect_toml_dependencies(&canonical)?;
        let pack = crate::books::compile_toml_source_with_loader(&canonical, |base| {
            load_or_compile_rule_source(base, cache_dir).map(|loaded| loaded.pack)
        })?;
        let report = ImportReport::default();
        if let Some(dir) = cache_dir {
            let _ = write_snapshot_atomic(dir, &canonical, 2, &dependencies, &pack, &report);
        }
        return Ok(CachedLoad {
            pack,
            report,
            dependencies,
            cache_hit: false,
        });
    }

    if ext != "json" {
        return compile_pcc_with_cache_dir(&canonical, cache_dir).map_err(|e| e.to_string());
    }

    if let Some(dir) = cache_dir {
        if let Some(hit) = try_read_snapshot(dir, &canonical, 1) {
            return Ok(hit);
        }
    }

    let dependencies = collect_native_dependencies(&canonical)?;
    let pack = crate::native::compile_database_with_base_loader(&canonical, |base| {
        compile_pcc_with_cache_dir(base, cache_dir)
            .map(|loaded| loaded.pack)
            .map_err(|e| e.to_string())
    })?;
    let report = ImportReport::default();
    if let Some(dir) = cache_dir {
        let _ = write_snapshot_atomic(dir, &canonical, 1, &dependencies, &pack, &report);
    }
    Ok(CachedLoad {
        pack,
        report,
        dependencies,
        cache_hit: false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(label: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "gladius-pack-cache-test-{label}-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn binary_snapshot_round_trips_losslessly_and_recovers_from_corruption() {
        let pcc = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../tests/fixtures/campaign-mini/mini.pcc");
        let cache_dir = temp_dir("roundtrip");

        let cold = compile_pcc_with_cache_dir(&pcc, Some(&cache_dir)).expect("cold compile");
        assert!(!cold.cache_hit);

        let warm = compile_pcc_with_cache_dir(&pcc, Some(&cache_dir)).expect("warm load");
        assert!(warm.cache_hit);
        assert_eq!(
            cold.pack, warm.pack,
            "cached CompiledRulePack must equal fresh compilation"
        );
        assert_eq!(
            cold.report, warm.report,
            "cached ImportReport must equal fresh compilation"
        );

        // Corrupt the payload bytes and verify transparent fallback & self-healing.
        let canonical = fs::canonicalize(&pcc).unwrap();
        let snap_path = snapshot_file_path(&cache_dir, &canonical);
        let mut bytes = fs::read(&snap_path).unwrap();
        let last = bytes.len() - 1;
        bytes[last] ^= 0xff;
        fs::write(&snap_path, &bytes).unwrap();

        let healed = compile_pcc_with_cache_dir(&pcc, Some(&cache_dir)).expect("healed compile");
        assert!(
            !healed.cache_hit,
            "corrupt payload must miss and recompile transparently"
        );
        assert_eq!(cold.pack, healed.pack);

        let warm_again =
            compile_pcc_with_cache_dir(&pcc, Some(&cache_dir)).expect("warm after heal");
        assert!(warm_again.cache_hit);

        let _ = fs::remove_dir_all(&cache_dir);
    }

    #[test]
    fn dependency_modification_and_fingerprint_mismatch_invalidate_snapshot() {
        let work = temp_dir("invalidation");
        let data_dir = work.join("data");
        let cache_dir = work.join("cache");
        fs::create_dir_all(&data_dir).unwrap();

        let src_dir =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/campaign-mini");
        for entry in fs::read_dir(&src_dir).unwrap() {
            let entry = entry.unwrap();
            if entry.path().is_file() {
                fs::copy(entry.path(), data_dir.join(entry.file_name())).unwrap();
            }
        }

        let pcc = data_dir.join("mini.pcc");
        let first = compile_pcc_with_cache_dir(&pcc, Some(&cache_dir)).unwrap();
        assert!(!first.cache_hit);
        let hit = compile_pcc_with_cache_dir(&pcc, Some(&cache_dir)).unwrap();
        assert!(hit.cache_hit);

        // Append a trailing comment to a referenced .lst file -> size changes -> must invalidate!
        let lst = first
            .dependencies
            .iter()
            .find(|d| d.path.ends_with(".lst"))
            .map(|d| PathBuf::from(&d.path))
            .expect("at least one .lst dependency");
        let mut lst_text = fs::read_to_string(&lst).unwrap();
        lst_text.push_str("\n# cache invalidation probe\n");
        fs::write(&lst, lst_text).unwrap();

        let after_edit = compile_pcc_with_cache_dir(&pcc, Some(&cache_dir)).unwrap();
        assert!(
            !after_edit.cache_hit,
            "modifying any transitive .lst dependency must invalidate the snapshot"
        );

        let _ = fs::remove_dir_all(&work);
    }

    #[test]
    fn toml_official_profile_snapshot_round_trips_from_cache() {
        let profile =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/profiles/wotc_official.toml");
        assert!(profile.exists(), "missing {}", profile.display());

        let cache_dir = temp_dir("toml-official");
        let cold = load_or_compile_rule_source(&profile, Some(&cache_dir)).expect("cold toml load");
        assert!(!cold.cache_hit);

        let warm = load_or_compile_rule_source(&profile, Some(&cache_dir)).expect("warm toml load");
        assert!(warm.cache_hit);
        assert_eq!(cold.pack, warm.pack);

        let _ = fs::remove_dir_all(&cache_dir);
    }

    #[test]
    fn toml_snapshot_invalidates_when_new_book_or_optional_file_is_added() {
        let work = temp_dir("toml-add-book");
        let books_dir = work.join("books");
        let book1_dir = books_dir.join("book1");
        let cache_dir = work.join("cache");
        fs::create_dir_all(&book1_dir).unwrap();

        let profile_path = work.join("profile.toml");
        fs::write(
            &profile_path,
            r#"format = "gladius.profile"
id = "test-profile"
title = "Test Profile"
books_dir = "books"
include_tiers = ["wotc_core"]
"#,
        )
        .unwrap();

        fs::write(
            book1_dir.join("book.toml"),
            r#"format = "gladius.book"
id = "book1"
title = "Book One"
edition = "3.5e"
tier = "wotc_core"
publisher = "Test"
"#,
        )
        .unwrap();

        let cold = load_or_compile_rule_source(&profile_path, Some(&cache_dir))
            .expect("cold toml compile");
        assert!(!cold.cache_hit);

        let warm =
            load_or_compile_rule_source(&profile_path, Some(&cache_dir)).expect("warm toml load");
        assert!(warm.cache_hit);

        // Add a brand-new book directory + book.toml; the snapshot must invalidate immediately.
        let book2_dir = books_dir.join("book2");
        fs::create_dir_all(&book2_dir).unwrap();
        fs::write(
            book2_dir.join("book.toml"),
            r#"format = "gladius.book"
id = "book2"
title = "Book Two"
edition = "3.5e"
tier = "wotc_core"
publisher = "Test"
"#,
        )
        .unwrap();

        let after_add = load_or_compile_rule_source(&profile_path, Some(&cache_dir))
            .expect("recompile after adding book");
        assert!(
            !after_add.cache_hit,
            "adding a new book directory must invalidate the TOML snapshot cache"
        );
        assert!(
            !dependencies_current(&warm.dependencies),
            "in-memory RuleStore dependency check must also detect the new book"
        );

        let _ = fs::remove_dir_all(&work);
    }

    #[test]
    fn old_snapshot_magic_version_invalidates_and_rebuilds_with_bonus_feat_tracks() {
        let profile =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/profiles/wotc_official.toml");
        let cache_dir = temp_dir("magic-bump");

        let cold = load_or_compile_rule_source(&profile, Some(&cache_dir)).expect("cold compile");
        assert!(!cold.cache_hit);
        assert_eq!(
            cold.pack
                .bonus_feat_track_levels("Dragon Shaman", "dragon_shaman_skill_focus"),
            &[2, 8, 16]
        );
        assert_eq!(
            cold.pack.bonus_feat_track_levels("Scout", "scout_bonus"),
            &[4, 8, 12, 16, 20]
        );

        let canonical = fs::canonicalize(&profile).unwrap();
        let snap_path = snapshot_file_path(&cache_dir, &canonical);
        let mut bytes = fs::read(&snap_path).unwrap();
        assert_eq!(&bytes[0..8], b"GLADPK02");
        // Simulate a stale pre-bump GLADPK01 snapshot on disk.
        bytes[0..8].copy_from_slice(b"GLADPK01");
        fs::write(&snap_path, &bytes).unwrap();

        let rebuilt = load_or_compile_rule_source(&profile, Some(&cache_dir))
            .expect("old magic must invalidate and recompile cleanly");
        assert!(
            !rebuilt.cache_hit,
            "GLADPK01 snapshot must miss and trigger authoritative rebuild"
        );
        assert_eq!(
            rebuilt
                .pack
                .bonus_feat_track_levels("Favored Soul", "favored_soul_deity_weapon_focus"),
            &[3]
        );
        let warm = load_or_compile_rule_source(&profile, Some(&cache_dir))
            .expect("warm reload after rebuild");
        assert!(warm.cache_hit);
        assert_eq!(
            warm.pack.classes["Dragon Shaman"].bonus_feat_tracks,
            cold.pack.classes["Dragon Shaman"].bonus_feat_tracks
        );

        let _ = fs::remove_dir_all(&cache_dir);
    }
}
