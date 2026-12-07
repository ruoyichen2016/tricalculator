use crate::args::{ImportFoundryArgs, ImportReportArgs};
use crate::helpers::{save_envelope, top_counts};
use crate::rules::load_pack_from_args;
use anyhow::{bail, Context, Result};
use pcgen_builder::NativeSaveEnvelope;
use pcgen_import::{compile_pcc, compile_pcc_cached, import_foundry_actor_json};
use std::path::Path;

pub(crate) fn run_transpile(pcc: &Path, out: &Path) -> Result<()> {
    let loaded = pcgen_import::load_pcc(pcc)
        .with_context(|| format!("failed to import {}", pcc.display()))?;
    let patched = pcgen_import::apply_record_patches(&loaded.records);
    let (pack, _) =
        compile_pcc(pcc).with_context(|| format!("failed to import {}", pcc.display()))?;
    let manifest = pcgen_transpile::write_pack(out, &pack, &patched, &pcc.display().to_string())
        .with_context(|| format!("failed to write pack to {}", out.display()))?;
    println!(
        "wrote pack `{}` to {} (format {})",
        manifest.name,
        out.display(),
        manifest.format
    );
    for (kind, count) in &manifest.counts {
        println!("  {kind:12} {count}");
    }
    Ok(())
}

pub(crate) fn run_pack_info(pack: &Path, json: bool) -> Result<()> {
    let loaded = pcgen_transpile::read_pack(pack)
        .with_context(|| format!("failed to load pack {}", pack.display()))?;
    let runtime = &loaded.pack;
    if json {
        let value = serde_json::json!({
            "manifest": loaded.manifest,
            "entities": runtime.entities.len(),
            "classes": runtime.classes.len(),
            "races": runtime.races.len(),
            "spells": runtime.spells.len(),
            "abilities": runtime.abilities.len(),
            "equipment": runtime.equipment.len(),
            "variants": runtime.variants.len(),
            "warnings": loaded.warnings.len(),
        });
        println!("{}", serde_json::to_string_pretty(&value)?);
    } else {
        println!(
            "pack      {} (format {})",
            loaded.manifest.name, loaded.manifest.format
        );
        println!("source    {}", loaded.manifest.source.entry);
        println!("entities  {}", runtime.entities.len());
        println!("classes   {}", runtime.classes.len());
        println!("races     {}", runtime.races.len());
        println!("spells    {}", runtime.spells.len());
        println!("abilities {}", runtime.abilities.len());
        println!("equipment {}", runtime.equipment.len());
        println!("variants  {}", runtime.variants.len());
        println!("warnings  {}", loaded.warnings.len());
    }
    Ok(())
}

