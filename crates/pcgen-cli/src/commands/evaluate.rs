use crate::args::{
    CliOutputFormat, CliSheetTheme, EvalRuleSourceArgs, RecalculateArgs, TextOrJsonFormat,
};
use crate::rules::{
    demo_draft, demo_engine, load_pack_from_source_args, resolve_evaluation_engine,
};
use anyhow::{Context, Result};
use pcgen_builder::{load_and_verify_bytes, SaveLoadOutcome};
use pcgen_core::coords::LensId;
use pcgen_engine_core::{CharacterDraft, CharacterSnapshot, Engine};
use pcgen_import::{draft_from_pcg, parse_pcg_draft_file};
use pcgen_output::{render, render_json, render_text};
use pcgen_tex::{
    compile_sheet_pdf_with_extras, render_sheet_with_extras, CompileConfig, SheetExtras,
    TexExportConfig,
};
use std::io::Write;
use std::path::Path;

pub(crate) fn run_demo() -> Result<()> {
    eprintln!(
        "[demo] rendering built-in Gestalt Demo with the 2-class demo engine (Fighter/Wizard only)"
    );
    let engine = demo_engine();
    let snapshot = engine.evaluate(&demo_draft());
    print!("{}", render_text(&snapshot));
    Ok(())
}

pub(crate) fn run_parse_pcg(pcg: &Path, format: TextOrJsonFormat) -> Result<()> {
    let draft =
        parse_pcg_draft_file(pcg).with_context(|| format!("failed to read {}", pcg.display()))?;
    match format {
        TextOrJsonFormat::Text => println!("{:#?}", draft),
        TextOrJsonFormat::Json => println!("{}", serde_json::to_string_pretty(&draft)?),
    }
    Ok(())
}

pub(crate) fn emit_sheet_output(
    engine: &Engine,
    draft: &CharacterDraft,
    snapshot: &CharacterSnapshot,
    format: CliOutputFormat,
    theme: CliSheetTheme,
    out: Option<&Path>,
) -> Result<()> {
    let tex_extras = || SheetExtras {
        weapons: snapshot.multi_modal_weapons.clone(),
        skill_cut: engine.effective_cut_spec(draft).cloned(),
        build_history: draft.build_history.clone(),
        ..SheetExtras::default()
    };
    let tex_cfg = TexExportConfig {
        theme: theme.into(),
        include_chronicle: true,
    };

    match format {
        CliOutputFormat::Tex => {
            let doc = render_sheet_with_extras(
                snapshot,
                &snapshot.active_rule_lens,
                &tex_cfg,
                &tex_extras(),
            )
            .context("failed to render LuaLaTeX character sheet")?;
            write_text_output(&doc.source, out)
        }
        CliOutputFormat::Pdf => {
            let pdf = compile_sheet_pdf_with_extras(
                snapshot,
                &snapshot.active_rule_lens,
                &tex_cfg,
                &tex_extras(),
                &CompileConfig::default(),
            )
            .context("failed to compile LuaLaTeX PDF character sheet")?;
            write_binary_output(&pdf.bytes, out)
        }
        other => {
            let Some(output_format) = other.to_output_format() else {
                return Ok(());
            };
            let rendered = render(snapshot, output_format)?;
            write_text_output(&rendered, out)
        }
    }
}

fn write_text_output(text: &str, out: Option<&Path>) -> Result<()> {
    if let Some(path) = out {
        if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
            std::fs::create_dir_all(parent)
                .with_context(|| format!("failed to create directory {}", parent.display()))?;
        }
        std::fs::write(path, text.as_bytes())
            .with_context(|| format!("failed to write {}", path.display()))?;
    } else {
        print!("{text}");
    }
    Ok(())
}

fn write_binary_output(bytes: &[u8], out: Option<&Path>) -> Result<()> {
    if let Some(path) = out {
        if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
            std::fs::create_dir_all(parent)
                .with_context(|| format!("failed to create directory {}", parent.display()))?;
        }
        std::fs::write(path, bytes)
            .with_context(|| format!("failed to write {}", path.display()))?;
    } else {
        let mut stdout = std::io::stdout().lock();
        stdout.write_all(bytes)?;
        stdout.flush()?;
    }
    Ok(())
}

