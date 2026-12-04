//! Rule IR execution.
//!
//! Collects active entities, expands `Grant` / `AUTO` closures, evaluates
//! `DefineVariable` and `ModifyFormula`, applies modifiers to a runtime
//! variable table, and records `CHOOSE` resolution.

mod bonuses;
mod choices;
mod execution;
mod index;
mod predicate_combat;
mod predicate_magic_gear;
mod predicates;
mod seed;
mod skills;
mod state;

#[cfg(test)]
mod tests;

pub use execution::apply_effects;
pub use index::ability_matches_draft;
pub use skills::class_skill_names;
pub use state::{AbilityTraits, ClassTraits, EffectState, TypedBonus};

pub(crate) use choices::bind_choices;
pub(crate) use execution::apply_effects_with_index;
pub(crate) use index::{class_level_is_active, equipment_matches_draft, PackEffectIndex};
pub(crate) use predicates::{predicate_holds, predicate_result};
pub(crate) use skills::{class_skill_names_for_class, skill_requirement_rank_cap};
pub(crate) use state::normalized;
