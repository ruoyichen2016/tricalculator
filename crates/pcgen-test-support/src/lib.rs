//! Shared test helpers for workspace integration and unit test suites.
//!
//! Feature layering keeps each crate's dev-dependency tree aligned with
//! `ARCHITECTURE.md`:
//!
//! - Default features depend only on `pcgen-core` and `pcgen-ir` (`record*`
//!   fixtures, `workspace_root`, `fixture_path`, and `PCGEN_TESTDATA_DIR` /
//!   `PCGEN_REQUIRE_DATA` lookup).
//! - `import` adds `pcgen-import` profile paths and `OnceLock`-cached
//!   `CompiledRulePack` loaders.
//! - `engine-core` adds `pcgen-engine-core` `OnceLock<CoreEngine>` singletons,
//!   synthetic `core_engine_from_records*` constructors, and common draft builders.
//! - `engine` adds `pcgen-engine` `OnceLock<Engine>` singletons and synthetic
//!   `engine_from_records*` constructors on top of `engine-core`.

pub mod legacy_draft_ext;
pub use legacy_draft_ext::{draft_with_classes, single_lane_frame, LegacyDraftExt};

use pcgen_ir::{RawRecord, RawTag, SourceRef};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Builds a synthetic [`RawRecord`] with `key == name` and a default test [`SourceRef`].
pub fn record(category: &str, name: &str, tags: &[(&str, &str)]) -> RawRecord {
    record_with_key(category, name, name, tags)
}

/// Builds a synthetic [`RawRecord`] with explicit `key` and `name` and a default test [`SourceRef`].
pub fn record_with_key(category: &str, key: &str, name: &str, tags: &[(&str, &str)]) -> RawRecord {
    record_with_source(
        category,
        key,
        name,
        SourceRef::new("/tmp/test.lst", 1, "test.pcc"),
        tags,
    )
}

/// Builds a synthetic [`RawRecord`] with explicit `key`, `name`, and [`SourceRef`].
pub fn record_with_source(
    category: &str,
    key: &str,
    name: &str,
    source: SourceRef,
    tags: &[(&str, &str)],
) -> RawRecord {
    RawRecord {
        category: category.to_string(),
        key: key.to_string(),
        name: name.to_string(),
        tags: tags
            .iter()
            .map(|(tag_name, tag_value)| RawTag {
                name: (*tag_name).to_string(),
                value: (*tag_value).to_string(),
                source: source.clone(),
            })
            .collect(),
        source,
        raw: String::new(),
    }
}

/// Returns the `pcgen-rust` workspace root resolved from `CARGO_MANIFEST_DIR`.
pub fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Resolves a path under `<workspace_root>/tests/fixtures/`.
pub fn fixture_path(relative: impl AsRef<Path>) -> PathBuf {
    workspace_root().join("tests/fixtures").join(relative)
}

/// Returns `true` when `PCGEN_REQUIRE_DATA` is set in the environment.
pub fn require_testdata() -> bool {
    std::env::var_os("PCGEN_REQUIRE_DATA").is_some()
}

fn testdata_candidates(env_override: Option<PathBuf>, root: &Path) -> Vec<PathBuf> {
    let mut candidates = Vec::new();
    if let Some(dir) = env_override.filter(|p| !p.as_os_str().is_empty()) {
        candidates.push(dir);
    }
    candidates.push(root.join("../raw/pcgen-master"));
    candidates.push(root.join("raw/pcgen-master"));
    candidates
}

fn resolve_testdata_root(
    env_override: Option<PathBuf>,
    root: &Path,
    require_data: bool,
) -> Option<PathBuf> {
    if let Some(found) = testdata_candidates(env_override, root)
        .into_iter()
        .find(|p| p.is_dir())
    {
        return Some(found);
    }
    if require_data {
        panic!("PCGen testdata not found (set PCGEN_TESTDATA_DIR)");
    }
    None
}

