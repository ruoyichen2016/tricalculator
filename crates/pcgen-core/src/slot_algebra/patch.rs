//! 4-kind conflict lattice (`PatchKind`), in-place `AlterDelta` mutations,
//! `SlotPatch`, and deterministic `SlotConflictError` diagnostics.

use crate::abstract_values::{BabGrade, ContainerKind, SaveGrade};
use crate::coords::{ScalingTrackId, SlotPath};
use crate::facet_mask::FacetMask;
use crate::rational::Rational;
use crate::slot_algebra::nodes::{
    AttrValue, DomainQuery, MagicPowerSource, PrepModel, RebindCadence, SlotNode, SlotPayload,
    SpontaneousConversionRule, StandingGuard,
};
use crate::slot_algebra::path::{is_strict_ancestor, validate_slot_path, SlotPartition};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

/// 4-kind conflict lattice classifying operations on a [`SlotPath`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PatchKind {
    /// Remove an existing node and its entire descendant subtree.
    Remove,
    /// Replace an existing node (clearing descendants of the replaced node).
    Replace,
    /// In-place metadata/attribute mutation that preserves all descendant nodes.
    Alter,
    /// Add / append a brand-new node at a previously unoccupied [`SlotPath`].
    Add,
}

impl fmt::Display for PatchKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let label = match self {
            Self::Remove => "remove",
            Self::Replace => "replace",
            Self::Alter => "alter",
            Self::Add => "add",
        };
        f.write_str(label)
    }
}

/// Attribute map delta for `Container` and `FeatureGrant` nodes.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub struct AttrDelta {
    #[serde(default)]
    pub set_attrs: BTreeMap<String, AttrValue>,
    #[serde(default)]
    pub remove_attrs: BTreeSet<String>,
}

impl AttrDelta {
    pub fn set(key: impl Into<String>, value: AttrValue) -> Self {
        let mut set_attrs = BTreeMap::new();
        set_attrs.insert(key.into(), value);
        Self {
            set_attrs,
            remove_attrs: BTreeSet::new(),
        }
    }

    pub fn remove(key: impl Into<String>) -> Self {
        let mut remove_attrs = BTreeSet::new();
        remove_attrs.insert(key.into());
        Self {
            set_attrs: BTreeMap::new(),
            remove_attrs,
        }
    }

    pub fn with_set(mut self, key: impl Into<String>, value: AttrValue) -> Self {
        self.set_attrs.insert(key.into(), value);
        self
    }

    pub fn with_remove(mut self, key: impl Into<String>) -> Self {
        self.remove_attrs.insert(key.into());
        self
    }

    pub fn is_empty(&self) -> bool {
        self.set_attrs.is_empty() && self.remove_attrs.is_empty()
    }
}

/// In-place mutation for `SlotPayload::FeatureGrant`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub struct FeatureGrantAlter {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub feature_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub display_name: Option<String>,
    #[serde(default)]
    pub attr_delta: AttrDelta,
}

/// In-place mutation for `SlotPayload::MagicTrack`
/// (e.g. *Eldritch Scion* mutating `SlotPrepared` + `INT` -> `SpontaneousKnown` + `CHA`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub struct MagicTrackAlter {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub power_source: Option<MagicPowerSource>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prep_model: Option<PrepModel>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub casting_ability: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spell_list_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_spell_level: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub table_level_track: Option<ScalingTrackId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub caster_level_track: Option<ScalingTrackId>,
    #[serde(default)]
    pub add_spontaneous_conversions: BTreeSet<SpontaneousConversionRule>,
    #[serde(default)]
    pub remove_spontaneous_conversions: BTreeSet<SpontaneousConversionRule>,
    #[serde(default)]
    pub add_armored_casting_tags: BTreeSet<String>,
    #[serde(default)]
    pub remove_armored_casting_tags: BTreeSet<String>,
}

/// In-place mutation for `SlotPayload::DecisionSlot`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub struct DecisionSlotAlter {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rebind: Option<RebindCadence>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub domain_query: Option<DomainQuery>,
    #[serde(default)]
    pub add_distinct_from: BTreeSet<SlotPath>,
    #[serde(default)]
    pub remove_distinct_from: BTreeSet<SlotPath>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub allow_unbound_noop: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub daily_choice_lock: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub concurrency_group: Option<Option<String>>,
}

