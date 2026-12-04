use crate::args::{CliOutputFormat, EvalRuleSourceArgs, RecalculateArgs, TextOrJsonFormat};
use crate::rules::{demo_draft, demo_engine, load_pack_from_args, resolve_evaluation_engine};
use anyhow::{Context, Result};
use pcgen_engine_core::{CharacterDraft, Engine};
use pcgen_import::{draft_from_pcg, parse_pcg_draft_file};
use pcgen_output::{render, render_json, render_text, OutputFormat};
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

pub(crate) fn run_recalculate(args: RecalculateArgs) -> Result<()> {
    let RecalculateArgs {
        rules,
        pcg,
        summary,
        format,
    } = args;
    let draft =
        parse_pcg_draft_file(&pcg).with_context(|| format!("failed to read {}", pcg.display()))?;
    let (_, pack) =
        load_pack_from_args(rules.pcc.as_deref(), rules.rule_profile.as_deref(), false)?;
    let snapshot = Engine::new(pack).evaluate(&draft_from_pcg(draft));
    let output_format = OutputFormat::from(format);
    if summary && output_format == OutputFormat::Text {
        print!("{}", render_text(&snapshot));
    } else {
        print!("{}", render(&snapshot, output_format)?);
    }
    Ok(())
}

pub(crate) fn run_export(
    pcg: &Path,
    rules: &EvalRuleSourceArgs,
    format: CliOutputFormat,
) -> Result<()> {
    let draft =
        parse_pcg_draft_file(pcg).with_context(|| format!("failed to read {}", pcg.display()))?;
    let engine = resolve_evaluation_engine(rules)?;
    let snapshot = engine.evaluate(&draft_from_pcg(draft));
    let output_format = OutputFormat::from(format);
    print!("{}", render(&snapshot, output_format)?);
    Ok(())
}

pub(crate) fn run_evaluate_pcg(
    pcg: &Path,
    rules: &EvalRuleSourceArgs,
    format: TextOrJsonFormat,
) -> Result<()> {
    let draft =
        parse_pcg_draft_file(pcg).with_context(|| format!("failed to read {}", pcg.display()))?;
    let engine = resolve_evaluation_engine(rules)?;
    let snapshot = engine.evaluate(&draft_from_pcg(draft));
    match format {
        TextOrJsonFormat::Json => println!("{}", render_json(&snapshot)?),
        TextOrJsonFormat::Text => print!("{}", render_text(&snapshot)),
    }
    Ok(())
}

pub(crate) fn run_evaluate(
    draft: &Path,
    rules: &EvalRuleSourceArgs,
    format: TextOrJsonFormat,
) -> Result<()> {
    let text = std::fs::read_to_string(draft)
        .with_context(|| format!("failed to read {}", draft.display()))?;
    let draft: CharacterDraft = serde_json::from_str(&text)
        .with_context(|| format!("failed to parse {}", draft.display()))?;
    let engine = resolve_evaluation_engine(rules)?;
    let snapshot = engine.evaluate(&draft);
    match format {
        TextOrJsonFormat::Json => println!("{}", render_json(&snapshot)?),
        TextOrJsonFormat::Text => print!("{}", render_text(&snapshot)),
    }
    Ok(())
}
