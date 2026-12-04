use crate::{character, engine, scene};
use pcgen_core::AdvancementFrame;
use pcgen_engine::CharacterDraft;

#[test]
fn core_evasion_paralysis_breath_damage() {
    use pcgen_core::{
        class_play::*,
        combat::{ActiveSpell, SpellCondition},
    };
    let e = engine();
    for (kind, roll, paralyzed, damage) in [
        (Evasion::Evasion, 20, false, 0),
        (Evasion::Evasion, 1, false, 12),
        (Evasion::Improved, 1, false, 6),
        (Evasion::Improved, 1, true, 12),
        (Evasion::Evasion, 20, true, 6),
    ] {
        let mut d = character("Dragon Shaman", 6);
        d.alignment = "NG".into();
        d.choices
            .insert("Dragon Shaman.Totem".into(), "Gold".into());
        scene(&mut d);
        d.class_play.scene.protections.insert(
            "foe".into(),
            Protections {
                evasion: kind,
                ..Default::default()
            },
        );
        if paralyzed {
            d.class_play.combat.combat_state.effects.insert(
                "paralysis".into(),
                ActiveSpell {
                    casting: "earlier-cast".into(),
                    name: "Ghoul Touch".into(),
                    target: "foe".into(),
                    caster_level: 3,
                    expires: 60,
                    condition: SpellCondition::Paralyzed,
                },
            );
        }
        let r = FeatureRequest {
            class_id: "Dragon Shaman".into(),
            feature: "Breath Weapon".into(),
            target: "east".into(),
            damage_roll: Some(12),
            opposed_roll: Some(2),
            saves: [("foe".into(), roll)].into(),
            ..Default::default()
        };
        let result = e.resolve_class_feature(&d, &r).unwrap();
        assert_eq!(
            result.state.scene.health["foe"].current,
            60 - damage,
            "{kind:?}, roll {roll}, paralyzed {paralyzed}"
        );
    }
}

#[test]
fn core_evasion_uses_imported_grants_and_current_armor() {
    use pcgen_core::class_play::*;
    let e = engine();
    for (class, level, expected) in [
        ("Monk", 1, Evasion::None),
        ("Monk", 2, Evasion::Evasion),
        ("Monk", 9, Evasion::Improved),
        ("Rogue", 2, Evasion::Evasion),
        ("Ranger", 8, Evasion::None),
        ("Ranger", 9, Evasion::Evasion),
    ] {
        let mut d = character(class, level);
        scene(&mut d);
        d.class_play
            .scene
            .protections
            .insert("self".into(), Protections::default());
        d.class_play
            .scene
            .protections
            .insert("foe".into(), Protections::default());
        let p = e.encounter_protections(&d, "self").unwrap();
        assert_eq!(
            p.evasion,
            expected,
            "{class} {level}: {:?}",
            e.evaluate(&d).active_abilities
        );
        assert!(!p.armor_blocks_evasion);
        assert_eq!(
            e.encounter_protections(&d, "foe").unwrap().evasion,
            Evasion::None
        );
        if expected != Evasion::None {
            for armor in ["Chainmail", "Full Plate"] {
                d.equipment = vec![armor.into()];
                assert!(
                    e.encounter_protections(&d, "self")
                        .unwrap()
                        .armor_blocks_evasion,
                    "{armor}"
                );
            }
            d.equipment = vec!["Leather".into()];
            assert!(
                !e.encounter_protections(&d, "self")
                    .unwrap()
                    .armor_blocks_evasion
            );
            d.equipment.clear();
            assert!(
                !e.encounter_protections(&d, "self")
                    .unwrap()
                    .armor_blocks_evasion
            );
        }
    }
}

#[test]
fn core_enchantment_save_bonuses_are_conditional() {
    use pcgen_core::{class_play::RageState, magic::SaveKind};
    let e = engine();
    let mut monk = character("Monk", 3);
    assert_eq!(
        e.class_spell_save_bonus(&monk, "self", "Hold Person", SaveKind::Will)
            .unwrap(),
        2
    );
    assert_eq!(
        e.class_spell_save_bonus(&monk, "self", "Fireball", SaveKind::Reflex)
            .unwrap(),
        0
    );
    assert_eq!(
        e.class_spell_save_bonus(&monk, "foe", "Hold Person", SaveKind::Will)
            .unwrap(),
        0
    );
    monk.advancement.pop();
    assert_eq!(
        e.class_spell_save_bonus(&monk, "self", "Hold Person", SaveKind::Will)
            .unwrap(),
        0
    );
    let mut barbarian = character("Barbarian", 14);
    assert_eq!(
        e.class_spell_save_bonus(&barbarian, "self", "Hold Person", SaveKind::Will)
            .unwrap(),
        0
    );
    barbarian.class_play.scene.encounter.rage = Some(RageState {
        remaining_seconds: 30,
        ability_bonus: 6,
        will_bonus: 3,
        hp_bonus: 42,
        tireless: false,
    });
    assert_eq!(
        e.class_spell_save_bonus(&barbarian, "self", "Hold Person", SaveKind::Will)
            .unwrap(),
        4
    );
    assert_eq!(
        e.class_spell_save_bonus(&barbarian, "self", "Hold Person", SaveKind::Fortitude)
            .unwrap(),
        0
    );
    barbarian
        .class_play
        .scene
        .encounter
        .rage
        .as_mut()
        .unwrap()
        .remaining_seconds = 0;
    assert_eq!(
        e.class_spell_save_bonus(&barbarian, "self", "Hold Person", SaveKind::Will)
            .unwrap(),
        0
    );
}

