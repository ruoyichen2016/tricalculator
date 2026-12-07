//! Unified deterministic legacy save envelope, bundle, and directory migration
//! to canonical current `SAVE_SCHEMA = 3`.

use crate::ancestry_upcast::upcast_legacy_ancestry_and_templates;
use crate::class_play_upcast::upcast_legacy_class_play_into_ledger;
use crate::error::{MigrateError, MigrateResult};
use pcgen_builder::{
    evaluate_extension_quarantine, synchronize_envelope_extension_pins, AuditNotice, BuilderError,
    CharacterRepository, CharacterSummary, NativeSaveEnvelope, SaveLoadOutcome,
    APPLICATION_VERSION, SAVE_SCHEMA,
};
use pcgen_core::extensions::ExtensionPackManifest;
use pcgen_core::AdvancementFrame;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

/// Oldest legacy native save schema supported for deterministic upcasting (`1..=SAVE_SCHEMA`).
pub const LEGACY_SAVE_SCHEMA: u32 = 1;

static MIGRATE_TEMP_SEQ: AtomicU64 = AtomicU64::new(1);

/// Structured audit report produced whenever a save envelope is migrated.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MigrationReport {
    pub from_schema: u32,
    pub to_schema: u32,
    pub retired_fields_migrated: Vec<String>,
    pub notices: Vec<AuditNotice>,
}

impl MigrationReport {
    /// True if schema upcasting or any retired-field migration modified the save.
    pub fn changed(&self) -> bool {
        self.from_schema != self.to_schema || !self.retired_fields_migrated.is_empty()
    }
}

/// Classification of a JSON payload processed by file-level migration.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SavePayloadKind {
    Envelope,
    Bundle,
}

/// Outcome of migrating one save or bundle JSON file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileMigrationOutcome {
    pub source: PathBuf,
    pub destination: Option<PathBuf>,
    pub kind: SavePayloadKind,
    pub reports: Vec<MigrationReport>,
    pub changed: bool,
    pub wrote: bool,
    pub dry_run: bool,
}

/// Summary of migrating a character repository directory.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DirectoryMigrationSummary {
    pub root: PathBuf,
    pub destination: Option<PathBuf>,
    pub scanned: usize,
    pub migrated: usize,
    pub unchanged: usize,
    pub files: Vec<FileMigrationOutcome>,
    pub dry_run: bool,
}

/// Unified report returned by CLI file or directory migration runs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "target", rename_all = "snake_case")]
pub enum MigrationRunSummary {
    File(FileMigrationOutcome),
    Directory(DirectoryMigrationSummary),
}

#[derive(Debug, Deserialize)]
struct LegacyClassLevel {
    class_id: String,
    level: u32,
    #[serde(default)]
    hit_points_gained: i32,
    #[serde(default)]
    hit_points_by_level: Vec<i32>,
    #[serde(default)]
    experience_gained: i32,
}

fn advancement_from_legacy_class_levels(classes: &[LegacyClassLevel]) -> Vec<AdvancementFrame> {
    let mut frames = Vec::new();
    for class in classes {
        for level in 1..=class.level {
            let hp = class
                .hit_points_by_level
                .get(level as usize - 1)
                .copied()
                .unwrap_or_else(|| {
                    let count = class.level as i32;
                    class.hit_points_gained / count
                        + i32::from((level as i32) <= class.hit_points_gained % count)
                });
            let xp = if level == 1 {
                class.experience_gained
            } else {
                0
            };
            let mut frame = AdvancementFrame::single(
                frames.len() as u32 + 1,
                class.class_id.clone(),
                level,
                hp,
                xp,
            );
            if class.hit_points_by_level.is_empty() && class.hit_points_gained == 0 {
                frame.lanes[0].hit_points_gained = None;
            }
            frames.push(frame);
        }
    }
    frames
}

