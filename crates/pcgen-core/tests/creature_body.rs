//! Integration tests for unified `CreatureBody`, non-commutative `TemplateTransform`,
//! Racial `SlotTree` (`traits.*` partition), `RuleLens` projection, and exhaustive
//! `CanonicalHash` fingerprinting.

use pcgen_core::coords::SlotPath;
use pcgen_core::creature_body::{
    build_race_slot_tree, compose_racial_patches, compose_racial_patches_strict,
    partition_ordered_templates, resolve_creature_body, resolve_race_art_patches, AbilityRule,
    AlternateRacialTrait, HitDieTransform, MovementTransform, RaceBranchAxis, RacialTraitSlot,
    SizeTransform, TemplateCostModel,
};
use pcgen_core::fingerprint::{
    compiled_pack_kernel_fingerprint, creature_body_fingerprint, race_ancestry_fingerprint,
    template_transform_fingerprint,
};
use pcgen_core::rule_lens::RuleLens;
use pcgen_core::slot_algebra::{validate_slot_path, SlotPartition, SlotPayload};
use pcgen_core::{CompiledRulePack, RaceDefinition, TemplateDefinition, TemplateKind};
use std::collections::BTreeMap;

fn sample_elf_with_arts() -> RaceDefinition {
    let mut race = RaceDefinition::new("Elf", "Elf");
    race.type_tags = vec!["Humanoid".into()];
    race.traits.subtypes = vec!["Elf".into()];
    race.counts_as = vec!["Elf".into()];
    race.racial_traits = vec![
        RacialTraitSlot {
            slot: SlotPath::new("traits.elven_immunities"),
            name: "Elven Immunities".into(),
            summary: "Immune to magic sleep; +2 vs enchantment.".into(),
            ui_series_group: None,
        },
        RacialTraitSlot {
            slot: SlotPath::new("traits.elven_magic"),
            name: "Elven Magic".into(),
            summary: "+2 to overcome SR; +2 Spellcraft to identify magic items.".into(),
            ui_series_group: None,
        },
        RacialTraitSlot {
            slot: SlotPath::new("traits.keen_senses"),
            name: "Keen Senses".into(),
            summary: "+2 racial bonus on Perception checks.".into(),
            ui_series_group: None,
        },
        RacialTraitSlot {
            slot: SlotPath::new("traits.weapon_familiarity"),
            name: "Weapon Familiarity".into(),
            summary: "Proficient with longbows, longswords, rapiers, shortbows.".into(),
            ui_series_group: None,
        },
    ];
    race.alternate_racial_traits = vec![
        AlternateRacialTrait {
            id: "arcane_focus".into(),
            name: "Arcane Focus".into(),
            replaces: vec![SlotPath::new("traits.weapon_familiarity")],
            target_slot: None,
            summary: "+2 racial bonus on concentration checks to cast defensively.".into(),
        },
        AlternateRacialTrait {
            id: "fleet_footed".into(),
            name: "Fleet-Footed".into(),
            replaces: vec![
                SlotPath::new("traits.keen_senses"),
                SlotPath::new("traits.weapon_familiarity"),
            ],
            target_slot: Some(SlotPath::new("traits.fleet_footed")),
            summary: "Run as a bonus feat and +2 racial bonus on initiative checks.".into(),
        },
        AlternateRacialTrait {
            id: "envoy".into(),
            name: "Envoy".into(),
            replaces: vec![SlotPath::new("traits.elven_magic")],
            target_slot: None,
            summary: "1/day comprehend languages, detect magic, detect poison, read magic.".into(),
        },
    ];
    race
}

