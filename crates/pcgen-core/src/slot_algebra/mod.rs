//! `(SlotTree, ▷, ⊗)` Algebraic Progression & Archetype Composition Engine.
//!
//! - Strict root partition into `chassis.*` (per-frame HD, BAB, saves, skill points,
//!   class skills) and `features.*` (class features, `DecisionSlot`s, first-class
//!   `SlotPayload::MagicTrack` nodes, `ScalingTrackGrant`s, and `Container`s),
//!   allowing Prestige Classes such as *Evangelist (Aligned Class)* to advance
//!   `effective_level(target_class, features)` cleanly without altering `chassis.*`.
//! - 4-kind conflict lattice (`PatchKind`: `Remove`, `Replace`, `Alter`, `Add`) with
//!   strictly commutative patch composition [`compose_patches`] (`⊗`) and atomic
//!   application [`apply_patch`] (`▷`), eliminating archetype powerset explosions.

pub mod algebra;
pub mod nodes;
pub mod patch;
pub mod path;
pub mod progression;

#[cfg(test)]
mod tests;

pub use algebra::{apply_patch, apply_patches, compose_all_patches, compose_patches};
pub use nodes::{
    AttrValue, ChassisSpec, ChassisValue, DecisionSlotSpec, DomainQuery, FeatureGrant,
    MagicPowerSource, MagicTrackSpec, PrepModel, RebindCadence, SaveGrades, ScalingTrackGrant,
    SlotNode, SlotPayload, SlotPoolKind, SlotTree, SpontaneousConversionRule, StandingGuard,
};
pub use patch::{
    AlterDelta, AttrDelta, ChassisAlter, DecisionSlotAlter, FeatureGrantAlter, MagicTrackAlter,
    PatchKind, PatchOp, PayloadAlter, ScalingTrackAlter, SlotConflict, SlotConflictError,
    SlotConflictReason, SlotPatch,
};
pub use path::{
    ancestor_paths, is_strict_ancestor, parent_path, path_depth, slot_partition,
    validate_slot_path, SlotPartition, CHASSIS_BAB_GRADE, CHASSIS_CLASS_SKILLS,
    CHASSIS_CONTAINER_KIND, CHASSIS_HIT_DIE, CHASSIS_SAVE_GRADES, CHASSIS_SKILL_POINTS,
};
pub use progression::{
    compute_class_level_split, project_class_tree, AlignedClassAdvance, ClassLevelSplit,
    ProjectedClassTree, ProjectedFeatureNode,
};
