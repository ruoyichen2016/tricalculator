//! Integration tests for `pcgen-engine-core` monster advancement adapters
//! (`advance_draft_creature_body` and `CharacterSnapshot::with_monster_advancement`).

use pcgen_core::coords::LensId;
use pcgen_core::creature_body::{AbilityRule, RaceBranchAxis};
use pcgen_core::domain::{RaceDefinition, RacePlayability};
use pcgen_core::monster_progression::{
    MonsterAdvancement, MonsterChassisKind, MonsterProgressionRef,
};
use pcgen_core::rule_lens::RuleLens;
use pcgen_core::rules::NaturalAttack;
use pcgen_core::CompiledRulePack;
use pcgen_engine_core::{advance_draft_creature_body, CharacterDraft, Engine};
use std::collections::BTreeMap;

fn pack_with_monsters() -> CompiledRulePack {
    let mut pack = CompiledRulePack::default();
    pack.rule_lenses
        .insert(LensId::new("dnd35"), RuleLens::dnd35());
    pack.rule_lenses
        .insert(LensId::new("pf1_core"), RuleLens::pf1_core());
    pack.default_lens_id = Some(LensId::new("dnd35"));

    let mut hydra = RaceDefinition::new("Hydra (5-Headed)", "Five-Headed Hydra");
    hydra.size = "H".to_string();
    hydra.speed_feet = 20;
    hydra.racial_hd = 5;
    hydra.racial_hit_die = Some(10);
    hydra.playability = RacePlayability::NonPlayable;
    hydra.level_adjustment = None;
    hydra.species_family = Some("Hydra".to_string());
    hydra.branch_axis = RaceBranchAxis::MonsterAgeTier;
    hydra.traits.race_type = Some("Magical Beast".to_string());
    hydra.ability_adjustments = BTreeMap::from([
        ("STR".to_string(), 6),
        ("DEX".to_string(), 2),
        ("CON".to_string(), 10),
    ]);
    hydra.traits.natural_attacks.push(NaturalAttack {
        name: "Bite".to_string(),
        count: 5,
        damage: "1d10".to_string(),
        types: vec!["Natural".to_string(), "Melee".to_string()],
        special_property: None,
    });
    hydra.progression_ref = Some(MonsterProgressionRef {
        chassis: MonsterChassisKind::HydraHeads,
        species_id: "hydra".to_string(),
        tier_index: 5,
        tier_label: "5-Headed".to_string(),
    });
    pack.races.insert(hydra.id.clone(), hydra);

    let mut dread_wraith = RaceDefinition::new("Wraith (Dread)", "Dread Wraith");
    dread_wraith.size = "L".to_string();
    dread_wraith.speed_feet = 0;
    dread_wraith.racial_hd = 16;
    dread_wraith.racial_hit_die = Some(12);
    dread_wraith.playability = RacePlayability::NonPlayable;
    dread_wraith.level_adjustment = None;
    dread_wraith.species_family = Some("Wraith".to_string());
    dread_wraith.branch_axis = RaceBranchAxis::AdvancedVariant;
    dread_wraith.traits.race_type = Some("Undead".to_string());
    dread_wraith.traits.subtypes = vec!["Incorporeal".to_string()];
    dread_wraith
        .ability_rules
        .insert("CON".to_string(), AbilityRule::Nonability);
    dread_wraith.ability_adjustments =
        BTreeMap::from([("DEX".to_string(), 18), ("CHA".to_string(), 14)]);
    pack.races.insert(dread_wraith.id.clone(), dread_wraith);

    pack
}

#[test]
fn engine_core_advances_living_monster_and_preserves_undead_nonability() {
    let pack = pack_with_monsters();
    let engine = Engine::new(pack.clone());

    let draft = CharacterDraft {
        id: "hydra_test".to_string(),
        name: "Hydra".to_string(),
        race_id: "Hydra (5-Headed)".to_string(),
        stats: BTreeMap::from([
            ("STR".to_string(), 10),
            ("DEX".to_string(), 10),
            ("CON".to_string(), 10),
            ("INT".to_string(), 10),
            ("WIS".to_string(), 10),
            ("CHA".to_string(), 10),
        ]),
        ..Default::default()
    };

    let snapshot = engine.evaluate(&draft);
    let Some(ref body) = snapshot.creature_body else {
        panic!("expected resolved CreatureBody on snapshot");
    };
    assert_eq!(body.racial_hd, 5);
    assert_eq!(body.size, "Huge");
    assert_eq!(
        body.progression_ref
            .as_ref()
            .map(|p| (p.chassis, p.tier_index)),
        Some((MonsterChassisKind::HydraHeads, 5))
    );

    let adv = MonsterAdvancement {
        target_racial_hd: 10,
        size_steps: 1,
    };
    let Ok(via_draft) = advance_draft_creature_body(&pack, &draft, &adv) else {
        panic!("expected draft monster advancement to succeed");
    };
    let Ok(via_snap) = snapshot.with_monster_advancement(&adv, &RuleLens::dnd35()) else {
        panic!("expected snapshot monster advancement to succeed");
    };
    assert_eq!(via_draft, via_snap);
    assert_eq!(via_snap.racial_hd, 10);
    assert_eq!(via_snap.size, "Gargantuan");
    assert_eq!(via_snap.natural_armor_bonus, 4);
    assert_eq!(via_snap.ability_deltas.get("STR"), Some(&14)); // 6 + 8
    assert_eq!(via_snap.ability_deltas.get("CON"), Some(&14)); // 10 + 4
    assert_eq!(via_snap.natural_attacks[0].damage, "2d8"); // 1d10 -> 2d8

    // Reject shrinking HD.
    let shrink = MonsterAdvancement {
        target_racial_hd: 4,
        size_steps: 0,
    };
    assert!(advance_draft_creature_body(&pack, &draft, &shrink).is_err());

    // Undead AdvancedVariant under PF1e lens preserves CON nonability.
    let wraith_draft = CharacterDraft {
        id: "wraith_test".to_string(),
        name: "Dread Wraith".to_string(),
        race_id: "Wraith (Dread)".to_string(),
        active_lens_id: Some(LensId::new("pf1_core")),
        stats: draft.stats.clone(),
        ..Default::default()
    };
    let Ok(advanced_wraith) = advance_draft_creature_body(
        &pack,
        &wraith_draft,
        &MonsterAdvancement {
            target_racial_hd: 24,
            size_steps: 1,
        },
    ) else {
        panic!("expected undead advancement to succeed");
    };
    assert_eq!(advanced_wraith.branch_axis, RaceBranchAxis::AdvancedVariant);
    assert_eq!(advanced_wraith.size, "Huge");
    assert_eq!(advanced_wraith.racial_hd, 24);
    assert!(advanced_wraith.nonabilities.contains("CON"));
    assert!(!advanced_wraith.ability_deltas.contains_key("CON"));
    assert_eq!(advanced_wraith.hp_ability_override.as_deref(), Some("CHA"));
}