#[test]
fn core_still_mind_changes_spell_save_outcome() {
    use pcgen_core::{class_play::*, magic::*};
    let e = engine();
    for (level, expected) in [(2, "full"), (3, "negated")] {
        let mut d = character("Monk", level);
        scene(&mut d);
        d.class_play
            .scene
            .protections
            .insert("self".into(), Protections::default());
        let mut state = d.class_play.clone();
        let key = e
            .record_spell_effect(
                &d,
                &mut state,
                pcgen_engine::spell_defenses::recording::SpellEffectRecord {
                    spell: "Hold Person",
                    cl: 3,
                    dc: 12,
                    damage: None,
                    use_feats: false,
                    metamagic: &[],
                },
            )
            .unwrap();
        // Isolate the save gate: full Hold Person condition execution is a
        // separate subsystem, not implied by this test.
        let cast = state.scene.cast_effects.get_mut(&key).unwrap();
        cast.defense = Some(SpellDefenseRule {
            save: SaveKind::Will,
            on_save: SaveEffect::Negates,
            harmless: false,
            spell_resistance: true,
        });
        cast.hit_point_damage = Some(false);
        d.class_play = state;
        let result = e
            .resolve_spell_defenses(
                &d,
                &key,
                &DefenseRequest {
                    target: "self".into(),
                    save_roll: Some(10),
                    ..Default::default()
                },
            )
            .unwrap();
        assert!(
            result.facts.iter().any(|fact| fact.contains(expected)),
            "{:?}",
            result.facts
        );
    }
}

#[test]
fn core_class_dr_formulas_reach_encounter_rules() {
    use pcgen_core::combat::WeaponTrait;
    let e = engine();
    for (level, amount) in [(6, 0), (7, 1), (10, 2), (13, 3), (16, 4), (19, 5), (20, 5)] {
        let d = character("Barbarian", level);
        let rules = e.encounter_physical_reductions(&d, "self").unwrap();
        assert_eq!(
            rules
                .iter()
                .filter(|r| r.bypass.is_empty())
                .map(|r| r.amount)
                .max()
                .unwrap_or(0),
            amount,
            "Barbarian {level}"
        );
    }
    let d = character("Monk", 20);
    let rules = e.encounter_physical_reductions(&d, "self").unwrap();
    assert!(rules
        .iter()
        .any(|r| r.amount == 10 && r.bypass == vec![vec![WeaponTrait::Magic]]));
    assert!(e.encounter_physical_reductions(&d, "foe").is_err());
}

#[test]
fn core_diamond_soul_uses_current_class_level_and_highest_sr() {
    let e = engine();
    for (level, expected) in [(12, 0), (13, 23), (20, 30)] {
        let mut d = character("Monk", level);
        scene(&mut d);
        assert_eq!(
            e.encounter_spell_defenses(&d, "self")
                .unwrap()
                .spell_resistance,
            expected
        );
        assert_eq!(
            e.encounter_spell_defenses(&d, "foe")
                .unwrap()
                .spell_resistance,
            0
        );
        d.class_play
            .scene
            .defenses
            .get_mut("self")
            .unwrap()
            .spell_resistance = 35;
        assert_eq!(
            e.encounter_spell_defenses(&d, "self")
                .unwrap()
                .spell_resistance,
            35
        );
    }
}

#[test]
fn core_trap_sense_milestones_and_multiclass_stacking() {
    let e = engine();
    for class in ["Barbarian", "Rogue"] {
        for (level, expected) in [(2, 0), (3, 1), (6, 2), (9, 3), (12, 4), (15, 5), (18, 6)] {
            let d = character(class, level);
            let s = e.evaluate(&d);
            assert!(s.is_available(), "{:?}", s.diagnostics);
            assert_eq!(
                s.variables.get("TrapSenseBonus").copied().unwrap_or(0),
                expected,
                "{class} {level}"
            );
            let base_reflex = if class == "Rogue" {
                2 + level / 2
            } else {
                level / 3
            };
            assert_eq!(
                s.saves["Reflex"],
                base_reflex as i32 + 5,
                "trap sense must not inflate unconditional Reflex"
            );
        }
    }
    let mut d = character("Barbarian", 6);
    for level in 1..=6 {
        d.advancement
            .push(AdvancementFrame::single(6 + level, "Rogue", level, 3, 0));
    }
    assert_eq!(e.evaluate(&d).variables["TrapSenseBonus"], 4);
}

#[test]
fn core_trap_reflex_bonus_and_trap_spell_resistance() {
    use pcgen_core::class_play::*;
    let e = engine();
    for (trap, expected) in [(false, "full"), (true, "half")] {
        let mut d = character("Barbarian", 3);
        scene(&mut d);
        d.class_play
            .scene
            .protections
            .insert("self".into(), Protections::default());
        let mut state = d.class_play.clone();
        let key = e
            .record_spell_effect(
                &d,
                &mut state,
                pcgen_engine::spell_defenses::recording::SpellEffectRecord {
                    spell: "Fireball",
                    cl: 3,
                    dc: 11,
                    damage: None,
                    use_feats: false,
                    metamagic: &[],
                },
            )
            .unwrap();
        state
            .scene
            .cast_effects
            .get_mut(&key)
            .unwrap()
            .hit_point_damage = Some(false);
        d.class_play = state;
        let result = e
            .resolve_spell_defenses(
                &d,
                &key,
                &DefenseRequest {
                    target: "self".into(),
                    trap,
                    save_roll: Some(10),
                    ..Default::default()
                },
            )
            .unwrap();
        assert!(
            result.facts.iter().any(|f| f.contains(expected)),
            "{:?}",
            result.facts
        );
    }
    let mut d = character("Monk", 13);
    scene(&mut d);
    d.class_play
        .scene
        .protections
        .insert("self".into(), Protections::default());
    let mut state = d.class_play.clone();
    let key = e
        .record_spell_effect(
            &d,
            &mut state,
            pcgen_engine::spell_defenses::recording::SpellEffectRecord {
                spell: "Fireball",
                cl: 3,
                dc: 11,
                damage: None,
                use_feats: false,
                metamagic: &[],
            },
        )
        .unwrap();
    state
        .scene
        .cast_effects
        .get_mut(&key)
        .unwrap()
        .hit_point_damage = Some(false);
    d.class_play = state;
    let original = d.class_play.clone();
    let mut r = DefenseRequest {
        target: "self".into(),
        trap: true,
        save_roll: Some(10),
        ..Default::default()
    };
    assert!(
        e.resolve_spell_defenses(&d, &key, &r).is_err(),
        "trap must check self SR"
    );
    assert_eq!(d.class_play, original);
    r.sr_roll = Some(1);
    let result = e.resolve_spell_defenses(&d, &key, &r).unwrap();
    assert!(
        result.facts.iter().any(|f| f.contains("resisted")),
        "{:?}",
        result.facts
    );
}