fn upcast_legacy_class_levels(
    char_obj: &mut Map<String, Value>,
    retired_fields: &mut Vec<String>,
) -> MigrateResult<()> {
    let Some(raw_levels) = char_obj.remove("class_levels") else {
        return Ok(());
    };
    if raw_levels.is_null() {
        retired_fields.push("character.class_levels".to_string());
        return Ok(());
    }
    let parsed: Vec<LegacyClassLevel> = serde_json::from_value(raw_levels).map_err(|source| {
        MigrateError::MalformedLegacyField {
            path: "character.class_levels".to_string(),
            source,
        }
    })?;
    retired_fields.push("character.class_levels".to_string());

    let has_advancement = char_obj
        .get("advancement")
        .and_then(Value::as_array)
        .is_some_and(|arr| !arr.is_empty());
    if !has_advancement && !parsed.is_empty() {
        let frames = advancement_from_legacy_class_levels(&parsed);
        char_obj.insert("advancement".to_string(), serde_json::to_value(&frames)?);
    }
    Ok(())
}

fn upcast_envelope_header(obj: &mut Map<String, Value>, schema: u32) -> Vec<AuditNotice> {
    let mut notices = Vec::new();
    if schema < SAVE_SCHEMA {
        obj.insert(
            "schema".to_string(),
            Value::Number(serde_json::Number::from(SAVE_SCHEMA)),
        );
        obj.entry("required_extensions".to_string())
            .or_insert_with(|| Value::Array(Vec::new()));
        notices.push(AuditNotice::UpcastedSchema {
            from: schema,
            to: SAVE_SCHEMA,
        });
    }
    notices
}

/// Deterministically upcast a mutable save envelope JSON [`Value`] from
/// schemas `1`, `2`, or retired-field `3` into a canonical current-schema
/// [`NativeSaveEnvelope`] and [`MigrationReport`].
pub fn migrate_save_value(raw: &mut Value) -> MigrateResult<(NativeSaveEnvelope, MigrationReport)> {
    let obj = raw.as_object_mut().ok_or(MigrateError::MalformedEnvelope(
        "save root must be a JSON object",
    ))?;
    let schema = obj
        .get("schema")
        .and_then(Value::as_u64)
        .and_then(|v| u32::try_from(v).ok())
        .ok_or(MigrateError::UnsupportedSchema {
            found: 0,
            min: LEGACY_SAVE_SCHEMA,
            max: SAVE_SCHEMA,
        })?;

    if !(LEGACY_SAVE_SCHEMA..=SAVE_SCHEMA).contains(&schema) {
        return Err(MigrateError::UnsupportedSchema {
            found: schema,
            min: LEGACY_SAVE_SCHEMA,
            max: SAVE_SCHEMA,
        });
    }

    let notices = upcast_envelope_header(obj, schema);
    let mut retired_fields_migrated = Vec::new();

    if let Some(character_json) = obj.get_mut("character") {
        if let Some(char_obj) = character_json.as_object_mut() {
            upcast_legacy_class_levels(char_obj, &mut retired_fields_migrated)?;
            let ancestry_migrated = upcast_legacy_ancestry_and_templates(char_obj)?;
            retired_fields_migrated.extend(ancestry_migrated);
        }
        let cp_migrated = upcast_legacy_class_play_into_ledger(character_json)?;
        retired_fields_migrated.extend(cp_migrated);
    }

    let mut envelope: NativeSaveEnvelope = serde_json::from_value(raw.clone())?;
    synchronize_envelope_extension_pins(&mut envelope);
    envelope
        .character
        .refresh_build_projection()
        .map_err(|e| MigrateError::BuildProjection(e.to_string()))?;

    let report = MigrationReport {
        from_schema: schema,
        to_schema: SAVE_SCHEMA,
        retired_fields_migrated,
        notices,
    };
    Ok((envelope, report))
}

/// Deterministically upcast raw save JSON bytes from schemas `1`, `2`, or
/// retired-field `3` into a canonical [`NativeSaveEnvelope`] and [`MigrationReport`].
pub fn migrate_save_bytes(bytes: &[u8]) -> MigrateResult<(NativeSaveEnvelope, MigrationReport)> {
    let mut raw: Value = serde_json::from_slice(bytes)?;
    migrate_save_value(&mut raw)
}

/// Migrate raw save JSON bytes and verify extension pins against `mounted`
/// manifests in one lossless pass.
pub fn migrate_and_verify_bytes(
    bytes: &[u8],
    mounted: &[ExtensionPackManifest],
) -> MigrateResult<SaveLoadOutcome> {
    let (envelope, report) = migrate_save_bytes(bytes)?;
    let migrated_from_schema = (report.from_schema < SAVE_SCHEMA).then_some(report.from_schema);
    let (diagnostics, mut audit_notices, domain_status) =
        evaluate_extension_quarantine(&envelope, mounted);
    for notice in report.notices.into_iter().rev() {
        audit_notices.insert(0, notice);
    }
    Ok(SaveLoadOutcome {
        envelope,
        migrated_from_schema,
        diagnostics,
        audit_notices,
        domain_status,
    })
}

