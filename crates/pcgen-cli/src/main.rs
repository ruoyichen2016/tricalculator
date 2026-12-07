mod args;
mod commands;
mod helpers;
mod rules;

use anyhow::Result;
use args::{Cli, Command};
use clap::Parser;

/// Restore the default `SIGPIPE` behaviour on Unix so that piping output into
/// e.g. `head` terminates quietly instead of panicking on a failed `println!`.
#[cfg(unix)]
fn reset_sigpipe() {
    // SAFETY: `signal` with `SIG_DFL` is async-signal-safe and has no Rust-level
    // invariants; it only restores the process default for `SIGPIPE`.
    unsafe {
        libc::signal(libc::SIGPIPE, libc::SIG_DFL);
    }
}

#[cfg(not(unix))]
fn reset_sigpipe() {}

fn main() -> Result<()> {
    reset_sigpipe();
    let cli = Cli::parse();
    match cli.command {
        Command::Demo => commands::evaluate::run_demo(),
        Command::Transpile { pcc, out } => commands::import::run_transpile(&pcc, &out),
        Command::PackInfo { pack, json } => commands::import::run_pack_info(&pack, json),
        Command::ImportReport(args) => commands::import::run_import_report(args),
        Command::ListRaces(args) => commands::inspect::run_list_races(args),
        Command::ListTemplates(args) => commands::inspect::run_list_templates(args),
        Command::ListVariants(args) => commands::inspect::run_list_variants(args),
        Command::ParsePcg { pcg, format } => commands::evaluate::run_parse_pcg(&pcg, format),
        Command::Recalculate(args) => commands::evaluate::run_recalculate(args),
        Command::Export {
            pcg,
            rules,
            format,
            theme,
            out,
        } => commands::evaluate::run_export(&pcg, &rules, format, theme, out.as_deref()),
        Command::EvaluatePcg { pcg, rules, format } => {
            commands::evaluate::run_evaluate_pcg(&pcg, &rules, format)
        }
        Command::Evaluate {
            draft,
            rules,
            format,
        } => commands::evaluate::run_evaluate(&draft, &rules, format),
        Command::Create(args) => commands::character::run_create(args),
        Command::LevelUp(args) => commands::character::run_level_up(args),
        Command::Undo { draft, dry_run } => commands::history::run_undo(&draft, dry_run),
        Command::Redo { draft, dry_run } => commands::history::run_redo(&draft, dry_run),
        Command::History { draft, format } => commands::history::run_history(&draft, format),
        Command::ExportAll { dir, out } => commands::bundle::run_export_all(&dir, out.as_deref()),
        Command::ImportBundle(args) => commands::bundle::run_import_bundle(args),
        Command::Delete(args) => commands::bundle::run_delete(args),
        Command::MigrateSave(args) => commands::bundle::run_migrate_save(args),
        Command::CompareLenses(args) => commands::lens_diff::run_compare_lenses(args),
        Command::ImportFoundry(args) => commands::import::run_import_foundry(args),
        Command::Play(args) => commands::play::run_play(args),
        Command::BatchExport(args) => commands::bundle::run_batch_export(args),
    }
}
