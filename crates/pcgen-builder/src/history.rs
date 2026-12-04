//! Revision history, undo/redo stacks, and diff summaries for saved characters.

use crate::error::BuilderError;
use crate::repository::{sanitize_id, write_file_atomic, CharacterRepository, NativeSaveEnvelope};
use pcgen_engine_core::CharacterDraft;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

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
pub(crate) fn summarize(revision: &CharacterDraft, current: &CharacterDraft) -> VersionSummary {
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

impl CharacterRepository {
    pub(crate) fn history_dir(&self) -> PathBuf {
        self.root().join(".history")
    }

    pub(crate) fn character_history_dir(&self, id: &str) -> PathBuf {
        self.history_dir().join(id)
    }

    pub(crate) fn character_redo_dir(&self, id: &str) -> PathBuf {
        self.history_dir().join(format!("{id}.redo"))
    }

    pub(crate) fn snapshot_entries(&self, dir: &Path) -> Result<Vec<PathBuf>, BuilderError> {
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
    pub(crate) fn swap_live_version(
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

    pub(crate) fn next_history_index(&self, dir: &Path) -> Result<u32, BuilderError> {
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

    fn read_snapshot_envelope(path: &Path) -> Result<(Vec<u8>, NativeSaveEnvelope), BuilderError> {
        let bytes = fs::read(path)?;
        let mut envelope: NativeSaveEnvelope = serde_json::from_slice(&bytes)?;
        envelope
            .character
            .refresh_build_projection()
            .map_err(BuilderError::DerivedUnavailable)?;
        Ok((bytes, envelope))
    }

    /// List the saved revisions available to `undo` and `redo`, oldest first.
    pub fn history(&self, id: &str) -> Result<Vec<CharacterVersion>, BuilderError> {
        let id = sanitize_id(id)?;
        if !self.root().exists() {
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
        if index == 0 || !self.root().exists() {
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
            let (bytes, envelope) = Self::read_snapshot_envelope(&source)?;
            self.swap_live_version(&id, &bytes, Some(&push_dir))?;
            fs::remove_file(&source)?;
            Ok(envelope)
        })
    }

    /// Number of saved revisions available to `undo` for `id`.
    pub fn history_depth(&self, id: &str) -> Result<usize, BuilderError> {
        let id = sanitize_id(id)?;
        if !self.root().exists() {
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
        if !self.root().exists() {
            return Err(BuilderError::NotFound(id));
        }
        self.with_shared_lock(|| {
            let dir = self.character_history_dir(&id);
            let entries = self.snapshot_entries(&dir)?;
            let Some(backup) = entries.last() else {
                return Err(BuilderError::NotFound(id));
            };
            let (_, envelope) = Self::read_snapshot_envelope(backup)?;
            Ok(envelope)
        })
    }

    /// Restore the previous saved revision of `id`.
    ///
    /// Each call pops the newest undo entry and records the version it replaced
    /// on the redo stack, so `redo` can step forward again.
    pub fn undo(&self, id: &str) -> Result<NativeSaveEnvelope, BuilderError> {
        let id = sanitize_id(id)?;
        if !self.root().exists() {
            return Err(BuilderError::NotFound(id));
        }
        self.with_exclusive_lock(|| {
            let dir = self.character_history_dir(&id);
            let entries = self.snapshot_entries(&dir)?;
            let Some(backup) = entries.last().cloned() else {
                return Err(BuilderError::NotFound(id));
            };
            let (previous_bytes, envelope) = Self::read_snapshot_envelope(&backup)?;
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
        if !self.root().exists() {
            return Ok(0);
        }
        self.with_shared_lock(|| Ok(self.snapshot_entries(&self.character_redo_dir(&id))?.len()))
    }

    /// Inspect the next `redo` revision of `id` without modifying disk state.
    pub fn peek_redo(&self, id: &str) -> Result<NativeSaveEnvelope, BuilderError> {
        let id = sanitize_id(id)?;
        if !self.root().exists() {
            return Err(BuilderError::NotFound(id));
        }
        self.with_shared_lock(|| {
            let redo = self.character_redo_dir(&id);
            let entries = self.snapshot_entries(&redo)?;
            let Some(entry) = entries.last() else {
                return Err(BuilderError::NotFound(id));
            };
            let (_, envelope) = Self::read_snapshot_envelope(entry)?;
            Ok(envelope)
        })
    }

    /// Re-apply the most recently undone revision.
    pub fn redo(&self, id: &str) -> Result<NativeSaveEnvelope, BuilderError> {
        let id = sanitize_id(id)?;
        if !self.root().exists() {
            return Err(BuilderError::NotFound(id));
        }
        self.with_exclusive_lock(|| {
            let redo = self.character_redo_dir(&id);
            let entries = self.snapshot_entries(&redo)?;
            let Some(entry) = entries.last().cloned() else {
                return Err(BuilderError::NotFound(id));
            };
            let (bytes, envelope) = Self::read_snapshot_envelope(&entry)?;
            let history = self.character_history_dir(&id);
            self.swap_live_version(&id, &bytes, Some(&history))?;
            fs::remove_file(&entry)?;
            Ok(envelope)
        })
    }
}
