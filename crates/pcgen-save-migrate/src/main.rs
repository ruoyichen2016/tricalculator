//! Standalone CLI utility for migrating legacy PCGen-Rust saves, bundles, and
//! character repository directories to the current native `SAVE_SCHEMA`.

use clap::Parser;
use pcgen_save_migrate::{format_migration_summary_text, run_migration_target, MigrateResult};
use std::path::PathBuf;
use std::process::ExitCode;

#[derive(Debug, Parser)]
#[command(
    name = "pcgen-save-migrate",
    version,
    about = "Migrate legacy PCGen-Rust native character saves, bundles, and directories to current SAVE_SCHEMA"
)]
struct Cli {
    /// Input native save file, bundle JSON, or character repository directory.
    #[arg(long = "in", value_name = "PATH")]
    input: PathBuf,
    /// Output file or directory path (conflicts with --in-place).
    #[arg(long = "out", value_name = "PATH", conflicts_with = "in_place")]
    out: Option<PathBuf>,
    /// Rewrite migrated files in place (conflicts with --out).
    #[arg(long = "in-place", conflicts_with = "out")]
    in_place: bool,
    /// Inspect and report migrations without writing any files.
    #[arg(long = "dry-run")]
    dry_run: bool,
    /// Emit structured JSON summary output instead of plain text.
    #[arg(long = "json")]
    json: bool,
}

fn run(cli: Cli) -> MigrateResult<()> {
    let summary = run_migration_target(&cli.input, cli.out.as_deref(), cli.in_place, cli.dry_run)?;
    if cli.json {
        println!("{}", serde_json::to_string_pretty(&summary)?);
    } else {
        println!("{}", format_migration_summary_text(&summary));
    }
    Ok(())
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    match run(cli) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("error: {err}");
            ExitCode::FAILURE
        }
    }
}
