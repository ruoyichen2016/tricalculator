use crate::args::{
    BatchExportArgs, CliOutputFormat, CliSheetTheme, DeleteArgs, ImportBundleArgs, MigrateSaveArgs,
};
use crate::commands::evaluate::emit_sheet_output;
use crate::rules::{load_pack_from_args, load_pack_from_source_args};
use anyhow::{bail, Context, Result};
use pcgen_builder::CharacterRepository;
use pcgen_engine_core::Engine;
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

fn format_file_extension(format: CliOutputFormat) -> &'static str {
    match format {
        CliOutputFormat::Text => "txt",
        CliOutputFormat::Markdown => "md",
        CliOutputFormat::Csv => "csv",
        CliOutputFormat::Json => "json",
        CliOutputFormat::Html => "html",
        CliOutputFormat::Statblock => "statblock.txt",
        CliOutputFormat::FoundryVtt => "foundry.json",
        CliOutputFormat::Tex => "tex",
        CliOutputFormat::Pdf => "pdf",
    }
}

fn format_slug(format: CliOutputFormat) -> &'static str {
    match format {
        CliOutputFormat::Text => "text",
        CliOutputFormat::Markdown => "markdown",
        CliOutputFormat::Csv => "csv",
        CliOutputFormat::Json => "json",
        CliOutputFormat::Html => "html",
        CliOutputFormat::Statblock => "statblock",
        CliOutputFormat::FoundryVtt => "foundry-vtt",
        CliOutputFormat::Tex => "tex",
        CliOutputFormat::Pdf => "pdf",
    }
}

fn theme_slug(theme: CliSheetTheme) -> &'static str {
    match theme {
        CliSheetTheme::NeoArcane => "neo-arcane",
        CliSheetTheme::InkSaver => "ink-saver",
    }
}

fn safe_filename_stem(id: &str) -> String {
    let mut out = String::with_capacity(id.len());
    for ch in id.chars() {
        if ch.is_ascii_alphanumeric() || ch == '-' || ch == '_' {
            out.push(ch);
        } else {
            out.push('_');
        }
    }
    if out.is_empty() {
        "character".to_string()
    } else {
        out
    }
}

pub(crate) fn run_batch_export(args: BatchExportArgs) -> Result<()> {
    let BatchExportArgs {
        dir,
        out_dir,
        formats,
        rules,
        theme,
    } = args;
    if !dir.is_dir() {
        bail!("character directory not found: {}", dir.display());
    }
    let mut unique_formats = Vec::new();
    for fmt in formats {
        if !unique_formats.contains(&fmt) {
            unique_formats.push(fmt);
        }
    }
    if unique_formats.is_empty() {
        bail!("at least one export format must be specified via --formats");
    }

    let (source_path, pack) = load_pack_from_source_args(&rules, false)?;
    let engine = Engine::new(pack);

    let mut save_files = Vec::new();
    for entry in std::fs::read_dir(&dir)
        .with_context(|| format!("failed to scan character directory {}", dir.display()))?
    {
        let entry = entry.with_context(|| format!("failed to read entry in {}", dir.display()))?;
        let path = entry.path();
        if path.is_file()
            && path
                .extension()
                .and_then(|ext| ext.to_str())
                .is_some_and(|ext| ext.eq_ignore_ascii_case("json"))
        {
            save_files.push(path);
        }
    }
    save_files.sort();

    std::fs::create_dir_all(&out_dir)
        .with_context(|| format!("failed to create output directory {}", out_dir.display()))?;

    let mut manifest_entries = Vec::new();
    let mut total_files = 0usize;

    for save_path in &save_files {
        let bytes = std::fs::read(save_path)
            .with_context(|| format!("failed to read {}", save_path.display()))?;
        let (envelope, _mig) = pcgen_save_migrate::migrate_save_bytes(&bytes)
            .with_context(|| format!("failed to migrate/load {}", save_path.display()))?;
        let draft = &envelope.character;
        let snapshot = engine.evaluate(draft);
        let stem = safe_filename_stem(&draft.id);
        let mut files = Vec::new();

        for &fmt in &unique_formats {
            let ext = format_file_extension(fmt);
            let filename = format!("{stem}.{ext}");
            let target_path = out_dir.join(&filename);
            emit_sheet_output(&engine, draft, &snapshot, fmt, theme, Some(&target_path))
                .with_context(|| {
                    format!(
                        "failed to export character `{}` as {}",
                        draft.id,
                        format_slug(fmt)
                    )
                })?;
            files.push(serde_json::json!({
                "format": format_slug(fmt),
                "file": filename,
            }));
            total_files = total_files.saturating_add(1);
        }

        manifest_entries.push(serde_json::json!({
            "id": draft.id,
            "name": draft.name,
            "source_file": save_path.file_name().and_then(|n| n.to_str()).unwrap_or(""),
            "total_level": snapshot.total_level,
            "active_lens": snapshot.active_rule_lens.id.as_str(),
            "files": files,
        }));
    }

    let format_names: Vec<&str> = unique_formats.iter().copied().map(format_slug).collect();
    let manifest = serde_json::json!({
        "source_dir": dir.display().to_string(),
        "out_dir": out_dir.display().to_string(),
        "rule_source": source_path.display().to_string(),
        "theme": theme_slug(theme),
        "formats": format_names,
        "character_count": manifest_entries.len(),
        "exported_files": total_files,
        "characters": manifest_entries,
    });
    let manifest_path = out_dir.join("manifest.json");
    std::fs::write(&manifest_path, serde_json::to_string_pretty(&manifest)?)
        .with_context(|| format!("failed to write {}", manifest_path.display()))?;

    println!(
        "batch-exported {} character(s) across [{}] ({} file(s)) -> {}",
        manifest_entries.len(),
        format_names.join(", "),
        total_files,
        out_dir.display()
    );
    println!("manifest: {}", manifest_path.display());
    Ok(())
}
