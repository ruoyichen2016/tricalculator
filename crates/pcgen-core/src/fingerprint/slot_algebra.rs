//! Exhaustive canonical fingerprint encoders for `slot_algebra` types.
//!
//! Zero `Debug` (`{:?}`) formatting is used anywhere in this module. Every struct
//! is destructured exhaustively and every enum is matched exhaustively so adding
//! any field or variant triggers a compile error until hashed.

use super::hasher::{canonical_enum, canonical_struct, CanonicalHash, FingerprintHasher};
use crate::slot_algebra::{
    AlignedClassAdvance, AlterDelta, AttrDelta, AttrValue, ChassisAlter, ChassisSpec, ChassisValue,
    ClassLevelSplit, DecisionSlotAlter, DecisionSlotSpec, DomainQuery, FeatureGrant,
    FeatureGrantAlter, MagicPowerSource, MagicTrackAlter, MagicTrackSpec, PatchKind, PatchOp,
    PayloadAlter, PrepModel, ProjectedClassTree, ProjectedFeatureNode, RebindCadence, SaveGrades,
    ScalingTrackAlter, ScalingTrackGrant, SlotConflict, SlotConflictError, SlotConflictReason,
    SlotNode, SlotPartition, SlotPatch, SlotPayload, SlotPoolKind, SlotTree,
    SpontaneousConversionRule, StandingGuard,
};

// ---------------------------------------------------------------------------
// path.rs
// ---------------------------------------------------------------------------

canonical_enum!(SlotPartition {
    Chassis,
    Features,
    Traits,
});

// ---------------------------------------------------------------------------
// nodes.rs
// ---------------------------------------------------------------------------

canonical_struct!(SaveGrades { fort, reflex, will });

canonical_struct!(ChassisSpec {
    container_kind,
    hit_die,
    bab_grade,
    save_grades,
    skill_points,
    class_skills,
});

canonical_enum!(ChassisValue {
    tuple: [
        ContainerKind(value),
        HitDie(value),
        BabGrade(value),
        SaveGrades(value),
        SkillPoints(value),
        ClassSkills(value),
    ],
});

canonical_enum!(AttrValue {
    tuple: [
        Text(value),
        Int(value),
        Bool(value),
        Rational(value),
        FacetMask(value),
        Tags(value),
    ],
});

canonical_enum!(StandingGuard {
    unit: [NoShield],
    tuple: [Not(inner), All(items), Any(items)],
    fields: [
        MaxArmorCategory { max_category },
        MaxEncumbrance { max_load },
        AlignmentIn { allowed },
        AbilityAtLeast { ability, min_score },
        RequiresFeature { feature_id },
        ChannelAtLeast { channel, min_value },
        LacksCondition { condition },
        ActiveFlag { flag },
    ],
});

canonical_enum!(RebindCadence {
    BuildPermanent,
    DailyRest,
    EncounterTimed,
});

canonical_enum!(MagicPowerSource {
    Arcane,
    Divine,
    Psychic,
    Psionic,
    Alchemical,
});

canonical_enum!(DomainQuery {
    tuple: [Intersection(items), Union(items)],
    fields: [
        ExplicitSet { options },
        EntityTagQuery {
            category,
            required_tags,
            excluded_tags
        },
        ActiveMagicTracks {
            power_filter,
            min_spell_level
        },
        FeaturePool { pool_id, min_level },
        ActiveClasses { exclude_class_ids },
    ],
});

canonical_struct!(DecisionSlotSpec {
    rebind,
    domain_query,
    distinct_from,
    allow_unbound_noop,
    daily_choice_lock,
    concurrency_group,
});

canonical_enum!(PrepModel {
    unit: [SlotPrepared, SpontaneousKnown],
    fields: [
        ArcanistHybrid {
            prep_distinct_slots,
            cast_slots
        },
        PointOrFocusPool { pool_id },
    ],
});

canonical_enum!(SlotPoolKind {
    Standard,
    Restricted,
});

canonical_struct!(SpontaneousConversionRule {
    id,
    target_family,
    allowed_pool,
});

canonical_struct!(MagicTrackSpec {
    track_key,
    power_source,
    prep_model,
    casting_ability,
    spell_list_id,
    max_spell_level,
    table_level_track,
    caster_level_track,
    spontaneous_conversions,
    armored_casting_tags,
});

