//! Application service layer for native character storage.
//!
//! The builder crate sits between `pcgen-engine-core` and the CLI/Web front ends.
//! It owns the native save envelope and a small file-based character
//! repository; creation / level-up workflows will live here as M9 progresses.

pub mod creation;
pub mod point_buy;

pub use creation::{
    apply_level_up, create_draft, create_draft_with_engine, equipment_cost, level_up_draft,
    preview_level_up, starting_gold_for_class, CreateRequest, CreateSpell, LevelUpLane,
    LevelUpRequest,
};
// `BundleReport`, `validate_bundle` and `validate_bundle_fingerprint` live in
// this module and are exported at the crate root by virtue of being `pub`.

use pcgen_engine_core::CharacterDraft;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock, RwLock};
use thiserror::Error;

static TEMP_SEQ: AtomicU64 = AtomicU64::new(1);
const REPOSITORY_LOCK_FILE: &str = ".repository.lock";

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

fn write_file_atomic(target: &Path, bytes: &[u8]) -> Result<(), BuilderError> {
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

/// Current native save schema.
pub const SAVE_SCHEMA: u32 = 2;
/// Application version written into new envelopes.
pub const APPLICATION_VERSION: &str = env!("CARGO_PKG_VERSION");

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
    pub character: CharacterDraft,
}

impl NativeSaveEnvelope {
    pub fn new(
        character: CharacterDraft,
        rules_fingerprint: impl Into<String>,
        data_ref: Option<String>,
    ) -> Self {
        Self {
            schema: SAVE_SCHEMA,
            application_version: APPLICATION_VERSION.to_string(),
            rules_fingerprint: rules_fingerprint.into(),
            data_ref,
            pcc: None,
            character,
        }
    }

    pub fn with_pcc(mut self, pcc: Option<String>) -> Self {
        self.pcc = pcc;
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

#[derive(Debug, Error)]
pub enum BuilderError {
    #[error("derived values unavailable: {0}")]
    DerivedUnavailable(String),
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
    #[error("json: {0}")]
    Json(#[from] serde_json::Error),
    #[error("unsupported save schema {found} (current {max})")]
    UnsupportedSchema { found: u32, max: u32 },
    #[error("invalid character id: {0}")]
    InvalidId(String),
    #[error("character not found: {0}")]
    NotFound(String),
    #[error("invalid point buy: {0}")]
    InvalidPointBuy(String),
    #[error("unknown race: {0}")]
    UnknownRace(String),
    #[error("unknown class: {0}")]
    UnknownClass(String),
    #[error("invalid level: {0}")]
    InvalidLevel(u32),
    #[error("invalid ability score: {0}")]
    InvalidAbilityScore(String),
    #[error("invalid skill rank: {0}")]
    InvalidSkillRank(String),
    #[error("unknown skill: {0}")]
    UnknownSkill(String),
    #[error("unknown ability category: {0}")]
    UnknownAbilityCategory(String),
    #[error("invalid ability: {0}")]
    InvalidAbility(String),
    #[error("unknown spell: {0}")]
    UnknownSpell(String),
    #[error("spell {0} is not on class {1}'s list")]
    SpellNotOnClassList(String, String),
    #[error("unknown equipment: {0}")]
    UnknownEquipment(String),
    #[error("unknown template: {0}")]
    UnknownTemplate(String),
    #[error("unknown variant: {0}")]
    UnknownVariant(String),
    #[error("invalid substitution level: {variant} for {class} level {level}")]
    InvalidSubstitutionLevel {
        class: String,
        level: u32,
        variant: String,
    },
    #[error("skill points exceeded: spent {spent:.2} > available {budget}")]
    SkillPointsExceeded { spent: f64, budget: u32 },
    #[error(
        "skill {skill} has {ranks:.1} ranks, over the maximum of {max:.1} \
         (SRD: max rank is character level + 3, or half that for a cross-class skill)"
    )]
    SkillRankExceeded { skill: String, ranks: f64, max: f64 },
    #[error("equipment budget exceeded: spent {spent:.2} > budget {budget:.2}")]
    EquipmentBudgetExceeded { spent: f64, budget: f64 },
}

/// Difference between a saved revision and the current live version.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct VersionSummary {
    /// Signed character-level difference (revision − current).
    pub level_delta: i64,
    /// Classes present in the revision but not in the current version.
    pub classes_removed: Vec<String>,
    /// Classes present in the current version but not in the revision.
    pub classes_added: Vec<String>,
    /// Templates present in the revision but not currently applied.
    pub templates_removed: Vec<String>,
    pub templates_added: Vec<String>,
    /// Ability entries present in the revision but not in the current version,
    /// formatted as `CATEGORY: key`.
    pub abilities_removed: Vec<String>,
    /// Ability entries present in the current version but not in the revision.
    pub abilities_added: Vec<String>,
}

