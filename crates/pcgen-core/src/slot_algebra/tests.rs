//! Comprehensive unit tests for `(SlotTree, ▷, ⊗)`, the 4-kind conflict lattice,
//! `chassis.*` vs `features.*` partitioning, `SlotPayload::MagicTrack`,
//! *Scaled Fist*, *Eldritch Scion*, *Eldritch Scoundrel*, *Skirmisher*,
//! *Evangelist (Aligned Class)*, transitive `StandingGuard`s, and `CanonicalHash`.

use super::*;
use crate::abstract_values::{BabGrade, ContainerKind, SaveGrade};
use crate::coords::{ScalingTrackId, SlotPath};
use crate::facet_mask::FacetMask;
use crate::fingerprint::slot_algebra::{
    projected_class_tree_fingerprint, slot_patch_fingerprint, slot_tree_fingerprint,
};
use crate::rational::Rational;
use std::collections::{BTreeMap, BTreeSet};

fn must_ok<T, E: std::fmt::Display>(res: Result<T, E>, context: &str) -> T {
    match res {
        Ok(val) => val,
        Err(err) => panic!("{context}: {err}"),
    }
}

fn must_err<T, E>(res: Result<T, E>, context: &str) -> E {
    match res {
        Ok(_) => panic!("{context}: expected Err, got Ok"),
        Err(err) => err,
    }
}

fn must_some<T>(opt: Option<T>, context: &str) -> T {
    match opt {
        Some(val) => val,
        None => panic!("{context}: expected Some, got None"),
    }
}

fn rat(n: i64, d: i64) -> Rational {
    must_ok(Rational::new(n, d), "invalid test rational")
}

fn build_monk_tree() -> SlotTree {
    let mut tree = SlotTree::new(
        "monk",
        ChassisSpec::new(
            ContainerKind::BaseClass,
            8,
            BabGrade::Medium,
            SaveGrades::new(SaveGrade::Good, SaveGrade::Good, SaveGrade::Good),
            4,
            FacetMask::ACROBATICS | FacetMask::CLIMB | FacetMask::PERCEPTION | FacetMask::STEALTH,
        ),
    );

    let flurry = SlotNode::new(
        "features.flurry_of_blows",
        1,
        SlotPayload::FeatureGrant(FeatureGrant::new("flurry_of_blows", "Flurry of Blows")),
    )
    .with_standing_guard(StandingGuard::MaxArmorCategory {
        max_category: "none".to_string(),
    })
    .with_standing_guard(StandingGuard::NoShield);

    let unarmed_track = SlotNode::new(
        "features.unarmed_strike",
        1,
        SlotPayload::ScalingTrackGrant(ScalingTrackGrant::new(
            ScalingTrackId::new("track.monk.unarmed"),
            Rational::ONE,
            Rational::ZERO,
        )),
    )
    .with_ui_series_group("unarmed_strike");

    let bonus_feat_1 = SlotNode::new(
        "features.bonus_feat_1",
        1,
        SlotPayload::DecisionSlot(DecisionSlotSpec {
            rebind: RebindCadence::BuildPermanent,
            domain_query: DomainQuery::ExplicitSet {
                options: BTreeSet::from([
                    "dodge".to_string(),
                    "improved_grapple".to_string(),
                    "stunning_fist".to_string(),
                ]),
            },
            distinct_from: BTreeSet::new(),
            allow_unbound_noop: false,
            daily_choice_lock: false,
            concurrency_group: None,
        }),
    )
    .with_ui_series_group("monk_bonus_feats");

    let slow_fall = SlotNode::new(
        "features.slow_fall",
        4,
        SlotPayload::FeatureGrant(FeatureGrant::new("slow_fall", "Slow Fall")),
    );

    let mut ki_attrs = BTreeMap::new();
    ki_attrs.insert("key_ability".to_string(), AttrValue::text("WIS"));
    ki_attrs.insert("pool_scale".to_string(), AttrValue::Rational(rat(1, 2)));
    let ki_pool = SlotNode::new(
        "features.ki_pool",
        4,
        SlotPayload::Container { attrs: ki_attrs },
    )
    .with_ui_series_group("ki_pool");

    let ki_strike = SlotNode::new(
        "features.ki_pool.ki_strike_magic",
        4,
        SlotPayload::FeatureGrant(FeatureGrant::new("ki_strike_magic", "Ki Strike (Magic)")),
    )
    .with_ui_series_group("ki_pool");

    let ki_power_8 = SlotNode::new(
        "features.ki_pool.ki_power_8",
        8,
        SlotPayload::DecisionSlot(DecisionSlotSpec {
            rebind: RebindCadence::BuildPermanent,
            domain_query: DomainQuery::FeaturePool {
                pool_id: "ki_powers".to_string(),
                min_level: Some(8),
            },
            distinct_from: BTreeSet::new(),
            allow_unbound_noop: false,
            daily_choice_lock: false,
            concurrency_group: None,
        }),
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
            distinct_from: BTreeSet::from([SlotPath::new("features.ki_pool.ki_power_8")]),
            allow_unbound_noop: false,
            daily_choice_lock: false,
            concurrency_group: None,
        }),
    )
    .with_ui_series_group("ki_pool");

    for node in [
        flurry,
        unarmed_track,
        bonus_feat_1,
        slow_fall,
        ki_pool,
        ki_strike,
        ki_power_8,
        ki_power_12,
    ] {
        must_ok(tree.insert_node(node), "insert base monk node");
    }
    tree
}