fn resolve_testdata_subpath(
    env_override: Option<PathBuf>,
    root: &Path,
    relative: &Path,
    require_dir: bool,
    require_subpath_when_data_required: bool,
    require_data: bool,
) -> Option<PathBuf> {
    let candidates = testdata_candidates(env_override, root);
    let any_root_exists = candidates.iter().any(|p| p.is_dir());
    if let Some(found) = candidates
        .into_iter()
        .map(|candidate| candidate.join(relative))
        .find(|path| {
            if require_dir {
                path.is_dir()
            } else {
                path.exists()
            }
        })
    {
        return Some(found);
    }
    if require_data && (require_subpath_when_data_required || !any_root_exists) {
        panic!(
            "RSRD testdata not found for `{}` (set PCGEN_TESTDATA_DIR)",
            relative.display()
        );
    }
    None
}

/// Locates the external PCGen snapshot root (`pcgen-master`) following the
/// documented lookup order:
/// `PCGEN_TESTDATA_DIR` -> `<workspace>/../raw/pcgen-master` -> `<workspace>/raw/pcgen-master`.
///
/// Panics if missing and `PCGEN_REQUIRE_DATA` is set; otherwise returns `None`.
pub fn testdata_root() -> Option<PathBuf> {
    resolve_testdata_root(
        std::env::var_os("PCGEN_TESTDATA_DIR").map(PathBuf::from),
        &workspace_root(),
        require_testdata(),
    )
}

/// Locates a file or directory inside the external PCGen snapshot.
///
/// If no PCGen snapshot root exists at all and `PCGEN_REQUIRE_DATA` is set,
/// panics loudly. If a snapshot root exists but `relative` is absent, returns
/// `None` so callers can handle optional paths explicitly.
pub fn testdata_path(relative: impl AsRef<Path>) -> Option<PathBuf> {
    resolve_testdata_subpath(
        std::env::var_os("PCGEN_TESTDATA_DIR").map(PathBuf::from),
        &workspace_root(),
        relative.as_ref(),
        false,
        false,
        require_testdata(),
    )
}

/// Locates the 3.5e RSRD directory (`data/35e/wizards_of_the_coast/rsrd`)
/// inside the external PCGen snapshot.
///
/// Panics if missing and `PCGEN_REQUIRE_DATA` is set; otherwise returns `None`.
pub fn rsrd_root() -> Option<PathBuf> {
    resolve_testdata_subpath(
        std::env::var_os("PCGEN_TESTDATA_DIR").map(PathBuf::from),
        &workspace_root(),
        Path::new("data/35e/wizards_of_the_coast/rsrd"),
        true,
        true,
        require_testdata(),
    )
}

/// Locates the 3.5e RSRD basics `.pcc` entry file inside the external PCGen snapshot.
///
/// Panics if missing and `PCGEN_REQUIRE_DATA` is set; otherwise returns `None`.
pub fn rsrd_basics_pcc() -> Option<PathBuf> {
    resolve_testdata_subpath(
        std::env::var_os("PCGEN_TESTDATA_DIR").map(PathBuf::from),
        &workspace_root(),
        Path::new("data/35e/wizards_of_the_coast/rsrd/basics/_rsrd_basics.pcc"),
        false,
        true,
        require_testdata(),
    )
}

/// Builds a six-ability score map (`STR`, `DEX`, `CON`, `INT`, `WIS`, `CHA`)
/// initialized to `value`.
pub fn base_stats(value: i32) -> BTreeMap<String, i32> {
    ["STR", "DEX", "CON", "INT", "WIS", "CHA"]
        .into_iter()
        .map(|stat| (stat.to_string(), value))
        .collect()
}

#[cfg(feature = "import")]
mod import_support {
    use super::{rsrd_basics_pcc, workspace_root};
    use pcgen_core::CompiledRulePack;
    use std::path::PathBuf;
    use std::sync::OnceLock;

    /// Path to `data/profiles/wotc_official.toml`.
    pub fn official_profile_path() -> PathBuf {
        workspace_root().join("data/profiles/wotc_official.toml")
    }

    /// Path to `data/profiles/bahamut_inclusive.toml`.
    pub fn bahamut_profile_path() -> PathBuf {
        workspace_root().join("data/profiles/bahamut_inclusive.toml")
    }