impl VersionSummary {
    /// True when the revision differs from the current version at all.
    pub fn is_empty(&self) -> bool {
        self.level_delta == 0
            && self.classes_removed.is_empty()
            && self.classes_added.is_empty()
            && self.templates_removed.is_empty()
            && self.templates_added.is_empty()
            && self.abilities_added.is_empty()
            && self.abilities_removed.is_empty()
    }
}

/// One revision in a character's undo/redo history.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CharacterVersion {
    /// 1-based position from the oldest saved revision to the newest.
    pub index: usize,
    pub name: String,
    pub total_level: u32,
    /// Unix seconds when the snapshot was written.
    pub saved_at_unix: i64,
    /// Relative slot, e.g. `undo` or `redo`.
    pub stack: String,
    /// How this revision differs from the current live version.
    #[serde(default)]
    pub summary: VersionSummary,
}

/// Signed level difference, class/template/ability set changes between a
/// revision and the current version.
fn summarize(revision: &CharacterDraft, current: &CharacterDraft) -> VersionSummary {
    use std::collections::BTreeSet;

    let revision_classes: BTreeSet<String> = revision
        .class_levels()
        .iter()
        .map(|entry| entry.class_id.clone())
        .collect();
    let current_classes: BTreeSet<String> = current
        .class_levels()
        .iter()
        .map(|entry| entry.class_id.clone())
        .collect();
    let revision_templates: BTreeSet<String> = revision
        .templates
        .iter()
        .map(|value| value.to_ascii_lowercase())
        .collect();
    let current_templates: BTreeSet<String> = current
        .templates
        .iter()
        .map(|value| value.to_ascii_lowercase())
        .collect();

    let ability_set = |draft: &CharacterDraft| -> BTreeSet<String> {
        draft
            .abilities
            .iter()
            .map(|(category, key)| format!("{category}: {key}"))
            .collect()
    };
    let revision_abilities = ability_set(revision);
    let current_abilities = ability_set(current);

    VersionSummary {
        level_delta: revision.total_level() as i64 - current.total_level() as i64,
        classes_removed: revision_classes
            .difference(&current_classes)
            .cloned()
            .collect(),
        classes_added: current_classes
            .difference(&revision_classes)
            .cloned()
            .collect(),
        templates_removed: revision_templates
            .difference(&current_templates)
            .cloned()
            .collect(),
        templates_added: current_templates
            .difference(&revision_templates)
            .cloned()
            .collect(),
        abilities_removed: revision_abilities
            .difference(&current_abilities)
            .cloned()
            .collect(),
        abilities_added: current_abilities
            .difference(&revision_abilities)
            .cloned()
            .collect(),
    }
}

/// Validation result for a character bundle before importing it.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct BundleReport {
    /// Characters whose schema is newer than this build supports.
    pub unsupported: Vec<String>,
    /// Characters written with a different rules fingerprint.
    pub fingerprint_mismatch: Vec<String>,
    /// Characters whose recorded application version differs.
    pub version_mismatch: Vec<String>,
}

