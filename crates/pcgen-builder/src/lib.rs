//! Application service layer for native character storage and workflows.
//!
//! The builder crate sits between `pcgen-engine-core` and the CLI/Web front ends.
//! It owns the native save envelope, a file-based character repository with
//! cross-process locking and undo/redo history, bundle validation helpers, and
//! rule-pack-aware creation / level-up workflows.

mod bundle;
pub mod creation;
mod error;
mod history;
pub mod point_buy;
mod repository;
pub mod save_migration;

pub use bundle::{
    filter_by_fingerprint, group_by_fingerprint, validate_bundle, validate_bundle_fingerprint,
    BundleReport,
};
pub use creation::{
    apply_level_up, create_draft, create_draft_with_engine, equipment_cost, level_up_draft,
    preview_level_up, starting_gold_for_class, CreateRequest, CreateSpell, LevelUpLane,
    LevelUpRequest,
};
pub use error::BuilderError;
pub use history::{CharacterVersion, VersionSummary};
pub use repository::{
    sanitize_id, summary, CharacterRepository, CharacterSummary, NativeSaveEnvelope,
    APPLICATION_VERSION, SAVE_SCHEMA,
};
pub use save_migration::{
    collect_referenced_external_symbols, compute_minimal_extension_pins,
    evaluate_extension_quarantine, load_and_verify_bytes, upcast_envelope_bytes, AuditNotice,
    Diagnostic, DomainQuarantineStatus, SaveLoadOutcome, LEGACY_SAVE_SCHEMA,
};