fn sample_human_with_arts() -> RaceDefinition {
    let mut race = RaceDefinition::new("Human", "Human");
    race.type_tags = vec!["Humanoid".into()];
    race.traits.subtypes = vec!["Human".into()];
    race.counts_as = vec!["Human".into()];
    race.ability_rules.insert(
        "ANY".into(),
        AbilityRule::FlexibleBonus { count: 1, bonus: 2 },
    );
    race.racial_traits = vec![
        RacialTraitSlot {
            slot: SlotPath::new("traits.bonus_feat"),
            name: "Bonus Feat".into(),
            summary: "One extra feat at 1st level.".into(),
            ui_series_group: None,
        },
        RacialTraitSlot {
            slot: SlotPath::new("traits.skilled"),
            name: "Skilled".into(),
            summary: "+1 skill rank per level.".into(),
            ui_series_group: None,
        },
    ];
    race.alternate_racial_traits = vec![
        AlternateRacialTrait {
            id: "focused_study".into(),
            name: "Focused Study".into(),
            replaces: vec![SlotPath::new("traits.bonus_feat")],
            target_slot: None,
            summary: "Skill Focus at 1st, 8th, and 16th level.".into(),
        },
        AlternateRacialTrait {
            id: "heart_of_the_fields".into(),
            name: "Heart of the Fields".into(),
            replaces: vec![SlotPath::new("traits.skilled")],
            target_slot: None,
            summary: "Half level to one Craft or Profession; ignore fatigue/exhaustion 1/day."
                .into(),
        },
        AlternateRacialTrait {
            id: "dual_talent".into(),
            name: "Dual Talent".into(),
            replaces: vec![
                SlotPath::new("traits.bonus_feat"),
                SlotPath::new("traits.skilled"),
            ],
            target_slot: Some(SlotPath::new("traits.dual_talent")),
            summary: "+2 to two different ability scores.".into(),
        },
    ];
    race
}

fn template_half_dragon() -> TemplateDefinition {
    let mut t = TemplateDefinition::new("Half-Dragon (Red)", "Half-Dragon (Red)");
    t.kind = TemplateKind::Inherited;
    t.level_adjustment = Some(3);
    t.cr_adjustment = Some(2);
    t.type_rewrite = Some("Dragon".into());
    t.requires_living = true;
    t.ability_rules.insert("STR".into(), AbilityRule::Delta(8));
    t.ability_rules.insert("CON".into(), AbilityRule::Delta(2));
    t.ability_rules.insert("INT".into(), AbilityRule::Delta(2));
    t.ability_rules.insert("CHA".into(), AbilityRule::Delta(2));
    t.hit_die_transform = HitDieTransform::StepRacialOnly(1);
    t.traits.vision = vec!["Darkvision 60 ft.".into(), "Low-Light Vision".into()];
    t
}

fn template_half_celestial() -> TemplateDefinition {
    let mut t = TemplateDefinition::new("Half-Celestial", "Half-Celestial");
    t.kind = TemplateKind::Inherited;
    t.level_adjustment = Some(4);
    t.cr_adjustment = Some(2);
    t.type_rewrite = Some("Outsider".into());
    t.requires_living = true;
    t.ability_rules.insert("STR".into(), AbilityRule::Delta(4));
    t.ability_rules.insert("INT".into(), AbilityRule::Delta(2));
    t.stat_minimums.insert("INT".into(), 4);
    t.movement_transforms
        .push(MovementTransform::ScaleFromLand {
            mode: "fly".into(),
            numerator: 2,
            denominator: 1,
            maneuverability: Some("Good".into()),
        });
    t.traits.vision = vec!["Darkvision 60 ft.".into()];
    t
}

fn template_lich() -> TemplateDefinition {
    let mut t = TemplateDefinition::new("Lich", "Lich");
    t.kind = TemplateKind::Acquired;
    t.level_adjustment = Some(4);
    t.cr_adjustment = Some(2);
    t.type_rewrite = Some("Undead".into());
    t.requires_living = true;
    t.allowed_base_types = vec!["Humanoid".into()];
    t.ability_rules.insert("INT".into(), AbilityRule::Delta(2));
    t.ability_rules.insert("WIS".into(), AbilityRule::Delta(2));
    t.ability_rules.insert("CHA".into(), AbilityRule::Delta(2));
    t.ability_rules
        .insert("CON".into(), AbilityRule::Nonability);
    t.hit_die_transform = HitDieTransform::OverrideAll(12);
    t.traits.vision = vec!["Darkvision 60 ft.".into()];
    t
}