/// In-place mutation for `SlotPayload::ScalingTrackGrant`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub struct ScalingTrackAlter {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub track_id: Option<ScalingTrackId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rate: Option<Rational>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub startup: Option<Rational>,
}

/// In-place mutation for `SlotPayload::Chassis`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub struct ChassisAlter {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub container_kind: Option<ContainerKind>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hit_die: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bab_grade: Option<BabGrade>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fort_save: Option<SaveGrade>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reflex_save: Option<SaveGrade>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub will_save: Option<SaveGrade>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub skill_points: Option<u32>,
    #[serde(default)]
    pub add_class_skills: FacetMask,
    #[serde(default)]
    pub remove_class_skills: FacetMask,
}

/// Payload-scoped mutation attached to an [`AlterDelta`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(tag = "target", content = "delta", rename_all = "snake_case")]
pub enum PayloadAlter {
    /// Metadata-only alter (e.g. changing `unlock_level`, `ui_series_group`, or `standing_guards`).
    #[default]
    None,
    Chassis(ChassisAlter),
    Container(AttrDelta),
    FeatureGrant(FeatureGrantAlter),
    MagicTrack(MagicTrackAlter),
    DecisionSlot(DecisionSlotAlter),
    ScalingTrackGrant(ScalingTrackAlter),
}

impl PayloadAlter {
    pub const fn variant_name(&self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Chassis(_) => "chassis",
            Self::Container(_) => "container",
            Self::FeatureGrant(_) => "feature_grant",
            Self::MagicTrack(_) => "magic_track",
            Self::DecisionSlot(_) => "decision_slot",
            Self::ScalingTrackGrant(_) => "scaling_track_grant",
        }
    }
}

/// Complete in-place mutation for `PatchOp::Alter`, mutating node metadata and/or
/// payload attributes without disturbing any descendant nodes.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub struct AlterDelta {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unlock_level: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ui_series_group: Option<Option<String>>,
    #[serde(default)]
    pub add_standing_guards: BTreeSet<StandingGuard>,
    #[serde(default)]
    pub remove_standing_guards: BTreeSet<StandingGuard>,
    #[serde(default)]
    pub payload: PayloadAlter,
}

impl AlterDelta {
    pub fn container(delta: AttrDelta) -> Self {
        Self {
            payload: PayloadAlter::Container(delta),
            ..Self::default()
        }
    }

    pub fn magic_track(delta: MagicTrackAlter) -> Self {
        Self {
            payload: PayloadAlter::MagicTrack(delta),
            ..Self::default()
        }
    }

    pub fn chassis(delta: ChassisAlter) -> Self {
        Self {
            payload: PayloadAlter::Chassis(delta),
            ..Self::default()
        }
    }

    pub fn feature_grant(delta: FeatureGrantAlter) -> Self {
        Self {
            payload: PayloadAlter::FeatureGrant(delta),
            ..Self::default()
        }
    }

    pub fn decision_slot(delta: DecisionSlotAlter) -> Self {
        Self {
            payload: PayloadAlter::DecisionSlot(delta),
            ..Self::default()
        }
    }

    pub fn scaling_track(delta: ScalingTrackAlter) -> Self {
        Self {
            payload: PayloadAlter::ScalingTrackGrant(delta),
            ..Self::default()
        }
    }
}

/// Concrete slot operation inside a [`SlotPatch`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum PatchOp {
    Remove,
    Replace { node: SlotNode },
    Alter { delta: AlterDelta },
    Add { node: SlotNode },
}

impl PatchOp {
    pub const fn kind(&self) -> PatchKind {
        match self {
            Self::Remove => PatchKind::Remove,
            Self::Replace { .. } => PatchKind::Replace,
            Self::Alter { .. } => PatchKind::Alter,
            Self::Add { .. } => PatchKind::Add,
        }
    }
}

/// Algebraic archetype / variant patch over a [`crate::slot_algebra::SlotTree`].
///
/// Storing both `sources` and `ops` in ordered `BTree` containers guarantees
/// strict structural commutativity (`P1 ⊗ P2 == P2 ⊗ P1`) whenever conflict-free.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub struct SlotPatch {
    #[serde(default)]
    pub sources: BTreeSet<String>,
    #[serde(default)]
    pub ops: BTreeMap<SlotPath, PatchOp>,
}

impl SlotPatch {
    /// Identity patch (`id ⊗ P == P ⊗ id == P` and `T ▷ id == T`).
    pub fn identity() -> Self {
        Self::default()
    }

