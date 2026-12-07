//! Canonical `SlotPath` partitioning (`chassis.*`, `features.*`, `traits.*`) and hierarchy utilities.

use crate::coords::SlotPath;
use crate::{CoreError, CoreResult};
use serde::{Deserialize, Serialize};

/// Canonical `chassis.*` slot paths populated on every class [`crate::slot_algebra::SlotTree`].
pub const CHASSIS_CONTAINER_KIND: &str = "chassis.container_kind";
pub const CHASSIS_HIT_DIE: &str = "chassis.hit_die";
pub const CHASSIS_BAB_GRADE: &str = "chassis.bab_grade";
pub const CHASSIS_SAVE_GRADES: &str = "chassis.save_grades";
pub const CHASSIS_SKILL_POINTS: &str = "chassis.skill_points";
pub const CHASSIS_CLASS_SKILLS: &str = "chassis.class_skills";

/// Explicit top-level root partition of a `SlotTree`.
///
/// Separating per-frame `Chassis` properties from `Features` progression allows
/// prestige classes such as *Evangelist (Aligned Class)* to advance
/// `effective_level(target_class, features)` cleanly without altering `chassis.*`.
/// Racial `SlotTree`s place replaceable racial traits under `traits.*` so Alternate
/// Racial Traits (ART) and Variant Heritages compose through the exact same
/// `(SlotTree, ▷, ⊗)` algebra with deterministic [`crate::slot_algebra::SlotConflictError`]s.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SlotPartition {
    /// Per-frame class chassis (`hit_die`, `bab_grade`, `save_grades`, `skill_points`, `class_skills`).
    Chassis,
    /// Class feature progression (`FeatureGrant`, `DecisionSlot`, `MagicTrack`, `ScalingTrackGrant`, `Container`).
    Features,
    /// Racial trait nodes and Alternate Racial Trait replacement slots (`traits.*`).
    Traits,
}

impl SlotPartition {
    /// Canonical root segment name (`"chassis"`, `"features"`, or `"traits"`).
    pub const fn root_segment(self) -> &'static str {
        match self {
            Self::Chassis => "chassis",
            Self::Features => "features",
            Self::Traits => "traits",
        }
    }
}

/// Validate a hierarchical [`SlotPath`] and return its root [`SlotPartition`].
///
/// Valid paths have at least two dot-separated segments (`<partition>.<segment>...`),
/// where `<partition>` is strictly `"chassis"`, `"features"`, or `"traits"` and every
/// segment is non-empty and consists of ASCII alphanumerics, `_`, `-`, or `:`.
pub fn validate_slot_path(path: &SlotPath) -> CoreResult<SlotPartition> {
    let raw = path.as_str();
    if raw.is_empty() {
        return Err(CoreError::invalid_input("slot path must not be empty"));
    }

    let mut segments = raw.split('.');
    let root = match segments.next() {
        Some(seg) => seg,
        None => {
            return Err(CoreError::invalid_input(
                "slot path is missing root partition",
            ))
        }
    };

    let partition = match root {
        "chassis" => SlotPartition::Chassis,
        "features" => SlotPartition::Features,
        "traits" => SlotPartition::Traits,
        other => {
            return Err(CoreError::invalid_input(format!(
                "slot path '{raw}' must start with 'chassis.', 'features.', or 'traits.', found '{other}'"
            )));
        }
    };

    let mut count = 1usize;
    for seg in segments {
        if seg.is_empty() {
            return Err(CoreError::invalid_input(format!(
                "slot path '{raw}' contains an empty segment"
            )));
        }
        if !seg
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b':'))
        {
            return Err(CoreError::invalid_input(format!(
                "slot path '{raw}' contains invalid characters in segment '{seg}'"
            )));
        }
        count += 1;
    }

    if count < 2 {
        return Err(CoreError::invalid_input(format!(
            "slot path '{raw}' must contain at least one segment under '{root}.'"
        )));
    }

    Ok(partition)
}

/// Return the root [`SlotPartition`] for a valid path, or `None` if invalid.
pub fn slot_partition(path: &SlotPath) -> Option<SlotPartition> {
    validate_slot_path(path).ok()
}

/// Number of dot-separated segments in `path` (e.g. `features.ki_pool` has depth 2).
pub fn path_depth(path: &SlotPath) -> usize {
    if path.is_empty() {
        0
    } else {
        path.as_str().split('.').count()
    }
}

/// Return the immediate parent [`SlotPath`] for nodes nested below depth 2
/// (e.g. `features.ki_pool.ki_power_12` -> `Some(features.ki_pool)`).
///
/// Direct children of the root partitions (`chassis.*` or `features.*` at depth 2)
/// return `None` because the two root partitions always exist implicitly.
pub fn parent_path(path: &SlotPath) -> Option<SlotPath> {
    let raw = path.as_str();
    let (prefix, _) = raw.rsplit_once('.')?;
    if prefix.contains('.') {
        Some(SlotPath::new(prefix))
    } else {
        None
    }
}

/// True iff `ancestor` is a strict dot-segment prefix of `descendant`.
///
/// For example, `features.ki_pool` is a strict ancestor of `features.ki_pool.ki_power_12`,
/// whereas `features.ki` is NOT an ancestor of `features.ki_pool`.
pub fn is_strict_ancestor(ancestor: &SlotPath, descendant: &SlotPath) -> bool {
    let anc = ancestor.as_str();
    let desc = descendant.as_str();
    desc.len() > anc.len() && desc.starts_with(anc) && desc.as_bytes()[anc.len()] == b'.'
}

/// Collect all strict ancestor [`SlotPath`]s of `path` from shallowest (depth 2)
/// down to its immediate parent.
pub fn ancestor_paths(path: &SlotPath) -> Vec<SlotPath> {
    let mut ancestors = Vec::new();
    let mut cursor = parent_path(path);
    while let Some(parent) = cursor {
        let next = parent_path(&parent);
        ancestors.push(parent);
        cursor = next;
    }
    ancestors.reverse();
    ancestors
}
