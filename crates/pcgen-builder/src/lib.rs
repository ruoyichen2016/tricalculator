//! Application service layer for native character storage and workflows.
//!
//! The builder crate sits between `pcgen-engine-core` and the CLI/Web front ends.
//! It owns the native save envelope, a file-based character repository with
//! cross-process locking and undo/redo history, bundle validation helpers, and
//! rule-pack-aware creation / level-up workflows.

mod bundle;
pub mod creation;
mod error;
pub mod extension_quarantine;
mod history;
pub mod point_buy;
mod repository;

pub use bundle::{
    filter_by_fingerprint, group_by_fingerprint, validate_bundle, validate_bundle_fingerprint,
    BundleReport,
};
pub use creation::{
    apply_level_up, collect_draft_archetypes_by_class, create_draft, create_draft_with_engine,
    effective_draft_rule_lens, effective_favored_class_lens, equipment_cost, evaluate_draft_fcbs,
    format_fcb_diagnostic, format_fcb_progress_label, group_progression_tiers,
    group_races_by_family, is_playable_character_lineage, is_standard_fcb_slope, level_up_draft,
    normalize_class_family, parse_acquired_template_spec, parse_fcb_slope, parse_fcb_spec,
    preview_archetype_stack, preview_creature_body, preview_draft_archetypes, preview_level_up,
    preview_racial_art_stack, starting_gold_for_class, validate_and_merge_fcb_choices,
    validate_archetype_stack, validate_draft_archetypes, validate_draft_creature_body,
    validate_racial_art_stack, variant_to_slot_patch, ArchetypeConflictDetail, ArchetypeEntry,
    ArchetypeStackPreview, CreateRequest, CreateSpell, CreatureBodyPreview, FcbValidationContext,
    LevelUpLane, LevelUpRequest, MonsterProgressionGroup, RaceBranchEntry, RaceFamilyGroup,
    RaceFamilyTree, RacialArtConflictDetail, RacialArtEntry, RacialArtStackPreview,
    ResolvedRacialTrait,
};
pub use error::BuilderError;
pub use extension_quarantine::{
    collect_referenced_external_symbols, compute_minimal_extension_pins,
    evaluate_extension_quarantine, load_current_and_verify_bytes, parse_current_envelope_bytes,
    synchronize_envelope_extension_pins, AuditNotice, Diagnostic, DomainQuarantineStatus,
    SaveLoadOutcome,
};
pub use history::{CharacterVersion, VersionSummary};
pub use pcgen_engine_core::{lens_eval, wield_eval};
pub use repository::{
    sanitize_id, summary, CharacterRepository, CharacterSummary, NativeSaveEnvelope,
    APPLICATION_VERSION, SAVE_SCHEMA,
};