/// Spell saves use the same unconditional save total as every other save
/// path.  The spell resolver used to rebuild it by hand and missed effects
/// that apply to all saves, such as an active Hexblade curse.
#[test]
fn spell_saves_include_all_save_penalties_like_other_save_paths() {
    use pcgen_core::class_play::*;
    let e = engine();
    let reflex_bonus = |cursed: bool| -> i32 {
        let mut d = character("Barbarian", 3);
        scene(&mut d);
        d.class_play
            .scene
            .protections
            .insert("self".into(), Protections::default());
        if cursed {
            d.class_play
                .arcane
                .hexblade_curses
                .push(pcgen_core::hexblade::HexbladeCurse {
                    target: "self".into(),
                    penalty: 2,
                    dc: 15,
                    expires: d.class_play.scene.encounter.seconds + 60,
                });
        }
        let mut state = d.class_play.clone();
        let key = e
            .record_spell_effect(
                &d,
                &mut state,
                pcgen_engine::spell_defenses::recording::SpellEffectRecord {
                    spell: "Fireball",
                    cl: 3,
                    dc: 11,
                    damage: None,
                    use_feats: false,
                    metamagic: &[],
                },
            )
            .unwrap();
        state
            .scene
            .cast_effects
            .get_mut(&key)
            .unwrap()
            .hit_point_damage = Some(false);
        d.class_play = state;
        let result = e
            .resolve_spell_defenses(
                &d,
                &key,
                &DefenseRequest {
                    target: "self".into(),
                    save_roll: Some(10),
                    ..Default::default()
                },
            )
            .unwrap();
        let fact = result
            .facts
            .iter()
            .find(|f| f.starts_with("Reflex: d20 10 + "))
            .unwrap_or_else(|| panic!("{:?}", result.facts));
        fact.trim_start_matches("Reflex: d20 10 + ")
            .split(' ')
            .next()
            .unwrap()
            .parse()
            .unwrap()
    };
    assert_eq!(reflex_bonus(true), reflex_bonus(false) - 2);
}

#[test]
fn core_slow_fall_progression_and_atomic_damage() {
    let e = engine();
    for (level, reduction) in [
        (3, 0),
        (4, 20),
        (6, 30),
        (8, 40),
        (10, 50),
        (12, 60),
        (14, 70),
        (16, 80),
        (18, 90),
        (20, 1000),
    ] {
        let d = character("Monk", level);
        assert_eq!(
            e.slow_fall_distance(&d, 1000, true).unwrap(),
            1000 - reduction,
            "Monk {level}"
        );
        assert_eq!(e.slow_fall_distance(&d, 1000, false).unwrap(), 1000);
    }
    let mut d = character("Monk", 4);
    scene(&mut d);
    let result = e
        .resolve_accidental_hard_surface_fall(&d, 30, true, &[4], None)
        .unwrap();
    assert_eq!(result.state.scene.health["self"].current, 56);
    assert_eq!(
        e.resolve_accidental_hard_surface_fall(&d, 1000, false, &[1; 20], None)
            .unwrap()
            .state
            .scene
            .health["self"]
            .current,
        40
    );
    assert_eq!(
        e.resolve_accidental_hard_surface_fall(&d, 9, false, &[], None)
            .unwrap()
            .state
            .scene
            .health["self"]
            .current,
        60
    );
    assert!(e
        .resolve_accidental_hard_surface_fall(&d, 30, true, &[4], Some(21))
        .is_err());
    assert!(e
        .resolve_accidental_hard_surface_fall(&d, 30, true, &[4], Some(0))
        .is_err());
    let before = d.class_play.clone();
    assert!(e
        .resolve_accidental_hard_surface_fall(&d, 30, true, &[7], None)
        .is_err());
    assert!(e
        .resolve_accidental_hard_surface_fall(&d, 30, true, &[4, 4], None)
        .is_err());
    assert_eq!(d.class_play, before);
    d.class_play
        .scene
        .actors
        .get_mut("self")
        .unwrap()
        .unconscious = true;
    let result = e
        .resolve_accidental_hard_surface_fall(&d, 30, true, &[1, 1, 1], None)
        .unwrap();
    assert_eq!(result.state.scene.health["self"].current, 57);
    let d = character("Fighter", 4);
    assert_eq!(e.slow_fall_distance(&d, 100, true).unwrap(), 100);
}

#[test]
fn core_class_affliction_immunity_respects_disease_origin() {
    use pcgen_core::class_play::BodyImmunity;
    use pcgen_engine::necromancy::DiseaseOrigin;
    let e = engine();
    for (class, level, kind, ordinary, supernatural) in [
        ("Monk", 4, BodyImmunity::Disease, false, false),
        ("Monk", 5, BodyImmunity::Disease, true, false),
        ("Paladin", 2, BodyImmunity::Disease, false, false),
        ("Paladin", 3, BodyImmunity::Disease, true, true),
        ("Druid", 8, BodyImmunity::Poison, false, false),
        ("Druid", 9, BodyImmunity::Poison, true, true),
        ("Monk", 10, BodyImmunity::Poison, false, false),
        ("Monk", 11, BodyImmunity::Poison, true, true),
    ] {
        let d = character(class, level);
        assert_eq!(
            e.class_affliction_immunity(&d, "self", kind, DiseaseOrigin::Ordinary)
                .unwrap(),
            ordinary,
            "{class} {level}"
        );
        assert_eq!(
            e.class_affliction_immunity(&d, "self", kind, DiseaseOrigin::Supernatural)
                .unwrap(),
            supernatural,
            "{class} {level}"
        );
        assert_eq!(
            e.class_affliction_immunity(&d, "self", kind, DiseaseOrigin::Magical)
                .unwrap(),
            supernatural
        );
        assert!(!e
            .class_affliction_immunity(&d, "foe", kind, DiseaseOrigin::Ordinary)
            .unwrap());
    }
}

