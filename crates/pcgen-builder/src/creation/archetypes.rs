//! Pure multi-archetype `SlotTree ⊗` conflict preview and validation helpers.
//!
//! Lifts [`VariantDefinition`] records into algebraic [`SlotPatch`] values and
//! composes them strictly commutatively via [`pcgen_core::slot_algebra::compose_all_patches`]
//! (`⊗`), reporting either a deterministic compatible stack summary or the exact
//! [`SlotConflictError`] collision paths and conflicting archetype names BEFORE
//! mutating a [`CharacterDraft`].

use super::resolve_variant;
use crate::BuilderError;
use pcgen_core::abstract_values::BabGrade;
use pcgen_core::coords::SlotPath;
use pcgen_core::domain::AttackProgression;
use pcgen_core::fingerprint::slot_algebra::slot_patch_fingerprint;
use pcgen_core::slot_algebra::{
    compose_all_patches, AlterDelta, AttrValue, ChassisAlter, FeatureGrant, PatchOp,
    SlotConflictError, SlotNode, SlotPatch, SlotPayload, SlotTree, CHASSIS_BAB_GRADE,
    CHASSIS_HIT_DIE, CHASSIS_SKILL_POINTS,
};
use pcgen_core::{CompiledRulePack, ReplaceTarget, VariantDefinition};
use pcgen_engine_core::CharacterDraft;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Resolved archetype metadata included in an [`ArchetypeStackPreview`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArchetypeEntry {
    pub id: String,
    pub name: String,
}

/// Deterministic conflict entry reported when `P1 ⊗ P2` collides.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArchetypeConflictDetail {
    pub path: SlotPath,
    pub reason: String,
    pub archetypes: Vec<String>,
}

/// Non-mutating result of composing a class's archetype stack via `SlotTree ⊗`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArchetypeStackPreview {
    pub class_id: String,
    pub archetypes: Vec<ArchetypeEntry>,
    pub compatible: bool,
    pub composed_patch_fingerprint: Option<String>,
    pub op_count: usize,
    pub removed_paths: Vec<SlotPath>,
    pub added_paths: Vec<SlotPath>,
    pub altered_paths: Vec<SlotPath>,
    pub conflicts: Vec<ArchetypeConflictDetail>,
}

impl ArchetypeStackPreview {
    /// Human-readable commutative stack expression (e.g. `"Sacred Huntsmaster ⊗ Ravener Hunter"`).
    pub fn stack_expression(&self) -> String {
        self.archetypes
            .iter()
            .map(|entry| entry.name.as_str())
            .collect::<Vec<_>>()
            .join(" ⊗ ")
    }
}

