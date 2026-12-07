use crate::args::{CompareLensesArgs, CompareLensesFormat};
use crate::rules::resolve_evaluation_engine;
use anyhow::{bail, Context, Result};
use pcgen_core::coords::LensId;
use pcgen_core::facet_mask::CutSpec;
use pcgen_core::rule_lens::RuleLens;
use pcgen_core::CompiledRulePack;
use pcgen_engine_core::{compare_draft_across_lenses, CharacterDraft, LensDiffReport, LensDiffRow};
use pcgen_import::books::presets::load_core_lens_file;
use pcgen_import::{draft_from_pcg, parse_pcg_draft_file};
use pcgen_save_migrate::migrate_and_verify_bytes;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

pub(crate) fn run_compare_lenses(args: CompareLensesArgs) -> Result<()> {
    let engine = resolve_evaluation_engine(&args.rules)?;
    let mut pack = engine.into_pack();

    let draft = load_target_draft(&args.target, args.characters_dir.as_deref(), &pack)?;
    let lenses = resolve_lenses(&mut pack, &args.lenses, &args.lens_files)?;

    let mut report = compare_draft_across_lenses(&pack, &draft, &lenses)
        .map_err(|err| anyhow::anyhow!("{err}"))
        .context("failed to compare character across rule lenses")?;

    if args.only_changes {
        report.rows.retain(|row| row.changed);
        report.skill_rows.retain(|row| row.changed);
    }

    match args.format {
        CompareLensesFormat::Json => {
            println!("{}", serde_json::to_string_pretty(&report)?);
        }
        CompareLensesFormat::Markdown => {
            print!("{}", render_markdown(&report));
        }
        CompareLensesFormat::Text => {
            print!("{}", render_text(&report));
        }
    }
    Ok(())
}

fn load_target_draft(
    target: &str,
    characters_dir: Option<&Path>,
    pack: &CompiledRulePack,
) -> Result<CharacterDraft> {
    let direct = Path::new(target);
    let path = if direct.is_file() {
        direct.to_path_buf()
    } else {
        resolve_save_by_id(target, characters_dir)?
    };

    let is_json = path
        .extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("json"));
    if is_json {
        let bytes =
            std::fs::read(&path).with_context(|| format!("failed to read {}", path.display()))?;
        let raw_val: serde_json::Value = serde_json::from_slice(&bytes)
            .with_context(|| format!("failed to parse {}", path.display()))?;
        if raw_val.get("schema").is_some() && raw_val.get("character").is_some() {
            let outcome = migrate_and_verify_bytes(&bytes, &pack.mounted_extensions)
                .with_context(|| format!("failed to load native save {}", path.display()))?;
            Ok(outcome.envelope.character)
        } else {
            let draft: CharacterDraft = serde_json::from_value(raw_val)
                .with_context(|| format!("failed to parse CharacterDraft {}", path.display()))?;
            Ok(draft)
        }
    } else {
        let pcg = parse_pcg_draft_file(&path)
            .with_context(|| format!("failed to read {}", path.display()))?;
        Ok(draft_from_pcg(pcg))
    }
}

fn resolve_save_by_id(target: &str, characters_dir: Option<&Path>) -> Result<PathBuf> {
    let dir = characters_dir
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("characters"));
    let trimmed = target.trim();
    if trimmed.is_empty() {
        bail!("character save path or ID cannot be empty");
    }
    let filename = if trimmed.ends_with(".json") {
        trimmed.to_string()
    } else {
        format!("{trimmed}.json")
    };
    let candidate = dir.join(filename);
    if candidate.is_file() {
        return Ok(candidate);
    }
    bail!(
        "character save `{target}` not found as a file or in `{}`",
        dir.display()
    );
}