    /// Create an empty patch tagged with a single archetype/source identifier.
    pub fn new(source_id: impl Into<String>) -> Self {
        let mut sources = BTreeSet::new();
        sources.insert(source_id.into());
        Self {
            sources,
            ops: BTreeMap::new(),
        }
    }

    pub fn with_remove(mut self, path: impl Into<SlotPath>) -> Self {
        self.ops.insert(path.into(), PatchOp::Remove);
        self
    }

    pub fn with_replace(mut self, node: SlotNode) -> Self {
        self.ops
            .insert(node.path.clone(), PatchOp::Replace { node });
        self
    }

    pub fn with_alter(mut self, path: impl Into<SlotPath>, delta: AlterDelta) -> Self {
        self.ops.insert(path.into(), PatchOp::Alter { delta });
        self
    }

    pub fn with_add(mut self, node: SlotNode) -> Self {
        self.ops.insert(node.path.clone(), PatchOp::Add { node });
        self
    }

    /// True if this patch contains no operations.
    pub fn is_empty(&self) -> bool {
        self.ops.is_empty()
    }
}

/// Deterministic conflict classification for [`SlotConflictError`].
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(tag = "reason", rename_all = "snake_case")]
pub enum SlotConflictReason {
    InvalidPath {
        detail: String,
    },
    PathKeyMismatch {
        expected: SlotPath,
        actual: SlotPath,
    },
    SamePathConflict {
        left_kind: PatchKind,
        right_kind: PatchKind,
    },
    AlterCollision {
        field: String,
    },
    AlterPayloadMismatch {
        left_payload: String,
        right_payload: String,
    },
    AncestorDescendantConflict {
        ancestor: SlotPath,
        ancestor_kind: PatchKind,
        descendant: SlotPath,
        descendant_kind: PatchKind,
    },
    InternalContradiction {
        detail: String,
    },
    MissingTarget,
    AlreadyExists,
    MissingParent {
        parent: SlotPath,
    },
    PayloadKindMismatch {
        expected: String,
        actual: String,
    },
}

impl fmt::Display for SlotConflictReason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPath { detail } => write!(f, "invalid path: {detail}"),
            Self::PathKeyMismatch { expected, actual } => {
                write!(f, "node path '{actual}' does not match key '{expected}'")
            }
            Self::SamePathConflict {
                left_kind,
                right_kind,
            } => write!(f, "conflicting ops ({left_kind} vs {right_kind})"),
            Self::AlterCollision { field } => {
                write!(f, "overlapping alter on field '{field}'")
            }
            Self::AlterPayloadMismatch {
                left_payload,
                right_payload,
            } => write!(
                f,
                "incompatible alter payload kinds ({left_payload} vs {right_payload})"
            ),
            Self::AncestorDescendantConflict {
                ancestor,
                ancestor_kind,
                descendant,
                descendant_kind,
            } => write!(
                f,
                "ancestor '{ancestor}' ({ancestor_kind}) conflicts with descendant '{descendant}' ({descendant_kind})"
            ),
            Self::InternalContradiction { detail } => {
                write!(f, "internal patch contradiction: {detail}")
            }
            Self::MissingTarget => f.write_str("target slot path does not exist"),
            Self::AlreadyExists => f.write_str("target slot path already exists"),
            Self::MissingParent { parent } => {
                write!(f, "missing parent slot path '{parent}'")
            }
            Self::PayloadKindMismatch { expected, actual } => {
                write!(f, "payload kind mismatch: expected {expected}, found {actual}")
            }
        }
    }
}

/// One deterministic diagnostic item inside a [`SlotConflictError`].
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct SlotConflict {
    pub path: SlotPath,
    pub reason: SlotConflictReason,
    pub involved_sources: BTreeSet<String>,
}

/// Deterministic error returned when [`crate::slot_algebra::compose_patches`] (`⊗`),
/// [`crate::slot_algebra::apply_patch`] (`▷`), or tree validation detects an illegal collision.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, thiserror::Error)]
#[error("slot algebra conflict ({} issue(s)): {}", conflicts.len(), format_conflicts(.conflicts))]
pub struct SlotConflictError {
    pub conflicts: Vec<SlotConflict>,
}