#[test]
fn core_ranger_styles_respect_choice_tier_and_armor() {
    let e = engine();
    for (style, feats) in [
        (
            "Archery",
            ["rapid_shot", "manyshot", "improved_precise_shot"],
        ),
        (
            "Two-Weapon Fighting",
            [
                "two-weapon_fighting",
                "improved_two-weapon_fighting",
                "greater_two-weapon_fighting",
            ],
        ),
    ] {
        for (level, tier) in [(2, 1), (6, 2), (11, 3)] {
            let mut d = character("Ranger", level);
            d.stats.insert("DEX".into(), 10);
            d.abilities
                .push(("Special Ability".into(), format!("{style} Combat Style")));
            let s = e.evaluate(&d);
            for (index, feat) in feats.iter().enumerate() {
                assert_eq!(
                    s.active_abilities.iter().any(|a| a == feat),
                    index < tier,
                    "{style} {level}: {:?}",
                    s.active_abilities
                );
            }
            d.equipment = vec!["Chainmail".into()];
            let s = e.evaluate(&d);
            assert!(
                feats
                    .iter()
                    .all(|f| !s.active_abilities.iter().any(|a| a == f)),
                "{style} {level} heavy: {:?}",
                s.active_abilities
            );
        }
    }
}

#[test]
fn core_ranger_style_changes_actual_offhand_routine() {
    use pcgen_engine::incarnum::*;
    let e = engine();
    let plan = IncarnumTurn {
        actions: vec![IncarnumAction::FullAttack],
        readied: Default::default(),
        gloves: false,
        dual_wield: true,
        slam_available: false,
        target_feet: 5,
        denied_dex: false,
        flanking: false,
        precision_immune: false,
        target_concealment: false,
        healing_rounds_spent: 0,
        soulchilling_used_this_round: false,
    };
    for (style, armor, offhand) in [
        ("Archery", false, 1),
        ("Two-Weapon Fighting", false, 3),
        ("Two-Weapon Fighting", true, 1),
    ] {
        let mut d = character("Ranger", 11);
        d.abilities
            .push(("Special Ability".into(), format!("{style} Combat Style")));
        if armor {
            d.equipment.push("Chainmail".into());
        }
        let result = e.replay_incarnum_turn(&d, &IncarnumLoadout::default(), &plan);
        assert!(result.errors.is_empty(), "{:?}", result.errors);
        let attacks: Vec<_> = result
            .attacks
            .iter()
            .filter(|a| a.weapon == "Off hand")
            .collect();
        assert_eq!(attacks.len(), offhand, "{style}, armor={armor}");
        assert_eq!(attacks[0].base_bonus, if offhand == 3 { 9 } else { 3 });
    }
}

#[test]
fn core_positive_turning_and_religion_synergy() {
    use pcgen_core::necromancy::AfflictedActor;
    let e = engine();
    let mut d = character("Cleric", 4);
    d.alignment = "NG".into();
    scene(&mut d);
    d.class_play
        .scene
        .encounter
        .combat
        .get_mut("undead")
        .unwrap()
        .hit_dice = 3;
    d.class_play
        .divine
        .necromancy
        .actors
        .insert("undead".into(), AfflictedActor::default());
    let without = e.turn_undead(&d, 1, [6, 6]).unwrap();
    assert!(!without
        .state
        .scene
        .encounter
        .conditions
        .iter()
        .any(|c| c.name == "turned"));
    d.skills.insert("Knowledge (Religion)".into(), 5.0);
    let result = e.turn_undead(&d, 1, [6, 6]).unwrap();
    assert!(result
        .state
        .scene
        .encounter
        .conditions
        .iter()
        .any(|c| c.target == "undead" && c.name == "turned" && c.remaining_seconds == Some(60)));
    assert_eq!(result.state.scene.resources.turning_spent, 1);
    assert!(!result.state.scene.actors["undead"].dead);
    assert!(e.rebuke_undead(&d, 1, [6, 6], &[]).is_err());
    d.class_play
        .scene
        .encounter
        .combat
        .get_mut("undead")
        .unwrap()
        .hit_dice = 2;
    let result = e.turn_undead(&d, 20, [6, 6]).unwrap();
    assert!(result.state.scene.actors["undead"].dead);
    assert_eq!(result.state.scene.health["undead"].current, 0);
    let mut p = character("Paladin", 4);
    scene(&mut p);
    p.class_play
        .scene
        .encounter
        .combat
        .get_mut("undead")
        .unwrap()
        .hit_dice = 1;
    p.class_play
        .divine
        .necromancy
        .actors
        .insert("undead".into(), AfflictedActor::default());
    let result = e.turn_undead(&p, 20, [6, 6]).unwrap();
    assert!(
        !result.state.scene.actors["undead"].dead,
        "effective cleric level is one"
    );
    assert!(result
        .state
        .scene
        .encounter
        .conditions
        .iter()
        .any(|c| c.name == "turned"));
}