fn build_magus_tree() -> SlotTree {
    let mut tree = SlotTree::new(
        "magus",
        ChassisSpec::new(
            ContainerKind::BaseClass,
            8,
            BabGrade::Medium,
            SaveGrades::new(SaveGrade::Good, SaveGrade::Poor, SaveGrade::Good),
            2,
            FacetMask::KNOWLEDGE_ARCANA | FacetMask::SPELLCRAFT | FacetMask::USE_MAGIC_DEVICE,
        ),
    );
    let mut magic = MagicTrackSpec::new(
        "magus",
        MagicPowerSource::Arcane,
        PrepModel::SlotPrepared,
        "INT",
        "magus",
        6,
    );
    magic.armored_casting_tags.insert("light_armor".to_string());

    let magic_node = SlotNode::new("features.magic_track", 1, SlotPayload::MagicTrack(magic))
        .with_ui_series_group("casting");
    let spell_recall = SlotNode::new(
        "features.magic_track.spell_recall",
        4,
        SlotPayload::FeatureGrant(FeatureGrant::new("spell_recall", "Spell Recall")),
    );
    let spell_combat = SlotNode::new(
        "features.spell_combat",
        1,
        SlotPayload::FeatureGrant(FeatureGrant::new("spell_combat", "Spell Combat")),
    );

    for node in [magic_node, spell_recall, spell_combat] {
        must_ok(tree.insert_node(node), "insert base magus node");
    }
    tree
}

fn build_rogue_tree() -> SlotTree {
    let mut tree = SlotTree::new(
        "rogue",
        ChassisSpec::new(
            ContainerKind::BaseClass,
            8,
            BabGrade::Medium,
            SaveGrades::new(SaveGrade::Poor, SaveGrade::Good, SaveGrade::Poor),
            8,
            FacetMask::ACROBATICS
                | FacetMask::PERCEPTION
                | FacetMask::STEALTH
                | FacetMask::PF1_DISABLE_DEVICE,
        ),
    );
    let sneak_attack = SlotNode::new(
        "features.sneak_attack",
        1,
        SlotPayload::ScalingTrackGrant(ScalingTrackGrant::new(
            ScalingTrackId::new("track.sneak_attack"),
            rat(1, 2),
            rat(1, 2),
        )),
    )
    .with_ui_series_group("sneak_attack");
    let trapfinding = SlotNode::new(
        "features.trapfinding",
        1,
        SlotPayload::FeatureGrant(FeatureGrant::new("trapfinding", "Trapfinding")),
    );

    must_ok(tree.insert_node(sneak_attack), "insert sneak_attack");
    must_ok(tree.insert_node(trapfinding), "insert trapfinding");
    tree
}

fn build_ranger_tree() -> SlotTree {
    let mut tree = SlotTree::new(
        "ranger",
        ChassisSpec::new(
            ContainerKind::BaseClass,
            10,
            BabGrade::Full,
            SaveGrades::new(SaveGrade::Good, SaveGrade::Good, SaveGrade::Poor),
            6,
            FacetMask::PERCEPTION | FacetMask::STEALTH | FacetMask::SURVIVAL,
        ),
    );

    let magic = MagicTrackSpec::new(
        "ranger",
        MagicPowerSource::Divine,
        PrepModel::SlotPrepared,
        "WIS",
        "ranger",
        4,
    );
    let magic_node = SlotNode::new("features.magic_track", 4, SlotPayload::MagicTrack(magic))
        .with_ui_series_group("casting");
    let magic_child = SlotNode::new(
        "features.magic_track.orisons_none",
        4,
        SlotPayload::FeatureGrant(FeatureGrant::new("ranger_casting_rules", "Divine Casting")),
    );

    let companion = SlotNode::new(
        "features.hunters_bond_companion",
        4,
        SlotPayload::ScalingTrackGrant(ScalingTrackGrant::new(
            ScalingTrackId::new("track.animal_companion"),
            Rational::ONE,
            Rational::from_integer(-3),
        )),
    );

    let combat_style = SlotNode::new(
        "features.combat_style",
        2,
        SlotPayload::Container {
            attrs: BTreeMap::from([("style".to_string(), AttrValue::text("archery"))]),
        },
    )
    .with_standing_guard(StandingGuard::MaxArmorCategory {
        max_category: "medium".to_string(),
    })
    .with_ui_series_group("combat_style");

    let style_feat_2 = SlotNode::new(
        "features.combat_style.bonus_feat_2",
        2,
        SlotPayload::DecisionSlot(DecisionSlotSpec {
            rebind: RebindCadence::BuildPermanent,
            domain_query: DomainQuery::ExplicitSet {
                options: BTreeSet::from(["rapid_shot".to_string(), "point_blank_shot".to_string()]),
            },
            distinct_from: BTreeSet::new(),
            allow_unbound_noop: false,
            daily_choice_lock: false,
            concurrency_group: None,
        }),
    )
    .with_standing_guard(StandingGuard::LacksCondition {
        condition: "helpless".to_string(),
    })
    .with_ui_series_group("combat_style");

    for node in [
        magic_node,
        magic_child,
        companion,
        combat_style,
        style_feat_2,
    ] {
        must_ok(tree.insert_node(node), "insert base ranger node");
    }
    tree
}

