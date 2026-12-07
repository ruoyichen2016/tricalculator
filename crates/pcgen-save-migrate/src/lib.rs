//! Externalized legacy save conversion and retired-field inheritance crate.
//!
//! All legacy save schema upcasting (`SAVE_SCHEMA` `1`/`2` -> `3`) and retired
//! field inheritance (`ClassPlay` -> `EncounterLedger`, ancestry/template
//! inheritance) live strictly in this crate so `pcgen-core`, `pcgen-engine-core`,
//! `pcgen-engine`, `pcgen-builder`, `pcgen-output`, `pcgen-tex`, and
//! `pcgen-import` remain 100% pure current-schema crates.

pub mod ancestry_upcast;
pub mod class_play_upcast;
pub mod envelope_upcast;
pub mod error;

pub use ancestry_upcast::upcast_legacy_ancestry_and_templates;
pub use class_play_upcast::upcast_legacy_class_play_into_ledger;
pub use envelope_upcast::{
    format_migration_summary_text, list_migrating, load_migrating, load_migrating_with_extensions,
    load_migrating_with_report, migrate_and_verify_bytes, migrate_bundle_bytes,
    migrate_bundle_value, migrate_file, migrate_repository_dir, migrate_repository_dir_to,
    migrate_save_bytes, migrate_save_value, run_migration_target, DirectoryMigrationSummary,
    FileMigrationOutcome, MigrationReport, MigrationRunSummary, SavePayloadKind,
    LEGACY_SAVE_SCHEMA,
};
pub use error::{MigrateError, MigrateResult};