fn template_vampire() -> TemplateDefinition {
    let mut t = TemplateDefinition::new("Vampire", "Vampire");
    t.kind = TemplateKind::Acquired;
    t.level_adjustment = Some(8);
    t.cr_adjustment = Some(2);
    t.type_rewrite = Some("Undead".into());
    t.requires_living = true;
    t.allowed_base_types = vec!["Humanoid".into(), "Monstrous Humanoid".into()];
    t.ability_rules.insert("STR".into(), AbilityRule::Delta(6));
    t.ability_rules.insert("CHA".into(), AbilityRule::Delta(4));
    t.ability_rules
        .insert("CON".into(), AbilityRule::Nonability);
    t.hit_die_transform = HitDieTransform::OverrideAll(12);
    t
}

#[test]
fn trait_slot_partition_validates_and_composes_commutatively_with_exact_conflict_errors() {
    let valid_path = SlotPath::new("traits.keen_senses");
    assert_eq!(validate_slot_path(&valid_path), Ok(SlotPartition::Traits));

    let elf = sample_elf_with_arts();
    let tree = build_race_slot_tree(&elf);
    assert_eq!(tree.trait_nodes().count(), 4);

    // Commutative non-overlapping composition: Arcane Focus ⊗ Envoy == Envoy ⊗ Arcane Focus.
    let Ok(ab) = resolve_race_art_patches(&elf, &["arcane_focus".into(), "envoy".into()]) else {
        panic!("expected valid ART resolution for arcane_focus + envoy");
    };
    let Ok(ba) = resolve_race_art_patches(&elf, &["envoy".into(), "arcane_focus".into()]) else {
        panic!("expected valid ART resolution for envoy + arcane_focus");
    };
    let Ok(tree_ab) = compose_racial_patches_strict(&tree, &ab) else {
        panic!("expected non-overlapping ART patches to compose");
    };
    let Ok(tree_ba) = compose_racial_patches_strict(&tree, &ba) else {
        panic!("expected reversed non-overlapping ART patches to compose");
    };
    assert_eq!(tree_ab, tree_ba);
    let Some(node) = tree_ab
        .nodes
        .get(&SlotPath::new("traits.weapon_familiarity"))
    else {
        panic!("expected replaced weapon_familiarity trait node");
    };
    assert!(matches!(
        &node.payload,
        SlotPayload::FeatureGrant(grant) if grant.feature_id == "arcane_focus"
    ));

    // Overlapping composition: Arcane Focus ⊗ Fleet-Footed collides on traits.weapon_familiarity
    // regardless of order.
    let Ok(col_ab) =
        resolve_race_art_patches(&elf, &["arcane_focus".into(), "fleet_footed".into()])
    else {
        panic!("expected valid ART patch lowering");
    };
    let Ok(col_ba) =
        resolve_race_art_patches(&elf, &["fleet_footed".into(), "arcane_focus".into()])
    else {
        panic!("expected valid ART patch lowering");
    };
    let err_ab = match compose_racial_patches_strict(&tree, &col_ab) {
        Err(err) => err,
        Ok(_) => panic!("expected SlotConflictError on traits.weapon_familiarity"),
    };
    let err_ba = match compose_racial_patches_strict(&tree, &col_ba) {
        Err(err) => err,
        Ok(_) => panic!("expected SlotConflictError regardless of patch order"),
    };
    assert_eq!(err_ab, err_ba);
    assert!(err_ab
        .conflicts
        .iter()
        .any(|c| c.path.as_str() == "traits.weapon_familiarity"));
    assert!(compose_racial_patches(&tree, &col_ab).is_err());

    // Human ARTs: Focused Study ⊗ Heart of the Fields succeeds, Dual Talent ⊗ Focused Study collides.
    let human = sample_human_with_arts();
    let human_tree = build_race_slot_tree(&human);
    let Ok(ok_human) = resolve_race_art_patches(
        &human,
        &["focused_study".into(), "heart_of_the_fields".into()],
    ) else {
        panic!("expected valid human ARTs");
    };
    assert!(compose_racial_patches_strict(&human_tree, &ok_human).is_ok());

    let Ok(bad_human) =
        resolve_race_art_patches(&human, &["dual_talent".into(), "focused_study".into()])
    else {
        panic!("expected valid human ART patch lowering");
    };
    let Err(human_err) = compose_racial_patches_strict(&human_tree, &bad_human) else {
        panic!("expected Dual Talent + Focused Study collision on traits.bonus_feat");
    };
    assert!(human_err
        .conflicts
        .iter()
        .any(|c| c.path.as_str() == "traits.bonus_feat"));
}