canonical_struct!(ScalingTrackGrant {
    track_id,
    rate,
    startup,
});

canonical_struct!(FeatureGrant {
    feature_id,
    display_name,
    attrs,
});

canonical_enum!(SlotPayload {
    tuple: [
        Chassis(value),
        FeatureGrant(grant),
        DecisionSlot(spec),
        MagicTrack(spec),
        ScalingTrackGrant(grant),
    ],
    fields: [Container { attrs }],
});

canonical_struct!(SlotNode {
    path,
    unlock_level,
    payload,
    ui_series_group,
    standing_guards,
});

canonical_struct!(SlotTree {
    class_id,
    applied_patches,
    nodes,
});

// ---------------------------------------------------------------------------
// patch.rs
// ---------------------------------------------------------------------------

canonical_enum!(PatchKind {
    Remove,
    Replace,
    Alter,
    Add,
});

canonical_struct!(AttrDelta {
    set_attrs,
    remove_attrs,
});

canonical_struct!(FeatureGrantAlter {
    feature_id,
    display_name,
    attr_delta,
});

canonical_struct!(MagicTrackAlter {
    power_source,
    prep_model,
    casting_ability,
    spell_list_id,
    max_spell_level,
    table_level_track,
    caster_level_track,
    add_spontaneous_conversions,
    remove_spontaneous_conversions,
    add_armored_casting_tags,
    remove_armored_casting_tags,
});

canonical_struct!(DecisionSlotAlter {
    rebind,
    domain_query,
    add_distinct_from,
    remove_distinct_from,
    allow_unbound_noop,
    daily_choice_lock,
    concurrency_group,
});

canonical_struct!(ScalingTrackAlter {
    track_id,
    rate,
    startup,
});

canonical_struct!(ChassisAlter {
    container_kind,
    hit_die,
    bab_grade,
    fort_save,
    reflex_save,
    will_save,
    skill_points,
    add_class_skills,
    remove_class_skills,
});

canonical_enum!(PayloadAlter {
    unit: [None],
    tuple: [
        Chassis(delta),
        Container(delta),
        FeatureGrant(delta),
        MagicTrack(delta),
        DecisionSlot(delta),
        ScalingTrackGrant(delta),
    ],
});

canonical_struct!(AlterDelta {
    unlock_level,
    ui_series_group,
    add_standing_guards,
    remove_standing_guards,
    payload,
});

canonical_enum!(PatchOp {
    unit: [Remove],
    fields: [Replace { node }, Alter { delta }, Add { node },],
});

canonical_struct!(SlotPatch { sources, ops });

canonical_enum!(SlotConflictReason {
    unit: [MissingTarget, AlreadyExists],
    fields: [
        InvalidPath { detail },
        PathKeyMismatch { expected, actual },
        SamePathConflict {
            left_kind,
            right_kind
        },
        AlterCollision { field },
        AlterPayloadMismatch {
            left_payload,
            right_payload
        },
        AncestorDescendantConflict {
            ancestor,
            ancestor_kind,
            descendant,
            descendant_kind
        },
        InternalContradiction { detail },
        MissingParent { parent },
        PayloadKindMismatch { expected, actual },
    ],
});

canonical_struct!(SlotConflict {
    path,
    reason,
    involved_sources,
});

canonical_struct!(SlotConflictError { conflicts });

// ---------------------------------------------------------------------------
// progression.rs
// ---------------------------------------------------------------------------

canonical_struct!(AlignedClassAdvance {
    source_class_id,
    target_class_id,
    feature_levels,
});

canonical_struct!(ClassLevelSplit {
    class_id,
    chassis_levels,
    effective_feature_level,
});

canonical_struct!(ProjectedFeatureNode {
    node,
    effective_standing_guards,
});

canonical_struct!(ProjectedClassTree {
    class_id,
    level_split,
    chassis,
    active_features,
});

// ---------------------------------------------------------------------------
// Public FingerprintHasher writers & standalone digest helpers
// ---------------------------------------------------------------------------

impl FingerprintHasher {
    pub fn write_slot_partition(&mut self, value: SlotPartition) {
        value.canonical_hash(self);
    }

    pub fn write_save_grades(&mut self, value: SaveGrades) {
        value.canonical_hash(self);
    }

