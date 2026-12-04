//! Shared casting progression, access, entry checks, and spell transformations.

mod entry;
mod preview;
mod preview_effects;
mod preview_metamagic;
mod preview_validation;

pub use entry::{EntryReport, EntryRequirement};
pub use pcgen_engine_core::magic::{
    base_armored_casting_rank, casting_levels, class_magic, class_magic_with_index, find_class,
    has_battle_caster, native_prohibited_schools, policy_dc_ability, psionic_levels,
    resolve_arcane_failure_percent, serde_rule_name, AccessibleSpell, ArcaneFailureInput,
};
pub(crate) use preview::CastPreviewOptions;
pub use preview::CastResolution;
