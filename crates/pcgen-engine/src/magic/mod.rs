//! Shared casting progression, access and spell transformations.

mod armor;
mod catalog;
mod entry;
mod metadata;
mod preview;
mod preview_effects;
mod preview_metamagic;
mod preview_validation;
mod progression;

pub use catalog::AccessibleSpell;
pub use entry::{EntryReport, EntryRequirement};
pub use preview::CastResolution;
pub use progression::casting_levels;

pub(crate) use armor::{base_armored_casting_rank, has_battle_caster};
pub(crate) use metadata::{
    class_magic, class_magic_with_index, native_prohibited_schools, policy_dc_ability,
    serde_rule_name,
};
pub(crate) use progression::psionic_levels;