#[test]
fn scaled_fist_container_alter_preserves_l12_ki_power_selection() {
    let base_monk = build_monk_tree();
    let ki_pool_path = SlotPath::new("features.ki_pool");
    let ki_power_12_path = SlotPath::new("features.ki_pool.ki_power_12");

    let original_l12 = must_some(
        base_monk.get(&ki_power_12_path).cloned(),
        "base monk must have L12 ki_power_12",
    );

    let scaled_fist = SlotPatch::new("scaled_fist")
        .with_alter(
            ki_pool_path.clone(),
            AlterDelta::container(AttrDelta::set("key_ability", AttrValue::text("CHA"))),
        )
        .with_alter(
            CHASSIS_CLASS_SKILLS,
            AlterDelta::chassis(ChassisAlter {
                add_class_skills: FacetMask::INTIMIDATE,
                ..ChassisAlter::default()
            }),
        );

    let patched = must_ok(
        apply_patch(&base_monk, &scaled_fist),
        "scaled fist patch should apply cleanly",
    );

    // Container attribute `key_ability` is mutated in place to CHA while sibling attr survives.
    let ki_node = must_some(patched.get(&ki_pool_path), "ki_pool must still exist");
    match &ki_node.payload {
        SlotPayload::Container { attrs } => {
            assert_eq!(attrs.get("key_ability"), Some(&AttrValue::text("CHA")));
            assert_eq!(
                attrs.get("pool_scale"),
                Some(&AttrValue::Rational(rat(1, 2)))
            );
        }
        other => panic!("expected Container payload, found {}", other.kind_name()),
    }

    // Child L12 KiPowerSelection is preserved byte-for-byte untouched.
    assert_eq!(patched.get(&ki_power_12_path), Some(&original_l12));
    assert_eq!(patched.children_of(&ki_pool_path).count(), 3);

    // Chassis class skills gained Intimidate cleanly.
    let chassis = must_ok(patched.extract_chassis(), "extract scaled fist chassis");
    assert!(chassis.class_skills.contains(FacetMask::INTIMIDATE));
    assert!(chassis.class_skills.contains(FacetMask::ACROBATICS));
}

#[test]
fn multi_archetype_composition_is_strictly_commutative_associative_and_hash_identical() {
    let base_monk = build_monk_tree();

    // P1: Scaled Fist alters ki_pool.key_ability = CHA + adds Intimidate class skill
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

    // P2: Drunken Master alters a disjoint attr on ki_pool + adds a child under ki_pool
    let p2 = SlotPatch::new("drunken_master")
        .with_alter(
            "features.ki_pool",
            AlterDelta::container(AttrDelta::set("drunken_ki", AttrValue::Bool(true))),
        )
        .with_add(SlotNode::new(
            "features.ki_pool.drunken_strength",
            5,
            SlotPayload::FeatureGrant(FeatureGrant::new("drunken_strength", "Drunken Strength")),
        ));

    // P3: Qinggong-style archetype replaces Slow Fall and alters L12 Ki Power's domain
    let p3 = SlotPatch::new("qinggong")
        .with_replace(SlotNode::new(
            "features.slow_fall",
            4,
            SlotPayload::FeatureGrant(FeatureGrant::new("barkskin_ki", "Barkskin (Ki)")),
        ))
        .with_alter(
            "features.ki_pool.ki_power_12",
            AlterDelta::decision_slot(DecisionSlotAlter {
                allow_unbound_noop: Some(true),
                ..DecisionSlotAlter::default()
            }),
        );

    // Strict pairwise commutativity: P1 ⊗ P2 == P2 ⊗ P1
    let p12 = must_ok(compose_patches(&p1, &p2), "p1 (x) p2");
    let p21 = must_ok(compose_patches(&p2, &p1), "p2 (x) p1");
    assert_eq!(p12, p21);
    assert_eq!(slot_patch_fingerprint(&p12), slot_patch_fingerprint(&p21));

    // Strict associativity: (P1 ⊗ P2) ⊗ P3 == P1 ⊗ (P2 ⊗ P3)
    let p23 = must_ok(compose_patches(&p2, &p3), "p2 (x) p3");
    let left_assoc = must_ok(compose_patches(&p12, &p3), "(p1 (x) p2) (x) p3");
    let right_assoc = must_ok(compose_patches(&p1, &p23), "p1 (x) (p2 (x) p3)");
    assert_eq!(left_assoc, right_assoc);

    // Identity laws: id ⊗ P == P ⊗ id == P, T ▷ id == T
    let id = SlotPatch::identity();
    assert_eq!(must_ok(compose_patches(&id, &p1), "id (x) p1"), p1);
    assert_eq!(must_ok(compose_patches(&p1, &id), "p1 (x) id"), p1);
    assert_eq!(must_ok(apply_patch(&base_monk, &id), "T |> id"), base_monk);

    // All 6 permutations of (P1, P2, P3) compose to the EXACT same patch, tree, and CanonicalHash!
    let permutations = [
        [p1.clone(), p2.clone(), p3.clone()],
        [p1.clone(), p3.clone(), p2.clone()],
        [p2.clone(), p1.clone(), p3.clone()],
        [p2.clone(), p3.clone(), p1.clone()],
        [p3.clone(), p1.clone(), p2.clone()],
        [p3.clone(), p2.clone(), p1.clone()],
    ];

    let ref_patch = left_assoc;
    let ref_tree = must_ok(apply_patch(&base_monk, &ref_patch), "T |> ref_patch");
    let ref_patch_fp = slot_patch_fingerprint(&ref_patch);
    let ref_tree_fp = slot_tree_fingerprint(&ref_tree);

    for perm in &permutations {
        let composed = must_ok(compose_all_patches(perm), "compose permutation");
        assert_eq!(composed, ref_patch);
        assert_eq!(slot_patch_fingerprint(&composed), ref_patch_fp);

        let via_composed = must_ok(apply_patches(&base_monk, perm), "apply_patches perm");
        assert_eq!(via_composed, ref_tree);
        assert_eq!(slot_tree_fingerprint(&via_composed), ref_tree_fp);

        // Action law: ((T ▷ Pa) ▷ Pb) ▷ Pc == T ▷ (Pa ⊗ Pb ⊗ Pc)
        let t1 = must_ok(apply_patch(&base_monk, &perm[0]), "seq step 1");
        let t2 = must_ok(apply_patch(&t1, &perm[1]), "seq step 2");
        let t3 = must_ok(apply_patch(&t2, &perm[2]), "seq step 3");
        assert_eq!(t3, ref_tree);
        assert_eq!(slot_tree_fingerprint(&t3), ref_tree_fp);
    }
}