/// Convert a [`VariantDefinition`] into an algebraic [`SlotPatch`] anchored to
/// `class_id`'s [`SlotTree`] (when present) or canonical `features.<class>.<slug>` paths.
pub fn variant_to_slot_patch(
    pack: &CompiledRulePack,
    class_id: &str,
    variant: &VariantDefinition,
) -> SlotPatch {
    let source_label = if variant.name.trim().is_empty() {
        variant.id.clone()
    } else {
        variant.name.clone()
    };
    let mut patch = SlotPatch::new(source_label);
    let class_slug = slugify_segment(class_id);
    let variant_slug = slugify_segment(&variant.name);
    let base_tree = pack.slot_tree_for_class(class_id);

    for replace_entry in &variant.replaces {
        let target = ReplaceTarget::parse(replace_entry);
        let matched_paths = match base_tree {
            Some(tree) => find_matching_tree_paths(tree, &target, replace_entry),
            None => Vec::new(),
        };
        if matched_paths.is_empty() {
            let clean_name = target_name(&target);
            let fallback_slug = slugify_segment(clean_name);
            if !fallback_slug.is_empty() {
                let path = SlotPath::new(format!("features.{class_slug}.{fallback_slug}"));
                patch = patch.with_remove(path);
            }
        } else {
            for path in matched_paths {
                patch = patch.with_remove(path);
            }
        }
    }

    for (idx, grant) in variant.grant_entries().into_iter().enumerate() {
        let grant_slug = slugify_segment(&grant.name);
        let leaf = if grant_slug.is_empty() {
            format!("grant_{}", idx + 1)
        } else {
            grant_slug
        };
        let mut path = SlotPath::new(format!("features.{class_slug}.arch_{variant_slug}_{leaf}"));
        if patch.ops.contains_key(&path) {
            path = SlotPath::new(format!(
                "features.{class_slug}.arch_{variant_slug}_{leaf}_{}",
                idx + 1
            ));
        }
        let unlock_level = grant.level.unwrap_or(1).max(1);
        let node = SlotNode::new(
            path,
            unlock_level,
            SlotPayload::FeatureGrant(FeatureGrant::new(leaf, grant.name)),
        );
        patch = patch.with_add(node);
    }

    if let Some(hd) = variant.override_hit_die {
        patch = patch.with_alter(
            CHASSIS_HIT_DIE,
            AlterDelta::chassis(ChassisAlter {
                hit_die: Some(hd),
                ..ChassisAlter::default()
            }),
        );
    }
    if let Some(attack) = variant.override_attack {
        if let Some(bab_grade) = map_attack_to_bab_grade(attack) {
            patch = patch.with_alter(
                CHASSIS_BAB_GRADE,
                AlterDelta::chassis(ChassisAlter {
                    bab_grade: Some(bab_grade),
                    ..ChassisAlter::default()
                }),
            );
        }
    }
    if let Some(sp) = variant.override_skill_points {
        patch = patch.with_alter(
            CHASSIS_SKILL_POINTS,
            AlterDelta::chassis(ChassisAlter {
                skill_points: Some(sp),
                ..ChassisAlter::default()
            }),
        );
    }

    patch
}

/// Preview composing `archetype_ids` on `class_id` via `compose_all_patches` (`⊗`)
/// without mutating any character state.
pub fn preview_archetype_stack(
    pack: &CompiledRulePack,
    class_id: &str,
    archetype_ids: &[String],
) -> Result<ArchetypeStackPreview, BuilderError> {
    let (entries, patches) = resolve_archetype_patches(pack, class_id, archetype_ids)?;
    match compose_all_patches(&patches) {
        Ok(composed) => Ok(build_compatible_preview(class_id, entries, &composed)),
        Err(slot_err) => Ok(build_conflict_preview(class_id, entries, &slot_err)),
    }
}

/// Compose `archetype_ids` via `⊗` and return `Err(BuilderError::ArchetypeConflict)`
/// when any slot collision occurs.
pub fn validate_archetype_stack(
    pack: &CompiledRulePack,
    class_id: &str,
    archetype_ids: &[String],
) -> Result<ArchetypeStackPreview, BuilderError> {
    let (entries, patches) = resolve_archetype_patches(pack, class_id, archetype_ids)?;
    match compose_all_patches(&patches) {
        Ok(composed) => Ok(build_compatible_preview(class_id, entries, &composed)),
        Err(error) => Err(BuilderError::ArchetypeConflict {
            class_id: class_id.to_string(),
            error,
        }),
    }
}

fn build_compatible_preview(
    class_id: &str,
    entries: Vec<ArchetypeEntry>,
    composed: &SlotPatch,
) -> ArchetypeStackPreview {
    let mut removed_paths = Vec::new();
    let mut added_paths = Vec::new();
    let mut altered_paths = Vec::new();
    for (path, op) in &composed.ops {
        match op {
            PatchOp::Remove => removed_paths.push(path.clone()),
            PatchOp::Add { .. } => added_paths.push(path.clone()),
            PatchOp::Alter { .. } | PatchOp::Replace { .. } => {
                altered_paths.push(path.clone());
            }
        }
    }
    ArchetypeStackPreview {
        class_id: class_id.to_string(),
        archetypes: entries,
        compatible: true,
        composed_patch_fingerprint: Some(slot_patch_fingerprint(composed)),
        op_count: composed.ops.len(),
        removed_paths,
        added_paths,
        altered_paths,
        conflicts: Vec::new(),
    }
}

