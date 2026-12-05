//! Exact algebraic operators `compose_patches` (`⊗`) and `apply_patch` (`▷`)
//! over `(SlotTree, ▷, ⊗)`.

use crate::coords::SlotPath;
use crate::slot_algebra::nodes::{
    AttrValue, ChassisValue, DecisionSlotSpec, FeatureGrant, MagicTrackSpec, ScalingTrackGrant,
    SlotNode, SlotPayload, SlotTree,
};
use crate::slot_algebra::patch::{
    collect_patch_validation_errors, merge_alter_delta, AlterDelta, AttrDelta, ChassisAlter,
    DecisionSlotAlter, FeatureGrantAlter, MagicTrackAlter, PatchKind, PatchOp, PayloadAlter,
    ScalingTrackAlter, SlotConflict, SlotConflictError, SlotConflictReason, SlotPatch,
};
use crate::slot_algebra::path::{is_strict_ancestor, parent_path, path_depth};
use std::collections::{BTreeMap, BTreeSet};

/// Strictly commutative archetype patch composition (`P1 ⊗ P2`).
///
/// Whenever `p1` and `p2` are conflict-free, `compose_patches(p1, p2) == compose_patches(p2, p1)`
/// holds structurally and by `CanonicalHash`. When an illegal collision occurs,
/// returns a deterministic, order-independent [`SlotConflictError`].
pub fn compose_patches(p1: &SlotPatch, p2: &SlotPatch) -> Result<SlotPatch, SlotConflictError> {
    let mut conflicts = Vec::new();
    collect_patch_validation_errors(p1, &mut conflicts);
    collect_patch_validation_errors(p2, &mut conflicts);

    let combined_sources: BTreeSet<String> = p1.sources.union(&p2.sources).cloned().collect();

    check_ancestor_descendant_collisions(p1, p2, &combined_sources, &mut conflicts);
    check_ancestor_descendant_collisions(p2, p1, &combined_sources, &mut conflicts);

    let mut merged_ops: BTreeMap<SlotPath, PatchOp> = BTreeMap::new();

    for (path, op1) in &p1.ops {
        match p2.ops.get(path) {
            None => {
                merged_ops.insert(path.clone(), op1.clone());
            }
            Some(op2) => match (op1, op2) {
                (PatchOp::Alter { delta: d1 }, PatchOp::Alter { delta: d2 }) => {
                    let merged = merge_alter_delta(path, d1, d2, &combined_sources, &mut conflicts);
                    merged_ops.insert(path.clone(), PatchOp::Alter { delta: merged });
                }
                _ => {
                    let k1 = op1.kind();
                    let k2 = op2.kind();
                    let (left_kind, right_kind) = if k1 <= k2 { (k1, k2) } else { (k2, k1) };
                    conflicts.push(SlotConflict {
                        path: path.clone(),
                        reason: SlotConflictReason::SamePathConflict {
                            left_kind,
                            right_kind,
                        },
                        involved_sources: combined_sources.clone(),
                    });
                }
            },
        }
    }

    for (path, op2) in &p2.ops {
        if !p1.ops.contains_key(path) {
            merged_ops.insert(path.clone(), op2.clone());
        }
    }

    if !conflicts.is_empty() {
        return Err(SlotConflictError::from_conflicts(conflicts));
    }

    Ok(SlotPatch {
        sources: combined_sources,
        ops: merged_ops,
    })
}

/// Compose an arbitrary stack of archetype patches (`P1 ⊗ P2 ⊗ ... ⊗ Pk`).
pub fn compose_all_patches(patches: &[SlotPatch]) -> Result<SlotPatch, SlotConflictError> {
    let mut acc = SlotPatch::identity();
    for patch in patches {
        acc = compose_patches(&acc, patch)?;
    }
    Ok(acc)
}