#[test]
fn conflict_lattice_rejects_illegal_same_path_and_ancestor_collisions_deterministically() {
    let target = SlotPath::new("features.slow_fall");
    let rep_a = SlotNode::new(
        target.clone(),
        4,
        SlotPayload::FeatureGrant(FeatureGrant::new("feat_a", "Feat A")),
    );
    let rep_b = SlotNode::new(
        target.clone(),
        4,
        SlotPayload::FeatureGrant(FeatureGrant::new("feat_b", "Feat B")),
    );

    let p_rem_1 = SlotPatch::new("arch_1").with_remove(target.clone());
    let p_rem_2 = SlotPatch::new("arch_2").with_remove(target.clone());
    let p_rep_1 = SlotPatch::new("arch_1").with_replace(rep_a);
    let p_rep_2 = SlotPatch::new("arch_2").with_replace(rep_b);
    let p_alt_1 = SlotPatch::new("arch_1").with_alter(
        target.clone(),
        AlterDelta::feature_grant(FeatureGrantAlter {
            display_name: Some("Glide".to_string()),
            ..FeatureGrantAlter::default()
        }),
    );
    let p_alt_2 = SlotPatch::new("arch_2").with_alter(
        target.clone(),
        AlterDelta::feature_grant(FeatureGrantAlter {
            display_name: Some("Feather Step".to_string()),
            ..FeatureGrantAlter::default()
        }),
    );

    // Every destructive/same-path pair fails AND produces order-independent Err diagnostics.
    let conflicting_pairs = [
        (&p_rem_1, &p_rem_2, "Remove vs Remove"),
        (&p_rem_1, &p_rep_2, "Remove vs Replace"),
        (&p_rem_1, &p_alt_2, "Remove vs Alter"),
        (&p_rep_1, &p_rep_2, "Replace vs Replace"),
        (&p_rep_1, &p_alt_2, "Replace vs Alter"),
        (&p_alt_1, &p_alt_2, "Overlapping Alter vs Alter"),
    ];
    for (left, right, label) in conflicting_pairs {
        let e12 = must_err(compose_patches(left, right), label);
        let e21 = must_err(compose_patches(right, left), label);
        assert_eq!(e12, e21, "conflict diagnostic must commute for {label}");
        assert!(!e12.conflicts.is_empty());
    }

    // Duplicate Add on the same path conflicts.
    let add_path = SlotPath::new("features.extra_feature");
    let p_add_1 = SlotPatch::new("arch_1").with_add(SlotNode::new(
        add_path.clone(),
        2,
        SlotPayload::FeatureGrant(FeatureGrant::new("extra_1", "Extra 1")),
    ));
    let p_add_2 = SlotPatch::new("arch_2").with_add(SlotNode::new(
        add_path,
        2,
        SlotPayload::FeatureGrant(FeatureGrant::new("extra_2", "Extra 2")),
    ));
    let add_err_12 = must_err(compose_patches(&p_add_1, &p_add_2), "Add vs Add");
    let add_err_21 = must_err(compose_patches(&p_add_2, &p_add_1), "Add vs Add reversed");
    assert_eq!(add_err_12, add_err_21);
    assert_eq!(
        add_err_12.conflicts[0].reason,
        SlotConflictReason::SamePathConflict {
            left_kind: PatchKind::Add,
            right_kind: PatchKind::Add,
        }
    );

    // Ancestor Remove / Replace conflicts with Descendant Alter / Replace / Add!
    let p_rem_ki = SlotPatch::new("zen_archer").with_remove("features.ki_pool");
    let p_alt_l12 = SlotPatch::new("other_arch").with_alter(
        "features.ki_pool.ki_power_12",
        AlterDelta::decision_slot(DecisionSlotAlter {
            daily_choice_lock: Some(true),
            ..DecisionSlotAlter::default()
        }),
    );
    let anc_err_12 = must_err(
        compose_patches(&p_rem_ki, &p_alt_l12),
        "Remove ancestor vs Alter descendant",
    );
    let anc_err_21 = must_err(
        compose_patches(&p_alt_l12, &p_rem_ki),
        "Alter descendant vs Remove ancestor",
    );
    assert_eq!(anc_err_12, anc_err_21);
    assert!(matches!(
        anc_err_12.conflicts[0].reason,
        SlotConflictReason::AncestorDescendantConflict {
            ancestor_kind: PatchKind::Remove,
            descendant_kind: PatchKind::Alter,
            ..
        }
    ));

    // Overlapping Scaled Fist key_ability Alter vs another key_ability Alter fails cleanly.
    let p_cha = SlotPatch::new("scaled_fist").with_alter(
        "features.ki_pool",
        AlterDelta::container(AttrDelta::set("key_ability", AttrValue::text("CHA"))),
    );
    let p_int = SlotPatch::new("student_of_stone").with_alter(
        "features.ki_pool",
        AlterDelta::container(AttrDelta::set("key_ability", AttrValue::text("INT"))),
    );
    let attr_err = must_err(
        compose_patches(&p_cha, &p_int),
        "two archetypes mutating ki_pool.key_ability must conflict",
    );
    assert_eq!(
        attr_err.conflicts[0].reason,
        SlotConflictReason::AlterCollision {
            field: "attr.key_ability".to_string(),
        }
    );
}