    /// Path to `data/profiles/wotc_canonical_35e.toml`.
    pub fn canonical_35e_profile_path() -> PathBuf {
        workspace_root().join("data/profiles/wotc_canonical_35e.toml")
    }

    /// Compiles a fresh [`CompiledRulePack`] from `data/profiles/wotc_official.toml`.
    pub fn compile_official_pack() -> CompiledRulePack {
        pcgen_import::compile_toml_source(&official_profile_path())
            .expect("compile wotc_official.toml")
    }

    /// Compiles a fresh [`CompiledRulePack`] from `data/profiles/bahamut_inclusive.toml`.
    pub fn compile_bahamut_pack() -> CompiledRulePack {
        pcgen_import::compile_toml_source(&bahamut_profile_path())
            .expect("compile bahamut_inclusive.toml")
    }

    /// Process-shared [`CompiledRulePack`] compiled once from `wotc_official.toml`.
    pub fn official_pack() -> &'static CompiledRulePack {
        static PACK: OnceLock<CompiledRulePack> = OnceLock::new();
        PACK.get_or_init(compile_official_pack)
    }

    /// Process-shared [`CompiledRulePack`] compiled once from `bahamut_inclusive.toml`.
    pub fn bahamut_pack() -> &'static CompiledRulePack {
        static PACK: OnceLock<CompiledRulePack> = OnceLock::new();
        PACK.get_or_init(compile_bahamut_pack)
    }

    /// Process-shared [`CompiledRulePack`] compiled once from the external RSRD basics `.pcc`,
    /// or `None` when external PCGen testdata is unavailable (panicking if `PCGEN_REQUIRE_DATA` is set).
    pub fn rsrd_pack() -> Option<&'static CompiledRulePack> {
        static PACK: OnceLock<Option<CompiledRulePack>> = OnceLock::new();
        PACK.get_or_init(|| {
            let pcc = rsrd_basics_pcc()?;
            let (pack, _) = pcgen_import::compile_pcc_cached(&pcc).expect("compile RSRD basics");
            Some(pack)
        })
        .as_ref()
    }
}

#[cfg(feature = "import")]
pub use import_support::{
    bahamut_pack, bahamut_profile_path, canonical_35e_profile_path, compile_bahamut_pack,
    compile_official_pack, official_pack, official_profile_path, rsrd_pack,
};

#[cfg(feature = "engine-core")]
mod engine_core_support {
    use super::{bahamut_pack, official_pack, rsrd_pack};
    use pcgen_core::{AdvancementFrame, AdvancementLane, LaneId};
    use pcgen_engine_core::{CharacterDraft, Engine as CoreEngine};
    use pcgen_ir::RawRecord;
    use std::collections::BTreeMap;
    use std::sync::OnceLock;

