use crate::args::{DeleteArgs, ImportBundleArgs, MigrateSaveArgs};
use crate::rules::load_pack_from_args;
use anyhow::{bail, Context, Result};
use pcgen_builder::CharacterRepository;
use std::path::Path;

pub(crate) fn run_export_all(dir: &Path, out: Option<&Path>) -> Result<()> {
    let repository = CharacterRepository::new(dir);
    let summaries = pcgen_save_migrate::list_migrating(&repository)?;
    let mut characters = Vec::new();
    for summary in &summaries {
        characters.push(pcgen_save_migrate::load_migrating(
            &repository,
            &summary.id,
        )?);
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
    let bytes =
        std::fs::read(&bundle).with_context(|| format!("failed to read {}", bundle.display()))?;
    let (mut envelopes, reports) = pcgen_save_migrate::migrate_bundle_bytes(&bytes)
        .with_context(|| format!("failed to migrate/parse bundle {}", bundle.display()))?;
    for report in &reports {
        for notice in &report.notices {
            eprintln!("notice: {notice}");
        }
    }
    let repository = CharacterRepository::new(&dir);
    let mut imported = 0usize;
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
        pcgen_save_migrate::list_migrating(&repository)?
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

pub(crate) fn run_migrate_save(args: MigrateSaveArgs) -> Result<()> {
    let summary = pcgen_save_migrate::run_migration_target(
        &args.input,
        args.out.as_deref(),
        args.in_place,
        args.dry_run,
    )?;
    if args.json {
        println!("{}", serde_json::to_string_pretty(&summary)?);
    } else {
        println!(
            "{}",
            pcgen_save_migrate::format_migration_summary_text(&summary)
        );
    }
    Ok(())
}