fn resolve_lenses(
    pack: &mut CompiledRulePack,
    lenses_csv: &str,
    lens_files: &[PathBuf],
) -> Result<Vec<RuleLens>> {
    let mut resolved = Vec::new();

    for raw in lenses_csv.split(',') {
        let token = raw.trim();
        if token.is_empty() {
            continue;
        }
        let lens = lookup_or_builtin_lens(pack, token)?;
        push_unique_lens(&mut resolved, lens);
    }

    for path in lens_files {
        let (lens, maybe_cut) = load_external_lens_file(path)?;
        if let Some(cut) = maybe_cut {
            pack.skill_cuts.insert(cut.id.clone(), cut);
        }
        pack.rule_lenses.insert(lens.id.clone(), lens.clone());
        push_unique_lens(&mut resolved, lens);
    }

    if resolved.is_empty() {
        bail!("no rule lenses specified; pass --lenses <id,...> and/or --lens-file <path>");
    }
    Ok(resolved)
}

fn push_unique_lens(list: &mut Vec<RuleLens>, lens: RuleLens) {
    if let Some(existing) = list.iter_mut().find(|item| item.id == lens.id) {
        *existing = lens;
    } else {
        list.push(lens);
    }
}

fn lookup_or_builtin_lens(pack: &CompiledRulePack, raw_id: &str) -> Result<RuleLens> {
    let id = LensId::new(raw_id);
    if let Some(found) = pack.rule_lenses.get(&id) {
        return Ok(found.clone());
    }
    match raw_id.to_ascii_lowercase().as_str() {
        "dnd30" | "3.0" | "30e" => Ok(RuleLens::dnd30()),
        "dnd35" | "3.5" | "35e" => Ok(RuleLens::dnd35()),
        "pf1_core" | "pf1" | "pf1e" => Ok(RuleLens::pf1_core()),
        "pf1_unchained" | "unchained" => Ok(RuleLens::pf1_unchained()),
        _ => {
            let mut available: Vec<&str> = pack.rule_lenses.keys().map(LensId::as_str).collect();
            available.sort_unstable();
            if available.is_empty() {
                bail!(
                    "unknown rule lens `{raw_id}` (built-in IDs: dnd30, dnd35, pf1_core, pf1_unchained)"
                );
            }
            bail!(
                "unknown rule lens `{raw_id}` (available lenses: {})",
                available.join(", ")
            );
        }
    }
}

fn load_external_lens_file(path: &Path) -> Result<(RuleLens, Option<CutSpec>)> {
    let is_json = path
        .extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("json"));
    if is_json {
        let bytes = std::fs::read(path)
            .with_context(|| format!("failed to read lens file {}", path.display()))?;
        let val: serde_json::Value = serde_json::from_slice(&bytes)
            .with_context(|| format!("failed to parse JSON lens file {}", path.display()))?;
        if let Some(lens_val) = val.get("lens") {
            let lens: RuleLens = serde_json::from_value(lens_val.clone())
                .with_context(|| format!("invalid `lens` field in {}", path.display()))?;
            let cut = match val.get("cut") {
                Some(cut_val) if !cut_val.is_null() => Some(
                    serde_json::from_value::<CutSpec>(cut_val.clone())
                        .with_context(|| format!("invalid `cut` field in {}", path.display()))?,
                ),
                _ => None,
            };
            Ok((lens, cut))
        } else {
            let lens: RuleLens = serde_json::from_value(val)
                .with_context(|| format!("invalid RuleLens JSON in {}", path.display()))?;
            Ok((lens, None))
        }
    } else {
        let preset = load_core_lens_file(path)
            .map_err(|err| anyhow::anyhow!("{err}"))
            .with_context(|| format!("failed to load TOML lens file {}", path.display()))?;
        Ok((preset.lens, Some(preset.cut)))
    }
}

