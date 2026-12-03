use crate::args::{DeleteArgs, ImportBundleArgs};
use crate::rules::load_pack_from_args;
use anyhow::{bail, Context, Result};
use pcgen_builder::{CharacterRepository, NativeSaveEnvelope};
use std::path::Path;

pub(crate) fn run_export_all(dir: &Path, out: Option<&Path>) -> Result<()> {
    let repository = CharacterRepository::new(dir);
    let summaries = repository.list()?;
    let mut characters = Vec::new();
    for summary in &summaries {
        characters.push(repository.load(&summary.id)?);
    }
    let bundle = serde_json::json!({
        "schema": pcgen_builder::SAVE_SCHEMA,
        "application_version": pcgen_builder::APPLICATION_VERSION,
        "characters": characters,
    });
    let text = serde_json::to_string_pretty(&bundle)?;
    match out {
        Some(path) => {
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent)
                    .with_context(|| format!("failed to create {}", parent.display()))?;
            }
            std::fs::write(path, text)
                .with_context(|| format!("failed to write {}", path.display()))?;
            println!(
                "exported {} character(s) to {}",
                characters.len(),
                path.display()
            );
        }
        None => println!("{text}"),
    }
    Ok(())
}

pub(crate) fn run_import_bundle(args: ImportBundleArgs) -> Result<()> {
    let ImportBundleArgs {
        bundle,
        dir,
        pcc,
        rule_profile,
        list_groups,
    } = args;
    let text = std::fs::read_to_string(&bundle)
        .with_context(|| format!("failed to read {}", bundle.display()))?;
    let value: serde_json::Value = serde_json::from_str(&text)
        .with_context(|| format!("failed to parse {}", bundle.display()))?;
    let characters = value
        .get("characters")
        .and_then(|value| value.as_array())
        .with_context(|| "bundle has no `characters` array".to_string())?;
    let repository = CharacterRepository::new(&dir);
    let mut imported = 0usize;
    let mut envelopes = Vec::new();
    for character in characters {
        let envelope: NativeSaveEnvelope = serde_json::from_value(character.clone())
            .with_context(|| format!("failed to parse a character in {}", bundle.display()))?;
        envelopes.push(envelope);
    }
    if list_groups {
        for (fingerprint, ids) in pcgen_builder::group_by_fingerprint(&envelopes) {
            println!("{fingerprint}: {}", ids.join(", "));
        }
        return Ok(());
    }
    if pcc.is_some() || rule_profile.is_some() {
        let (_, pack) = load_pack_from_args(pcc.as_deref(), rule_profile.as_deref(), false)?;
        let before = envelopes.len();
        envelopes = pcgen_builder::filter_by_fingerprint(envelopes, &pack.header.rules_fingerprint);
        println!(
            "fingerprint filter kept {} of {} character(s)",
            envelopes.len(),
            before
        );
    }
    let report = pcgen_builder::validate_bundle(&envelopes);
    for warning in report.warnings() {
        eprintln!("warning: {warning}");
    }
    if !report.is_compatible() {
        bail!(
            "bundle contains incompatible save schema for character(s): {}",
            report.unsupported.join(", ")
        );
    }
    for envelope in &envelopes {
        repository.save(envelope)?;
        imported += 1;
    }
    println!("imported {imported} character(s) into {}", dir.display());
    Ok(())
}

pub(crate) fn run_delete(args: DeleteArgs) -> Result<()> {
    let DeleteArgs {
        dir,
        ids,
        all,
        dry_run,
    } = args;
    let repository = CharacterRepository::new(&dir);
    let targets: Vec<String> = if all {
        repository
            .list()?
            .into_iter()
            .map(|summary| summary.id)
            .collect()
    } else {
        ids
    };
    if targets.is_empty() {
        bail!("nothing to delete: pass --id <id> or --all");
    }
    let mut deleted = 0usize;
    for id in &targets {
        if dry_run {
            println!("would delete {id}");
            continue;
        }
        match repository.delete(id) {
            Ok(()) => {
                deleted += 1;
                println!("deleted {id}");
            }
            Err(pcgen_builder::BuilderError::NotFound(_)) => {
                eprintln!("warning: no such character: {id}");
            }
            Err(error) => return Err(error.into()),
        }
    }
    if dry_run {
        println!("{} character(s) would be deleted", targets.len());
    } else {
        println!("deleted {deleted} character(s)");
    }
    Ok(())
}
