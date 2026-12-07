//! Integration tests verifying real TOML rulebook loading for:
//! - PF1 CRB core races (`traits.*` racial slots, flexible ability rules, and Alternate Racial Traits
//!   composing commutatively via `(SlotTree, ▷, ⊗)` with exact `SlotConflictError` collisions);
//! - Structured ancestry taxonomy (`species_family`, `branch_axis`, `counts_as`) across WotC/Bahamut books;
//! - Monster Manual `templates.toml` structured `TemplateTransform` fields (`type_rewrite`,
//!   `ability_rules`, `hit_die_transform`, `movement_transforms`, `requires_living`, `allowed_base_types`);
//! - Strict profile isolation keeping `wotc_official` / `wotc_canonical_35e` isolated from PF1 ARTs.

use pcgen_core::creature_body::{
    build_race_slot_tree, compose_racial_patches_strict, resolve_race_art_patches, AbilityRule,
    HitDieTransform, MovementTransform, RaceBranchAxis,
};
use pcgen_core::TemplateKind;
use pcgen_import::compile_toml_source;
use pcgen_test_support::{bahamut_pack, official_pack, workspace_root};

#[test]
fn pf1_core_races_load_racial_traits_and_compose_arts_with_exact_slot_conflicts() {
    let profile = workspace_root().join("data/profiles/pf1_core.toml");
    let Ok(pack) = compile_toml_source(&profile) else {
        panic!("expected pf1_core.toml to compile cleanly");
    };

    // 7 CRB core races + 10 ARG Featured Races + 8 Variant Heritages
    assert_eq!(pack.races.len(), 25);
    for core_name in [
        "Human", "Dwarf", "Elf", "Gnome", "Half-Elf", "Half-Orc", "Halfling",
    ] {
        let Some(race) = pack.races.get(core_name) else {
            panic!("missing PF1 core race '{core_name}'");
        };
        assert_eq!(race.branch_axis, RaceBranchAxis::Base);
        assert!(
            race.species_family.is_none(),
            "base PF1 race '{core_name}' must keep species_family = None"
        );
        assert!(
            !race.racial_traits.is_empty(),
            "PF1 race '{core_name}' should declare traits.* slots"
        );
        assert!(
            !race.alternate_racial_traits.is_empty(),
            "PF1 race '{core_name}' should declare Alternate Racial Traits"
        );
    }

    // Human flexible +2 ability rule & ART composition/collision
    let Some(human) = pack.races.get("Human") else {
        panic!("missing PF1 Human");
    };
    assert_eq!(
        human.ability_rules.get("ANY"),
        Some(&AbilityRule::FlexibleBonus { count: 1, bonus: 2 })
    );
    let human_tree = build_race_slot_tree(human);
    let Ok(human_ok) = resolve_race_art_patches(
        human,
        &["focused_study".into(), "heart_of_the_fields".into()],
    ) else {
        panic!("expected Human Focused Study + Heart of the Fields patches");
    };
    assert!(compose_racial_patches_strict(&human_tree, &human_ok).is_ok());

    let Ok(human_collide) = resolve_race_art_patches(
        human,
        &["heart_of_the_fields".into(), "silver_tongued".into()],
    ) else {
        panic!("expected Human Heart of the Fields + Silver Tongued patches");
    };
    let Err(human_err) = compose_racial_patches_strict(&human_tree, &human_collide) else {
        panic!("expected SlotConflictError on traits.skilled");
    };
    assert!(human_err
        .conflicts
        .iter()
        .any(|c| c.path.as_str() == "traits.skilled"));

    // Elf ART composition & collision (Arcane Focus vs Fleet-Footed on traits.weapon_familiarity)
    let Some(elf) = pack.races.get("Elf") else {
        panic!("missing PF1 Elf");
    };
    let elf_tree = build_race_slot_tree(elf);
    let Ok(elf_ok) = resolve_race_art_patches(elf, &["arcane_focus".into(), "envoy".into()]) else {
        panic!("expected Elf Arcane Focus + Envoy patches");
    };
    assert!(compose_racial_patches_strict(&elf_tree, &elf_ok).is_ok());

    let Ok(elf_collide) =
        resolve_race_art_patches(elf, &["arcane_focus".into(), "fleet_footed".into()])
    else {
        panic!("expected Elf Arcane Focus + Fleet-Footed patches");
    };
    let Err(elf_err) = compose_racial_patches_strict(&elf_tree, &elf_collide) else {
        panic!("expected SlotConflictError on traits.weapon_familiarity");
    };
    assert!(elf_err
        .conflicts
        .iter()
        .any(|c| c.path.as_str() == "traits.weapon_familiarity"));

    // Dwarf Lorekeeper + Rock Stepper (non-overlapping) vs Lorekeeper + Deep Warrior
    let Some(dwarf) = pack.races.get("Dwarf") else {
        panic!("missing PF1 Dwarf");
    };
    let dwarf_tree = build_race_slot_tree(dwarf);
    let Ok(dwarf_ok) =
        resolve_race_art_patches(dwarf, &["lorekeeper".into(), "rock_stepper".into()])
    else {
        panic!("expected Dwarf Lorekeeper + Rock Stepper patches");
    };
    assert!(compose_racial_patches_strict(&dwarf_tree, &dwarf_ok).is_ok());
}