    pub fn write_chassis_spec(&mut self, value: &ChassisSpec) {
        value.canonical_hash(self);
    }

    pub fn write_chassis_value(&mut self, value: &ChassisValue) {
        value.canonical_hash(self);
    }

    pub fn write_attr_value(&mut self, value: &AttrValue) {
        value.canonical_hash(self);
    }

    pub fn write_standing_guard(&mut self, value: &StandingGuard) {
        value.canonical_hash(self);
    }

    pub fn write_rebind_cadence(&mut self, value: RebindCadence) {
        value.canonical_hash(self);
    }

    pub fn write_domain_query(&mut self, value: &DomainQuery) {
        value.canonical_hash(self);
    }

    pub fn write_decision_slot_spec(&mut self, value: &DecisionSlotSpec) {
        value.canonical_hash(self);
    }

    pub fn write_magic_power_source(&mut self, value: MagicPowerSource) {
        value.canonical_hash(self);
    }

    pub fn write_prep_model(&mut self, value: &PrepModel) {
        value.canonical_hash(self);
    }

    pub fn write_slot_pool_kind(&mut self, value: SlotPoolKind) {
        value.canonical_hash(self);
    }

    pub fn write_spontaneous_conversion_rule(&mut self, value: &SpontaneousConversionRule) {
        value.canonical_hash(self);
    }

    pub fn write_magic_track_spec(&mut self, value: &MagicTrackSpec) {
        value.canonical_hash(self);
    }

    pub fn write_scaling_track_grant(&mut self, value: &ScalingTrackGrant) {
        value.canonical_hash(self);
    }

    pub fn write_feature_grant(&mut self, value: &FeatureGrant) {
        value.canonical_hash(self);
    }

    pub fn write_slot_payload(&mut self, value: &SlotPayload) {
        value.canonical_hash(self);
    }

    pub fn write_slot_node(&mut self, value: &SlotNode) {
        value.canonical_hash(self);
    }

    pub fn write_slot_tree(&mut self, value: &SlotTree) {
        value.canonical_hash(self);
    }

    pub fn write_patch_kind(&mut self, value: PatchKind) {
        value.canonical_hash(self);
    }

    pub fn write_attr_delta(&mut self, value: &AttrDelta) {
        value.canonical_hash(self);
    }

    pub fn write_alter_delta(&mut self, value: &AlterDelta) {
        value.canonical_hash(self);
    }

    pub fn write_patch_op(&mut self, value: &PatchOp) {
        value.canonical_hash(self);
    }

    pub fn write_slot_patch(&mut self, value: &SlotPatch) {
        value.canonical_hash(self);
    }

    pub fn write_slot_conflict_error(&mut self, value: &SlotConflictError) {
        value.canonical_hash(self);
    }

    pub fn write_aligned_class_advance(&mut self, value: &AlignedClassAdvance) {
        value.canonical_hash(self);
    }

    pub fn write_class_level_split(&mut self, value: &ClassLevelSplit) {
        value.canonical_hash(self);
    }

    pub fn write_projected_class_tree(&mut self, value: &ProjectedClassTree) {
        value.canonical_hash(self);
    }
}

/// Deterministic canonical fingerprint of a [`SlotTree`].
pub fn slot_tree_fingerprint(tree: &SlotTree) -> String {
    let mut hasher = FingerprintHasher::new();
    hasher.write_tag("pcgen-rust/slot-algebra/slot-tree");
    hasher.write_slot_tree(tree);
    hasher.finish()
}

/// Deterministic canonical fingerprint of a [`SlotPatch`].
pub fn slot_patch_fingerprint(patch: &SlotPatch) -> String {
    let mut hasher = FingerprintHasher::new();
    hasher.write_tag("pcgen-rust/slot-algebra/slot-patch");
    hasher.write_slot_patch(patch);
    hasher.finish()
}