/// Migrate every save envelope inside a bundle JSON [`Value`] (`{"characters": [...]}`).
pub fn migrate_bundle_value(
    raw: &Value,
) -> MigrateResult<(Vec<NativeSaveEnvelope>, Vec<MigrationReport>)> {
    let characters =
        raw.get("characters")
            .and_then(Value::as_array)
            .ok_or(MigrateError::MalformedEnvelope(
                "bundle payload is missing `characters` array",
            ))?;
    let mut envelopes = Vec::with_capacity(characters.len());
    let mut reports = Vec::with_capacity(characters.len());
    for entry in characters {
        let mut cloned = entry.clone();
        let (envelope, report) = migrate_save_value(&mut cloned)?;
        envelopes.push(envelope);
        reports.push(report);
    }
    Ok((envelopes, reports))
}

/// Migrate every save envelope inside raw bundle JSON bytes.
pub fn migrate_bundle_bytes(
    bytes: &[u8],
) -> MigrateResult<(Vec<NativeSaveEnvelope>, Vec<MigrationReport>)> {
    let raw: Value = serde_json::from_slice(bytes)?;
    migrate_bundle_value(&raw)
}

/// Load a character from `repo`, applying deterministic external legacy save
/// migration without adding legacy logic to `pcgen-builder`.
pub fn load_migrating_with_report(
    repo: &CharacterRepository,
    id: &str,
) -> MigrateResult<(NativeSaveEnvelope, MigrationReport)> {
    let bytes = repo.read_raw_bytes(id)?;
    migrate_save_bytes(&bytes)
}

/// Load a character from `repo` through the external legacy migration pipeline.
pub fn load_migrating(repo: &CharacterRepository, id: &str) -> MigrateResult<NativeSaveEnvelope> {
    let (envelope, _) = load_migrating_with_report(repo, id)?;
    Ok(envelope)
}

/// Load a character from `repo`, upcasting legacy saves and verifying extension
/// pins against `mounted` manifests.
pub fn load_migrating_with_extensions(
    repo: &CharacterRepository,
    id: &str,
    mounted: &[ExtensionPackManifest],
) -> MigrateResult<SaveLoadOutcome> {
    let bytes = repo.read_raw_bytes(id)?;
    migrate_and_verify_bytes(&bytes, mounted)
}

/// List all valid characters (current or legacy) in `repo` using the external
/// migration hook.
pub fn list_migrating(repo: &CharacterRepository) -> MigrateResult<Vec<CharacterSummary>> {
    Ok(repo.list_with_migrator(|bytes| {
        migrate_save_bytes(bytes)
            .map(|(envelope, _)| envelope)
            .map_err(|err| BuilderError::DerivedUnavailable(err.to_string()))
    })?)
}