fn render_text(report: &LensDiffReport) -> String {
    let mut out = String::new();
    let lens_labels: Vec<&str> = report.columns.iter().map(|c| c.label.as_str()).collect();
    let _ = writeln!(
        out,
        "Lens Diff: {} ({}) — {} lens(es): [{}] | {} delta(s)",
        report.character_name,
        report.character_id,
        report.columns.len(),
        lens_labels.join(" vs "),
        report.changed_count
    );
    out.push('\n');

    write_text_table(&mut out, "Core Metrics", &lens_labels, &report.rows);
    if !report.skill_rows.is_empty() {
        out.push('\n');
        write_text_table(
            &mut out,
            "Projected Skills",
            &lens_labels,
            &report.skill_rows,
        );
    }
    out
}

fn write_text_table(out: &mut String, heading: &str, headers: &[&str], rows: &[LensDiffRow]) {
    let _ = writeln!(out, "== {heading} ==");
    if rows.is_empty() {
        out.push_str("(no matching rows)\n");
        return;
    }

    let mut metric_w = "Metric".len();
    let mut col_widths: Vec<usize> = headers.iter().map(|h| h.len()).collect();
    for row in rows {
        metric_w = metric_w.max(row.metric.len());
        for (idx, val) in row.values.iter().enumerate() {
            if let Some(w) = col_widths.get_mut(idx) {
                *w = (*w).max(val.len());
            }
        }
    }

    let _ = write!(out, "{:<3} | {:<metric_w$}", "Δ", "Metric");
    for (idx, header) in headers.iter().enumerate() {
        let w = col_widths.get(idx).copied().unwrap_or(header.len());
        let _ = write!(out, " | {:<w$}", header);
    }
    out.push('\n');

    let _ = write!(out, "{:-<3}-+-{:-<metric_w$}", "", "");
    for &w in &col_widths {
        let _ = write!(out, "-+-{:-<w$}", "");
    }
    out.push('\n');

    for row in rows {
        let mark = if row.changed { "*" } else { " " };
        let _ = write!(out, "{:<3} | {:<metric_w$}", mark, row.metric);
        for (idx, val) in row.values.iter().enumerate() {
            let w = col_widths.get(idx).copied().unwrap_or(val.len());
            let _ = write!(out, " | {:<w$}", val);
        }
        out.push('\n');
    }
}

fn render_markdown(report: &LensDiffReport) -> String {
    let mut out = String::new();
    let headers: Vec<&str> = report.columns.iter().map(|c| c.label.as_str()).collect();
    let _ = writeln!(
        out,
        "# Lens Diff: {} (`{}`)\n",
        escape_md(&report.character_name),
        escape_md(&report.character_id)
    );
    let _ = writeln!(
        out,
        "- **Lenses**: {}\n- **Differences detected**: {}\n",
        headers.join(" · "),
        report.changed_count
    );

    write_md_table(&mut out, "Core Comparison", &headers, &report.rows);
    if !report.skill_rows.is_empty() {
        out.push('\n');
        write_md_table(&mut out, "Projected Skills", &headers, &report.skill_rows);
    }
    out
}

fn write_md_table(out: &mut String, heading: &str, headers: &[&str], rows: &[LensDiffRow]) {
    let _ = writeln!(out, "## {heading}\n");
    if rows.is_empty() {
        out.push_str("_No matching rows._\n");
        return;
    }
    out.push_str("| Δ | Category | Metric |");
    for h in headers {
        let _ = write!(out, " {} |", escape_md(h));
    }
    out.push('\n');
    out.push_str("| :---: | --- | --- |");
    for _ in headers {
        out.push_str(" --- |");
    }
    out.push('\n');

    for row in rows {
        let mark = if row.changed { "**Δ**" } else { "" };
        let _ = write!(
            out,
            "| {mark} | {} | {} |",
            escape_md(&row.category),
            escape_md(&row.metric)
        );
        for val in &row.values {
            if row.changed {
                let _ = write!(out, " **{}** |", escape_md(val));
            } else {
                let _ = write!(out, " {} |", escape_md(val));
            }
        }
        out.push('\n');
    }
}

fn escape_md(raw: &str) -> String {
    raw.replace('|', "\\|").replace('\n', " ")
}