/// Apply a [`SlotPatch`] to a [`SlotTree`] (`T ▷ P`), returning a new tree atomically
/// or a deterministic [`SlotConflictError`].
pub fn apply_patch(tree: &SlotTree, patch: &SlotPatch) -> Result<SlotTree, SlotConflictError> {
    let mut conflicts = Vec::new();
    if let Err(err) = tree.validate() {
        conflicts.extend(err.conflicts);
    }
    collect_patch_validation_errors(patch, &mut conflicts);
    if !conflicts.is_empty() {
        return Err(SlotConflictError::from_conflicts(conflicts));
    }

    let mut next = tree.clone();
    let mut removes: Vec<&SlotPath> = Vec::new();
    let mut replaces: Vec<(&SlotPath, &SlotNode)> = Vec::new();
    let mut alters: Vec<(&SlotPath, &AlterDelta)> = Vec::new();
    let mut adds: Vec<(&SlotPath, &SlotNode)> = Vec::new();

    for (path, op) in &patch.ops {
        match op {
            PatchOp::Remove => removes.push(path),
            PatchOp::Replace { node } => replaces.push((path, node)),
            PatchOp::Alter { delta } => alters.push((path, delta)),
            PatchOp::Add { node } => adds.push((path, node)),
        }
    }

    // Phase 1: Remove nodes and their entire subtrees (deepest paths first).
    removes.sort_by(|a, b| path_depth(b).cmp(&path_depth(a)).then_with(|| a.cmp(b)));
    for path in removes {
        if !next.nodes.contains_key(path) {
            conflicts.push(SlotConflict {
                path: path.clone(),
                reason: SlotConflictReason::MissingTarget,
                involved_sources: patch.sources.clone(),
            });
            continue;
        }
        remove_subtree(&mut next.nodes, path);
    }

    // Phase 2: Replace nodes (clearing descendants of the replaced node).
    for (path, node) in replaces {
        if !next.nodes.contains_key(path) {
            conflicts.push(SlotConflict {
                path: path.clone(),
                reason: SlotConflictReason::MissingTarget,
                involved_sources: patch.sources.clone(),
            });
            continue;
        }
        remove_strict_descendants(&mut next.nodes, path);
        next.nodes.insert(path.clone(), node.clone());
    }

    // Phase 3: Alter nodes in place without touching any descendant nodes.
    for (path, delta) in alters {
        match next.nodes.get_mut(path) {
            Some(node) => {
                apply_alter_to_node(node, delta, &patch.sources, &mut conflicts);
            }
            None => conflicts.push(SlotConflict {
                path: path.clone(),
                reason: SlotConflictReason::MissingTarget,
                involved_sources: patch.sources.clone(),
            }),
        }
    }

    // Phase 4: Add new nodes (shallowest depth first so parents install before children).
    adds.sort_by(|a, b| {
        path_depth(a.0)
            .cmp(&path_depth(b.0))
            .then_with(|| a.0.cmp(b.0))
    });
    for (path, node) in adds {
        if next.nodes.contains_key(path) {
            conflicts.push(SlotConflict {
                path: path.clone(),
                reason: SlotConflictReason::AlreadyExists,
                involved_sources: patch.sources.clone(),
            });
            continue;
        }
        if let Some(parent) = parent_path(path) {
            if !next.nodes.contains_key(&parent) {
                conflicts.push(SlotConflict {
                    path: path.clone(),
                    reason: SlotConflictReason::MissingParent { parent },
                    involved_sources: patch.sources.clone(),
                });
                continue;
            }
        }
        next.nodes.insert(path.clone(), node.clone());
    }

    if !conflicts.is_empty() {
        return Err(SlotConflictError::from_conflicts(conflicts));
    }

    for source in &patch.sources {
        next.applied_patches.insert(source.clone());
    }

    Ok(next)
}

/// Compose a stack of patches via `⊗` and apply the unified patch via `▷`.
pub fn apply_patches(
    tree: &SlotTree,
    patches: &[SlotPatch],
) -> Result<SlotTree, SlotConflictError> {
    let composed = compose_all_patches(patches)?;
    apply_patch(tree, &composed)
}

impl SlotPatch {
    /// Method wrapper for [`compose_patches`] (`self ⊗ other`).
    pub fn compose(&self, other: &Self) -> Result<Self, SlotConflictError> {
        compose_patches(self, other)
    }
}

impl SlotTree {
    /// Method wrapper for [`apply_patch`] (`self ▷ patch`).
    pub fn apply_patch(&self, patch: &SlotPatch) -> Result<Self, SlotConflictError> {
        apply_patch(self, patch)
    }

    /// Method wrapper for [`apply_patches`] (`self ▷ (P1 ⊗ ... ⊗ Pk)`).
    pub fn apply_patches(&self, patches: &[SlotPatch]) -> Result<Self, SlotConflictError> {
        apply_patches(self, patches)
    }
}

fn check_ancestor_descendant_collisions(
    anc_patch: &SlotPatch,
    desc_patch: &SlotPatch,
    combined_sources: &BTreeSet<String>,
    conflicts: &mut Vec<SlotConflict>,
) {
    for (anc_path, anc_op) in &anc_patch.ops {
        if anc_op.kind() == PatchKind::Alter {
            // In-place Alter only mutates the ancestor's own metadata/attrs and never
            // touches descendants, so it composes cleanly with any descendant operation.
            continue;
        }
        for (desc_path, desc_op) in &desc_patch.ops {
            if is_strict_ancestor(anc_path, desc_path) {
                conflicts.push(SlotConflict {
                    path: desc_path.clone(),
                    reason: SlotConflictReason::AncestorDescendantConflict {
                        ancestor: anc_path.clone(),
                        ancestor_kind: anc_op.kind(),
                        descendant: desc_path.clone(),
                        descendant_kind: desc_op.kind(),
                    },
                    involved_sources: combined_sources.clone(),
                });
            }
        }
    }
}