#[test]
fn non_commutative_template_ordering_preserves_augmented_subtypes_and_final_type() {
    let human = sample_human_with_arts();
    let half_celestial = template_half_celestial();
    let half_dragon = template_half_dragon();
    let lens = RuleLens::dnd35();

    let Ok(hc_then_hd) =
        resolve_creature_body(&human, &[&half_celestial, &half_dragon], &[], &[], &lens)
    else {
        panic!("expected Half-Celestial -> Half-Dragon to resolve");
    };
    let Ok(hd_then_hc) =
        resolve_creature_body(&human, &[&half_dragon, &half_celestial], &[], &[], &lens)
    else {
        panic!("expected Half-Dragon -> Half-Celestial to resolve");
    };

    assert_eq!(hc_then_hd.creature_type, "Dragon");
    assert_eq!(
        hc_then_hd.augmented_subtypes,
        vec![
            "Augmented Humanoid".to_string(),
            "Augmented Outsider".to_string()
        ]
    );
    assert!(hc_then_hd
        .subtypes
        .iter()
        .any(|s| s == "Augmented Outsider"));

    assert_eq!(hd_then_hc.creature_type, "Outsider");
    assert_eq!(
        hd_then_hc.augmented_subtypes,
        vec![
            "Augmented Humanoid".to_string(),
            "Augmented Dragon".to_string()
        ]
    );
    assert!(hd_then_hc.subtypes.iter().any(|s| s == "Augmented Dragon"));

    assert_ne!(
        creature_body_fingerprint(&hc_then_hd),
        creature_body_fingerprint(&hd_then_hc)
    );
    // Half-Celestial INT floor (4) and Delta (+2) both tracked cleanly.
    assert_eq!(hc_then_hd.ability_deltas.get("INT"), Some(&4));
    assert_eq!(hc_then_hd.ability_floors.get("INT"), Some(&4));
    // Half-Celestial fly = 2x land (60 ft, Good).
    assert_eq!(hc_then_hd.movement.get("fly"), Some(&60));
    assert_eq!(
        hc_then_hd
            .movement_maneuverability
            .get("fly")
            .map(String::as_str),
        Some("Good")
    );
}

#[test]
fn inherited_after_acquired_and_ineligible_intermediate_type_are_rejected() {
    let human = sample_human_with_arts();
    let half_dragon = template_half_dragon();
    let lich = template_lich();
    let vampire = template_vampire();
    let lens = RuleLens::dnd35();

    // Inherited placed after Acquired in declaration order fails cleanly.
    let err = partition_ordered_templates(&[(&lich, None), (&half_dragon, None)]);
    assert!(err.is_err());

    // Inherited template scheduled as Acquired at a level fails cleanly.
    let err_lvl = partition_ordered_templates(&[(&half_dragon, Some(5))]);
    assert!(err_lvl.is_err());

    // Acquired Lich (requires Humanoid) rejected after Inherited Half-Dragon (changes type to Dragon).
    let hd_then_lich = resolve_creature_body(&human, &[&half_dragon], &[(&lich, 11)], &[], &lens);
    assert!(hd_then_lich.is_err());

    // Acquired Vampire (requires living creature) rejected after Acquired Lich (Undead, CON=—).
    let lich_then_vampire =
        resolve_creature_body(&human, &[], &[(&lich, 11), (&vampire, 12)], &[], &lens);
    assert!(lich_then_vampire.is_err());

    // Valid Acquired Lich on living Human succeeds.
    let Ok(human_lich) = resolve_creature_body(&human, &[], &[(&lich, 11)], &[], &lens) else {
        panic!("expected Human + Acquired Lich at level 11 to succeed");
    };
    assert_eq!(human_lich.creature_type, "Undead");
    assert_eq!(
        human_lich.augmented_subtypes,
        vec!["Augmented Humanoid".to_string()]
    );
    assert!(human_lich.nonabilities.contains("CON"));
}