/// Deterministic canonical fingerprint of a [`ProjectedClassTree`].
pub fn projected_class_tree_fingerprint(projected: &ProjectedClassTree) -> String {
    let mut hasher = FingerprintHasher::new();
    hasher.write_tag("pcgen-rust/slot-algebra/projected-class-tree");
    hasher.write_projected_class_tree(projected);
    hasher.finish()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::abstract_values::{BabGrade, ContainerKind, SaveGrade};
    use crate::coords::SlotPath;
    use crate::facet_mask::FacetMask;
    use crate::slot_algebra::{apply_patch, compose_patches, CHASSIS_CLASS_SKILLS};
    use std::collections::{BTreeMap, BTreeSet};

    fn sample_monk_tree() -> SlotTree {
        let mut tree = SlotTree::new(
            "monk",
            ChassisSpec::new(
                ContainerKind::BaseClass,
                8,
                BabGrade::Medium,
                SaveGrades::new(SaveGrade::Good, SaveGrade::Good, SaveGrade::Good),
                4,
                FacetMask::ACROBATICS | FacetMask::PERCEPTION | FacetMask::STEALTH,
            ),
        );
        let mut ki_attrs = BTreeMap::new();
        ki_attrs.insert("key_ability".to_string(), AttrValue::text("WIS"));
        let ki_pool = SlotNode::new(
            "features.ki_pool",
            4,
            SlotPayload::Container { attrs: ki_attrs },
        )
        .with_ui_series_group("ki_pool");

        let ki_power_12 = SlotNode::new(
            "features.ki_pool.ki_power_12",
            12,
            SlotPayload::DecisionSlot(DecisionSlotSpec {
                rebind: RebindCadence::BuildPermanent,
                domain_query: DomainQuery::FeaturePool {
                    pool_id: "ki_powers".to_string(),
                    min_level: Some(12),
                },
                distinct_from: BTreeSet::new(),
                allow_unbound_noop: false,
                daily_choice_lock: false,
                concurrency_group: None,
            }),
        );

        if let Err(err) = tree.insert_node(ki_pool) {
            panic!("failed to insert ki_pool: {err}");
        }
        if let Err(err) = tree.insert_node(ki_power_12) {
            panic!("failed to insert ki_power_12: {err}");
        }
        tree
    }

    #[test]
    fn canonical_hash_is_strictly_identical_across_commuted_composition_and_application() {
        let base = sample_monk_tree();

        let p1 = SlotPatch::new("scaled_fist")
            .with_alter(
                "features.ki_pool",
                AlterDelta::container(AttrDelta::set("key_ability", AttrValue::text("CHA"))),
            )
            .with_alter(
                CHASSIS_CLASS_SKILLS,
                AlterDelta::chassis(ChassisAlter {
                    add_class_skills: FacetMask::INTIMIDATE,
                    ..ChassisAlter::default()
                }),
            );

        let p2 = SlotPatch::new("drunken_master")
            .with_alter(
                "features.ki_pool",
                AlterDelta::container(AttrDelta::set("drunken_ki", AttrValue::Bool(true))),
            )
            .with_add(SlotNode::new(
                "features.ki_pool.drunken_strength",
                5,
                SlotPayload::FeatureGrant(FeatureGrant::new(
                    "drunken_strength",
                    "Drunken Strength",
                )),
            ));

        let p12 = match compose_patches(&p1, &p2) {
            Ok(p) => p,
            Err(err) => panic!("p1 (x) p2 failed: {err}"),
        };
        let p21 = match compose_patches(&p2, &p1) {
            Ok(p) => p,
            Err(err) => panic!("p2 (x) p1 failed: {err}"),
        };

        let fp_p12 = slot_patch_fingerprint(&p12);
        let fp_p21 = slot_patch_fingerprint(&p21);
        assert!(fp_p12.starts_with("fnv1a64:"));
        assert_eq!(fp_p12, fp_p21);

        let t_12 = match apply_patch(&base, &p12) {
            Ok(t) => t,
            Err(err) => panic!("apply p12 failed: {err}"),
        };
        let t_seq_12 = match apply_patch(&base, &p1).and_then(|t| apply_patch(&t, &p2)) {
            Ok(t) => t,
            Err(err) => panic!("apply p1 then p2 failed: {err}"),
        };
        let t_seq_21 = match apply_patch(&base, &p2).and_then(|t| apply_patch(&t, &p1)) {
            Ok(t) => t,
            Err(err) => panic!("apply p2 then p1 failed: {err}"),
        };

        let fp_t12 = slot_tree_fingerprint(&t_12);
        assert_eq!(fp_t12, slot_tree_fingerprint(&t_seq_12));
        assert_eq!(fp_t12, slot_tree_fingerprint(&t_seq_21));
        assert_ne!(fp_t12, slot_tree_fingerprint(&base));
    }

    #[test]
    fn canonical_hash_is_sensitive_to_ui_series_guards_magic_prep_and_decision_flags() {
        let base_magic = MagicTrackSpec::new(
            "magus",
            MagicPowerSource::Arcane,
            PrepModel::SlotPrepared,
            "INT",
            "magus",
            6,
        );
        let mut spont_magic = base_magic.clone();
        spont_magic.prep_model = PrepModel::SpontaneousKnown;
        spont_magic.casting_ability = "CHA".to_string();

        let mut hybrid_magic = base_magic.clone();
        let mut prep_slots = BTreeMap::new();
        prep_slots.insert(1, 2);
        let mut cast_slots = BTreeMap::new();
        cast_slots.insert(1, 3);
        hybrid_magic.prep_model = PrepModel::ArcanistHybrid {
            prep_distinct_slots: prep_slots,
            cast_slots,
        };

        let mut h1 = FingerprintHasher::new();
        h1.write_magic_track_spec(&base_magic);
        let mut h2 = FingerprintHasher::new();
        h2.write_magic_track_spec(&spont_magic);
        let mut h3 = FingerprintHasher::new();
        h3.write_magic_track_spec(&hybrid_magic);

        let digests = BTreeSet::from([h1.finish(), h2.finish(), h3.finish()]);
        assert_eq!(digests.len(), 3);

        // DecisionSlot flag sensitivity (rebind, allow_unbound_noop, daily_choice_lock)
        let ds_base = DecisionSlotSpec {
            rebind: RebindCadence::EncounterTimed,
            domain_query: DomainQuery::ActiveMagicTracks {
                power_filter: Some(MagicPowerSource::Arcane),
                min_spell_level: Some(1),
            },
            distinct_from: BTreeSet::new(),
            allow_unbound_noop: false,
            daily_choice_lock: false,
            concurrency_group: Some("martial_flexibility".to_string()),
        };
        let mut ds_locked = ds_base.clone();
        ds_locked.daily_choice_lock = true;

        let mut dh1 = FingerprintHasher::new();
        dh1.write_decision_slot_spec(&ds_base);
        let mut dh2 = FingerprintHasher::new();
        dh2.write_decision_slot_spec(&ds_locked);
        assert_ne!(dh1.finish(), dh2.finish());

        // StandingGuard & ui_series_group sensitivity on SlotNode
        let n1 = SlotNode::new(
            SlotPath::new("features.evasion"),
            2,
            SlotPayload::FeatureGrant(FeatureGrant::new("evasion", "Evasion")),
        );
        let n2 = n1.clone().with_ui_series_group("evasion_line");
        let n3 = n1
            .clone()
            .with_standing_guard(StandingGuard::MaxArmorCategory {
                max_category: "light".to_string(),
            });

        let mut nh1 = FingerprintHasher::new();
        nh1.write_slot_node(&n1);
        let mut nh2 = FingerprintHasher::new();
        nh2.write_slot_node(&n2);
        let mut nh3 = FingerprintHasher::new();
        nh3.write_slot_node(&n3);
        let node_digests = BTreeSet::from([nh1.finish(), nh2.finish(), nh3.finish()]);
        assert_eq!(node_digests.len(), 3);
    }

    #[test]
    fn projected_class_tree_fingerprint_is_sensitive_to_aligned_feature_levels() {
        let base = sample_monk_tree();
        let proj_5 = match base.project_with_aligned(5, &[]) {
            Ok(p) => p,
            Err(err) => panic!("project 5 failed: {err}"),
        };
        let proj_12 = match base.project_with_aligned(
            5,
            &[AlignedClassAdvance::from_prestige_levels(
                "evangelist",
                "monk",
                8,
                1,
            )],
        ) {
            Ok(p) => p,
            Err(err) => panic!("project 5+7 failed: {err}"),
        };

        let fp5 = projected_class_tree_fingerprint(&proj_5);
        let fp12 = projected_class_tree_fingerprint(&proj_12);
        assert!(fp5.starts_with("fnv1a64:"));
        assert_ne!(fp5, fp12);
    }
}