fn write_bytes_atomic(target: &Path, bytes: &[u8]) -> MigrateResult<()> {
    if let Some(parent) = target.parent().filter(|p| !p.as_os_str().is_empty()) {
        fs::create_dir_all(parent)?;
    }
    let pid = std::process::id();
    let seq = MIGRATE_TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let stem = target
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("save");
    let temporary = target.with_file_name(format!(".{stem}.{pid}.{seq}.tmp"));
    let write_res = (|| -> std::io::Result<()> {
        let mut file = fs::File::create(&temporary)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        fs::rename(&temporary, target)?;
        if let Some(parent) = target.parent().filter(|p| !p.as_os_str().is_empty()) {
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

/// Migrate a single save envelope or bundle JSON file from `src` to `dst`.
///
/// When `dry_run` is `true`, no files are written. When `dry_run` is `false`,
/// `dst` must be provided (pass `Some(src)` for in-place migration); an
/// in-place migration skips rewriting files that are already canonical
/// current-schema saves with zero retired fields.
pub fn migrate_file(
    src: &Path,
    dst: Option<&Path>,
    dry_run: bool,
) -> MigrateResult<FileMigrationOutcome> {
    if !dry_run && dst.is_none() {
        return Err(MigrateError::InvalidOutputOptions(
            "specify --out <PATH>, --in-place, or --dry-run".to_string(),
        ));
    }

    let bytes = fs::read(src)?;
    let mut raw: Value = serde_json::from_slice(&bytes)?;
    let is_bundle = raw
        .as_object()
        .is_some_and(|obj| obj.get("characters").is_some_and(Value::is_array));

    let (kind, reports, output_bytes, changed) = if is_bundle {
        let bundle_schema = raw
            .get("schema")
            .and_then(Value::as_u64)
            .and_then(|v| u32::try_from(v).ok());
        let app_version = raw
            .get("application_version")
            .and_then(Value::as_str)
            .unwrap_or(APPLICATION_VERSION)
            .to_string();
        let (envelopes, reports) = migrate_bundle_value(&raw)?;
        let any_changed =
            bundle_schema != Some(SAVE_SCHEMA) || reports.iter().any(MigrationReport::changed);
        let output = serde_json::json!({
            "schema": SAVE_SCHEMA,
            "application_version": app_version,
            "characters": envelopes,
        });
        let encoded = serde_json::to_vec_pretty(&output)?;
        (SavePayloadKind::Bundle, reports, encoded, any_changed)
    } else {
        let (envelope, report) = migrate_save_value(&mut raw)?;
        let changed = report.changed();
        let encoded = serde_json::to_vec_pretty(&envelope)?;
        (SavePayloadKind::Envelope, vec![report], encoded, changed)
    };

    let same_path = dst.is_some_and(|target| target == src);
    let wrote = if dry_run {
        false
    } else if let Some(target) = dst {
        if same_path && !changed {
            false
        } else {
            write_bytes_atomic(target, &output_bytes)?;
            true
        }
    } else {
        false
    };

    Ok(FileMigrationOutcome {
        source: src.to_path_buf(),
        destination: dst.map(Path::to_path_buf),
        kind,
        reports,
        changed,
        wrote,
        dry_run,
    })
}

fn collect_repository_json_files(root: &Path) -> MigrateResult<Vec<PathBuf>> {
    let mut files = Vec::new();
    for entry in fs::read_dir(root)? {
        let entry = entry?;
        let path = entry.path();
        if path.is_file() && path.extension().and_then(|ext| ext.to_str()) == Some("json") {
            files.push(path);
        }
    }
    let history_root = root.join(".history");
    if history_root.is_dir() {
        for sub_entry in fs::read_dir(&history_root)? {
            let sub_entry = sub_entry?;
            let sub_path = sub_entry.path();
            if !sub_path.is_dir() {
                continue;
            }
            for snap in fs::read_dir(&sub_path)? {
                let snap = snap?;
                let snap_path = snap.path();
                if snap_path.is_file()
                    && snap_path.extension().and_then(|ext| ext.to_str()) == Some("json")
                {
                    files.push(snap_path);
                }
            }
        }
    }
    files.sort();
    Ok(files)
}

/// Migrate every save (and `.history` snapshot) in a character repository
/// directory in place (or preview changes when `dry_run` is `true`).
pub fn migrate_repository_dir(
    dir: &Path,
    dry_run: bool,
) -> MigrateResult<DirectoryMigrationSummary> {
    migrate_repository_dir_to(dir, None, dry_run)
}

/// Migrate every save (and `.history` snapshot) in `src_dir`, writing either
/// in place (when `dst_dir` is `None`) or mirroring relative paths into `dst_dir`.
pub fn migrate_repository_dir_to(
    src_dir: &Path,
    dst_dir: Option<&Path>,
    dry_run: bool,
) -> MigrateResult<DirectoryMigrationSummary> {
    let json_files = collect_repository_json_files(src_dir)?;
    let mut outcomes = Vec::with_capacity(json_files.len());
    let mut migrated = 0usize;
    let mut unchanged = 0usize;

    for file_path in json_files {
        let target_path = match dst_dir {
            Some(dest_root) => {
                let rel = file_path.strip_prefix(src_dir).unwrap_or(&file_path);
                dest_root.join(rel)
            }
            None => file_path.clone(),
        };
        let outcome = migrate_file(&file_path, Some(&target_path), dry_run)?;
        if outcome.changed {
            migrated += 1;
        } else {
            unchanged += 1;
        }
        outcomes.push(outcome);
    }

    Ok(DirectoryMigrationSummary {
        root: src_dir.to_path_buf(),
        destination: dst_dir.map(Path::to_path_buf),
        scanned: outcomes.len(),
        migrated,
        unchanged,
        files: outcomes,
        dry_run,
    })
}

/// Dispatch CLI-style migration on either a single save/bundle file or a
/// character repository directory.
pub fn run_migration_target(
    input: &Path,
    out: Option<&Path>,
    in_place: bool,
    dry_run: bool,
) -> MigrateResult<MigrationRunSummary> {
    if out.is_some() && in_place {
        return Err(MigrateError::InvalidOutputOptions(
            "--out and --in-place cannot be combined".to_string(),
        ));
    }
    if input.is_dir() {
        if !dry_run && !in_place && out.is_none() {
            return Err(MigrateError::InvalidOutputOptions(
                "directory migration requires --in-place, --out <DIR>, or --dry-run".to_string(),
            ));
        }
        let summary = migrate_repository_dir_to(input, out, dry_run)?;
        Ok(MigrationRunSummary::Directory(summary))
    } else {
        let dst = if in_place { Some(input) } else { out };
        let outcome = migrate_file(input, dst, dry_run)?;
        Ok(MigrationRunSummary::File(outcome))
    }
}

/// Format a human-readable summary line set for CLI output.
pub fn format_migration_summary_text(summary: &MigrationRunSummary) -> String {
    match summary {
        MigrationRunSummary::File(outcome) => {
            let mode = if outcome.dry_run {
                "dry-run"
            } else if outcome.wrote {
                "written"
            } else {
                "unchanged"
            };
            let retired_total: usize = outcome
                .reports
                .iter()
                .map(|r| r.retired_fields_migrated.len())
                .sum();
            let schemas: Vec<String> = outcome
                .reports
                .iter()
                .map(|r| format!("{}->{}", r.from_schema, r.to_schema))
                .collect();
            format!(
                "[{mode}] {} ({:?}, {} record(s), schemas=[{}], retired_fields={})",
                outcome.source.display(),
                outcome.kind,
                outcome.reports.len(),
                schemas.join(", "),
                retired_total
            )
        }
        MigrationRunSummary::Directory(dir) => {
            let mode = if dir.dry_run { "dry-run" } else { "migrated" };
            format!(
                "[{mode}] {}: scanned={}, migrated={}, unchanged={}",
                dir.root.display(),
                dir.scanned,
                dir.migrated,
                dir.unchanged
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn run_migration_target_rejects_conflicting_or_missing_output_flags() {
        let dummy = Path::new("nonexistent.json");
        assert!(matches!(
            run_migration_target(dummy, Some(Path::new("out.json")), true, false),
            Err(MigrateError::InvalidOutputOptions(_))
        ));
        assert!(matches!(
            run_migration_target(dummy, None, false, false),
            Err(MigrateError::InvalidOutputOptions(_))
        ));
    }

    #[test]
    fn format_migration_summary_text_renders_file_and_directory_modes() {
        let file_summary = MigrationRunSummary::File(FileMigrationOutcome {
            source: PathBuf::from("hero.json"),
            destination: Some(PathBuf::from("hero.migrated.json")),
            kind: SavePayloadKind::Envelope,
            reports: vec![MigrationReport {
                from_schema: 2,
                to_schema: SAVE_SCHEMA,
                retired_fields_migrated: vec!["class_play.air_spent".to_string()],
                notices: vec![AuditNotice::UpcastedSchema {
                    from: 2,
                    to: SAVE_SCHEMA,
                }],
            }],
            changed: true,
            wrote: true,
            dry_run: false,
        });
        let rendered_file = format_migration_summary_text(&file_summary);
        assert!(rendered_file.contains("[written]"));
        assert!(rendered_file.contains("2->3"));
        assert!(rendered_file.contains("retired_fields=1"));

        let dir_summary = MigrationRunSummary::Directory(DirectoryMigrationSummary {
            root: PathBuf::from("chars"),
            destination: None,
            scanned: 4,
            migrated: 2,
            unchanged: 2,
            files: Vec::new(),
            dry_run: true,
        });
        let rendered_dir = format_migration_summary_text(&dir_summary);
        assert!(rendered_dir.contains("[dry-run]"));
        assert!(rendered_dir.contains("scanned=4, migrated=2, unchanged=2"));
    }
}