impl BundleReport {
    /// Human-readable warnings; empty when the bundle looks fully compatible.
    pub fn warnings(&self) -> Vec<String> {
        let mut warnings = Vec::new();
        if !self.unsupported.is_empty() {
            warnings.push(format!(
                "{} character(s) use an unsupported save schema: {}",
                self.unsupported.len(),
                self.unsupported.join(", ")
            ));
        }
        if !self.fingerprint_mismatch.is_empty() {
            warnings.push(format!(
                "{} character(s) were created with a different rules fingerprint: {}",
                self.fingerprint_mismatch.len(),
                self.fingerprint_mismatch.join(", ")
            ));
        }
        if !self.version_mismatch.is_empty() {
            warnings.push(format!(
                "{} character(s) were written by a different app version: {}",
                self.version_mismatch.len(),
                self.version_mismatch.join(", ")
            ));
        }
        warnings
    }

    pub fn is_compatible(&self) -> bool {
        self.unsupported.is_empty()
    }
}

/// Compare a bundle of characters against the current build's expectations.
pub fn validate_bundle(characters: &[NativeSaveEnvelope]) -> BundleReport {
    let mut report = BundleReport::default();
    for envelope in characters {
        let id = envelope.character.id.clone();
        if envelope.schema != SAVE_SCHEMA {
            report.unsupported.push(id.clone());
        }
        if envelope.application_version != APPLICATION_VERSION {
            report.version_mismatch.push(id.clone());
        }
    }
    report
}

/// Group a bundle's character ids by the rules fingerprint they were saved
/// with, so a caller can import only the group matching the active campaign.
pub fn group_by_fingerprint(characters: &[NativeSaveEnvelope]) -> BTreeMap<String, Vec<String>> {
    let mut groups: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for envelope in characters {
        groups
            .entry(envelope.rules_fingerprint.clone())
            .or_default()
            .push(envelope.character.id.clone());
    }
    groups
}

/// Keep only the characters whose rules fingerprint matches `fingerprint`.
pub fn filter_by_fingerprint(
    characters: Vec<NativeSaveEnvelope>,
    fingerprint: &str,
) -> Vec<NativeSaveEnvelope> {
    characters
        .into_iter()
        .filter(|envelope| envelope.rules_fingerprint == fingerprint)
        .collect()
}