#[test]
fn eldritch_scion_alters_magic_track_prepared_int_to_spontaneous_cha() {
    let base_magus = build_magus_tree();
    let magic_path = SlotPath::new("features.magic_track");

    let eldritch_scion = SlotPatch::new("eldritch_scion").with_alter(
        magic_path.clone(),
        AlterDelta::magic_track(MagicTrackAlter {
            prep_model: Some(PrepModel::SpontaneousKnown),
            casting_ability: Some("CHA".to_string()),
            ..MagicTrackAlter::default()
        }),
    );

    // Second archetype adding heavy armored casting tag to the SAME MagicTrack commutes!
    let armored_battlemage = SlotPatch::new("armored_battlemage").with_alter(
        magic_path.clone(),
        AlterDelta::magic_track(MagicTrackAlter {
            add_armored_casting_tags: BTreeSet::from(["heavy_armor".to_string()]),
            ..MagicTrackAlter::default()
        }),
    );

    let p12 = must_ok(
        compose_patches(&eldritch_scion, &armored_battlemage),
        "eldritch_scion (x) armored_battlemage",
    );
    let p21 = must_ok(
        compose_patches(&armored_battlemage, &eldritch_scion),
        "armored_battlemage (x) eldritch_scion",
    );
    assert_eq!(p12, p21);

    let patched = must_ok(apply_patch(&base_magus, &p12), "apply composed magus patch");
    let tracks = patched.magic_tracks();
    assert_eq!(tracks.len(), 1);
    let (_, spec) = tracks[0];
    assert_eq!(spec.prep_model, PrepModel::SpontaneousKnown);
    assert_eq!(spec.casting_ability, "CHA");
    assert_eq!(spec.spell_list_id, "magus");
    assert_eq!(spec.max_spell_level, 6);
    assert_eq!(
        spec.table_level_track,
        ScalingTrackId::magic_table_level("magus")
    );
    assert_eq!(
        spec.caster_level_track,
        ScalingTrackId::magic_caster_level("magus")
    );
    assert!(spec.armored_casting_tags.contains("light_armor"));
    assert!(spec.armored_casting_tags.contains("heavy_armor"));

    // Child node `features.magic_track.spell_recall` survives in-place Alter untouched.
    assert!(patched
        .get(&SlotPath::new("features.magic_track.spell_recall"))
        .is_some());
}