#[test]
fn core_turning_ends_only_when_caster_approaches() {
    use pcgen_core::necromancy::AfflictedActor;
    let e = engine();
    let mut d = character("Cleric", 4);
    d.alignment = "NG".into();
    scene(&mut d);
    d.class_play.scene.actors.get_mut("self").unwrap().x = 0;
    d.class_play.scene.actors.get_mut("self").unwrap().y = 0;
    d.class_play.scene.actors.get_mut("undead").unwrap().x = 6;
    d.class_play.scene.actors.get_mut("undead").unwrap().y = 0;
    d.class_play
        .scene
        .encounter
        .combat
        .get_mut("undead")
        .unwrap()
        .hit_dice = 3;
    d.class_play
        .divine
        .necromancy
        .actors
        .insert("undead".into(), AfflictedActor::default());
    d.class_play = e.turn_undead(&d, 20, [6, 6]).unwrap().state;
    let turned = |state: &pcgen_core::class_play::ClassPlay| {
        state
            .scene
            .encounter
            .conditions
            .iter()
            .any(|c| c.name == "turned")
    };
    assert!(turned(&d.class_play));
    let mut caster = d.class_play.scene.actors["self"].clone();
    caster.x = 3; // Still 15 feet away.
    d.class_play = e
        .save_scene_actor(&d, "self", caster.clone())
        .unwrap()
        .state;
    assert!(turned(&d.class_play));
    let mut at_ten_feet = caster.clone();
    at_ten_feet.x = 4;
    assert!(!turned(
        &e.save_scene_actor(&d, "self", at_ten_feet).unwrap().state
    ));
    let mut undead = d.class_play.scene.actors["undead"].clone();
    undead.x = 5; // Undead approaching does not break turning.
    d.class_play = e.save_scene_actor(&d, "undead", undead).unwrap().state;
    assert!(turned(&d.class_play));
    d.class_play = e
        .save_scene_actor(&d, "self", caster.clone())
        .unwrap()
        .state;
    assert!(turned(&d.class_play));
    caster.x = 4; // Caster approaches within ten feet.
    d.class_play = e.save_scene_actor(&d, "self", caster).unwrap().state;
    assert!(!turned(&d.class_play));
}

#[test]
fn core_rogue_sneak_attack_progression_and_eligibility() {
    use pcgen_engine::incarnum::*;
    let e = engine();
    let mut plan = IncarnumTurn {
        actions: vec![IncarnumAction::FullAttack],
        readied: Default::default(),
        gloves: false,
        dual_wield: false,
        slam_available: false,
        target_feet: 5,
        denied_dex: true,
        flanking: false,
        precision_immune: false,
        target_concealment: false,
        healing_rounds_spent: 0,
        soulchilling_used_this_round: false,
    };
    for level in 1..=20 {
        let d = character("Rogue", level);
        let result = e.replay_incarnum_turn(&d, &IncarnumLoadout::default(), &plan);
        assert!(result.errors.is_empty(), "{:?}", result.errors);
        assert!(!result.attacks.is_empty());
        assert!(result
            .attacks
            .iter()
            .all(|a| a.sneak_dice == level.div_ceil(2)));
    }
    let d = character("Rogue", 19);
    for (denied, flank, immune, conceal, expected) in [
        (false, false, false, false, 0),
        (false, true, false, false, 10),
        (true, false, true, false, 0),
        (true, false, false, true, 0),
    ] {
        plan.denied_dex = denied;
        plan.flanking = flank;
        plan.precision_immune = immune;
        plan.target_concealment = conceal;
        let result = e.replay_incarnum_turn(&d, &IncarnumLoadout::default(), &plan);
        assert!(result.errors.is_empty(), "{:?}", result.errors);
        assert!(result.attacks.iter().all(|a| a.sneak_dice == expected));
    }
}

#[test]
fn core_rogue_special_ability_pool_and_improved_evasion() {
    use pcgen_core::class_play::Evasion;
    let e = engine();
    for (level, pool) in [
        (9, 0),
        (10, 1),
        (12, 1),
        (13, 2),
        (15, 2),
        (16, 3),
        (18, 3),
        (19, 4),
        (20, 4),
    ] {
        let mut d = character("Rogue", level);
        scene(&mut d);
        d.class_play
            .scene
            .protections
            .insert("self".into(), Default::default());
        let s = e.evaluate(&d);
        assert_eq!(
            s.ability_pools
                .get("rogue_special_ability")
                .copied()
                .unwrap_or(0),
            pool,
            "level {level}: {:?}",
            s.ability_pools
        );
        d.abilities.push((
            "rogue_special_ability".into(),
            "rogue_special_ability_~_improved_evasion".into(),
        ));
        let s = e.evaluate(&d);
        if level < 10 {
            assert!(!s.is_available(), "early selection must fail");
        } else {
            assert!(s.is_available(), "{:?}", s.diagnostics);
            assert_eq!(
                e.encounter_protections(&d, "self").unwrap().evasion,
                Evasion::Improved
            );
        }
    }
}

#[test]
fn core_rogue_skill_mastery_is_repeatable_but_spends_each_slot() {
    let e = engine();
    for (level, ability, available) in [
        (13, "skill_mastery", true),
        (10, "skill_mastery", false),
        (13, "improved_evasion", false),
    ] {
        let mut d = character("Rogue", level);
        let key = format!("rogue_special_ability_~_{ability}");
        d.abilities = vec![("rogue_special_ability".into(), key.clone()); 2];
        let s = e.evaluate(&d);
        assert_eq!(
            s.is_available(),
            available,
            "{level} {ability}: {:?}",
            s.diagnostics
        );
        assert_eq!(s.ability_pool_usage["rogue_special_ability"].spent, 2);
        if available {
            assert!(s.repeatable_abilities.contains(&key));
        }
    }
}