/// Preview all archetype stacks present on `draft`, optionally merged with
/// candidate `extra_archetypes` for `extra_class`.
pub fn preview_draft_archetypes(
    pack: &CompiledRulePack,
    draft: &CharacterDraft,
    extra_class: Option<&str>,
    extra_archetypes: &[String],
) -> Result<Vec<ArchetypeStackPreview>, BuilderError> {
    let by_class = collect_draft_archetypes_by_class(draft, extra_class, extra_archetypes);
    let mut previews = Vec::new();
    for (class_id, arch_ids) in by_class {
        if arch_ids.is_empty() {
            continue;
        }
        previews.push(preview_archetype_stack(pack, &class_id, &arch_ids)?);
    }
    Ok(previews)
}

/// Validate all archetype stacks present on `draft`, rejecting any colliding
/// composition with [`BuilderError::ArchetypeConflict`].
pub fn validate_draft_archetypes(
    pack: &CompiledRulePack,
    draft: &CharacterDraft,
) -> Result<(), BuilderError> {
    let by_class = collect_draft_archetypes_by_class(draft, None, &[]);
    for (class_id, arch_ids) in by_class {
        if arch_ids.len() >= 2 {
            let _ = validate_archetype_stack(pack, &class_id, &arch_ids)?;
        }
    }
    Ok(())
}

/// Collect all archetype identifiers grouped by class from `draft.advancement`,
/// `draft.decisions` (`features.<class>.archetypes*`), and optional extra additions.
pub fn collect_draft_archetypes_by_class(
    draft: &CharacterDraft,
    extra_class: Option<&str>,
    extra_archetypes: &[String],
) -> BTreeMap<String, Vec<String>> {
    let mut by_class: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut class_slug_map: BTreeMap<String, String> = BTreeMap::new();

    for frame in &draft.advancement {
        for lane in &frame.lanes {
            class_slug_map
                .entry(slugify_segment(&lane.class_id))
                .or_insert_with(|| lane.class_id.clone());
            if let Some(arch) = lane.archetype.as_deref() {
                let trimmed = arch.trim();
                if !trimmed.is_empty() {
                    push_unique_ci(by_class.entry(lane.class_id.clone()).or_default(), trimmed);
                }
            }
        }
    }

    for rec in &draft.decisions {
        let path_str = rec.slot_path.as_str();
        let owner = rec.owner_class_id.clone().or_else(|| {
            let rest = path_str.strip_prefix("features.")?;
            let (class_part, tail) = rest.split_once('.')?;
            if tail.starts_with("archetype") {
                class_slug_map
                    .get(&slugify_segment(class_part))
                    .cloned()
                    .or_else(|| Some(class_part.to_string()))
            } else {
                None
            }
        });
        let Some(class_id) = owner else {
            continue;
        };
        if !path_str.contains(".archetype") {
            continue;
        }
        for val in rec.binding.values() {
            let trimmed = val.trim();
            if !trimmed.is_empty() {
                push_unique_ci(by_class.entry(class_id.clone()).or_default(), trimmed);
            }
        }
    }

    if let Some(target_class) = extra_class.map(str::trim).filter(|c| !c.is_empty()) {
        let canonical = by_class
            .keys()
            .find(|k| k.eq_ignore_ascii_case(target_class))
            .cloned()
            .unwrap_or_else(|| target_class.to_string());
        for arch in extra_archetypes {
            let trimmed = arch.trim();
            if !trimmed.is_empty() {
                push_unique_ci(by_class.entry(canonical.clone()).or_default(), trimmed);
            }
        }
    }

    by_class
}

fn push_unique_ci(list: &mut Vec<String>, candidate: &str) {
    if !list
        .iter()
        .any(|existing| existing.eq_ignore_ascii_case(candidate))
    {
        list.push(candidate.to_string());
    }
}