#[test]
fn eldritch_scoundrel_adds_magic_track_and_skirmisher_removes_magic_track() {
    // Eldritch Scoundrel (Rogue archetype): Adds MagicTrack + alters chassis skill_points 8 -> 4.
    let base_rogue = build_rogue_tree();
    assert!(base_rogue.magic_tracks().is_empty());

    let es_magic = MagicTrackSpec::new(
        "eldritch_scoundrel",
        MagicPowerSource::Arcane,
        PrepModel::SlotPrepared,
        "INT",
        "wizard",
        6,
    );
    let eldritch_scoundrel = SlotPatch::new("eldritch_scoundrel")
        .with_add(
            SlotNode::new(
                "features.magic_track",
                1,
                SlotPayload::MagicTrack(es_magic.clone()),
            )
            .with_ui_series_group("casting"),
        )
        .with_alter(
            CHASSIS_SKILL_POINTS,
            AlterDelta::chassis(ChassisAlter {
                skill_points: Some(4),
                ..ChassisAlter::default()
            }),
        )
        .with_alter(
            "features.sneak_attack",
            AlterDelta::scaling_track(ScalingTrackAlter {
                rate: Some(rat(1, 4)),
                ..ScalingTrackAlter::default()
            }),
        );

    let es_rogue = must_ok(
        apply_patch(&base_rogue, &eldritch_scoundrel),
        "apply eldritch scoundrel",
    );
    assert_eq!(es_rogue.magic_tracks().len(), 1);
    assert_eq!(es_rogue.magic_tracks()[0].1, &es_magic);
    assert_eq!(
        must_ok(es_rogue.extract_chassis(), "extract es chassis").skill_points,
        4
    );

    // Skirmisher (Ranger archetype): Removes MagicTrack (and its child subtree) + Adds Hunter's Tricks.
    let base_ranger = build_ranger_tree();
    assert_eq!(base_ranger.magic_tracks().len(), 1);
    assert!(base_ranger
        .get(&SlotPath::new("features.magic_track.orisons_none"))
        .is_some());

    let skirmisher = SlotPatch::new("skirmisher")
        .with_remove("features.magic_track")
        .with_add(SlotNode::new(
            "features.hunter_tricks",
            5,
            SlotPayload::DecisionSlot(DecisionSlotSpec {
                rebind: RebindCadence::BuildPermanent,
                domain_query: DomainQuery::FeaturePool {
                    pool_id: "hunter_tricks".to_string(),
                    min_level: None,
                },
                distinct_from: BTreeSet::new(),
                allow_unbound_noop: false,
                daily_choice_lock: false,
                concurrency_group: None,
            }),
        ));

    let skirmisher_ranger = must_ok(
        apply_patch(&base_ranger, &skirmisher),
        "apply skirmisher patch",
    );
    assert!(skirmisher_ranger.magic_tracks().is_empty());
    assert!(skirmisher_ranger
        .get(&SlotPath::new("features.magic_track.orisons_none"))
        .is_none());
    assert!(skirmisher_ranger
        .get(&SlotPath::new("features.hunter_tricks"))
        .is_some());

    // Another archetype trying to Alter Ranger's magic_track cannot stack with Skirmisher.
    let casting_alter = SlotPatch::new("fey_warden").with_alter(
        "features.magic_track",
        AlterDelta::magic_track(MagicTrackAlter {
            casting_ability: Some("CHA".to_string()),
            ..MagicTrackAlter::default()
        }),
    );
    let conflict = must_err(
        compose_patches(&skirmisher, &casting_alter),
        "skirmisher + magic alter must conflict",
    );
    assert_eq!(
        conflict.conflicts[0].reason,
        SlotConflictReason::SamePathConflict {
            left_kind: PatchKind::Remove,
            right_kind: PatchKind::Alter,
        }
    );
}

