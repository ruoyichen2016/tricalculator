//! Deterministic core evaluation engine, build audit, and character snapshot model.
//!
//! Separated from encounter/class-action resolvers in `pcgen-engine` so `pcgen-builder`,
//! `pcgen-cli`, and `pcgen-output` compile against pure character evaluation without
//! pulling ~100k LOC of encounter actions into their dependency graph.

pub mod error;
pub use error::{EngineError, EngineResult};

pub mod bab;
pub mod bonus_feats;
pub mod bonuses;
pub mod build;
pub mod derived;
pub mod draft;
pub mod effects;
pub mod engine;
pub mod lens_diff;
pub mod lens_eval;
pub mod magic;
pub mod mechanism_eval;
pub mod native_overrides;
pub mod non_vancian;
pub mod play_queries;
pub mod pools;
pub mod progression;
pub mod snapshot;
pub mod subordinate_eval;
pub mod variables;
pub mod wield_eval;

pub use bab::{compute_bab, derive_prereq_bab};
pub use draft::{
    default_character_type, CharacterDraft, ClassLevelSummary, DraftCompanion, DraftSpell,
};
pub use effects::{
    advance_draft_creature_body, apply_effects, apply_monster_advancement, EffectState,
};
pub use engine::{lane_summary, Engine, ProvenanceTerm, StatProvenance};
pub use lens_diff::{
    compare_draft_across_lenses, lens_display_label, LensDiffColumn, LensDiffReport, LensDiffRow,
};
pub use progression::{evaluate_class_formula, ClassProgress};
pub use snapshot::{
    alignment_morality, AbilityPoolUsage, BoundVestigeSnapshot, CharacterSnapshot,
    ClassInteraction, CompanionSnapshot, DomainValidity, IncarnumSnapshot, MartialAdeptSnapshot,
    MartialTrackSnapshot, PactBindingSnapshot, ShadowMagicSnapshot, SnapshotDomain,
    SnapshotValidity, SpellEffectApplication, TruenamingSnapshot, TurningMode, TurningSnapshot,
};