    /// Process-shared core [`CoreEngine`] backed by `data/profiles/wotc_official.toml`.
    pub fn official_core_engine() -> &'static CoreEngine {
        static ENGINE: OnceLock<CoreEngine> = OnceLock::new();
        ENGINE.get_or_init(|| CoreEngine::new(official_pack().clone()))
    }

    /// Process-shared core [`CoreEngine`] backed by `data/profiles/bahamut_inclusive.toml`.
    pub fn bahamut_core_engine() -> &'static CoreEngine {
        static ENGINE: OnceLock<CoreEngine> = OnceLock::new();
        ENGINE.get_or_init(|| CoreEngine::new(bahamut_pack().clone()))
    }

    /// Process-shared core [`CoreEngine`] backed by the external RSRD basics `.pcc`,
    /// or `None` when external PCGen testdata is unavailable (panicking if `PCGEN_REQUIRE_DATA` is set).
    pub fn rsrd_core_engine() -> Option<&'static CoreEngine> {
        static ENGINE: OnceLock<Option<CoreEngine>> = OnceLock::new();
        ENGINE
            .get_or_init(|| rsrd_pack().map(|pack| CoreEngine::new(pack.clone())))
            .as_ref()
    }

    /// Lowers synthetic [`RawRecord`]s under game mode `"35e"` into a fresh [`CoreEngine`].
    pub fn core_engine_from_records(records: &[RawRecord]) -> CoreEngine {
        core_engine_from_records_with_mode(Some("35e"), records)
    }

    /// Lowers synthetic [`RawRecord`]s under an explicit `game_mode` into a fresh [`CoreEngine`].
    pub fn core_engine_from_records_with_mode(
        game_mode: Option<&str>,
        records: &[RawRecord],
    ) -> CoreEngine {
        let (pack, _) = pcgen_ir::lower_records(
            game_mode.map(str::to_string),
            vec!["test".to_string()],
            records,
        );
        CoreEngine::new(pack)
    }

    /// Builds a [`CharacterDraft`] taking `(class_id, levels)` entries in deterministic
    /// round-robin order across separate lanes.
    pub fn multiclass_draft(class_levels: &[(&str, u32)]) -> CharacterDraft {
        let total: u32 = class_levels.iter().map(|(_, levels)| *levels).sum();
        let mut taken = vec![0u32; class_levels.len()];
        let mut counts = vec![0u32; class_levels.len()];
        let mut frames = Vec::new();

        for character_level in 1..=total {
            let mut lanes = Vec::new();
            for (index, (class_id, levels)) in class_levels.iter().enumerate() {
                if taken[index] < *levels {
                    counts[index] += 1;
                    taken[index] += 1;
                    lanes.push(AdvancementLane::new(
                        LaneId::new(format!("lane{index}")),
                        *class_id,
                        counts[index],
                        0,
                        0,
                    ));
                    break;
                }
            }
            frames.push(AdvancementFrame::new(character_level, lanes));
        }

        CharacterDraft {
            advancement: frames,
            stats: BTreeMap::new(),
            ..Default::default()
        }
    }
}

#[cfg(feature = "engine-core")]
pub use engine_core_support::{
    bahamut_core_engine, core_engine_from_records, core_engine_from_records_with_mode,
    multiclass_draft, official_core_engine, rsrd_core_engine,
};

#[cfg(feature = "engine")]
mod engine_support {
    use super::{bahamut_pack, official_pack, rsrd_pack};
    use pcgen_engine::Engine;
    use pcgen_ir::RawRecord;
    use std::sync::OnceLock;

    /// Process-shared [`Engine`] backed by `data/profiles/wotc_official.toml`.
    pub fn official_engine() -> &'static Engine {
        static ENGINE: OnceLock<Engine> = OnceLock::new();
        ENGINE.get_or_init(|| Engine::new(official_pack().clone()))
    }

    /// Process-shared [`Engine`] backed by `data/profiles/bahamut_inclusive.toml`.
    pub fn bahamut_engine() -> &'static Engine {
        static ENGINE: OnceLock<Engine> = OnceLock::new();
        ENGINE.get_or_init(|| Engine::new(bahamut_pack().clone()))
    }

    /// Process-shared [`Engine`] backed by the external RSRD basics `.pcc`,
    /// or `None` when external PCGen testdata is unavailable (panicking if `PCGEN_REQUIRE_DATA` is set).
    pub fn rsrd_engine() -> Option<&'static Engine> {
        static ENGINE: OnceLock<Option<Engine>> = OnceLock::new();
        ENGINE
            .get_or_init(|| rsrd_pack().map(|pack| Engine::new(pack.clone())))
            .as_ref()
    }

    /// Lowers synthetic [`RawRecord`]s under game mode `"35e"` into a fresh [`Engine`].
    pub fn engine_from_records(records: &[RawRecord]) -> Engine {
        engine_from_records_with_mode(Some("35e"), records)
    }

    /// Lowers synthetic [`RawRecord`]s under an explicit `game_mode` into a fresh [`Engine`].
    pub fn engine_from_records_with_mode(game_mode: Option<&str>, records: &[RawRecord]) -> Engine {
        let (pack, _) = pcgen_ir::lower_records(
            game_mode.map(str::to_string),
            vec!["test".to_string()],
            records,
        );
        Engine::new(pack)
    }
}

