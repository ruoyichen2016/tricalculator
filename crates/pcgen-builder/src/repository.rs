//! File-based native character repository with cross-process locking and atomic writes.

use crate::error::BuilderError;
use crate::extension_quarantine::{
    compute_minimal_extension_pins, load_current_and_verify_bytes, parse_current_envelope_bytes,
    SaveLoadOutcome,
};
use pcgen_core::extensions::{ExtensionPackManifest, ExtensionPin};
use pcgen_engine_core::CharacterDraft;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock, RwLock};

static TEMP_SEQ: AtomicU64 = AtomicU64::new(1);
const REPOSITORY_LOCK_FILE: &str = ".repository.lock";

/// Current native save schema.
pub const SAVE_SCHEMA: u32 = 3;
/// Application version written into new envelopes.
pub const APPLICATION_VERSION: &str = env!("CARGO_PKG_VERSION");

fn repository_lock_for(root: &Path) -> Arc<RwLock<()>> {
    static LOCKS: OnceLock<Mutex<HashMap<PathBuf, Arc<RwLock<()>>>>> = OnceLock::new();
    let canonical = fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf());
    let table = LOCKS.get_or_init(|| Mutex::new(HashMap::new()));
    let mut guard = table.lock().unwrap_or_else(|p| p.into_inner());
    guard
        .entry(canonical)
        .or_insert_with(|| Arc::new(RwLock::new(())))
        .clone()
}

/// RAII guard for a cross-process advisory file lock (`File::lock` / `lock_shared`).
///
/// The lock file itself is intentionally retained on disk after unlock to avoid
/// the Unix inode-unlinking race where a waiter blocks on an unlinked inode
/// while a newcomer creates and locks a new file at the same path.
struct FileLockGuard {
    file: fs::File,
}

impl FileLockGuard {
    fn acquire_exclusive(lock_path: &Path) -> Result<Self, BuilderError> {
        let file = fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(lock_path)?;
        loop {
            match file.lock() {
                Ok(()) => return Ok(Self { file }),
                Err(err) if err.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(err) => return Err(err.into()),
            }
        }
    }

    fn acquire_shared(lock_path: &Path) -> Result<Option<Self>, BuilderError> {
        let file = match fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(lock_path)
        {
            Ok(file) => file,
            Err(err)
                if matches!(
                    err.kind(),
                    std::io::ErrorKind::PermissionDenied | std::io::ErrorKind::ReadOnlyFilesystem
                ) =>
            {
                match fs::File::open(lock_path) {
                    Ok(file) => file,
                    Err(open_err) if open_err.kind() == std::io::ErrorKind::NotFound => {
                        return Ok(None);
                    }
                    Err(open_err) => return Err(open_err.into()),
                }
            }
            Err(err) => return Err(err.into()),
        };
        loop {
            match file.lock_shared() {
                Ok(()) => return Ok(Some(Self { file })),
                Err(err) if err.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(err) => return Err(err.into()),
            }
        }
    }
}

impl Drop for FileLockGuard {
    fn drop(&mut self) {
        let _ = self.file.unlock();
    }
}

pub(crate) fn write_file_atomic(target: &Path, bytes: &[u8]) -> Result<(), BuilderError> {
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent)?;
    }
    let pid = std::process::id();
    let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let stem = target
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("character");
    let temporary = target.with_file_name(format!(".{stem}.{pid}.{seq}.tmp"));
    let write_res = (|| -> std::io::Result<()> {
        let mut file = fs::File::create(&temporary)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        fs::rename(&temporary, target)?;
        if let Some(parent) = target.parent() {
            if let Ok(dir) = fs::File::open(parent) {
                let _ = dir.sync_all();
            }
        }
        Ok(())
    })();
    if let Err(err) = write_res {
        let _ = fs::remove_file(&temporary);
        return Err(err.into());
    }
    Ok(())
}

/// Native save format: inputs only, plus provenance for diagnostics.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NativeSaveEnvelope {
    pub schema: u32,
    pub application_version: String,
    pub rules_fingerprint: String,
    #[serde(default)]
    pub data_ref: Option<String>,
    /// Campaign `.pcc` path relative to the active data root, when the
    /// character was imported from a `.pcg`.
    #[serde(default)]
    pub pcc: Option<String>,
    /// Minimal external extension pins required by symbols referenced on this
    /// character (empty for pure tabletop builds even when extensions are mounted).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub required_extensions: Vec<ExtensionPin>,
    pub character: CharacterDraft,
}

impl NativeSaveEnvelope {
    pub fn new(
        character: CharacterDraft,
        rules_fingerprint: impl Into<String>,
        data_ref: Option<String>,
    ) -> Self {
        let required_extensions = character.required_extensions.clone();
        Self {
            schema: SAVE_SCHEMA,
            application_version: APPLICATION_VERSION.to_string(),
            rules_fingerprint: rules_fingerprint.into(),
            data_ref,
            pcc: None,
            required_extensions,
            character,
        }
    }

    pub fn with_pcc(mut self, pcc: Option<String>) -> Self {
        self.pcc = pcc;
        self
    }

    /// Recompute minimal [`ExtensionPin`]s strictly from external symbols
    /// referenced by `self.character` against `mounted` manifests.
    pub fn with_computed_extensions(mut self, mounted: &[ExtensionPackManifest]) -> Self {
        let pins = compute_minimal_extension_pins(&self.character, mounted);
        self.required_extensions = pins.clone();
        self.character.required_extensions = pins;
        self
    }
}