#[test]
fn evangelist_aligned_class_advances_features_without_altering_chassis() {
    let monk_tree = build_monk_tree();
    let evangelist_chassis = ChassisSpec::new(
        ContainerKind::PrestigeClass,
        8,
        BabGrade::Medium,
        SaveGrades::new(SaveGrade::Poor, SaveGrade::Good, SaveGrade::Poor),
        6,
        FacetMask::DIPLOMACY | FacetMask::PERCEPTION | FacetMask::KNOWLEDGE_RELIGION,
    );
    let mut evangelist_tree = SlotTree::new("evangelist", evangelist_chassis.clone());
    must_ok(
        evangelist_tree.insert_node(SlotNode::new(
            "features.aligned_class",
            2,
            SlotPayload::DecisionSlot(DecisionSlotSpec {
                rebind: RebindCadence::BuildPermanent,
                domain_query: DomainQuery::ActiveClasses {
                    exclude_class_ids: BTreeSet::from(["evangelist".to_string()]),
                },
                distinct_from: BTreeSet::new(),
                allow_unbound_noop: false,
                daily_choice_lock: false,
                concurrency_group: None,
            }),
        )),
        "insert evangelist aligned_class",
    );

    // Monk 5 / Evangelist 4 (Aligned Class = Monk: L2, L3, L4 grant +3 feature levels).
    let aligned = AlignedClassAdvance::from_prestige_levels("evangelist", "monk", 4, 1);
    assert_eq!(aligned.feature_levels, 3);

    let monk_proj = must_ok(
        monk_tree.project_with_aligned(5, std::slice::from_ref(&aligned)),
        "project monk with evangelist aligned class",
    );
    let evang_proj = must_ok(
        evangelist_tree.project_with_aligned(4, std::slice::from_ref(&aligned)),
        "project evangelist",
    );

    // Monk chassis stays strictly at 5 actual frames & Monk chassis spec (never altered by Evangelist).
    assert_eq!(monk_proj.level_split.chassis_levels, 5);
    assert_eq!(monk_proj.level_split.effective_feature_level, 8);
    assert_eq!(
        monk_proj.chassis,
        must_ok(monk_tree.extract_chassis(), "monk chassis")
    );

    // Evangelist uses its own PrestigeClass chassis for its 4 frames.
    assert_eq!(evang_proj.level_split.chassis_levels, 4);
    assert_eq!(evang_proj.level_split.effective_feature_level, 4);
    assert_eq!(evang_proj.chassis, evangelist_chassis);

    // Monk L8 Ki Power unlocks via effective_feature_level == 8, while L12 stays locked!
    assert!(monk_proj
        .active_features
        .contains_key(&SlotPath::new("features.ki_pool.ki_power_8")));
    assert!(!monk_proj
        .active_features
        .contains_key(&SlotPath::new("features.ki_pool.ki_power_12")));

    // Monk scaling track (`track.monk.unarmed`) advances to 8 (not 5!).
    assert_eq!(
        monk_proj.effective_scaling_level(&ScalingTrackId::new("track.monk.unarmed")),
        Rational::from_integer(8)
    );

    // Also verify Ranger 4 / Evangelist 4 advances Animal Companion (`rate=1, startup=-3`) to 4!
    let ranger_tree = build_ranger_tree();
    let ranger_aligned = AlignedClassAdvance::from_prestige_levels("evangelist", "ranger", 4, 1);
    let ranger_proj = must_ok(
        ranger_tree.project_with_aligned(4, &[ranger_aligned]),
        "project ranger + evangelist",
    );
    assert_eq!(ranger_proj.level_split.chassis_levels, 4);
    assert_eq!(ranger_proj.level_split.effective_feature_level, 7);
    assert_eq!(
        ranger_proj.effective_scaling_level(&ScalingTrackId::new("track.animal_companion")),
        Rational::from_integer(4)
    );

    // Projected fingerprint distinguishes unaligned Monk 5 from Evangelist-aligned Monk 5+3.
    let monk_unaligned = must_ok(monk_tree.project_with_aligned(5, &[]), "project monk 5");
    assert_ne!(
        projected_class_tree_fingerprint(&monk_unaligned),
        projected_class_tree_fingerprint(&monk_proj)
    );
}

#[test]
fn transitive_standing_guards_rebind_cadence_and_ui_series_groups_work_cleanly() {
    let ranger = build_ranger_tree();
    let child_path = SlotPath::new("features.combat_style.bonus_feat_2");

    // Child bonus feat transitively inherits parent combat_style's MaxArmorCategory("medium") guard!
    let guards = ranger.effective_standing_guards(&child_path);
    assert!(guards.contains(&StandingGuard::MaxArmorCategory {
        max_category: "medium".to_string(),
    }));
    assert!(guards.contains(&StandingGuard::LacksCondition {
        condition: "helpless".to_string(),
    }));

    // Sheet continuity grouping via `ui_series_group`.
    assert_eq!(ranger.nodes_in_ui_series("combat_style").len(), 2);

    // 3-tier RebindCadence DecisionSlots + ArcanistHybrid + SpontaneousConversionRule + serde round-trip.
    let mut brawler = SlotTree::new(
        "brawler",
        ChassisSpec::new(
            ContainerKind::BaseClass,
            10,
            BabGrade::Full,
            SaveGrades::new(SaveGrade::Good, SaveGrade::Good, SaveGrade::Poor),
            4,
            FacetMask::ACROBATICS | FacetMask::PERCEPTION,
        ),
    );
    must_ok(
        brawler.insert_node(SlotNode::new(
            "features.martial_flexibility",
            1,
            SlotPayload::DecisionSlot(DecisionSlotSpec {
                rebind: RebindCadence::EncounterTimed,
                domain_query: DomainQuery::EntityTagQuery {
                    category: "feat".to_string(),
                    required_tags: BTreeSet::from(["combat".to_string()]),
                    excluded_tags: BTreeSet::new(),
                },
                distinct_from: BTreeSet::new(),
                allow_unbound_noop: true,
                daily_choice_lock: false,
                concurrency_group: Some("martial_flexibility".to_string()),
            }),
        )),
        "insert martial_flexibility",
    );
    must_ok(
        brawler.insert_node(SlotNode::new(
            "features.wandering_spirit_slot",
            4,
            SlotPayload::DecisionSlot(DecisionSlotSpec {
                rebind: RebindCadence::DailyRest,
                domain_query: DomainQuery::FeaturePool {
                    pool_id: "shaman_spirits".to_string(),
                    min_level: None,
                },
                distinct_from: BTreeSet::from([SlotPath::new("features.primary_spirit")]),
                allow_unbound_noop: false,
                daily_choice_lock: true,
                concurrency_group: None,
            }),
        )),
        "insert wandering_spirit_slot",
    );

    let mut cleric_magic = MagicTrackSpec::new(
        "cleric",
        MagicPowerSource::Divine,
        PrepModel::SlotPrepared,
        "WIS",
        "cleric",
        9,
    );
    cleric_magic
        .spontaneous_conversions
        .insert(SpontaneousConversionRule {
            id: "spontaneous_cure".to_string(),
            target_family: "cure_wounds".to_string(),
            allowed_pool: SlotPoolKind::Standard,
        });
    must_ok(
        brawler.insert_node(SlotNode::new(
            "features.magic_hybrid",
            1,
            SlotPayload::MagicTrack(cleric_magic),
        )),
        "insert magic track with spontaneous conversion",
    );

    let composite_guard = StandingGuard::All(vec![
        StandingGuard::NoShield,
        StandingGuard::Not(Box::new(StandingGuard::LacksCondition {
            condition: "fatigued".to_string(),
        })),
    ]);
    let composite_query = DomainQuery::Union(vec![
        DomainQuery::ActiveMagicTracks {
            power_filter: Some(MagicPowerSource::Arcane),
            min_spell_level: Some(2),
        },
        DomainQuery::FeaturePool {
            pool_id: "bonus_feats".to_string(),
            min_level: None,
        },
    ]);
    must_ok(
        brawler.insert_node(
            SlotNode::new(
                "features.composite_slot",
                5,
                SlotPayload::DecisionSlot(DecisionSlotSpec {
                    rebind: RebindCadence::BuildPermanent,
                    domain_query: composite_query,
                    distinct_from: BTreeSet::new(),
                    allow_unbound_noop: false,
                    daily_choice_lock: false,
                    concurrency_group: None,
                }),
            )
            .with_standing_guard(composite_guard),
        ),
        "insert composite slot",
    );

    let encoded = must_ok(serde_json::to_string(&brawler), "serialize SlotTree");
    let decoded: SlotTree = must_ok(serde_json::from_str(&encoded), "deserialize SlotTree");
    assert_eq!(decoded, brawler);
    assert_eq!(
        slot_tree_fingerprint(&decoded),
        slot_tree_fingerprint(&brawler)
    );
}