fn load_character_input(
    path: &Path,
    engine: &Engine,
    lens_override: Option<&str>,
) -> Result<(CharacterDraft, Option<SaveLoadOutcome>)> {
    let is_json = path
        .extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("json"));
    let (mut draft, outcome) = if is_json {
        let bytes =
            std::fs::read(path).with_context(|| format!("failed to read {}", path.display()))?;
        let raw_val: serde_json::Value = serde_json::from_slice(&bytes)
            .with_context(|| format!("failed to parse {}", path.display()))?;
        if raw_val.get("schema").is_some() && raw_val.get("character").is_some() {
            let outcome = load_and_verify_bytes(&bytes, &engine.pack().mounted_extensions)
                .with_context(|| format!("failed to load native save {}", path.display()))?;
            let character = outcome.envelope.character.clone();
            (character, Some(outcome))
        } else {
            let character: CharacterDraft = serde_json::from_value(raw_val)
                .with_context(|| format!("failed to parse {}", path.display()))?;
            (character, None)
        }
    } else {
        let pcg = parse_pcg_draft_file(path)
            .with_context(|| format!("failed to read {}", path.display()))?;
        (draft_from_pcg(pcg), None)
    };
    if let Some(lens_id) = lens_override.map(str::trim).filter(|s| !s.is_empty()) {
        draft.active_lens_id = Some(LensId::new(lens_id));
    }
    Ok((draft, outcome))
}

pub(crate) fn run_recalculate(args: RecalculateArgs) -> Result<()> {
    let RecalculateArgs {
        rules,
        pcg,
        summary,
        format,
        theme,
        out,
    } = args;
    let (_, pack) = load_pack_from_source_args(&rules, false)?;
    let engine = Engine::new(pack);
    let (draft, outcome) = load_character_input(&pcg, &engine, rules.lens.as_deref())?;
    let mut snapshot = engine.evaluate(&draft);
    if let Some(outcome) = &outcome {
        outcome.apply_quarantine_to_snapshot(&mut snapshot);
    }
    if summary && format == CliOutputFormat::Text {
        write_text_output(&render_text(&snapshot), out.as_deref())
    } else {
        emit_sheet_output(&engine, &draft, &snapshot, format, theme, out.as_deref())
    }
}

pub(crate) fn run_export(
    pcg: &Path,
    rules: &EvalRuleSourceArgs,
    format: CliOutputFormat,
    theme: CliSheetTheme,
    out: Option<&Path>,
) -> Result<()> {
    let engine = resolve_evaluation_engine(rules)?;
    let (draft, outcome) = load_character_input(pcg, &engine, rules.lens.as_deref())?;
    let mut snapshot = engine.evaluate(&draft);
    if let Some(outcome) = &outcome {
        outcome.apply_quarantine_to_snapshot(&mut snapshot);
    }
    emit_sheet_output(&engine, &draft, &snapshot, format, theme, out)
}

pub(crate) fn run_evaluate_pcg(
    pcg: &Path,
    rules: &EvalRuleSourceArgs,
    format: TextOrJsonFormat,
) -> Result<()> {
    let engine = resolve_evaluation_engine(rules)?;
    let (draft, outcome) = load_character_input(pcg, &engine, rules.lens.as_deref())?;
    let mut snapshot = engine.evaluate(&draft);
    if let Some(outcome) = &outcome {
        outcome.apply_quarantine_to_snapshot(&mut snapshot);
    }
    match format {
        TextOrJsonFormat::Json => println!("{}", render_json(&snapshot)?),
        TextOrJsonFormat::Text => print!("{}", render_text(&snapshot)),
    }
    Ok(())
}

pub(crate) fn run_evaluate(
    draft_path: &Path,
    rules: &EvalRuleSourceArgs,
    format: TextOrJsonFormat,
) -> Result<()> {
    let engine = resolve_evaluation_engine(rules)?;
    let (draft, outcome) = load_character_input(draft_path, &engine, rules.lens.as_deref())?;
    let mut snapshot = engine.evaluate(&draft);
    if let Some(outcome) = &outcome {
        outcome.apply_quarantine_to_snapshot(&mut snapshot);
    }
    match format {
        TextOrJsonFormat::Json => println!("{}", render_json(&snapshot)?),
        TextOrJsonFormat::Text => print!("{}", render_text(&snapshot)),
    }
    Ok(())
}