/// Lightweight metadata for a character list page.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CharacterSummary {
    pub id: String,
    pub name: String,
    pub race_id: String,
    pub total_level: u32,
    pub rules_fingerprint: String,
    /// Distinct class ids present in the saved draft, oldest first.
    #[serde(default)]
    pub class_ids: Vec<String>,
}

/// File-based character repository.
///
/// One JSON file per character, named `<sanitized-id>.json` under `root`.
#[derive(Debug, Clone)]
pub struct CharacterRepository {
    root: PathBuf,
    /// When set, the character's live file is exactly this path instead of
    /// `<root>/<sanitized-id>.json`.  The CLI pins the path the user passed to
    /// `--out`; history stays keyed by character id under `<root>/.history/`.
    live_path: Option<PathBuf>,
}

impl CharacterRepository {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self {
            root: root.into(),
            live_path: None,
        }
    }

    /// Pin this repository's live file to `path`.
    pub fn with_live_path(mut self, path: impl Into<PathBuf>) -> Self {
        self.live_path = Some(path.into());
        self
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    fn lock_file_path(&self) -> PathBuf {
        self.root.join(REPOSITORY_LOCK_FILE)
    }

    /// Acquire both the in-process write lock and the cross-process exclusive
    /// file lock around a mutating repository operation.
    ///
    /// Lock acquisition order is always: in-process lock -> OS file lock.
    /// Drop order is the reverse: OS file lock unlocks first, then in-process lock.
    pub(crate) fn with_exclusive_lock<T, F>(&self, op: F) -> Result<T, BuilderError>
    where
        F: FnOnce() -> Result<T, BuilderError>,
    {
        fs::create_dir_all(&self.root)?;
        let in_process = repository_lock_for(&self.root);
        let _mem_guard = in_process.write().unwrap_or_else(|p| p.into_inner());
        let _file_guard = FileLockGuard::acquire_exclusive(&self.lock_file_path())?;
        op()
    }

    /// Acquire both the in-process read lock and the cross-process shared file
    /// lock around a read-only repository operation when `self.root` exists.
    pub(crate) fn with_shared_lock<T, F>(&self, op: F) -> Result<T, BuilderError>
    where
        F: FnOnce() -> Result<T, BuilderError>,
    {
        if !self.root.exists() {
            let in_process = repository_lock_for(&self.root);
            let _mem_guard = in_process.read().unwrap_or_else(|p| p.into_inner());
            return op();
        }
        let in_process = repository_lock_for(&self.root);
        let _mem_guard = in_process.read().unwrap_or_else(|p| p.into_inner());
        let _file_guard = FileLockGuard::acquire_shared(&self.lock_file_path())?;
        op()
    }

    pub fn save(&self, envelope: &NativeSaveEnvelope) -> Result<(), BuilderError> {
        let id = sanitize_id(&envelope.character.id)?;
        let bytes = serde_json::to_vec_pretty(envelope)?;
        self.with_exclusive_lock(|| {
            let final_path = self.path_for(&id)?;
            if final_path.exists() {
                // Push the previous version onto the undo stack atomically before replacing
                // the live file so a crash never leaves the character missing.
                let existing = fs::read(&final_path)?;
                let history = self.character_history_dir(&id);
                fs::create_dir_all(&history)?;
                let next = self.next_history_index(&history)?;
                write_file_atomic(&history.join(format!("{next:06}.json")), &existing)?;
            }
            write_file_atomic(&final_path, &bytes)?;
            // A fresh write invalidates any redo history.
            let redo = self.character_redo_dir(&id);
            if redo.exists() {
                let _ = fs::remove_dir_all(&redo);
            }
            Ok(())
        })
    }

    /// Rolling replacement for the static workbench. No history or backup copy.
    pub fn replace_current(&self, envelope: &NativeSaveEnvelope) -> Result<(), BuilderError> {
        let mut projected = envelope.clone();
        projected
            .character
            .refresh_build_projection()
            .map_err(|e| BuilderError::DerivedUnavailable(e.to_string()))?;
        let id = sanitize_id(&projected.character.id)?;
        let bytes = serde_json::to_vec_pretty(&projected)?;
        self.with_exclusive_lock(|| {
            let path = self.path_for(&id)?;
            write_file_atomic(&path, &bytes)?;
            Ok(())
        })
    }

    pub(crate) fn load_unlocked(&self, id: &str) -> Result<NativeSaveEnvelope, BuilderError> {
        let path = self.path_for(id)?;
        if !path.exists() {
            return Err(BuilderError::NotFound(id.to_string()));
        }
        let bytes = fs::read(path)?;
        parse_current_envelope_bytes(&bytes)
    }

    pub fn load(&self, id: &str) -> Result<NativeSaveEnvelope, BuilderError> {
        if self.live_path.is_none() && !self.root.exists() {
            let _ = sanitize_id(id)?;
            return Err(BuilderError::NotFound(id.to_string()));
        }
        self.with_shared_lock(|| self.load_unlocked(id))
    }

    /// Read the raw on-disk JSON bytes for `id` under the repository's shared lock.
    ///
    /// Pure inversion-of-control hook enabling external migration crates to inspect
    /// or upcast legacy saves while keeping `pcgen-builder` strictly current-schema.
    pub fn read_raw_bytes(&self, id: &str) -> Result<Vec<u8>, BuilderError> {
        if self.live_path.is_none() && !self.root.exists() {
            let _ = sanitize_id(id)?;
            return Err(BuilderError::NotFound(id.to_string()));
        }
        self.with_shared_lock(|| {
            let path = self.path_for(id)?;
            if !path.exists() {
                return Err(BuilderError::NotFound(id.to_string()));
            }
            Ok(fs::read(path)?)
        })
    }

    /// Load character `id` by delegating raw save bytes to a caller-supplied `migrator`.
    pub fn load_with_migrator<F>(
        &self,
        id: &str,
        migrator: F,
    ) -> Result<NativeSaveEnvelope, BuilderError>
    where
        F: FnOnce(&[u8]) -> Result<NativeSaveEnvelope, BuilderError>,
    {
        let bytes = self.read_raw_bytes(id)?;
        migrator(&bytes)
    }

    /// Save `envelope` after computing minimal `required_extensions` strictly
    /// from external symbols referenced by `envelope.character`.
    pub fn save_with_extensions(
        &self,
        envelope: &NativeSaveEnvelope,
        mounted: &[ExtensionPackManifest],
    ) -> Result<NativeSaveEnvelope, BuilderError> {
        let pinned = envelope.clone().with_computed_extensions(mounted);
        self.save(&pinned)?;
        Ok(pinned)
    }

    /// Load a current-schema (`SAVE_SCHEMA`) save and verify extension pins against
    /// `mounted` manifests without stripping character data on missing extensions.
    pub fn load_with_extensions(
        &self,
        id: &str,
        mounted: &[ExtensionPackManifest],
    ) -> Result<SaveLoadOutcome, BuilderError> {
        let bytes = self.read_raw_bytes(id)?;
        load_current_and_verify_bytes(&bytes, mounted)
    }

    /// List character summaries by delegating each raw JSON file to a caller-supplied `migrator`.
    pub fn list_with_migrator<F>(
        &self,
        mut migrator: F,
    ) -> Result<Vec<CharacterSummary>, BuilderError>
    where
        F: FnMut(&[u8]) -> Result<NativeSaveEnvelope, BuilderError>,
    {
        if !self.root.exists() {
            return Ok(Vec::new());
        }
        let raw_files: Vec<Vec<u8>> = self.with_shared_lock(|| {
            let mut blobs = Vec::new();
            for entry in fs::read_dir(&self.root)? {
                let entry = entry?;
                let path = entry.path();
                if path.extension().and_then(|value| value.to_str()) != Some("json") {
                    continue;
                }
                if let Ok(bytes) = fs::read(&path) {
                    blobs.push(bytes);
                }
            }
            Ok(blobs)
        })?;
        let mut summaries = Vec::new();
        for bytes in raw_files {
            if let Ok(envelope) = migrator(&bytes) {
                summaries.push(summary(&envelope));
            }
        }
        summaries.sort_by(|left, right| {
            left.name
                .cmp(&right.name)
                .then_with(|| left.id.cmp(&right.id))
        });
        Ok(summaries)
    }

    pub fn list(&self) -> Result<Vec<CharacterSummary>, BuilderError> {
        self.list_with_migrator(parse_current_envelope_bytes)
    }

    pub fn delete(&self, id: &str) -> Result<(), BuilderError> {
        let sanitized = sanitize_id(id)?;
        if self.live_path.is_none() && !self.root.exists() {
            return Err(BuilderError::NotFound(id.to_string()));
        }
        self.with_exclusive_lock(|| {
            let path = self.path_for(&sanitized)?;
            if !path.exists() {
                return Err(BuilderError::NotFound(id.to_string()));
            }
            fs::remove_file(path)?;
            let history = self.character_history_dir(&sanitized);
            if history.exists() {
                let _ = fs::remove_dir_all(history);
            }
            let redo = self.character_redo_dir(&sanitized);
            if redo.exists() {
                let _ = fs::remove_dir_all(redo);
            }
            Ok(())
        })
    }

    pub(crate) fn path_for(&self, id: &str) -> Result<PathBuf, BuilderError> {
        if let Some(path) = &self.live_path {
            return Ok(path.clone());
        }
        Ok(self.root.join(format!("{}.json", sanitize_id(id)?)))
    }
}