fn remove_subtree(nodes: &mut BTreeMap<SlotPath, SlotNode>, root: &SlotPath) {
    let to_remove: Vec<SlotPath> = nodes
        .keys()
        .filter(|candidate| *candidate == root || is_strict_ancestor(root, candidate))
        .cloned()
        .collect();
    for key in to_remove {
        nodes.remove(&key);
    }
}

fn remove_strict_descendants(nodes: &mut BTreeMap<SlotPath, SlotNode>, root: &SlotPath) {
    let to_remove: Vec<SlotPath> = nodes
        .keys()
        .filter(|candidate| is_strict_ancestor(root, candidate))
        .cloned()
        .collect();
    for key in to_remove {
        nodes.remove(&key);
    }
}

fn apply_alter_to_node(
    node: &mut SlotNode,
    delta: &AlterDelta,
    sources: &BTreeSet<String>,
    conflicts: &mut Vec<SlotConflict>,
) {
    if let Some(level) = delta.unlock_level {
        node.unlock_level = level;
    }
    if let Some(ref ui_group) = delta.ui_series_group {
        node.ui_series_group = ui_group.clone();
    }
    for guard in &delta.remove_standing_guards {
        node.standing_guards.remove(guard);
    }
    for guard in &delta.add_standing_guards {
        node.standing_guards.insert(guard.clone());
    }

    apply_payload_alter(
        &node.path,
        &mut node.payload,
        &delta.payload,
        sources,
        conflicts,
    );
}

fn apply_payload_alter(
    path: &SlotPath,
    payload: &mut SlotPayload,
    alter: &PayloadAlter,
    sources: &BTreeSet<String>,
    conflicts: &mut Vec<SlotConflict>,
) {
    match (payload, alter) {
        (_, PayloadAlter::None) => {}
        (SlotPayload::Container { attrs }, PayloadAlter::Container(delta)) => {
            apply_attr_delta(attrs, delta);
        }
        (SlotPayload::FeatureGrant(grant), PayloadAlter::FeatureGrant(delta)) => {
            apply_feature_grant_alter(grant, delta);
        }
        (SlotPayload::MagicTrack(spec), PayloadAlter::MagicTrack(delta)) => {
            apply_magic_track_alter(spec, delta);
        }
        (SlotPayload::DecisionSlot(spec), PayloadAlter::DecisionSlot(delta)) => {
            apply_decision_slot_alter(spec, delta);
        }
        (SlotPayload::ScalingTrackGrant(grant), PayloadAlter::ScalingTrackGrant(delta)) => {
            apply_scaling_track_alter(grant, delta);
        }
        (SlotPayload::Chassis(val), PayloadAlter::Chassis(delta)) => {
            apply_chassis_alter(path, val, delta, sources, conflicts);
        }
        (actual, expected) => {
            conflicts.push(SlotConflict {
                path: path.clone(),
                reason: SlotConflictReason::PayloadKindMismatch {
                    expected: expected.variant_name().to_string(),
                    actual: actual.kind_name().to_string(),
                },
                involved_sources: sources.clone(),
            });
        }
    }
}

fn apply_attr_delta(attrs: &mut BTreeMap<String, AttrValue>, delta: &AttrDelta) {
    for key in &delta.remove_attrs {
        attrs.remove(key);
    }
    for (key, value) in &delta.set_attrs {
        attrs.insert(key.clone(), value.clone());
    }
}

fn apply_feature_grant_alter(grant: &mut FeatureGrant, delta: &FeatureGrantAlter) {
    if let Some(ref feature_id) = delta.feature_id {
        grant.feature_id = feature_id.clone();
    }
    if let Some(ref display_name) = delta.display_name {
        grant.display_name = display_name.clone();
    }
    apply_attr_delta(&mut grant.attrs, &delta.attr_delta);
}

