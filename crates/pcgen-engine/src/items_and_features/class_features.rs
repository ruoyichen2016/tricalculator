//! Full-level native class features, independent of any example build.

pub(crate) use pcgen_engine_core::play_queries::class_features::{
    learned_spells, resolve_feature_values, resolve_feature_values_checked, sudden_pool,
    sudden_slots_checked, validate_replacements,
};
pub use pcgen_engine_core::play_queries::class_features::{
    ResolvedClassFeature, SuddenReplacement,
};

#[path = "class_features_parts/learning_and_summary.rs"]
mod learning_and_summary;
#[path = "class_features_parts/wu_jen_mastery_taboo.rs"]
mod wu_jen_mastery_taboo;
#[path = "class_features_parts/wu_jen_native_secrets.rs"]
mod wu_jen_native_secrets;
#[path = "class_features_parts/wu_jen_secrets_guardian.rs"]
mod wu_jen_secrets_guardian;
#[path = "class_features_parts/wu_jen_spellbooks.rs"]
mod wu_jen_spellbooks;

pub use learning_and_summary::FeatureSummary;
pub(crate) use learning_and_summary::{improved_cost, instant_uses, sudden_granted};
pub(crate) use wu_jen_spellbooks::GuardianSpiritSaveRoll;