#[test]
fn apply_patch_validates_missing_target_already_exists_missing_parent_and_payload_mismatch() {
    let base_monk = build_monk_tree();

    // Missing target on Remove
    let missing_rem = SlotPatch::new("bad").with_remove("features.nonexistent");
    let err = must_err(apply_patch(&base_monk, &missing_rem), "missing target");
    assert_eq!(err.conflicts[0].reason, SlotConflictReason::MissingTarget);

    // AlreadyExists on Add
    let dup_add = SlotPatch::new("bad").with_add(SlotNode::new(
        "features.slow_fall",
        4,
        SlotPayload::FeatureGrant(FeatureGrant::new("dup", "Dup")),
    ));
    let err = must_err(apply_patch(&base_monk, &dup_add), "already exists");
    assert_eq!(err.conflicts[0].reason, SlotConflictReason::AlreadyExists);

    // MissingParent on nested Add without parent container
    let orphan_add = SlotPatch::new("bad").with_add(SlotNode::new(
        "features.missing_container.child",
        2,
        SlotPayload::FeatureGrant(FeatureGrant::new("orphan", "Orphan")),
    ));
    let err = must_err(apply_patch(&base_monk, &orphan_add), "missing parent");
    assert_eq!(
        err.conflicts[0].reason,
        SlotConflictReason::MissingParent {
            parent: SlotPath::new("features.missing_container"),
        }
    );

    // Single patch adding BOTH a new container AND its child succeeds (parents before children).
    let full_sub = SlotPatch::new("new_sub")
        .with_add(SlotNode::new(
            "features.arcane_pool",
            1,
            SlotPayload::Container {
                attrs: BTreeMap::from([("key_ability".to_string(), AttrValue::text("INT"))]),
            },
        ))
        .with_add(SlotNode::new(
            "features.arcane_pool.arcana_3",
            3,
            SlotPayload::FeatureGrant(FeatureGrant::new("arcana_3", "Magus Arcana")),
        ));
    let with_sub = must_ok(
        apply_patch(&base_monk, &full_sub),
        "single patch adding container + child",
    );
    assert!(with_sub
        .get(&SlotPath::new("features.arcane_pool.arcana_3"))
        .is_some());

    // PayloadKindMismatch when applying MagicTrackAlter to a Container node
    let bad_alter = SlotPatch::new("bad").with_alter(
        "features.ki_pool",
        AlterDelta::magic_track(MagicTrackAlter {
            casting_ability: Some("CHA".to_string()),
            ..MagicTrackAlter::default()
        }),
    );
    let err = must_err(apply_patch(&base_monk, &bad_alter), "payload mismatch");
    assert!(matches!(
        err.conflicts[0].reason,
        SlotConflictReason::PayloadKindMismatch { .. }
    ));

    // Invalid root partition path rejected
    let bad_path = SlotPatch::new("bad").with_remove("other.something");
    let err = must_err(apply_patch(&base_monk, &bad_path), "invalid root partition");
    assert!(matches!(
        err.conflicts[0].reason,
        SlotConflictReason::InvalidPath { .. }
    ));
}
