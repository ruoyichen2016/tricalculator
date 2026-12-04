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