#[test]
fn living_construct_retains_con_and_living_status_while_standard_construct_is_nonliving() {
    let mut warforged = RaceDefinition::new("Warforged", "Warforged");
    warforged.traits.race_type = Some("Construct".into());
    warforged.traits.subtypes = vec!["Living Construct".into()];
    warforged.ability_adjustments.insert("CON".into(), 2);

    let mut standard_construct = RaceDefinition::new("Shield Guardian", "Shield Guardian");
    standard_construct.traits.race_type = Some("Construct".into());
    standard_construct.traits.subtypes = vec!["Mindless".into()];

    let lens = RuleLens::dnd35();
    let half_dragon = template_half_dragon();

    let Ok(wf_body) = resolve_creature_body(&warforged, &[], &[], &[], &lens) else {
        panic!("expected Warforged body to resolve");
    };
    assert_eq!(wf_body.creature_type, "Construct");
    assert!(!wf_body.nonabilities.contains("CON"));
    assert_eq!(wf_body.ability_deltas.get("CON"), Some(&2));
    assert_eq!(wf_body.effective_hp_ability(), Some("CON"));
    assert_eq!(wf_body.effective_fort_ability(), Some("CON"));
    assert!(resolve_creature_body(&warforged, &[&half_dragon], &[], &[], &lens).is_ok());

    let Ok(sg_body) = resolve_creature_body(&standard_construct, &[], &[], &[], &lens) else {
        panic!("expected standard Construct body to resolve");
    };
    assert_eq!(sg_body.creature_type, "Construct");
    assert!(sg_body.nonabilities.contains("CON"));
    assert_eq!(sg_body.effective_hp_ability(), None);
    assert_eq!(sg_body.effective_fort_ability(), None);
    assert!(resolve_creature_body(&standard_construct, &[&half_dragon], &[], &[], &lens).is_err());
}

#[test]
fn rule_lens_projects_undead_hp_fort_and_template_cost_model() {
    let human = sample_human_with_arts();
    let lich = template_lich();

    let Ok(dnd35_lich) =
        resolve_creature_body(&human, &[], &[(&lich, 11)], &[], &RuleLens::dnd35())
    else {
        panic!("expected 3.5e Lich body");
    };
    assert_eq!(dnd35_lich.effective_hp_ability(), None);
    assert_eq!(dnd35_lich.effective_fort_ability(), None);
    assert_eq!(
        dnd35_lich.concentration_ability_override.as_deref(),
        Some("CHA")
    );
    assert_eq!(dnd35_lich.cost_model, TemplateCostModel::LevelAdjustment);
    assert_eq!(dnd35_lich.level_adjustment, Some(4));
    assert_eq!(dnd35_lich.cr_adjustment, None);

    let Ok(pf1_lich) =
        resolve_creature_body(&human, &[], &[(&lich, 11)], &[], &RuleLens::pf1_core())
    else {
        panic!("expected PF1e Lich body");
    };
    assert_eq!(pf1_lich.effective_hp_ability(), Some("CHA"));
    assert_eq!(pf1_lich.effective_fort_ability(), Some("CHA"));
    assert_eq!(pf1_lich.cost_model, TemplateCostModel::CrAdjustment);
    assert_eq!(pf1_lich.level_adjustment, None);
    assert_eq!(pf1_lich.cr_adjustment, Some(2));
}