fn apply_magic_track_alter(spec: &mut MagicTrackSpec, delta: &MagicTrackAlter) {
    if let Some(power_source) = delta.power_source {
        spec.power_source = power_source;
    }
    if let Some(ref prep_model) = delta.prep_model {
        spec.prep_model = prep_model.clone();
    }
    if let Some(ref casting_ability) = delta.casting_ability {
        spec.casting_ability = casting_ability.clone();
    }
    if let Some(ref spell_list_id) = delta.spell_list_id {
        spec.spell_list_id = spell_list_id.clone();
    }
    if let Some(max_spell_level) = delta.max_spell_level {
        spec.max_spell_level = max_spell_level;
    }
    if let Some(ref table_track) = delta.table_level_track {
        spec.table_level_track = table_track.clone();
    }
    if let Some(ref cl_track) = delta.caster_level_track {
        spec.caster_level_track = cl_track.clone();
    }
    for rule in &delta.remove_spontaneous_conversions {
        spec.spontaneous_conversions.remove(rule);
    }
    for rule in &delta.add_spontaneous_conversions {
        spec.spontaneous_conversions.insert(rule.clone());
    }
    for tag in &delta.remove_armored_casting_tags {
        spec.armored_casting_tags.remove(tag);
    }
    for tag in &delta.add_armored_casting_tags {
        spec.armored_casting_tags.insert(tag.clone());
    }
}

fn apply_decision_slot_alter(spec: &mut DecisionSlotSpec, delta: &DecisionSlotAlter) {
    if let Some(rebind) = delta.rebind {
        spec.rebind = rebind;
    }
    if let Some(ref query) = delta.domain_query {
        spec.domain_query = query.clone();
    }
    for path in &delta.remove_distinct_from {
        spec.distinct_from.remove(path);
    }
    for path in &delta.add_distinct_from {
        spec.distinct_from.insert(path.clone());
    }
    if let Some(noop) = delta.allow_unbound_noop {
        spec.allow_unbound_noop = noop;
    }
    if let Some(lock) = delta.daily_choice_lock {
        spec.daily_choice_lock = lock;
    }
    if let Some(ref group) = delta.concurrency_group {
        spec.concurrency_group = group.clone();
    }
}

fn apply_scaling_track_alter(grant: &mut ScalingTrackGrant, delta: &ScalingTrackAlter) {
    if let Some(ref track_id) = delta.track_id {
        grant.track_id = track_id.clone();
    }
    if let Some(rate) = delta.rate {
        grant.rate = rate;
    }
    if let Some(startup) = delta.startup {
        grant.startup = startup;
    }
}

fn apply_chassis_alter(
    path: &SlotPath,
    value: &mut ChassisValue,
    delta: &ChassisAlter,
    sources: &BTreeSet<String>,
    conflicts: &mut Vec<SlotConflict>,
) {
    let has_container = delta.container_kind.is_some();
    let has_hd = delta.hit_die.is_some();
    let has_bab = delta.bab_grade.is_some();
    let has_saves =
        delta.fort_save.is_some() || delta.reflex_save.is_some() || delta.will_save.is_some();
    let has_sp = delta.skill_points.is_some();
    let has_skills = !delta.add_class_skills.is_empty() || !delta.remove_class_skills.is_empty();

    let invalid = match value {
        ChassisValue::ContainerKind(cur) => {
            if let Some(next) = delta.container_kind {
                *cur = next;
            }
            has_hd || has_bab || has_saves || has_sp || has_skills
        }
        ChassisValue::HitDie(cur) => {
            if let Some(next) = delta.hit_die {
                *cur = next;
            }
            has_container || has_bab || has_saves || has_sp || has_skills
        }
        ChassisValue::BabGrade(cur) => {
            if let Some(next) = delta.bab_grade {
                *cur = next;
            }
            has_container || has_hd || has_saves || has_sp || has_skills
        }
        ChassisValue::SaveGrades(cur) => {
            if let Some(fort) = delta.fort_save {
                cur.fort = fort;
            }
            if let Some(reflex) = delta.reflex_save {
                cur.reflex = reflex;
            }
            if let Some(will) = delta.will_save {
                cur.will = will;
            }
            has_container || has_hd || has_bab || has_sp || has_skills
        }
        ChassisValue::SkillPoints(cur) => {
            if let Some(next) = delta.skill_points {
                *cur = next;
            }
            has_container || has_hd || has_bab || has_saves || has_skills
        }
        ChassisValue::ClassSkills(cur) => {
            let added = cur.union(delta.add_class_skills);
            *cur = added.difference(delta.remove_class_skills);
            has_container || has_hd || has_bab || has_saves || has_sp
        }
    };

    if invalid {
        conflicts.push(SlotConflict {
            path: path.clone(),
            reason: SlotConflictReason::PayloadKindMismatch {
                expected: value.variant_name().to_string(),
                actual: "mismatched chassis alter field".to_string(),
            },
            involved_sources: sources.clone(),
        });
    }
}
