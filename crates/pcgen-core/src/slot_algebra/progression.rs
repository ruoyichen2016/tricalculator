//! `chassis.*` vs `features.*` progression projection supporting Prestige Classes
//! like *Evangelist (Aligned Class)* that advance `effective_level(target_class, features)`
//! cleanly without altering `chassis.*`.

use crate::abstract_values::ScalingTrackFormula;
use crate::coords::{ScalingTrackId, SlotPath};
use crate::rational::Rational;
use crate::slot_algebra::nodes::{
    ChassisSpec, DecisionSlotSpec, MagicTrackSpec, ScalingTrackGrant, SlotNode, SlotPayload,
    SlotTree, StandingGuard,
};
use crate::slot_algebra::patch::SlotConflictError;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Feature-only class advancement granted by a Prestige Class (e.g. *Evangelist*'s
/// *Aligned Class*, which advances `target_class`'s `features.*` at prestige levels 2..=10
/// while leaving `chassis.*` strictly controlled by each class's actual taken frames).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct AlignedClassAdvance {
    pub source_class_id: String,
    pub target_class_id: String,
    pub feature_levels: u32,
}

impl AlignedClassAdvance {
    pub fn new(
        source_class_id: impl Into<String>,
        target_class_id: impl Into<String>,
        feature_levels: u32,
    ) -> Self {
        Self {
            source_class_id: source_class_id.into(),
            target_class_id: target_class_id.into(),
            feature_levels,
        }
    }

    /// Compute aligned feature levels from a prestige class that skips its first
    /// `skipped_initial_levels` levels (e.g. `1` for *Evangelist*, where L2..=10 advance).
    pub fn from_prestige_levels(
        source_class_id: impl Into<String>,
        target_class_id: impl Into<String>,
        prestige_levels: u32,
        skipped_initial_levels: u32,
    ) -> Self {
        Self {
            source_class_id: source_class_id.into(),
            target_class_id: target_class_id.into(),
            feature_levels: prestige_levels.saturating_sub(skipped_initial_levels),
        }
    }
}

/// Separate per-frame `chassis.*` level count and effective `features.*` level for a class.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ClassLevelSplit {
    pub class_id: String,
    /// Actual levels taken in this class (governs `chassis.*`: HD, BAB, saves, skill points).
    pub chassis_levels: u32,
    /// Effective level governing `features.*` (`chassis_levels + aligned feature advances`).
    pub effective_feature_level: u32,
}

/// One unlocked `features.*` node together with its conjunctively inherited standing guards.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ProjectedFeatureNode {
    pub node: SlotNode,
    pub effective_standing_guards: BTreeSet<StandingGuard>,
}

/// Projected view of a class [`SlotTree`] under an explicit [`ClassLevelSplit`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ProjectedClassTree {
    pub class_id: String,
    pub level_split: ClassLevelSplit,
    /// Per-frame chassis specification extracted strictly from `chassis.*`.
    pub chassis: ChassisSpec,
    /// Unlocked `features.*` nodes (`unlock_level <= effective_feature_level`).
    pub active_features: BTreeMap<SlotPath, ProjectedFeatureNode>,
}

impl ProjectedClassTree {
    /// Active `SlotPayload::MagicTrack` nodes unlocked at `effective_feature_level`.
    pub fn active_magic_tracks(&self) -> Vec<(&SlotPath, &MagicTrackSpec)> {
        self.active_features
            .iter()
            .filter_map(|(path, item)| match &item.node.payload {
                SlotPayload::MagicTrack(spec) => Some((path, spec)),
                _ => None,
            })
            .collect()
    }

    /// Active `SlotPayload::DecisionSlot` nodes unlocked at `effective_feature_level`.
    pub fn active_decision_slots(&self) -> Vec<(&SlotPath, &DecisionSlotSpec)> {
        self.active_features
            .iter()
            .filter_map(|(path, item)| match &item.node.payload {
                SlotPayload::DecisionSlot(spec) => Some((path, spec)),
                _ => None,
            })
            .collect()
    }