fn resolve_archetype_patches(
    pack: &CompiledRulePack,
    class_id: &str,
    archetype_ids: &[String],
) -> Result<(Vec<ArchetypeEntry>, Vec<SlotPatch>), BuilderError> {
    let mut entries = Vec::new();
    let mut patches = Vec::new();
    let mut seen_ids = BTreeSet::new();

    for raw_id in archetype_ids {
        let trimmed = raw_id.trim();
        if trimmed.is_empty() {
            continue;
        }
        let variant = resolve_variant(pack, trimmed)?;
        if let Some(applies_to) = &variant.applies_to {
            if !applies_to.eq_ignore_ascii_case(class_id) {
                return Err(BuilderError::UnknownVariant(format!(
                    "{} (applies to {}, not {})",
                    variant.name, applies_to, class_id
                )));
            }
        }
        if !seen_ids.insert(variant.id.to_ascii_lowercase()) {
            continue;
        }
        patches.push(variant_to_slot_patch(pack, class_id, &variant));
        entries.push(ArchetypeEntry {
            id: variant.id,
            name: variant.name,
        });
    }

    Ok((entries, patches))
}

fn build_conflict_preview(
    class_id: &str,
    entries: Vec<ArchetypeEntry>,
    slot_err: &SlotConflictError,
) -> ArchetypeStackPreview {
    let conflicts = slot_err
        .conflicts
        .iter()
        .map(|conflict| ArchetypeConflictDetail {
            path: conflict.path.clone(),
            reason: conflict.reason.to_string(),
            archetypes: conflict.involved_sources.iter().cloned().collect(),
        })
        .collect();
    ArchetypeStackPreview {
        class_id: class_id.to_string(),
        archetypes: entries,
        compatible: false,
        composed_patch_fingerprint: None,
        op_count: 0,
        removed_paths: Vec::new(),
        added_paths: Vec::new(),
        altered_paths: Vec::new(),
        conflicts,
    }
}

fn find_matching_tree_paths(
    tree: &SlotTree,
    target: &ReplaceTarget,
    raw_entry: &str,
) -> Vec<SlotPath> {
    let target_clean = target_name(target);
    let target_slug = slugify_segment(target_clean);
    let mut matches = Vec::new();

    for (path, node) in &tree.nodes {
        let hit = match &node.payload {
            SlotPayload::FeatureGrant(grant) => {
                grant.display_name.eq_ignore_ascii_case(target_clean)
                    || grant.feature_id.eq_ignore_ascii_case(&target_slug)
                    || grant.attrs.get("anchor").is_some_and(|val| match val {
                        AttrValue::Text(text) => slugify_segment(text) == target_slug,
                        _ => false,
                    })
                    || target.matches_feature_name(&grant.display_name)
                    || (target.matches_feature_line(raw_entry)
                        && grant.display_name.eq_ignore_ascii_case(raw_entry))
            }
            _ => false,
        };
        let suffix_hit = !target_slug.is_empty()
            && path
                .as_str()
                .rsplit('.')
                .next()
                .is_some_and(|seg| seg.eq_ignore_ascii_case(&target_slug));
        if hit || suffix_hit {
            matches.push(path.clone());
        }
    }
    matches
}

fn target_name(target: &ReplaceTarget) -> &str {
    match target {
        ReplaceTarget::Name(name) => name.as_str(),
        ReplaceTarget::TypeTag(tag) => tag.as_str(),
    }
}

fn map_attack_to_bab_grade(attack: AttackProgression) -> Option<BabGrade> {
    match attack {
        AttackProgression::Full => Some(BabGrade::Full),
        AttackProgression::ThreeQuarter => Some(BabGrade::Medium),
        AttackProgression::Half => Some(BabGrade::Poor),
        AttackProgression::Custom | AttackProgression::None => None,
    }
}

pub(crate) fn slugify_segment(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut prev_sep = true;
    for ch in input.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            prev_sep = false;
        } else if !prev_sep {
            out.push('_');
            prev_sep = true;
        }
    }
    out.trim_end_matches('_').to_string()
}