impl SlotConflictError {
    pub fn single(
        path: SlotPath,
        reason: SlotConflictReason,
        involved_sources: BTreeSet<String>,
    ) -> Self {
        Self {
            conflicts: vec![SlotConflict {
                path,
                reason,
                involved_sources,
            }],
        }
    }

    pub fn from_conflicts(mut conflicts: Vec<SlotConflict>) -> Self {
        conflicts.sort();
        conflicts.dedup();
        Self { conflicts }
    }
}

fn format_conflicts(conflicts: &[SlotConflict]) -> String {
    conflicts
        .iter()
        .map(|c| format!("{} ({})", c.path, c.reason))
        .collect::<Vec<_>>()
        .join("; ")
}

/// Validate a single [`SlotPatch`] for structural and internal consistency.
pub(crate) fn collect_patch_validation_errors(
    patch: &SlotPatch,
    conflicts: &mut Vec<SlotConflict>,
) {
    for (path, op) in &patch.ops {
        let partition = match validate_slot_path(path) {
            Ok(p) => Some(p),
            Err(err) => {
                conflicts.push(SlotConflict {
                    path: path.clone(),
                    reason: SlotConflictReason::InvalidPath {
                        detail: err.to_string(),
                    },
                    involved_sources: patch.sources.clone(),
                });
                None
            }
        };

        validate_patch_op(path, partition, op, &patch.sources, conflicts);
    }

    validate_patch_internal_hierarchy(patch, conflicts);
}

fn validate_patch_op(
    path: &SlotPath,
    partition: Option<SlotPartition>,
    op: &PatchOp,
    sources: &BTreeSet<String>,
    conflicts: &mut Vec<SlotConflict>,
) {
    match op {
        PatchOp::Remove => {}
        PatchOp::Replace { node } | PatchOp::Add { node } => {
            if &node.path != path {
                conflicts.push(SlotConflict {
                    path: path.clone(),
                    reason: SlotConflictReason::PathKeyMismatch {
                        expected: path.clone(),
                        actual: node.path.clone(),
                    },
                    involved_sources: sources.clone(),
                });
            }
            if let Some(part) = partition {
                validate_node_partition_payload(path, part, &node.payload, sources, conflicts);
            }
        }
        PatchOp::Alter { delta } => {
            validate_alter_delta(path, partition, delta, sources, conflicts);
        }
    }
}

fn validate_node_partition_payload(
    path: &SlotPath,
    partition: SlotPartition,
    payload: &SlotPayload,
    sources: &BTreeSet<String>,
    conflicts: &mut Vec<SlotConflict>,
) {
    match (partition, payload) {
        (SlotPartition::Chassis, SlotPayload::Chassis(_)) => {}
        (SlotPartition::Chassis, other) => conflicts.push(SlotConflict {
            path: path.clone(),
            reason: SlotConflictReason::PayloadKindMismatch {
                expected: "chassis".to_string(),
                actual: other.kind_name().to_string(),
            },
            involved_sources: sources.clone(),
        }),
        (SlotPartition::Features, SlotPayload::Chassis(_)) => conflicts.push(SlotConflict {
            path: path.clone(),
            reason: SlotConflictReason::PayloadKindMismatch {
                expected: "feature payload".to_string(),
                actual: "chassis".to_string(),
            },
            involved_sources: sources.clone(),
        }),
        (SlotPartition::Traits, SlotPayload::Chassis(_)) => conflicts.push(SlotConflict {
            path: path.clone(),
            reason: SlotConflictReason::PayloadKindMismatch {
                expected: "trait payload".to_string(),
                actual: "chassis".to_string(),
            },
            involved_sources: sources.clone(),
        }),
        (SlotPartition::Features | SlotPartition::Traits, _) => {}
    }
}