#[cfg(feature = "engine")]
pub use engine_support::{
    bahamut_engine, engine_from_records, engine_from_records_with_mode, official_engine,
    rsrd_engine,
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn record_helpers_populate_expected_fields() {
        let simple = record("FEAT", "Power Attack", &[("TYPE", "General.Fighter")]);
        assert_eq!(simple.category, "FEAT");
        assert_eq!(simple.key, "Power Attack");
        assert_eq!(simple.name, "Power Attack");
        assert_eq!(simple.source.path, Path::new("/tmp/test.lst"));
        assert_eq!(simple.source.source_id, "test.pcc");
        assert_eq!(simple.tags.len(), 1);
        assert_eq!(simple.tags[0].name, "TYPE");
        assert_eq!(simple.tags[0].value, "General.Fighter");

        let keyed = record_with_key("ABILITY", "key_id", "Display Name", &[("DESC", "Test")]);
        assert_eq!(keyed.category, "ABILITY");
        assert_eq!(keyed.key, "key_id");
        assert_eq!(keyed.name, "Display Name");

        let custom_src = SourceRef::new("/tmp/custom.lst", 7, "custom.pcc");
        let sourced = record_with_source("RACE", "elf_key", "Elf", custom_src.clone(), &[]);
        assert_eq!(sourced.source, custom_src);
    }

    #[test]
    fn workspace_root_points_to_repo_with_profiles_and_fixtures() {
        let root = workspace_root();
        assert!(root.join("Cargo.toml").is_file());
        assert!(root.join("data/profiles/wotc_official.toml").is_file());
        assert!(fixture_path("campaign-mini/mini.pcc").is_file());
    }

    #[test]
    fn testdata_resolution_handles_env_override_and_missing_gracefully() {
        let tmp =
            std::env::temp_dir().join(format!("pcgen-test-support-resolve-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        let fake_ws = tmp.join("ws");
        let fake_override = tmp.join("override_data");
        std::fs::create_dir_all(&fake_ws).unwrap();
        std::fs::create_dir_all(&fake_override).unwrap();

        // Missing without require_data returns None cleanly.
        assert_eq!(resolve_testdata_root(None, &fake_ws, false), None);

        // Explicit override directory takes precedence.
        assert_eq!(
            resolve_testdata_root(Some(fake_override.clone()), &fake_ws, false),
            Some(fake_override.clone())
        );

        // Fallback to `<workspace>/raw/pcgen-master` when present.
        let in_repo_raw = fake_ws.join("raw/pcgen-master");
        std::fs::create_dir_all(&in_repo_raw).unwrap();
        assert_eq!(
            resolve_testdata_root(None, &fake_ws, false),
            Some(in_repo_raw)
        );

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    #[should_panic(expected = "PCGen testdata not found")]
    fn testdata_resolution_panics_when_required_and_missing() {
        let missing_ws = std::env::temp_dir().join(format!(
            "pcgen-test-support-nonexistent-ws-{}/nested",
            std::process::id()
        ));
        let _ = resolve_testdata_root(None, &missing_ws, true);
    }

    #[test]
    fn base_stats_sets_all_six_abilities() {
        let stats = base_stats(14);
        assert_eq!(stats.len(), 6);
        for key in ["STR", "DEX", "CON", "INT", "WIS", "CHA"] {
            assert_eq!(stats.get(key).copied(), Some(14));
        }
    }

    #[cfg(feature = "import")]
    #[test]
    fn official_pack_singleton_compiles_and_reuses_instance() {
        assert!(official_profile_path().is_file());
        assert!(bahamut_profile_path().is_file());
        assert!(canonical_35e_profile_path().is_file());
        let first = official_pack();
        let second = official_pack();
        assert!(std::ptr::eq(first, second));
        assert!(first.classes.contains_key("Fighter"));
    }

    #[cfg(feature = "engine")]
    #[test]
    fn engine_from_records_and_official_singleton_work() {
        let engine = engine_from_records(&[record("RACE", "Human", &[("BONUS", "HP|5")])]);
        let snap = engine.evaluate(&pcgen_engine::CharacterDraft {
            race_id: "Human".into(),
            stats: base_stats(10),
            ..Default::default()
        });
        assert_eq!(snap.hit_points, 6);

        let e1 = official_engine();
        let e2 = official_engine();
        assert!(std::ptr::eq(e1, e2));
        assert!(e1.pack().classes.contains_key("Wizard"));
    }
}
