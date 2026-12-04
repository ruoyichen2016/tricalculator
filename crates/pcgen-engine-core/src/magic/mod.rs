//! Read-only casting progression, armor casting metadata, and spell catalogs.

pub mod armor;
pub mod catalog;
pub mod metadata;
pub mod progression;

pub use armor::{
    base_armored_casting_rank, has_battle_caster, resolve_arcane_failure_percent,
    ArcaneFailureInput,
};
pub use catalog::AccessibleSpell;
pub use metadata::{
    class_magic, class_magic_with_index, find_class, native_prohibited_schools, policy_dc_ability,
    serde_rule_name,
};
pub use progression::{casting_levels, psionic_levels};
