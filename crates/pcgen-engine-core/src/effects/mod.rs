//! Rule IR execution.
//!
//! Collects active entities, expands `Grant` / `AUTO` closures, evaluates
//! `DefineVariable` and `ModifyFormula`, applies modifiers to a runtime
//! variable table, and records `CHOOSE` resolution.

mod body;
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

pub use body::{advance_draft_creature_body, apply_monster_advancement};
pub(crate) use body::{draft_all_template_names, resolve_draft_creature_body};
pub(crate) use choices::bind_choices;
pub use execution::apply_effects_with_index;
pub use index::PackEffectIndex;
pub(crate) use index::{class_level_is_active, equipment_matches_draft};
pub use predicates::{predicate_holds, predicate_result};
pub use skills::class_skill_names_for_class;
pub(crate) use skills::skill_requirement_rank_cap;
pub use state::normalized;
