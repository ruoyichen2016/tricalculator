use crate::args::TextOrJsonFormat;
use crate::helpers::read_envelope;
use anyhow::{bail, Result};
use pcgen_builder::CharacterRepository;
use std::path::Path;

fn repository_for_draft(draft: &Path) -> CharacterRepository {
    CharacterRepository::new(draft.parent().unwrap_or_else(|| Path::new("."))).with_live_path(draft)
}

pub(crate) fn run_undo(draft: &Path, dry_run: bool) -> Result<()> {
    let envelope = read_envelope(draft)?;
    let repository = repository_for_draft(draft);
    let id = envelope.character.id.clone();
    if !repository.can_undo(&id)? {
        bail!("no previous version for character: {id}");
    }
    if dry_run {
        let preview = repository.peek_undo(&id)?;
        println!("{}", serde_json::to_string_pretty(&preview)?);
    } else {
        let restored = repository.undo(&id)?;
        let remaining = repository.history_depth(&id).unwrap_or(0);
        println!(
            "restored {} to level {} ({} more step(s) available)",
            restored.character.name,
            restored.character.total_level(),
            remaining
        );
    }
    Ok(())
}

pub(crate) fn run_redo(draft: &Path, dry_run: bool) -> Result<()> {
    let envelope = read_envelope(draft)?;
    let repository = repository_for_draft(draft);
    let id = envelope.character.id.clone();
    if !repository.can_redo(&id)? {
        bail!("nothing to redo for character: {id}");
    }
    if dry_run {
        let preview = repository.peek_redo(&id)?;
        println!("{}", serde_json::to_string_pretty(&preview)?);
    } else {
        let reapplied = repository.redo(&id)?;
        let remaining = repository.redo_depth(&id).unwrap_or(0);
        println!(
            "re-applied {} at level {} ({} more redo step(s) available)",
            reapplied.character.name,
            reapplied.character.total_level(),
            remaining
        );
    }
    Ok(())
}

pub(crate) fn run_history(draft: &Path, format: TextOrJsonFormat) -> Result<()> {
    let envelope = read_envelope(draft)?;
    let repository = repository_for_draft(draft);
    let id = envelope.character.id.clone();
    let versions = repository.history(&id)?;
    match format {
        TextOrJsonFormat::Json => {
            println!("{}", serde_json::to_string_pretty(&versions)?);
        }
        TextOrJsonFormat::Text => {
            println!(
                "{}: {} revision(s) (undo {}, redo {})",
                id,
                versions.len(),
                repository.history_depth(&id)?,
                repository.redo_depth(&id)?
            );
            for version in &versions {
                let summary = &version.summary;
                let mut delta = Vec::new();
                if summary.level_delta != 0 {
                    delta.push(format!("level {:+}", summary.level_delta));
                }
                if !summary.classes_removed.is_empty() {
                    delta.push(format!("-class {}", summary.classes_removed.join(",")));
                }
                if !summary.classes_added.is_empty() {
                    delta.push(format!("+class {}", summary.classes_added.join(",")));
                }
                if !summary.abilities_added.is_empty() {
                    delta.push(format!("+ability {}", summary.abilities_added.join("; ")));
                }
                if !summary.abilities_removed.is_empty() {
                    delta.push(format!("-ability {}", summary.abilities_removed.join("; ")));
                }
                let delta = if delta.is_empty() {
                    String::new()
                } else {
                    format!("  [{}]", delta.join(" "))
                };
                println!(
                    "  #{:<3} L{:<3} {:<5} {}{}",
                    version.index, version.total_level, version.stack, version.name, delta
                );
            }
        }
    }
    Ok(())
}