pub(crate) fn run_import_report(args: ImportReportArgs) -> Result<()> {
    let ImportReportArgs {
        pcc,
        json,
        histogram,
        top,
    } = args;
    let (pack, report) =
        compile_pcc_cached(&pcc).with_context(|| format!("failed to import {}", pcc.display()))?;
    if histogram {
        let limit = if top == 0 { usize::MAX } else { top };
        let coverage = &report.coverage;
        println!(
            "Semantic completion: {:.1}%  (lowered {} / (lowered {} + pending {}))",
            coverage.semantic_completion() * 100.0,
            coverage.lowered_effects,
            coverage.lowered_effects,
            coverage.semantic_pending(),
        );

        println!(
            "\nPending legacy tags ({} distinct, {} occurrences):",
            coverage.legacy_pending_by_tag.len(),
            coverage.legacy_pending()
        );
        for (tag, count) in top_counts(&coverage.legacy_pending_by_tag, limit) {
            println!("  {count:>6}  {tag}");
        }

        println!(
            "\nPending unsupported tags ({} distinct, {} occurrences):",
            coverage.unsupported_pending_by_tag.len(),
            coverage.unsupported_pending()
        );
        for (tag, count) in top_counts(&coverage.unsupported_pending_by_tag, limit) {
            println!("  {count:>6}  {tag}");
        }

        println!(
            "\nAllowlisted tags ({} distinct, {} occurrences):",
            coverage.legacy_allowlisted_by_tag.len()
                + coverage.unsupported_allowlisted_by_tag.len(),
            coverage.legacy_allowlisted() + coverage.unsupported_allowlisted()
        );
        for (tag, count) in top_counts(&coverage.legacy_allowlisted_by_tag, limit) {
            println!("  {count:>6}  {tag}");
        }
        for (tag, count) in top_counts(&coverage.unsupported_allowlisted_by_tag, limit) {
            println!("  {count:>6}  {tag}  (unsupported)");
        }
    } else if json {
        let value = serde_json::json!({
            "provenance": {
                "rules_fingerprint": pack.header.rules_fingerprint,
                "data_ref": pack.header.data_ref,
                "game_mode": pack.header.game_mode,
            },
            "coverage": report.coverage,
            "patch_operations": report.patch_operations,
            "diagnostics": report.diagnostics,
            "error_diagnostics": report.error_diagnostics,
            "races": pack.races.len(),
            "classes": pack.classes.len(),
            "skills": pack.skills.len(),
            "spells": pack.spells.len(),
            "equipment": pack.equipment.len(),
            "equipment_modifiers": pack.equipment_modifiers.len(),
            "deities": pack.deities.len(),
            "domains": pack.domains.len(),
            "variants": pack.variants.len(),
            "kits": pack.kits.len(),
            "templates": pack.templates.len(),
            "abilities": pack.abilities.len(),
            "ability_categories": pack.ability_categories.len(),
            "creature_trait_records": pack.creature_trait_records.len(),
            "companion_mods": pack
                .companion_mods
                .values()
                .map(|rows| rows.len())
                .sum::<usize>(),
            "sizes": pack.sizes.len(),
            "stats": pack.stats.len(),
            "alignments": pack.alignments.len(),
            "spell_effects": report.spell_effects,
            "psionic_effects": report.psionic_effects,
            "progressions": pack.progressions.len(),
        });
        println!("{}", serde_json::to_string_pretty(&value)?);
    } else {
        println!("Rules fingerprint:   {}", pack.header.rules_fingerprint);
        if let Some(data_ref) = &pack.header.data_ref {
            println!("Data ref:            {data_ref}");
        }
        println!("Entities:            {}", report.coverage.entities);
        println!("Lowered effects:     {}", report.coverage.lowered_effects);
        println!("Legacy tags:         {}", report.coverage.legacy_tags);
        println!("Unsupported tags:    {}", report.coverage.unsupported_tags);
        println!("Tag occurrences:     {}", report.coverage.tag_occurrences);
        println!(
            "Known tag occurrences: {}",
            report.coverage.known_tag_occurrences
        );
        println!("Pack entities:       {}", pack.entities.len());
        println!("Races:               {}", pack.races.len());
        println!("Classes:             {}", pack.classes.len());
        println!("Skills:              {}", pack.skills.len());
        println!("Spells:              {}", pack.spells.len());
        println!("Equipment:           {}", pack.equipment.len());
        println!("Equipment modifiers: {}", pack.equipment_modifiers.len());
        println!("Deities:             {}", pack.deities.len());
        println!("Domains:             {}", pack.domains.len());
        println!("Variants:            {}", pack.variants.len());
        println!("Progressions:        {}", pack.progressions.len());
        println!();
        for (category, coverage) in &report.coverage.by_category {
            println!(
                "  {category:<16} entities={:<6} tags={:<6} known={:<6} legacy={:<6}",
                coverage.entities,
                coverage.tag_occurrences,
                coverage.known_tag_occurrences,
                coverage.legacy_tags
            );
        }
    }
    Ok(())
}

pub(crate) fn run_import_foundry(args: ImportFoundryArgs) -> Result<()> {
    let ImportFoundryArgs {
        actor,
        out,
        rule_profile,
        id,
    } = args;
    let bytes =
        std::fs::read(&actor).with_context(|| format!("failed to read {}", actor.display()))?;
    let mut report = import_foundry_actor_json(&bytes)
        .with_context(|| format!("failed to import Foundry actor JSON {}", actor.display()))?;

    if let Some(override_id) = id {
        let trimmed = override_id.trim();
        if trimmed.is_empty() {
            bail!("--id cannot be empty");
        }
        report.draft.id = trimmed.to_string();
    }

    let profile_spec = rule_profile
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| report.detected_system.default_profile_slug());
    let (source_path, pack) = load_pack_from_args(None, Some(profile_spec), false)?;

    let envelope = NativeSaveEnvelope::new(
        report.draft,
        pack.header.rules_fingerprint.clone(),
        pack.header.data_ref.clone(),
    )
    .with_pcc(Some(source_path.display().to_string()))
    .with_computed_extensions(&pack.mounted_extensions);

    save_envelope(&out, &envelope)?;

    println!(
        "imported {} ({}) [system: {}, lens: {}, schema: {}] -> {}",
        envelope.character.name,
        envelope.character.id,
        report.detected_system.as_str(),
        envelope
            .character
            .active_lens_id
            .as_ref()
            .map(|l| l.as_str())
            .unwrap_or("default"),
        envelope.schema,
        out.display()
    );
    if report.warnings.is_empty() {
        println!("warnings: none");
    } else {
        println!("warnings ({}):", report.warnings.len());
        for warning in &report.warnings {
            println!("  - {warning}");
        }
    }
    Ok(())
}