/// Compare a bundle against a specific rules fingerprint and report mismatches.
pub fn validate_bundle_fingerprint(
    characters: &[NativeSaveEnvelope],
    fingerprint: &str,
) -> BundleReport {
    let mut report = validate_bundle(characters);
    for envelope in characters {
        if envelope.rules_fingerprint != fingerprint {
            report
                .fingerprint_mismatch
                .push(envelope.character.id.clone());
        }
    }
    report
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
    fn with_exclusive_lock<T, F>(&self, op: F) -> Result<T, BuilderError>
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
    fn with_shared_lock<T, F>(&self, op: F) -> Result<T, BuilderError>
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
            .map_err(BuilderError::DerivedUnavailable)?;
        let id = sanitize_id(&projected.character.id)?;
        let bytes = serde_json::to_vec_pretty(&projected)?;
        self.with_exclusive_lock(|| {
            let path = self.path_for(&id)?;
            write_file_atomic(&path, &bytes)?;
            Ok(())
        })
    }

    fn history_dir(&self) -> PathBuf {
        self.root.join(".history")
    }

    fn character_history_dir(&self, id: &str) -> PathBuf {
        self.history_dir().join(id)
    }

    fn character_redo_dir(&self, id: &str) -> PathBuf {
        self.history_dir().join(format!("{id}.redo"))
    }

    fn snapshot_entries(&self, dir: &Path) -> Result<Vec<PathBuf>, BuilderError> {
        if !dir.exists() {
            return Ok(Vec::new());
        }
        let mut entries: Vec<PathBuf> = fs::read_dir(dir)?
            .filter_map(|entry| entry.ok())
            .map(|entry| entry.path())
            .filter(|path| path.extension().and_then(|value| value.to_str()) == Some("json"))
            .collect();
        entries.sort();
        Ok(entries)
    }

    /// Write `bytes` as the live version atomically, saving the current one into
    /// `push_dir` when it exists.
    fn swap_live_version(
        &self,
        id: &str,
        bytes: &[u8],
        push_dir: Option<&Path>,
    ) -> Result<(), BuilderError> {
        let current = self.path_for(id)?;
        if let Some(dir) = push_dir {
            if current.exists() {
                let existing = fs::read(&current)?;
                fs::create_dir_all(dir)?;
                let next = self.next_history_index(dir)?;
                write_file_atomic(&dir.join(format!("{next:06}.json")), &existing)?;
            }
        }
        write_file_atomic(&current, bytes)?;
        Ok(())
    }

    fn next_history_index(&self, dir: &Path) -> Result<u32, BuilderError> {
        let mut highest = 0u32;
        for entry in fs::read_dir(dir)? {
            let entry = entry?;
            if let Some(stem) = entry.path().file_stem().and_then(|value| value.to_str()) {
                if let Ok(index) = stem.parse::<u32>() {
                    highest = highest.max(index);
                }
            }
        }
        Ok(highest + 1)
    }

    fn snapshot_meta(
        &self,
        path: &Path,
        index: usize,
        stack: &str,
        live: Option<&NativeSaveEnvelope>,
    ) -> Option<CharacterVersion> {
        let bytes = fs::read(path).ok()?;
        let envelope: NativeSaveEnvelope = serde_json::from_slice(&bytes).ok()?;
        let saved_at_unix = fs::metadata(path)
            .ok()
            .and_then(|meta| meta.modified().ok())
            .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|duration| duration.as_secs() as i64)
            .unwrap_or(0);
        let summary = live
            .map(|live| summarize(&envelope.character, &live.character))
            .unwrap_or_default();
        Some(CharacterVersion {
            index,
            name: envelope.character.name.clone(),
            total_level: envelope.character.total_level(),
            saved_at_unix,
            stack: stack.to_string(),
            summary,
        })
    }

    /// List the saved revisions available to `undo` and `redo`, oldest first.
    pub fn history(&self, id: &str) -> Result<Vec<CharacterVersion>, BuilderError> {
        let id = sanitize_id(id)?;
        if !self.root.exists() {
            return Ok(Vec::new());
        }
        self.with_shared_lock(|| {
            let live = self.load_unlocked(&id).ok();
            let mut versions = Vec::new();
            for (index, path) in self
                .snapshot_entries(&self.character_history_dir(&id))?
                .iter()
                .enumerate()
            {
                if let Some(version) = self.snapshot_meta(path, index + 1, "undo", live.as_ref()) {
                    versions.push(version);
                }
            }
            for (index, path) in self
                .snapshot_entries(&self.character_redo_dir(&id))?
                .iter()
                .enumerate()
            {
                if let Some(version) = self.snapshot_meta(path, index + 1, "redo", live.as_ref()) {
                    versions.push(version);
                }
            }
            Ok(versions)
        })
    }

    /// Restore the `index`-th revision of `id` (1-based, oldest first).
    ///
    /// The current live version is pushed onto the appropriate stack so the
    /// jump itself can be undone.
    pub fn restore_version(
        &self,
        id: &str,
        index: usize,
    ) -> Result<NativeSaveEnvelope, BuilderError> {
        let id = sanitize_id(id)?;
        if index == 0 || !self.root.exists() {
            return Err(BuilderError::NotFound(id));
        }
        self.with_exclusive_lock(|| {
            let undo_dir = self.character_history_dir(&id);
            let undo_entries = self.snapshot_entries(&undo_dir)?;
            let (source, push_dir) = if index <= undo_entries.len() {
                (undo_entries[index - 1].clone(), undo_dir.clone())
            } else {
                let redo_index = index - undo_entries.len();
                let redo_dir = self.character_redo_dir(&id);
                let redo_entries = self.snapshot_entries(&redo_dir)?;
                if redo_index > redo_entries.len() {
                    return Err(BuilderError::NotFound(id));
                }
                (redo_entries[redo_index - 1].clone(), redo_dir)
            };
            let bytes = fs::read(&source)?;
            let mut envelope: NativeSaveEnvelope = serde_json::from_slice(&bytes)?;
            envelope
                .character
                .refresh_build_projection()
                .map_err(BuilderError::DerivedUnavailable)?;
            self.swap_live_version(&id, &bytes, Some(&push_dir))?;
            fs::remove_file(&source)?;
            Ok(envelope)
        })
    }

    /// Number of saved revisions available to `undo` for `id`.
    pub fn history_depth(&self, id: &str) -> Result<usize, BuilderError> {
        let id = sanitize_id(id)?;
        if !self.root.exists() {
            return Ok(0);
        }
        self.with_shared_lock(|| {
            Ok(self
                .snapshot_entries(&self.character_history_dir(&id))?
                .len())
        })
    }

    /// True when a previous version of `id` is available for `undo`.
    pub fn can_undo(&self, id: &str) -> Result<bool, BuilderError> {
        Ok(self.history_depth(id)? > 0)
    }

    /// Inspect the next `undo` revision of `id` without modifying disk state.
    pub fn peek_undo(&self, id: &str) -> Result<NativeSaveEnvelope, BuilderError> {
        let id = sanitize_id(id)?;
        if !self.root.exists() {
            return Err(BuilderError::NotFound(id));
        }
        self.with_shared_lock(|| {
            let dir = self.character_history_dir(&id);
            let entries = self.snapshot_entries(&dir)?;
            let Some(backup) = entries.last() else {
                return Err(BuilderError::NotFound(id));
            };
            let previous_bytes = fs::read(backup)?;
            let mut envelope: NativeSaveEnvelope = serde_json::from_slice(&previous_bytes)?;
            envelope
                .character
                .refresh_build_projection()
                .map_err(BuilderError::DerivedUnavailable)?;
            Ok(envelope)
        })
    }

    /// Restore the previous saved revision of `id`.
    ///
    /// Each call pops the newest undo entry and records the version it replaced
    /// on the redo stack, so `redo` can step forward again.
    pub fn undo(&self, id: &str) -> Result<NativeSaveEnvelope, BuilderError> {
        let id = sanitize_id(id)?;
        if !self.root.exists() {
            return Err(BuilderError::NotFound(id));
        }
        self.with_exclusive_lock(|| {
            let dir = self.character_history_dir(&id);
            let entries = self.snapshot_entries(&dir)?;
            let Some(backup) = entries.last().cloned() else {
                return Err(BuilderError::NotFound(id));
            };
            let previous_bytes = fs::read(&backup)?;
            let mut envelope: NativeSaveEnvelope = serde_json::from_slice(&previous_bytes)?;
            envelope
                .character
                .refresh_build_projection()
                .map_err(BuilderError::DerivedUnavailable)?;
            let redo = self.character_redo_dir(&id);
            self.swap_live_version(&id, &previous_bytes, Some(&redo))?;
            fs::remove_file(&backup)?;
            Ok(envelope)
        })
    }

    /// True when a `redo` is available for `id`.
    pub fn can_redo(&self, id: &str) -> Result<bool, BuilderError> {
        Ok(self.redo_depth(id)? > 0)
    }

    /// Number of redo steps available for `id`.
    pub fn redo_depth(&self, id: &str) -> Result<usize, BuilderError> {
        let id = sanitize_id(id)?;
        if !self.root.exists() {
            return Ok(0);
        }
        self.with_shared_lock(|| Ok(self.snapshot_entries(&self.character_redo_dir(&id))?.len()))
    }

    /// Inspect the next `redo` revision of `id` without modifying disk state.
    pub fn peek_redo(&self, id: &str) -> Result<NativeSaveEnvelope, BuilderError> {
        let id = sanitize_id(id)?;
        if !self.root.exists() {
            return Err(BuilderError::NotFound(id));
        }
        self.with_shared_lock(|| {
            let redo = self.character_redo_dir(&id);
            let entries = self.snapshot_entries(&redo)?;
            let Some(entry) = entries.last() else {
                return Err(BuilderError::NotFound(id));
            };
            let bytes = fs::read(entry)?;
            let mut envelope: NativeSaveEnvelope = serde_json::from_slice(&bytes)?;
            envelope
                .character
                .refresh_build_projection()
                .map_err(BuilderError::DerivedUnavailable)?;
            Ok(envelope)
        })
    }

    /// Re-apply the most recently undone revision.
    pub fn redo(&self, id: &str) -> Result<NativeSaveEnvelope, BuilderError> {
        let id = sanitize_id(id)?;
        if !self.root.exists() {
            return Err(BuilderError::NotFound(id));
        }
        self.with_exclusive_lock(|| {
            let redo = self.character_redo_dir(&id);
            let entries = self.snapshot_entries(&redo)?;
            let Some(entry) = entries.last().cloned() else {
                return Err(BuilderError::NotFound(id));
            };
            let bytes = fs::read(&entry)?;
            let mut envelope: NativeSaveEnvelope = serde_json::from_slice(&bytes)?;
            envelope
                .character
                .refresh_build_projection()
                .map_err(BuilderError::DerivedUnavailable)?;
            let history = self.character_history_dir(&id);
            self.swap_live_version(&id, &bytes, Some(&history))?;
            fs::remove_file(&entry)?;
            Ok(envelope)
        })
    }

    fn load_unlocked(&self, id: &str) -> Result<NativeSaveEnvelope, BuilderError> {
        let path = self.path_for(id)?;
        if !path.exists() {
            return Err(BuilderError::NotFound(id.to_string()));
        }
        let bytes = fs::read(path)?;
        let mut envelope: NativeSaveEnvelope = serde_json::from_slice(&bytes)?;
        if envelope.schema != SAVE_SCHEMA {
            return Err(BuilderError::UnsupportedSchema {
                found: envelope.schema,
                max: SAVE_SCHEMA,
            });
        }
        envelope
            .character
            .refresh_build_projection()
            .map_err(BuilderError::DerivedUnavailable)?;
        Ok(envelope)
    }

    pub fn load(&self, id: &str) -> Result<NativeSaveEnvelope, BuilderError> {
        if self.live_path.is_none() && !self.root.exists() {
            let _ = sanitize_id(id)?;
            return Err(BuilderError::NotFound(id.to_string()));
        }
        self.with_shared_lock(|| self.load_unlocked(id))
    }

    pub fn list(&self) -> Result<Vec<CharacterSummary>, BuilderError> {
        if !self.root.exists() {
            return Ok(Vec::new());
        }
        self.with_shared_lock(|| {
            let mut summaries = Vec::new();
            for entry in fs::read_dir(&self.root)? {
                let entry = entry?;
                let path = entry.path();
                if path.extension().and_then(|value| value.to_str()) != Some("json") {
                    continue;
                }
                let Ok(bytes) = fs::read(&path) else {
                    continue;
                };
                let Ok(envelope) = serde_json::from_slice::<NativeSaveEnvelope>(&bytes) else {
                    continue;
                };
                summaries.push(summary(&envelope));
            }
            summaries.sort_by(|left, right| {
                left.name
                    .cmp(&right.name)
                    .then_with(|| left.id.cmp(&right.id))
            });
            Ok(summaries)
        })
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

    fn path_for(&self, id: &str) -> Result<PathBuf, BuilderError> {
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
        // The CLI passes the exact `--out` path; the repository must write that
        // file (not `<root>/<id>.json`) while history stays keyed by id.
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
        // The stack is now empty, so a second undo fails.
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

        // A new write clears the redo stack.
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
        // Undo stack holds levels 1..3 (oldest first).
        let versions = repository.history("hero").unwrap();
        assert_eq!(versions.len(), 3);
        assert_eq!(versions[0].total_level, 1);
        assert_eq!(versions[2].total_level, 3);
        assert_eq!(versions[2].stack, "undo");

        // Jump straight back to the oldest revision.
        let restored = repository.restore_version("hero", 1).unwrap();
        assert_eq!(restored.character.total_level(), 1);
        assert_eq!(repository.load("hero").unwrap().character.total_level(), 1);
        // The jump pushed the previous live version (level 4) onto the stack.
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
        // Live is level 3; revision 2 is level 2.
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

        // Live has the feat; the older revision does not.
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
    fn validate_bundle_flags_schema_and_fingerprint() {
        let ok = NativeSaveEnvelope::new(sample_character("ok", "Ok", 1), "fp", None);
        let mut newer = NativeSaveEnvelope::new(sample_character("new", "New", 1), "fp", None);
        newer.schema = SAVE_SCHEMA + 1;
        let mut other_fp = NativeSaveEnvelope::new(sample_character("fp", "FP", 1), "other", None);
        other_fp.application_version = "0.0.0".to_string();

        let report = validate_bundle_fingerprint(&[ok, newer, other_fp], "fp");
        assert_eq!(report.unsupported, vec!["new".to_string()]);
        assert_eq!(report.fingerprint_mismatch, vec!["fp".to_string()]);
        assert_eq!(report.version_mismatch, vec!["fp".to_string()]);
        assert!(!report.is_compatible());
        assert_eq!(report.warnings().len(), 3);
    }

    #[test]
    fn group_by_fingerprint_buckets_characters() {
        let a = NativeSaveEnvelope::new(sample_character("a", "A", 1), "fp-1", None);
        let b = NativeSaveEnvelope::new(sample_character("b", "B", 1), "fp-1", None);
        let c = NativeSaveEnvelope::new(sample_character("c", "C", 1), "fp-2", None);
        let groups = group_by_fingerprint(&[a.clone(), b.clone(), c.clone()]);
        assert_eq!(
            groups.get("fp-1").unwrap(),
            &vec!["a".to_string(), "b".to_string()]
        );
        assert_eq!(groups.get("fp-2").unwrap(), &vec!["c".to_string()]);

        let filtered = filter_by_fingerprint(vec![a, b, c], "fp-2");
        assert_eq!(filtered.len(), 1);
        assert_eq!(filtered[0].character.id, "c");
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
        // Live file and undo/redo depths must remain untouched.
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
        // 20 total saves => 1 live + 19 history entries, zero lost or collided writes.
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
                "tests::cross_process_lock_worker_helper",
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
            // Note: `libtest --nocapture` prints `test <name> ... ` without a trailing
            // newline before invoking the test body, so the marker may share that line.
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

        // While the child holds the OS exclusive lock, a non-blocking probe must report WouldBlock.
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

        // Release the child's lock and confirm both blocked operations complete cleanly.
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

        // Concurrent readers must succeed while another process holds a shared lock.
        assert_eq!(repo.load("hero").unwrap().character.total_level(), 1);
        assert_eq!(repo.list().unwrap().len(), 1);

        // Writers must wait until the shared lock is released.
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

        // Contend from the parent process simultaneously.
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
        // `.repository.lock` must be invisible to list() and no temp files may remain.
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

        // Read/missing operations on a non-existent root must not create it.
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

        // Saving through repo_a and mutating/reading through repo_b share locking cleanly.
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

        // Erroring operations must always unlock the file lock cleanly.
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