fn validate_alter_delta(
    path: &SlotPath,
    partition: Option<SlotPartition>,
    delta: &AlterDelta,
    sources: &BTreeSet<String>,
    conflicts: &mut Vec<SlotConflict>,
) {
    if !delta
        .add_standing_guards
        .is_disjoint(&delta.remove_standing_guards)
    {
        conflicts.push(SlotConflict {
            path: path.clone(),
            reason: SlotConflictReason::InternalContradiction {
                detail: "standing_guards simultaneously added and removed".to_string(),
            },
            involved_sources: sources.clone(),
        });
    }

    if let Some(part) = partition {
        match (part, &delta.payload) {
            (_, PayloadAlter::None) => {}
            (SlotPartition::Chassis, PayloadAlter::Chassis(_)) => {}
            (SlotPartition::Chassis, other) => conflicts.push(SlotConflict {
                path: path.clone(),
                reason: SlotConflictReason::PayloadKindMismatch {
                    expected: "chassis".to_string(),
                    actual: other.variant_name().to_string(),
                },
                involved_sources: sources.clone(),
            }),
            (SlotPartition::Features, PayloadAlter::Chassis(_)) => conflicts.push(SlotConflict {
                path: path.clone(),
                reason: SlotConflictReason::PayloadKindMismatch {
                    expected: "feature payload".to_string(),
                    actual: "chassis".to_string(),
                },
                involved_sources: sources.clone(),
            }),
            (SlotPartition::Traits, PayloadAlter::Chassis(_)) => conflicts.push(SlotConflict {
                path: path.clone(),
                reason: SlotConflictReason::PayloadKindMismatch {
                    expected: "trait payload".to_string(),
                    actual: "chassis".to_string(),
                },
                involved_sources: sources.clone(),
            }),
            (SlotPartition::Features | SlotPartition::Traits, _) => {}
        }
    }

    match &delta.payload {
        PayloadAlter::None | PayloadAlter::ScalingTrackGrant(_) => {}
        PayloadAlter::Chassis(ch) => {
            if ch.add_class_skills.intersects(ch.remove_class_skills) {
                conflicts.push(SlotConflict {
                    path: path.clone(),
                    reason: SlotConflictReason::InternalContradiction {
                        detail: "class_skills facet bits simultaneously added and removed"
                            .to_string(),
                    },
                    involved_sources: sources.clone(),
                });
            }
        }
        PayloadAlter::Container(attr) => validate_attr_delta(path, attr, sources, conflicts),
        PayloadAlter::FeatureGrant(fg) => {
            validate_attr_delta(path, &fg.attr_delta, sources, conflicts);
        }
        PayloadAlter::MagicTrack(mt) => {
            if !mt
                .add_spontaneous_conversions
                .is_disjoint(&mt.remove_spontaneous_conversions)
            {
                conflicts.push(SlotConflict {
                    path: path.clone(),
                    reason: SlotConflictReason::InternalContradiction {
                        detail: "spontaneous_conversions simultaneously added and removed"
                            .to_string(),
                    },
                    involved_sources: sources.clone(),
                });
            }
            if !mt
                .add_armored_casting_tags
                .is_disjoint(&mt.remove_armored_casting_tags)
            {
                conflicts.push(SlotConflict {
                    path: path.clone(),
                    reason: SlotConflictReason::InternalContradiction {
                        detail: "armored_casting_tags simultaneously added and removed".to_string(),
                    },
                    involved_sources: sources.clone(),
                });
            }
        }
        PayloadAlter::DecisionSlot(ds) => {
            if !ds.add_distinct_from.is_disjoint(&ds.remove_distinct_from) {
                conflicts.push(SlotConflict {
                    path: path.clone(),
                    reason: SlotConflictReason::InternalContradiction {
                        detail: "distinct_from simultaneously added and removed".to_string(),
                    },
                    involved_sources: sources.clone(),
                });
            }
        }
    }
}

fn validate_attr_delta(
    path: &SlotPath,
    delta: &AttrDelta,
    sources: &BTreeSet<String>,
    conflicts: &mut Vec<SlotConflict>,
) {
    for key in &delta.remove_attrs {
        if delta.set_attrs.contains_key(key) {
            conflicts.push(SlotConflict {
                path: path.clone(),
                reason: SlotConflictReason::InternalContradiction {
                    detail: format!("attribute '{key}' simultaneously set and removed"),
                },
                involved_sources: sources.clone(),
            });
        }
    }
}

fn validate_patch_internal_hierarchy(patch: &SlotPatch, conflicts: &mut Vec<SlotConflict>) {
    for (anc, anc_op) in &patch.ops {
        for (desc, desc_op) in &patch.ops {
            if !is_strict_ancestor(anc, desc) {
                continue;
            }
            let allowed = match (anc_op.kind(), desc_op.kind()) {
                (PatchKind::Alter, _) => true,
                (PatchKind::Replace | PatchKind::Add, PatchKind::Add) => true,
                (PatchKind::Remove, _)
                | (
                    PatchKind::Replace | PatchKind::Add,
                    PatchKind::Remove | PatchKind::Replace | PatchKind::Alter,
                ) => false,
            };
            if !allowed {
                conflicts.push(SlotConflict {
                    path: desc.clone(),
                    reason: SlotConflictReason::InternalContradiction {
                        detail: format!(
                            "ancestor '{anc}' ({}) cannot combine with descendant '{desc}' ({}) in one patch",
                            anc_op.kind(),
                            desc_op.kind()
                        ),
                    },
                    involved_sources: patch.sources.clone(),
                });
            }
        }
    }
}