    /// Active `SlotPayload::ScalingTrackGrant` nodes unlocked at `effective_feature_level`.
    pub fn active_scaling_grants(&self) -> Vec<(&SlotPath, &ScalingTrackGrant)> {
        self.active_features
            .iter()
            .filter_map(|(path, item)| match &item.node.payload {
                SlotPayload::ScalingTrackGrant(grant) => Some((path, grant)),
                _ => None,
            })
            .collect()
    }

    /// Evaluate the raw level contribution of this projected class along `track_id`
    /// using `effective_feature_level` frames and per-frame `max` coalescing.
    ///
    /// Notice that aligned prestige class advances increase `effective_feature_level`
    /// (scaling `features.*` tracks cleanly) without changing `chassis_levels`.
    pub fn effective_scaling_level(&self, track_id: &ScalingTrackId) -> Rational {
        let grants: Vec<&ScalingTrackGrant> = self
            .active_scaling_grants()
            .into_iter()
            .filter_map(|(_, grant)| {
                if &grant.track_id == track_id {
                    Some(grant)
                } else {
                    None
                }
            })
            .collect();

        if grants.is_empty() || self.level_split.effective_feature_level == 0 {
            return Rational::ZERO;
        }

        let per_frame_rates: Vec<Rational> = grants.iter().map(|g| g.rate).collect();
        let startup =
            grants
                .iter()
                .fold(Rational::ZERO, |acc, g| match acc.checked_add(g.startup) {
                    Some(sum) => sum,
                    None => acc,
                });
        let formula = ScalingTrackFormula::new(startup, None, Rational::ZERO, Rational::ZERO);
        let frames: Vec<&[Rational]> =
            vec![per_frame_rates.as_slice(); self.level_split.effective_feature_level as usize];
        formula.raw_level(&frames)
    }
}

/// Compute `ClassLevelSplit` for `class_id` given its actual taken levels and any
/// [`AlignedClassAdvance`] records targeting it.
pub fn compute_class_level_split(
    class_id: &str,
    actual_class_levels: u32,
    aligned_advances: &[AlignedClassAdvance],
) -> ClassLevelSplit {
    let bonus: u32 = aligned_advances
        .iter()
        .filter(|adv| adv.target_class_id.eq_ignore_ascii_case(class_id))
        .fold(0u32, |acc, adv| acc.saturating_add(adv.feature_levels));

    ClassLevelSplit {
        class_id: class_id.to_string(),
        chassis_levels: actual_class_levels,
        effective_feature_level: actual_class_levels.saturating_add(bonus),
    }
}

/// Project a class [`SlotTree`] under an explicit [`ClassLevelSplit`].
pub fn project_class_tree(
    tree: &SlotTree,
    level_split: ClassLevelSplit,
) -> Result<ProjectedClassTree, SlotConflictError> {
    tree.validate()?;
    let chassis = tree.extract_chassis()?;
    let mut active_features = BTreeMap::new();

    if level_split.effective_feature_level > 0 {
        for (path, node) in tree.feature_nodes() {
            if node.unlock_level > level_split.effective_feature_level {
                continue;
            }
            let ancestors_unlocked = tree
                .ancestors_of(path)
                .into_iter()
                .all(|anc| anc.unlock_level <= level_split.effective_feature_level);
            if !ancestors_unlocked {
                continue;
            }
            let effective_standing_guards = tree.effective_standing_guards(path);
            active_features.insert(
                path.clone(),
                ProjectedFeatureNode {
                    node: node.clone(),
                    effective_standing_guards,
                },
            );
        }
    }

    Ok(ProjectedClassTree {
        class_id: tree.class_id.clone(),
        level_split,
        chassis,
        active_features,
    })
}

impl SlotTree {
    /// Project this class `SlotTree` using an explicit [`ClassLevelSplit`].
    pub fn project_at(
        &self,
        level_split: ClassLevelSplit,
    ) -> Result<ProjectedClassTree, SlotConflictError> {
        project_class_tree(self, level_split)
    }

    /// Project this class `SlotTree` given actual taken levels plus any aligned prestige advances.
    pub fn project_with_aligned(
        &self,
        actual_class_levels: u32,
        aligned_advances: &[AlignedClassAdvance],
    ) -> Result<ProjectedClassTree, SlotConflictError> {
        let split =
            compute_class_level_split(&self.class_id, actual_class_levels, aligned_advances);
        project_class_tree(self, split)
    }
}