#[test]
fn structured_ancestry_taxonomy_and_mm_template_transforms_load_across_wotc_and_bahamut_packs() {
    let official = official_pack();
    let bahamut = bahamut_pack();

    // Spot-check key race branches across all axes
    let checks: &[(&str, RaceBranchAxis, Option<&str>, &[&str])] = &[
        ("Human", RaceBranchAxis::Base, None, &["Human"]),
        ("Half-Elf", RaceBranchAxis::Base, None, &["Elf", "Human"]),
        ("Half-Orc", RaceBranchAxis::Base, None, &["Human", "Orc"]),
        ("Sun Elf", RaceBranchAxis::Subrace, Some("Elf"), &["Elf"]),
        (
            "Gold Dwarf",
            RaceBranchAxis::Subrace,
            Some("Dwarf"),
            &["Dwarf"],
        ),
        (
            "Aquatic Dwarf",
            RaceBranchAxis::Environmental,
            Some("Dwarf"),
            &["Dwarf"],
        ),
        ("Fire Elf", RaceBranchAxis::Elemental, Some("Elf"), &["Elf"]),
        (
            "Forestlord Elf",
            RaceBranchAxis::Dragonblood,
            Some("Elf"),
            &["Elf", "Dragonblood"],
        ),
        (
            "Silverbrow Human",
            RaceBranchAxis::Dragonblood,
            Some("Human"),
            &["Human", "Dragonblood"],
        ),
        (
            "Lesser Aasimar",
            RaceBranchAxis::LesserVariant,
            Some("Aasimar"),
            &["Aasimar"],
        ),
        (
            "Dragon (Black Wyrmling)",
            RaceBranchAxis::MonsterAgeTier,
            Some("Dragon"),
            &["Dragon"],
        ),
        (
            "Skeleton (Human Warrior)",
            RaceBranchAxis::PrebakedTemplate,
            Some("Human"),
            &["Human"],
        ),
    ];

    for &(race_id, expected_axis, expected_family, expected_tags) in checks {
        let Some(race) = official.races.get(race_id) else {
            panic!("missing race '{race_id}' in wotc_official pack");
        };
        assert_eq!(
            race.branch_axis, expected_axis,
            "unexpected branch_axis for '{race_id}'"
        );
        assert_eq!(
            race.species_family.as_deref(),
            expected_family,
            "unexpected species_family for '{race_id}'"
        );
        for tag in expected_tags {
            assert!(
                race.counts_as.iter().any(|c| c.eq_ignore_ascii_case(tag)),
                "race '{race_id}' missing counts_as tag '{tag}': {:?}",
                race.counts_as
            );
        }
    }

    // Verify 132 true Dragon age tiers are cleanly separated from playable lineages
    let dragon_tiers = bahamut
        .races
        .values()
        .filter(|r| {
            r.species_family.as_deref() == Some("Dragon")
                && r.branch_axis == RaceBranchAxis::MonsterAgeTier
        })
        .count();
    assert!(
        dragon_tiers >= 132,
        "expected >= 132 Dragon MonsterAgeTier entries, found {dragon_tiers}"
    );

    // Verify WotC official profile stays isolated from PF1 CRB ARTs
    let Some(wotc_elf) = official.races.get("Elf") else {
        panic!("missing PHB Elf in wotc_official");
    };
    assert!(
        wotc_elf.alternate_racial_traits.is_empty(),
        "wotc_official Elf must remain isolated from PF1 CRB alternate racial traits"
    );

    // Verify Monster Manual structured TemplateTransform fields
    let Some(lich) = official.templates.get("Lich") else {
        panic!("missing MM Lich template");
    };
    assert_eq!(lich.kind, TemplateKind::Acquired);
    assert_eq!(lich.type_rewrite.as_deref(), Some("Undead"));
    assert!(lich.requires_living);
    assert_eq!(
        lich.ability_rules.get("CON"),
        Some(&AbilityRule::Nonability)
    );
    assert_eq!(lich.hit_die_transform, HitDieTransform::OverrideAll(12));

    let Some(half_dragon) = official.templates.get("Half-Dragon (Red)") else {
        panic!("missing MM Half-Dragon (Red) template");
    };
    assert_eq!(half_dragon.kind, TemplateKind::Inherited);
    assert_eq!(half_dragon.type_rewrite.as_deref(), Some("Dragon"));
    assert_eq!(
        half_dragon.hit_die_transform,
        HitDieTransform::StepRacialOnly(1)
    );

    let Some(half_celestial) = official.templates.get("Half-Celestial") else {
        panic!("missing MM Half-Celestial template");
    };
    assert_eq!(half_celestial.kind, TemplateKind::Inherited);
    assert_eq!(half_celestial.type_rewrite.as_deref(), Some("Outsider"));
    assert!(half_celestial.movement_transforms.iter().any(|m| matches!(
        m,
        MovementTransform::ScaleFromLand { mode, numerator: 2, denominator: 1, .. }
            if mode == "fly"
    )));
}