/// Strictly commutative merge of two [`AlterDelta`]s on the same [`SlotPath`].
pub(crate) fn merge_alter_delta(
    path: &SlotPath,
    left: &AlterDelta,
    right: &AlterDelta,
    sources: &BTreeSet<String>,
    conflicts: &mut Vec<SlotConflict>,
) -> AlterDelta {
    let unlock_level = merge_opt(
        path,
        "unlock_level",
        &left.unlock_level,
        &right.unlock_level,
        sources,
        conflicts,
    );
    let ui_series_group = merge_opt(
        path,
        "ui_series_group",
        &left.ui_series_group,
        &right.ui_series_group,
        sources,
        conflicts,
    );
    let (add_standing_guards, remove_standing_guards) = merge_set_pair(
        path,
        "standing_guards",
        (&left.add_standing_guards, &left.remove_standing_guards),
        (&right.add_standing_guards, &right.remove_standing_guards),
        sources,
        conflicts,
    );
    let payload = merge_payload_alter(path, &left.payload, &right.payload, sources, conflicts);

    AlterDelta {
        unlock_level,
        ui_series_group,
        add_standing_guards,
        remove_standing_guards,
        payload,
    }
}

fn merge_opt<T: Clone>(
    path: &SlotPath,
    field: &str,
    left: &Option<T>,
    right: &Option<T>,
    sources: &BTreeSet<String>,
    conflicts: &mut Vec<SlotConflict>,
) -> Option<T> {
    match (left, right) {
        (None, None) => None,
        (Some(v), None) | (None, Some(v)) => Some(v.clone()),
        (Some(_), Some(_)) => {
            conflicts.push(SlotConflict {
                path: path.clone(),
                reason: SlotConflictReason::AlterCollision {
                    field: field.to_string(),
                },
                involved_sources: sources.clone(),
            });
            None
        }
    }
}

fn merge_set_pair<T: Clone + Ord>(
    path: &SlotPath,
    field: &str,
    left: (&BTreeSet<T>, &BTreeSet<T>),
    right: (&BTreeSet<T>, &BTreeSet<T>),
    sources: &BTreeSet<String>,
    conflicts: &mut Vec<SlotConflict>,
) -> (BTreeSet<T>, BTreeSet<T>) {
    let (l_add, l_rem) = left;
    let (r_add, r_rem) = right;
    if !l_add.is_disjoint(r_rem) || !l_rem.is_disjoint(r_add) {
        conflicts.push(SlotConflict {
            path: path.clone(),
            reason: SlotConflictReason::AlterCollision {
                field: field.to_string(),
            },
            involved_sources: sources.clone(),
        });
        return (BTreeSet::new(), BTreeSet::new());
    }
    let add = l_add.union(r_add).cloned().collect();
    let rem = l_rem.union(r_rem).cloned().collect();
    (add, rem)
}

fn merge_attr_delta(
    path: &SlotPath,
    left: &AttrDelta,
    right: &AttrDelta,
    sources: &BTreeSet<String>,
    conflicts: &mut Vec<SlotConflict>,
) -> AttrDelta {
    let left_keys: BTreeSet<&String> = left
        .set_attrs
        .keys()
        .chain(left.remove_attrs.iter())
        .collect();
    let right_keys: BTreeSet<&String> = right
        .set_attrs
        .keys()
        .chain(right.remove_attrs.iter())
        .collect();

    let mut had_collision = false;
    for collided in left_keys.intersection(&right_keys) {
        had_collision = true;
        conflicts.push(SlotConflict {
            path: path.clone(),
            reason: SlotConflictReason::AlterCollision {
                field: format!("attr.{collided}"),
            },
            involved_sources: sources.clone(),
        });
    }

    if had_collision {
        return AttrDelta::default();
    }

    let mut set_attrs = left.set_attrs.clone();
    for (k, v) in &right.set_attrs {
        set_attrs.insert(k.clone(), v.clone());
    }
    let remove_attrs = left
        .remove_attrs
        .union(&right.remove_attrs)
        .cloned()
        .collect();

    AttrDelta {
        set_attrs,
        remove_attrs,
    }
}