/// Build a list summary for a native save envelope.
pub fn summary(envelope: &NativeSaveEnvelope) -> CharacterSummary {
    let total_level = envelope.character.total_level();
    let mut class_ids: Vec<String> = Vec::new();
    for entry in &envelope.character.class_levels() {
        if !class_ids
            .iter()
            .any(|id| id.eq_ignore_ascii_case(&entry.class_id))
        {
            class_ids.push(entry.class_id.clone());
        }
    }
    CharacterSummary {
        id: envelope.character.id.clone(),
        name: envelope.character.name.clone(),
        race_id: envelope.character.race_id.clone(),
        total_level,
        rules_fingerprint: envelope.rules_fingerprint.clone(),
        class_ids,
    }
}

/// Sanitize a character id for use as a file name.
pub fn sanitize_id(value: &str) -> Result<String, BuilderError> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(BuilderError::InvalidId("empty".to_string()));
    }
    let sanitized: String = trimmed
        .chars()
        .map(|character| {
            if character.is_ascii_alphanumeric()
                || character == '-'
                || character == '_'
                || character == '.'
            {
                character
            } else {
                '_'
            }
        })
        .collect();
    if sanitized == "."
        || sanitized == ".."
        || sanitized.starts_with('.')
        || sanitized.ends_with(".redo")
    {
        return Err(BuilderError::InvalidId(trimmed.to_string()));
    }
    Ok(sanitized)
}