#[test]
fn core_skill_mastery_choices_and_stressed_weaving() {
    use pcgen_core::magic::ClassActionRequest;
    let e = engine();
    let mut d = character("Rogue", 10);
    d.abilities.push((
        "rogue_special_ability".into(),
        "rogue_special_ability_~_skill_mastery".into(),
    ));
    let mut skills = vec!["Craft (Weaving)".to_string()];
    skills.extend(
        e.pack()
            .skills
            .values()
            .filter(|s| s.name != "Craft (Weaving)")
            .take(7)
            .map(|s| s.name.clone()),
    );
    assert!(e.select_rogue_skill_mastery(&d, 0, &skills).is_err());
    assert!(e.select_rogue_skill_mastery(&d, 2, &skills).is_err());
    assert!(e.select_rogue_skill_mastery(&d, 1, &skills[..7]).is_err());
    let mut duplicate = skills.clone();
    duplicate[1] = duplicate[0].clone();
    assert!(e.select_rogue_skill_mastery(&d, 1, &duplicate).is_err());
    d = e.select_rogue_skill_mastery(&d, 1, &skills).unwrap();
    assert!(e.rogue_skill_mastery_allows_stress(&d, "Craft (Weaving)"));
    let json = serde_json::to_string(&d).unwrap();
    let mut restored: CharacterDraft = serde_json::from_str(&json).unwrap();
    restored.stats.insert("INT".into(), 12);
    assert!(e.rogue_skill_mastery_allows_stress(&restored, "Craft (Weaving)"));
    let mut malformed = restored.clone();
    malformed.skill_mastery.get_mut(&1).unwrap().skills.pop();
    assert!(!e.rogue_skill_mastery_allows_stress(&malformed, "Craft (Weaving)"));
    restored.abilities.clear();
    assert!(!e.rogue_skill_mastery_allows_stress(&restored, "Craft (Weaving)"));
    for n in 1..=6 {
        d.advancement
            .push(AdvancementFrame::single(10 + n, "Warmage", n, 3, 0));
    }
    d.advancement
        .push(AdvancementFrame::single(17, "War Weaver", 1, 3, 0));
    d.skills.insert("Craft (Weaving)".into(), 6.0);
    scene(&mut d);
    let action = ClassActionRequest::WeaveTapestry {
        class_id: "Warmage".into(),
        roll: None,
        threatened: true,
        distracted: true,
        members: vec![],
    };
    assert!(e.class_action(&d, &action).unwrap().success);
    d.skill_mastery.clear();
    assert!(e.class_action(&d, &action).is_err());
}

#[test]
fn core_bardic_knowledge_uses_ranks_and_has_no_automatic_success() {
    use pcgen_engine::bard::BardicKnowledgeRequest;
    let e = engine();
    let mut d = character("Bard", 5);
    let request = BardicKnowledgeRequest {
        die: 10,
        difficulty: 22,
    };
    d.skills.insert("Knowledge (History)".into(), 4.5);
    let before = d.clone();
    let r = e.bardic_knowledge(&d, &request).unwrap();
    assert_eq!(r.total, 20);
    assert!(!r.success);
    assert_eq!(d, before);
    d.skills.insert("Knowledge (History)".into(), 5.0);
    let r = e.bardic_knowledge(&d, &request).unwrap();
    assert_eq!(r.total, 22);
    assert!(r.success);
    assert!(
        !e.bardic_knowledge(
            &d,
            &BardicKnowledgeRequest {
                die: 20,
                difficulty: 40
            }
        )
        .unwrap()
        .success
    );
    assert!(
        e.bardic_knowledge(
            &d,
            &BardicKnowledgeRequest {
                die: 1,
                difficulty: 10
            }
        )
        .unwrap()
        .success
    );
    for die in [0, 21] {
        assert!(e
            .bardic_knowledge(
                &d,
                &BardicKnowledgeRequest {
                    die,
                    difficulty: 10
                }
            )
            .is_err());
    }
    assert!(e
        .bardic_knowledge(&character("Wizard", 5), &request)
        .is_err());
}

#[test]
fn core_wild_empathy_updates_attitudes_atomically() {
    use pcgen_core::social::*;
    let e = engine();
    let mut d = character("Druid", 5);
    d.advancement
        .push(AdvancementFrame::single(6, "Ranger", 1, 3, 0));
    scene(&mut d);
    let actor = d.class_play.scene.actors.get_mut("foe").unwrap();
    actor.creature_type = "animal".into();
    actor.x = 2;
    actor.y = 0;
    let mut request = WildEmpathyRequest {
        class: WildEmpathyClass::Druid,
        target: "foe".into(),
        initial_attitude: Attitude::Unfriendly,
        die: 15,
        mutual_observation: true,
        interaction_seconds: 60,
        timing_source: None,
    };
    let original = d.clone();
    let result = e.wild_empathy(&d, &request).unwrap();
    assert_eq!(d, original);
    assert_eq!(
        result.state.scene.social_attitudes["foe"],
        Attitude::Friendly
    );
    assert_eq!(
        result.state.scene.actors["foe"].allied,
        d.class_play.scene.actors["foe"].allied
    );
    request.die = 13;
    d.skills.insert("Handle Animal".into(), 4.5);
    assert_eq!(
        e.wild_empathy(&d, &request)
            .unwrap()
            .state
            .scene
            .social_attitudes["foe"],
        Attitude::Indifferent
    );
    d.skills.insert("Handle Animal".into(), 5.0);
    assert_eq!(
        e.wild_empathy(&d, &request)
            .unwrap()
            .state
            .scene
            .social_attitudes["foe"],
        Attitude::Friendly
    );
    d.skills.remove("Handle Animal");
    request.die = 15;
    request.class = WildEmpathyClass::Ranger;
    assert_eq!(
        e.wild_empathy(&d, &request)
            .unwrap()
            .state
            .scene
            .social_attitudes["foe"],
        Attitude::Indifferent
    );
    request.class = WildEmpathyClass::Druid;
    d.class_play
        .scene
        .actors
        .get_mut("foe")
        .unwrap()
        .creature_type = "magical_beast".into();
    d.class_play
        .scene
        .encounter
        .combat
        .get_mut("foe")
        .unwrap()
        .intelligence = 2;
    assert_eq!(
        e.wild_empathy(&d, &request)
            .unwrap()
            .state
            .scene
            .social_attitudes["foe"],
        Attitude::Indifferent
    );
    for intelligence in [0, 3] {
        d.class_play
            .scene
            .encounter
            .combat
            .get_mut("foe")
            .unwrap()
            .intelligence = intelligence;
        assert!(e.wild_empathy(&d, &request).is_err());
    }
    d.class_play
        .scene
        .encounter
        .combat
        .get_mut("foe")
        .unwrap()
        .intelligence = 2;
    request.interaction_seconds = 59;
    assert!(e.wild_empathy(&d, &request).is_err());
    request.interaction_seconds = 60;
    request.mutual_observation = false;
    assert!(e.wild_empathy(&d, &request).is_err());
    request.mutual_observation = true;
    d.class_play.scene.actors.get_mut("foe").unwrap().x = 7;
    assert!(e.wild_empathy(&d, &request).is_err());
    d.class_play.scene.actors.get_mut("foe").unwrap().x = 2;
    d.class_play
        .scene
        .social_attitudes
        .insert("foe".into(), Attitude::Helpful);
    assert!(e.wild_empathy(&d, &request).is_err());
}