fn merge_payload_alter(
    path: &SlotPath,
    left: &PayloadAlter,
    right: &PayloadAlter,
    sources: &BTreeSet<String>,
    conflicts: &mut Vec<SlotConflict>,
) -> PayloadAlter {
    match (left, right) {
        (PayloadAlter::None, other) | (other, PayloadAlter::None) => other.clone(),
        (PayloadAlter::Container(a), PayloadAlter::Container(b)) => {
            PayloadAlter::Container(merge_attr_delta(path, a, b, sources, conflicts))
        }
        (PayloadAlter::FeatureGrant(a), PayloadAlter::FeatureGrant(b)) => {
            PayloadAlter::FeatureGrant(FeatureGrantAlter {
                feature_id: merge_opt(
                    path,
                    "feature_id",
                    &a.feature_id,
                    &b.feature_id,
                    sources,
                    conflicts,
                ),
                display_name: merge_opt(
                    path,
                    "display_name",
                    &a.display_name,
                    &b.display_name,
                    sources,
                    conflicts,
                ),
                attr_delta: merge_attr_delta(
                    path,
                    &a.attr_delta,
                    &b.attr_delta,
                    sources,
                    conflicts,
                ),
            })
        }
        (PayloadAlter::MagicTrack(a), PayloadAlter::MagicTrack(b)) => {
            PayloadAlter::MagicTrack(merge_magic_track_alter(path, a, b, sources, conflicts))
        }
        (PayloadAlter::DecisionSlot(a), PayloadAlter::DecisionSlot(b)) => {
            PayloadAlter::DecisionSlot(merge_decision_slot_alter(path, a, b, sources, conflicts))
        }
        (PayloadAlter::ScalingTrackGrant(a), PayloadAlter::ScalingTrackGrant(b)) => {
            PayloadAlter::ScalingTrackGrant(ScalingTrackAlter {
                track_id: merge_opt(
                    path,
                    "track_id",
                    &a.track_id,
                    &b.track_id,
                    sources,
                    conflicts,
                ),
                rate: merge_opt(path, "rate", &a.rate, &b.rate, sources, conflicts),
                startup: merge_opt(path, "startup", &a.startup, &b.startup, sources, conflicts),
            })
        }
        (PayloadAlter::Chassis(a), PayloadAlter::Chassis(b)) => {
            PayloadAlter::Chassis(merge_chassis_alter(path, a, b, sources, conflicts))
        }
        (a, b) => {
            let na = a.variant_name();
            let nb = b.variant_name();
            let (first, second) = if na <= nb { (na, nb) } else { (nb, na) };
            conflicts.push(SlotConflict {
                path: path.clone(),
                reason: SlotConflictReason::AlterPayloadMismatch {
                    left_payload: first.to_string(),
                    right_payload: second.to_string(),
                },
                involved_sources: sources.clone(),
            });
            PayloadAlter::None
        }
    }
}

fn merge_magic_track_alter(
    path: &SlotPath,
    a: &MagicTrackAlter,
    b: &MagicTrackAlter,
    sources: &BTreeSet<String>,
    conflicts: &mut Vec<SlotConflict>,
) -> MagicTrackAlter {
    let (add_spontaneous_conversions, remove_spontaneous_conversions) = merge_set_pair(
        path,
        "spontaneous_conversions",
        (
            &a.add_spontaneous_conversions,
            &a.remove_spontaneous_conversions,
        ),
        (
            &b.add_spontaneous_conversions,
            &b.remove_spontaneous_conversions,
        ),
        sources,
        conflicts,
    );
    let (add_armored_casting_tags, remove_armored_casting_tags) = merge_set_pair(
        path,
        "armored_casting_tags",
        (&a.add_armored_casting_tags, &a.remove_armored_casting_tags),
        (&b.add_armored_casting_tags, &b.remove_armored_casting_tags),
        sources,
        conflicts,
    );

    MagicTrackAlter {
        power_source: merge_opt(
            path,
            "power_source",
            &a.power_source,
            &b.power_source,
            sources,
            conflicts,
        ),
        prep_model: merge_opt(
            path,
            "prep_model",
            &a.prep_model,
            &b.prep_model,
            sources,
            conflicts,
        ),
        casting_ability: merge_opt(
            path,
            "casting_ability",
            &a.casting_ability,
            &b.casting_ability,
            sources,
            conflicts,
        ),
        spell_list_id: merge_opt(
            path,
            "spell_list_id",
            &a.spell_list_id,
            &b.spell_list_id,
            sources,
            conflicts,
        ),
        max_spell_level: merge_opt(
            path,
            "max_spell_level",
            &a.max_spell_level,
            &b.max_spell_level,
            sources,
            conflicts,
        ),
        table_level_track: merge_opt(
            path,
            "table_level_track",
            &a.table_level_track,
            &b.table_level_track,
            sources,
            conflicts,
        ),
        caster_level_track: merge_opt(
            path,
            "caster_level_track",
            &a.caster_level_track,
            &b.caster_level_track,
            sources,
            conflicts,
        ),
        add_spontaneous_conversions,
        remove_spontaneous_conversions,
        add_armored_casting_tags,
        remove_armored_casting_tags,
    }
}