#[cfg(test)]
mod tests {
    use super::*;
    use pcgen_import::PcgClassLevel as DraftClassLevel;
    use std::sync::atomic::AtomicU64;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_root() -> PathBuf {
        static TEST_SEQ: AtomicU64 = AtomicU64::new(1);
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_nanos())
            .unwrap_or(0);
        let seq = TEST_SEQ.fetch_add(1, Ordering::Relaxed);
        std::env::temp_dir().join(format!(
            "pcgen-builder-test-{stamp}-{}-{seq}",
            std::process::id()
        ))
    }

    fn sample_character(id: &str, name: &str, level: u32) -> CharacterDraft {
        CharacterDraft {
            id: id.to_string(),
            name: name.to_string(),
            race_id: "Human".to_string(),
            advancement: pcgen_import::advancement_from_class_levels(&[DraftClassLevel {
                class_id: "Fighter".to_string(),
                level,
                hit_points_gained: 0,
                hit_points_by_level: Vec::new(),
                experience_gained: 0,
            }]),
            ..CharacterDraft::default()
        }
    }

    #[test]
    fn save_load_round_trip() {
        let root = temp_root();
        let repository = CharacterRepository::new(&root);
        let envelope = NativeSaveEnvelope::new(
            sample_character("hero-1", "Hero", 3),
            "fingerprint-a",
            Some("data-ref".to_string()),
        );
        repository.save(&envelope).unwrap();
        let loaded = repository.load("hero-1").unwrap();
        assert_eq!(loaded, envelope);
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn live_path_pins_the_file_name_and_keeps_undo_history() {
        let root = temp_root();
        let pinned = root.join("m9-smoke-character.json");
        let repository = CharacterRepository::new(&root).with_live_path(&pinned);

        repository
            .save(&NativeSaveEnvelope::new(
                sample_character("hero", "Hero", 1),
                "fp",
                None,
            ))
            .unwrap();
        assert!(pinned.exists(), "pinned path should be written");
        assert!(
            !root.join("hero.json").exists(),
            "canonical id file must not be created when a live path is pinned"
        );
        assert_eq!(
            repository.load("hero").unwrap().character.total_level(),
            1,
            "load must read the pinned file"
        );

        repository
            .save(&NativeSaveEnvelope::new(
                sample_character("hero", "Hero", 2),
                "fp",
                None,
            ))
            .unwrap();
        assert_eq!(repository.load("hero").unwrap().character.total_level(), 2);
        assert!(repository.can_undo("hero").unwrap());

        let restored = repository.undo("hero").unwrap();
        assert_eq!(restored.character.total_level(), 1);
        assert_eq!(repository.load("hero").unwrap().character.total_level(), 1);
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn undo_restores_previous_version() {
        let root = temp_root();
        let repository = CharacterRepository::new(&root);
        repository
            .save(&NativeSaveEnvelope::new(
                sample_character("hero", "Hero", 1),
                "fp",
                None,
            ))
            .unwrap();
        assert!(!repository.can_undo("hero").unwrap());

        repository
            .save(&NativeSaveEnvelope::new(
                sample_character("hero", "Hero", 2),
                "fp",
                None,
            ))
            .unwrap();
        assert!(repository.can_undo("hero").unwrap());
        assert_eq!(repository.load("hero").unwrap().character.total_level(), 2);

        let restored = repository.undo("hero").unwrap();
        assert_eq!(restored.character.total_level(), 1);
        assert_eq!(repository.load("hero").unwrap().character.total_level(), 1);
        assert!(!repository.can_undo("hero").unwrap());
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn undo_walks_back_multiple_steps() {
        let root = temp_root();
        let repository = CharacterRepository::new(&root);
        for level in 1..=4 {
            repository
                .save(&NativeSaveEnvelope::new(
                    sample_character("hero", "Hero", level),
                    "fp",
                    None,
                ))
                .unwrap();
        }
        assert_eq!(repository.history_depth("hero").unwrap(), 3);
        for expected in [3, 2, 1] {
            repository.undo("hero").unwrap();
            assert_eq!(
                repository.load("hero").unwrap().character.total_level(),
                expected
            );
        }
        assert_eq!(repository.history_depth("hero").unwrap(), 0);
        assert!(matches!(
            repository.undo("hero"),
            Err(BuilderError::NotFound(_))
        ));
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn undo_then_redo_round_trips() {
        let root = temp_root();
        let repository = CharacterRepository::new(&root);
        for level in 1..=3 {
            repository
                .save(&NativeSaveEnvelope::new(
                    sample_character("hero", "Hero", level),
                    "fp",
                    None,
                ))
                .unwrap();
        }
        assert_eq!(repository.load("hero").unwrap().character.total_level(), 3);
        assert_eq!(repository.redo_depth("hero").unwrap(), 0);

        repository.undo("hero").unwrap();
        assert_eq!(repository.load("hero").unwrap().character.total_level(), 2);
        assert!(repository.can_redo("hero").unwrap());
        assert_eq!(repository.redo_depth("hero").unwrap(), 1);

        repository.redo("hero").unwrap();
        assert_eq!(repository.load("hero").unwrap().character.total_level(), 3);
        assert!(!repository.can_redo("hero").unwrap());

        repository.undo("hero").unwrap();
        assert!(repository.can_redo("hero").unwrap());
        repository
            .save(&NativeSaveEnvelope::new(
                sample_character("hero", "Hero", 5),
                "fp",
                None,
            ))
            .unwrap();
        assert!(!repository.can_redo("hero").unwrap());
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn history_lists_versions_and_restore_jumps() {
        let root = temp_root();
        let repository = CharacterRepository::new(&root);
        for level in 1..=4 {
            repository
                .save(&NativeSaveEnvelope::new(
                    sample_character("hero", "Hero", level),
                    "fp",
                    None,
                ))
                .unwrap();
        }
        let versions = repository.history("hero").unwrap();
        assert_eq!(versions.len(), 3);
        assert_eq!(versions[0].total_level, 1);
        assert_eq!(versions[2].total_level, 3);
        assert_eq!(versions[2].stack, "undo");

        let restored = repository.restore_version("hero", 1).unwrap();
        assert_eq!(restored.character.total_level(), 1);
        assert_eq!(repository.load("hero").unwrap().character.total_level(), 1);
        assert!(repository
            .history("hero")
            .unwrap()
            .iter()
            .any(|version| version.total_level == 4));
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn history_summarizes_against_live_version() {
        let root = temp_root();
        let repository = CharacterRepository::new(&root);
        for level in 1..=3 {
            repository
                .save(&NativeSaveEnvelope::new(
                    sample_character("hero", "Hero", level),
                    "fp",
                    None,
                ))
                .unwrap();
        }
        let versions = repository.history("hero").unwrap();
        let second = versions.iter().find(|v| v.total_level == 2).unwrap();
        assert_eq!(second.summary.level_delta, -1);
        assert!(!second.summary.is_empty());
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn history_summary_lists_ability_changes() {
        let root = temp_root();
        let repository = CharacterRepository::new(&root);
        repository
            .save(&NativeSaveEnvelope::new(
                sample_character("hero", "Hero", 1),
                "fp",
                None,
            ))
            .unwrap();
        let mut with_feat = sample_character("hero", "Hero", 1);
        with_feat
            .abilities
            .push(("FEAT".to_string(), "Power Attack".to_string()));
        repository
            .save(&NativeSaveEnvelope::new(with_feat, "fp", None))
            .unwrap();

        let versions = repository.history("hero").unwrap();
        assert_eq!(versions.len(), 1);
        let summary = &versions[0].summary;
        assert_eq!(
            summary.abilities_added,
            vec!["FEAT: Power Attack".to_string()]
        );
        assert!(summary.abilities_removed.is_empty());
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn undo_without_history_is_not_found() {
        let root = temp_root();
        let repository = CharacterRepository::new(&root);
        repository
            .save(&NativeSaveEnvelope::new(
                sample_character("hero", "Hero", 1),
                "fp",
                None,
            ))
            .unwrap();
        assert!(matches!(
            repository.undo("hero"),
            Err(BuilderError::NotFound(_))
        ));
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn list_returns_summaries() {
        let root = temp_root();
        let repository = CharacterRepository::new(&root);
        repository
            .save(&NativeSaveEnvelope::new(
                sample_character("beta", "Beta", 2),
                "fp",
                None,
            ))
            .unwrap();
        repository
            .save(&NativeSaveEnvelope::new(
                sample_character("alpha", "Alpha", 5),
                "fp",
                None,
            ))
            .unwrap();
        let summaries = repository.list().unwrap();
        assert_eq!(summaries.len(), 2);
        assert_eq!(summaries[0].name, "Alpha");
        assert_eq!(summaries[0].total_level, 5);
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn delete_removes_character() {
        let root = temp_root();
        let repository = CharacterRepository::new(&root);
        let envelope = NativeSaveEnvelope::new(sample_character("gone", "Gone", 1), "fp", None);
        repository.save(&envelope).unwrap();
        repository.delete("gone").unwrap();
        assert!(matches!(
            repository.load("gone"),
            Err(BuilderError::NotFound(_))
        ));
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn rejects_newer_schema() {
        let root = temp_root();
        fs::create_dir_all(&root).unwrap();
        let payload = serde_json::json!({
            "schema": SAVE_SCHEMA + 1,
            "application_version": "future",
            "rules_fingerprint": "fp",
            "data_ref": null,
            "character": sample_character("future", "Future", 1),
        });
        fs::write(
            root.join("future.json"),
            serde_json::to_vec(&payload).unwrap(),
        )
        .unwrap();
        let repository = CharacterRepository::new(&root);
        assert!(matches!(
            repository.load("future"),
            Err(BuilderError::UnsupportedSchema { .. })
        ));
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn rejects_legacy_schema_and_supports_external_migrator_hook() {
        let guard = TempRootGuard(temp_root());
        let root = &guard.0;
        if let Err(err) = fs::create_dir_all(root) {
            panic!("failed creating temp root: {err}");
        }
        let payload = serde_json::json!({
            "schema": SAVE_SCHEMA - 1,
            "application_version": "0.1.0",
            "rules_fingerprint": "fp-legacy",
            "data_ref": null,
            "character": sample_character("legacy", "Legacy Hero", 2),
        });
        let raw_bytes = match serde_json::to_vec(&payload) {
            Ok(bytes) => bytes,
            Err(err) => panic!("failed serializing legacy payload: {err}"),
        };
        if let Err(err) = fs::write(root.join("legacy.json"), &raw_bytes) {
            panic!("failed writing legacy save: {err}");
        }
        let repository = CharacterRepository::new(root);
        assert!(matches!(
            repository.load("legacy"),
            Err(BuilderError::LegacySchemaRequiresMigration { found, expected })
                if found == SAVE_SCHEMA - 1 && expected == SAVE_SCHEMA
        ));
        let loaded = match repository.load_with_migrator("legacy", |bytes| {
            let mut val: serde_json::Value = serde_json::from_slice(bytes)?;
            val["schema"] = serde_json::json!(SAVE_SCHEMA);
            let upgraded = serde_json::to_vec(&val)?;
            parse_current_envelope_bytes(&upgraded)
        }) {
            Ok(env) => env,
            Err(err) => panic!("load_with_migrator failed: {err}"),
        };
        assert_eq!(loaded.schema, SAVE_SCHEMA);
        assert_eq!(loaded.character.name, "Legacy Hero");
    }

    #[test]
    fn sanitizes_ids() {
        assert_eq!(sanitize_id("hello world").unwrap(), "hello_world");
        assert!(sanitize_id("").is_err());
        assert!(sanitize_id("..").is_err());
        assert!(sanitize_id(".hidden").is_err());
        assert!(sanitize_id("hero.redo").is_err());
    }

    #[test]
    fn peek_undo_and_peek_redo_do_not_mutate_disk() {
        let root = temp_root();
        let repository = CharacterRepository::new(&root);
        for level in 1..=2 {
            repository
                .save(&NativeSaveEnvelope::new(
                    sample_character("hero", "Hero", level),
                    "fp",
                    None,
                ))
                .unwrap();
        }
        let preview_undo = repository.peek_undo("hero").unwrap();
        assert_eq!(preview_undo.character.total_level(), 1);
        assert_eq!(repository.load("hero").unwrap().character.total_level(), 2);
        assert_eq!(repository.history_depth("hero").unwrap(), 1);
        assert_eq!(repository.redo_depth("hero").unwrap(), 0);

        repository.undo("hero").unwrap();
        let preview_redo = repository.peek_redo("hero").unwrap();
        assert_eq!(preview_redo.character.total_level(), 2);
        assert_eq!(repository.load("hero").unwrap().character.total_level(), 1);
        assert_eq!(repository.redo_depth("hero").unwrap(), 1);
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn delete_removes_undo_and_redo_history() {
        let root = temp_root();
        let repository = CharacterRepository::new(&root);
        for level in 1..=3 {
            repository
                .save(&NativeSaveEnvelope::new(
                    sample_character("hero", "Hero", level),
                    "fp",
                    None,
                ))
                .unwrap();
        }
        repository.undo("hero").unwrap();
        assert!(repository.history_depth("hero").unwrap() > 0);
        assert!(repository.redo_depth("hero").unwrap() > 0);

        repository.delete("hero").unwrap();
        assert_eq!(repository.history_depth("hero").unwrap(), 0);
        assert_eq!(repository.redo_depth("hero").unwrap(), 0);
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn concurrent_saves_are_serialized_and_never_corrupt() {
        let root = temp_root();
        let mut handles = Vec::new();
        for thread_id in 0..4u32 {
            let root = root.clone();
            handles.push(std::thread::spawn(move || {
                let repo = CharacterRepository::new(&root);
                for step in 1..=5u32 {
                    let env = NativeSaveEnvelope::new(
                        sample_character("shared", &format!("T{thread_id}-{step}"), step),
                        "fp",
                        None,
                    );
                    repo.save(&env).unwrap();
                }
            }));
        }
        for handle in handles {
            handle.join().unwrap();
        }
        let repo = CharacterRepository::new(&root);
        let loaded = repo.load("shared").unwrap();
        assert_eq!(loaded.character.id, "shared");
        assert_eq!(repo.history_depth("shared").unwrap(), 19);
        let _ = fs::remove_dir_all(root);
    }

    struct TempRootGuard(PathBuf);

    impl Drop for TempRootGuard {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn spawn_lock_helper(
        root: &Path,
        mode: &str,
        worker_id: u32,
        steps: u32,
    ) -> std::process::Child {
        let exe = std::env::current_exe().expect("resolve current test executable");
        std::process::Command::new(exe)
            .args([
                "--exact",
                "repository::tests::cross_process_lock_worker_helper",
                "--nocapture",
                "--test-threads=1",
            ])
            .env("PCGEN_BUILDER_LOCK_HELPER_ROOT", root)
            .env("PCGEN_BUILDER_LOCK_HELPER_MODE", mode)
            .env("PCGEN_BUILDER_LOCK_HELPER_WORKER", worker_id.to_string())
            .env("PCGEN_BUILDER_LOCK_HELPER_STEPS", steps.to_string())
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .expect("spawn cross-process lock helper")
    }

    fn wait_for_stdout_marker(
        stdout: &mut std::io::BufReader<std::process::ChildStdout>,
        marker: &str,
    ) {
        use std::io::BufRead;
        let mut line = String::new();
        loop {
            line.clear();
            let read = stdout
                .read_line(&mut line)
                .expect("read helper stdout line");
            assert!(read > 0, "helper exited before printing {marker:?}");
            if line.contains(marker) {
                return;
            }
        }
    }

    struct ChildGuard(Option<std::process::Child>);

    impl ChildGuard {
        fn new(child: std::process::Child) -> Self {
            Self(Some(child))
        }

        fn child_mut(&mut self) -> &mut std::process::Child {
            self.0.as_mut().expect("child already waited")
        }

        fn wait(mut self) -> std::process::ExitStatus {
            self.0
                .take()
                .expect("child already waited")
                .wait()
                .expect("wait on child")
        }
    }

    impl Drop for ChildGuard {
        fn drop(&mut self) {
            if let Some(mut child) = self.0.take() {
                let _ = child.kill();
                let _ = child.wait();
            }
        }
    }

    fn assert_lock_available(root: &Path) {
        let lock_path = root.join(REPOSITORY_LOCK_FILE);
        let file = fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(&lock_path)
            .expect("open repository lock file");
        file.try_lock()
            .expect("repository lock should be released after operation completes");
        file.unlock().expect("unlock probe lock");
    }

    #[test]
    fn cross_process_lock_worker_helper() {
        use std::io::{BufRead, Write};

        let Some(root) = std::env::var_os("PCGEN_BUILDER_LOCK_HELPER_ROOT") else {
            return;
        };
        let root = PathBuf::from(root);
        let mode = std::env::var("PCGEN_BUILDER_LOCK_HELPER_MODE").unwrap_or_default();
        match mode.as_str() {
            "hold-exclusive" => {
                fs::create_dir_all(&root).unwrap();
                let _guard =
                    FileLockGuard::acquire_exclusive(&root.join(REPOSITORY_LOCK_FILE)).unwrap();
                println!("\nPCGEN_LOCK_HELD");
                std::io::stdout().flush().unwrap();
                let mut line = String::new();
                let _ = std::io::stdin().lock().read_line(&mut line);
            }
            "hold-shared" => {
                fs::create_dir_all(&root).unwrap();
                let _guard =
                    FileLockGuard::acquire_shared(&root.join(REPOSITORY_LOCK_FILE)).unwrap();
                println!("\nPCGEN_LOCK_HELD");
                std::io::stdout().flush().unwrap();
                let mut line = String::new();
                let _ = std::io::stdin().lock().read_line(&mut line);
            }
            "contend" => {
                let worker = std::env::var("PCGEN_BUILDER_LOCK_HELPER_WORKER")
                    .ok()
                    .and_then(|v| v.parse::<u32>().ok())
                    .unwrap_or(0);
                let steps = std::env::var("PCGEN_BUILDER_LOCK_HELPER_STEPS")
                    .ok()
                    .and_then(|v| v.parse::<u32>().ok())
                    .unwrap_or(5);
                let repo = CharacterRepository::new(&root);
                for step in 1..=steps {
                    let env = NativeSaveEnvelope::new(
                        sample_character("shared", &format!("P{worker}-{step}"), step),
                        "fp",
                        None,
                    );
                    repo.save(&env).unwrap();
                }
            }
            other => panic!("unexpected lock helper mode: {other:?}"),
        }
    }

    #[test]
    fn cross_process_exclusive_lock_blocks_other_process_until_released() {
        use std::io::Write;
        use std::sync::atomic::AtomicBool;
        use std::time::Duration;

        let guard = TempRootGuard(temp_root());
        let root = guard.0.clone();
        let repo = CharacterRepository::new(&root);
        repo.save(&NativeSaveEnvelope::new(
            sample_character("hero", "Hero V1", 1),
            "fp",
            None,
        ))
        .unwrap();
        assert_lock_available(&root);

        let mut child = ChildGuard::new(spawn_lock_helper(&root, "hold-exclusive", 0, 0));
        let mut child_stdout = std::io::BufReader::new(child.child_mut().stdout.take().unwrap());
        wait_for_stdout_marker(&mut child_stdout, "PCGEN_LOCK_HELD");

        let probe = fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(root.join(REPOSITORY_LOCK_FILE))
            .unwrap();
        assert!(matches!(
            probe.try_lock(),
            Err(fs::TryLockError::WouldBlock)
        ));
        drop(probe);

        let write_done = Arc::new(AtomicBool::new(false));
        let read_done = Arc::new(AtomicBool::new(false));
        let write_flag = write_done.clone();
        let read_flag = read_done.clone();
        let writer_root = root.clone();
        let reader_root = root.clone();

        let writer = std::thread::spawn(move || {
            let repo = CharacterRepository::new(&writer_root);
            repo.save(&NativeSaveEnvelope::new(
                sample_character("hero", "Hero V2", 2),
                "fp",
                None,
            ))
            .unwrap();
            write_flag.store(true, Ordering::Release);
        });
        let reader = std::thread::spawn(move || {
            let repo = CharacterRepository::new(&reader_root);
            let loaded = repo.load("hero").unwrap();
            read_flag.store(true, Ordering::Release);
            loaded
        });

        std::thread::sleep(Duration::from_millis(60));
        assert!(
            !write_done.load(Ordering::Acquire),
            "save() must block while another process holds the exclusive flock"
        );
        assert!(
            !read_done.load(Ordering::Acquire),
            "load() must block while another process holds the exclusive flock"
        );

        {
            let mut stdin = child.child_mut().stdin.take().unwrap();
            writeln!(stdin, "RELEASE").unwrap();
        }
        let status = child.wait();
        assert!(status.success(), "lock helper failed: {status}");

        writer.join().unwrap();
        let _ = reader.join().unwrap();
        assert!(write_done.load(Ordering::Acquire));
        assert!(read_done.load(Ordering::Acquire));
        assert_eq!(repo.load("hero").unwrap().character.total_level(), 2);
        assert_eq!(repo.history_depth("hero").unwrap(), 1);
        assert_lock_available(&root);
    }

    #[test]
    fn cross_process_shared_lock_allows_readers_and_blocks_writer() {
        use std::io::Write;
        use std::sync::atomic::AtomicBool;
        use std::time::Duration;

        let guard = TempRootGuard(temp_root());
        let root = guard.0.clone();
        let repo = CharacterRepository::new(&root);
        repo.save(&NativeSaveEnvelope::new(
            sample_character("hero", "Hero V1", 1),
            "fp",
            None,
        ))
        .unwrap();

        let mut child = ChildGuard::new(spawn_lock_helper(&root, "hold-shared", 0, 0));
        let mut child_stdout = std::io::BufReader::new(child.child_mut().stdout.take().unwrap());
        wait_for_stdout_marker(&mut child_stdout, "PCGEN_LOCK_HELD");

        assert_eq!(repo.load("hero").unwrap().character.total_level(), 1);
        assert_eq!(repo.list().unwrap().len(), 1);

        let write_done = Arc::new(AtomicBool::new(false));
        let write_flag = write_done.clone();
        let writer_root = root.clone();
        let writer = std::thread::spawn(move || {
            let repo = CharacterRepository::new(&writer_root);
            repo.save(&NativeSaveEnvelope::new(
                sample_character("hero", "Hero V2", 2),
                "fp",
                None,
            ))
            .unwrap();
            write_flag.store(true, Ordering::Release);
        });

        std::thread::sleep(Duration::from_millis(60));
        assert!(
            !write_done.load(Ordering::Acquire),
            "save() must block while another process holds a shared flock"
        );

        {
            let mut stdin = child.child_mut().stdin.take().unwrap();
            writeln!(stdin, "RELEASE").unwrap();
        }
        let status = child.wait();
        assert!(status.success(), "lock helper failed: {status}");

        writer.join().unwrap();
        assert_eq!(repo.load("hero").unwrap().character.total_level(), 2);
        assert_eq!(repo.history_depth("hero").unwrap(), 1);
        assert_lock_available(&root);
    }

    #[test]
    fn cross_process_concurrent_saves_are_serialized_without_data_loss() {
        let guard = TempRootGuard(temp_root());
        let root = guard.0.clone();
        let steps_per_worker = 8u32;
        let child_workers = 3u32;

        let mut children: Vec<std::process::Child> = (1..=child_workers)
            .map(|worker| spawn_lock_helper(&root, "contend", worker, steps_per_worker))
            .collect();

        let repo = CharacterRepository::new(&root);
        for step in 1..=steps_per_worker {
            let env = NativeSaveEnvelope::new(
                sample_character("shared", &format!("Parent-{step}"), step),
                "fp",
                None,
            );
            repo.save(&env).unwrap();
        }

        for child in children.drain(..) {
            let output = child.wait_with_output().unwrap();
            assert!(
                output.status.success(),
                "child worker failed ({}): {}",
                output.status,
                String::from_utf8_lossy(&output.stderr)
            );
        }

        let total_saves = (child_workers + 1) * steps_per_worker;
        let loaded = repo.load("shared").unwrap();
        assert_eq!(loaded.character.id, "shared");
        assert_eq!(
            repo.history_depth("shared").unwrap(),
            (total_saves - 1) as usize
        );
        let summaries = repo.list().unwrap();
        assert_eq!(summaries.len(), 1);
        assert_eq!(summaries[0].id, "shared");
        for dir in [&root, &root.join(".history").join("shared")] {
            for entry in fs::read_dir(dir).unwrap() {
                let name = entry.unwrap().file_name().to_string_lossy().into_owned();
                assert!(
                    !name.ends_with(".tmp"),
                    "leftover atomic temp file found: {name}"
                );
            }
        }
        assert_lock_available(&root);
    }

    #[test]
    fn multi_handle_operations_and_error_paths_preserve_cleanup() {
        let guard = TempRootGuard(temp_root());
        let root = guard.0.clone();
        let repo_a = CharacterRepository::new(&root);
        let repo_b = CharacterRepository::new(&root);

        assert!(repo_a.list().unwrap().is_empty());
        assert!(matches!(
            repo_a.load("missing"),
            Err(BuilderError::NotFound(_))
        ));
        assert!(repo_a.history("missing").unwrap().is_empty());
        assert_eq!(repo_a.history_depth("missing").unwrap(), 0);
        assert_eq!(repo_a.redo_depth("missing").unwrap(), 0);
        assert!(matches!(
            repo_a.delete("missing"),
            Err(BuilderError::NotFound(_))
        ));
        assert!(
            !root.exists(),
            "missing/read operations should not create a nonexistent repository root"
        );

        repo_a
            .save(&NativeSaveEnvelope::new(
                sample_character("hero", "Hero V1", 1),
                "fp",
                None,
            ))
            .unwrap();
        repo_b
            .save(&NativeSaveEnvelope::new(
                sample_character("hero", "Hero V2", 2),
                "fp",
                None,
            ))
            .unwrap();
        assert_eq!(repo_a.history("hero").unwrap().len(), 1);
        assert_eq!(repo_b.peek_undo("hero").unwrap().character.total_level(), 1);

        assert!(matches!(
            repo_a.undo("missing"),
            Err(BuilderError::NotFound(_))
        ));
        assert_lock_available(&root);
        assert!(matches!(
            repo_b.redo("hero"),
            Err(BuilderError::NotFound(_))
        ));
        assert_lock_available(&root);
        assert!(matches!(
            repo_a.delete("missing"),
            Err(BuilderError::NotFound(_))
        ));
        assert_lock_available(&root);
        assert!(matches!(
            repo_b.restore_version("hero", 99),
            Err(BuilderError::NotFound(_))
        ));
        assert_lock_available(&root);
        assert!(matches!(
            repo_a.save(&NativeSaveEnvelope::new(
                sample_character("", "Bad", 1),
                "fp",
                None
            )),
            Err(BuilderError::InvalidId(_))
        ));
        assert_lock_available(&root);
    }
}