#[test]
fn core_ranger_endurance_is_a_level_three_bonus_grant() {
    let e = engine();
    for (level, granted) in [(1, false), (2, false), (3, true), (4, true), (20, true)] {
        let d = character("Ranger", level);
        let s = e.evaluate(&d);
        assert!(s.is_available(), "{:?}", s.diagnostics);
        assert_eq!(
            s.active_abilities.iter().any(|a| a == "endurance"),
            granted,
            "level {level}"
        );
        assert!(d.abilities.is_empty());
        assert_eq!(
            s.ability_pool_usage
                .get("feat")
                .map_or(0, |pool| pool.spent),
            0
        );
    }
}

#[test]
fn core_endurance_armor_sleep_preserves_existing_fatigue() {
    let e = engine();
    for (level, armor, fatigued) in [
        (2, "Leather", false),
        (2, "Chainmail", true),
        (3, "Chainmail", false),
        (3, "Full Plate", true),
        (3, "Leather", false),
    ] {
        let mut d = character("Ranger", level);
        scene(&mut d);
        d.equipment.push(armor.into());
        let before = d.clone();
        let r = e.resolve_sleep_in_current_armor(&d).unwrap();
        assert_eq!(
            r.state
                .scene
                .encounter
                .conditions
                .iter()
                .any(|c| c.name == "fatigued"),
            fatigued,
            "{level} {armor}"
        );
        let mut after = d.clone();
        after.class_play = r.state;
        let ended = e.end_ability_encounter(&after).unwrap();
        assert_eq!(
            ended
                .state
                .scene
                .encounter
                .conditions
                .iter()
                .any(|c| c.source == "Sleep in armor"),
            fatigued
        );
        assert_eq!(d, before);
        d.class_play.scene.encounter.fatigued = true;
        let tired = e.resolve_sleep_in_current_armor(&d).unwrap();
        assert!(tired.state.scene.encounter.fatigued);
        d.class_play = tired.state;
        let ended = e.end_ability_encounter(&d).unwrap();
        assert_eq!(
            ended
                .state
                .scene
                .encounter
                .conditions
                .iter()
                .any(|c| c.source == "Sleep in armor"),
            fatigued
        );
    }
}

#[test]
fn core_armor_fatigue_rest_and_exhaustion_are_source_scoped() {
    use pcgen_core::class_play::EncounterCondition;
    let e = engine();
    let mut d = character("Ranger", 2);
    scene(&mut d);
    d.equipment.push("Chainmail".into());
    d.class_play = e.resolve_sleep_in_current_armor(&d).unwrap().state;
    let armor_status = |s: &pcgen_core::class_play::ClassPlay| {
        s.scene
            .encounter
            .conditions
            .iter()
            .find(|c| c.source == "Sleep in armor")
            .map(|c| c.name.clone())
    };
    assert_eq!(
        armor_status(&e.recover_armor_sleep_fatigue(&d, 28799).unwrap().state).as_deref(),
        Some("fatigued")
    );
    assert!(armor_status(&e.recover_armor_sleep_fatigue(&d, 28800).unwrap().state).is_none());
    d.class_play = e.resolve_sleep_in_current_armor(&d).unwrap().state;
    assert_eq!(armor_status(&d.class_play).as_deref(), Some("exhausted"));
    assert!(e.evaluate(&d).active_states.contains(&"Exhausted".into()));
    assert_eq!(
        armor_status(&e.recover_armor_sleep_fatigue(&d, 3599).unwrap().state).as_deref(),
        Some("exhausted")
    );
    assert_eq!(
        armor_status(&e.recover_armor_sleep_fatigue(&d, 3600).unwrap().state).as_deref(),
        Some("fatigued")
    );
    assert!(armor_status(&e.recover_armor_sleep_fatigue(&d, 32400).unwrap().state).is_none());
    d.class_play
        .scene
        .encounter
        .conditions
        .push(EncounterCondition {
            source: "Other effect".into(),
            target: "self".into(),
            name: "fatigued".into(),
            remaining_seconds: None,
            aura_radius_feet: None,
        });
    let before = d.clone();
    let r = e.recover_armor_sleep_fatigue(&d, 32400).unwrap();
    assert!(r
        .state
        .scene
        .encounter
        .conditions
        .iter()
        .any(|c| c.source == "Other effect"));
    assert_eq!(d, before);
    assert!(e.recover_armor_sleep_fatigue(&d, 0).is_err());
}