#[test]
fn size_hit_die_and_movement_transforms_compose_deterministically() {
    let mut lizardfolk = RaceDefinition::new("Lizardfolk", "Lizardfolk");
    lizardfolk.type_tags = vec!["Humanoid".into()];
    lizardfolk.racial_hd = 2;
    lizardfolk.racial_hit_die = Some(8);

    let mut grow = TemplateDefinition::new("Titan-Blooded", "Titan-Blooded");
    grow.kind = TemplateKind::Inherited;
    grow.size_transform = SizeTransform::StepDelta(1);
    grow.hit_die_transform = HitDieTransform::StepRacialOnly(1);
    grow.movement_transforms = vec![
        MovementTransform::DeltaLand(10),
        MovementTransform::ScaleFromLand {
            mode: "fly".into(),
            numerator: 3,
            denominator: 2,
            maneuverability: Some("Average".into()),
        },
        MovementTransform::AddMode {
            mode: "swim".into(),
            feet: 30,
        },
    ];

    let mut clamp_add = TemplateDefinition::new("Colossus Aspect", "Colossus Aspect");
    clamp_add.kind = TemplateKind::Acquired;
    clamp_add.size_transform = SizeTransform::ClampMax("Large".into());
    clamp_add.hit_die_transform = HitDieTransform::AddRacialHd { count: 2, die: 10 };

    let Ok(body) = resolve_creature_body(
        &lizardfolk,
        &[&grow],
        &[(&clamp_add, 5)],
        &[],
        &RuleLens::dnd35(),
    ) else {
        panic!("expected composite size/HD/movement transforms to succeed");
    };
    assert_eq!(body.size, "Large");
    assert_eq!(body.racial_hd, 4);
    assert_eq!(body.effective_racial_hit_die(), Some(10));
    assert_eq!(body.movement.get("walk"), Some(&40));
    assert_eq!(body.movement.get("fly"), Some(&60));
    assert_eq!(body.movement.get("swim"), Some(&30));

    // ClampMin and Override checks
    let mut shrink = TemplateDefinition::new("TinyForm", "TinyForm");
    shrink.kind = TemplateKind::Inherited;
    shrink.size_transform = SizeTransform::Override("Tiny".into());
    let mut min_small = TemplateDefinition::new("SmallFloor", "SmallFloor");
    min_small.kind = TemplateKind::Acquired;
    min_small.size_transform = SizeTransform::ClampMin("Small".into());
    let Ok(clamped) = resolve_creature_body(
        &lizardfolk,
        &[&shrink],
        &[(&min_small, 2)],
        &[],
        &RuleLens::dnd35(),
    ) else {
        panic!("expected Override + ClampMin size transforms to succeed");
    };
    assert_eq!(clamped.size, "Small");
}

#[test]
fn canonical_hash_fingerprints_are_sensitive_to_every_creature_body_and_ancestry_field() {
    let mut race = sample_elf_with_arts();
    let fp_base = race_ancestry_fingerprint(&race);

    race.species_family = Some("Elf".into());
    let fp_family = race_ancestry_fingerprint(&race);
    assert_ne!(fp_base, fp_family);

    race.branch_axis = RaceBranchAxis::Dragonblood;
    let fp_axis = race_ancestry_fingerprint(&race);
    assert_ne!(fp_family, fp_axis);

    race.counts_as.push("Dragonblood".into());
    let fp_counts = race_ancestry_fingerprint(&race);
    assert_ne!(fp_axis, fp_counts);

    let mut tpl = template_half_dragon();
    let tfp_base = template_transform_fingerprint(&tpl.effective_transform());
    tpl.cr_formula_hint = Some("HD<=4:+1, HD>=5:+2".into());
    assert_ne!(
        tfp_base,
        template_transform_fingerprint(&tpl.effective_transform())
    );

    // CompiledRulePack kernel fingerprint must change when race ancestry or template transform changes.
    let mut pack_a = CompiledRulePack::default();
    pack_a.races.insert("Elf".into(), sample_elf_with_arts());
    pack_a
        .templates
        .insert("Half-Dragon (Red)".into(), template_half_dragon());

    let mut pack_b = pack_a.clone();
    if let Some(elf_b) = pack_b.races.get_mut("Elf") {
        elf_b.counts_as.push("Fey".into());
    }
    assert_ne!(
        compiled_pack_kernel_fingerprint(&pack_a),
        compiled_pack_kernel_fingerprint(&pack_b)
    );

    let mut pack_c = pack_a.clone();
    if let Some(tpl_c) = pack_c.templates.get_mut("Half-Dragon (Red)") {
        tpl_c.ability_rules = BTreeMap::from([("STR".into(), AbilityRule::Delta(10))]);
    }
    assert_ne!(
        compiled_pack_kernel_fingerprint(&pack_a),
        compiled_pack_kernel_fingerprint(&pack_c)
    );
}