fn merge_decision_slot_alter(
    path: &SlotPath,
    a: &DecisionSlotAlter,
    b: &DecisionSlotAlter,
    sources: &BTreeSet<String>,
    conflicts: &mut Vec<SlotConflict>,
) -> DecisionSlotAlter {
    let (add_distinct_from, remove_distinct_from) = merge_set_pair(
        path,
        "distinct_from",
        (&a.add_distinct_from, &a.remove_distinct_from),
        (&b.add_distinct_from, &b.remove_distinct_from),
        sources,
        conflicts,
    );
    DecisionSlotAlter {
        rebind: merge_opt(path, "rebind", &a.rebind, &b.rebind, sources, conflicts),
        domain_query: merge_opt(
            path,
            "domain_query",
            &a.domain_query,
            &b.domain_query,
            sources,
            conflicts,
        ),
        add_distinct_from,
        remove_distinct_from,
        allow_unbound_noop: merge_opt(
            path,
            "allow_unbound_noop",
            &a.allow_unbound_noop,
            &b.allow_unbound_noop,
            sources,
            conflicts,
        ),
        daily_choice_lock: merge_opt(
            path,
            "daily_choice_lock",
            &a.daily_choice_lock,
            &b.daily_choice_lock,
            sources,
            conflicts,
        ),
        concurrency_group: merge_opt(
            path,
            "concurrency_group",
            &a.concurrency_group,
            &b.concurrency_group,
            sources,
            conflicts,
        ),
    }
}

fn merge_chassis_alter(
    path: &SlotPath,
    a: &ChassisAlter,
    b: &ChassisAlter,
    sources: &BTreeSet<String>,
    conflicts: &mut Vec<SlotConflict>,
) -> ChassisAlter {
    let (add_class_skills, remove_class_skills) =
        if a.add_class_skills.intersects(b.remove_class_skills)
            || a.remove_class_skills.intersects(b.add_class_skills)
        {
            conflicts.push(SlotConflict {
                path: path.clone(),
                reason: SlotConflictReason::AlterCollision {
                    field: "class_skills".to_string(),
                },
                involved_sources: sources.clone(),
            });
            (FacetMask::EMPTY, FacetMask::EMPTY)
        } else {
            (
                a.add_class_skills | b.add_class_skills,
                a.remove_class_skills | b.remove_class_skills,
            )
        };

    ChassisAlter {
        container_kind: merge_opt(
            path,
            "container_kind",
            &a.container_kind,
            &b.container_kind,
            sources,
            conflicts,
        ),
        hit_die: merge_opt(path, "hit_die", &a.hit_die, &b.hit_die, sources, conflicts),
        bab_grade: merge_opt(
            path,
            "bab_grade",
            &a.bab_grade,
            &b.bab_grade,
            sources,
            conflicts,
        ),
        fort_save: merge_opt(
            path,
            "fort_save",
            &a.fort_save,
            &b.fort_save,
            sources,
            conflicts,
        ),
        reflex_save: merge_opt(
            path,
            "reflex_save",
            &a.reflex_save,
            &b.reflex_save,
            sources,
            conflicts,
        ),
        will_save: merge_opt(
            path,
            "will_save",
            &a.will_save,
            &b.will_save,
            sources,
            conflicts,
        ),
        skill_points: merge_opt(
            path,
            "skill_points",
            &a.skill_points,
            &b.skill_points,
            sources,
            conflicts,
        ),
        add_class_skills,
        remove_class_skills,
    }
}