#[test]
fn core_endurance_environmental_checks_are_conditional() {
    use pcgen_core::environment::*;
    let e = engine();
    for situation in [
        EnduranceSituation::SwimmingNonlethal,
        EnduranceSituation::ContinueRunning,
        EnduranceSituation::ForcedMarchNonlethal,
        EnduranceSituation::HoldBreath,
        EnduranceSituation::StarvationOrThirstNonlethal,
        EnduranceSituation::HeatOrColdNonlethal,
        EnduranceSituation::SuffocationDamage,
    ] {
        let request = EnvironmentalCheckRequest {
            situation,
            die: 10,
            difficulty: 20,
        };
        let before = e
            .resolve_environmental_check(&character("Ranger", 2), &request)
            .unwrap();
        let d = character("Ranger", 3);
        let original = d.clone();
        let after = e.resolve_environmental_check(&d, &request).unwrap();
        assert_eq!(d, original);
        assert_eq!(before.endurance_bonus, 0);
        assert_eq!(after.endurance_bonus, 4);
        assert_eq!(after.total, before.total + 4);
        let one = e
            .resolve_environmental_check(
                &d,
                &EnvironmentalCheckRequest {
                    situation,
                    die: 1,
                    difficulty: 1,
                },
            )
            .unwrap();
        let twenty = e
            .resolve_environmental_check(
                &d,
                &EnvironmentalCheckRequest {
                    situation,
                    die: 20,
                    difficulty: 1000,
                },
            )
            .unwrap();
        assert_eq!(one.success, !one.saving_throw);
        assert_eq!(twenty.success, twenty.saving_throw);
    }
    let d = character("Ranger", 3);
    assert!(e
        .resolve_environmental_check(
            &d,
            &EnvironmentalCheckRequest {
                situation: EnduranceSituation::HoldBreath,
                die: 0,
                difficulty: 10
            }
        )
        .is_err());
    assert!(e
        .resolve_environmental_check(
            &d,
            &EnvironmentalCheckRequest {
                situation: EnduranceSituation::HoldBreath,
                die: 21,
                difficulty: 10
            }
        )
        .is_err());
}

#[test]
fn core_druid_nature_sense_reaches_skill_totals_once() {
    // SRD Druid / Nature Sense: +2 Knowledge (nature) and Survival.
    // Compare identical ranks and scores against another class to isolate the
    // grant, and include unrelated skills to detect a global skill bonus.
    let e = engine();
    let untrained = character("Druid", 1);
    let snapshot = e.evaluate(&untrained);
    assert!(snapshot.is_available());
    assert_eq!(snapshot.skills["Survival"], 7);
    assert!(!snapshot.skills.contains_key("Knowledge (Nature)"));
    assert!(untrained.skills.is_empty());
    for level in [1, 4, 20] {
        let skills = [
            "Knowledge (Nature)",
            "Survival",
            "Listen",
            "Knowledge (Arcana)",
        ];
        let mut druid = character("Druid", level);
        let mut control = character("Cleric", level);
        for skill in skills {
            druid.skills.insert(skill.into(), 1.0);
            control.skills.insert(skill.into(), 1.0);
        }
        let actual = e.evaluate(&druid);
        let baseline = e.evaluate(&control);
        assert!(actual.is_available(), "{:?}", actual.diagnostics);
        assert!(baseline.is_available(), "{:?}", baseline.diagnostics);
        for skill in skills {
            let bonus = if ["Knowledge (Nature)", "Survival"].contains(&skill) {
                2
            } else {
                0
            };
            assert_eq!(
                actual.skills[skill] - baseline.skills[skill],
                bonus,
                "{skill}, level {level}"
            );
        }
    }
}

#[test]
fn core_resist_natures_lure_uses_frozen_sla_origin() {
    use pcgen_core::{class_play::*, magic::*};
    let e = engine();
    for (level, creature, sla, expected) in [
        (3, "Fey", true, false),
        (4, "Fey", true, true),
        (4, "Humanoid", true, false),
        (4, "Fey", false, false),
    ] {
        let mut d = character("Druid", level);
        scene(&mut d);
        d.class_play
            .scene
            .actors
            .get_mut("foe")
            .unwrap()
            .creature_type = creature.into();
        d.class_play
            .scene
            .protections
            .insert("self".into(), Protections::default());
        let mut state = d.class_play.clone();
        let key = if sla {
            e.record_spell_like_effect(&d, &mut state, "foe", "Hold Person", 3, 14)
                .unwrap()
        } else {
            e.record_spell_effect(
                &d,
                &mut state,
                pcgen_engine::spell_defenses::recording::SpellEffectRecord {
                    spell: "Hold Person",
                    cl: 3,
                    dc: 14,
                    damage: None,
                    use_feats: false,
                    metamagic: &[],
                },
            )
            .unwrap()
        };
        // Altering the actor after creation must not change the recorded origin.
        state.scene.actors.get_mut("foe").unwrap().creature_type = "Dragon".into();
        let origin = state.scene.cast_effects[&key].origin.clone();
        d.class_play = state;
        for save in [SaveKind::Fortitude, SaveKind::Reflex, SaveKind::Will] {
            assert_eq!(
                e.resist_natures_lure_bonus(&d, "self", &origin, save)
                    .unwrap(),
                if expected { 4 } else { 0 },
                "level {level}, {creature}, SLA {sla}; {:?}",
                e.evaluate(&d).active_abilities
            );
        }
        assert_eq!(
            e.resist_natures_lure_bonus(&d, "foe", &origin, SaveKind::Will)
                .unwrap(),
            0
        );
        assert_eq!(
            e.resist_natures_lure_bonus(&d, "self", &origin, SaveKind::None)
                .unwrap(),
            0
        );
        let cast = d.class_play.scene.cast_effects.get_mut(&key).unwrap();
        cast.defense = Some(SpellDefenseRule {
            save: SaveKind::Will,
            on_save: SaveEffect::Negates,
            harmless: false,
            spell_resistance: false,
        });
        cast.hit_point_damage = Some(false);
        let result = e
            .resolve_spell_defenses(
                &d,
                &key,
                &DefenseRequest {
                    target: "self".into(),
                    save_roll: Some(10),
                    ..Default::default()
                },
            )
            .unwrap();
        assert_eq!(
            result.state.scene.cast_effects[&key]
                .resolved
                .values()
                .next()
                .unwrap()
                .saved,
            Some(expected)
        );
    }
}
