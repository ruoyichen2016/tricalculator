//! One focused cross-class matrix. Numeric substitution does not certify prestige entry legality.
use pcgen_core::{magic::CastRequest, AdvancementFrame, DraftSpell};
use pcgen_engine::{CharacterDraft, Engine};
use std::{path::Path, sync::OnceLock};
fn engine() -> &'static Engine {
    static E: OnceLock<Engine> = OnceLock::new();
    E.get_or_init(|| {
        Engine::new(
            pcgen_import::native::compile_database(
                Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("../../data/rules/rainbow-warweaver.rules.json")
                    .as_path(),
            )
            .unwrap(),
        )
    })
}
fn character(class: &str, level: u32) -> CharacterDraft {
    let mut d = CharacterDraft {
        race_id: "Human".into(),
        alignment: if ["Monk", "Paladin"].contains(&class) {
            "LG"
        } else {
            "TN"
        }
        .into(),
        stats: ["STR", "DEX", "CON", "INT", "WIS", "CHA"]
            .map(|s| (s.into(), 20))
            .into_iter()
            .collect(),
        ..Default::default()
    };
    for n in 1..=level {
        d.advancement
            .push(AdvancementFrame::single(n, class, n, 3, 0));
    }
    d
}
fn request(class: &str, spell: &str) -> CastRequest {
    CastRequest {
        class_id: class.into(),
        spell: spell.into(),
        ..Default::default()
    }
}
fn prepared(d: &mut CharacterDraft, class: &str, spell: &str, n: u32) {
    d.spells.push(DraftSpell {
        name: spell.into(),
        class_id: Some(class.into()),
        level: 1,
        times_memorized: n,
        book: Some("Prepared".into()),
    });
}
#[test]
#[cfg_attr(
    not(pcgen_testdata),
    ignore = "requires ../raw/pcgen-master PCGen data"
)]
fn core_class_source_table_numeric_audit() {
    // Revised SRD class tables, levels 1-20; explicit sequences are independent
    // of the LST import and the engine's progression formula implementation.
    let full = [
        1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20,
    ];
    let medium = [
        0, 1, 2, 3, 3, 4, 5, 6, 6, 7, 8, 9, 9, 10, 11, 12, 12, 13, 14, 15,
    ];
    let half = [0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10];
    let good = [
        2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12,
    ];
    let poor = [0, 0, 1, 1, 1, 2, 2, 2, 3, 3, 3, 4, 4, 4, 5, 5, 5, 6, 6, 6];
    let e = engine();
    for (class, hd, skills, bab, saves) in [
        ("Barbarian", "12", 4, &full, [&good, &poor, &poor]),
        ("Bard", "6", 6, &medium, [&poor, &good, &good]),
        ("Cleric", "8", 2, &medium, [&good, &poor, &good]),
        ("Druid", "8", 4, &medium, [&good, &poor, &good]),
        ("Fighter", "10", 2, &full, [&good, &poor, &poor]),
        ("Monk", "8", 4, &medium, [&good, &good, &good]),
        ("Paladin", "10", 2, &full, [&good, &poor, &poor]),
        ("Ranger", "8", 6, &full, [&good, &good, &poor]),
        ("Rogue", "6", 8, &medium, [&poor, &good, &poor]),
        ("Sorcerer", "4", 2, &half, [&poor, &poor, &good]),
        ("Wizard", "4", 2, &half, [&poor, &poor, &good]),
    ] {
        assert_eq!(e.pack.classes[class].hit_die, format!("d{hd}"), "{class}");
        assert_eq!(
            e.pack.classes[class].skill_points_per_level, skills,
            "{class}"
        );
        for level in 1..=20 {
            let mut d = character(class, level);
            // Remove ability modifiers (including Divine Grace) from table comparisons.
            d.stats.values_mut().for_each(|score| *score = 10);
            let s = e.evaluate(&d);
            let i = level as usize - 1;
            assert_eq!(s.base_attack_bonus, bab[i], "{class} {level} BAB");
            for (save, expected) in ["Fortitude", "Reflex", "Will"].into_iter().zip(saves) {
                assert_eq!(s.saves[save], expected[i], "{class} {level} {save}");
            }
        }
    }
}
#[test]
#[cfg_attr(
    not(pcgen_testdata),
    ignore = "requires ../raw/pcgen-master PCGen data"
)]
fn class_matrix_and_fixed_list_replacements() {
    let e = engine();
    let core = [
        ("Barbarian", 20),
        ("Bard", 15),
        ("Cleric", 15),
        ("Druid", 15),
        ("Fighter", 20),
        ("Monk", 15),
        ("Paladin", 20),
        ("Ranger", 20),
        ("Rogue", 15),
        ("Sorcerer", 10),
        ("Wizard", 10),
    ];
    for (class, bab20) in core {
        let definition = &e.pack.classes[class];
        if definition.spellcasting_ability.is_some() {
            assert_eq!(
                definition.spell_power,
                if ["Bard", "Sorcerer", "Wizard"].contains(&class) {
                    pcgen_core::SpellPowerType::Arcane
                } else {
                    pcgen_core::SpellPowerType::Divine
                },
                "{class} magic source"
            );
        }
        assert_eq!(definition.requires_spellbook, class == "Wizard");
        for level in [1, 20] {
            let d = character(class, level);
            let s = e.evaluate(&d);
            assert!(s.is_available(), "{class} {level}: {:?}", s.diagnostics);
            assert_eq!(s.hit_points, 8 * level as i32, "{class} HP");
            if level == 20 {
                assert_eq!(s.base_attack_bonus, bab20, "{class} BAB");
                match class {
                    "Barbarian" => {
                        assert_eq!(s.variables["RageTimes"], 6);
                        assert_eq!(s.variables["RageConBonus"], 8);
                    }
                    "Rogue" => assert_eq!(s.variables["SneakAttackDice"], 10),
                    "Druid" => {
                        assert_eq!(s.variables["WildShapeTimes"], 6);
                        assert_eq!(s.variables["WildShapeElementalTimes"], 3);
                    }
                    "Fighter" => assert_eq!(s.ability_pools["fighter_feat"], 11),
                    _ => {}
                }
            }
            if ["Paladin", "Ranger"].contains(&class) {
                assert_eq!(
                    s.caster_levels[class],
                    if level < 4 { 0 } else { level as i32 / 2 }
                );
            }
        }
    }
    for class in ["Warmage", "Beguiler", "Dread Necromancer"] {
        let d = character(class, 20);
        let catalog = e.spell_catalog(&d, class).unwrap();
        assert!(catalog.iter().all(|s| s.known), "{class}");
        assert!(catalog.iter().any(|s| s.level == 9), "{class}");
        if class == "Dread Necromancer" {
            assert!(!catalog.iter().any(|s| s.level == 0));
            assert_eq!(catalog.len(), 84);
        }
        if class == "Beguiler" {
            assert_eq!(catalog.len(), 111);
        }
    }
    let mut beg = character("Beguiler", 3);
    beg.choices
        .insert("Beguiler.AdvancedLearning.3".into(), "Magic Aura".into());
    assert!(e
        .spell_catalog(&beg, "Beguiler")
        .unwrap()
        .iter()
        .any(|s| s.spell == "Magic Aura" && s.known));
    beg.choices
        .insert("Beguiler.AdvancedLearning.3".into(), "Magic Missile".into());
    assert!(e.spell_catalog(&beg, "Beguiler").is_err());
    let mut dn = character("Dread Necromancer", 4);
    dn.choices.insert(
        "Dread Necromancer.AdvancedLearning.4".into(),
        "Deathwatch".into(),
    );
    assert!(e
        .spell_catalog(&dn, "Dread Necromancer")
        .unwrap()
        .iter()
        .any(|s| s.spell == "Deathwatch" && s.known));
    let dn = character("Dread Necromancer", 17);
    assert_eq!(
        e.evaluate(&dn).turning.unwrap().mode,
        pcgen_engine::snapshot::TurningMode::Rebuke
    );
    let features = e.class_feature_values(&dn).unwrap();
    assert_eq!(
        features
            .iter()
            .find(|f| f.name == "Enervating Touch")
            .unwrap()
            .daily_uses,
        Some(17)
    );
    assert_eq!(
        features
            .iter()
            .find(|f| f.name == "Lich Body")
            .unwrap()
            .values["damage_reduction"],
        8
    );
    let key = "Dread Necromancer: Negative Energy Burst";
    let dn = character("Dread Necromancer", 3);
    assert_eq!(
        e.class_resources(&dn)
            .unwrap()
            .into_iter()
            .find(|r| r.key == key)
            .unwrap()
            .allowance,
        1
    );
    // Swap only the advancing base track; no Warmage name or stat assumptions should survive.
    for track in ["Beguiler", "Dread Necromancer"] {
        let mut d = character(track, 1);
        for (class, count) in [
            ("Rainbow Servant", 10),
            ("Sacred Exorcist", 1),
            ("War Weaver", 5),
            ("Incantatrix", 3),
        ] {
            for n in 1..=count {
                let mut frame = AdvancementFrame::single(d.total_level() + 1, class, n, 3, 0);
                if e.pack.classes[class]
                    .level_spellcaster_advance
                    .contains_key(&n)
                {
                    frame.lanes[0].advances.push(track.into());
                }
                d.advancement.push(frame);
            }
        }
        d.choices
            .insert("Incantatrix.FocusedStudies".into(), "Evocation".into());
        let s = e.evaluate(&d);
        assert!(s.is_available(), "{track}: {:?}", s.diagnostics);
        assert_eq!(s.caster_levels[track], 19);
        assert!(e
            .spell_catalog(&d, track)
            .unwrap()
            .iter()
            .any(|s| s.spell == "Heal"
                && s.known
                && s.power == pcgen_core::SpellPowerType::Divine));
    }
}
#[test]
#[cfg_attr(
    not(pcgen_testdata),
    ignore = "requires ../raw/pcgen-master PCGen data"
)]
fn casting_modes_zero_base_slots_and_cloaked_casting() {
    let e = engine();
    for (class, spell) in [("Paladin", "Bless Weapon"), ("Ranger", "Entangle")] {
        let mut d = character(class, 4);
        prepared(&mut d, class, spell, 1);
        let r = e.cast_preview(&d, &request(class, spell)).unwrap();
        assert_eq!(r.caster_level, 2);
        d.class_play = e.cast_and_record(&d, &request(class, spell)).unwrap().state;
        assert!(
            e.cast_and_record(&d, &request(class, spell)).is_err(),
            "prepared copy spent"
        );
    }
    let mut bard = character("Bard", 2);
    prepared(&mut bard, "Bard", "Charm Person", 0);
    assert!(
        e.cast_preview(&bard, &request("Bard", "Charm Person"))
            .is_ok(),
        "bonus-only acquired slot"
    );
    let cleric = character("Cleric", 1);
    assert!(e
        .spell_catalog(&cleric, "Cleric")
        .unwrap()
        .iter()
        .any(|s| s.spell == "Bless" && s.known));
    assert!(
        e.cast_preview(&cleric, &request("Cleric", "Bless"))
            .is_err(),
        "must prepare"
    );
    let sorcerer = character("Sorcerer", 1);
    assert!(e
        .spell_catalog(&sorcerer, "Sorcerer")
        .unwrap()
        .iter()
        .all(|s| !s.known));
    for level in [2, 8, 14, 20] {
        let beg = character("Beguiler", level);
        let mut r = request("Beguiler", "Color Spray");
        let normal = e.cast_preview(&beg, &r).unwrap();
        r.target_denied_dex = true;
        let cloaked = e.cast_preview(&beg, &r).unwrap();
        assert_eq!(
            cloaked.save_dc - normal.save_dc,
            if level >= 14 { 2 } else { 1 }
        );
        assert_eq!(cloaked.penetration_bonus, if level >= 8 { 2 } else { 0 });
        assert_eq!(cloaked.bypass_sr, level == 20);
    }
    let beg = character("Beguiler", 5);
    let mut r = request("Beguiler", "Color Spray");
    r.metamagic = vec![pcgen_core::magic::SpellRule::Silent];
    assert!(
        e.cast_preview(&beg, &r).is_ok(),
        "automatic Silent Spell bonus feat"
    );
}

fn scene(d: &mut CharacterDraft) {
    use pcgen_core::class_play::*;
    for (id, body, x, allied) in [
        ("self", TargetBody::Living, 0, true),
        ("foe", TargetBody::Living, 1, false),
        ("undead", TargetBody::Undead, -1, true),
    ] {
        d.class_play.actors.insert(
            id.into(),
            SceneActor {
                body,
                creature_type: if body == TargetBody::Undead {
                    "undead"
                } else {
                    "humanoid"
                }
                .into(),
                dead: false,
                allied,
                willing: allied,
                unconscious: false,
                x,
                y: 0,
                space: 1,
                touch_reach_feet: 5,
                path: TargetPath::Clear,
            },
        );
        d.class_play.health.insert(
            id.into(),
            HitPoints {
                maximum: 100,
                current: 60,
                temporary: 0,
                stable: true,
            },
        );
        d.class_play.defenses.insert(
            id.into(),
            SpellDefenses {
                fortitude: 0,
                reflex: 0,
                will: 0,
                spell_resistance: 0,
            },
        );
        d.class_play.encounter.combat.insert(
            id.into(),
            CombatFacts {
                fear_immune: false,
                touch_ac: 10,
                hit_dice: 20,
                intelligence: 10,
                sense_motive: 0,
                base_attack_bonus: 0,
            },
        );
    }
}
#[test]
#[cfg_attr(
    not(pcgen_testdata),
    ignore = "requires ../raw/pcgen-master PCGen data"
)]
fn phb2_source_rules_and_daunting_duration_ruling() {
    use pcgen_core::class_play::{FeatureDurationRuling, FeatureRequest};
    use pcgen_core::tactics::TacticalFacts;
    let e = engine();
    assert!(
        e.pack.classes["Dragon Shaman"]
            .class_skills
            .contains(&"Knowledge (Arcana)".into()),
        "PHB II errata p.1"
    );
    // PHB II table 1-2: aura learning stops at seven, not seven choices per level.
    let known = [3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7];
    for level in 1..=20 {
        let mut d = character("Dragon Shaman", level);
        d.alignment = "LG".into();
        d.choices
            .insert("Dragon Shaman.Totem".into(), "Gold".into());
        let features = e.class_feature_values(&d).unwrap();
        let aura = features.iter().find(|f| f.name == "Draconic Aura").unwrap();
        assert_eq!(aura.values["auras_known"], known[level as usize - 1]);
        if level >= 11 {
            let touch = features
                .iter()
                .find(|f| f.name == "Touch of Vitality (Remove Conditions)")
                .unwrap();
            assert_eq!(touch.values["ability_damage_point_cost"], 5);
            assert_eq!(touch.values["stunned_cost"], 10);
            assert_eq!(touch.values["negative_level_cost"], 20);
            assert!(
                touch.resolution.is_none(),
                "recording costs is not a resolver"
            );
        }
    }
    let mut d = character("Knight", 12);
    d.alignment = "LG".into();
    d.skills.insert("Ride".into(), 1.0);
    scene(&mut d);
    // Daunting affects eligible creatures, including allies; Mettle says enemies.
    let mut ally = d.class_play.actors["foe"].clone();
    ally.allied = true;
    d.class_play.actors.insert("ally".into(), ally);
    d.class_play
        .encounter
        .combat
        .insert("ally".into(), d.class_play.encounter.combat["foe"].clone());
    d.class_play
        .defenses
        .insert("ally".into(), d.class_play.defenses["foe"].clone());
    d.class_play
        .health
        .insert("ally".into(), d.class_play.health["foe"].clone());
    for target in ["foe", "ally", "undead"] {
        d.class_play = e
            .save_tactical_facts(
                &d,
                target,
                TacticalFacts {
                    armor_class: 10,
                    challenge_rating: 1.0,
                    language: true,
                    hears: true,
                    fled: false,
                },
            )
            .unwrap()
            .state;
    }
    let mut r = FeatureRequest {
        class_id: "Knight".into(),
        feature: "Daunting Challenge".into(),
        saves: [("foe".into(), 1), ("ally".into(), 1)].into(),
        ..Default::default()
    };
    let before = d.class_play.clone();
    assert!(e
        .resolve_class_feature(&d, &r)
        .unwrap_err()
        .contains("duration ruling"));
    for (rounds, reason) in [(0, "Table ruling"), (3, " "), (u32::MAX, "Table ruling")] {
        r.duration_ruling = Some(FeatureDurationRuling {
            rounds,
            reason: reason.into(),
        });
        assert!(e.resolve_class_feature(&d, &r).is_err());
        assert_eq!(
            d.class_play, before,
            "invalid rulings must not spend resources"
        );
    }
    r.duration_ruling = Some(FeatureDurationRuling {
        rounds: 3,
        reason: "DM sets this encounter's duration".into(),
    });
    let result = e.resolve_class_feature(&d, &r).unwrap();
    let shaken = result
        .state
        .encounter
        .conditions
        .iter()
        .find(|c| c.target == "foe" && c.name == "shaken")
        .unwrap();
    assert_eq!(shaken.remaining_seconds, Some(18));
    assert!(result
        .state
        .encounter
        .conditions
        .iter()
        .any(|c| c.target == "ally"));
    assert!(!result
        .state
        .encounter
        .conditions
        .iter()
        .any(|c| c.target == "undead"));
    assert_eq!(
        result.state.resources.daily["Knight: Knight's Challenge"],
        1
    );
}
#[test]
#[cfg_attr(
    not(pcgen_testdata),
    ignore = "requires ../raw/pcgen-master PCGen data"
)]
fn executable_single_class_actions_are_atomic() {
    use pcgen_core::class_play::*;
    let e = engine();
    let mut dn = character("Dread Necromancer", 3);
    scene(&mut dn);
    let mut burst = FeatureRequest {
        class_id: "Dread Necromancer".into(),
        feature: "Negative Energy Burst".into(),
        damage_roll: Some(9),
        ..Default::default()
    };
    let before = dn.class_play.clone();
    assert!(e.resolve_class_feature(&dn, &burst).is_err());
    assert_eq!(dn.class_play, before);
    burst.saves.insert("foe".into(), 1);
    burst.saves.insert("self".into(), 20);
    dn.class_play = e.resolve_class_feature(&dn, &burst).unwrap().state;
    assert_eq!(dn.class_play.health["foe"].current, 51);
    assert_eq!(dn.class_play.health["undead"].current, 69);
    assert_eq!(dn.class_play.health["self"].current, 56);
    assert!(e.resolve_class_feature(&dn, &burst).is_err());
    let mut dn = character("Dread Necromancer", 4);
    scene(&mut dn);
    let mut touch = FeatureRequest {
        class_id: "Dread Necromancer".into(),
        feature: "Charnel Touch".into(),
        target: "undead".into(),
        ..Default::default()
    };
    dn.class_play = e.resolve_class_feature(&dn, &touch).unwrap().state;
    assert_eq!(dn.class_play.health["undead"].current, 62);
    assert!(e.resolve_class_feature(&dn, &touch).is_err());
    dn.class_play = e.advance_ability_time(&dn, 6).unwrap().state;
    touch.target = "foe".into();
    touch.roll = Some(20);
    touch.damage_roll = Some(9);
    dn.class_play = e.resolve_class_feature(&dn, &touch).unwrap().state;
    assert_eq!(dn.class_play.health["foe"].current, 51);
    let mut dn = character("Dread Necromancer", 5);
    scene(&mut dn);
    let mut aura = FeatureRequest {
        class_id: "Dread Necromancer".into(),
        feature: "Fear Aura".into(),
        saves: std::collections::BTreeMap::from([("foe".into(), 20)]),
        ..Default::default()
    };
    dn.class_play = e.resolve_class_feature(&dn, &aura).unwrap().state;
    aura.saves.clear();
    assert!(e.resolve_class_feature(&dn, &aura).is_ok());
    dn.class_play = e.advance_ability_time(&dn, 86400).unwrap().state;
    aura.saves.insert("foe".into(), 1);
    dn.class_play = e.resolve_class_feature(&dn, &aura).unwrap().state;
    assert!(dn
        .class_play
        .encounter
        .conditions
        .iter()
        .any(|c| c.target == "foe" && c.name == "shaken"));
    for (class, level, feature, budget) in [
        ("Paladin", 2, "Lay on Hands", 10),
        ("Monk", 7, "Wholeness of Body", 14),
        ("Dragon Shaman", 6, "Touch of Vitality", 60),
    ] {
        let mut d = character(class, level);
        if class == "Dragon Shaman" {
            d.alignment = "NG".into();
            d.choices
                .insert("Dragon Shaman.Totem".into(), "Gold".into());
        }
        scene(&mut d);
        let r = FeatureRequest {
            class_id: class.into(),
            feature: feature.into(),
            target: "self".into(),
            amount: budget,
            ..Default::default()
        };
        d.class_play = e.resolve_class_feature(&d, &r).unwrap().state;
        assert_eq!(
            d.class_play.health["self"].current,
            100.min(60 + i64::from(budget))
        );
        assert!(e.resolve_class_feature(&d, &r).is_err());
    }
    let mut rage = character("Barbarian", 11);
    scene(&mut rage);
    let base = e.evaluate(&rage);
    let r = FeatureRequest {
        class_id: "Barbarian".into(),
        feature: "Rage".into(),
        ..Default::default()
    };
    rage.class_play = e.resolve_class_feature(&rage, &r).unwrap().state;
    let active = e.evaluate(&rage);
    assert!(active.is_available(), "{:?}", active.diagnostics);
    assert_eq!(active.stats["STR"], 26);
    assert_eq!(active.stats["CON"], 26);
    assert_eq!(active.hit_points, base.hit_points + 33);
    assert_eq!(active.armor_class, base.armor_class - 2);
    assert_eq!(active.saves["Will"], base.saves["Will"] + 3);
    assert_eq!(rage.class_play.health["self"].current, 93);
    rage.class_play = e.end_rage(&rage).unwrap().state;
    assert_eq!(rage.class_play.health["self"].current, 60);
    assert_eq!(e.evaluate(&rage).stats["STR"], 18);
    assert!(e.resolve_class_feature(&rage, &r).is_err());
    rage.class_play = e.end_ability_encounter(&rage).unwrap().state;
    assert_eq!(e.evaluate(&rage).stats["STR"], 20);
    let mut beg = character("Beguiler", 2);
    scene(&mut beg);
    let feint = FeatureRequest {
        class_id: "Beguiler".into(),
        feature: "Surprise Casting".into(),
        target: "foe".into(),
        roll: Some(20),
        opposed_roll: Some(1),
        ..Default::default()
    };
    beg.class_play = e.resolve_class_feature(&beg, &feint).unwrap().state;
    let mut cast = request("Beguiler", "Color Spray");
    cast.target = Some("foe".into());
    assert_eq!(e.cast_preview(&beg, &cast).unwrap().save_dc, 17);
    beg.class_play = e.cast_and_record(&beg, &cast).unwrap().state;
    assert!(beg.class_play.encounter.feints.is_empty());
}
#[test]
#[cfg_attr(
    not(pcgen_testdata),
    ignore = "requires ../raw/pcgen-master PCGen data"
)]
fn phb2_classes_and_prestige_entry_use_shared_rules() {
    use pcgen_core::magic::{ArmorContext, ArmorWeight, ShieldWeight};
    let e = engine();
    for (class, bab) in [("Dragon Shaman", 15), ("Duskblade", 20), ("Knight", 20)] {
        let mut d = character(class, 20);
        d.alignment = "LG".into();
        if class == "Dragon Shaman" {
            d.choices
                .insert("Dragon Shaman.Totem".into(), "Gold".into());
        }
        if class == "Knight" {
            d.skills.insert("Ride".into(), 1.0);
        }
        let s = e.evaluate(&d);
        assert!(s.is_available(), "{class}: {:?}", s.diagnostics);
        assert_eq!(s.base_attack_bonus, bab);
        let m = e
            .pack
            .entities
            .iter()
            .find(|r| r.name == class && r.metadata.class_magic.is_some())
            .unwrap()
            .metadata
            .class_magic
            .as_ref()
            .unwrap();
        assert_eq!(m.progression.len(), 20);
    }
    let mut knight = character("Knight", 5);
    knight.alignment = "LG".into();
    knight.skills.insert("Ride".into(), 1.0);
    knight
        .abilities
        .push(("knight_bonus_feat".into(), "Iron Will".into()));
    let k = e.evaluate(&knight);
    assert!(k.is_available(), "{:?}", k.diagnostics);
    assert_eq!(k.ability_pool_usage["knight_bonus_feat"].spent, 1);
    knight.abilities[0].1 = "Heighten Spell".into();
    assert!(!e.evaluate(&knight).is_available());
    let mut dusk = character("Duskblade", 7);
    dusk.spells.push(DraftSpell {
        name: "Color Spray".into(),
        class_id: Some("Duskblade".into()),
        level: 1,
        times_memorized: 0,
        book: None,
    });
    assert_eq!(
        e.spell_catalog(&character("Duskblade", 20), "Duskblade")
            .unwrap()
            .len(),
        71
    );
    assert_eq!(
        e.spell_catalog(&dusk, "Duskblade")
            .unwrap()
            .iter()
            .filter(|s| s.known)
            .count(),
        1
    );
    let mut cast = request("Duskblade", "Color Spray");
    cast.quick_cast = true;
    cast.armor = Some(ArmorContext {
        armor: ArmorWeight::Medium,
        shield: ShieldWeight::Heavy,
        armor_failure: 30,
        shield_failure: 15,
    });
    let preview = e.cast_preview(&dusk, &cast).unwrap();
    assert_eq!(preview.arcane_failure_percent, Some(0));
    assert!(preview.casting_time_note.contains("Quick Cast"));
    dusk.class_play = e.cast_and_record(&dusk, &cast).unwrap().state;
    assert!(e.cast_and_record(&dusk, &cast).is_err());
    for (track, spell) in [
        ("Beguiler", "Color Spray"),
        ("Dread Necromancer", "Chill Touch"),
    ] {
        let mut d = character(track, 1);
        d.skills.insert("Knowledge (Arcana)".into(), 4.0);
        d.active_states.push("visited_couatl_temple".into());
        d.abilities = [
            "Heighten Spell",
            "Earth Sense",
            "Earth Spell",
            "Versatile Spellcaster",
        ]
        .map(|n| ("FEAT".into(), n.into()))
        .into();
        d.abilities.extend([
            ("Flaw".into(), "Inattentive".into()),
            ("Flaw".into(), "Poor Reflexes".into()),
        ]);
        let mut proof = request(track, spell);
        proof.heighten_to = Some(2);
        proof.earth = true;
        proof.versatile = true;
        proof.on_stone_or_unworked_earth = true;
        assert!(
            e.class_entry(&d, "Rainbow Servant", Some(&proof)).is_err(),
            "strict RAW cannot use a nonexistent higher slot"
        );
        proof.earth_uses_virtual_slot = true;
        let report = e.class_entry(&d, "Rainbow Servant", Some(&proof)).unwrap();
        assert!(report.requirements_met && report.conditional && !report.qualified);
        d.skills.insert("Knowledge (Arcana)".into(), 100.0);
        assert!(
            !e.class_entry(&d, "Rainbow Servant", Some(&proof))
                .unwrap()
                .requirements_met
        );
        let mut normal = character(track, 6);
        normal.skills.insert("Knowledge (Arcana)".into(), 4.0);
        normal.active_states.push("visited_couatl_temple".into());
        assert!(
            e.class_entry(&normal, "Rainbow Servant", None)
                .unwrap()
                .qualified
        );
        normal.active_states.clear();
        assert!(
            !e.class_entry(&normal, "Rainbow Servant", None)
                .unwrap()
                .qualified
        );
    }
}

#[test]
#[cfg_attr(
    not(pcgen_testdata),
    ignore = "requires ../raw/pcgen-master PCGen data"
)]
fn single_class_raw_necromancy_persistent_afflictions_and_atomic_touch() {
    use pcgen_core::{class_play::*, necromancy::*};
    let e = engine();
    let mut d = character("Dread Necromancer", 12);
    scene(&mut d);
    for target in ["self", "foe", "undead"] {
        let actor = AfflictedActor {
            scores: d.stats.clone(),
            ..Default::default()
        };
        d.class_play = e.save_affliction_actor(&d, target, actor).unwrap().state;
    }
    d.class_play = e
        .arm_necromantic_touch(&d, Some("Filth Fever"), 1)
        .unwrap()
        .state;
    d.class_play = e.arm_necromantic_touch(&d, None, 2).unwrap().state;
    assert_eq!(
        d.class_play
            .resources
            .daily
            .get("Dread Necromancer: Enervating Touch")
            .copied()
            .unwrap_or(0),
        0
    );
    let mut r = FeatureRequest {
        class_id: "Dread Necromancer".into(),
        feature: "Charnel Touch".into(),
        target: "foe".into(),
        roll: Some(1),
        damage_roll: Some(4),
        affliction: AfflictionRolls {
            save: Some(1),
            damage: [("DEX".into(), 3), ("CON".into(), 3)].into(),
            ..Default::default()
        },
        ..Default::default()
    };
    d.class_play = e.resolve_class_feature(&d, &r).unwrap().state;
    assert!(d.class_play.necromancy.armed_disease.is_some());
    d.class_play = e.advance_ability_time(&d, 6).unwrap().state;
    r.roll = Some(20);
    let before = d.clone();
    r.affliction.damage.remove("CON");
    assert!(e.resolve_class_feature(&d, &r).is_err());
    assert_eq!(d, before, "failed transition is atomic");
    r.affliction.damage.insert("CON".into(), 3);
    d.class_play = e.resolve_class_feature(&d, &r).unwrap().state;
    assert_eq!(d.class_play.necromancy.diseases.len(), 1);
    assert_eq!(d.class_play.necromancy.diseases[0].rule.dc, 12);
    assert_eq!(d.class_play.necromancy.negative_levels.len(), 2);
    assert_eq!(
        d.class_play.resources.daily["Dread Necromancer: Enervating Touch"],
        2
    );
    assert_eq!(
        d.class_play.health["foe"].maximum, 50,
        "CON modifier loss: 40 HP; negative levels: 10 HP"
    );
    d.class_play = e.end_ability_encounter(&d).unwrap().state;
    assert_eq!(d.class_play.necromancy.diseases.len(), 1);
    assert!(e
        .resolve_disease_day(
            &d,
            0,
            &AfflictionRolls {
                save: Some(20),
                ..Default::default()
            }
        )
        .is_err());
    for _ in 0..2 {
        d.class_play = e.advance_ability_time(&d, 86400).unwrap().state;
        d.class_play = e
            .resolve_disease_day(
                &d,
                0,
                &AfflictionRolls {
                    save: Some(20),
                    ..Default::default()
                },
            )
            .unwrap()
            .state;
    }
    assert!(d.class_play.necromancy.diseases.is_empty());
    assert_eq!(
        d.class_play.necromancy.actors["foe"].damage["CON"], 3,
        "cure does not heal ability damage"
    );
    let (next, _) = e
        .resolve_negative_level(&d, 0, 20, &Default::default(), None, None, None)
        .unwrap();
    d = next;
    assert_eq!(d.class_play.necromancy.negative_levels.len(), 1);
    assert_eq!(d.class_play.health["foe"].maximum, 55);
}
#[test]
#[cfg_attr(
    not(pcgen_testdata),
    ignore = "requires ../raw/pcgen-master PCGen data"
)]
fn single_class_raw_necromancy_control_pools_creation_and_lich_rerolls() {
    use pcgen_core::{class_play::*, necromancy::*};
    let e = engine();
    let mut d = character("Dread Necromancer", 20);
    scene(&mut d);
    for target in ["self", "foe", "undead"] {
        d.class_play = e
            .save_affliction_actor(
                &d,
                target,
                AfflictedActor {
                    scores: d.stats.clone(),
                    ..Default::default()
                },
            )
            .unwrap()
            .state;
    }
    d.class_play
        .encounter
        .combat
        .get_mut("undead")
        .unwrap()
        .hit_dice = 2;
    d.class_play = e.rebuke_undead(&d, 20, [6, 6], &[]).unwrap().state;
    assert_eq!(d.class_play.necromancy.commands["undead"], 2);
    assert_eq!(d.class_play.resources.turning_spent, 1);
    let r = UndeadSpellRequest {
        cast: request("Dread Necromancer", "Control Undead"),
        targets: vec!["undead".into()],
        saves: [("undead".into(), 1)].into(),
        ..Default::default()
    };
    d.class_play = e.resolve_undead_spell(&d, &r).unwrap().state;
    assert_eq!(
        d.class_play.necromancy.spell_bonds["undead"].expires,
        Some(1200)
    );
    d.class_play.actors.get_mut("foe").unwrap().dead = true;
    let r = UndeadSpellRequest {
        cast: request("Dread Necromancer", "Animate Dead"),
        targets: vec!["foe".into()],
        intact_remains: true,
        racial_hit_dice: [("foe".into(), 0)].into(),
        hp_totals: [("foe".into(), 7)].into(),
        onyx_gp: 25,
        ..Default::default()
    };
    d.class_play = e.resolve_undead_spell(&d, &r).unwrap().state;
    assert_eq!(d.class_play.health["foe"].maximum, 9);
    assert_eq!(d.class_play.necromancy.actors["foe"].scores["DEX"], 26);
    assert_eq!(d.class_play.necromancy.animated["foe"].hit_dice, 1);
    d.class_play = e.advance_ability_time(&d, 1200).unwrap().state;
    assert!(d.class_play.necromancy.spell_bonds.is_empty());
    assert!(d.class_play.necromancy.animated.contains_key("foe"));
    assert!(d.class_play.necromancy.commands.contains_key("undead"));
    let (d, _) = e.transform_dread_lich(&d, &vec![7; 20]).unwrap();
    let snap = e.evaluate(&d);
    assert!(snap.is_available(), "{:?}", snap.diagnostics);
    assert!(!snap.stats.contains_key("CON"));
    assert_eq!(snap.hit_points, 140);
    assert_eq!(d.class_play.actors["self"].body, TargetBody::Undead);
}

#[test]
#[cfg_attr(
    not(pcgen_testdata),
    ignore = "requires ../raw/pcgen-master PCGen data"
)]
fn single_class_raw_breath_mitigation_and_negative_level_loss() {
    use pcgen_core::{class_play::*, magic::Energy, necromancy::*};
    let e = engine();
    let mut d = character("Dragon Shaman", 6);
    d.alignment = "NG".into();
    d.choices
        .insert("Dragon Shaman.Totem".into(), "Gold".into());
    scene(&mut d);
    for target in ["self", "foe", "undead"] {
        d.class_play.protections.insert(
            target.into(),
            Protections {
                resistance: [(Energy::Fire, 3)].into(),
                immunity: vec![],
                spell_immunity: false,
                evasion: Evasion::None,
                armor_blocks_evasion: false,
                helpless: false,
                bound_or_squeezing: false,
            },
        );
    }
    let r = FeatureRequest {
        class_id: "Dragon Shaman".into(),
        feature: "Breath Weapon".into(),
        target: "east".into(),
        damage_roll: Some(12),
        opposed_roll: Some(2),
        saves: [("foe".into(), 20)].into(),
        ..Default::default()
    };
    d.class_play = e.resolve_class_feature(&d, &r).unwrap().state;
    assert_eq!(
        d.class_play.health["foe"].current, 57,
        "Reflex half then fire resistance"
    );
    assert_eq!(d.class_play.health["undead"].current, 60, "behind origin");
    assert!(e.resolve_class_feature(&d, &r).is_err());
    d.class_play = e.advance_ability_time(&d, 12).unwrap().state;
    assert!(e.resolve_class_feature(&d, &r).is_ok());
    let mut d = character("Dread Necromancer", 12);
    scene(&mut d);
    d.class_play.necromancy.actors.insert(
        "self".into(),
        AfflictedActor {
            scores: d.stats.clone(),
            ..Default::default()
        },
    );
    let original = e.evaluate(&d);
    let key = "Dread Necromancer|6".to_string();
    d.class_play.necromancy.negative_levels.push(NegativeLevel {
        psionic_loss_index: None,
        target: "self".into(),
        dc: 21,
        due: 86400,
        lost_slot: Some(key.clone()),
    });
    d.class_play.health.get_mut("self").unwrap().maximum -= 5;
    d.class_play.health.get_mut("self").unwrap().current -= 5;
    let drained = e.evaluate(&d);
    assert_eq!(drained.caster_levels["Dread Necromancer"], 11);
    assert_eq!(drained.spell_slots[&key] + 1, original.spell_slots[&key]);
    assert_eq!(drained.saves["Will"], original.saves["Will"] - 1);
    d.class_play = e.advance_ability_time(&d, 86400).unwrap().state;
    let (d, _) = e
        .resolve_negative_level(&d, 0, 1, &Default::default(), None, None, None)
        .unwrap();
    assert_eq!(d.total_level(), 11);
    assert!(d.class_play.necromancy.negative_levels.is_empty());
    assert_eq!(e.evaluate(&d).caster_levels["Dread Necromancer"], 11);
    assert_eq!(
        d.advancement
            .iter()
            .flat_map(|f| &f.lanes)
            .map(|l| l.experience_gained)
            .sum::<i32>(),
        60500
    );
}
#[test]
#[cfg_attr(
    not(pcgen_testdata),
    ignore = "requires ../raw/pcgen-master PCGen data"
)]
fn single_class_raw_channeling_and_knight_challenges() {
    use pcgen_core::{class_play::*, tactics::*};
    let e = engine();
    let mut knight = character("Knight", 6);
    knight.alignment = "LG".into();
    knight.skills.insert("Ride".into(), 1.0);
    scene(&mut knight);
    for target in ["self", "foe", "undead"] {
        knight.class_play = e
            .save_tactical_facts(
                &knight,
                target,
                TacticalFacts {
                    armor_class: 10,
                    challenge_rating: 6.0,
                    language: true,
                    hears: true,
                    fled: false,
                },
            )
            .unwrap()
            .state;
    }
    let before = e.evaluate(&knight).saves["Will"];
    let r = FeatureRequest {
        class_id: "Knight".into(),
        feature: "Fighting Challenge".into(),
        target: "foe".into(),
        ..Default::default()
    };
    knight.class_play = e.resolve_class_feature(&knight, &r).unwrap().state;
    assert_eq!(e.evaluate(&knight).saves["Will"], before + 1);
    assert_eq!(
        e.evaluate(&knight).attack_bonuses["TARGET.foe.TOHIT.MORALE"],
        1
    );
    assert!(e
        .resolve_class_feature(
            &knight,
            &FeatureRequest {
                target: "undead".into(),
                ..r.clone()
            }
        )
        .is_err());
    let mettle = FeatureRequest {
        class_id: "Knight".into(),
        feature: "Test of Mettle".into(),
        saves: [("foe".into(), 1)].into(),
        ..Default::default()
    };
    knight.class_play = e.resolve_class_feature(&knight, &mettle).unwrap().state;
    assert!(knight.class_play.tactics.mettle.contains_key("foe"));
    knight.class_play = e
        .record_challenge_attack(&knight, "undead", "foe")
        .unwrap()
        .state;
    assert!(!knight.class_play.tactics.mettle.contains_key("foe"));
    let mut d = character("Duskblade", 13);
    scene(&mut d);
    prepared(&mut d, "Duskblade", "Shocking Grasp", 0);
    for target in ["self", "foe", "undead"] {
        d.class_play = e
            .save_tactical_facts(
                &d,
                target,
                TacticalFacts {
                    armor_class: 10,
                    challenge_rating: 6.0,
                    language: true,
                    hears: true,
                    fled: false,
                },
            )
            .unwrap()
            .state;
        d.class_play.protections.insert(
            target.into(),
            Protections {
                resistance: Default::default(),
                immunity: vec![],
                spell_immunity: false,
                evasion: Evasion::None,
                armor_blocks_evasion: false,
                helpless: false,
                bound_or_squeezing: false,
            },
        );
    }
    d.class_play = e
        .save_weapon_setup(
            &d,
            pcgen_core::combat::WeaponSetup {
                equipment: "Longsword".into(),
                enhancement: 0,
                material: pcgen_core::combat::WeaponMaterial::Ordinary,
                masterwork: false,
                two_handed: false,
                alignments: vec![],
            },
        )
        .unwrap()
        .state;
    d.class_play = e.save_physical_reduction(&d, "foe", vec![]).unwrap().state;
    let strike = MeleeStrike {
        target: "foe".into(),
        roll: 15,
        weapon_dice_roll: 3,
        confirmation_roll: None,
        critical_dice_roll: None,
        spell: DefenseRequest {
            trap: false,
            effect_roll: None,
            dispel_rolls: Default::default(),
            destination: None,
            destination_path: None,
            target: "foe".into(),
            sr_roll: None,
            save_roll: None,
            waive_save: false,
            sr_lowered: false,
            damage_roll: Some(7),
            massive_roll: None,
            ..Default::default()
        },
    };
    let mut r = ChannelRequest {
        cast: request("Duskblade", "Shocking Grasp"),
        full_attack: true,
        strikes: vec![strike.clone(), strike.clone(), strike.clone()],
        ..Default::default()
    };
    d.class_play = e.arcane_channel(&d, &r).unwrap().state;
    assert_eq!(
        d.class_play.health["foe"].current, 29,
        "weapon damage three times, spell once per distinct target"
    );
    assert_eq!(d.class_play.resources.slots_spent["duskblade"][&1], 1);
    d.class_play = e.advance_ability_time(&d, 6).unwrap().state;
    assert!(d.class_play.tactics.channel.is_none());
    r.full_attack = false;
    r.strikes = vec![MeleeStrike {
        roll: 1,
        ..strike.clone()
    }];
    d.class_play = e.arcane_channel(&d, &r).unwrap().state;
    assert!(d.class_play.tactics.channel.is_some());
    let spent = d.class_play.resources.slots_spent.clone();
    r.resume = true;
    r.strikes = vec![strike];
    d.class_play = e.arcane_channel(&d, &r).unwrap().state;
    assert!(d.class_play.tactics.channel.is_none());
    assert_eq!(
        d.class_play.resources.slots_spent, spent,
        "held charge delivery does not cast or pay again"
    );
}

#[test]
#[cfg_attr(
    not(pcgen_testdata),
    ignore = "requires ../raw/pcgen-master PCGen data"
)]
fn duskblade_nonenergy_and_physical_dr() {
    use pcgen_core::{class_play::*, combat::*, tactics::*};
    let e = engine();
    let setup = || WeaponSetup {
        equipment: "Longsword".into(),
        enhancement: 0,
        material: WeaponMaterial::Ordinary,
        masterwork: false,
        two_handed: false,
        alignments: vec![],
    };
    let fresh = || {
        let mut d = character("Duskblade", 13);
        scene(&mut d);
        for name in [
            "Vampiric Touch",
            "Chill Touch",
            "Touch of Fatigue",
            "Touch of Idiocy",
            "Ghoul Touch",
            "Dispelling Touch",
        ] {
            prepared(&mut d, "Duskblade", name, 0);
        }
        for target in ["self", "foe", "undead"] {
            d.class_play
                .protections
                .insert(target.into(), Protections::default());
            d.class_play.necromancy.actors.insert(
                target.into(),
                pcgen_core::necromancy::AfflictedActor {
                    scores: d.stats.clone(),
                    ..Default::default()
                },
            );
            d.class_play.tactics.actors.insert(
                target.into(),
                TacticalFacts {
                    armor_class: 10,
                    challenge_rating: 6.0,
                    language: true,
                    hears: true,
                    fled: false,
                },
            );
        }
        d.class_play = e.save_weapon_setup(&d, setup()).unwrap().state;
        d.class_play = e
            .save_physical_reduction(
                &d,
                "foe",
                vec![PhysicalReduction {
                    amount: 20,
                    bypass: vec![],
                }],
            )
            .unwrap()
            .state;
        d
    };
    let strike = |target: &str, damage, save, effect| MeleeStrike {
        target: target.into(),
        roll: 15,
        weapon_dice_roll: 3,
        confirmation_roll: None,
        critical_dice_roll: None,
        spell: DefenseRequest {
            target: target.into(),
            damage_roll: damage,
            save_roll: save,
            effect_roll: effect,
            ..Default::default()
        },
    };
    let channel = |spell: &str, s| ChannelRequest {
        cast: request("Duskblade", spell),
        strikes: vec![s],
        ..Default::default()
    };
    let mut d = fresh();
    d.class_play = e
        .arcane_channel(
            &d,
            &channel("Vampiric Touch", strike("foe", Some(20), None, None)),
        )
        .unwrap()
        .state;
    assert_eq!(
        d.class_play.health["foe"].current, 40,
        "DR prevents weapon damage, not the spell"
    );
    assert_eq!(d.class_play.health["self"].temporary, 20);
    d.class_play = e.advance_ability_time(&d, 3600).unwrap().state;
    assert_eq!(d.class_play.health["self"].temporary, 0);
    let mut d = fresh();
    d.class_play
        .protections
        .get_mut("foe")
        .unwrap()
        .resistance
        .insert(pcgen_core::magic::Energy::Cold, 99);
    d.class_play = e
        .arcane_channel(
            &d,
            &channel("Chill Touch", strike("foe", Some(4), Some(20), None)),
        )
        .unwrap()
        .state;
    assert_eq!(
        d.class_play.health["foe"].current, 56,
        "Chill Touch is negative energy, and Fort only prevents STR damage"
    );
    assert!(d.class_play.necromancy.actors["foe"].damage.is_empty());
    let mut d = fresh();
    d.class_play = e
        .arcane_channel(
            &d,
            &channel("Chill Touch", strike("foe", Some(4), Some(1), None)),
        )
        .unwrap()
        .state;
    assert_eq!(d.class_play.necromancy.actors["foe"].damage["STR"], 1);
    let mut d = fresh();
    d.class_play = e
        .save_physical_reduction(
            &d,
            "undead",
            vec![PhysicalReduction {
                amount: 20,
                bypass: vec![],
            }],
        )
        .unwrap()
        .state;
    d.class_play = e
        .arcane_channel(
            &d,
            &channel("Chill Touch", strike("undead", None, Some(1), Some(2))),
        )
        .unwrap()
        .state;
    assert_eq!(d.class_play.health["undead"].current, 60);
    assert!(d
        .class_play
        .combat_state
        .effects
        .values()
        .any(|e| matches!(e.condition, SpellCondition::Panicked) && e.expires == 90));
    let mut d = fresh();
    d.class_play = e
        .save_weapon_setup(
            &d,
            WeaponSetup {
                enhancement: 1,
                material: WeaponMaterial::Silver,
                ..setup()
            },
        )
        .unwrap()
        .state;
    d.class_play = e
        .save_physical_reduction(
            &d,
            "foe",
            vec![
                PhysicalReduction {
                    amount: 10,
                    bypass: vec![vec![WeaponTrait::Silver, WeaponTrait::Magic]],
                },
                PhysicalReduction {
                    amount: 5,
                    bypass: vec![vec![WeaponTrait::Bludgeoning]],
                },
            ],
        )
        .unwrap()
        .state;
    d.class_play = e
        .arcane_channel(
            &d,
            &channel("Chill Touch", strike("foe", Some(4), Some(20), None)),
        )
        .unwrap()
        .state;
    assert_eq!(
        d.class_play.health["foe"].current, 53,
        "silver+magic bypasses DR10, remaining DR5 reduces weapon8 to3; spell4"
    );
    let mut d = fresh();
    d.class_play = e
        .arcane_channel(
            &d,
            &channel("Touch of Idiocy", strike("foe", None, None, Some(6))),
        )
        .unwrap()
        .state;
    assert_eq!(d.class_play.health["foe"].current, 60);
    assert!(d.class_play.combat_state.effects.values().any(|e| matches!(
        e.condition,
        SpellCondition::AbilityPenalty { amount: 6, .. }
    ) && e.expires == 7800));
    let mut dispel = channel("Dispelling Touch", strike("foe", None, None, None));
    for effect in d.class_play.combat_state.effects.values() {
        dispel.strikes[0]
            .spell
            .dispel_rolls
            .insert(effect.casting.clone(), 20);
    }
    d.class_play = e.arcane_channel(&d, &dispel).unwrap().state;
    assert!(d.class_play.combat_state.effects.is_empty());
    let mut d = fresh();
    d.class_play = e
        .arcane_channel(
            &d,
            &channel("Touch of Fatigue", strike("foe", None, Some(1), None)),
        )
        .unwrap()
        .state;
    assert!(d
        .class_play
        .combat_state
        .effects
        .values()
        .any(|e| matches!(e.condition, SpellCondition::Fatigued) && e.expires == 78));
    d.class_play = e
        .arcane_channel(
            &d,
            &channel("Touch of Fatigue", strike("foe", None, None, None)),
        )
        .unwrap()
        .state;
    assert_eq!(
        d.class_play.combat_state.effects.len(),
        1,
        "Already fatigued: no escalation, duration refresh or extra save"
    );
    d.class_play = e.advance_ability_time(&d, 78).unwrap().state;
    assert!(d.class_play.combat_state.effects.is_empty());
    let mut d = fresh();
    d.class_play = e
        .arcane_channel(
            &d,
            &channel("Ghoul Touch", strike("foe", None, Some(1), Some(2))),
        )
        .unwrap()
        .state;
    assert!(d
        .class_play
        .combat_state
        .effects
        .values()
        .any(|e| matches!(e.condition, SpellCondition::Paralyzed) && e.expires == 24));
    let exposure = d
        .class_play
        .combat_state
        .exposures
        .keys()
        .next()
        .unwrap()
        .clone();
    d.class_play = e.resolve_stench_exposure(&d, &exposure, 1).unwrap().state;
    assert!(d
        .class_play
        .combat_state
        .effects
        .values()
        .any(|e| matches!(e.condition, SpellCondition::Sickened)));
    d.class_play = e.advance_ability_time(&d, 24).unwrap().state;
    assert!(d.class_play.combat_state.effects.is_empty());
    assert!(d.class_play.combat_state.exposures.is_empty());
}

#[test]
#[cfg_attr(
    not(pcgen_testdata),
    ignore = "requires ../raw/pcgen-master PCGen data"
)]
fn duskblade_charge_lifecycle() {
    use pcgen_core::{class_play::*, combat::*, tactics::*};
    let e = engine();
    let fresh = |level| {
        let mut d = character("Duskblade", level);
        scene(&mut d);
        for name in ["Chill Touch", "Touch of Fatigue"] {
            prepared(&mut d, "Duskblade", name, 0);
        }
        for target in ["self", "foe", "undead"] {
            d.class_play
                .protections
                .insert(target.into(), Protections::default());
            d.class_play.necromancy.actors.insert(
                target.into(),
                pcgen_core::necromancy::AfflictedActor {
                    scores: d.stats.clone(),
                    ..Default::default()
                },
            );
            d.class_play.tactics.actors.insert(
                target.into(),
                TacticalFacts {
                    armor_class: 10,
                    challenge_rating: 6.0,
                    language: true,
                    hears: true,
                    fled: false,
                },
            );
            d.class_play.combat_state.reductions.insert(
                target.into(),
                vec![PhysicalReduction {
                    amount: 20,
                    bypass: vec![],
                }],
            );
        }
        d.class_play = e
            .save_weapon_setup(
                &d,
                WeaponSetup {
                    equipment: "Longsword".into(),
                    enhancement: 0,
                    material: WeaponMaterial::Ordinary,
                    masterwork: false,
                    two_handed: false,
                    alignments: vec![],
                },
            )
            .unwrap()
            .state;
        d
    };
    let strike = |target: &str, roll, damage, save, effect| MeleeStrike {
        target: target.into(),
        roll,
        weapon_dice_roll: 3,
        confirmation_roll: None,
        critical_dice_roll: None,
        spell: DefenseRequest {
            target: target.into(),
            damage_roll: damage,
            save_roll: save,
            effect_roll: effect,
            ..Default::default()
        },
    };
    let mut d = fresh(3);
    let mut r = ChannelRequest {
        cast: request("Duskblade", "Chill Touch"),
        strikes: vec![strike("foe", 1, None, None, None)],
        ..Default::default()
    };
    d.class_play = e.arcane_channel(&d, &r).unwrap().state;
    let key = d
        .class_play
        .tactics
        .channel
        .as_ref()
        .unwrap()
        .casting
        .clone();
    assert_eq!(
        d.class_play.tactics.channel.as_ref().unwrap().remaining,
        1,
        "Channeling does not inherit Chill Touch's CL uses"
    );
    let spent = d.class_play.resources.slots_spent.clone();
    d.class_play = e.advance_ability_time(&d, 12).unwrap().state;
    assert!(d.class_play.tactics.channel.is_some());
    r.resume = true;
    r.strikes = vec![strike("foe", 15, Some(3), Some(20), None)];
    d.class_play = e.arcane_channel(&d, &r).unwrap().state;
    assert!(d.class_play.tactics.channel.is_none());
    assert!(d.class_play.cast_effects[&key].ended);
    assert_eq!(d.class_play.resources.slots_spent, spent);
    assert!(
        e.resolve_spell_defenses(&d, &key, &r.strikes[0].spell)
            .is_err(),
        "History cannot replay a delivered charge"
    );

    let mut d = fresh(3);
    d.class_play = e
        .cast_and_record(&d, &request("Duskblade", "Chill Touch"))
        .unwrap()
        .state;
    assert_eq!(d.class_play.tactics.channel.as_ref().unwrap().remaining, 3);
    let mut touch = TouchRequest {
        roll: Some(1),
        defense: DefenseRequest {
            target: "foe".into(),
            ..Default::default()
        },
        ..Default::default()
    };
    d.class_play = e.deliver_held_touch(&d, &touch).unwrap().state;
    assert_eq!(d.class_play.tactics.channel.as_ref().unwrap().remaining, 3);
    touch.roll = Some(15);
    touch.defense.damage_roll = Some(3);
    touch.defense.save_roll = Some(20);
    for remaining in [2, 1] {
        d.class_play = e.deliver_held_touch(&d, &touch).unwrap().state;
        assert_eq!(
            d.class_play.tactics.channel.as_ref().unwrap().remaining,
            remaining
        );
    }
    assert_eq!(
        d.class_play.health["foe"].current, 54,
        "Ordinary multi-touch may hit the same target again"
    );
    d.class_play = e.record_charge_object_contact(&d).unwrap().state;
    assert!(d.class_play.tactics.channel.is_none());
    d.class_play = e
        .cast_and_record(&d, &request("Duskblade", "Chill Touch"))
        .unwrap()
        .state;
    let replaced = d
        .class_play
        .tactics
        .channel
        .as_ref()
        .unwrap()
        .casting
        .clone();
    d.class_play = e
        .cast_and_record(&d, &request("Duskblade", "Touch of Fatigue"))
        .unwrap()
        .state;
    assert!(d.class_play.cast_effects[&replaced].ended);
    assert_ne!(
        d.class_play.tactics.channel.as_ref().unwrap().casting,
        replaced
    );

    let mut d = fresh(13);
    r = ChannelRequest {
        cast: request("Duskblade", "Chill Touch"),
        full_attack: true,
        strikes: vec![strike("foe", 1, None, None, None)],
        ..Default::default()
    };
    d.class_play = e.arcane_channel(&d, &r).unwrap().state;
    let key = d
        .class_play
        .tactics
        .channel
        .as_ref()
        .unwrap()
        .casting
        .clone();
    r.resume = true;
    r.full_attack = false;
    r.strikes = vec![strike("foe", 15, Some(3), Some(20), None)];
    let result = e.arcane_channel(&d, &r).unwrap();
    assert!(
        result.facts.iter().any(|s| s.contains("+ 13 vs normal AC")),
        "Split submission must use second iterative attack"
    );
    d.class_play = result.state;
    r.strikes = vec![strike("foe", 15, None, None, None)];
    d.class_play = e.arcane_channel(&d, &r).unwrap().state;
    assert_eq!(
        d.class_play.health["foe"].current, 57,
        "Same full-channel target receives only one spell effect"
    );
    assert!(
        d.class_play
            .tactics
            .channel
            .as_ref()
            .unwrap()
            .attacks_closed
    );
    assert!(
        e.arcane_channel(&d, &r).is_err(),
        "Cannot reset exhausted full-attack sequence"
    );
    r.opportunity = true;
    r.strikes = vec![strike("undead", 15, None, Some(1), Some(1))];
    d.class_play = e.arcane_channel(&d, &r).unwrap().state;
    assert_eq!(
        d.class_play.tactics.channel.as_ref().unwrap().attacks_used,
        3
    );
    assert_eq!(
        d.class_play.tactics.channel.as_ref().unwrap().targets.len(),
        2
    );
    assert!(
        e.arcane_channel(&d, &r).is_err(),
        "One opportunity per round without Combat Reflexes"
    );
    d.class_play = e.advance_ability_time(&d, 6).unwrap().state;
    assert!(d.class_play.tactics.channel.is_none());
    assert!(d.class_play.cast_effects[&key].ended);
    assert!(e.arcane_channel(&d, &r).is_err());

    let mut d = fresh(13);
    r = ChannelRequest {
        cast: request("Duskblade", "Chill Touch"),
        full_attack: true,
        strikes: vec![strike("foe", 1, None, None, None)],
        ..Default::default()
    };
    d.class_play = e.arcane_channel(&d, &r).unwrap().state;
    r.resume = true;
    r.finish_attacks = true;
    r.strikes.clear();
    d.class_play = e.arcane_channel(&d, &r).unwrap().state;
    assert!(
        d.class_play
            .tactics
            .channel
            .as_ref()
            .unwrap()
            .attacks_closed
    );
    assert!(
        !d.class_play.cast_effects[&d.class_play.tactics.channel.as_ref().unwrap().casting].ended,
        "Ending the attack sequence does not prematurely end the round rider"
    );
    d.class_play = e.advance_ability_time(&d, 6).unwrap().state;
    assert!(d.class_play.tactics.channel.is_none());

    let mut d = fresh(13);
    d.class_play
        .defenses
        .get_mut("foe")
        .unwrap()
        .spell_resistance = 17;
    let mut sr_strike = strike("foe", 15, Some(3), Some(20), None);
    sr_strike.spell.sr_roll = Some(1);
    r = ChannelRequest {
        cast: request("Duskblade", "Chill Touch"),
        strikes: vec![sr_strike.clone()],
        ..Default::default()
    };
    d.class_play = e.arcane_channel(&d, &r).unwrap().state;
    assert_eq!(
        d.class_play.health["foe"].current, 60,
        "DR absorbs the weapon; Spell Power does not activate and SR resists the touch"
    );
    assert!(
        d.class_play.tactics.channel.is_none(),
        "SR still discharges a standard channel hit"
    );
    d.class_play = e.save_physical_reduction(&d, "foe", vec![]).unwrap().state;
    let result = e.arcane_channel(&d, &r).unwrap();
    assert!(result.facts.iter().any(|s| s.contains("Spell Power +3")));
    d.class_play = result.state;
    assert_eq!(
        d.class_play.health["foe"].current, 49,
        "Weapon8 then spell3: injury grants Spell Power before SR"
    );
    d.class_play = e.end_ability_encounter(&d).unwrap().state;
    assert!(d.class_play.tactics.wounded_in_melee.is_empty());
}

#[test]
#[cfg_attr(
    not(pcgen_testdata),
    ignore = "requires ../raw/pcgen-master PCGen data"
)]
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
        d.class_play.protections.insert(
            "foe".into(),
            Protections {
                evasion: kind,
                ..Default::default()
            },
        );
        if paralyzed {
            d.class_play.combat_state.effects.insert(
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
            result.state.health["foe"].current,
            60 - damage,
            "{kind:?}, roll {roll}, paralyzed {paralyzed}"
        );
    }
}

#[test]
#[cfg_attr(
    not(pcgen_testdata),
    ignore = "requires ../raw/pcgen-master PCGen data"
)]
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
            .protections
            .insert("self".into(), Protections::default());
        d.class_play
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
#[cfg_attr(
    not(pcgen_testdata),
    ignore = "requires ../raw/pcgen-master PCGen data"
)]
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
    barbarian.class_play.encounter.rage = Some(RageState {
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
#[cfg_attr(
    not(pcgen_testdata),
    ignore = "requires ../raw/pcgen-master PCGen data"
)]
fn core_still_mind_changes_spell_save_outcome() {
    use pcgen_core::{class_play::*, magic::*};
    let e = engine();
    for (level, expected) in [(2, "full"), (3, "negated")] {
        let mut d = character("Monk", level);
        scene(&mut d);
        d.class_play
            .protections
            .insert("self".into(), Protections::default());
        let mut state = d.class_play.clone();
        let key = e
            .record_spell_effect(&d, &mut state, "Hold Person", 3, 12, None, false, &[])
            .unwrap();
        // Isolate the save gate: full Hold Person condition execution is a
        // separate subsystem, not implied by this test.
        let cast = state.cast_effects.get_mut(&key).unwrap();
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
#[cfg_attr(
    not(pcgen_testdata),
    ignore = "requires ../raw/pcgen-master PCGen data"
)]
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
#[cfg_attr(
    not(pcgen_testdata),
    ignore = "requires ../raw/pcgen-master PCGen data"
)]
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
#[cfg_attr(
    not(pcgen_testdata),
    ignore = "requires ../raw/pcgen-master PCGen data"
)]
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
#[cfg_attr(
    not(pcgen_testdata),
    ignore = "requires ../raw/pcgen-master PCGen data"
)]
fn core_trap_reflex_bonus_and_trap_spell_resistance() {
    use pcgen_core::class_play::*;
    let e = engine();
    for (trap, expected) in [(false, "full"), (true, "half")] {
        let mut d = character("Barbarian", 3);
        scene(&mut d);
        d.class_play
            .protections
            .insert("self".into(), Protections::default());
        let mut state = d.class_play.clone();
        let key = e
            .record_spell_effect(&d, &mut state, "Fireball", 3, 11, None, false, &[])
            .unwrap();
        state.cast_effects.get_mut(&key).unwrap().hit_point_damage = Some(false);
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
        .protections
        .insert("self".into(), Protections::default());
    let mut state = d.class_play.clone();
    let key = e
        .record_spell_effect(&d, &mut state, "Fireball", 3, 11, None, false, &[])
        .unwrap();
    state.cast_effects.get_mut(&key).unwrap().hit_point_damage = Some(false);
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
#[cfg_attr(
    not(pcgen_testdata),
    ignore = "requires ../raw/pcgen-master PCGen data"
)]
fn spell_saves_include_all_save_penalties_like_other_save_paths() {
    use pcgen_core::class_play::*;
    let e = engine();
    let reflex_bonus = |cursed: bool| -> i32 {
        let mut d = character("Barbarian", 3);
        scene(&mut d);
        d.class_play
            .protections
            .insert("self".into(), Protections::default());
        if cursed {
            d.class_play
                .hexblade_curses
                .push(pcgen_core::hexblade::HexbladeCurse {
                    target: "self".into(),
                    penalty: 2,
                    dc: 15,
                    expires: d.class_play.encounter.seconds + 60,
                });
        }
        let mut state = d.class_play.clone();
        let key = e
            .record_spell_effect(&d, &mut state, "Fireball", 3, 11, None, false, &[])
            .unwrap();
        state.cast_effects.get_mut(&key).unwrap().hit_point_damage = Some(false);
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
#[cfg_attr(
    not(pcgen_testdata),
    ignore = "requires ../raw/pcgen-master PCGen data"
)]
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
    assert_eq!(result.state.health["self"].current, 56);
    assert_eq!(
        e.resolve_accidental_hard_surface_fall(&d, 1000, false, &[1; 20], None)
            .unwrap()
            .state
            .health["self"]
            .current,
        40
    );
    assert_eq!(
        e.resolve_accidental_hard_surface_fall(&d, 9, false, &[], None)
            .unwrap()
            .state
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
    d.class_play.actors.get_mut("self").unwrap().unconscious = true;
    let result = e
        .resolve_accidental_hard_surface_fall(&d, 30, true, &[1, 1, 1], None)
        .unwrap();
    assert_eq!(result.state.health["self"].current, 57);
    let d = character("Fighter", 4);
    assert_eq!(e.slow_fall_distance(&d, 100, true).unwrap(), 100);
}

#[test]
#[cfg_attr(
    not(pcgen_testdata),
    ignore = "requires ../raw/pcgen-master PCGen data"
)]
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
#[cfg_attr(
    not(pcgen_testdata),
    ignore = "requires ../raw/pcgen-master PCGen data"
)]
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
#[cfg_attr(
    not(pcgen_testdata),
    ignore = "requires ../raw/pcgen-master PCGen data"
)]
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
#[cfg_attr(
    not(pcgen_testdata),
    ignore = "requires ../raw/pcgen-master PCGen data"
)]
fn core_positive_turning_and_religion_synergy() {
    use pcgen_core::necromancy::AfflictedActor;
    let e = engine();
    let mut d = character("Cleric", 4);
    d.alignment = "NG".into();
    scene(&mut d);
    d.class_play
        .encounter
        .combat
        .get_mut("undead")
        .unwrap()
        .hit_dice = 3;
    d.class_play
        .necromancy
        .actors
        .insert("undead".into(), AfflictedActor::default());
    let without = e.turn_undead(&d, 1, [6, 6]).unwrap();
    assert!(!without
        .state
        .encounter
        .conditions
        .iter()
        .any(|c| c.name == "turned"));
    d.skills.insert("Knowledge (Religion)".into(), 5.0);
    let result = e.turn_undead(&d, 1, [6, 6]).unwrap();
    assert!(result
        .state
        .encounter
        .conditions
        .iter()
        .any(|c| c.target == "undead" && c.name == "turned" && c.remaining_seconds == Some(60)));
    assert_eq!(result.state.resources.turning_spent, 1);
    assert!(!result.state.actors["undead"].dead);
    assert!(e.rebuke_undead(&d, 1, [6, 6], &[]).is_err());
    d.class_play
        .encounter
        .combat
        .get_mut("undead")
        .unwrap()
        .hit_dice = 2;
    let result = e.turn_undead(&d, 20, [6, 6]).unwrap();
    assert!(result.state.actors["undead"].dead);
    assert_eq!(result.state.health["undead"].current, 0);
    let mut p = character("Paladin", 4);
    scene(&mut p);
    p.class_play
        .encounter
        .combat
        .get_mut("undead")
        .unwrap()
        .hit_dice = 1;
    p.class_play
        .necromancy
        .actors
        .insert("undead".into(), AfflictedActor::default());
    let result = e.turn_undead(&p, 20, [6, 6]).unwrap();
    assert!(
        !result.state.actors["undead"].dead,
        "effective cleric level is one"
    );
    assert!(result
        .state
        .encounter
        .conditions
        .iter()
        .any(|c| c.name == "turned"));
}

#[test]
#[cfg_attr(
    not(pcgen_testdata),
    ignore = "requires ../raw/pcgen-master PCGen data"
)]
fn core_turning_ends_only_when_caster_approaches() {
    use pcgen_core::necromancy::AfflictedActor;
    let e = engine();
    let mut d = character("Cleric", 4);
    d.alignment = "NG".into();
    scene(&mut d);
    d.class_play.actors.get_mut("self").unwrap().x = 0;
    d.class_play.actors.get_mut("self").unwrap().y = 0;
    d.class_play.actors.get_mut("undead").unwrap().x = 6;
    d.class_play.actors.get_mut("undead").unwrap().y = 0;
    d.class_play
        .encounter
        .combat
        .get_mut("undead")
        .unwrap()
        .hit_dice = 3;
    d.class_play
        .necromancy
        .actors
        .insert("undead".into(), AfflictedActor::default());
    d.class_play = e.turn_undead(&d, 20, [6, 6]).unwrap().state;
    let turned = |state: &pcgen_core::class_play::ClassPlay| {
        state
            .encounter
            .conditions
            .iter()
            .any(|c| c.name == "turned")
    };
    assert!(turned(&d.class_play));
    let mut caster = d.class_play.actors["self"].clone();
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
    let mut undead = d.class_play.actors["undead"].clone();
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
#[cfg_attr(
    not(pcgen_testdata),
    ignore = "requires ../raw/pcgen-master PCGen data"
)]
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
            .all(|a| a.sneak_dice == (level + 1) / 2));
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
#[cfg_attr(
    not(pcgen_testdata),
    ignore = "requires ../raw/pcgen-master PCGen data"
)]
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
#[cfg_attr(
    not(pcgen_testdata),
    ignore = "requires ../raw/pcgen-master PCGen data"
)]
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
#[cfg_attr(
    not(pcgen_testdata),
    ignore = "requires ../raw/pcgen-master PCGen data"
)]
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
        e.pack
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
#[cfg_attr(
    not(pcgen_testdata),
    ignore = "requires ../raw/pcgen-master PCGen data"
)]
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
#[cfg_attr(
    not(pcgen_testdata),
    ignore = "requires ../raw/pcgen-master PCGen data"
)]
fn core_wild_empathy_updates_attitudes_atomically() {
    use pcgen_core::social::*;
    let e = engine();
    let mut d = character("Druid", 5);
    d.advancement
        .push(AdvancementFrame::single(6, "Ranger", 1, 3, 0));
    scene(&mut d);
    let actor = d.class_play.actors.get_mut("foe").unwrap();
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
    assert_eq!(result.state.social_attitudes["foe"], Attitude::Friendly);
    assert_eq!(
        result.state.actors["foe"].allied,
        d.class_play.actors["foe"].allied
    );
    request.die = 13;
    d.skills.insert("Handle Animal".into(), 4.5);
    assert_eq!(
        e.wild_empathy(&d, &request).unwrap().state.social_attitudes["foe"],
        Attitude::Indifferent
    );
    d.skills.insert("Handle Animal".into(), 5.0);
    assert_eq!(
        e.wild_empathy(&d, &request).unwrap().state.social_attitudes["foe"],
        Attitude::Friendly
    );
    d.skills.remove("Handle Animal");
    request.die = 15;
    request.class = WildEmpathyClass::Ranger;
    assert_eq!(
        e.wild_empathy(&d, &request).unwrap().state.social_attitudes["foe"],
        Attitude::Indifferent
    );
    request.class = WildEmpathyClass::Druid;
    d.class_play.actors.get_mut("foe").unwrap().creature_type = "magical_beast".into();
    d.class_play
        .encounter
        .combat
        .get_mut("foe")
        .unwrap()
        .intelligence = 2;
    assert_eq!(
        e.wild_empathy(&d, &request).unwrap().state.social_attitudes["foe"],
        Attitude::Indifferent
    );
    for intelligence in [0, 3] {
        d.class_play
            .encounter
            .combat
            .get_mut("foe")
            .unwrap()
            .intelligence = intelligence;
        assert!(e.wild_empathy(&d, &request).is_err());
    }
    d.class_play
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
    d.class_play.actors.get_mut("foe").unwrap().x = 7;
    assert!(e.wild_empathy(&d, &request).is_err());
    d.class_play.actors.get_mut("foe").unwrap().x = 2;
    d.class_play
        .social_attitudes
        .insert("foe".into(), Attitude::Helpful);
    assert!(e.wild_empathy(&d, &request).is_err());
}

#[test]
#[cfg_attr(
    not(pcgen_testdata),
    ignore = "requires ../raw/pcgen-master PCGen data"
)]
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
#[cfg_attr(
    not(pcgen_testdata),
    ignore = "requires ../raw/pcgen-master PCGen data"
)]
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
                .encounter
                .conditions
                .iter()
                .any(|c| c.source == "Sleep in armor"),
            fatigued
        );
        assert_eq!(d, before);
        d.class_play.encounter.fatigued = true;
        let tired = e.resolve_sleep_in_current_armor(&d).unwrap();
        assert!(tired.state.encounter.fatigued);
        d.class_play = tired.state;
        let ended = e.end_ability_encounter(&d).unwrap();
        assert_eq!(
            ended
                .state
                .encounter
                .conditions
                .iter()
                .any(|c| c.source == "Sleep in armor"),
            fatigued
        );
    }
}

#[test]
#[cfg_attr(
    not(pcgen_testdata),
    ignore = "requires ../raw/pcgen-master PCGen data"
)]
fn core_armor_fatigue_rest_and_exhaustion_are_source_scoped() {
    use pcgen_core::class_play::EncounterCondition;
    let e = engine();
    let mut d = character("Ranger", 2);
    scene(&mut d);
    d.equipment.push("Chainmail".into());
    d.class_play = e.resolve_sleep_in_current_armor(&d).unwrap().state;
    let armor_status = |s: &pcgen_core::class_play::ClassPlay| {
        s.encounter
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
    d.class_play.encounter.conditions.push(EncounterCondition {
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
        .encounter
        .conditions
        .iter()
        .any(|c| c.source == "Other effect"));
    assert_eq!(d, before);
    assert!(e.recover_armor_sleep_fatigue(&d, 0).is_err());
}

#[test]
#[cfg_attr(
    not(pcgen_testdata),
    ignore = "requires ../raw/pcgen-master PCGen data"
)]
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
#[cfg_attr(
    not(pcgen_testdata),
    ignore = "requires ../raw/pcgen-master PCGen data"
)]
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
#[cfg_attr(
    not(pcgen_testdata),
    ignore = "requires ../raw/pcgen-master PCGen data"
)]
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
        d.class_play.actors.get_mut("foe").unwrap().creature_type = creature.into();
        d.class_play
            .protections
            .insert("self".into(), Protections::default());
        let mut state = d.class_play.clone();
        let key = if sla {
            e.record_spell_like_effect(&d, &mut state, "foe", "Hold Person", 3, 14)
                .unwrap()
        } else {
            e.record_spell_effect(&d, &mut state, "Hold Person", 3, 14, None, false, &[])
                .unwrap()
        };
        // Altering the actor after creation must not change the recorded origin.
        state.actors.get_mut("foe").unwrap().creature_type = "Dragon".into();
        let origin = state.cast_effects[&key].origin.clone();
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
        let cast = d.class_play.cast_effects.get_mut(&key).unwrap();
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
            result.state.cast_effects[&key]
                .resolved
                .values()
                .next()
                .unwrap()
                .saved,
            Some(expected)
        );
    }
}

#[test]
#[cfg_attr(
    not(pcgen_testdata),
    ignore = "requires ../raw/pcgen-master PCGen data"
)]
fn expanded_base_and_prestige_classes_audit() {
    let e = engine();

    // 1. Verify the 8 newly added Base Classes at Level 20
    for (class, hd, bab20, fort20, ref20, will20) in [
        ("Shugenja", "d6", 10, 6, 6, 12),
        ("Archivist", "d6", 10, 12, 6, 12),
        ("Factotum", "d8", 15, 6, 12, 6),
        ("Dragonfire Adept", "d8", 10, 12, 6, 12),
        ("Psion", "d4", 10, 6, 6, 12),
        ("Psychic Warrior", "d8", 15, 12, 6, 6),
        ("Soulknife", "d10", 15, 6, 12, 12),
        ("Wilder", "d6", 15, 6, 6, 12),
    ] {
        let def = &e.pack.classes[class];
        assert_eq!(def.hit_die, hd, "{class} hit die");
        assert!(!def.is_prestige, "{class} should be base class");

        let mut d = character(class, 20);
        d.stats.values_mut().for_each(|score| *score = 10);
        let s = e.evaluate(&d);
        assert!(
            s.is_available(),
            "{class} 20 diagnostics: {:?}",
            s.diagnostics
        );
        assert_eq!(s.base_attack_bonus, bab20, "{class} 20 BAB");
        assert_eq!(s.saves["Fortitude"], fort20, "{class} 20 Fort");
        assert_eq!(s.saves["Reflex"], ref20, "{class} 20 Ref");
        assert_eq!(s.saves["Will"], will20, "{class} 20 Will");

        let features = e.class_features(&d);
        assert!(
            !features.is_empty(),
            "{class} 20 should have resolved class features"
        );
    }

    // Verify Shugenja & Archivist 9th-level divine spellcasting
    let shugenja = character("Shugenja", 20);
    let shugenja_sheet = e.evaluate(&shugenja);
    assert_eq!(shugenja_sheet.caster_levels["Shugenja"], 20);
    assert_eq!(shugenja_sheet.spell_slots["Shugenja|9"], 5);
    assert!(!e.spell_catalog(&shugenja, "Shugenja").unwrap().is_empty());

    let archivist = character("Archivist", 20);
    let archivist_sheet = e.evaluate(&archivist);
    assert_eq!(archivist_sheet.caster_levels["Archivist"], 20);
    assert!(archivist_sheet.spell_slots["Archivist|9"] >= 4);
    assert_eq!(archivist_sheet.variables["DarkKnowledgeUses"], 9);
    assert_eq!(archivist_sheet.variables["ArchivistLoreMasteryBonus"], 6);

    // Verify Factotum, Dragonfire Adept, Soulknife variables & AC bonuses
    let factotum = character("Factotum", 20);
    let factotum_sheet = e.evaluate(&factotum);
    assert_eq!(factotum_sheet.variables["FactotumInspirationPoints"], 10);
    assert_eq!(factotum_sheet.variables["ArcaneDilettanteSpells"], 8);
    assert_eq!(factotum_sheet.variables["ArcaneDilettanteMaxLevel"], 7);

    let dfa = character("Dragonfire Adept", 20);
    let dfa_sheet = e.evaluate(&dfa);
    assert_eq!(dfa_sheet.variables["DragonfireBreathDice"], 9);
    assert_eq!(dfa_sheet.variables["DragonfireInvocationsKnown"], 8);
    assert_eq!(dfa_sheet.variables["DragonfireScalesBonus"], 5);

    let soulknife = character("Soulknife", 20);
    let sk_sheet = e.evaluate(&soulknife);
    assert_eq!(sk_sheet.variables["MindBladeEnhancement"], 5);
    assert_eq!(sk_sheet.variables["MindBladeSpecialBonus"], 4);
    assert_eq!(sk_sheet.variables["PsychicStrikeDice"], 5);

    // Verify XPH Psionic Base Classes (Psion, Wilder, Psychic Warrior) power points at L20 (ability 10 -> 0 bonus PP)
    for (psionic_class, base_pp20) in [("Psion", 343), ("Wilder", 343), ("Psychic Warrior", 127)] {
        let mut d = character(psionic_class, 20);
        d.stats.values_mut().for_each(|score| *score = 10);
        let s = e.evaluate(&d);
        assert_eq!(
            s.power_points[psionic_class], base_pp20,
            "{psionic_class} L20 base PP"
        );
        assert_eq!(
            s.manifester_levels[psionic_class], 20,
            "{psionic_class} L20 ML"
        );
    }

    // 2. Verify all 15 Core DMG Prestige Classes & 9 Complete Series Prestige Classes are registered with progression
    for prestige in [
        "Arcane Archer",
        "Arcane Trickster",
        "Archmage",
        "Assassin",
        "Blackguard",
        "Dragon Disciple",
        "Duelist",
        "Dwarven Defender",
        "Eldritch Knight",
        "Hierophant",
        "Horizon Walker",
        "Loremaster",
        "Mystic Theurge",
        "Shadowdancer",
        "Thaumaturgist",
        "Abjurant Champion",
        "Unseen Seer",
        "Mage of the Arcane Order",
        "Initiate of the Sevenfold Veil",
        "Sublime Chord",
        "Radiant Servant of Pelor",
        "Contemplative",
        "Frenzied Berserker",
        "Kensai",
    ] {
        let def = &e.pack.classes[prestige];
        assert!(def.is_prestige, "{prestige} should be marked as prestige");
        let has_magic = e.pack.entities.iter().any(|ent| {
            ent.name.eq_ignore_ascii_case(prestige)
                && ent
                    .metadata
                    .class_magic
                    .as_ref()
                    .is_some_and(|m| !m.progression.is_empty())
        });
        assert!(
            has_magic,
            "{prestige} should have ClassMagic progression metadata"
        );
    }

    // 3. Verify Mystic Theurge dual Arcane + Divine spellcasting progression (Wizard 3 / Cleric 3 / Mystic Theurge 10)
    let mut mt = CharacterDraft {
        race_id: "Human".into(),
        alignment: "NG".into(),
        stats: ["STR", "DEX", "CON", "INT", "WIS", "CHA"]
            .map(|s| (s.into(), 20))
            .into_iter()
            .collect(),
        ..Default::default()
    };
    mt.skills.insert("Knowledge (Arcana)".into(), 6.0);
    mt.skills.insert("Knowledge (Religion)".into(), 6.0);
    for lvl in 1..=3 {
        mt.advancement.push(AdvancementFrame::single(
            mt.total_level() + 1,
            "Wizard",
            lvl,
            3,
            0,
        ));
    }
    for lvl in 1..=3 {
        mt.advancement.push(AdvancementFrame::single(
            mt.total_level() + 1,
            "Cleric",
            lvl,
            3,
            0,
        ));
    }
    for lvl in 1..=10 {
        mt.advancement.push(AdvancementFrame::single(
            mt.total_level() + 1,
            "Mystic Theurge",
            lvl,
            3,
            0,
        ));
    }
    let mt_sheet = e.evaluate(&mt);
    assert_eq!(
        mt_sheet.caster_levels["Wizard"], 13,
        "Mystic Theurge should advance Wizard to CL 13"
    );
    assert_eq!(
        mt_sheet.caster_levels["Cleric"], 13,
        "Mystic Theurge should advance Cleric to CL 13"
    );

    // 4. Verify Abjurant Champion (Wizard 5 / Abjurant Champion 5 -> Full BAB +5 and Wizard CL 10)
    let mut ac = CharacterDraft {
        race_id: "Human".into(),
        alignment: "LN".into(),
        stats: ["STR", "DEX", "CON", "INT", "WIS", "CHA"]
            .map(|s| (s.into(), 20))
            .into_iter()
            .collect(),
        abilities: vec![("FEAT".into(), "Combat Casting".into())],
        ..Default::default()
    };
    for lvl in 1..=5 {
        ac.advancement.push(AdvancementFrame::single(
            ac.total_level() + 1,
            "Wizard",
            lvl,
            3,
            0,
        ));
    }
    for lvl in 1..=5 {
        ac.advancement.push(AdvancementFrame::single(
            ac.total_level() + 1,
            "Abjurant Champion",
            lvl,
            6,
            0,
        ));
    }
    let ac_sheet = e.evaluate(&ac);
    assert_eq!(
        ac_sheet.base_attack_bonus, 7,
        "Wizard 5 (2) + Abjurant Champion 5 (5) = BAB 7"
    );
    assert_eq!(
        ac_sheet.caster_levels["Wizard"], 10,
        "Abjurant Champion 5 advances Wizard to CL 10"
    );
    assert_eq!(ac_sheet.variables["AbjurantArmorBonus"], 5);

    // 5. Verify Sublime Chord 4th-9th level Arcane spellcasting (Bard 10 / Sublime Chord 10)
    let mut sc = CharacterDraft {
        race_id: "Human".into(),
        alignment: "CG".into(),
        stats: ["STR", "DEX", "CON", "INT", "WIS", "CHA"]
            .map(|s| (s.into(), 20))
            .into_iter()
            .collect(),
        ..Default::default()
    };
    for lvl in 1..=10 {
        sc.advancement.push(AdvancementFrame::single(
            sc.total_level() + 1,
            "Bard",
            lvl,
            4,
            0,
        ));
    }
    for lvl in 1..=10 {
        sc.advancement.push(AdvancementFrame::single(
            sc.total_level() + 1,
            "Sublime Chord",
            lvl,
            4,
            0,
        ));
    }
    let sc_sheet = e.evaluate(&sc);
    assert_eq!(sc_sheet.caster_levels["Sublime Chord"], 10);
    assert!(
        sc_sheet.spell_slots["Sublime Chord|9"] >= 2,
        "Sublime Chord 10 should have 9th-level spell slots"
    );
    let sc_catalog = e.spell_catalog(&sc, "Sublime Chord").unwrap();
    assert!(
        !sc_catalog.is_empty(),
        "Sublime Chord should access 4th-9th Wizard and 4th-6th Bard spells"
    );
}

#[test]
#[cfg_attr(
    not(pcgen_testdata),
    ignore = "requires ../raw/pcgen-master PCGen data"
)]
fn minmax_builds_and_full_classes_audit() {
    let e = engine();

    // Verify total registered PC classes reaches 200 (50 Base + 150 Prestige)
    assert!(
        e.pack.classes.len() >= 200,
        "Expected at least 200 full-level classes in rulepack, found {}",
        e.pack.classes.len()
    );

    // Imported monster/NPC class entries are outside the native full-level inventory.
    let full_classes: Vec<_> = e
        .pack
        .entities
        .iter()
        .filter(|entity| entity.metadata.class_magic.is_some())
        .filter_map(|entity| e.pack.classes.get(&entity.name))
        .collect();
    assert_eq!(full_classes.iter().filter(|c| !c.is_prestige).count(), 50);
    assert_eq!(full_classes.iter().filter(|c| c.is_prestige).count(), 150);

    // 1. Audit all 122 MinMax Classes across their full level range (1..=max_level)
    let minmax_classes = [
        ("Spellsword", 10u32, 8u32, true, 10i32, 7i32, 3i32, 7i32),
        ("Dervish", 10, 10, true, 10, 3, 7, 7),
        ("Ultimate Magus", 10, 4, true, 5, 3, 3, 7),
        ("Master Specialist", 10, 4, true, 5, 3, 3, 7),
        ("Shadowcraft Mage", 5, 4, true, 2, 1, 1, 4),
        ("Ur-Priest", 10, 8, true, 7, 3, 3, 7),
        ("Mindbender", 10, 8, true, 5, 7, 3, 7),
        ("Slayer", 10, 8, true, 10, 3, 3, 7),
        ("Elocater", 10, 6, true, 7, 3, 7, 7),
        ("Cerebremancer", 10, 4, true, 5, 3, 3, 7),
        ("Jade Phoenix Mage", 10, 6, true, 10, 7, 3, 3),
        ("Master of Nine", 5, 8, true, 3, 1, 1, 4),
        ("Eternal Blade", 10, 10, true, 10, 7, 3, 3),
        ("Divine Oracle", 10, 6, true, 5, 3, 3, 7),
        ("Binder", 20, 8, false, 15, 12, 6, 12),
        ("Anima Mage", 10, 4, true, 5, 3, 3, 7),
        ("Chameleon", 10, 8, true, 7, 3, 3, 3),
        ("Warshaper", 5, 8, true, 3, 4, 1, 1),
        ("Master of Many Forms", 10, 8, true, 7, 7, 7, 3),
        ("Malconvoker", 9, 4, true, 4, 3, 3, 6),
        ("Recaster", 5, 4, true, 2, 1, 1, 4),
        ("Swiftblade", 10, 6, true, 10, 3, 7, 7),
        ("Incarnate", 20, 6, false, 10, 12, 6, 12),
        ("Artificer", 20, 6, false, 15, 6, 6, 12),
        ("Planar Shepherd", 10, 8, true, 7, 7, 3, 7),
        ("Bear Warrior", 10, 12, true, 10, 7, 3, 3),
        ("Fist of the Forest", 3, 10, true, 3, 3, 3, 1),
        ("Deepwarden", 10, 12, true, 10, 7, 3, 7),
        ("Beholder Mage", 10, 4, true, 5, 3, 3, 7),
        ("Soulbow", 10, 8, true, 7, 3, 7, 7),
        ("Bloodstorm Blade", 10, 12, true, 10, 7, 3, 3),
        ("Hellfire Warlock", 3, 6, true, 2, 1, 1, 3),
        ("Marshal", 20, 8, false, 15, 12, 6, 12),
        ("Truenamer", 20, 6, false, 15, 6, 6, 12),
        ("Telflammar Shadowlord", 6, 8, true, 4, 2, 5, 2),
        ("Spelldancer", 5, 6, true, 3, 1, 4, 1),
        ("Dweomerkeeper", 10, 6, true, 5, 3, 3, 7),
        ("Hathran", 10, 4, true, 5, 7, 3, 7),
        ("Halruaan Elder", 10, 4, true, 5, 3, 3, 7),
        ("Thrallherd", 10, 4, true, 5, 3, 3, 7),
        ("Sanctified Mind", 6, 10, true, 6, 5, 2, 5),
        ("Ordained Champion", 5, 8, true, 5, 4, 1, 4),
        ("Shadowcaster", 20, 6, false, 15, 12, 6, 12),
        ("Erudite", 20, 4, false, 10, 6, 6, 12),
        ("Noctumancer", 10, 4, true, 5, 3, 3, 7),
        ("Master of Masks", 10, 6, true, 7, 3, 7, 7),
        ("Geomancer", 10, 6, true, 7, 7, 3, 7),
        ("Lyric Thaumaturge", 10, 6, true, 7, 3, 7, 7),
        ("Fochlucan Lyrist", 10, 6, true, 10, 3, 7, 7),
        ("Legacy Champion", 10, 8, true, 7, 3, 3, 7),
        ("Uncanny Trickster", 3, 6, true, 2, 1, 3, 1),
        ("Hulking Hurler", 3, 10, true, 3, 3, 1, 1),
        ("Suel Arcanamach", 10, 8, true, 7, 3, 7, 7),
        ("Virtuoso", 10, 6, true, 5, 3, 3, 7),
        ("Master Thrower", 5, 8, true, 5, 1, 4, 1),
        ("Crinti Shadow Marauder", 5, 8, true, 3, 4, 4, 1),
        ("Halfling Outrider", 10, 8, true, 10, 3, 7, 3),
        ("Sand Shaper", 10, 6, true, 5, 7, 3, 7),
        ("Walker in the Waste", 10, 8, true, 7, 7, 3, 7),
        ("Beastmaster", 10, 10, true, 10, 7, 7, 3),
        ("Wild Plains Outrider", 3, 8, true, 3, 3, 1, 1),
        ("Whisperknife", 10, 8, true, 10, 3, 7, 3),
        ("Arcane Hierophant", 10, 6, true, 7, 3, 3, 7),
        ("Frost Mage", 10, 6, true, 5, 7, 3, 7),
        ("Fatespinner", 5, 4, true, 2, 1, 1, 4),
        ("Wild Mage", 10, 4, true, 5, 3, 7, 7),
        ("Revenant Blade", 5, 10, true, 5, 4, 4, 1),
        ("Exotic Weapon Master", 3, 10, true, 3, 3, 1, 1),
        ("Tempest", 5, 10, true, 5, 4, 1, 1),
        ("Anarchic Initiate", 10, 8, true, 7, 3, 3, 7),
        ("Constructor", 10, 6, true, 7, 3, 3, 7),
        ("War Mind", 10, 10, true, 10, 7, 7, 3),
        ("Enlightened Fist", 10, 8, true, 7, 3, 7, 7),
        ("Fist of Zuoken", 10, 8, true, 7, 3, 7, 7),
        ("Runescarred Berserker", 10, 12, true, 10, 7, 3, 3),
        ("Nature's Warrior", 5, 10, true, 5, 4, 1, 1),
        ("Bone Knight", 10, 10, true, 7, 7, 3, 7),
        ("Pious Templar", 10, 10, true, 10, 7, 3, 7),
        ("Elemental Savant", 10, 4, true, 5, 3, 3, 7),
        ("Geometer", 5, 4, true, 2, 1, 1, 4),
        ("Invisible Blade", 5, 6, true, 5, 1, 4, 1),
        ("Scarlet Corsair", 10, 8, true, 10, 3, 7, 3),
        ("Shadow Adept", 10, 4, true, 5, 3, 3, 7),
        ("Wyrm Wizard", 10, 6, true, 5, 3, 3, 7),
        ("Stormlord", 10, 8, true, 7, 7, 3, 7),
        ("Hammer of Moradin", 10, 10, true, 10, 7, 3, 7),
        ("Frostrager", 5, 12, true, 5, 4, 1, 1),
        ("Totem Rager", 10, 10, true, 7, 7, 7, 3),
        ("Order of the Bow Initiate", 10, 8, true, 10, 3, 7, 7),
        ("Cragtop Archer", 5, 8, true, 5, 4, 4, 1),
        ("Nightsong Enforcer", 10, 8, true, 10, 3, 7, 3),
        ("Exemplar", 10, 6, true, 7, 3, 3, 7),
        ("Ironsoul Forgemaster", 10, 10, true, 7, 7, 3, 7),
        ("Sapphire Hierarch", 10, 8, true, 7, 7, 3, 7),
        ("Soulcaster", 10, 4, true, 5, 3, 3, 7),
        ("Sacred Fist", 10, 8, true, 10, 7, 7, 7),
        ("Tattooed Monk", 10, 8, true, 7, 7, 7, 7),
        ("Knight Phantom", 10, 8, true, 10, 7, 3, 7),
        ("Hospitaler", 10, 8, true, 10, 7, 3, 3),
        ("Cavalier", 10, 10, true, 10, 7, 3, 7),
        ("Blood Magus", 10, 6, true, 5, 7, 3, 7),
        ("Acolyte of the Skin", 10, 4, true, 5, 7, 3, 7),
        ("Green Star Adept", 10, 8, true, 7, 7, 3, 7),
        ("Silver Pyromancer", 5, 6, true, 2, 1, 1, 4),
        ("Stormcaster", 10, 6, true, 7, 7, 3, 7),
        ("Wavekeeper", 10, 8, true, 7, 7, 3, 7),
        ("Dread Pirate", 10, 8, true, 10, 3, 7, 3),
        ("Legendary Captain", 10, 8, true, 7, 7, 3, 7),
        ("Bloodhound", 10, 10, true, 10, 7, 7, 3),
        ("Dark Hunter", 5, 8, true, 5, 4, 1, 1),
        ("Brimstone Speaker", 10, 8, true, 7, 7, 3, 7),
        ("Fiendbinder", 10, 6, true, 5, 3, 3, 7),
        ("Shining Blade of Heironeous", 10, 8, true, 10, 7, 3, 7),
        ("Windwalker", 10, 8, true, 10, 7, 7, 3),
        ("Exorcist of the Silver Flame", 10, 8, true, 7, 7, 3, 7),
        ("Alchemist Savant", 5, 4, true, 2, 4, 1, 4),
        ("Flayerspawn Psychic", 10, 6, true, 7, 3, 3, 7),
        ("Ectopic Adept", 5, 6, true, 3, 1, 1, 4),
        ("Quori Mindhunter", 5, 8, true, 3, 1, 1, 4),
        ("Darkwood Stalker", 10, 8, true, 10, 7, 7, 3),
        ("Mindspy", 5, 8, true, 5, 1, 1, 4),
        ("Master Inquisitive", 5, 8, true, 3, 1, 4, 4),
    ];

    assert_eq!(minmax_classes.len(), 122);
    assert_eq!(
        pcgen_engine::minmax_cases::MinMaxBuildCase::load_all()
            .unwrap()
            .len(),
        78
    );
    for (
        name,
        max_lvl,
        hd,
        is_prestige,
        expected_bab,
        expected_fort,
        expected_ref,
        expected_will,
    ) in minmax_classes
    {
        let cls = e
            .pack
            .classes
            .get(name)
            .unwrap_or_else(|| panic!("Missing MinMax class `{name}`"));
        assert_eq!(cls.max_level, max_lvl, "{name} max_level");
        assert_eq!(cls.hit_die, format!("d{hd}"), "{name} hit_die");
        assert_eq!(cls.is_prestige, is_prestige, "{name} is_prestige");

        let entity = e
            .pack
            .entities
            .iter()
            .find(|entity| entity.name == name && entity.metadata.class_magic.is_some())
            .unwrap();
        let magic = entity.metadata.class_magic.as_ref().unwrap();
        assert_eq!(
            magic.progression.len(),
            max_lvl as usize,
            "{name} progression rows"
        );
        for (index, row) in magic.progression.iter().enumerate() {
            assert_eq!(row.level, index as u32 + 1, "{name} progression order");
            assert!(
                !row.name.is_empty() && !row.summary.is_empty(),
                "{name} sourced feature row"
            );
        }
        let mut d = CharacterDraft {
            race_id: "Human".into(),
            alignment: "LE".into(),
            stats: ["STR", "DEX", "CON", "INT", "WIS", "CHA"]
                .map(|s| (s.into(), 20))
                .into_iter()
                .collect(),
            ..Default::default()
        };
        for lvl in 1..=max_lvl {
            d.advancement.push(AdvancementFrame::single(
                lvl,
                name,
                lvl,
                ((hd / 2) + 1) as i32,
                0,
            ));
            let s = e.evaluate(&d);
            assert_eq!(s.total_level, lvl);
            let expected_level_bab = if expected_bab == max_lvl as i32 {
                lvl as i32
            } else if expected_bab == (max_lvl / 2) as i32 {
                (lvl / 2) as i32
            } else {
                (lvl * 3 / 4) as i32
            };
            assert_eq!(s.base_attack_bonus, expected_level_bab, "{name} BAB L{lvl}");
            for (save, final_value) in [
                ("Fortitude", expected_fort),
                ("Reflex", expected_ref),
                ("Will", expected_will),
            ] {
                let expected = if final_value == (2 + max_lvl / 2) as i32 {
                    (2 + lvl / 2) as i32
                } else {
                    (lvl / 3) as i32
                };
                assert_eq!(s.saves[save], expected + 5, "{name} {save} L{lvl}");
            }
            if lvl == max_lvl {
                assert_eq!(
                    s.base_attack_bonus, expected_bab,
                    "{name} BAB at L{max_lvl}"
                );
                assert_eq!(
                    s.saves["Fortitude"],
                    expected_fort + 5,
                    "{name} Fort at L{max_lvl}"
                );
                assert_eq!(
                    s.saves["Reflex"],
                    expected_ref + 5,
                    "{name} Ref at L{max_lvl}"
                );
                assert_eq!(
                    s.saves["Will"],
                    expected_will + 5,
                    "{name} Will at L{max_lvl}"
                );
            }
        }
    }

    // 2. Verify all 177 MinMax Forum Feats are registered in the compiled rulepack
    let minmax_feats = [
        "Devoted Tracker",
        "Sword of the Arcane Order",
        "Battle Blessing",
        "Touchstone",
        "Heat Endurance",
        "Searing Spell",
        "Shadowblade",
        "Gloom Razor",
        "Flick of the Wrist",
        "Darkstalker",
        "Planar Touchstone",
        "Song of the White Raven",
        "Melodic Casting",
        "Captivating Melody",
        "Lyric Spell",
        "Extra Music",
        "Snowflake Wardance",
        "Dragonfire Inspiration",
        "Song of the Heart",
        "Words of Creation",
        "Shadow Weave Magic",
        "Favored Mystery",
        "Shadow Cast",
        "Brutal Throw",
        "Draconic Aura",
        "Double Draconic Aura",
        "Ethran",
        "Magical Training",
        "Southern Magician",
        "Alternative Source Spell",
        "Insidious Magic",
        "Tenacious Magic",
        "Pernicious Magic",
        "Supernatural Transformation",
        "Inquisitor",
        "Psicrystal Affinity",
        "Extraordinary Artisan",
        "Legendary Artisan",
        "Magical Artisan",
        "Wand Surge",
        "Zen Archery",
        "Woodland Archer",
        "Greenbound Summoning",
        "Ashbound",
        "Eldritch Glaive",
        "Quicken Spell-Like Ability",
        "Shape Soulmeld",
        "Open Least Chakra",
        "Practiced Spellcaster",
        "Arcane Strike",
        "Minor Shapeshift",
        "Destructive Rage",
        "Intimidating Rage",
        "Leap Attack",
        "Shock Trooper",
        "Extra Rage",
        "Steadfast Determination",
        "Swift Hunter",
        "Daring Outlaw",
        "Improved Skirmish",
        "Travel Devotion",
        "Knowledge Devotion",
        "Greater Manyshot",
        "Mindsight",
        "Arcane Thesis",
        "Practical Metamagic",
        "Easy Metamagic",
        "Twin Spell",
        "Energy Admixture",
        "Split Ray",
        "Fell Drain",
        "Signature Spell",
        "Cooperative Spell",
        "Ascetic Mage",
        "Divine Might",
        "Practiced Manifester",
        "Overchannel",
        "Talented",
        "Psionic Meditation",
        "Linked Power",
        "Expanded Knowledge",
        "Rapidstrike",
        "Improved Rapidstrike",
        "Robilar's Gambit",
        "Karmic Strike",
        "Stand Still",
        "Adaptive Style",
        "Extra Granted Maneuver",
        "Ocular Spell",
        "Invisible Spell",
        "Reach Spell",
        "Metamagic School Focus",
        "Extra Turning",
        "Improved Binding",
        "Expel Vestige",
        "Able Learner",
        "Font of Inspiration",
        "Natural Spell",
        "Augment Summoning",
        "Assume Supernatural Ability",
        "Beckon the Frozen",
        "Cloudy Conjuration",
        "Stormguard Warrior",
        "Clarion Commander",
        "Elven Spell Lore",
        "Snowcasting",
        "Frozen Magic",
        "Cold Focus",
        "Greater Cold Focus",
        "Piercing Cold",
        "Flash Frost Spell",
        "Companion Spellbond",
        "Blade Meditation",
        "Two-Weapon Rend",
        "Oversized Two-Weapon Fighting",
        "Boost Construct",
        "Psicrystal Containment",
        "Monastic Training",
        "Tashalatora",
        "Superior Unarmed Strike",
        "Snap Kick",
        "Carmendine Monk",
        "Wild Talent",
        "Born of the Three Thunders",
        "Residual Magic",
        "Craven",
        "Staggering Strike",
        "Imperious Command",
        "Dead Eye",
        "Frozen Berserker",
        "Blazing Berserker",
        "Cobalt Rage",
        "Azure Toughness",
        "Cobalt Power",
        "Midnight Augmentation",
        "Midnight Metamagic",
        "Psycarnum Infusion",
        "Mountain Warrior",
        "Sharp-Shooting",
        "Ranged Pin",
        "Able Sniper",
        "Cobalt Expertise",
        "Sapphire Smite",
        "Cobalt Charge",
        "Incarnum Spellshaping",
        "Open Lesser Chakra",
        "Open Greater Chakra",
        "Expanded Soulmeld Capacity",
        "Ascetic Knight",
        "Ascetic Hunter",
        "Ascetic Stalker",
        "Fiery Fist",
        "Ki Blast",
        "Storm Magic",
        "Purify Spell",
        "Consecrate Spell",
        "Stone Power",
        "Share Soulmeld",
        "Skill Knowledge",
        "Underfoot Combat",
        "Confound the Big Folk",
        "Utterance Focus",
        "Empower Utterance",
        "Extend Utterance",
        "Quicken Utterance",
        "Illithid Heritage",
        "Illithid Skin",
        "Illithid Blast",
        "Illithid Grapple",
        "Ectopic Form",
        "Dwarven Armor Proficiency",
        "Phantom Spark",
        "Investigate",
        "Research",
        "Urban Tracking",
        "Action Boost",
        "Heroic Spirit",
    ];
    assert_eq!(minmax_feats.len(), 177);
    for feat in minmax_feats {
        assert!(
            e.pack
                .entities
                .iter()
                .any(|ent| ent.name.eq_ignore_ascii_case(feat)),
            "Missing MinMax feat `{feat}`"
        );
    }

    // 3. Audit all 78 canonical 20-level MinMax Forum Builds end-to-end
    for id in [
        "sorcadin",
        "ubercharger",
        "swift-hunter",
        "ultimate-magus",
        "killer-gnome",
        "ur-theurge",
        "ruby-knight-windicator",
        "king-of-smack",
        "mailman",
        "rainbow-warsnake",
        "jade-phoenix-gish",
        "codzilla-dmm-cleric",
        "anima-mage",
        "bear-warrior-warshaper",
        "chameleon-factotum",
        "daring-outlaw-dervish",
        "cerebremancer-theurge",
        "swiftblade-gish",
        "planar-shepherd",
        "hellfire-glaivelock",
        "blastificer",
        "bear-fist-brawler",
        "soulbow-zen-archer",
        "malconvoker-summoner",
        "dweomerkeeper-cheater",
        "spelldancer-persister",
        "ordained-holy-warrior",
        "halruaan-circle-archmage",
        "thrallherd-overlord",
        "diplomancer-aura-king",
        "sublime-fochlucan-lyrist",
        "dragonfire-snowflake-bard",
        "noctumancer-shadow-lord",
        "spell-to-power-erudite",
        "hulking-bloodstorm-hurler",
        "uncanny-legacy-hellfire",
        "dweomerkeeper-supernatural-spell",
        "suel-arcanamach-virtuoso",
        "shadow-pouncer-shadowlord",
        "supermount-halfling-outrider",
        "sand-shaper-dry-lich",
        "thrallherd-mind-controller",
        "arcane-hierophant-theurge",
        "frost-mage-cryomancer",
        "wild-fatespinner-savant",
        "revenant-tempest-whirlwind",
        "anarchic-constructor-savant",
        "warmind-sweeping-slayer",
        "enlightened-fist-carmendine",
        "tashalatora-zuoken-monk",
        "runescarred-natures-warrior",
        "bone-knight-templar",
        "geometer-elemental-savant",
        "invisible-scarlet-corsair",
        "shadow-adept-wyrm-wizard",
        "stormlord-hammer-moradin",
        "frostrager-totem-rager",
        "cragtop-bow-initiate",
        "nightsong-exemplar-infiltrator",
        "midnight-wyrm-savant",
        "sapphire-forgemaster-hierarch",
        "soulcaster-blood-magus",
        "sacred-fist-tattooed-monk",
        "knight-phantom-cavalier",
        "hospitaler-cavalier-champion",
        "blood-magus-skin-acolyte",
        "green-star-silver-pyromancer",
        "stormcaster-wavekeeper-tempest",
        "dread-pirate-legendary-captain",
        "bloodhound-dark-hunter",
        "brimstone-fiendbinder-truenamer",
        "fiendbinder-brimstone-overlord",
        "shining-blade-exorcist",
        "windwalker-darkwood-stalker",
        "alchemist-savant-exorcist",
        "flayerspawn-ectopic-adept",
        "quori-mindhunter-ectopic",
        "mindspy-master-inquisitive",
    ] {
        let summary = e
            .case_summary(id)
            .unwrap_or_else(|err| panic!("case_summary({id}) failed: {err}"));
        let errors = summary.acquisition.errors();
        assert!(
            errors.is_empty(),
            "MinMax build `{id}` had failed acquisition decisions: {errors:?}"
        );
        assert!(
            !summary.claims.is_empty(),
            "MinMax build `{id}` should report verified claims"
        );
    }

    // Wave 6: actual numerical values; acquisition evidence is audited above.
    {
        let d = pcgen_engine::minmax_cases::MinMaxBuildCase::load("sublime-fochlucan-lyrist")
            .unwrap()
            .character(20);
        let snap = e.evaluate(&d);
        assert_eq!(snap.base_attack_bonus, 15, "sublime-fochlucan-lyrist BAB");
        assert_eq!(
            snap.variables
                .get("FochlucanLyristBardicMusicAdvance")
                .copied(),
            Some(9),
            "sublime-fochlucan-lyrist: FochlucanLyristBardicMusicAdvance"
        );
        assert_eq!(
            snap.variables.get("FochlucanUnboundActive").copied(),
            Some(1),
            "sublime-fochlucan-lyrist: FochlucanUnboundActive"
        );
        let mut errors = Vec::new();
        let tracks = pcgen_engine::magic::casting_levels(&e.pack, &d, &mut errors);
        assert!(errors.is_empty(), "{errors:?}");
        assert_eq!(tracks.get("Sublime Chord"), Some(&10));
        assert_eq!(tracks.get("Druid"), Some(&15));
        assert!(snap.spell_slots["Sublime Chord|9"] > 0);
        assert!(snap.spell_slots["Druid|8"] > 0);
        assert_eq!(
            e.bardic_music_daily_limit(&d),
            12,
            "Bard 2 + Sublime Chord 1 + Lyrist 9"
        );
    }
    {
        let d = pcgen_engine::minmax_cases::MinMaxBuildCase::load("dragonfire-snowflake-bard")
            .unwrap()
            .character(20);
        let snap = e.evaluate(&d);
        assert_eq!(snap.base_attack_bonus, 16, "dragonfire-snowflake-bard BAB");
        assert_eq!(
            snap.variables.get("LyricThaumaturgeSpellSecrets").copied(),
            Some(2),
            "dragonfire-snowflake-bard: LyricThaumaturgeSpellSecrets"
        );
        assert_eq!(
            snap.variables
                .get("LyricThaumaturgeSonicMightActive")
                .copied(),
            Some(1),
            "dragonfire-snowflake-bard: LyricThaumaturgeSonicMightActive"
        );
        let mut errors = Vec::new();
        let tracks = pcgen_engine::magic::casting_levels(&e.pack, &d, &mut errors);
        assert!(errors.is_empty(), "{errors:?}");
        assert_eq!(tracks.get("Bard"), Some(&14));
        assert_eq!(
            e.bardic_music_daily_limit(&d),
            22,
            "Bard 8 + Lyric 6 + two Extra Music feats"
        );
    }
    {
        let d = pcgen_engine::minmax_cases::MinMaxBuildCase::load("noctumancer-shadow-lord")
            .unwrap()
            .character(20);
        let snap = e.evaluate(&d);
        assert_eq!(
            snap.variables.get("ShadowcasterMysteryLevel").copied(),
            Some(13),
            "noctumancer-shadow-lord: ShadowcasterMysteryLevel"
        );
        assert_eq!(
            snap.variables
                .get("NoctumancerInnateCounterspellUses")
                .copied(),
            Some(3),
            "noctumancer-shadow-lord: NoctumancerInnateCounterspellUses"
        );
        assert_eq!(
            snap.variables
                .get("NoctumancerEldritchVortexActive")
                .copied(),
            Some(1),
            "noctumancer-shadow-lord: NoctumancerEldritchVortexActive"
        );
        let mut errors = Vec::new();
        let tracks = pcgen_engine::magic::casting_levels(&e.pack, &d, &mut errors);
        assert!(errors.is_empty(), "{errors:?}");
        assert_eq!(tracks.get("Wizard"), Some(&17));
        assert_eq!(snap.caster_levels.get("Wizard"), Some(&20));
        assert!(snap.spell_slots["Wizard|9"] > 0);
    }
    {
        let d = pcgen_engine::minmax_cases::MinMaxBuildCase::load("spell-to-power-erudite")
            .unwrap()
            .character(20);
        let snap = e.evaluate(&d);
        assert_eq!(snap.base_attack_bonus, 10, "spell-to-power-erudite BAB");
        assert_eq!(
            snap.variables.get("EruditeUniquePowersPerDay").copied(),
            Some(11),
            "spell-to-power-erudite: EruditeUniquePowersPerDay"
        );
        assert_eq!(
            snap.variables.get("EruditeMaxPowerLevel").copied(),
            Some(9),
            "spell-to-power-erudite: EruditeMaxPowerLevel"
        );
        assert_eq!(
            snap.variables.get("EruditeBonusFeatsCount").copied(),
            Some(5),
            "spell-to-power-erudite: EruditeBonusFeatsCount"
        );
        let mut errors = Vec::new();
        let tracks = pcgen_engine::magic::casting_levels(&e.pack, &d, &mut errors);
        assert!(errors.is_empty(), "{errors:?}");
        assert!(tracks.is_empty());
        assert_eq!(snap.manifester_levels["Erudite"], 20);
        assert_eq!(
            snap.power_points["Erudite"], 393,
            "343 base plus INT 20 bonus points"
        );
        assert!(!snap.caster_levels.contains_key("Erudite"));
        assert!(
            snap.powers_known["Erudite"].is_empty(),
            "No powers were recorded as learned"
        );
    }
    {
        let d = pcgen_engine::minmax_cases::MinMaxBuildCase::load("hulking-bloodstorm-hurler")
            .unwrap()
            .character(20);
        let snap = e.evaluate(&d);
        assert_eq!(snap.base_attack_bonus, 20, "hulking-bloodstorm-hurler BAB");
        assert_eq!(
            snap.variables.get("ReallyThrowAnythingActive").copied(),
            Some(1),
            "hulking-bloodstorm-hurler: ReallyThrowAnythingActive"
        );
        assert_eq!(
            snap.variables.get("HulkingHurlerTricksKnown").copied(),
            Some(3),
            "hulking-bloodstorm-hurler: HulkingHurlerTricksKnown"
        );
        assert_eq!(
            snap.variables.get("OverburdenedHeaveActive").copied(),
            Some(1),
            "hulking-bloodstorm-hurler: OverburdenedHeaveActive"
        );
        assert_eq!(
            snap.variables.get("ThunderousThrowMeleeRanged").copied(),
            Some(1),
            "hulking-bloodstorm-hurler: ThunderousThrowMeleeRanged"
        );
        assert_eq!(
            snap.variables.get("LightningRicochetFullAttack").copied(),
            Some(1),
            "hulking-bloodstorm-hurler: LightningRicochetFullAttack"
        );
        assert_eq!(
            snap.variables.get("BladeStormHitAll").copied(),
            Some(1),
            "hulking-bloodstorm-hurler: BladeStormHitAll"
        );
        let mut errors = Vec::new();
        let tracks = pcgen_engine::magic::casting_levels(&e.pack, &d, &mut errors);
        assert!(errors.is_empty(), "{errors:?}");
        assert!(tracks.is_empty());
        assert_eq!(d.level_in_class("Hulking Hurler"), 3);
    }
    {
        let d = pcgen_engine::minmax_cases::MinMaxBuildCase::load("uncanny-legacy-hellfire")
            .unwrap()
            .character(20);
        let snap = e.evaluate(&d);
        assert_eq!(
            snap.variables.get("HellfireBlastBonusDice").copied(),
            Some(6),
            "uncanny-legacy-hellfire: HellfireBlastBonusDice"
        );
        assert_eq!(
            snap.variables
                .get("UncannyTricksterEffectiveClassAdvance")
                .copied(),
            Some(2),
            "uncanny-legacy-hellfire: UncannyTricksterEffectiveClassAdvance"
        );
        assert_eq!(
            snap.variables
                .get("LegacyChampionEffectiveClassAdvance")
                .copied(),
            Some(5),
            "uncanny-legacy-hellfire: LegacyChampionEffectiveClassAdvance"
        );
        let mut errors = Vec::new();
        let tracks = pcgen_engine::magic::casting_levels(&e.pack, &d, &mut errors);
        assert!(errors.is_empty(), "{errors:?}");
        assert_eq!(tracks.get("Warlock"), Some(&16));
        let extra_dice = 2
            * (snap.variables["UncannyTricksterEffectiveClassAdvance"]
                + snap.variables["LegacyChampionEffectiveClassAdvance"]);
        assert_eq!(extra_dice, 14);
        assert_eq!(snap.variables["HellfireBlastBonusDice"] + extra_dice, 20);
        assert_eq!(
            d.level_in_class("Hellfire Warlock"),
            3,
            "The optional probe must not change the native cap"
        );
        let report = e.case_summary("uncanny-legacy-hellfire").unwrap();
        assert!(report
            .claims
            .iter()
            .any(|(_, text)| text.contains("20d6 only under the stated DM ruling")));
    }

    // Wave 7 numerical acceptance; explicit pending entry rulings remain visible.
    {
        let d =
            pcgen_engine::minmax_cases::MinMaxBuildCase::load("dweomerkeeper-supernatural-spell")
                .unwrap()
                .character(20);
        let snap = e.evaluate(&d);
        assert_eq!(
            snap.variables.get("DweomerkeeperMantleOfSpellsCount"),
            Some(&5),
            "dweomerkeeper-supernatural-spell: DweomerkeeperMantleOfSpellsCount"
        );
        assert_eq!(
            snap.variables.get("DweomerkeeperSupernaturalSpellUses"),
            Some(&4),
            "dweomerkeeper-supernatural-spell: DweomerkeeperSupernaturalSpellUses"
        );
        assert_eq!(
            snap.variables.get("DweomerkeeperCloakOfMysteriesReduction"),
            Some(&1),
            "dweomerkeeper-supernatural-spell: DweomerkeeperCloakOfMysteriesReduction"
        );
        let mut errors = Vec::new();
        let tracks = pcgen_engine::magic::casting_levels(&e.pack, &d, &mut errors);
        assert!(errors.is_empty(), "{errors:?}");
        assert_eq!(tracks["Cleric"], 19);
        assert!(snap.spell_slots["Cleric|9"] > 0);
    }
    {
        let d = pcgen_engine::minmax_cases::MinMaxBuildCase::load("suel-arcanamach-virtuoso")
            .unwrap()
            .character(20);
        let snap = e.evaluate(&d);
        assert_eq!(
            snap.variables
                .get("SuelArcanamachIgnoreSpellFailurePercent"),
            Some(&10),
            "suel-arcanamach-virtuoso: SuelArcanamachIgnoreSpellFailurePercent"
        );
        assert_eq!(
            snap.variables.get("SuelArcanamachTenaciousSpellsBonus"),
            Some(&6),
            "suel-arcanamach-virtuoso: SuelArcanamachTenaciousSpellsBonus"
        );
        assert_eq!(
            snap.variables.get("SuelArcanamachExtendedSpellstrength"),
            Some(&1),
            "suel-arcanamach-virtuoso: SuelArcanamachExtendedSpellstrength"
        );
        assert_eq!(
            snap.variables.get("VirtuosoPerformanceUses"),
            Some(&4),
            "suel-arcanamach-virtuoso: VirtuosoPerformanceUses"
        );
        assert_eq!(
            snap.variables.get("VirtuosoSustainingSong"),
            Some(&1),
            "suel-arcanamach-virtuoso: VirtuosoSustainingSong"
        );
        assert_eq!(
            snap.variables.get("AbjurantArmorBonus"),
            Some(&5),
            "suel-arcanamach-virtuoso: AbjurantArmorBonus"
        );
        let mut errors = Vec::new();
        let tracks = pcgen_engine::magic::casting_levels(&e.pack, &d, &mut errors);
        assert!(errors.is_empty(), "{errors:?}");
        assert_eq!(tracks["Suel Arcanamach"], 9);
        assert_eq!(tracks["Sublime Chord"], 4);
        assert_eq!(e.bardic_music_daily_limit(&d), 5);
    }
    {
        let d = pcgen_engine::minmax_cases::MinMaxBuildCase::load("shadow-pouncer-shadowlord")
            .unwrap()
            .character(20);
        let snap = e.evaluate(&d);
        assert_eq!(
            snap.base_attack_bonus, 15,
            "shadow-pouncer-shadowlord standard BAB"
        );
        assert_eq!(
            snap.variables.get("MasterThrowerThrownWeaponTricks"),
            Some(&3),
            "shadow-pouncer-shadowlord: MasterThrowerThrownWeaponTricks"
        );
        assert_eq!(
            snap.variables.get("MasterThrowerWeakSpotTouchAttack"),
            Some(&1),
            "shadow-pouncer-shadowlord: MasterThrowerWeakSpotTouchAttack"
        );
        assert_eq!(
            snap.variables.get("ShadowlordShadowJumpFeet"),
            Some(&120),
            "shadow-pouncer-shadowlord: ShadowlordShadowJumpFeet"
        );
        assert_eq!(
            snap.variables.get("ShadowlordShadowPounce"),
            Some(&1),
            "shadow-pouncer-shadowlord: ShadowlordShadowPounce"
        );
        assert_eq!(
            snap.variables.get("ShadowlordDeathAttackDice"),
            Some(&1),
            "shadow-pouncer-shadowlord: ShadowlordDeathAttackDice"
        );
        assert_eq!(
            snap.variables.get("CrintiShadowPounce"),
            Some(&1),
            "shadow-pouncer-shadowlord: CrintiShadowPounce"
        );
        assert_eq!(
            snap.variables.get("CrintiSuddenStrikeDice"),
            Some(&3),
            "shadow-pouncer-shadowlord: CrintiSuddenStrikeDice"
        );
        assert_eq!(
            snap.variables.get("ShadowbladeDexToDamageActive"),
            Some(&1),
            "shadow-pouncer-shadowlord: ShadowbladeDexToDamageActive"
        );
        let mut errors = Vec::new();
        let tracks = pcgen_engine::magic::casting_levels(&e.pack, &d, &mut errors);
        assert!(errors.is_empty(), "{errors:?}");
        assert!(tracks.is_empty() || !tracks.contains_key("Cleric"));
    }
    {
        let d = pcgen_engine::minmax_cases::MinMaxBuildCase::load("supermount-halfling-outrider")
            .unwrap()
            .character(20);
        let snap = e.evaluate(&d);
        assert_eq!(
            snap.base_attack_bonus, 20,
            "supermount-halfling-outrider standard BAB"
        );
        assert_eq!(
            snap.variables
                .get("HalflingOutriderMountAndCompanionLevelBonus"),
            Some(&10),
            "supermount-halfling-outrider: HalflingOutriderMountAndCompanionLevelBonus"
        );
        assert_eq!(
            snap.variables.get("HalflingOutriderDefensiveRidingBonus"),
            Some(&4),
            "supermount-halfling-outrider: HalflingOutriderDefensiveRidingBonus"
        );
        assert_eq!(
            snap.variables.get("HalflingOutriderFullMountedAttack"),
            Some(&1),
            "supermount-halfling-outrider: HalflingOutriderFullMountedAttack"
        );
        assert_eq!(
            snap.variables.get("DevotedTrackerSupermountActive"),
            Some(&1),
            "supermount-halfling-outrider: DevotedTrackerSupermountActive"
        );
        assert_eq!(
            snap.variables.get("BeastmasterEffectiveDruidLevel"),
            Some(&4),
            "supermount-halfling-outrider: BeastmasterEffectiveDruidLevel"
        );
        let mut errors = Vec::new();
        let tracks = pcgen_engine::magic::casting_levels(&e.pack, &d, &mut errors);
        assert!(errors.is_empty(), "{errors:?}");
        assert!(tracks.is_empty() || !tracks.contains_key("Cleric"));
    }
    {
        let d = pcgen_engine::minmax_cases::MinMaxBuildCase::load("sand-shaper-dry-lich")
            .unwrap()
            .character(20);
        let snap = e.evaluate(&d);
        assert_eq!(
            snap.variables.get("SandShaperDesertInsightSpellsKnown"),
            Some(&25),
            "sand-shaper-dry-lich: SandShaperDesertInsightSpellsKnown"
        );
        assert_eq!(
            snap.variables.get("WalkerDesiccatingTouchDice"),
            Some(&5),
            "sand-shaper-dry-lich: WalkerDesiccatingTouchDice"
        );
        assert_eq!(
            snap.variables.get("WalkerCreateSandGolem"),
            Some(&1),
            "sand-shaper-dry-lich: WalkerCreateSandGolem"
        );
        assert_eq!(
            snap.variables.get("WalkerDryLichApotheosis"),
            Some(&1),
            "sand-shaper-dry-lich: WalkerDryLichApotheosis"
        );
        assert_eq!(
            snap.variables.get("SearingSpellIgnoreFireResistance"),
            Some(&1),
            "sand-shaper-dry-lich: SearingSpellIgnoreFireResistance"
        );
        let mut errors = Vec::new();
        let tracks = pcgen_engine::magic::casting_levels(&e.pack, &d, &mut errors);
        assert!(errors.is_empty(), "{errors:?}");
        assert_eq!(tracks["Cleric"], 11);
        assert_eq!(tracks["Wizard"], 6);
    }
    {
        let d = pcgen_engine::minmax_cases::MinMaxBuildCase::load("thrallherd-mind-controller")
            .unwrap()
            .character(20);
        let snap = e.evaluate(&d);
        assert_eq!(
            snap.variables.get("ThrallherdThrallCount"),
            Some(&2),
            "thrallherd-mind-controller: ThrallherdThrallCount"
        );
        assert_eq!(
            snap.variables.get("ThrallherdSuperiorDominate"),
            Some(&1),
            "thrallherd-mind-controller: ThrallherdSuperiorDominate"
        );
        assert_eq!(
            snap.variables.get("MindsightRangeFeet"),
            Some(&100),
            "thrallherd-mind-controller: MindsightRangeFeet"
        );
        assert_eq!(
            snap.variables.get("ExpandedKnowledgePowersCount"),
            Some(&2),
            "thrallherd-mind-controller: ExpandedKnowledgePowersCount"
        );
        assert_eq!(
            snap.variables.get("ThrallherdLeadershipScore"),
            Some(&35),
            "thrallherd-mind-controller: ThrallherdLeadershipScore"
        );
        let mut errors = Vec::new();
        let tracks = pcgen_engine::magic::casting_levels(&e.pack, &d, &mut errors);
        assert!(errors.is_empty(), "{errors:?}");
        assert!(tracks.is_empty());
        let mut raw = d.clone();
        raw.build_history = None;
        raw.abilities
            .retain(|(_, name)| name != "Practiced Manifester (Psion)");
        assert_eq!(e.evaluate(&raw).manifester_levels["Psion"], 18);
        assert_eq!(pcgen_core::base_power_points("Psion", 18), 280);
        assert_eq!(snap.manifester_levels["Psion"], 20);
        assert_eq!(snap.power_points["Psion"], 330);
    }

    // 4. Verify specific mechanical assertions on the 12 MinMax Forum Builds
    // 4a. Sorcadin: BAB 16, Sorcerer effective level 18, Sorcerer CL 20 (with Practiced Spellcaster)
    let sorcadin = pcgen_engine::minmax_cases::MinMaxBuildCase::load("sorcadin")
        .unwrap()
        .character(20);
    let sorc_snap = e.evaluate(&sorcadin);
    let mut sorc_errs = Vec::new();
    let sorc_tracks = pcgen_engine::magic::casting_levels(&e.pack, &sorcadin, &mut sorc_errs);
    assert_eq!(sorc_snap.base_attack_bonus, 16);
    assert_eq!(sorc_tracks["Sorcerer"], 18);
    assert_eq!(
        sorc_snap.caster_levels["Sorcerer"], 20,
        "Practiced Spellcaster (Sorcerer) should bring Sorcadin CL to 20"
    );
    assert_eq!(sorc_snap.variables["SpellswordIgnoreASF"], 10);
    assert_eq!(sorc_snap.variables["AbjurantArmorBonus"], 5);
    assert!(sorc_snap.turning.is_some());

    // 4b. Ubercharger: BAB 20, Frenzy +10 STR, 5/day
    let ubercharger = pcgen_engine::minmax_cases::MinMaxBuildCase::load("ubercharger")
        .unwrap()
        .character(20);
    let uber_snap = e.evaluate(&ubercharger);
    assert_eq!(uber_snap.base_attack_bonus, 20);
    assert_eq!(uber_snap.variables["FrenzyStrBonus"], 10);
    assert_eq!(uber_snap.variables["FrenzyUsesPerDay"], 5);

    // 4c. Swift Hunter: Scout 4 / Ranger 16 -> BAB 19, Skirmish 7d6 (5d6 + 2d6 Improved Skirmish), +5 AC, Favored Enemy level 20
    let swift_hunter = pcgen_engine::minmax_cases::MinMaxBuildCase::load("swift-hunter")
        .unwrap()
        .character(20);
    let sh_snap = e.evaluate(&swift_hunter);
    assert_eq!(sh_snap.base_attack_bonus, 19);
    assert_eq!(sh_snap.variables["SwiftHunterFavoredEnemyLevel"], 20);
    let (eff_skirmish, skirmish_dice, skirmish_ac) = e.skirmish_summary(&swift_hunter);
    assert_eq!(eff_skirmish, 20);
    assert_eq!(
        skirmish_dice, 5,
        "Scout 4 + Ranger 16 with Swift Hunter = 5d6 base skirmish"
    );
    assert_eq!(skirmish_ac, 5, "Scout 4 + Ranger 16 = +5 skirmish AC");

    // 4d. Ultimate Magus: Beguiler 1 / Wizard 4 / Ultimate Magus 10 / Archmage 5
    // With Practiced Spellcaster (Beguiler), UM 1 & UM 4 advance Wizard, UM 7 advances Beguiler:
    // Wizard effective level = 4 + 9 (UM) + 5 (Archmage) = 18; Beguiler effective level = 1 + 8 (UM) = 9
    let um = pcgen_engine::minmax_cases::MinMaxBuildCase::load("ultimate-magus")
        .unwrap()
        .character(20);
    let um_snap = e.evaluate(&um);
    let mut um_errs = Vec::new();
    let um_tracks = pcgen_engine::magic::casting_levels(&e.pack, &um, &mut um_errs);
    assert_eq!(um_tracks["Wizard"], 18);
    assert_eq!(um_tracks["Beguiler"], 9);
    assert_eq!(um_snap.variables["UltimateMagusSpellPower"], 4);
    assert_eq!(
        um_snap.caster_levels["Wizard"], 22,
        "Wizard 18 + Arcane Spell Power (+4) = CL 22"
    );

    // 4e. Killer Gnome: Wizard 3 / Master Specialist 4 / Shadowcraft Mage 5 / Archmage 3 / Incantatrix 5 -> 20/20 Wizard
    let kg = pcgen_engine::minmax_cases::MinMaxBuildCase::load("killer-gnome")
        .unwrap()
        .character(20);
    let kg_snap = e.evaluate(&kg);
    let mut kg_errs = Vec::new();
    let kg_tracks = pcgen_engine::magic::casting_levels(&e.pack, &kg, &mut kg_errs);
    assert_eq!(kg_tracks["Wizard"], 20);
    assert_eq!(kg_snap.variables["ShadowIllusionRealityBonus"], 20);
    assert_eq!(kg_snap.variables["CloakOfShadowMissChance"], 40);

    // 4f. Ur-Theurge: Wizard 5 / Mindbender 1 / Ur-Priest 2 / Mystic Theurge 8 / Archmage 4
    // Dual 9th-level Arcane (Wizard 18) & 9th-level Divine (Ur-Priest 10)
    let ut = pcgen_engine::minmax_cases::MinMaxBuildCase::load("ur-theurge")
        .unwrap()
        .character(20);
    let ut_snap = e.evaluate(&ut);
    let mut ut_errs = Vec::new();
    let ut_tracks = pcgen_engine::magic::casting_levels(&e.pack, &ut, &mut ut_errs);
    assert_eq!(ut_tracks["Wizard"], 18);
    assert_eq!(ut_tracks["Ur-Priest"], 10);
    assert!(ut_snap.spell_slots["Wizard|9"] >= 2);
    assert_eq!(ut_snap.spell_slots["Ur-Priest|9"], 1);
    assert_eq!(ut_snap.variables["TelepathyRangeFeet"], 100);
    assert_eq!(ut_snap.variables["UrPriestDivineSR"], 0); // Ur-Priest class level is 2 (casting level is 10)

    // 4g. Ruby Knight Windicator: Cleric 4 / Crusader 1 / Ruby Knight Vindicator 10 / Sacred Exorcist 5
    // BAB 17, Cleric effective level 17 (9th-level spells), CL 20 (Practiced Spellcaster), Crusader IL 15
    let rkw = pcgen_engine::minmax_cases::MinMaxBuildCase::load("ruby-knight-windicator")
        .unwrap()
        .character(20);
    let rkw_snap = e.evaluate(&rkw);
    let mut rkw_errs = Vec::new();
    let rkw_tracks = pcgen_engine::magic::casting_levels(&e.pack, &rkw, &mut rkw_errs);
    assert_eq!(rkw_snap.base_attack_bonus, 17);
    assert_eq!(rkw_tracks["Cleric"], 17);
    assert_eq!(rkw_snap.caster_levels["Cleric"], 20);
    assert!(rkw_snap.spell_slots["Cleric|9"] >= 2);
    assert_eq!(e.initiator_level(&rkw, "Crusader", 20).unwrap(), 15);

    // 4h. King of Smack: Psychic Warrior 10 / Slayer 10
    // BAB 17, Effective Manifester Level 19 (10 + 9), ML 20 with Practiced Manifester
    let kos = pcgen_engine::minmax_cases::MinMaxBuildCase::load("king-of-smack")
        .unwrap()
        .character(20);
    let kos_snap = e.evaluate(&kos);
    assert_eq!(kos_snap.base_attack_bonus, 17);
    assert_eq!(kos_snap.variables["SlayerFavoredEnemyBonus"], 8);
    assert_eq!(kos_snap.variables["SlayerLucidBufferBonus"], 4);
    assert_eq!(kos_snap.manifester_levels["Psychic Warrior"], 20);
    assert!(kos_snap.power_points["Psychic Warrior"] >= 127);

    // 4i. The Mailman: Sorcerer 6 / Mindbender 1 / Incantatrix 10 / Archmage 3
    // BAB 9, Sorcerer 20/20, Telepathy 100 ft
    let mailman = pcgen_engine::minmax_cases::MinMaxBuildCase::load("mailman")
        .unwrap()
        .character(20);
    let mm_snap = e.evaluate(&mailman);
    let mut mm_errs = Vec::new();
    let mm_tracks = pcgen_engine::magic::casting_levels(&e.pack, &mailman, &mut mm_errs);
    assert_eq!(mm_snap.base_attack_bonus, 9);
    assert_eq!(mm_tracks["Sorcerer"], 20);
    assert_eq!(mm_snap.caster_levels["Sorcerer"], 20);
    assert_eq!(mm_snap.variables["TelepathyRangeFeet"], 100);

    // 4j. Rainbow Warsnake: Warmage 6 / Rainbow Servant 10 / Sacred Exorcist 1 / Abjurant Champion 3
    // BAB 11, Warmage effective level 16 (20 CL with Practiced Spellcaster), Cleric spell list access, Turn Undead active
    let rws = pcgen_engine::minmax_cases::MinMaxBuildCase::load("rainbow-warsnake")
        .unwrap()
        .character(20);
    let rws_snap = e.evaluate(&rws);
    let mut rws_errs = Vec::new();
    let rws_tracks = pcgen_engine::magic::casting_levels(&e.pack, &rws, &mut rws_errs);
    assert_eq!(rws_snap.base_attack_bonus, 11);
    assert!(rws_tracks["Warmage"] >= 16);
    assert_eq!(rws_snap.caster_levels["Warmage"], 20);
    assert_eq!(rws_snap.variables["AbjurantArmorBonus"], 3);
    assert!(rws_snap.turning.is_some());
    assert!(
        e.spell_catalog(&rws, "Warmage").unwrap().len() > 100,
        "Rainbow Servant 10 should expand Warmage spontaneous spell catalog with full Cleric list"
    );

    // 4k. Jade Phoenix Gish: Wizard 5 / Crusader 1 / Jade Phoenix Mage 10 / Abjurant Champion 4
    // BAB 17, Wizard effective level 17 (9th-level spells), Wizard CL 20, Crusader IL 15
    let jpg = pcgen_engine::minmax_cases::MinMaxBuildCase::load("jade-phoenix-gish")
        .unwrap()
        .character(20);
    let jpg_snap = e.evaluate(&jpg);
    let mut jpg_errs = Vec::new();
    let jpg_tracks = pcgen_engine::magic::casting_levels(&e.pack, &jpg, &mut jpg_errs);
    assert_eq!(jpg_snap.base_attack_bonus, 17);
    assert_eq!(jpg_tracks["Wizard"], 17);
    assert_eq!(jpg_snap.caster_levels["Wizard"], 20);
    assert_eq!(jpg_snap.variables["JadePhoenixMysticStanceDR"], 10);
    assert_eq!(e.initiator_level(&jpg, "Crusader", 20).unwrap(), 15);

    // 4l. CoDzilla DMM Cleric: Cleric 5 / Divine Oracle 2 / Radiant Servant of Pelor 5 / Contemplative 8
    // BAB 11, Cleric effective level 20, Cleric CL 20, Prescient Sense + Contemplative DR 10/magic
    let cod = pcgen_engine::minmax_cases::MinMaxBuildCase::load("codzilla-dmm-cleric")
        .unwrap()
        .character(20);
    let cod_snap = e.evaluate(&cod);
    let mut cod_errs = Vec::new();
    let cod_tracks = pcgen_engine::magic::casting_levels(&e.pack, &cod, &mut cod_errs);
    assert_eq!(cod_snap.base_attack_bonus, 11);
    assert_eq!(cod_tracks["Cleric"], 20);
    assert_eq!(cod_snap.caster_levels["Cleric"], 20);
    assert_eq!(cod_snap.variables["PrescientSenseHeavyEvasion"], 1);
    assert_eq!(cod_snap.variables["ContemplativeSpellResistance"], 23);
    assert_eq!(cod_snap.variables["ContemplativeWholenessHP"], 32);

    // 4m. Anima Mage: Binder 1 / Wizard 3 / Anima Mage 10 / Incantatrix 6
    // Wizard effective level 19, SoulBindingEffectiveLevel = 13 (1 + 10 + 2), VestigeMetamagicUses = 3
    let am = pcgen_engine::minmax_cases::MinMaxBuildCase::load("anima-mage")
        .unwrap()
        .character(20);
    let am_snap = e.evaluate(&am);
    let mut am_errs = Vec::new();
    let am_tracks = pcgen_engine::magic::casting_levels(&e.pack, &am, &mut am_errs);
    assert_eq!(am_tracks["Wizard"], 19);
    assert_eq!(am_snap.caster_levels["Wizard"], 19);
    assert_eq!(am_snap.variables["SoulBindingEffectiveLevel"], 13);
    assert_eq!(am_snap.variables["VestigeMetamagicUses"], 3);

    // 4n. Bear Warrior Warshaper (MoMF / Warshaper Shifter): Druid 5 / Master of Many Forms 7 / Warshaper 5 / Druid +3
    // BAB 14 (Druid 8 = 6, MoMF 7 = 5, Warshaper 5 = 3), ExtraordinaryWildShape = 1, MorphicBodyStrBonus = 4
    let bww = pcgen_engine::minmax_cases::MinMaxBuildCase::load("bear-warrior-warshaper")
        .unwrap()
        .character(20);
    let bww_snap = e.evaluate(&bww);
    assert_eq!(bww_snap.base_attack_bonus, 14);
    assert_eq!(bww_snap.variables["MasterOfManyFormsWildShapeUses"], 7);
    assert_eq!(bww_snap.variables["ExtraordinaryWildShape"], 1);
    assert_eq!(bww_snap.variables["MorphicBodyStrBonus"], 4);
    assert_eq!(bww_snap.variables["MorphicBodyConBonus"], 4);
    assert_eq!(bww_snap.variables["MorphicReachFeet"], 5);
    assert_eq!(bww_snap.variables["MorphicFastHealing"], 2);

    // 4o. Chameleon Factotum: Factotum 8 / Chameleon 10 / Warblade 2
    // BAB 15 (Factotum 8 = 6, Chameleon 10 = 7, Warblade 2 = 2), ChameleonAptitudeBonus = 6, ChameleonAbilityBoon = 6, ChameleonDualFocus = 1
    let cf = pcgen_engine::minmax_cases::MinMaxBuildCase::load("chameleon-factotum")
        .unwrap()
        .character(20);
    let cf_snap = e.evaluate(&cf);
    assert_eq!(cf_snap.base_attack_bonus, 15);
    assert!(cf_snap.variables["FactotumInspirationPoints"] >= 7);
    assert_eq!(cf_snap.variables["ChameleonAptitudeBonus"], 6);
    assert_eq!(cf_snap.variables["ChameleonAbilityBoon"], 6);
    assert_eq!(cf_snap.variables["ChameleonDualFocus"], 1);
    assert_eq!(cf_snap.variables["ChameleonMaxSpellLevel"], 6);

    // 4p. Daring Outlaw Dervish: Rogue 4 / Swashbuckler 6 / Dervish 10
    // BAB 19 (Rogue 4 = 3, Swashbuckler 6 = 6, Dervish 10 = 10), DaringOutlawSneakAttackDice = 5, DervishDanceBonus = 5
    let dod = pcgen_engine::minmax_cases::MinMaxBuildCase::load("daring-outlaw-dervish")
        .unwrap()
        .character(20);
    let dod_snap = e.evaluate(&dod);
    assert_eq!(dod_snap.base_attack_bonus, 19);
    assert_eq!(dod_snap.variables["DaringOutlawSneakAttackDice"], 5);
    assert_eq!(dod_snap.variables["DervishDanceBonus"], 5);
    assert_eq!(dod_snap.variables["DervishACBonus"], 3);

    // 4q. Cerebremancer Theurge: Wizard 3 / Psion 3 / Cerebremancer 10 / Archmage 4
    // Wizard effective level 17 (CL 20 with Practiced Spellcaster), Psion effective level 13 (ML 17 with Practiced Manifester)
    let ct = pcgen_engine::minmax_cases::MinMaxBuildCase::load("cerebremancer-theurge")
        .unwrap()
        .character(20);
    let ct_snap = e.evaluate(&ct);
    let mut ct_errs = Vec::new();
    let ct_tracks = pcgen_engine::magic::casting_levels(&e.pack, &ct, &mut ct_errs);
    assert_eq!(ct_tracks["Wizard"], 17);
    assert_eq!(ct_snap.caster_levels["Wizard"], 20);
    assert_eq!(ct_snap.manifester_levels["Psion"], 17);

    // 4r. Swiftblade Gish: Wizard 6 / Swiftblade 10 / Abjurant Champion 4
    // BAB 17, Wizard effective level 16 (CL 20 with Practiced Spellcaster), Blurred Alacrity 50%, Perpetual Options = 1, Innervated Speed = 1
    let sb = pcgen_engine::minmax_cases::MinMaxBuildCase::load("swiftblade-gish")
        .unwrap()
        .character(20);
    let sb_snap = e.evaluate(&sb);
    let mut sb_errs = Vec::new();
    let sb_tracks = pcgen_engine::magic::casting_levels(&e.pack, &sb, &mut sb_errs);
    assert_eq!(sb_snap.base_attack_bonus, 17);
    assert_eq!(sb_tracks["Wizard"], 16);
    assert_eq!(sb_snap.caster_levels["Wizard"], 20);
    assert_eq!(sb_snap.variables["SwiftbladeBlurredAlacrityMissChance"], 50);
    assert_eq!(
        sb_snap.variables["SwiftbladePerpetualOptionsExtraStandardAction"],
        1
    );
    assert_eq!(sb_snap.variables["SwiftbladeInnervatedSpeedTimeStop"], 1);
    assert_eq!(sb_snap.variables["AbjurantArmorBonus"], 4);
    // Wave 4 numerical regression assertions.
    {
        let d = pcgen_engine::minmax_cases::MinMaxBuildCase::load("planar-shepherd")
            .unwrap()
            .character(20);
        let snap = e.evaluate(&d);
        assert_eq!(
            snap.variables
                .get("PlanarWildShapeExSpSuQualities")
                .copied(),
            Some(1),
            "planar-shepherd: PlanarWildShapeExSpSuQualities"
        );
        assert_eq!(
            snap.variables.get("PlanarBubbleUses").copied(),
            Some(3),
            "planar-shepherd: PlanarBubbleUses"
        );
        let mut errors = Vec::new();
        let tracks = pcgen_engine::magic::casting_levels(&e.pack, &d, &mut errors);
        assert!(errors.is_empty(), "{errors:?}");
        assert_eq!(tracks.get("Druid").copied(), Some(20));
        assert_eq!(snap.caster_levels.get("Druid").copied(), Some(20));
    }
    {
        let d = pcgen_engine::minmax_cases::MinMaxBuildCase::load("hellfire-glaivelock")
            .unwrap()
            .character(20);
        let snap = e.evaluate(&d);
        let mut errors = Vec::new();
        let tracks = pcgen_engine::magic::casting_levels(&e.pack, &d, &mut errors);
        assert!(errors.is_empty(), "{errors:?}");
        assert_eq!(tracks.get("Warlock"), Some(&19));
        assert!(!snap.spell_slots.contains_key("Warlock"));
        assert_eq!(
            snap.variables.get("HellfireBlastBonusDice").copied(),
            Some(6),
            "hellfire-glaivelock: HellfireBlastBonusDice"
        );
        assert_eq!(
            snap.variables.get("HellfireShieldActive").copied(),
            Some(1),
            "hellfire-glaivelock: HellfireShieldActive"
        );
        assert_eq!(
            snap.variables.get("TelepathyRangeFeet").copied(),
            Some(100),
            "hellfire-glaivelock: TelepathyRangeFeet"
        );
    }
    {
        let d = pcgen_engine::minmax_cases::MinMaxBuildCase::load("blastificer")
            .unwrap()
            .character(20);
        let snap = e.evaluate(&d);
        assert_eq!(
            snap.variables.get("ArtificerCraftReserve").copied(),
            Some(400),
            "blastificer: ArtificerCraftReserve"
        );
        assert_eq!(
            snap.variables
                .get("ArtificerItemCreationEffectiveLevel")
                .copied(),
            Some(22),
            "blastificer: ArtificerItemCreationEffectiveLevel"
        );
        assert_eq!(
            snap.variables.get("MetamagicSpellTriggerActive").copied(),
            Some(1),
            "blastificer: MetamagicSpellTriggerActive"
        );
        assert_eq!(
            snap.variables
                .get("MetamagicSpellCompletionActive")
                .copied(),
            Some(1),
            "blastificer: MetamagicSpellCompletionActive"
        );
    }
    {
        let d = pcgen_engine::minmax_cases::MinMaxBuildCase::load("bear-fist-brawler")
            .unwrap()
            .character(20);
        let snap = e.evaluate(&d);
        assert_eq!(snap.base_attack_bonus, 19, "bear-fist-brawler BAB");
        assert_eq!(
            snap.variables.get("FistOfTheForestConToAC").copied(),
            Some(1),
            "bear-fist-brawler: FistOfTheForestConToAC"
        );
        assert_eq!(
            snap.variables.get("BearFormStrBonus").copied(),
            Some(20),
            "bear-fist-brawler: BearFormStrBonus"
        );
        assert_eq!(
            snap.variables.get("BearFormConBonus").copied(),
            Some(8),
            "bear-fist-brawler: BearFormConBonus"
        );
        assert_eq!(
            snap.variables.get("MorphicImmunities").copied(),
            Some(1),
            "bear-fist-brawler: MorphicImmunities"
        );
    }
    {
        let d = pcgen_engine::minmax_cases::MinMaxBuildCase::load("soulbow-zen-archer")
            .unwrap()
            .character(20);
        let snap = e.evaluate(&d);
        assert_eq!(snap.base_attack_bonus, 15, "soulbow-zen-archer BAB");
        assert_eq!(
            snap.variables.get("MindArrowEnhancement").copied(),
            Some(4),
            "soulbow-zen-archer: MindArrowEnhancement"
        );
        assert_eq!(
            snap.variables.get("MindArrowWisToDamage").copied(),
            Some(1),
            "soulbow-zen-archer: MindArrowWisToDamage"
        );
        assert_eq!(
            snap.variables.get("PhaseArrowActive").copied(),
            Some(1),
            "soulbow-zen-archer: PhaseArrowActive"
        );
    }
    {
        let d = pcgen_engine::minmax_cases::MinMaxBuildCase::load("malconvoker-summoner")
            .unwrap()
            .character(20);
        let snap = e.evaluate(&d);
        assert_eq!(
            snap.variables.get("FiendishLegionExtraCreature").copied(),
            Some(1),
            "malconvoker-summoner: FiendishLegionExtraCreature"
        );
        let mut errors = Vec::new();
        let tracks = pcgen_engine::magic::casting_levels(&e.pack, &d, &mut errors);
        assert!(errors.is_empty(), "{errors:?}");
        assert_eq!(tracks.get("Wizard").copied(), Some(19));
        assert_eq!(snap.caster_levels.get("Wizard").copied(), Some(20));
    }
}

#[test]
#[cfg_attr(
    not(pcgen_testdata),
    ignore = "requires ../raw/pcgen-master PCGen data"
)]
fn wave4_entry_choices_and_subsystem_tracks_are_bounded() {
    use pcgen_engine::minmax_cases::MinMaxBuildCase;
    let e = engine();
    let c = MinMaxBuildCase::load("planar-shepherd").unwrap();
    let d = c.character(20);
    let history = d.build_history.as_ref().unwrap();
    let before = d.build_at(8, history.events.len()).unwrap();
    let after = d.build_at(9, history.events.len()).unwrap();
    assert!(!pcgen_engine::effects::class_skill_names(&e.pack, &before)
        .contains("knowledge (religion)"));
    assert!(
        pcgen_engine::effects::class_skill_names(&e.pack, &after).contains("knowledge (religion)")
    );
    let mut without_feat = after.clone();
    without_feat
        .abilities
        .retain(|(_, name)| name != "Knowledge Devotion");
    assert!(
        !pcgen_engine::effects::class_skill_names(&e.pack, &without_feat)
            .contains("knowledge (religion)")
    );
    let mut invalid = after.clone();
    invalid
        .choices
        .insert("knowledge_devotion_skill".into(), "Use Magic Device".into());
    assert!(
        !pcgen_engine::effects::class_skill_names(&e.pack, &invalid).contains("use magic device")
    );

    let mut warlock = MinMaxBuildCase::load("hellfire-glaivelock")
        .unwrap()
        .character(20);
    // A prestige advance cannot target a track that was never acquired.
    warlock
        .advancement
        .iter_mut()
        .find(|frame| frame.character_level == 11)
        .unwrap()
        .lanes[0]
        .advances = vec!["Wizard".into()];
    let mut errors = Vec::new();
    pcgen_engine::magic::casting_levels(&e.pack, &warlock, &mut errors);
    assert!(!errors.is_empty());
    assert_eq!(
        e.pack.classes["Artificer"].spell_power,
        pcgen_core::SpellPowerType::Unknown
    );
    assert_eq!(
        e.pack.classes["Artificer"].spell_slots[&5],
        vec![0, 3, 3, 1]
    );
    assert_eq!(
        e.pack.classes["Beholder Mage"].spell_slots[&10],
        vec![6, 6, 6, 6, 6, 6, 6, 6, 6, 5]
    );
    let incarnate = e.evaluate(&character("Incarnate", 20));
    assert_eq!(incarnate.variables.get("IncarnateSoulmelds"), Some(&9));
    assert_eq!(incarnate.variables.get("IncarnateEssentia"), Some(&28));
    assert_eq!(incarnate.variables.get("IncarnateChakraBinds"), Some(&5));
}

#[test]
#[cfg_attr(
    not(pcgen_testdata),
    ignore = "requires ../raw/pcgen-master PCGen data"
)]
fn wave5_build_values_and_casting_tracks() {
    let e = engine();
    {
        let d = pcgen_engine::minmax_cases::MinMaxBuildCase::load("dweomerkeeper-cheater")
            .unwrap()
            .character(20);
        let snap = e.evaluate(&d);
        assert_eq!(
            snap.variables.get("SupernaturalSpellDailyUses").copied(),
            Some(4),
            "dweomerkeeper-cheater: SupernaturalSpellDailyUses"
        );
        assert_eq!(
            snap.variables
                .get("DweomerkeeperMantleOfSpellsCount")
                .copied(),
            Some(5),
            "dweomerkeeper-cheater: DweomerkeeperMantleOfSpellsCount"
        );
        assert_eq!(
            snap.variables
                .get("CloakOfMysteriesMetamagicReduction")
                .copied(),
            Some(1),
            "dweomerkeeper-cheater: CloakOfMysteriesMetamagicReduction"
        );
        let mut errors = Vec::new();
        let tracks = pcgen_engine::magic::casting_levels(&e.pack, &d, &mut errors);
        assert!(errors.is_empty(), "{errors:?}");
        assert_eq!(tracks.get("Cleric").copied(), Some(20));
        assert_eq!(snap.caster_levels.get("Cleric").copied(), Some(20));
    }
    {
        let d = pcgen_engine::minmax_cases::MinMaxBuildCase::load("spelldancer-persister")
            .unwrap()
            .character(20);
        let snap = e.evaluate(&d);
        assert_eq!(
            snap.variables.get("SpelldanceFreeMetamagicActive").copied(),
            Some(1),
            "spelldancer-persister: SpelldanceFreeMetamagicActive"
        );
        assert_eq!(
            snap.variables.get("ImprovedMetamagicReduction").copied(),
            Some(1),
            "spelldancer-persister: ImprovedMetamagicReduction"
        );
        let mut errors = Vec::new();
        let tracks = pcgen_engine::magic::casting_levels(&e.pack, &d, &mut errors);
        assert!(errors.is_empty(), "{errors:?}");
        assert_eq!(tracks.get("Wizard").copied(), Some(20));
        assert_eq!(snap.caster_levels.get("Wizard").copied(), Some(20));
    }
    {
        let d = pcgen_engine::minmax_cases::MinMaxBuildCase::load("ordained-holy-warrior")
            .unwrap()
            .character(20);
        let snap = e.evaluate(&d);
        assert_eq!(snap.base_attack_bonus, 19, "ordained-holy-warrior BAB");
        assert_eq!(
            snap.variables
                .get("OrdainedChampionChannelSpellActive")
                .copied(),
            Some(1),
            "ordained-holy-warrior: OrdainedChampionChannelSpellActive"
        );
        assert_eq!(
            snap.variables
                .get("OrdainedChampionFistOfTheGodsActive")
                .copied(),
            Some(1),
            "ordained-holy-warrior: OrdainedChampionFistOfTheGodsActive"
        );
        assert_eq!(
            snap.variables
                .get("OrdainedChampionWarCasterSwift")
                .copied(),
            Some(1),
            "ordained-holy-warrior: OrdainedChampionWarCasterSwift"
        );
        let mut errors = Vec::new();
        let tracks = pcgen_engine::magic::casting_levels(&e.pack, &d, &mut errors);
        assert!(errors.is_empty(), "{errors:?}");
        assert_eq!(tracks.get("Cleric").copied(), Some(15));
        assert_eq!(snap.caster_levels.get("Cleric").copied(), Some(19));
    }
    {
        let d = pcgen_engine::minmax_cases::MinMaxBuildCase::load("halruaan-circle-archmage")
            .unwrap()
            .character(20);
        let snap = e.evaluate(&d);
        assert_eq!(
            snap.variables
                .get("AdroitCastingMetamagicReductionCount")
                .copied(),
            Some(4),
            "halruaan-circle-archmage: AdroitCastingMetamagicReductionCount"
        );
        assert_eq!(
            snap.variables.get("HalruaanCircleLeaderActive").copied(),
            Some(1),
            "halruaan-circle-archmage: HalruaanCircleLeaderActive"
        );
        let mut errors = Vec::new();
        let tracks = pcgen_engine::magic::casting_levels(&e.pack, &d, &mut errors);
        assert!(errors.is_empty(), "{errors:?}");
        assert_eq!(tracks.get("Wizard").copied(), Some(20));
        assert_eq!(snap.caster_levels.get("Wizard").copied(), Some(20));
    }
    {
        let d = pcgen_engine::minmax_cases::MinMaxBuildCase::load("thrallherd-overlord")
            .unwrap()
            .character(20);
        let snap = e.evaluate(&d);
        assert_eq!(
            snap.variables.get("ThrallherdScoreBonus").copied(),
            Some(10),
            "thrallherd-overlord: ThrallherdScoreBonus"
        );
        assert_eq!(
            snap.variables.get("ThrallherdTwofoldMaster").copied(),
            Some(2),
            "thrallherd-overlord: ThrallherdTwofoldMaster"
        );
        let mut errors = Vec::new();
        let _tracks = pcgen_engine::magic::casting_levels(&e.pack, &d, &mut errors);
        assert!(errors.is_empty(), "{errors:?}");
        let mut unpracticed = d.clone();
        unpracticed
            .abilities
            .retain(|(_, name)| name != "Practiced Manifester (Psion)");
        assert_eq!(e.evaluate(&unpracticed).manifester_levels["Psion"], 18);
        assert_eq!(snap.manifester_levels.get("Psion").copied(), Some(20));
    }
    {
        let d = pcgen_engine::minmax_cases::MinMaxBuildCase::load("diplomancer-aura-king")
            .unwrap()
            .character(20);
        let snap = e.evaluate(&d);
        assert_eq!(snap.base_attack_bonus, 18, "diplomancer-aura-king BAB");
        assert_eq!(
            snap.variables.get("MarshalMinorAuraKnown").copied(),
            Some(2),
            "diplomancer-aura-king: MarshalMinorAuraKnown"
        );
        assert_eq!(
            snap.variables.get("MarshalMajorAuraBonus").copied(),
            Some(1),
            "diplomancer-aura-king: MarshalMajorAuraBonus"
        );
        assert_eq!(
            snap.variables.get("MarshalGrantMoveActionUses").copied(),
            Some(1),
            "diplomancer-aura-king: MarshalGrantMoveActionUses"
        );
    }
}

#[test]
#[cfg_attr(
    not(pcgen_testdata),
    ignore = "requires ../raw/pcgen-master PCGen data"
)]
fn wave5_marshal_grant_and_feature_thresholds() {
    let e = engine();
    let mut d = character("Marshal", 1);
    d.skills.insert("Diplomacy".into(), 0.0);
    let snapshot = e.evaluate(&d);
    let mut fighter = character("Fighter", 1);
    fighter.skills.insert("Diplomacy".into(), 0.0);
    let baseline = e.evaluate(&fighter);
    assert_eq!(
        snapshot.skills["Diplomacy"] - baseline.skills["Diplomacy"],
        3
    );
    for (class, variable, levels) in [
        (
            "Marshal",
            "MarshalMajorAuraBonus",
            vec![(1, 0), (2, 1), (7, 2), (14, 3), (20, 4)],
        ),
        (
            "Marshal",
            "MarshalGrantMoveActionUses",
            vec![(3, 0), (4, 1), (8, 2), (20, 5)],
        ),
        (
            "Truenamer",
            "TruenamerCraftedToolKnown",
            vec![(3, 0), (4, 1), (7, 2), (20, 6)],
        ),
        (
            "Truenamer",
            "TruenamerPerfectedMapKnown",
            vec![(7, 0), (8, 1), (11, 2), (20, 5)],
        ),
        (
            "Truenamer",
            "TruenamerEvolvingMindKnown",
            vec![(1, 1), (20, 20)],
        ),
        (
            "Truenamer",
            "TruenamerKnowledgeFocusBonus",
            vec![(1, 0), (2, 3), (20, 21)],
        ),
        (
            "Telflammar Shadowlord",
            "ShadowlordShadowPounceActive",
            vec![(3, 0), (4, 1), (6, 1)],
        ),
        (
            "Telflammar Shadowlord",
            "ShadowlordShadowJumpFeet",
            vec![(1, 20), (6, 120)],
        ),
        (
            "Telflammar Shadowlord",
            "ShadowlordShadowBlurPercent",
            vec![(2, 0), (3, 20)],
        ),
        (
            "Spelldancer",
            "SpelldancerCooperativeModifier",
            vec![(1, 0), (2, 2), (5, 4)],
        ),
        (
            "Dweomerkeeper",
            "SupernaturalSpellDailyUses",
            vec![(3, 0), (4, 1), (6, 2), (10, 4)],
        ),
        (
            "Hathran",
            "HathranCircleLeaderActive",
            vec![(4, 0), (5, 1), (10, 1)],
        ),
        (
            "Hathran",
            "RashemiSpiritMagicSpontaneousKnown",
            vec![(1, 1), (10, 1)],
        ),
        (
            "Halruaan Elder",
            "AdroitCastingMetamagicReductionCount",
            vec![(1, 1), (4, 2), (7, 3), (10, 4)],
        ),
        (
            "Thrallherd",
            "ThrallherdTwofoldMaster",
            vec![(9, 1), (10, 2)],
        ),
        (
            "Sanctified Mind",
            "SanctifiedMindShieldOfThoughtBonus",
            vec![(1, 1), (6, 6)],
        ),
        (
            "Sanctified Mind",
            "PartitionedMindActive",
            vec![(5, 0), (6, 1)],
        ),
        (
            "Ordained Champion",
            "OrdainedChampionWarCasterSwift",
            vec![(4, 0), (5, 1)],
        ),
    ] {
        for (level, value) in levels {
            assert_eq!(
                e.evaluate(&character(class, level))
                    .variables
                    .get(variable)
                    .copied(),
                Some(value),
                "{class} {variable} L{level}"
            );
        }
    }
}

#[test]
#[cfg_attr(
    not(pcgen_testdata),
    ignore = "requires ../raw/pcgen-master PCGen data"
)]
fn wave5_advancement_and_entry_boundaries() {
    let e = engine();
    for (name, levels, scopes) in [
        ("Spelldancer", vec![1, 2, 3, 4, 5], vec!["SPELLCASTER"]),
        ("Dweomerkeeper", (1..=10).collect(), vec!["SPELLCASTER"]),
        ("Hathran", (1..=10).collect(), vec!["SPELLCASTER"]),
        ("Halruaan Elder", (1..=10).collect(), vec!["Arcane"]),
        ("Thrallherd", (2..=9).collect(), vec!["Psionic"]),
        (
            "Sanctified Mind",
            vec![2, 3, 4, 5, 6],
            vec!["SPELLCASTER", "Psionic"],
        ),
        ("Ordained Champion", vec![2, 3, 5], vec!["Divine"]),
    ] {
        let class = &e.pack.classes[name];
        assert_eq!(
            class
                .level_spellcaster_advance
                .keys()
                .copied()
                .collect::<Vec<_>>(),
            levels,
            "{name}"
        );
        for actual in class.level_spellcaster_advance.values() {
            for scope in &scopes {
                assert!(
                    actual.iter().any(|s| s.eq_ignore_ascii_case(scope)),
                    "{name}: {actual:?} lacks {scope}"
                );
            }
            assert_eq!(
                actual.len(),
                scopes.len(),
                "{name} advances once per recorded scope"
            );
        }
    }
    let c = pcgen_engine::minmax_cases::MinMaxBuildCase::load("halruaan-circle-archmage").unwrap();
    let early = c.character(5);
    let snap = e.evaluate(&early);
    assert!(
        !snap.spell_slots.contains_key("Wizard|4"),
        "Wizard 5 is not a fourth-level caster"
    );
    let report = e.case_summary(&c.id).unwrap();
    assert!(report.acquisition.errors().is_empty());
    assert!(report
        .assumptions
        .iter()
        .any(|s| s.contains("early-entry evidence is missing")));
    for (id, class, spell_level) in [
        ("dweomerkeeper-cheater", "Cleric", 9),
        ("spelldancer-persister", "Wizard", 9),
        ("ordained-holy-warrior", "Cleric", 8),
        ("halruaan-circle-archmage", "Wizard", 9),
    ] {
        let d = pcgen_engine::minmax_cases::MinMaxBuildCase::load(id)
            .unwrap()
            .character(20);
        assert!(
            e.evaluate(&d).spell_slots[&format!("{class}|{spell_level}")] > 0,
            "{id}"
        );
    }
}

#[test]
#[cfg_attr(
    not(pcgen_testdata),
    ignore = "requires ../raw/pcgen-master PCGen data"
)]
fn wave6_feature_thresholds_and_advancement_tracks() {
    let e = engine();
    for (class, variable, milestones) in [
        (
            "Shadowcaster",
            "ShadowcasterMysteryLevel",
            vec![(1, 1), (20, 20)],
        ),
        (
            "Shadowcaster",
            "ShadowcasterMaxMysteryGrade",
            vec![(6, 1), (7, 2), (12, 2), (13, 3), (20, 3)],
        ),
        (
            "Shadowcaster",
            "ShadowcasterFundamentalsKnown",
            vec![(1, 3), (4, 4), (20, 8)],
        ),
        (
            "Erudite",
            "EruditeUniquePowersPerDay",
            vec![(1, 1), (2, 2), (19, 10), (20, 11)],
        ),
        (
            "Erudite",
            "EruditeMaxPowerLevel",
            vec![(1, 1), (3, 2), (17, 9), (20, 9)],
        ),
        (
            "Erudite",
            "EruditeBonusFeatsCount",
            vec![(4, 1), (5, 2), (20, 5)],
        ),
        (
            "Noctumancer",
            "NoctumancerInnateCounterspellUses",
            vec![(1, 0), (2, 1), (5, 2), (8, 3), (10, 3)],
        ),
        (
            "Noctumancer",
            "NoctumancerEldritchVortexActive",
            vec![(9, 0), (10, 1)],
        ),
        (
            "Master of Masks",
            "PersonaMasksKnown",
            vec![(1, 2), (10, 11)],
        ),
        (
            "Master of Masks",
            "MasterOfMasksManyFacesCount",
            vec![(3, 1), (4, 2), (7, 3), (10, 4)],
        ),
        (
            "Geomancer",
            "GeomancerSpellVersatilityLevel",
            vec![(1, 0), (10, 9)],
        ),
        (
            "Geomancer",
            "GeomancerDriftStage",
            vec![(1, 1), (2, 1), (3, 2), (10, 5)],
        ),
        (
            "Geomancer",
            "GeomancerLeyLinesBonus",
            vec![(1, 0), (2, 1), (6, 2), (10, 3)],
        ),
        (
            "Lyric Thaumaturge",
            "LyricThaumaturgeSpellSecrets",
            vec![(1, 0), (2, 1), (5, 2), (8, 3), (10, 3)],
        ),
        (
            "Lyric Thaumaturge",
            "LyricThaumaturgeSonicMightActive",
            vec![(2, 0), (3, 1)],
        ),
        (
            "Fochlucan Lyrist",
            "FochlucanLyristBardicMusicAdvance",
            vec![(1, 1), (10, 10)],
        ),
        (
            "Fochlucan Lyrist",
            "FochlucanUnboundActive",
            vec![(1, 1), (10, 1)],
        ),
        (
            "Legacy Champion",
            "LegacyChampionEffectiveClassAdvance",
            vec![(1, 0), (2, 1), (6, 4), (7, 5), (10, 8)],
        ),
        (
            "Legacy Champion",
            "LegacyChampionBonusLegacyUses",
            vec![(2, 1), (3, 2), (10, 4)],
        ),
        (
            "Uncanny Trickster",
            "UncannyTricksterEffectiveClassAdvance",
            vec![(1, 0), (2, 1), (3, 2)],
        ),
        (
            "Uncanny Trickster",
            "UncannyTricksterBonusTricks",
            vec![(1, 1), (3, 3)],
        ),
        (
            "Hulking Hurler",
            "ReallyThrowAnythingActive",
            vec![(1, 1), (3, 1)],
        ),
        (
            "Hulking Hurler",
            "HulkingHurlerTricksKnown",
            vec![(1, 1), (3, 3)],
        ),
        (
            "Hulking Hurler",
            "OverburdenedHeaveActive",
            vec![(1, 0), (2, 1), (3, 1)],
        ),
    ] {
        for (level, expected) in milestones {
            assert_eq!(
                e.evaluate(&character(class, level)).variables.get(variable),
                Some(&expected),
                "{class}: {variable} L{level}"
            );
        }
    }
    for (name, levels, scopes) in [
        ("Noctumancer", (1..=10).collect(), vec!["Arcane"]),
        ("Master of Masks", vec![2, 4, 7, 9], vec!["SPELLCASTER"]),
        ("Geomancer", (1..=10).collect(), vec!["SPELLCASTER"]),
        ("Lyric Thaumaturge", (1..=10).collect(), vec!["Arcane"]),
        (
            "Fochlucan Lyrist",
            (1..=10).collect(),
            vec!["Arcane", "Divine"],
        ),
        (
            "Legacy Champion",
            vec![2, 3, 4, 5, 6, 8, 9, 10],
            vec!["SPELLCASTER"],
        ),
        ("Uncanny Trickster", vec![2, 3], vec!["SPELLCASTER"]),
    ] {
        let class = &e.pack.classes[name];
        assert_eq!(
            class
                .level_spellcaster_advance
                .keys()
                .copied()
                .collect::<Vec<_>>(),
            levels,
            "{name}"
        );
        for actual in class.level_spellcaster_advance.values() {
            assert_eq!(actual.len(), scopes.len(), "{name} scope count");
            for scope in &scopes {
                assert!(
                    actual.iter().any(|s| s.eq_ignore_ascii_case(scope)),
                    "{name} {actual:?} lacks {scope}"
                );
            }
        }
    }
    // The mystery modifier follows the acquired Shadowcaster, without changing its actual class level.
    for noctumancer in 0..=10 {
        let mut d = character("Shadowcaster", 3);
        for level in 1..=noctumancer {
            d.advancement.push(AdvancementFrame::single(
                3 + level,
                "Noctumancer",
                level,
                0,
                0,
            ));
        }
        let snap = e.evaluate(&d);
        assert_eq!(
            snap.variables["ShadowcasterMysteryLevel"],
            (3 + noctumancer) as i32
        );
        assert_eq!(d.level_in_class("Shadowcaster"), 3);
    }
}

#[test]
#[cfg_attr(
    not(pcgen_testdata),
    ignore = "requires ../raw/pcgen-master PCGen data"
)]
fn wave6_erudite_manifesting_and_recorded_repertoire() {
    let e = engine();
    let expected = [
        2, 6, 11, 17, 25, 35, 46, 58, 72, 88, 106, 126, 147, 170, 195, 221, 250, 280, 311, 343,
    ];
    for (index, points) in expected.into_iter().enumerate() {
        let mut d = character("Erudite", index as u32 + 1);
        d.stats.insert("INT".into(), 10);
        let snap = e.evaluate(&d);
        assert_eq!(snap.power_points["Erudite"], points);
        assert_eq!(snap.manifester_levels["Erudite"], index as i32 + 1);
        assert!(snap.powers_known["Erudite"].is_empty());
        assert!(!snap.caster_levels.contains_key("Erudite"));
    }
    // The native core campaign does not load the optional SRD power catalog.
    // Exercise repertoire eligibility with actual imported powers rather than
    // manufacturing synthetic records or silently treating spells as powers.
    let power_source = Path::new(env!("CARGO_MANIFEST_DIR")).join(
        "../../../raw/pcgen-master/data/35e/wizards_of_the_coast/rsrd/psionics/_rsrd_psionics.pcc",
    );
    let (powers, _) = pcgen_import::compile_pcc(&power_source).unwrap();
    let mut pack = e.pack.clone();
    pack.spells.extend(
        powers
            .spells
            .into_iter()
            .filter(|(_, spell)| spell.is_psionic),
    );
    let e = Engine::new(pack);
    let first = e
        .pack
        .spells
        .values()
        .find(|spell| spell.is_psionic && spell.class_levels.get("Psion") == Some(&1))
        .unwrap();
    let second = e
        .pack
        .spells
        .values()
        .find(|spell| spell.is_psionic && spell.class_levels.get("Psion") == Some(&2))
        .unwrap();
    let record = |name: &str, level| DraftSpell {
        name: name.into(),
        level,
        class_id: Some("Erudite".into()),
        times_memorized: 0,
        book: None,
    };
    let mut d = character("Erudite", 1);
    d.spells = vec![
        record(&first.name, 1),
        record(&first.name, 1),
        record(&second.name, 2),
        record("Magic Missile", 1),
    ];
    assert_eq!(
        e.evaluate(&d).powers_known["Erudite"],
        vec![first.name.clone()],
        "Only explicitly recorded, eligible powers; no spell-to-power conversion"
    );
    d.stats.insert("INT".into(), 10);
    assert!(
        e.evaluate(&d).powers_known["Erudite"].is_empty(),
        "INT must support the recorded power grade"
    );
    d.stats.insert("INT".into(), 20);
    d.spells[0].level = 2;
    d.spells.remove(1);
    assert!(
        e.evaluate(&d).powers_known["Erudite"].is_empty(),
        "A mismatched recorded grade cannot establish a learned power"
    );
    let erudite = &e.pack.classes["Erudite"];
    assert!(erudite.is_psionic);
    assert_eq!(erudite.spellcasting_ability.as_deref(), Some("INT"));
    assert_eq!(
        e.evaluate(&character("Erudite", 20)).variables["NativePool_erudite_bonus_feat"],
        5
    );
}

#[test]
#[cfg_attr(
    not(pcgen_testdata),
    ignore = "requires ../raw/pcgen-master PCGen data"
)]
fn wave6_sources_prerequisites_and_boundaries() {
    use pcgen_core::build::DecisionStatus;
    let e = engine();
    let module: serde_json::Value =
        serde_json::from_str(include_str!("../../../data/rules/minmax-builds.rules.json")).unwrap();
    let rules = module["rules"].as_array().unwrap();
    assert_eq!(
        rules
            .iter()
            .filter(|r| r["mechanics"]["kind"] == "class")
            .count(),
        122
    );
    assert_eq!(
        rules
            .iter()
            .filter(|r| r["mechanics"]["kind"] == "feat")
            .count(),
        177
    );
    let new: Vec<_> = rules
        .iter()
        .filter(|r| r["source"].as_str().unwrap().ends_with("_w6"))
        .collect();
    assert_eq!(new.len(), 22);
    for rule in new {
        let name = rule["name"].as_str().unwrap();
        assert_eq!(
            rule["replaces_base"],
            name == "Extra Music",
            "{name} collision policy"
        );
        assert!(
            !module["sources"][rule["source"].as_str().unwrap()]["locator"]
                .as_str()
                .unwrap()
                .is_empty()
        );
        if rule["mechanics"]["kind"] == "class" {
            let magic = &rule["mechanics"]["magic"];
            assert!(
                !magic["feature_values"].as_array().unwrap().is_empty(),
                "{name}"
            );
            for row in magic["progression"].as_array().unwrap() {
                assert!(row["coverage"]["note"]
                    .as_str()
                    .unwrap()
                    .starts_with("Boundary:"));
                assert!(
                    row["summary"].as_str().unwrap().contains("p. "),
                    "{name} source locator"
                );
            }
        }
        for effect in rule["effects"].as_array().unwrap() {
            if effect["action"]["action"] == "modify_variable" {
                let action = &effect["action"];
                for field in [
                    "names",
                    "expression",
                    "bonus_type",
                    "stack_key",
                    "condition",
                    "source",
                ] {
                    assert!(action.get(field).is_some(), "{name}: missing {field}");
                }
            }
        }
    }
    for (name, points) in [
        ("Shadowcaster", 2),
        ("Erudite", 2),
        ("Noctumancer", 2),
        ("Master of Masks", 6),
        ("Geomancer", 4),
        ("Lyric Thaumaturge", 6),
        ("Fochlucan Lyrist", 6),
        ("Legacy Champion", 4),
        ("Uncanny Trickster", 8),
        ("Hulking Hurler", 2),
    ] {
        assert_eq!(
            e.pack.classes[name].skill_points_per_level, points,
            "{name}"
        );
        assert!(!e.pack.classes[name].class_skills.is_empty());
    }
    for (feat, stat, minimum) in [
        ("Dragonfire Inspiration", "CHA", 11),
        ("Words of Creation", "INT", 15),
        ("Words of Creation", "CHA", 15),
        ("Shadow Weave Magic", "WIS", 13),
    ] {
        let mut d = character("Bard", 10);
        d.stats.insert(stat.into(), minimum - 1);
        assert!(
            e.feat_acquisition(&d, feat, 10, true)
                .iter()
                .any(|r| r.status == DecisionStatus::Failed),
            "{feat} rejects low {stat}"
        );
        d.stats.insert(stat.into(), minimum);
        assert!(
            e.feat_acquisition(&d, feat, 10, true)
                .iter()
                .all(|r| r.status != DecisionStatus::Failed),
            "{feat} accepts threshold {stat}"
        );
    }
    for (feat, skill, ranks) in [
        ("Snowflake Wardance", "Perform (Dance)", 6.0),
        ("Song of the Heart", "Perform (Sing)", 6.0),
        ("Shadow Cast", "Concentration", 5.0),
    ] {
        let mut d = character("Bard", 10);
        d.skills.insert(skill.into(), ranks - 1.0);
        assert!(
            e.feat_acquisition(&d, feat, 10, true)
                .iter()
                .any(|r| r.status == DecisionStatus::Failed),
            "{feat}"
        );
        d.skills.insert(skill.into(), ranks);
        assert!(
            e.feat_acquisition(&d, feat, 10, true)
                .iter()
                .all(|r| r.status != DecisionStatus::Failed),
            "{feat}"
        );
    }
    for feat in ["Extra Music", "Favored Mystery"] {
        let mut d = character("Bard", 10);
        d.abilities.push(("FEAT".into(), feat.into()));
        assert!(
            e.feat_acquisition(&d, feat, 10, true)
                .iter()
                .all(|r| r.status != DecisionStatus::Failed),
            "{feat} repeats"
        );
    }
    let case =
        pcgen_engine::minmax_cases::MinMaxBuildCase::load("uncanny-legacy-hellfire").unwrap();
    let d = case.character(20);
    let history = d.build_history.as_ref().unwrap();
    let before = d.build_at(7, history.events.len()).unwrap();
    assert!(
        e.class_entry(&before, "Uncanny Trickster", None)
            .unwrap()
            .requirements_met
    );
    let mut insufficient = before.clone();
    insufficient
        .skills
        .retain(|name, _| ["Bluff", "Concentration", "Spellcraft"].contains(&name.as_str()));
    assert!(
        !e.class_entry(&insufficient, "Uncanny Trickster", None)
            .unwrap()
            .requirements_met
    );
    let foch = e.case_summary("sublime-fochlucan-lyrist").unwrap();
    assert!(foch
        .assumptions
        .iter()
        .any(|s| s.contains("early-entry evidence is missing")));
}

#[test]
#[cfg_attr(
    not(pcgen_testdata),
    ignore = "requires ../raw/pcgen-master PCGen data"
)]
fn wave7_feature_thresholds_and_casting_schedules() {
    let e = engine();
    for (class, variable, milestones) in [
        (
            "Dweomerkeeper",
            "DweomerkeeperMantleOfSpellsCount",
            vec![(1, 1), (3, 2), (5, 3), (7, 4), (9, 5)],
        ),
        (
            "Dweomerkeeper",
            "DweomerkeeperSupernaturalSpellUses",
            vec![(3, 0), (4, 1), (6, 2), (8, 3), (10, 4)],
        ),
        (
            "Dweomerkeeper",
            "DweomerkeeperCloakOfMysteriesReduction",
            vec![(9, 0), (10, 1)],
        ),
        (
            "Suel Arcanamach",
            "SuelArcanamachIgnoreSpellFailurePercent",
            vec![(1, 5), (4, 10), (7, 15), (10, 20)],
        ),
        (
            "Suel Arcanamach",
            "SuelArcanamachTenaciousSpellsBonus",
            vec![(1, 6), (10, 6)],
        ),
        (
            "Suel Arcanamach",
            "SuelArcanamachExtendedSpellstrength",
            vec![(2, 0), (3, 1)],
        ),
        (
            "Suel Arcanamach",
            "SuelArcanamachDispellingStrikeUses",
            vec![(1, 0), (2, 1), (6, 2), (10, 3)],
        ),
        (
            "Virtuoso",
            "VirtuosoPerformanceUses",
            vec![(1, 1), (10, 10)],
        ),
        ("Virtuoso", "VirtuosoSustainingSong", vec![(1, 0), (2, 1)]),
        ("Virtuoso", "VirtuosoJarringSong", vec![(6, 0), (7, 1)]),
        ("Virtuoso", "VirtuosoRevealSecrets", vec![(9, 0), (10, 1)]),
        (
            "Master Thrower",
            "MasterThrowerThrownWeaponTricks",
            vec![(1, 1), (3, 2), (5, 3)],
        ),
        (
            "Master Thrower",
            "MasterThrowerPalmThrowActive",
            vec![(1, 1), (5, 1)],
        ),
        (
            "Master Thrower",
            "MasterThrowerCriticalMultiplierBonus",
            vec![(3, 0), (4, 1)],
        ),
        (
            "Master Thrower",
            "MasterThrowerWeakSpotTouchAttack",
            vec![(4, 0), (5, 1)],
        ),
        (
            "Telflammar Shadowlord",
            "ShadowlordShadowJumpFeet",
            vec![(1, 20), (6, 120)],
        ),
        (
            "Telflammar Shadowlord",
            "ShadowlordShadowBlurActive",
            vec![(1, 0), (2, 1)],
        ),
        (
            "Telflammar Shadowlord",
            "ShadowlordShadowWalkUses",
            vec![(2, 0), (3, 1)],
        ),
        (
            "Telflammar Shadowlord",
            "ShadowlordShadowPounce",
            vec![(3, 0), (4, 1)],
        ),
        (
            "Telflammar Shadowlord",
            "ShadowlordShadowDiscorporation",
            vec![(4, 0), (5, 1)],
        ),
        (
            "Telflammar Shadowlord",
            "ShadowlordDeathAttackDice",
            vec![(5, 0), (6, 1)],
        ),
        (
            "Crinti Shadow Marauder",
            "CrintiSuddenStrikeDice",
            vec![(1, 1), (3, 2), (5, 3)],
        ),
        (
            "Crinti Shadow Marauder",
            "CrintiShadowMount",
            vec![(1, 0), (2, 1)],
        ),
        (
            "Crinti Shadow Marauder",
            "CrintiShadowWalkUses",
            vec![(3, 0), (4, 1), (5, 2)],
        ),
        (
            "Crinti Shadow Marauder",
            "CrintiShadowPounce",
            vec![(4, 0), (5, 1)],
        ),
        (
            "Halfling Outrider",
            "HalflingOutriderMountAndCompanionLevelBonus",
            vec![(1, 1), (10, 10)],
        ),
        (
            "Halfling Outrider",
            "HalflingOutriderDefensiveRidingBonus",
            vec![(1, 1), (4, 2), (7, 3), (10, 4)],
        ),
        (
            "Halfling Outrider",
            "HalflingOutriderFullMountedAttack",
            vec![(7, 0), (8, 1)],
        ),
        (
            "Sand Shaper",
            "SandShaperDesertInsightSpellsKnown",
            vec![(1, 25), (10, 25)],
        ),
        (
            "Sand Shaper",
            "SandShaperDustMagicCLBonus",
            vec![(1, 0), (2, 1), (6, 2), (9, 3)],
        ),
        (
            "Sand Shaper",
            "SandShaperSandskinArmorBonus",
            vec![(2, 0), (3, 1), (5, 2), (7, 3)],
        ),
        (
            "Sand Shaper",
            "SandShaperDesertSlumber",
            vec![(9, 0), (10, 1)],
        ),
        (
            "Walker in the Waste",
            "WalkerDesiccatingTouchDice",
            vec![(1, 1), (3, 2), (5, 3), (7, 4), (9, 5)],
        ),
        (
            "Walker in the Waste",
            "WalkerLocalDroughtRadiusFeet",
            vec![(1, 0), (2, 20), (8, 100)],
        ),
        (
            "Walker in the Waste",
            "WalkerCreateSandGolem",
            vec![(5, 0), (6, 1)],
        ),
        (
            "Walker in the Waste",
            "WalkerDryLichApotheosis",
            vec![(9, 0), (10, 1)],
        ),
        (
            "Thrallherd",
            "ThrallherdThrallCount",
            vec![(1, 1), (9, 1), (10, 2)],
        ),
        (
            "Thrallherd",
            "ThrallherdCharmCostReduction",
            vec![(2, 0), (3, 3), (10, 10)],
        ),
        (
            "Thrallherd",
            "ThrallherdDominateCostReduction",
            vec![(4, 0), (5, 5), (10, 10)],
        ),
        (
            "Thrallherd",
            "ThrallherdGreaterDominate",
            vec![(6, 0), (7, 1)],
        ),
        (
            "Thrallherd",
            "ThrallherdSuperiorDominate",
            vec![(8, 0), (9, 1)],
        ),
    ] {
        for (level, expected) in milestones {
            assert_eq!(
                e.evaluate(&character(class, level)).variables.get(variable),
                Some(&expected),
                "{class} {variable} L{level}"
            );
        }
    }
    for (class, levels, scope) in [
        ("Dweomerkeeper", (1..=10).collect(), "SPELLCASTER"),
        ("Virtuoso", (2..=10).collect(), "Arcane"),
        ("Sand Shaper", vec![2, 3, 4, 5, 6, 7, 8, 10], "Arcane"),
        (
            "Walker in the Waste",
            vec![1, 2, 3, 4, 6, 7, 8, 9],
            "Divine",
        ),
        ("Thrallherd", (2..=9).collect(), "Psionic"),
    ] {
        let advances = &e.pack.classes[class].level_spellcaster_advance;
        assert_eq!(
            advances.keys().copied().collect::<Vec<_>>(),
            levels,
            "{class}"
        );
        assert!(
            advances
                .values()
                .all(|scopes| scopes.len() == 1 && scopes[0].eq_ignore_ascii_case(scope)),
            "{class}"
        );
    }
    let suel = &e.pack.classes["Suel Arcanamach"];
    assert_eq!(suel.spellcasting_ability.as_deref(), Some("CHA"));
    assert_eq!(suel.casting_type, pcgen_core::CastingType::Spontaneous);
    assert_eq!(suel.spell_slots.len(), 10);
    assert_eq!(suel.spells_known.len(), 10);
    assert_eq!(suel.spell_slots[&10], vec![0, 4, 4, 3, 3, 2]);
    assert_eq!(suel.spells_known[&10], vec![0, 4, 4, 3, 3, 2]);
    for level in 1..=10 {
        let d = character("Seeker of the Song", level);
        let snap = e.evaluate(&d);
        assert_eq!(snap.base_attack_bonus, (3 * level / 4) as i32);
        assert_eq!(snap.saves["Fortitude"], 5 + (level / 3) as i32);
        assert_eq!(snap.saves["Reflex"], 5 + (level / 3) as i32);
        assert_eq!(snap.saves["Will"], 7 + (level / 2) as i32);
        assert_eq!(e.bardic_music_daily_limit(&d), level);
    }
}

#[test]
#[cfg_attr(
    not(pcgen_testdata),
    ignore = "requires ../raw/pcgen-master PCGen data"
)]
fn wave7_entry_boundaries_and_music_progression_are_explicit() {
    use pcgen_core::build::DecisionStatus;
    let e = engine();
    let case =
        pcgen_engine::minmax_cases::MinMaxBuildCase::load("shadow-pouncer-shadowlord").unwrap();
    let d = case.character(20);
    let strict = e.audit_sequence(&d, &case.feats);
    assert!(strict
        .errors()
        .iter()
        .any(|s| s.contains("Requires BAB 5; actual BAB 3")));
    assert!(strict
        .errors()
        .iter()
        .any(|s| s.contains("Sleight of Hand requires 4 ranks")));
    let report = e.case_summary(&case.id).unwrap();
    assert!(report.acquisition.errors().is_empty());
    assert_eq!(
        report
            .acquisition
            .decisions
            .iter()
            .filter(|r| r.status == DecisionStatus::NeedsRuling)
            .count(),
        2
    );
    assert!(
        report
            .claims
            .iter()
            .filter(|(label, _)| label.starts_with("Strict entry rejected"))
            .count()
            == 2
    );
    assert!(report
        .assumptions
        .iter()
        .any(|s| s.contains("has not been granted")));
    // A missing or inaccurate annotation must never hide a failed decision.
    let mut wrong = case.clone();
    wrong.entry_rulings[0].requirement_contains = "Not the actual failed requirement".into();
    assert!(
        e.audit_sequence(&wrong.character(20), &wrong.feats)
            .errors()
            .len()
            >= 2
    );

    let suel = e.case_summary("suel-arcanamach-virtuoso").unwrap();
    assert!(suel.acquisition.errors().is_empty());
    assert!(suel.acquisition.decisions.iter().any(|decision| {
        decision.level == 16
            && decision.subject == "Sublime Chord"
            && decision.status == DecisionStatus::NeedsRuling
            && decision.explanation.contains("cross-class cap is 9 ranks")
    }));
    assert!(suel
        .assumptions
        .iter()
        .any(|note| note.contains("has not been granted")));

    let mut psion = character("Psion", 4);
    psion.abilities.extend([
        ("FEAT".into(), "Practiced Manifester (Psion)".into()),
        ("FEAT".into(), "Inquisitor".into()),
    ]);
    psion
        .advancement
        .push(AdvancementFrame::single(5, "Fighter", 1, 0, 0));
    psion.skills.extend([
        ("Knowledge (Psionics)".into(), 8.0),
        ("Diplomacy".into(), 4.0),
    ]);
    let entry = e.class_entry(&psion, "Thrallherd", None).unwrap();
    assert_eq!(
        entry
            .checks
            .iter()
            .find(|c| c.requirement.contains("SpellcastingLevel"))
            .unwrap()
            .satisfied,
        Some(false),
        "An ML bonus does not grant third-level powers"
    );
    let mut psion = character("Psion", 5);
    psion.abilities.push(("FEAT".into(), "Inquisitor".into()));
    psion.skills.extend([
        ("Knowledge (Psionics)".into(), 8.0),
        ("Diplomacy".into(), 4.0),
    ]);
    let entry = e.class_entry(&psion, "Thrallherd", None).unwrap();
    assert_eq!(
        entry
            .checks
            .iter()
            .find(|c| c.requirement.contains("SpellcastingLevel"))
            .unwrap()
            .satisfied,
        Some(true)
    );

    let mut music = character("Bard", 2);
    for (index, class) in [
        "Sublime Chord",
        "Seeker of the Song",
        "Lyric Thaumaturge",
        "Fochlucan Lyrist",
        "Virtuoso",
    ]
    .into_iter()
    .enumerate()
    {
        music
            .advancement
            .push(AdvancementFrame::single(index as u32 + 3, class, 1, 0, 0));
    }
    assert_eq!(e.bardic_music_progression_level(&music), 7);
    assert_eq!(e.bardic_music_daily_limit(&music), 7);
    music.abilities.push(("FEAT".into(), "Extra Music".into()));
    assert_eq!(e.bardic_music_daily_limit(&music), 11);
    let mut expanded = character("Psion", 10);
    for count in 1..=3 {
        expanded
            .abilities
            .push(("FEAT".into(), "Expanded Knowledge".into()));
        assert_eq!(
            e.evaluate(&expanded).variables["ExpandedKnowledgePowersCount"],
            count
        );
    }
}

#[test]
#[cfg_attr(
    not(pcgen_testdata),
    ignore = "requires ../raw/pcgen-master PCGen data"
)]
fn wave8_build_values_and_entry_evidence() {
    use pcgen_core::build::DecisionStatus;
    use pcgen_engine::minmax_cases::MinMaxBuildCase;
    let e = engine();
    {
        let case = MinMaxBuildCase::load("arcane-hierophant-theurge").unwrap();
        assert_eq!(case.levels.len(), 20);
        assert!(case.entry_rulings.is_empty() && case.pending_entry_evidence.is_empty());
        let d = case.character(20);
        let report = e.audit_minmax_case(&case.id).unwrap();
        assert!(
            report.acquisition.errors().is_empty(),
            "{:?}",
            report.acquisition.errors()
        );
        assert!(!report
            .acquisition
            .decisions
            .iter()
            .any(|d| d.status == DecisionStatus::NeedsRuling));
        let snap = e.evaluate(&d);
        assert_eq!(snap.base_attack_bonus, 12, "arcane-hierophant-theurge");
        assert_eq!(
            snap.variables.get("ArcaneHierophantCompanionFamiliarLevel"),
            Some(&10),
            "arcane-hierophant-theurge: ArcaneHierophantCompanionFamiliarLevel"
        );
        assert_eq!(
            snap.variables
                .get("ArcaneHierophantIgnoreArcaneSpellFailure"),
            Some(&1),
            "arcane-hierophant-theurge: ArcaneHierophantIgnoreArcaneSpellFailure"
        );
        assert_eq!(
            snap.variables.get("ArcaneHierophantChannelAnimalPlantUses"),
            Some(&5),
            "arcane-hierophant-theurge: ArcaneHierophantChannelAnimalPlantUses"
        );
        assert_eq!(
            snap.variables.get("CompanionSpellbondRangeFeet"),
            Some(&30),
            "arcane-hierophant-theurge: CompanionSpellbondRangeFeet"
        );
        let mut errors = Vec::new();
        let tracks = pcgen_engine::magic::casting_levels(&e.pack, &d, &mut errors);
        assert!(errors.is_empty(), "{errors:?}");
        for track in ["Druid", "Wizard"] {
            assert_eq!(tracks[track], 17);
            assert_eq!(snap.caster_levels[track], 20);
            assert!(snap.spell_slots[&format!("{track}|9")] > 0);
        }
    }
    {
        let case = MinMaxBuildCase::load("frost-mage-cryomancer").unwrap();
        assert_eq!(case.levels.len(), 20);
        assert!(case.entry_rulings.is_empty() && case.pending_entry_evidence.is_empty());
        let d = case.character(20);
        let report = e.audit_minmax_case(&case.id).unwrap();
        assert!(
            report.acquisition.errors().is_empty(),
            "{:?}",
            report.acquisition.errors()
        );
        assert!(!report
            .acquisition
            .decisions
            .iter()
            .any(|d| d.status == DecisionStatus::NeedsRuling));
        let snap = e.evaluate(&d);
        assert_eq!(snap.base_attack_bonus, 9, "frost-mage-cryomancer");
        for (variable, expected) in [
            ("SnowcastingColdDescriptorAdded", 1),
            ("FrozenMagicColdCLBonus", 2),
            ("ColdFocusDCBonus", 1),
            ("GreaterColdFocusDCBonus", 1),
        ] {
            assert_eq!(snap.variables.get(variable), Some(&expected));
        }
        assert_eq!(
            snap.variables.get("FrostMageNaturalArmorBonus"),
            Some(&4),
            "frost-mage-cryomancer: FrostMageNaturalArmorBonus"
        );
        assert_eq!(
            snap.variables.get("FrostMageGainKnowledgeRank"),
            Some(&4),
            "frost-mage-cryomancer: FrostMageGainKnowledgeRank"
        );
        assert_eq!(
            snap.variables.get("FrostMagePiercingColdGranted"),
            Some(&1),
            "frost-mage-cryomancer: FrostMagePiercingColdGranted"
        );
        assert_eq!(
            snap.variables.get("FrostMageColdImmunity"),
            Some(&1),
            "frost-mage-cryomancer: FrostMageColdImmunity"
        );
        assert_eq!(
            snap.variables.get("PiercingColdIgnoreColdResistance"),
            Some(&1),
            "frost-mage-cryomancer: PiercingColdIgnoreColdResistance"
        );
        assert_eq!(
            snap.variables.get("FlashFrostBonusDamagePerLevel"),
            Some(&2),
            "frost-mage-cryomancer: FlashFrostBonusDamagePerLevel"
        );
        let mut errors = Vec::new();
        let tracks = pcgen_engine::magic::casting_levels(&e.pack, &d, &mut errors);
        assert!(errors.is_empty(), "{errors:?}");
        assert_eq!(tracks["Wizard"], 20);
        assert_eq!(snap.caster_levels["Wizard"], 20);
        assert!(snap.spell_slots["Wizard|9"] > 0);
    }
    {
        let case = MinMaxBuildCase::load("wild-fatespinner-savant").unwrap();
        assert_eq!(case.levels.len(), 20);
        assert!(case.entry_rulings.is_empty() && case.pending_entry_evidence.is_empty());
        let d = case.character(20);
        let report = e.audit_minmax_case(&case.id).unwrap();
        assert!(
            report.acquisition.errors().is_empty(),
            "{:?}",
            report.acquisition.errors()
        );
        assert!(!report
            .acquisition
            .decisions
            .iter()
            .any(|d| d.status == DecisionStatus::NeedsRuling));
        let snap = e.evaluate(&d);
        assert_eq!(snap.base_attack_bonus, 9, "wild-fatespinner-savant");
        assert_eq!(
            snap.variables.get("WildMageRandomDeflectorUses"),
            Some(&3),
            "wild-fatespinner-savant: WildMageRandomDeflectorUses"
        );
        assert_eq!(
            snap.variables.get("WildMageRecklessDweomerActive"),
            Some(&1),
            "wild-fatespinner-savant: WildMageRecklessDweomerActive"
        );
        assert_eq!(
            snap.variables.get("WildMageWildStrikeActive"),
            Some(&1),
            "wild-fatespinner-savant: WildMageWildStrikeActive"
        );
        assert_eq!(
            snap.variables.get("FatespinnerSpinPool"),
            Some(&5),
            "wild-fatespinner-savant: FatespinnerSpinPool"
        );
        assert_eq!(
            snap.variables.get("FatespinnerDenyFateActive"),
            Some(&1),
            "wild-fatespinner-savant: FatespinnerDenyFateActive"
        );
        assert_eq!(
            snap.variables.get("FatespinnerSealFateSavePenalty"),
            Some(&10),
            "wild-fatespinner-savant: FatespinnerSealFateSavePenalty"
        );
        let mut errors = Vec::new();
        let tracks = pcgen_engine::magic::casting_levels(&e.pack, &d, &mut errors);
        assert!(errors.is_empty(), "{errors:?}");
        assert_eq!(tracks["Wizard"], 19);
        assert_eq!(snap.caster_levels["Wizard"], 20);
        assert!(snap.spell_slots["Wizard|9"] > 0);
    }
    {
        let case = MinMaxBuildCase::load("revenant-tempest-whirlwind").unwrap();
        assert_eq!(case.levels.len(), 20);
        assert!(case.entry_rulings.is_empty() && case.pending_entry_evidence.is_empty());
        let d = case.character(20);
        let report = e.audit_minmax_case(&case.id).unwrap();
        assert!(
            report.acquisition.errors().is_empty(),
            "{:?}",
            report.acquisition.errors()
        );
        assert!(!report
            .acquisition
            .decisions
            .iter()
            .any(|d| d.status == DecisionStatus::NeedsRuling));
        let snap = e.evaluate(&d);
        assert_eq!(snap.base_attack_bonus, 20, "revenant-tempest-whirlwind");
        for variable in [
            "BladeMeditationDamageBonus",
            "OversizedTwoWeaponFightingActive",
        ] {
            assert_eq!(snap.variables.get(variable), Some(&1));
        }
        assert_eq!(
            snap.variables.get("ExoticWeaponMasterStuntsKnown"),
            Some(&3),
            "revenant-tempest-whirlwind: ExoticWeaponMasterStuntsKnown"
        );
        assert_eq!(
            snap.variables
                .get("ExoticWeaponMasterUncannyBlowStrMultiplier"),
            Some(&2),
            "revenant-tempest-whirlwind: ExoticWeaponMasterUncannyBlowStrMultiplier"
        );
        assert_eq!(
            snap.variables
                .get("ExoticWeaponMasterFlurryOfStrikesActive"),
            Some(&1),
            "revenant-tempest-whirlwind: ExoticWeaponMasterFlurryOfStrikesActive"
        );
        assert_eq!(
            snap.variables.get("RevenantBladeAncestralGuidanceFeats"),
            Some(&3),
            "revenant-tempest-whirlwind: RevenantBladeAncestralGuidanceFeats"
        );
        assert_eq!(
            snap.variables.get("RevenantBladeGiantSlayerBonus"),
            Some(&4),
            "revenant-tempest-whirlwind: RevenantBladeGiantSlayerBonus"
        );
        assert_eq!(
            snap.variables
                .get("RevenantBladeLegendaryForceTwoHandedBothEnds"),
            Some(&1),
            "revenant-tempest-whirlwind: RevenantBladeLegendaryForceTwoHandedBothEnds"
        );
        assert_eq!(
            snap.variables.get("TempestDefenseACBonus"),
            Some(&3),
            "revenant-tempest-whirlwind: TempestDefenseACBonus"
        );
        assert_eq!(
            snap.variables.get("TempestAmbidexterityAttackBonus"),
            Some(&2),
            "revenant-tempest-whirlwind: TempestAmbidexterityAttackBonus"
        );
        assert_eq!(
            snap.variables.get("TempestTwoWeaponSpringAttack"),
            Some(&1),
            "revenant-tempest-whirlwind: TempestTwoWeaponSpringAttack"
        );
        assert_eq!(
            snap.variables.get("TwoWeaponRendActive"),
            Some(&1),
            "revenant-tempest-whirlwind: TwoWeaponRendActive"
        );
    }
    {
        let case = MinMaxBuildCase::load("anarchic-constructor-savant").unwrap();
        assert_eq!(case.levels.len(), 20);
        assert!(case.entry_rulings.is_empty() && case.pending_entry_evidence.is_empty());
        let d = case.character(20);
        let report = e.audit_minmax_case(&case.id).unwrap();
        assert!(
            report.acquisition.errors().is_empty(),
            "{:?}",
            report.acquisition.errors()
        );
        assert!(!report
            .acquisition
            .decisions
            .iter()
            .any(|d| d.status == DecisionStatus::NeedsRuling));
        let snap = e.evaluate(&d);
        assert_eq!(snap.base_attack_bonus, 12, "anarchic-constructor-savant");
        assert_eq!(
            snap.variables.get("AnarchicInitiateWildSurgeBonus"),
            Some(&2),
            "anarchic-constructor-savant: AnarchicInitiateWildSurgeBonus"
        );
        assert_eq!(
            snap.variables.get("AnarchicInitiateChaoticBreachComplete"),
            Some(&1),
            "anarchic-constructor-savant: AnarchicInitiateChaoticBreachComplete"
        );
        assert_eq!(
            snap.variables
                .get("ConstructorAdvancedConstructionMenuBChoices"),
            Some(&2),
            "anarchic-constructor-savant: ConstructorAdvancedConstructionMenuBChoices"
        );
        assert_eq!(
            snap.variables.get("ConstructorEctoplasmicProtectionBonus"),
            Some(&2),
            "anarchic-constructor-savant: ConstructorEctoplasmicProtectionBonus"
        );
        assert_eq!(
            snap.variables
                .get("ConstructorEnhancedConstructionExtraConstructs"),
            Some(&1),
            "anarchic-constructor-savant: ConstructorEnhancedConstructionExtraConstructs"
        );
        assert_eq!(
            snap.variables.get("BoostConstructExtraMenuAbilities"),
            Some(&1),
            "anarchic-constructor-savant: BoostConstructExtraMenuAbilities"
        );
        assert_eq!(
            snap.variables.get("PsicrystalContainmentSecondFocus"),
            Some(&1),
            "anarchic-constructor-savant: PsicrystalContainmentSecondFocus"
        );
        assert_eq!(snap.manifester_levels["Psion"], 20);
        let mut raw = d.clone();
        raw.build_history = None;
        raw.abilities
            .retain(|(_, name)| !name.starts_with("Practiced Manifester"));
        assert_eq!(e.evaluate(&raw).manifester_levels["Psion"], 19);
        assert_eq!(
            snap.power_points["Psion"], 361,
            "311 base PP + 50 INT bonus at ML 20"
        );
    }
    {
        let case = MinMaxBuildCase::load("warmind-sweeping-slayer").unwrap();
        assert_eq!(case.levels.len(), 20);
        assert!(case.entry_rulings.is_empty() && case.pending_entry_evidence.is_empty());
        let d = case.character(20);
        let report = e.audit_minmax_case(&case.id).unwrap();
        assert!(
            report.acquisition.errors().is_empty(),
            "{:?}",
            report.acquisition.errors()
        );
        assert!(!report
            .acquisition
            .decisions
            .iter()
            .any(|d| d.status == DecisionStatus::NeedsRuling));
        let snap = e.evaluate(&d);
        assert_eq!(snap.base_attack_bonus, 19, "warmind-sweeping-slayer");
        assert_eq!(
            snap.variables.get("WarMindChainOfPersonalSuperiorityBonus"),
            Some(&4),
            "warmind-sweeping-slayer: WarMindChainOfPersonalSuperiorityBonus"
        );
        assert_eq!(
            snap.variables.get("WarMindChainOfDefensivePostureACBonus"),
            Some(&4),
            "warmind-sweeping-slayer: WarMindChainOfDefensivePostureACBonus"
        );
        assert_eq!(
            snap.variables.get("WarMindEnduringBodyDR"),
            Some(&3),
            "warmind-sweeping-slayer: WarMindEnduringBodyDR"
        );
        assert_eq!(
            snap.variables.get("WarMindSweepingStrikeAdjacent"),
            Some(&1),
            "warmind-sweeping-slayer: WarMindSweepingStrikeAdjacent"
        );
        assert_eq!(
            snap.variables.get("WarMindChainOfOverwhelmingForceDice"),
            Some(&10),
            "warmind-sweeping-slayer: WarMindChainOfOverwhelmingForceDice"
        );
        assert_eq!(
            snap.variables.get("SlayerFavoredEnemyBonus"),
            Some(&4),
            "warmind-sweeping-slayer: SlayerFavoredEnemyBonus"
        );
        assert_eq!(snap.manifester_levels["Psychic Warrior"], 20);
        let mut raw = d.clone();
        raw.build_history = None;
        raw.abilities
            .retain(|(_, name)| !name.starts_with("Practiced Manifester"));
        assert_eq!(e.evaluate(&raw).manifester_levels["Psychic Warrior"], 17);
    }
    // Reconstruct entry state from recorded acquisitions, not final-state ranks/spells.
    for (id, before, class) in [
        ("arcane-hierophant-theurge", 6, "Mystic Theurge"),
        ("arcane-hierophant-theurge", 10, "Arcane Hierophant"),
        ("frost-mage-cryomancer", 5, "Frost Mage"),
        ("frost-mage-cryomancer", 15, "Archmage"),
        ("wild-fatespinner-savant", 5, "Wild Mage"),
        ("wild-fatespinner-savant", 15, "Fatespinner"),
        ("revenant-tempest-whirlwind", 6, "Exotic Weapon Master"),
        ("revenant-tempest-whirlwind", 9, "Revenant Blade"),
        ("revenant-tempest-whirlwind", 14, "Tempest"),
        ("anarchic-constructor-savant", 5, "Anarchic Initiate"),
        ("anarchic-constructor-savant", 15, "Constructor"),
        ("warmind-sweeping-slayer", 6, "War Mind"),
        ("warmind-sweeping-slayer", 16, "Slayer"),
    ] {
        let case = MinMaxBuildCase::load(id).unwrap();
        let draft = case.character(before);
        let history = draft.build_history.as_ref().unwrap();
        let prior = draft.build_at(before, history.events.len()).unwrap();
        let report = e
            .class_entry(&prior, class, None)
            .unwrap_or_else(|err| panic!("{id} -> {class}: {err}"));
        assert!(
            report.qualified && report.requirements_met && !report.conditional,
            "{id} -> {class}: {report:?}"
        );
        assert!(
            !report.checks.is_empty(),
            "{id} -> {class} must have real entry conditions"
        );
        assert!(
            report.checks.iter().all(|c| c.satisfied == Some(true)),
            "{id} -> {class}: {report:?}"
        );
    }
}

#[test]
#[cfg_attr(
    not(pcgen_testdata),
    ignore = "requires ../raw/pcgen-master PCGen data"
)]
fn wave8_feature_thresholds_and_advancement_tracks() {
    let e = engine();
    for (class, variable, milestones) in [
        (
            "Arcane Hierophant",
            "ArcaneHierophantCompanionFamiliarLevel",
            vec![(1, 1), (10, 10)],
        ),
        (
            "Arcane Hierophant",
            "ArcaneHierophantIgnoreArcaneSpellFailure",
            vec![(1, 1), (10, 1)],
        ),
        (
            "Arcane Hierophant",
            "ArcaneHierophantChannelAnimalPlantUses",
            vec![(2, 0), (3, 1), (6, 2), (8, 2), (9, 4), (10, 5)],
        ),
        (
            "Frost Mage",
            "FrostMageNaturalArmorBonus",
            vec![(1, 1), (3, 1), (4, 2), (6, 2), (7, 3), (9, 3), (10, 4)],
        ),
        (
            "Frost Mage",
            "FrostMageGainKnowledgeRank",
            vec![(1, 0), (2, 1), (4, 2), (6, 3), (8, 4), (10, 4)],
        ),
        (
            "Frost Mage",
            "FrostMagePiercingColdGranted",
            vec![(2, 0), (3, 1)],
        ),
        ("Frost Mage", "FrostMageColdImmunity", vec![(9, 0), (10, 1)]),
        ("Fatespinner", "FatespinnerSpinPool", vec![(1, 1), (5, 5)]),
        (
            "Fatespinner",
            "FatespinnerFickleFingerRerollUses",
            vec![(1, 0), (2, 1)],
        ),
        (
            "Fatespinner",
            "FatespinnerDenyFateActive",
            vec![(3, 0), (4, 1)],
        ),
        (
            "Fatespinner",
            "FatespinnerSealFateSavePenalty",
            vec![(4, 0), (5, 10)],
        ),
        ("Wild Mage", "WildMageMagicPenalty", vec![(1, -3), (10, -3)]),
        ("Wild Mage", "WildMageMagicDice", vec![(1, 1), (10, 1)]),
        (
            "Wild Mage",
            "WildMageRandomDeflectorUses",
            vec![(1, 0), (2, 1), (4, 1), (5, 2), (7, 2), (8, 3)],
        ),
        (
            "Wild Mage",
            "WildMageRecklessDweomerActive",
            vec![(8, 0), (9, 1)],
        ),
        (
            "Wild Mage",
            "WildMageWildStrikeActive",
            vec![(9, 0), (10, 1)],
        ),
        (
            "Revenant Blade",
            "RevenantBladeAncestralGuidanceFeats",
            vec![(1, 1), (2, 1), (3, 2), (4, 2), (5, 3)],
        ),
        (
            "Revenant Blade",
            "RevenantBladeGiantSlayerBonus",
            vec![(1, 0), (2, 2), (3, 2), (4, 4)],
        ),
        (
            "Revenant Blade",
            "RevenantBladeLegendaryForceTwoHandedBothEnds",
            vec![(4, 0), (5, 1)],
        ),
        (
            "Exotic Weapon Master",
            "ExoticWeaponMasterStuntsKnown",
            vec![(1, 1), (2, 2), (3, 3)],
        ),
        (
            "Exotic Weapon Master",
            "ExoticWeaponMasterUncannyBlowStrMultiplier",
            vec![(1, 2), (3, 2)],
        ),
        (
            "Exotic Weapon Master",
            "ExoticWeaponMasterFlurryOfStrikesActive",
            vec![(1, 0), (2, 1)],
        ),
        (
            "Exotic Weapon Master",
            "ExoticWeaponMasterShowOffIntimidateBonus",
            vec![(2, 0), (3, 4)],
        ),
        (
            "Tempest",
            "TempestDefenseACBonus",
            vec![(1, 1), (2, 1), (3, 2), (4, 2), (5, 3)],
        ),
        (
            "Tempest",
            "TempestAmbidexterityAttackBonus",
            vec![(1, 0), (2, 1), (3, 1), (4, 2)],
        ),
        (
            "Tempest",
            "TempestTwoWeaponVersatility",
            vec![(2, 0), (3, 1)],
        ),
        (
            "Tempest",
            "TempestTwoWeaponSpringAttack",
            vec![(4, 0), (5, 1)],
        ),
        (
            "Anarchic Initiate",
            "AnarchicInitiateWildSurgeBonus",
            vec![(2, 0), (3, 1), (6, 1), (7, 2)],
        ),
        (
            "Anarchic Initiate",
            "AnarchicInitiateChaoticSurgeActive",
            vec![(1, 1), (10, 1)],
        ),
        (
            "Anarchic Initiate",
            "AnarchicInitiateChaoticBreachMinor",
            vec![(3, 0), (4, 1)],
        ),
        (
            "Anarchic Initiate",
            "AnarchicInitiatePostponeEnervation",
            vec![(5, 0), (6, 1)],
        ),
        (
            "Anarchic Initiate",
            "AnarchicInitiateChaoticBreachComplete",
            vec![(9, 0), (10, 1)],
        ),
        (
            "Constructor",
            "ConstructorAdvancedConstructionMenuBChoices",
            vec![(1, 1), (2, 1), (3, 2), (6, 2), (7, 3)],
        ),
        (
            "Constructor",
            "ConstructorExtendedConstructionRoundsPerLevel",
            vec![(1, 1), (2, 10)],
        ),
        (
            "Constructor",
            "ConstructorEctoplasmicProtectionBonus",
            vec![(3, 0), (4, 2), (7, 2), (8, 4)],
        ),
        (
            "Constructor",
            "ConstructorEnhancedConstructionExtraConstructs",
            vec![(4, 0), (5, 1), (8, 1), (9, 3)],
        ),
        (
            "Constructor",
            "ConstructorQuickenedConstructionSwift",
            vec![(9, 0), (10, 1)],
        ),
        (
            "War Mind",
            "WarMindChainOfPersonalSuperiorityBonus",
            vec![(1, 2), (6, 2), (7, 4)],
        ),
        (
            "War Mind",
            "WarMindChainOfDefensivePostureACBonus",
            vec![(1, 0), (2, 2), (7, 2), (8, 4)],
        ),
        (
            "War Mind",
            "WarMindEnduringBodyDR",
            vec![(2, 0), (3, 1), (5, 1), (6, 2), (8, 2), (9, 3)],
        ),
        (
            "War Mind",
            "WarMindSweepingStrikeAdjacent",
            vec![(4, 0), (5, 1)],
        ),
        (
            "War Mind",
            "WarMindChainOfOverwhelmingForceDice",
            vec![(9, 0), (10, 10)],
        ),
    ] {
        for (level, expected) in milestones {
            assert_eq!(
                e.evaluate(&character(class, level)).variables.get(variable),
                Some(&expected),
                "{class} L{level}: {variable}"
            );
        }
    }
    for (class, start, max, scopes) in [
        ("Arcane Hierophant", 1, 10, vec!["Arcane", "Divine"]),
        ("Frost Mage", 1, 10, vec!["SPELLCASTER"]),
        ("Fatespinner", 1, 4, vec!["Arcane"]),
        ("Wild Mage", 1, 10, vec!["Arcane"]),
        ("Anarchic Initiate", 1, 10, vec!["Psionic"]),
        ("Constructor", 2, 10, vec!["Psionic"]),
        ("War Mind", 1, 10, vec!["Psionic"]),
    ] {
        let advances = &e.pack.classes[class].level_spellcaster_advance;
        assert_eq!(
            advances.keys().copied().collect::<Vec<_>>(),
            (start..=max).collect::<Vec<_>>(),
            "{class}"
        );
        for actual in advances.values() {
            assert_eq!(actual.len(), scopes.len(), "{class}");
            assert!(
                scopes
                    .iter()
                    .all(|expected| actual.iter().any(|s| s.eq_ignore_ascii_case(expected))),
                "{class}"
            );
        }
    }
}

#[test]
#[cfg_attr(
    not(pcgen_testdata),
    ignore = "requires ../raw/pcgen-master PCGen data"
)]
fn wave8_native_sources_uniqueness_and_grade_boundaries() {
    use pcgen_engine::minmax_cases::MinMaxBuildCase;
    let e = engine();
    let module: serde_json::Value =
        serde_json::from_str(include_str!("../../../data/rules/minmax-builds.rules.json")).unwrap();
    let rules = module["rules"].as_array().unwrap();
    let wave: Vec<_> = rules
        .iter()
        .filter(|r| r["source"].as_str().is_some_and(|s| s.ends_with("_w8")))
        .collect();
    assert_eq!(wave.len(), 22);
    assert_eq!(
        wave.iter()
            .filter(|r| r["mechanics"]["kind"] == "class")
            .count(),
        10
    );
    let directory = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../data/rules");
    for rule in wave {
        let name = rule["name"].as_str().unwrap();
        let source = rule["source"].as_str().unwrap();
        assert_eq!(rule["replaces_base"], false, "{name}");
        assert!(!module["sources"][source]["locator"]
            .as_str()
            .unwrap()
            .trim()
            .is_empty());
        let mut registrations = 0;
        for entry in std::fs::read_dir(&directory).unwrap() {
            let entry = entry.unwrap();
            if entry.path().extension().is_some_and(|s| s == "json") {
                let doc: serde_json::Value =
                    serde_json::from_str(&std::fs::read_to_string(entry.path()).unwrap()).unwrap();
                registrations += doc["rules"]
                    .as_array()
                    .map(|rs| {
                        rs.iter()
                            .filter(|r| {
                                r["name"] == name
                                    && r["mechanics"]["kind"] == rule["mechanics"]["kind"]
                            })
                            .count()
                    })
                    .unwrap_or(0);
                if rule["mechanics"]["kind"] == "class" {
                    registrations += usize::from(doc["class_profiles"].get(name).is_some());
                }
            }
        }
        assert_eq!(registrations, 1, "{name} unique across native modules");
        let basics =
            directory.join("../../../raw/pcgen-master/data/35e/wizards_of_the_coast/rsrd/basics");
        for entry in std::fs::read_dir(basics).unwrap() {
            let entry = entry.unwrap();
            if entry.path().extension().is_some_and(|s| s == "lst") {
                for line in std::fs::read_to_string(entry.path())
                    .unwrap()
                    .lines()
                    .filter(|l| !l.starts_with('#'))
                {
                    let key = line
                        .split('\t')
                        .next()
                        .unwrap_or("")
                        .trim_start_matches("CLASS:");
                    assert!(
                        !key.eq_ignore_ascii_case(name),
                        "{name} collides with {}",
                        entry.path().display()
                    );
                }
            }
        }
    }
    // Archmage entry needs recorded spell evidence as well as high-level slots.
    let draft = MinMaxBuildCase::load("frost-mage-cryomancer")
        .unwrap()
        .character(15);
    let history = draft.build_history.as_ref().unwrap();
    let prior = draft.build_at(15, history.events.len()).unwrap();
    {
        let omitted_level = 5;
        let mut missing = prior.clone();
        missing.spells.retain(|spell| spell.level != omitted_level);
        let report = e.class_entry(&missing, "Archmage", None).unwrap();
        assert!(!report.qualified, "Level-{omitted_level} recorded spells cannot be inferred from final casting slots: {report:?}");
    }
    // A manifester-level bonus does not raise maximum power grade.
    for (id, track, grade) in [
        ("anarchic-constructor-savant", "Psion", 9),
        ("warmind-sweeping-slayer", "Psychic Warrior", 6),
    ] {
        let mut d = MinMaxBuildCase::load(id).unwrap().character(20);
        d.build_history = None;
        let state = pcgen_engine::apply_effects(&e.pack, &d);
        assert_eq!(
            state
                .max_spell_level
                .get(&pcgen_core::SpellPowerType::Psionic),
            Some(&grade),
            "{track}"
        );
    }
}

#[test]
#[cfg_attr(
    not(pcgen_testdata),
    ignore = "requires ../raw/pcgen-master PCGen data"
)]
fn wave8_bonus_feat_pool_records_reject_unavailable_or_ineligible_rewards() {
    use pcgen_core::build::Acquisition;
    use pcgen_engine::minmax_cases::MinMaxBuildCase;
    let e = engine();
    let d = MinMaxBuildCase::load("frost-mage-cryomancer")
        .unwrap()
        .character(20);
    let snap = e.evaluate(&d);
    assert_eq!(snap.ability_pool_usage["feat"].spent, 8);
    assert_eq!(snap.ability_pool_usage["wizard_feat"].spent, 1);
    for invalid in ["too_early", "ineligible", "overspent", "unknown"] {
        let mut changed = d.clone();
        let h = changed.build_history.as_mut().unwrap();
        let index = h
            .events
            .iter()
            .position(|e| matches!(e.action, Acquisition::PoolFeat { .. }))
            .unwrap();
        match invalid {
            "too_early" => h.events[index].level = 4,
            "ineligible" => {
                h.events[index].action = Acquisition::PoolFeat {
                    name: "Cold Focus".into(),
                    pool: "Wizard Feat".into(),
                }
            }
            "unknown" => {
                h.events[index].action = Acquisition::PoolFeat {
                    name: "Unknown bonus feat".into(),
                    pool: "Wizard Feat".into(),
                }
            }
            _ => h.events.push(pcgen_core::build::BuildEvent {
                level: 5,
                action: Acquisition::PoolFeat {
                    name: "Flash Frost Spell".into(),
                    pool: "Wizard Feat".into(),
                },
            }),
        }
        h.events.sort_by_key(|event| event.level);
        let audit = e.audit_build(&changed);
        assert!(
            audit
                .errors()
                .iter()
                .any(|error| error.contains("Restricted bonus pool Wizard Feat")),
            "{invalid}: {:?}",
            audit.errors()
        );
    }
    let case = MinMaxBuildCase::load("warmind-sweeping-slayer").unwrap();
    for level in [6, 20] {
        let d = case.character(level);
        let snapshot = e.evaluate(&d);
        assert!(!snapshot
            .diagnostics
            .iter()
            .any(|s| s.contains("unknown variable 'BAB'")));
        assert_eq!(
            snapshot.variables["PowerAttackMax"],
            snapshot.base_attack_bonus
        );
    }
}

#[test]
#[cfg_attr(
    not(pcgen_testdata),
    ignore = "requires ../raw/pcgen-master PCGen data"
)]
fn wave9_build_values_and_historical_entries() {
    use pcgen_core::build::DecisionStatus;
    use pcgen_engine::minmax_cases::MinMaxBuildCase;
    let e = engine();
    {
        let case = MinMaxBuildCase::load("enlightened-fist-carmendine").unwrap();
        assert_eq!(case.levels.len(), 20);
        assert!(case.entry_rulings.is_empty() && case.pending_entry_evidence.is_empty());
        let d = case.character(20);
        let report = e.audit_minmax_case(&case.id).unwrap();
        assert!(
            report.acquisition.errors().is_empty(),
            "enlightened-fist-carmendine: {:?}",
            report.acquisition.errors()
        );
        assert!(!report
            .acquisition
            .decisions
            .iter()
            .any(|d| d.status == DecisionStatus::NeedsRuling));
        let snap = e.evaluate(&d);
        assert!(
            snap.diagnostics.is_empty(),
            "enlightened-fist-carmendine: {:?}",
            snap.diagnostics
        );
        assert_eq!(snap.base_attack_bonus, 14, "enlightened-fist-carmendine");
        assert_eq!(
            snap.variables.get("EnlightenedFistMonkProgressionLevel"),
            Some(&10),
            "enlightened-fist-carmendine: EnlightenedFistMonkProgressionLevel"
        );
        assert_eq!(
            snap.variables.get("EnlightenedFistArcaneFistActive"),
            Some(&1),
            "enlightened-fist-carmendine: EnlightenedFistArcaneFistActive"
        );
        assert_eq!(
            snap.variables
                .get("EnlightenedFistArcaneRejuvenationActive"),
            Some(&1),
            "enlightened-fist-carmendine: EnlightenedFistArcaneRejuvenationActive"
        );
        assert_eq!(
            snap.variables.get("EnlightenedFistHoldRayActive"),
            Some(&1),
            "enlightened-fist-carmendine: EnlightenedFistHoldRayActive"
        );
        assert_eq!(
            snap.variables.get("CarmendineMonkIntToACActive"),
            Some(&1),
            "enlightened-fist-carmendine: CarmendineMonkIntToACActive"
        );
        assert_eq!(
            snap.variables.get("CarmendineMonkEffectiveLevelBonus"),
            Some(&2),
            "enlightened-fist-carmendine: CarmendineMonkEffectiveLevelBonus"
        );
        assert_eq!(
            snap.variables.get("SnapKickExtraUnarmedAttack"),
            Some(&1),
            "enlightened-fist-carmendine: SnapKickExtraUnarmedAttack"
        );
        assert_eq!(
            snap.variables
                .get("SuperiorUnarmedStrikeEffectiveMonkBonus"),
            Some(&4),
            "enlightened-fist-carmendine: SuperiorUnarmedStrikeEffectiveMonkBonus"
        );
        assert_eq!(
            snap.variables.get("AbjurantArmorBonus"),
            Some(&4),
            "enlightened-fist-carmendine: AbjurantArmorBonus"
        );
        let mut errors = Vec::new();
        let tracks = pcgen_engine::magic::casting_levels(&e.pack, &d, &mut errors);
        assert!(errors.is_empty(), "{errors:?}");
        assert_eq!(tracks["Wizard"], 16);
        assert_eq!(snap.caster_levels["Wizard"], 20);
        assert!(snap.spell_slots["Wizard|8"] > 0);
    }
    {
        let case = MinMaxBuildCase::load("tashalatora-zuoken-monk").unwrap();
        assert_eq!(case.levels.len(), 20);
        assert!(case.entry_rulings.is_empty() && case.pending_entry_evidence.is_empty());
        let d = case.character(20);
        let report = e.audit_minmax_case(&case.id).unwrap();
        assert!(
            report.acquisition.errors().is_empty(),
            "tashalatora-zuoken-monk: {:?}",
            report.acquisition.errors()
        );
        assert!(!report
            .acquisition
            .decisions
            .iter()
            .any(|d| d.status == DecisionStatus::NeedsRuling));
        let snap = e.evaluate(&d);
        assert!(
            snap.diagnostics.is_empty(),
            "tashalatora-zuoken-monk: {:?}",
            snap.diagnostics
        );
        assert_eq!(snap.base_attack_bonus, 14, "tashalatora-zuoken-monk");
        assert_eq!(
            snap.variables.get("FistOfZuokenMonkProgressionLevel"),
            Some(&10),
            "tashalatora-zuoken-monk: FistOfZuokenMonkProgressionLevel"
        );
        assert_eq!(
            snap.variables.get("FistOfZuokenExtraBonusFeats"),
            Some(&1),
            "tashalatora-zuoken-monk: FistOfZuokenExtraBonusFeats"
        );
        assert_eq!(
            snap.variables.get("FistOfZuokenPowersKnown"),
            Some(&20),
            "tashalatora-zuoken-monk: FistOfZuokenPowersKnown"
        );
        assert_eq!(
            snap.variables.get("TashalatoraPsionicMonkStackingActive"),
            Some(&1),
            "tashalatora-zuoken-monk: TashalatoraPsionicMonkStackingActive"
        );
        assert_eq!(
            snap.variables.get("WildTalentPsionicReserve"),
            Some(&2),
            "tashalatora-zuoken-monk: WildTalentPsionicReserve"
        );
        assert_eq!(
            snap.variables.get("MonasticTrainingMulticlassMonkActive"),
            Some(&1),
            "tashalatora-zuoken-monk: MonasticTrainingMulticlassMonkActive"
        );
        assert_eq!(snap.manifester_levels["Psychic Warrior"], 20);
        let mut raw = d.clone();
        raw.build_history = None;
        raw.abilities
            .retain(|(_, n)| !n.starts_with("Practiced Manifester"));
        assert_eq!(e.evaluate(&raw).manifester_levels["Psychic Warrior"], 18);
        let state = pcgen_engine::apply_effects(&e.pack, &raw);
        assert_eq!(
            state.max_spell_level[&pcgen_core::SpellPowerType::Psionic],
            6
        );
    }
    {
        let case = MinMaxBuildCase::load("runescarred-natures-warrior").unwrap();
        assert_eq!(case.levels.len(), 20);
        assert!(case.entry_rulings.is_empty() && case.pending_entry_evidence.is_empty());
        let d = case.character(20);
        let report = e.audit_minmax_case(&case.id).unwrap();
        assert!(
            report.acquisition.errors().is_empty(),
            "runescarred-natures-warrior: {:?}",
            report.acquisition.errors()
        );
        assert!(!report
            .acquisition
            .decisions
            .iter()
            .any(|d| d.status == DecisionStatus::NeedsRuling));
        let snap = e.evaluate(&d);
        assert!(
            snap.diagnostics.is_empty(),
            "runescarred-natures-warrior: {:?}",
            snap.diagnostics
        );
        assert_eq!(snap.base_attack_bonus, 19, "runescarred-natures-warrior");
        assert_eq!(
            snap.variables.get("NaturesWarriorWildShapeAdvance"),
            Some(&5),
            "runescarred-natures-warrior: NaturesWarriorWildShapeAdvance"
        );
        assert_eq!(
            snap.variables.get("NaturesWarriorNaturesArmamentCount"),
            Some(&3),
            "runescarred-natures-warrior: NaturesWarriorNaturesArmamentCount"
        );
        assert_eq!(
            snap.variables.get("RunescarredBerserkerMaxRunescars"),
            Some(&7),
            "runescarred-natures-warrior: RunescarredBerserkerMaxRunescars"
        );
        assert_eq!(
            snap.variables.get("RunescarredBerserkerMaxSpellLevel"),
            Some(&5),
            "runescarred-natures-warrior: RunescarredBerserkerMaxSpellLevel"
        );
        assert_eq!(
            snap.variables.get("RunescarredBerserkerExtraRageUses"),
            Some(&3),
            "runescarred-natures-warrior: RunescarredBerserkerExtraRageUses"
        );
        assert_eq!(
            snap.variables.get("RunescarredBerserkerDRCold"),
            Some(&3),
            "runescarred-natures-warrior: RunescarredBerserkerDRCold"
        );
        assert_eq!(
            snap.variables.get("RunescarredBerserkerRitualScarBonus"),
            Some(&3),
            "runescarred-natures-warrior: RunescarredBerserkerRitualScarBonus"
        );
        let mut errors = Vec::new();
        let tracks = pcgen_engine::magic::casting_levels(&e.pack, &d, &mut errors);
        assert!(errors.is_empty(), "{errors:?}");
        assert_eq!(tracks["Druid"], 6);
        assert_eq!(snap.caster_levels["Druid"], 6);
        assert!(snap.spell_slots["Druid|3"] > 0);
    }
    {
        let case = MinMaxBuildCase::load("bone-knight-templar").unwrap();
        assert_eq!(case.levels.len(), 20);
        assert!(case.entry_rulings.is_empty() && case.pending_entry_evidence.is_empty());
        let d = case.character(20);
        let report = e.audit_minmax_case(&case.id).unwrap();
        assert!(
            report.acquisition.errors().is_empty(),
            "bone-knight-templar: {:?}",
            report.acquisition.errors()
        );
        assert!(!report
            .acquisition
            .decisions
            .iter()
            .any(|d| d.status == DecisionStatus::NeedsRuling));
        let snap = e.evaluate(&d);
        assert!(
            snap.diagnostics.is_empty(),
            "bone-knight-templar: {:?}",
            snap.diagnostics
        );
        assert_eq!(snap.base_attack_bonus, 16, "bone-knight-templar");
        assert_eq!(
            snap.variables.get("PiousTemplarMettleActive"),
            Some(&1),
            "bone-knight-templar: PiousTemplarMettleActive"
        );
        assert_eq!(
            snap.variables.get("PiousTemplarSmiteUses"),
            Some(&1),
            "bone-knight-templar: PiousTemplarSmiteUses"
        );
        assert_eq!(
            snap.variables.get("PiousTemplarDR"),
            Some(&1),
            "bone-knight-templar: PiousTemplarDR"
        );
        assert_eq!(
            snap.variables.get("PiousTemplarBonusFeats"),
            Some(&1),
            "bone-knight-templar: PiousTemplarBonusFeats"
        );
        assert_eq!(
            snap.variables.get("BoneKnightBonecraftArmorReduction"),
            Some(&3),
            "bone-knight-templar: BoneKnightBonecraftArmorReduction"
        );
        assert_eq!(
            snap.variables.get("BoneKnightBoneCraftShieldActive"),
            Some(&1),
            "bone-knight-templar: BoneKnightBoneCraftShieldActive"
        );
        assert_eq!(
            snap.variables.get("BoneKnightMasterOfTheWhiteBannerBonus"),
            Some(&2),
            "bone-knight-templar: BoneKnightMasterOfTheWhiteBannerBonus"
        );
        assert_eq!(
            snap.variables.get("BoneKnightFillTheRanksActive"),
            Some(&1),
            "bone-knight-templar: BoneKnightFillTheRanksActive"
        );
        assert_eq!(
            snap.variables.get("BoneKnightExoskeletonUndeadImmunities"),
            Some(&1),
            "bone-knight-templar: BoneKnightExoskeletonUndeadImmunities"
        );
        assert_eq!(
            snap.variables.get("BoneKnightDeathStrikeSaveOrDie"),
            Some(&1),
            "bone-knight-templar: BoneKnightDeathStrikeSaveOrDie"
        );
        let mut errors = Vec::new();
        let tracks = pcgen_engine::magic::casting_levels(&e.pack, &d, &mut errors);
        assert!(errors.is_empty(), "{errors:?}");
        assert_eq!(tracks["Cleric"], 13);
        assert_eq!(snap.caster_levels["Cleric"], 17);
        assert!(snap.spell_slots["Cleric|7"] > 0);
    }
    {
        let case = MinMaxBuildCase::load("geometer-elemental-savant").unwrap();
        assert_eq!(case.levels.len(), 20);
        assert!(case.entry_rulings.is_empty() && case.pending_entry_evidence.is_empty());
        let d = case.character(20);
        let report = e.audit_minmax_case(&case.id).unwrap();
        assert!(
            report.acquisition.errors().is_empty(),
            "geometer-elemental-savant: {:?}",
            report.acquisition.errors()
        );
        assert!(!report
            .acquisition
            .decisions
            .iter()
            .any(|d| d.status == DecisionStatus::NeedsRuling));
        let snap = e.evaluate(&d);
        assert!(
            snap.diagnostics.is_empty(),
            "geometer-elemental-savant: {:?}",
            snap.diagnostics
        );
        assert_eq!(snap.base_attack_bonus, 9, "geometer-elemental-savant");
        assert_eq!(
            snap.variables.get("ElementalSavantResistanceAmount"),
            Some(&20),
            "geometer-elemental-savant: ElementalSavantResistanceAmount"
        );
        assert_eq!(
            snap.variables.get("ElementalSavantEnergyFocusBonus"),
            Some(&2),
            "geometer-elemental-savant: ElementalSavantEnergyFocusBonus"
        );
        assert_eq!(
            snap.variables.get("ElementalSavantEnergyPenetrationBonus"),
            Some(&4),
            "geometer-elemental-savant: ElementalSavantEnergyPenetrationBonus"
        );
        assert_eq!(
            snap.variables
                .get("ElementalSavantElementalPerfectionImmunity"),
            Some(&1),
            "geometer-elemental-savant: ElementalSavantElementalPerfectionImmunity"
        );
        assert_eq!(
            snap.variables.get("GeometerSpellglyphSinglePage"),
            Some(&1),
            "geometer-elemental-savant: GeometerSpellglyphSinglePage"
        );
        assert_eq!(
            snap.variables
                .get("GeometerBookOfGeometrySinglePagePerSpell"),
            Some(&1),
            "geometer-elemental-savant: GeometerBookOfGeometrySinglePagePerSpell"
        );
        assert_eq!(
            snap.variables.get("GeometerPowerfulSigilGreaterGlyph"),
            Some(&1),
            "geometer-elemental-savant: GeometerPowerfulSigilGreaterGlyph"
        );
        assert_eq!(
            snap.variables
                .get("BornOfTheThreeThundersSonicElectricityActive"),
            Some(&1),
            "geometer-elemental-savant: BornOfTheThreeThundersSonicElectricityActive"
        );
        assert_eq!(
            snap.variables.get("ResidualMagicFreeMetamagicEcho"),
            Some(&1),
            "geometer-elemental-savant: ResidualMagicFreeMetamagicEcho"
        );
        let mut errors = Vec::new();
        let tracks = pcgen_engine::magic::casting_levels(&e.pack, &d, &mut errors);
        assert!(errors.is_empty(), "{errors:?}");
        assert_eq!(tracks["Wizard"], 18);
        assert_eq!(snap.caster_levels["Wizard"], 20);
        assert!(snap.spell_slots["Wizard|9"] > 0);
    }
    {
        let case = MinMaxBuildCase::load("invisible-scarlet-corsair").unwrap();
        assert_eq!(case.levels.len(), 20);
        assert!(case.entry_rulings.is_empty() && case.pending_entry_evidence.is_empty());
        let d = case.character(20);
        let report = e.audit_minmax_case(&case.id).unwrap();
        assert!(
            report.acquisition.errors().is_empty(),
            "invisible-scarlet-corsair: {:?}",
            report.acquisition.errors()
        );
        assert!(!report
            .acquisition
            .decisions
            .iter()
            .any(|d| d.status == DecisionStatus::NeedsRuling));
        let snap = e.evaluate(&d);
        assert!(
            snap.diagnostics.is_empty(),
            "invisible-scarlet-corsair: {:?}",
            snap.diagnostics
        );
        assert_eq!(snap.base_attack_bonus, 19, "invisible-scarlet-corsair");
        assert_eq!(
            snap.variables.get("InvisibleBladeDaggerSneakAttackDice"),
            Some(&3),
            "invisible-scarlet-corsair: InvisibleBladeDaggerSneakAttackDice"
        );
        assert_eq!(
            snap.variables
                .get("InvisibleBladeUnfetteredDefenseMaxIntBonus"),
            Some(&5),
            "invisible-scarlet-corsair: InvisibleBladeUnfetteredDefenseMaxIntBonus"
        );
        assert_eq!(
            snap.variables.get("InvisibleBladeBleedingWoundActive"),
            Some(&1),
            "invisible-scarlet-corsair: InvisibleBladeBleedingWoundActive"
        );
        assert_eq!(
            snap.variables.get("InvisibleBladeUncannyFeintFreeAction"),
            Some(&1),
            "invisible-scarlet-corsair: InvisibleBladeUncannyFeintFreeAction"
        );
        assert_eq!(
            snap.variables.get("ScarletCorsairSneakAttackDice"),
            Some(&3),
            "invisible-scarlet-corsair: ScarletCorsairSneakAttackDice"
        );
        assert_eq!(
            snap.variables
                .get("ScarletCorsairCorsairsFeintFreeEvery2d4"),
            Some(&1),
            "invisible-scarlet-corsair: ScarletCorsairCorsairsFeintFreeEvery2d4"
        );
        assert_eq!(
            snap.variables
                .get("ScarletCorsairScourgeOfTheSeasRadiusFeet"),
            Some(&30),
            "invisible-scarlet-corsair: ScarletCorsairScourgeOfTheSeasRadiusFeet"
        );
        assert_eq!(
            snap.variables.get("ScarletCorsairSailorsStepDefenseBonus"),
            Some(&4),
            "invisible-scarlet-corsair: ScarletCorsairSailorsStepDefenseBonus"
        );
        assert_eq!(
            snap.variables
                .get("ScarletCorsairFrighteningLungeSavePenalty"),
            Some(&2),
            "invisible-scarlet-corsair: ScarletCorsairFrighteningLungeSavePenalty"
        );
        assert_eq!(
            snap.variables.get("CravenSneakAttackBonusDamage"),
            Some(&20),
            "invisible-scarlet-corsair: CravenSneakAttackBonusDamage"
        );
        assert_eq!(
            snap.variables.get("StaggeringStrikeActive"),
            Some(&1),
            "invisible-scarlet-corsair: StaggeringStrikeActive"
        );
        assert_eq!(
            snap.variables.get("ImperiousCommandCowerActive"),
            Some(&1),
            "invisible-scarlet-corsair: ImperiousCommandCowerActive"
        );
        assert_eq!(
            snap.variables.get("DeadEyeDexToRangedDamage30Ft"),
            Some(&1),
            "invisible-scarlet-corsair: DeadEyeDexToRangedDamage30Ft"
        );
    }
    // Eleven initial prestige entries are present in the specified six builds.
    // The twelfth transition audited below is the base Psychic Warrior entry.
    for (id, before, class) in [
        ("enlightened-fist-carmendine", 6, "Enlightened Fist"),
        ("enlightened-fist-carmendine", 16, "Abjurant Champion"),
        ("tashalatora-zuoken-monk", 2, "Psychic Warrior"),
        ("tashalatora-zuoken-monk", 6, "Fist of Zuoken"),
        ("runescarred-natures-warrior", 5, "Nature's Warrior"),
        ("runescarred-natures-warrior", 10, "Runescarred Berserker"),
        ("bone-knight-templar", 6, "Pious Templar"),
        ("bone-knight-templar", 10, "Bone Knight"),
        ("geometer-elemental-savant", 5, "Elemental Savant"),
        ("geometer-elemental-savant", 15, "Geometer"),
        ("invisible-scarlet-corsair", 5, "Invisible Blade"),
        ("invisible-scarlet-corsair", 10, "Scarlet Corsair"),
    ] {
        let d = MinMaxBuildCase::load(id).unwrap().character(before);
        let prior = d
            .build_at(before, d.build_history.as_ref().unwrap().events.len())
            .unwrap();
        let report = e
            .class_entry(&prior, class, None)
            .unwrap_or_else(|err| panic!("{id} -> {class}: {err}"));
        assert!(
            report.qualified && report.requirements_met && !report.conditional,
            "{id} -> {class}: {report:?}"
        );
        assert!(
            report.checks.iter().all(|c| c.satisfied == Some(true)),
            "{id} -> {class}: {report:?}"
        );
        if e.pack.classes[class].is_prestige {
            assert!(!report.checks.is_empty());
        }
    }
}

#[test]
#[cfg_attr(
    not(pcgen_testdata),
    ignore = "requires ../raw/pcgen-master PCGen data"
)]
fn wave9_feature_thresholds_and_advancement_tracks() {
    let e = engine();
    for (class, variable, milestones) in [
        (
            "Enlightened Fist",
            "EnlightenedFistMonkProgressionLevel",
            vec![(1, 1), (10, 10)],
        ),
        (
            "Enlightened Fist",
            "EnlightenedFistArcaneFistActive",
            vec![(2, 0), (3, 1)],
        ),
        (
            "Enlightened Fist",
            "EnlightenedFistArcaneRejuvenationActive",
            vec![(4, 0), (5, 1)],
        ),
        (
            "Enlightened Fist",
            "EnlightenedFistHoldRayActive",
            vec![(6, 0), (7, 1)],
        ),
        (
            "Fist of Zuoken",
            "FistOfZuokenMonkProgressionLevel",
            vec![(1, 1), (10, 10)],
        ),
        (
            "Fist of Zuoken",
            "FistOfZuokenExtraBonusFeats",
            vec![(4, 0), (5, 1)],
        ),
        (
            "Fist of Zuoken",
            "FistOfZuokenPowersKnown",
            vec![(1, 2), (5, 10), (10, 20)],
        ),
        (
            "Runescarred Berserker",
            "RunescarredBerserkerMaxRunescars",
            vec![(1, 7), (10, 7)],
        ),
        (
            "Runescarred Berserker",
            "RunescarredBerserkerMaxSpellLevel",
            vec![(1, 1), (2, 1), (3, 2), (5, 3), (7, 4), (9, 5), (10, 5)],
        ),
        (
            "Runescarred Berserker",
            "RunescarredBerserkerExtraRageUses",
            vec![(1, 0), (2, 1), (5, 2), (8, 3), (10, 3)],
        ),
        (
            "Runescarred Berserker",
            "RunescarredBerserkerDRCold",
            vec![(2, 0), (3, 1), (5, 1), (6, 2), (8, 2), (9, 3)],
        ),
        (
            "Runescarred Berserker",
            "RunescarredBerserkerRitualScarBonus",
            vec![(1, 0), (2, 1), (6, 2), (10, 3)],
        ),
        (
            "Nature's Warrior",
            "NaturesWarriorWildShapeAdvance",
            vec![(1, 1), (5, 5)],
        ),
        (
            "Nature's Warrior",
            "NaturesWarriorNaturesArmamentCount",
            vec![(1, 1), (2, 1), (3, 2), (4, 2), (5, 3)],
        ),
        (
            "Bone Knight",
            "BoneKnightBonecraftArmorReduction",
            vec![(1, 1), (3, 1), (4, 2), (6, 2), (7, 3)],
        ),
        (
            "Bone Knight",
            "BoneKnightBoneCraftShieldActive",
            vec![(1, 1), (10, 1)],
        ),
        (
            "Bone Knight",
            "BoneKnightMasterOfTheWhiteBannerBonus",
            vec![(2, 0), (3, 2)],
        ),
        (
            "Bone Knight",
            "BoneKnightFillTheRanksActive",
            vec![(4, 0), (5, 1)],
        ),
        (
            "Bone Knight",
            "BoneKnightExoskeletonUndeadImmunities",
            vec![(7, 0), (8, 1)],
        ),
        (
            "Bone Knight",
            "BoneKnightDeathStrikeSaveOrDie",
            vec![(9, 0), (10, 1)],
        ),
        (
            "Pious Templar",
            "PiousTemplarMettleActive",
            vec![(1, 1), (10, 1)],
        ),
        (
            "Pious Templar",
            "PiousTemplarSmiteUses",
            vec![(1, 0), (2, 1), (6, 2), (10, 3)],
        ),
        (
            "Pious Templar",
            "PiousTemplarDR",
            vec![(2, 0), (3, 1), (6, 2), (9, 3)],
        ),
        (
            "Pious Templar",
            "PiousTemplarBonusFeats",
            vec![(3, 0), (4, 1), (7, 1), (8, 2)],
        ),
        (
            "Elemental Savant",
            "ElementalSavantResistanceAmount",
            vec![(1, 5), (3, 5), (4, 10), (6, 10), (7, 20)],
        ),
        (
            "Elemental Savant",
            "ElementalSavantEnergyFocusBonus",
            vec![(2, 0), (3, 1), (7, 1), (8, 2)],
        ),
        (
            "Elemental Savant",
            "ElementalSavantEnergyPenetrationBonus",
            vec![(5, 0), (6, 2), (8, 2), (9, 4)],
        ),
        (
            "Elemental Savant",
            "ElementalSavantElementalPerfectionImmunity",
            vec![(9, 0), (10, 1)],
        ),
        (
            "Geometer",
            "GeometerSpellglyphSinglePage",
            vec![(1, 1), (5, 1)],
        ),
        (
            "Geometer",
            "GeometerBookOfGeometrySinglePagePerSpell",
            vec![(1, 0), (2, 1)],
        ),
        (
            "Geometer",
            "GeometerSightSigilRangeFeet",
            vec![(2, 0), (3, 30)],
        ),
        ("Geometer", "GeometerPassSigilActive", vec![(3, 0), (4, 1)]),
        (
            "Geometer",
            "GeometerPowerfulSigilGreaterGlyph",
            vec![(4, 0), (5, 1)],
        ),
        (
            "Invisible Blade",
            "InvisibleBladeDaggerSneakAttackDice",
            vec![(1, 1), (2, 1), (3, 2), (4, 2), (5, 3)],
        ),
        (
            "Invisible Blade",
            "InvisibleBladeUnfetteredDefenseMaxIntBonus",
            vec![(1, 1), (5, 5)],
        ),
        (
            "Invisible Blade",
            "InvisibleBladeBleedingWoundActive",
            vec![(1, 0), (2, 1)],
        ),
        (
            "Invisible Blade",
            "InvisibleBladeUncannyFeintFreeAction",
            vec![(4, 0), (5, 1)],
        ),
        (
            "Scarlet Corsair",
            "ScarletCorsairSneakAttackDice",
            vec![(2, 0), (3, 1), (6, 1), (7, 2), (9, 2), (10, 3)],
        ),
        (
            "Scarlet Corsair",
            "ScarletCorsairCorsairsFeintFreeEvery2d4",
            vec![(6, 0), (7, 1)],
        ),
        (
            "Scarlet Corsair",
            "ScarletCorsairScourgeOfTheSeasRadiusFeet",
            vec![(4, 0), (5, 30)],
        ),
        (
            "Scarlet Corsair",
            "ScarletCorsairSailorsStepDefenseBonus",
            vec![(3, 0), (4, 2), (7, 2), (8, 4)],
        ),
        (
            "Scarlet Corsair",
            "ScarletCorsairFrighteningLungeSavePenalty",
            vec![(9, 0), (10, 2)],
        ),
    ] {
        for (level, expected) in milestones {
            assert_eq!(
                e.evaluate(&character(class, level)).variables.get(variable),
                Some(&expected),
                "{class} L{level}: {variable}"
            );
        }
    }
    for (class, levels, scope) in [
        ("Enlightened Fist", vec![2, 3, 4, 5, 7, 8, 9, 10], "Arcane"),
        ("Fist of Zuoken", (1..=10).collect(), "Psionic"),
        ("Nature's Warrior", vec![2, 4], "Divine"),
        ("Bone Knight", (2..=10).collect(), "Divine"),
        (
            "Elemental Savant",
            vec![1, 2, 3, 4, 6, 7, 8, 9],
            "SPELLCASTER",
        ),
        ("Geometer", (1..=5).collect(), "Arcane"),
    ] {
        let advances = &e.pack.classes[class].level_spellcaster_advance;
        assert_eq!(
            advances.keys().copied().collect::<Vec<_>>(),
            levels,
            "{class}"
        );
        assert!(
            advances
                .values()
                .all(|ss| ss.len() == 1 && ss[0].eq_ignore_ascii_case(scope)),
            "{class}"
        );
    }
    let entity = e
        .pack
        .entities
        .iter()
        .find(|r| r.name == "Nature's Warrior" && r.metadata.class_magic.is_some())
        .unwrap();
    assert_eq!(entity.id.as_string(), "35e:cw_w9:class:natures_warrior");
    let draft = character("Nature's Warrior", 5);
    let snap = e.evaluate(&draft);
    assert_eq!(snap.variables["ClassLevel_nature_27s_20warrior"], 5);
    assert_eq!(snap.variables["ClassLevel_natures_20warrior"], 5);
}

#[test]
#[cfg_attr(
    not(pcgen_testdata),
    ignore = "requires ../raw/pcgen-master PCGen data"
)]
fn wave9_sources_feat_values_and_historical_boundaries() {
    use pcgen_engine::minmax_cases::MinMaxBuildCase;
    let e = engine();
    let module: serde_json::Value =
        serde_json::from_str(include_str!("../../../data/rules/minmax-builds.rules.json")).unwrap();
    let rules = module["rules"].as_array().unwrap();
    let wave: Vec<_> = rules
        .iter()
        .filter(|r| r["source"].as_str().is_some_and(|s| s.ends_with("_w9")))
        .collect();
    assert_eq!(wave.len(), 22);
    assert_eq!(
        wave.iter()
            .filter(|r| r["mechanics"]["kind"] == "class")
            .count(),
        10
    );
    let directory = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../data/rules");
    for rule in wave {
        let name = rule["name"].as_str().unwrap();
        let source = rule["source"].as_str().unwrap();
        assert_eq!(rule["replaces_base"], false, "{name}");
        assert!(!module["sources"][source]["locator"]
            .as_str()
            .unwrap()
            .trim()
            .is_empty());
        let mut count = 0;
        for entry in std::fs::read_dir(&directory).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_some_and(|s| s == "json") {
                let doc: serde_json::Value =
                    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
                count += doc["rules"]
                    .as_array()
                    .map(|rs| {
                        rs.iter()
                            .filter(|r| {
                                r["name"] == name
                                    && r["mechanics"]["kind"] == rule["mechanics"]["kind"]
                            })
                            .count()
                    })
                    .unwrap_or(0);
                if rule["mechanics"]["kind"] == "class" {
                    count += usize::from(doc["class_profiles"].get(name).is_some());
                }
            }
        }
        assert_eq!(count, 1, "{name} unique registration");
        for entry in std::fs::read_dir(
            directory.join("../../../raw/pcgen-master/data/35e/wizards_of_the_coast/rsrd/basics"),
        )
        .unwrap()
        {
            let path = entry.unwrap().path();
            if path.extension().is_some_and(|s| s == "lst") {
                for line in std::fs::read_to_string(path)
                    .unwrap()
                    .lines()
                    .filter(|l| !l.starts_with('#'))
                {
                    assert!(
                        !line
                            .split('\t')
                            .next()
                            .unwrap_or("")
                            .trim_start_matches("CLASS:")
                            .eq_ignore_ascii_case(name),
                        "{name} SRD collision"
                    );
                }
            }
        }
    }
    // Monastic bonus selections are sourced by the actual Monk level, not ordinary slots.
    let case = MinMaxBuildCase::load("tashalatora-zuoken-monk").unwrap();
    let d = case.character(6);
    let mut prior = d
        .build_at(6, d.build_history.as_ref().unwrap().events.len())
        .unwrap();
    assert!(
        e.class_entry(&prior, "Fist of Zuoken", None)
            .unwrap()
            .qualified
    );
    prior.monk_bonus_feats.clear();
    assert!(
        !e.class_entry(&prior, "Fist of Zuoken", None)
            .unwrap()
            .qualified,
        "Stunning Fist must come from its actual Monk bonus slot"
    );
    let d = MinMaxBuildCase::load("enlightened-fist-carmendine")
        .unwrap()
        .character(16);
    let mut prior = d
        .build_at(16, d.build_history.as_ref().unwrap().events.len())
        .unwrap();
    prior.spells.retain(|spell| spell.name != "Shield");
    assert!(
        !e.class_entry(&prior, "Abjurant Champion", None)
            .unwrap()
            .qualified,
        "An actual abjuration is required"
    );
    // Multiple Weapon Focus selections cannot replace a different mandatory feat.
    let d = MinMaxBuildCase::load("invisible-scarlet-corsair")
        .unwrap()
        .character(5);
    let mut missing = d
        .build_at(5, d.build_history.as_ref().unwrap().events.len())
        .unwrap();
    missing.abilities.retain(|(_, name)| name != "Far Shot");
    missing
        .abilities
        .push(("FEAT".into(), "Weapon Focus (Rapier)".into()));
    assert!(
        !e.class_entry(&missing, "Invisible Blade", None)
            .unwrap()
            .qualified
    );
    missing
        .abilities
        .retain(|(_, name)| name != "Point Blank Shot");
    assert!(e
        .feat_acquisition(&missing, "Dead Eye", 5, true)
        .iter()
        .any(|d| d.status == pcgen_core::build::DecisionStatus::Failed));
    // Craven scales with character level, not Rogue or prestige class levels.
    for level in [1, 5, 20] {
        let mut d = character("Rogue", level);
        d.abilities.push(("FEAT".into(), "Craven".into()));
        assert_eq!(
            e.evaluate(&d).variables["CravenSneakAttackBonusDamage"],
            level as i32
        );
    }
}

#[test]
#[cfg_attr(
    not(pcgen_testdata),
    ignore = "requires ../raw/pcgen-master PCGen data"
)]
fn wave9_authorized_flaw_and_divine_philosophy_are_source_scoped() {
    use pcgen_core::build::{Acquisition, DecisionStatus};
    use pcgen_engine::minmax_cases::MinMaxBuildCase;
    let e = engine();
    let d = MinMaxBuildCase::load("runescarred-natures-warrior")
        .unwrap()
        .character(20);
    let snap = e.evaluate(&d);
    assert_eq!(snap.ability_pool_usage["feat"].pool, 9);
    assert_eq!(snap.ability_pool_usage["feat"].spent, 9);
    assert_eq!(snap.ability_pool_usage["flaw"].spent, 1);
    let mut exposed = d.materialized().unwrap();
    // Explicit zero-rank rows expose both untrained totals in the snapshot.
    for skill in ["Listen", "Spot"] {
        exposed.skills.insert(skill.into(), 0.0);
    }
    let penalized = e.evaluate(&exposed);
    let mut without = exposed.clone();
    without
        .abilities
        .retain(|(category, _)| !category.eq_ignore_ascii_case("Flaw"));
    let plain = e.evaluate(&without);
    for skill in ["Listen", "Spot"] {
        assert_eq!(
            plain.skills[skill] - penalized.skills[skill],
            4,
            "Inattentive has its actual skill penalty"
        );
    }
    without
        .abilities
        .retain(|(_, name)| name != "Improved Bull Rush" && name != "Shock Trooper");
    assert!(
        e.feat_acquisition(&without, "Shock Trooper", 18, true)
            .iter()
            .any(|d| d.status == DecisionStatus::Failed),
        "The supporting feat cannot be omitted"
    );
    let mut late = d.clone();
    for event in &mut late.build_history.as_mut().unwrap().events {
        if matches!(&event.action, Acquisition::PoolFeat { pool, .. } if pool == "Flaw") {
            event.level = 2;
        }
    }
    late.build_history
        .as_mut()
        .unwrap()
        .events
        .sort_by_key(|event| event.level);
    assert!(
        e.audit_build(&late)
            .errors()
            .iter()
            .any(|s| s.contains("Restricted bonus pool Flaw")),
        "Flaws are creation-only"
    );
    let philosophy = MinMaxBuildCase::load("bone-knight-templar")
        .unwrap()
        .character(20);
    assert_eq!(philosophy.deity.as_deref(), Some("None"));
    assert!(
        e.evaluate(&philosophy).diagnostics.is_empty(),
        "SRD ANY is a wildcard, not a mandatory item or literal domain"
    );
    let mut unknown = philosophy.materialized().unwrap();
    unknown.domains = vec!["Unregistered Domain".into()];
    assert!(
        e.evaluate(&unknown)
            .diagnostics
            .iter()
            .any(|s| s.contains("unknown domain")),
        "Wildcard permissions still require registered domains"
    );
}

#[test]
#[cfg_attr(
    not(pcgen_testdata),
    ignore = "requires ../raw/pcgen-master PCGen data"
)]
fn wave10_build_values_and_historical_entries() {
    use pcgen_core::build::DecisionStatus;
    use pcgen_engine::minmax_cases::MinMaxBuildCase;
    let e = engine();
    {
        let case = MinMaxBuildCase::load("shadow-adept-wyrm-wizard").unwrap();
        assert_eq!(case.levels.len(), 20);
        assert!(case.entry_rulings.is_empty() && case.pending_entry_evidence.is_empty());
        let d = case.character(20);
        let report = e.audit_minmax_case(&case.id).unwrap();
        assert!(
            report.acquisition.errors().is_empty(),
            "shadow-adept-wyrm-wizard: {:?}",
            report.acquisition.errors()
        );
        assert!(!report
            .acquisition
            .decisions
            .iter()
            .any(|d| d.status == DecisionStatus::NeedsRuling));
        let snap = e.evaluate(&d);
        assert!(
            snap.diagnostics.is_empty(),
            "shadow-adept-wyrm-wizard: {:?}",
            snap.diagnostics
        );
        assert_eq!(snap.base_attack_bonus, 9, "shadow-adept-wyrm-wizard");
        assert_eq!(
            snap.variables.get("ShadowAdeptDefenseFeatCount"),
            Some(&3),
            "shadow-adept-wyrm-wizard: ShadowAdeptDefenseFeatCount"
        );
        assert_eq!(
            snap.variables.get("ShadowAdeptShieldOfShadowsACBonus"),
            Some(&4),
            "shadow-adept-wyrm-wizard: ShadowAdeptShieldOfShadowsACBonus"
        );
        assert_eq!(
            snap.variables.get("ShadowAdeptMetamagicFeatBonus"),
            Some(&2),
            "shadow-adept-wyrm-wizard: ShadowAdeptMetamagicFeatBonus"
        );
        assert_eq!(
            snap.variables.get("ShadowAdeptShadowDoubleActive"),
            Some(&1),
            "shadow-adept-wyrm-wizard: ShadowAdeptShadowDoubleActive"
        );
        assert_eq!(
            snap.variables.get("WyrmWizardSpellResearchCount"),
            Some(&1),
            "shadow-adept-wyrm-wizard: WyrmWizardSpellResearchCount"
        );
        assert_eq!(
            snap.variables.get("WyrmWizardKnowledgeOfTheWyrmBonus"),
            Some(&5),
            "shadow-adept-wyrm-wizard: WyrmWizardKnowledgeOfTheWyrmBonus"
        );
        assert_eq!(
            snap.variables.get("WyrmWizardDraconicSusurrusDCBonus"),
            Some(&1),
            "shadow-adept-wyrm-wizard: WyrmWizardDraconicSusurrusDCBonus"
        );
        assert_eq!(
            snap.variables.get("MidnightMetamagicBonusEssentia"),
            Some(&1),
            "shadow-adept-wyrm-wizard: MidnightMetamagicBonusEssentia"
        );
        let mut errors = Vec::new();
        let tracks = pcgen_engine::magic::casting_levels(&e.pack, &d, &mut errors);
        assert!(errors.is_empty(), "{errors:?}");
        assert_eq!(tracks["Wizard"], 19);
        assert_eq!(snap.caster_levels["Wizard"], 20);
        assert!(snap.spell_slots["Wizard|9"] > 0);
    }
    {
        let case = MinMaxBuildCase::load("stormlord-hammer-moradin").unwrap();
        assert_eq!(case.levels.len(), 20);
        assert!(case.entry_rulings.is_empty() && case.pending_entry_evidence.is_empty());
        let d = case.character(20);
        let report = e.audit_minmax_case(&case.id).unwrap();
        assert!(
            report.acquisition.errors().is_empty(),
            "stormlord-hammer-moradin: {:?}",
            report.acquisition.errors()
        );
        assert!(!report
            .acquisition
            .decisions
            .iter()
            .any(|d| d.status == DecisionStatus::NeedsRuling));
        let snap = e.evaluate(&d);
        assert!(
            snap.diagnostics.is_empty(),
            "stormlord-hammer-moradin: {:?}",
            snap.diagnostics
        );
        assert_eq!(snap.base_attack_bonus, 15, "stormlord-hammer-moradin");
        assert_eq!(
            snap.variables.get("StormlordEnhancedJavelinsBonus"),
            Some(&3),
            "stormlord-hammer-moradin: StormlordEnhancedJavelinsBonus"
        );
        assert_eq!(
            snap.variables.get("StormlordElectricityResistance"),
            Some(&30),
            "stormlord-hammer-moradin: StormlordElectricityResistance"
        );
        assert_eq!(
            snap.variables.get("StormlordShockingBurstJavelinActive"),
            Some(&1),
            "stormlord-hammer-moradin: StormlordShockingBurstJavelinActive"
        );
        assert_eq!(
            snap.variables.get("StormlordStormOfElementalFuryActive"),
            Some(&1),
            "stormlord-hammer-moradin: StormlordStormOfElementalFuryActive"
        );
        assert_eq!(
            snap.variables.get("HammerOfMoradinHammerReturnActive"),
            Some(&1),
            "stormlord-hammer-moradin: HammerOfMoradinHammerReturnActive"
        );
        assert_eq!(
            snap.variables.get("HammerOfMoradinPowerfulGripBonus"),
            Some(&1),
            "stormlord-hammer-moradin: HammerOfMoradinPowerfulGripBonus"
        );
        assert_eq!(
            snap.variables.get("HammerOfMoradinDamageReduction"),
            Some(&5),
            "stormlord-hammer-moradin: HammerOfMoradinDamageReduction"
        );
        let mut errors = Vec::new();
        let tracks = pcgen_engine::magic::casting_levels(&e.pack, &d, &mut errors);
        assert!(errors.is_empty(), "{errors:?}");
        assert_eq!(tracks["Cleric"], 15);
        assert_eq!(snap.caster_levels["Cleric"], 19);
        assert!(snap.spell_slots["Cleric|8"] > 0);
    }
    {
        let case = MinMaxBuildCase::load("frostrager-totem-rager").unwrap();
        assert_eq!(case.levels.len(), 20);
        assert!(case.entry_rulings.is_empty() && case.pending_entry_evidence.is_empty());
        let d = case.character(20);
        let report = e.audit_minmax_case(&case.id).unwrap();
        assert!(
            report.acquisition.errors().is_empty(),
            "frostrager-totem-rager: {:?}",
            report.acquisition.errors()
        );
        assert!(!report
            .acquisition
            .decisions
            .iter()
            .any(|d| d.status == DecisionStatus::NeedsRuling));
        let snap = e.evaluate(&d);
        assert!(
            snap.diagnostics.is_empty(),
            "frostrager-totem-rager: {:?}",
            snap.diagnostics
        );
        assert_eq!(snap.base_attack_bonus, 17, "frostrager-totem-rager");
        assert_eq!(
            snap.variables.get("FrostragerOneTwoPunchExtraAttack"),
            Some(&1),
            "frostrager-totem-rager: FrostragerOneTwoPunchExtraAttack"
        );
        assert_eq!(
            snap.variables.get("FrostragerColdDamageDice"),
            Some(&2),
            "frostrager-totem-rager: FrostragerColdDamageDice"
        );
        assert_eq!(
            snap.variables.get("FrostragerNaturalArmorBonus"),
            Some(&6),
            "frostrager-totem-rager: FrostragerNaturalArmorBonus"
        );
        assert_eq!(
            snap.variables.get("FrostragerRendActive"),
            Some(&1),
            "frostrager-totem-rager: FrostragerRendActive"
        );
        assert_eq!(
            snap.variables.get("TotemRagerCobaltRageBonusEssentia"),
            Some(&3),
            "frostrager-totem-rager: TotemRagerCobaltRageBonusEssentia"
        );
        assert_eq!(
            snap.variables.get("TotemRagerExtraRageUses"),
            Some(&2),
            "frostrager-totem-rager: TotemRagerExtraRageUses"
        );
        assert_eq!(
            snap.variables.get("TotemRagerDamageReduction"),
            Some(&2),
            "frostrager-totem-rager: TotemRagerDamageReduction"
        );
        assert_eq!(
            snap.variables.get("TotemRagerTotemChakraBindTier"),
            Some(&3),
            "frostrager-totem-rager: TotemRagerTotemChakraBindTier"
        );
        assert_eq!(
            snap.variables.get("FrozenBerserkerColdSubtypeActive"),
            Some(&1),
            "frostrager-totem-rager: FrozenBerserkerColdSubtypeActive"
        );
        assert_eq!(
            snap.variables.get("BlazingBerserkerFireSubtypeActive"),
            Some(&1),
            "frostrager-totem-rager: BlazingBerserkerFireSubtypeActive"
        );
        assert_eq!(
            snap.variables.get("CobaltRageBonusEssentia"),
            Some(&1),
            "frostrager-totem-rager: CobaltRageBonusEssentia"
        );
        assert_eq!(
            snap.variables.get("AzureToughnessBonusEssentia"),
            Some(&1),
            "frostrager-totem-rager: AzureToughnessBonusEssentia"
        );
        assert_eq!(
            snap.variables.get("CobaltPowerBonusEssentia"),
            Some(&1),
            "frostrager-totem-rager: CobaltPowerBonusEssentia"
        );
    }
    {
        let case = MinMaxBuildCase::load("cragtop-bow-initiate").unwrap();
        assert_eq!(case.levels.len(), 20);
        assert!(case.entry_rulings.is_empty() && case.pending_entry_evidence.is_empty());
        let d = case.character(20);
        let report = e.audit_minmax_case(&case.id).unwrap();
        assert!(
            report.acquisition.errors().is_empty(),
            "cragtop-bow-initiate: {:?}",
            report.acquisition.errors()
        );
        assert!(!report
            .acquisition
            .decisions
            .iter()
            .any(|d| d.status == DecisionStatus::NeedsRuling));
        let snap = e.evaluate(&d);
        assert!(
            snap.diagnostics.is_empty(),
            "cragtop-bow-initiate: {:?}",
            snap.diagnostics
        );
        assert_eq!(snap.base_attack_bonus, 20, "cragtop-bow-initiate");
        assert_eq!(
            snap.variables.get("OrderOfTheBowRangedPrecisionDice"),
            Some(&5),
            "cragtop-bow-initiate: OrderOfTheBowRangedPrecisionDice"
        );
        assert_eq!(
            snap.variables.get("OrderOfTheBowCloseCombatShotNoAoO"),
            Some(&1),
            "cragtop-bow-initiate: OrderOfTheBowCloseCombatShotNoAoO"
        );
        assert_eq!(
            snap.variables.get("OrderOfTheBowExtendedPrecisionFeet"),
            Some(&30),
            "cragtop-bow-initiate: OrderOfTheBowExtendedPrecisionFeet"
        );
        assert_eq!(
            snap.variables
                .get("CragtopArcherMountainSightPenaltyDivisor"),
            Some(&2),
            "cragtop-bow-initiate: CragtopArcherMountainSightPenaltyDivisor"
        );
        assert_eq!(
            snap.variables
                .get("CragtopArcherArcingShotMaxRangeIncrements"),
            Some(&15),
            "cragtop-bow-initiate: CragtopArcherArcingShotMaxRangeIncrements"
        );
        assert_eq!(
            snap.variables.get("CragtopArcherHorizonShotActive"),
            Some(&1),
            "cragtop-bow-initiate: CragtopArcherHorizonShotActive"
        );
        assert_eq!(
            snap.variables.get("CragtopArcherStrikeFromTheSkyDice"),
            Some(&2),
            "cragtop-bow-initiate: CragtopArcherStrikeFromTheSkyDice"
        );
        assert_eq!(
            snap.variables.get("MountainWarriorHighGroundBonus"),
            Some(&1),
            "cragtop-bow-initiate: MountainWarriorHighGroundBonus"
        );
        assert_eq!(
            snap.variables.get("SharpShootingCoverBonusDivisor"),
            Some(&2),
            "cragtop-bow-initiate: SharpShootingCoverBonusDivisor"
        );
        assert_eq!(
            snap.variables.get("RangedPinGrappleActive"),
            Some(&1),
            "cragtop-bow-initiate: RangedPinGrappleActive"
        );
    }
    {
        let case = MinMaxBuildCase::load("nightsong-exemplar-infiltrator").unwrap();
        assert_eq!(case.levels.len(), 20);
        assert!(case.entry_rulings.is_empty() && case.pending_entry_evidence.is_empty());
        let d = case.character(20);
        let report = e.audit_minmax_case(&case.id).unwrap();
        assert!(
            report.acquisition.errors().is_empty(),
            "nightsong-exemplar-infiltrator: {:?}",
            report.acquisition.errors()
        );
        assert!(!report
            .acquisition
            .decisions
            .iter()
            .any(|d| d.status == DecisionStatus::NeedsRuling));
        let snap = e.evaluate(&d);
        assert!(
            snap.diagnostics.is_empty(),
            "nightsong-exemplar-infiltrator: {:?}",
            snap.diagnostics
        );
        assert_eq!(snap.base_attack_bonus, 16, "nightsong-exemplar-infiltrator");
        assert_eq!(
            snap.variables.get("NightsongEnforcerSneakAttackDice"),
            Some(&3),
            "nightsong-exemplar-infiltrator: NightsongEnforcerSneakAttackDice"
        );
        assert_eq!(
            snap.variables.get("NightsongEnforcerTeamworkBonus"),
            Some(&4),
            "nightsong-exemplar-infiltrator: NightsongEnforcerTeamworkBonus"
        );
        assert_eq!(
            snap.variables.get("NightsongEnforcerOpportunistActive"),
            Some(&1),
            "nightsong-exemplar-infiltrator: NightsongEnforcerOpportunistActive"
        );
        assert_eq!(
            snap.variables.get("ExemplarSkillArtistryCount"),
            Some(&2),
            "nightsong-exemplar-infiltrator: ExemplarSkillArtistryCount"
        );
        assert_eq!(
            snap.variables.get("ExemplarSkillMasteryCount"),
            Some(&5),
            "nightsong-exemplar-infiltrator: ExemplarSkillMasteryCount"
        );
        assert_eq!(
            snap.variables.get("ExemplarLendTalentShareBonus"),
            Some(&2),
            "nightsong-exemplar-infiltrator: ExemplarLendTalentShareBonus"
        );
        assert_eq!(
            snap.variables.get("ExemplarBonusFeats"),
            Some(&1),
            "nightsong-exemplar-infiltrator: ExemplarBonusFeats"
        );
        assert_eq!(
            snap.variables.get("ExemplarIntellectualAgilityBonus"),
            Some(&1),
            "nightsong-exemplar-infiltrator: ExemplarIntellectualAgilityBonus"
        );
        assert_eq!(
            snap.variables.get("AbleSniperHideAfterSnipingBonus"),
            Some(&4),
            "nightsong-exemplar-infiltrator: AbleSniperHideAfterSnipingBonus"
        );
    }
    {
        let case = MinMaxBuildCase::load("midnight-wyrm-savant").unwrap();
        assert_eq!(case.levels.len(), 20);
        assert!(case.entry_rulings.is_empty() && case.pending_entry_evidence.is_empty());
        let d = case.character(20);
        let report = e.audit_minmax_case(&case.id).unwrap();
        assert!(
            report.acquisition.errors().is_empty(),
            "midnight-wyrm-savant: {:?}",
            report.acquisition.errors()
        );
        assert!(!report
            .acquisition
            .decisions
            .iter()
            .any(|d| d.status == DecisionStatus::NeedsRuling));
        let snap = e.evaluate(&d);
        assert!(
            snap.diagnostics.is_empty(),
            "midnight-wyrm-savant: {:?}",
            snap.diagnostics
        );
        assert_eq!(snap.base_attack_bonus, 10, "midnight-wyrm-savant");
        assert_eq!(
            snap.variables.get("WyrmWizardSpellResearchCount"),
            Some(&3),
            "midnight-wyrm-savant: WyrmWizardSpellResearchCount"
        );
        assert_eq!(
            snap.variables.get("WyrmWizardKnowledgeOfTheWyrmBonus"),
            Some(&10),
            "midnight-wyrm-savant: WyrmWizardKnowledgeOfTheWyrmBonus"
        );
        assert_eq!(
            snap.variables.get("WyrmWizardDraconicSusurrusDCBonus"),
            Some(&2),
            "midnight-wyrm-savant: WyrmWizardDraconicSusurrusDCBonus"
        );
        assert_eq!(
            snap.variables.get("WyrmWizardSurgeOfSorceryNoMaterialCost"),
            Some(&1),
            "midnight-wyrm-savant: WyrmWizardSurgeOfSorceryNoMaterialCost"
        );
        assert_eq!(
            snap.variables.get("ShadowAdeptDefenseFeatCount"),
            Some(&3),
            "midnight-wyrm-savant: ShadowAdeptDefenseFeatCount"
        );
        assert_eq!(
            snap.variables.get("ShadowAdeptShieldOfShadowsACBonus"),
            Some(&2),
            "midnight-wyrm-savant: ShadowAdeptShieldOfShadowsACBonus"
        );
        assert_eq!(
            snap.variables.get("MidnightMetamagicBonusEssentia"),
            Some(&1),
            "midnight-wyrm-savant: MidnightMetamagicBonusEssentia"
        );
        assert_eq!(
            snap.variables.get("MidnightAugmentationBonusEssentia"),
            Some(&1),
            "midnight-wyrm-savant: MidnightAugmentationBonusEssentia"
        );
        assert_eq!(
            snap.variables.get("PsycarnumInfusionMaxEssentiaActive"),
            Some(&1),
            "midnight-wyrm-savant: PsycarnumInfusionMaxEssentiaActive"
        );
        assert_eq!(
            snap.variables.get("AzureToughnessBonusEssentia"),
            Some(&1),
            "midnight-wyrm-savant: AzureToughnessBonusEssentia"
        );
        let mut errors = Vec::new();
        let tracks = pcgen_engine::magic::casting_levels(&e.pack, &d, &mut errors);
        assert!(errors.is_empty(), "{errors:?}");
        assert_eq!(tracks["Wizard"], 18);
        assert_eq!(snap.caster_levels["Wizard"], 20);
        assert!(snap.spell_slots["Wizard|9"] > 0);
    }
    for (id, before, class) in [
        ("shadow-adept-wyrm-wizard", 5, "Shadow Adept"),
        ("shadow-adept-wyrm-wizard", 15, "Wyrm Wizard"),
        ("stormlord-hammer-moradin", 5, "Stormlord"),
        ("stormlord-hammer-moradin", 15, "Hammer of Moradin"),
        ("frostrager-totem-rager", 7, "Frostrager"),
        ("frostrager-totem-rager", 12, "Totem Rager"),
        ("cragtop-bow-initiate", 6, "Order of the Bow Initiate"),
        ("cragtop-bow-initiate", 15, "Cragtop Archer"),
        ("nightsong-exemplar-infiltrator", 7, "Nightsong Enforcer"),
        ("nightsong-exemplar-infiltrator", 15, "Exemplar"),
        ("midnight-wyrm-savant", 6, "Wyrm Wizard"),
        ("midnight-wyrm-savant", 16, "Shadow Adept"),
    ] {
        let d = MinMaxBuildCase::load(id).unwrap().character(before);
        let prior = d
            .build_at(before, d.build_history.as_ref().unwrap().events.len())
            .unwrap();
        let report = e
            .class_entry(&prior, class, None)
            .unwrap_or_else(|err| panic!("{id} -> {class}: {err}"));
        assert!(
            report.qualified && report.requirements_met && !report.conditional,
            "{id} -> {class}: {report:?}"
        );
        assert!(!report.checks.is_empty());
        assert!(
            report.checks.iter().all(|c| c.satisfied == Some(true)),
            "{id} -> {class}: {report:?}"
        );
    }
}

#[test]
#[cfg_attr(
    not(pcgen_testdata),
    ignore = "requires ../raw/pcgen-master PCGen data"
)]
fn wave10_feature_thresholds_and_casting_schedules() {
    let e = engine();
    for (class, variable, milestones) in [
        (
            "Shadow Adept",
            "ShadowAdeptDefenseFeatCount",
            vec![(1, 3), (10, 3)],
        ),
        (
            "Shadow Adept",
            "ShadowAdeptShieldOfShadowsACBonus",
            vec![(1, 0), (2, 2), (7, 2), (8, 4)],
        ),
        (
            "Shadow Adept",
            "ShadowAdeptMetamagicFeatBonus",
            vec![(4, 0), (5, 1), (9, 1), (10, 2)],
        ),
        (
            "Shadow Adept",
            "ShadowAdeptShadowDoubleActive",
            vec![(9, 0), (10, 1)],
        ),
        (
            "Wyrm Wizard",
            "WyrmWizardSpellResearchCount",
            vec![(1, 0), (2, 1), (5, 1), (6, 2), (9, 2), (10, 3)],
        ),
        (
            "Wyrm Wizard",
            "WyrmWizardKnowledgeOfTheWyrmBonus",
            vec![(1, 1), (10, 10)],
        ),
        (
            "Wyrm Wizard",
            "WyrmWizardDraconicSusurrusDCBonus",
            vec![(2, 0), (3, 1), (8, 1), (9, 2)],
        ),
        (
            "Wyrm Wizard",
            "WyrmWizardSurgeOfSorceryNoMaterialCost",
            vec![(9, 0), (10, 1)],
        ),
        (
            "Stormlord",
            "StormlordEnhancedJavelinsBonus",
            vec![(1, 1), (4, 1), (5, 2), (8, 2), (9, 3)],
        ),
        (
            "Stormlord",
            "StormlordElectricityResistance",
            vec![(1, 0), (2, 10), (6, 10), (7, 20), (8, 20), (9, 30)],
        ),
        (
            "Stormlord",
            "StormlordShockingBurstJavelinActive",
            vec![(5, 0), (6, 1)],
        ),
        (
            "Stormlord",
            "StormlordStormOfElementalFuryActive",
            vec![(9, 0), (10, 1)],
        ),
        (
            "Hammer of Moradin",
            "HammerOfMoradinHammerReturnActive",
            vec![(1, 1), (10, 1)],
        ),
        (
            "Hammer of Moradin",
            "HammerOfMoradinPowerfulGripBonus",
            vec![(1, 0), (2, 1)],
        ),
        (
            "Hammer of Moradin",
            "HammerOfMoradinDamageReduction",
            vec![(3, 0), (4, 5), (7, 5), (8, 10)],
        ),
        (
            "Hammer of Moradin",
            "HammerOfMoradinThunderStrikeActive",
            vec![(9, 0), (10, 1)],
        ),
        (
            "Frostrager",
            "FrostragerOneTwoPunchExtraAttack",
            vec![(1, 0), (2, 1)],
        ),
        (
            "Frostrager",
            "FrostragerColdDamageDice",
            vec![(1, 1), (3, 1), (4, 2)],
        ),
        (
            "Frostrager",
            "FrostragerNaturalArmorBonus",
            vec![(1, 4), (3, 4), (4, 6)],
        ),
        ("Frostrager", "FrostragerRendActive", vec![(4, 0), (5, 1)]),
        (
            "Totem Rager",
            "TotemRagerCobaltRageBonusEssentia",
            vec![(1, 1), (3, 1), (4, 2), (6, 2), (7, 3), (9, 3), (10, 4)],
        ),
        (
            "Totem Rager",
            "TotemRagerExtraRageUses",
            vec![(1, 0), (2, 1), (5, 1), (6, 2), (9, 2), (10, 3)],
        ),
        (
            "Totem Rager",
            "TotemRagerDamageReduction",
            vec![(2, 0), (3, 1), (5, 1), (6, 2), (8, 2), (9, 3)],
        ),
        (
            "Totem Rager",
            "TotemRagerTotemChakraBindTier",
            vec![(1, 0), (2, 1), (4, 1), (5, 2), (7, 2), (8, 3)],
        ),
        (
            "Order of the Bow Initiate",
            "OrderOfTheBowRangedPrecisionDice",
            vec![(1, 1), (2, 1), (3, 2), (5, 3), (7, 4), (9, 5), (10, 5)],
        ),
        (
            "Order of the Bow Initiate",
            "OrderOfTheBowCloseCombatShotNoAoO",
            vec![(1, 0), (2, 1)],
        ),
        (
            "Order of the Bow Initiate",
            "OrderOfTheBowExtendedPrecisionFeet",
            vec![(1, 30), (9, 30), (10, 60)],
        ),
        (
            "Cragtop Archer",
            "CragtopArcherMountainSightPenaltyDivisor",
            vec![(1, 2), (5, 2)],
        ),
        (
            "Cragtop Archer",
            "CragtopArcherArcingShotMaxRangeIncrements",
            vec![(2, 10), (3, 15)],
        ),
        (
            "Cragtop Archer",
            "CragtopArcherHorizonShotActive",
            vec![(3, 0), (4, 1)],
        ),
        (
            "Cragtop Archer",
            "CragtopArcherStrikeFromTheSkyDice",
            vec![(4, 0), (5, 2)],
        ),
        (
            "Nightsong Enforcer",
            "NightsongEnforcerSneakAttackDice",
            vec![(1, 1), (3, 1), (4, 2), (6, 2), (7, 3), (9, 3), (10, 4)],
        ),
        (
            "Nightsong Enforcer",
            "NightsongEnforcerTeamworkBonus",
            vec![(1, 0), (2, 2), (5, 2), (6, 4)],
        ),
        (
            "Nightsong Enforcer",
            "NightsongEnforcerOpportunistActive",
            vec![(7, 0), (8, 1)],
        ),
        (
            "Exemplar",
            "ExemplarSkillArtistryCount",
            vec![(1, 1), (3, 1), (4, 2), (6, 2), (7, 3), (9, 3), (10, 4)],
        ),
        (
            "Exemplar",
            "ExemplarSkillMasteryCount",
            vec![(1, 1), (10, 10)],
        ),
        (
            "Exemplar",
            "ExemplarLendTalentShareBonus",
            vec![(1, 0), (2, 2), (7, 2), (8, 4)],
        ),
        (
            "Exemplar",
            "ExemplarBonusFeats",
            vec![(2, 0), (3, 1), (5, 1), (6, 2), (8, 2), (9, 3)],
        ),
        (
            "Exemplar",
            "ExemplarIntellectualAgilityBonus",
            vec![(4, 0), (5, 1)],
        ),
    ] {
        for (level, expected) in milestones {
            assert_eq!(
                e.evaluate(&character(class, level)).variables.get(variable),
                Some(&expected),
                "{class} L{level}: {variable}"
            );
        }
    }
    for (class, levels, scope) in [
        ("Shadow Adept", (1..=10).collect(), "SPELLCASTER"),
        ("Wyrm Wizard", vec![1, 3, 4, 5, 7, 8, 9, 10], "Arcane"),
        ("Stormlord", (1..=10).collect(), "Divine"),
    ] {
        let advances = &e.pack.classes[class].level_spellcaster_advance;
        assert_eq!(
            advances.keys().copied().collect::<Vec<_>>(),
            levels,
            "{class}"
        );
        assert!(
            advances
                .values()
                .all(|ss| ss.len() == 1 && ss[0].eq_ignore_ascii_case(scope)),
            "{class}"
        );
    }
    for class in [
        "Hammer of Moradin",
        "Frostrager",
        "Totem Rager",
        "Order of the Bow Initiate",
        "Cragtop Archer",
        "Nightsong Enforcer",
        "Exemplar",
    ] {
        assert!(
            e.pack.classes[class].level_spellcaster_advance.is_empty(),
            "{class}"
        );
    }
}

#[test]
#[cfg_attr(
    not(pcgen_testdata),
    ignore = "requires ../raw/pcgen-master PCGen data"
)]
fn wave10_sources_grants_essentia_and_entry_boundaries() {
    use pcgen_engine::minmax_cases::MinMaxBuildCase;
    let e = engine();
    let module: serde_json::Value =
        serde_json::from_str(include_str!("../../../data/rules/minmax-builds.rules.json")).unwrap();
    let wave: Vec<_> = module["rules"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|r| r["source"].as_str().is_some_and(|s| s.ends_with("_w10")))
        .collect();
    assert_eq!(wave.len(), 22);
    assert_eq!(
        wave.iter()
            .filter(|r| r["mechanics"]["kind"] == "class")
            .count(),
        10
    );
    for source in [
        "pgtf_w10", "dm_w10", "cd_w10", "fb_w10", "moi_w10", "cw_w10", "ros_w10", "cad_w10",
        "cs_w10", "rotW_w10", "ss_w10",
    ] {
        assert!(!module["sources"][source]["locator"]
            .as_str()
            .unwrap()
            .is_empty());
    }
    let directory = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../data/rules");
    for rule in wave {
        let name = rule["name"].as_str().unwrap();
        assert_eq!(rule["replaces_base"], false, "{name}");
        let mut count = 0;
        for entry in std::fs::read_dir(&directory).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_some_and(|s| s == "json") {
                let doc: serde_json::Value =
                    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
                count += doc["rules"]
                    .as_array()
                    .map(|rs| {
                        rs.iter()
                            .filter(|r| {
                                r["name"] == name
                                    && r["mechanics"]["kind"] == rule["mechanics"]["kind"]
                            })
                            .count()
                    })
                    .unwrap_or(0);
                if rule["mechanics"]["kind"] == "class" {
                    count += usize::from(doc["class_profiles"].get(name).is_some());
                }
            }
        }
        assert_eq!(count, 1, "{name} unique registration");
        for entry in std::fs::read_dir(
            directory.join("../../../raw/pcgen-master/data/35e/wizards_of_the_coast/rsrd/basics"),
        )
        .unwrap()
        {
            let path = entry.unwrap().path();
            if path.extension().is_some_and(|s| s == "lst") {
                for line in std::fs::read_to_string(path)
                    .unwrap()
                    .lines()
                    .filter(|l| !l.starts_with('#'))
                {
                    assert!(
                        !line
                            .split('\t')
                            .next()
                            .unwrap_or("")
                            .trim_start_matches("CLASS:")
                            .eq_ignore_ascii_case(name),
                        "{name} SRD collision"
                    );
                }
            }
        }
    }
    let case = MinMaxBuildCase::load("shadow-adept-wyrm-wizard").unwrap();
    for level in [5, 6] {
        let d = case.character(level);
        let state = pcgen_engine::apply_effects(&e.pack, &d);
        for feat in ["Insidious Magic", "Pernicious Magic", "Tenacious Magic"] {
            let entity = e
                .pack
                .entities
                .iter()
                .find(|entity| entity.name == feat)
                .unwrap();
            assert_eq!(
                state.active_abilities.contains(&entity.id.key),
                level == 6,
                "{feat} is an actual level-one class grant"
            );
            assert!(!case.feats.iter().any(|(_, name)| name == feat));
        }
    }
    for (id, expected_pool) in [
        ("shadow-adept-wyrm-wizard", 1),
        ("midnight-wyrm-savant", 3),
        ("frostrager-totem-rager", 6),
    ] {
        let d = MinMaxBuildCase::load(id)
            .unwrap()
            .character(20)
            .materialized()
            .unwrap();
        let snapshot = e.incarnum_snapshot(&d, &Default::default());
        assert!(snapshot.errors.is_empty(), "{id}: {:?}", snapshot.errors);
        assert_eq!(
            snapshot.pool, expected_pool,
            "{id}: permanent feat points only; no temporary rage or infusion duplication"
        );
    }
    let mut invalid = MinMaxBuildCase::load("midnight-wyrm-savant")
        .unwrap()
        .character(20)
        .materialized()
        .unwrap();
    invalid.stats.insert("CON".into(), 12);
    assert!(e
        .incarnum_snapshot(&invalid, &Default::default())
        .errors
        .iter()
        .any(|s| s.contains("CON 13")));
    let d = MinMaxBuildCase::load("nightsong-exemplar-infiltrator")
        .unwrap()
        .character(15);
    let mut prior = d
        .build_at(15, d.build_history.as_ref().unwrap().events.len())
        .unwrap();
    prior.skills.remove("Hide");
    prior.skills.insert("Diplomacy".into(), 13.0);
    assert!(
        e.class_entry(&prior, "Exemplar", None).unwrap().qualified,
        "Any real thirteen-rank skill can qualify"
    );
    prior.skills.insert("Diplomacy".into(), 12.0);
    assert!(!e.class_entry(&prior, "Exemplar", None).unwrap().qualified);
    let d = MinMaxBuildCase::load("nightsong-exemplar-infiltrator")
        .unwrap()
        .character(9);
    let mut prior = d
        .build_at(9, d.build_history.as_ref().unwrap().events.len())
        .unwrap();
    prior.skills.remove("Hide");
    prior.skills.insert("Diplomacy".into(), 13.0);
    assert!(
        !e.class_entry(&prior, "Exemplar", None).unwrap().qualified,
        "A real thirteen-rank skill cannot exceed the level-nine cap of twelve"
    );
    let mut low_fort = character("Wizard", 5);
    low_fort
        .abilities
        .push(("FEAT".into(), "Great Fortitude".into()));
    let report = e.class_entry(&low_fort, "Stormlord", None).unwrap();
    assert_eq!(
        report
            .checks
            .iter()
            .find(|c| c.requirement.contains("BaseSave"))
            .unwrap()
            .satisfied,
        Some(false),
        "Great Fortitude is not base Fortitude"
    );
}

#[test]
#[cfg_attr(
    not(pcgen_testdata),
    ignore = "requires ../raw/pcgen-master PCGen data"
)]
fn all_seventy_eight_minmax_reports_and_recorded_history_frames_remain_auditable() {
    use pcgen_core::build::{Acquisition, BuildEvent, BuildHistory};
    use pcgen_engine::minmax_cases::MinMaxBuildCase;
    let e = engine();
    let cases = MinMaxBuildCase::load_all().unwrap();
    assert_eq!(cases.len(), 78);
    for (id, case) in cases {
        let report = e.audit_minmax_case(&id).unwrap();
        assert!(
            report.acquisition.errors().is_empty(),
            "{id}: {:?}",
            report.acquisition.errors()
        );
        let mut d = case.character(20);
        if d.build_history.is_none() {
            // Match audit_sequence's incomplete-history adapter exactly: never
            // invent earlier skill, spell, choice, or regional evidence.
            d.build_history = Some(BuildHistory {
                initial_stats: case.stats.clone(),
                initial_alignment: case.alignment.clone(),
                recorded_through: 0,
                events: case
                    .feats
                    .iter()
                    .map(|(level, name)| BuildEvent {
                        level: *level,
                        action: Acquisition::Feat { name: name.clone() },
                    })
                    .collect(),
            });
        }
        for level in 1..=20 {
            let prior = d
                .build_at(level, d.build_history.as_ref().unwrap().events.len())
                .unwrap_or_else(|err| panic!("{id} L{level}: {err}"));
            assert_eq!(prior.total_level(), level, "{id}");
        }
    }
}

#[test]
#[cfg_attr(
    not(pcgen_testdata),
    ignore = "requires ../raw/pcgen-master PCGen data"
)]
fn wave11_build_values_and_historical_entries() {
    use pcgen_core::build::DecisionStatus;
    use pcgen_engine::minmax_cases::MinMaxBuildCase;
    let e = engine();
    {
        let case = MinMaxBuildCase::load("sapphire-forgemaster-hierarch").unwrap();
        assert_eq!(case.levels.len(), 20);
        assert!(case.entry_rulings.is_empty() && case.pending_entry_evidence.is_empty());
        let d = case.character(20);
        let report = e.audit_minmax_case(&case.id).unwrap();
        assert!(
            report.acquisition.errors().is_empty(),
            "sapphire-forgemaster-hierarch: {:?}",
            report.acquisition.errors()
        );
        assert!(!report
            .acquisition
            .decisions
            .iter()
            .any(|d| d.status == DecisionStatus::NeedsRuling));
        let snap = e.evaluate(&d);
        assert!(
            snap.diagnostics.is_empty(),
            "sapphire-forgemaster-hierarch: {:?}",
            snap.diagnostics
        );
        assert_eq!(snap.base_attack_bonus, 13, "sapphire-forgemaster-hierarch");
        assert_eq!(
            snap.variables.get("SapphireHierarchSmiteChaosUses"),
            Some(&4),
            "sapphire-forgemaster-hierarch: SapphireHierarchSmiteChaosUses"
        );
        assert_eq!(
            snap.variables.get("SapphireHierarchFavoredOfTheEidolonSR"),
            Some(&20),
            "sapphire-forgemaster-hierarch: SapphireHierarchFavoredOfTheEidolonSR"
        );
        assert_eq!(
            snap.variables.get("SapphireHierarchDamageReductionLaw"),
            Some(&6),
            "sapphire-forgemaster-hierarch: SapphireHierarchDamageReductionLaw"
        );
        assert_eq!(
            snap.variables.get("SapphireHierarchTimelessBodyActive"),
            Some(&1),
            "sapphire-forgemaster-hierarch: SapphireHierarchTimelessBodyActive"
        );
        assert_eq!(
            snap.variables
                .get("IronsoulForgemasterSecretsOfTheForgeBonus"),
            Some(&5),
            "sapphire-forgemaster-hierarch: IronsoulForgemasterSecretsOfTheForgeBonus"
        );
        assert_eq!(
            snap.variables
                .get("IronsoulForgemasterShieldBondEnergyResistance"),
            Some(&5),
            "sapphire-forgemaster-hierarch: IronsoulForgemasterShieldBondEnergyResistance"
        );
        assert_eq!(
            snap.variables.get("IronsoulForgemasterArmorBondDR"),
            Some(&1),
            "sapphire-forgemaster-hierarch: IronsoulForgemasterArmorBondDR"
        );
        assert_eq!(
            snap.variables
                .get("IronsoulForgemasterForgeLoreMaxChakraTier"),
            Some(&1),
            "sapphire-forgemaster-hierarch: IronsoulForgemasterForgeLoreMaxChakraTier"
        );
        let mut errors = Vec::new();
        let tracks = pcgen_engine::magic::casting_levels(&e.pack, &d, &mut errors);
        assert!(errors.is_empty(), "{errors:?}");
        assert_eq!(tracks["Cleric"], 13);
        assert_eq!(snap.caster_levels["Cleric"], 17);
        assert!(snap.spell_slots["Cleric|7"] > 0);
    }
    {
        let case = MinMaxBuildCase::load("soulcaster-blood-magus").unwrap();
        assert_eq!(case.levels.len(), 20);
        assert!(case.entry_rulings.is_empty() && case.pending_entry_evidence.is_empty());
        let d = case.character(20);
        let report = e.audit_minmax_case(&case.id).unwrap();
        assert!(
            report.acquisition.errors().is_empty(),
            "soulcaster-blood-magus: {:?}",
            report.acquisition.errors()
        );
        assert!(!report
            .acquisition
            .decisions
            .iter()
            .any(|d| d.status == DecisionStatus::NeedsRuling));
        let snap = e.evaluate(&d);
        assert!(
            snap.diagnostics.is_empty(),
            "soulcaster-blood-magus: {:?}",
            snap.diagnostics
        );
        assert_eq!(snap.base_attack_bonus, 9, "soulcaster-blood-magus");
        assert_eq!(
            snap.variables.get("SoulcasterArcaneInvestmentBonusDC"),
            Some(&2),
            "soulcaster-blood-magus: SoulcasterArcaneInvestmentBonusDC"
        );
        assert_eq!(
            snap.variables
                .get("SoulcasterMagicalDistillationMaxEssentia"),
            Some(&3),
            "soulcaster-blood-magus: SoulcasterMagicalDistillationMaxEssentia"
        );
        assert_eq!(
            snap.variables.get("SoulcasterChakraBindsUnlockedTier"),
            Some(&2),
            "soulcaster-blood-magus: SoulcasterChakraBindsUnlockedTier"
        );
        assert_eq!(
            snap.variables
                .get("BloodMagusBloodComponentCasterLevelBonus"),
            Some(&1),
            "soulcaster-blood-magus: BloodMagusBloodComponentCasterLevelBonus"
        );
        assert_eq!(
            snap.variables.get("BloodMagusScarificationSlotCount"),
            Some(&5),
            "soulcaster-blood-magus: BloodMagusScarificationSlotCount"
        );
        assert_eq!(
            snap.variables
                .get("BloodMagusDurableCastingConcentrationBonus"),
            Some(&5),
            "soulcaster-blood-magus: BloodMagusDurableCastingConcentrationBonus"
        );
        assert_eq!(
            snap.variables.get("BloodMagusDamageReduction"),
            Some(&1),
            "soulcaster-blood-magus: BloodMagusDamageReduction"
        );
        let mut errors = Vec::new();
        let tracks = pcgen_engine::magic::casting_levels(&e.pack, &d, &mut errors);
        assert!(errors.is_empty(), "{errors:?}");
        assert_eq!(tracks["Wizard"], 18);
        assert_eq!(snap.caster_levels["Wizard"], 20);
        assert!(snap.spell_slots["Wizard|9"] > 0);
    }
    {
        let case = MinMaxBuildCase::load("sacred-fist-tattooed-monk").unwrap();
        assert_eq!(case.levels.len(), 20);
        assert!(case.entry_rulings.is_empty() && case.pending_entry_evidence.is_empty());
        let d = case.character(20);
        let report = e.audit_minmax_case(&case.id).unwrap();
        assert!(
            report.acquisition.errors().is_empty(),
            "sacred-fist-tattooed-monk: {:?}",
            report.acquisition.errors()
        );
        assert!(!report
            .acquisition
            .decisions
            .iter()
            .any(|d| d.status == DecisionStatus::NeedsRuling));
        let snap = e.evaluate(&d);
        assert!(
            snap.diagnostics.is_empty(),
            "sacred-fist-tattooed-monk: {:?}",
            snap.diagnostics
        );
        assert_eq!(snap.base_attack_bonus, 17, "sacred-fist-tattooed-monk");
        assert_eq!(
            snap.variables.get("SacredFistMonkProgressionLevel"),
            Some(&10),
            "sacred-fist-tattooed-monk: SacredFistMonkProgressionLevel"
        );
        assert_eq!(
            snap.variables.get("SacredFistSacredFlameUses"),
            Some(&2),
            "sacred-fist-tattooed-monk: SacredFistSacredFlameUses"
        );
        assert_eq!(
            snap.variables.get("SacredFistInnerArmorBonus"),
            Some(&4),
            "sacred-fist-tattooed-monk: SacredFistInnerArmorBonus"
        );
        assert_eq!(
            snap.variables.get("TattooedMonkProgressionLevel"),
            Some(&4),
            "sacred-fist-tattooed-monk: TattooedMonkProgressionLevel"
        );
        assert_eq!(
            snap.variables.get("TattooedMonkTattooCount"),
            Some(&2),
            "sacred-fist-tattooed-monk: TattooedMonkTattooCount"
        );
        assert_eq!(
            snap.variables.get("FieryFistFireDamageDice"),
            Some(&1),
            "sacred-fist-tattooed-monk: FieryFistFireDamageDice"
        );
        assert_eq!(
            snap.variables.get("KiBlastForceOrbDice"),
            Some(&3),
            "sacred-fist-tattooed-monk: KiBlastForceOrbDice"
        );
        let mut errors = Vec::new();
        let tracks = pcgen_engine::magic::casting_levels(&e.pack, &d, &mut errors);
        assert!(errors.is_empty(), "{errors:?}");
        assert_eq!(tracks["Cleric"], 12);
        assert_eq!(snap.caster_levels["Cleric"], 16);
        assert!(snap.spell_slots["Cleric|6"] > 0);
    }
    {
        let case = MinMaxBuildCase::load("knight-phantom-cavalier").unwrap();
        assert_eq!(case.levels.len(), 20);
        assert!(case.entry_rulings.is_empty() && case.pending_entry_evidence.is_empty());
        let d = case.character(20);
        let report = e.audit_minmax_case(&case.id).unwrap();
        assert!(
            report.acquisition.errors().is_empty(),
            "knight-phantom-cavalier: {:?}",
            report.acquisition.errors()
        );
        assert!(!report
            .acquisition
            .decisions
            .iter()
            .any(|d| d.status == DecisionStatus::NeedsRuling));
        let snap = e.evaluate(&d);
        assert!(
            snap.diagnostics.is_empty(),
            "knight-phantom-cavalier: {:?}",
            snap.diagnostics
        );
        assert_eq!(snap.base_attack_bonus, 18, "knight-phantom-cavalier");
        assert_eq!(
            snap.variables.get("KnightPhantomPhantomSteedAspectTier"),
            Some(&4),
            "knight-phantom-cavalier: KnightPhantomPhantomSteedAspectTier"
        );
        assert_eq!(
            snap.variables.get("KnightPhantomBonusFeats"),
            Some(&2),
            "knight-phantom-cavalier: KnightPhantomBonusFeats"
        );
        assert_eq!(
            snap.variables.get("KnightPhantomIncorporealGazeActive"),
            Some(&1),
            "knight-phantom-cavalier: KnightPhantomIncorporealGazeActive"
        );
        assert_eq!(
            snap.variables.get("CavalierDeadlyChargeUses"),
            Some(&1),
            "knight-phantom-cavalier: CavalierDeadlyChargeUses"
        );
        assert_eq!(
            snap.variables.get("CavalierMountedWeaponBonus"),
            Some(&2),
            "knight-phantom-cavalier: CavalierMountedWeaponBonus"
        );
        assert_eq!(
            snap.variables.get("CavalierUnstoppableChargeMultiplier"),
            Some(&4),
            "knight-phantom-cavalier: CavalierUnstoppableChargeMultiplier"
        );
        let mut errors = Vec::new();
        let tracks = pcgen_engine::magic::casting_levels(&e.pack, &d, &mut errors);
        assert!(errors.is_empty(), "{errors:?}");
        assert_eq!(tracks["Wizard"], 13);
        assert_eq!(snap.caster_levels["Wizard"], 17);
        assert!(snap.spell_slots["Wizard|7"] > 0);
    }
    {
        let case = MinMaxBuildCase::load("hospitaler-cavalier-champion").unwrap();
        assert_eq!(case.levels.len(), 20);
        assert!(case.entry_rulings.is_empty() && case.pending_entry_evidence.is_empty());
        let d = case.character(20);
        let report = e.audit_minmax_case(&case.id).unwrap();
        assert!(
            report.acquisition.errors().is_empty(),
            "hospitaler-cavalier-champion: {:?}",
            report.acquisition.errors()
        );
        assert!(!report
            .acquisition
            .decisions
            .iter()
            .any(|d| d.status == DecisionStatus::NeedsRuling));
        let snap = e.evaluate(&d);
        assert!(
            snap.diagnostics.is_empty(),
            "hospitaler-cavalier-champion: {:?}",
            snap.diagnostics
        );
        assert_eq!(snap.base_attack_bonus, 19, "hospitaler-cavalier-champion");
        assert_eq!(
            snap.variables.get("HospitalerBonusFeats"),
            Some(&2),
            "hospitaler-cavalier-champion: HospitalerBonusFeats"
        );
        assert_eq!(
            snap.variables.get("HospitalerLayOnHandsStackLevel"),
            Some(&8),
            "hospitaler-cavalier-champion: HospitalerLayOnHandsStackLevel"
        );
        assert_eq!(
            snap.variables.get("HospitalerRemoveDiseaseWeeklyUses"),
            Some(&2),
            "hospitaler-cavalier-champion: HospitalerRemoveDiseaseWeeklyUses"
        );
        assert_eq!(
            snap.variables.get("CavalierDeadlyChargeUses"),
            Some(&2),
            "hospitaler-cavalier-champion: CavalierDeadlyChargeUses"
        );
        assert_eq!(
            snap.variables.get("CavalierMountedWeaponBonus"),
            Some(&2),
            "hospitaler-cavalier-champion: CavalierMountedWeaponBonus"
        );
        assert_eq!(
            snap.variables.get("CavalierUnstoppableChargeMultiplier"),
            Some(&4),
            "hospitaler-cavalier-champion: CavalierUnstoppableChargeMultiplier"
        );
        assert_eq!(
            snap.variables.get("CavalierFullMountedAttackActive"),
            Some(&1),
            "hospitaler-cavalier-champion: CavalierFullMountedAttackActive"
        );
        let mut errors = Vec::new();
        let tracks = pcgen_engine::magic::casting_levels(&e.pack, &d, &mut errors);
        assert!(errors.is_empty(), "{errors:?}");
        assert_eq!(tracks["Cleric"], 8);
        assert_eq!(snap.caster_levels["Cleric"], 12);
        assert!(snap.spell_slots["Cleric|4"] > 0);
    }
    {
        let case = MinMaxBuildCase::load("blood-magus-skin-acolyte").unwrap();
        assert_eq!(case.levels.len(), 20);
        assert!(case.entry_rulings.is_empty() && case.pending_entry_evidence.is_empty());
        let d = case.character(20);
        let report = e.audit_minmax_case(&case.id).unwrap();
        assert!(
            report.acquisition.errors().is_empty(),
            "blood-magus-skin-acolyte: {:?}",
            report.acquisition.errors()
        );
        assert!(!report
            .acquisition
            .decisions
            .iter()
            .any(|d| d.status == DecisionStatus::NeedsRuling));
        let snap = e.evaluate(&d);
        assert!(
            snap.diagnostics.is_empty(),
            "blood-magus-skin-acolyte: {:?}",
            snap.diagnostics
        );
        assert_eq!(snap.base_attack_bonus, 9, "blood-magus-skin-acolyte");
        assert_eq!(
            snap.variables
                .get("BloodMagusBloodComponentCasterLevelBonus"),
            Some(&1),
            "blood-magus-skin-acolyte: BloodMagusBloodComponentCasterLevelBonus"
        );
        assert_eq!(
            snap.variables.get("BloodMagusScarificationSlotCount"),
            Some(&5),
            "blood-magus-skin-acolyte: BloodMagusScarificationSlotCount"
        );
        assert_eq!(
            snap.variables
                .get("BloodMagusDurableCastingConcentrationBonus"),
            Some(&10),
            "blood-magus-skin-acolyte: BloodMagusDurableCastingConcentrationBonus"
        );
        assert_eq!(
            snap.variables.get("BloodMagusDamageReduction"),
            Some(&3),
            "blood-magus-skin-acolyte: BloodMagusDamageReduction"
        );
        assert_eq!(
            snap.variables.get("BloodMagusBloodwalkActive"),
            Some(&1),
            "blood-magus-skin-acolyte: BloodMagusBloodwalkActive"
        );
        assert_eq!(
            snap.variables.get("AcolyteOfTheSkinNaturalArmorBonus"),
            Some(&2),
            "blood-magus-skin-acolyte: AcolyteOfTheSkinNaturalArmorBonus"
        );
        assert_eq!(
            snap.variables.get("AcolyteOfTheSkinDexBonus"),
            Some(&2),
            "blood-magus-skin-acolyte: AcolyteOfTheSkinDexBonus"
        );
        assert_eq!(
            snap.variables.get("AcolyteOfTheSkinConBonus"),
            Some(&2),
            "blood-magus-skin-acolyte: AcolyteOfTheSkinConBonus"
        );
        assert_eq!(
            snap.variables.get("AcolyteOfTheSkinIntBonus"),
            Some(&2),
            "blood-magus-skin-acolyte: AcolyteOfTheSkinIntBonus"
        );
        let mut errors = Vec::new();
        let tracks = pcgen_engine::magic::casting_levels(&e.pack, &d, &mut errors);
        assert!(errors.is_empty(), "{errors:?}");
        assert_eq!(tracks["Wizard"], 15);
        assert_eq!(snap.caster_levels["Wizard"], 19);
        assert!(snap.spell_slots["Wizard|8"] > 0);
    }
    for (id, before, class) in [
        ("sapphire-forgemaster-hierarch", 5, "Sapphire Hierarch"),
        ("sapphire-forgemaster-hierarch", 15, "Ironsoul Forgemaster"),
        ("soulcaster-blood-magus", 5, "Soulcaster"),
        ("soulcaster-blood-magus", 15, "Blood Magus"),
        ("sacred-fist-tattooed-monk", 6, "Sacred Fist"),
        ("sacred-fist-tattooed-monk", 16, "Tattooed Monk"),
        ("knight-phantom-cavalier", 6, "Knight Phantom"),
        ("knight-phantom-cavalier", 16, "Cavalier"),
        ("hospitaler-cavalier-champion", 6, "Hospitaler"),
        ("hospitaler-cavalier-champion", 14, "Cavalier"),
        ("blood-magus-skin-acolyte", 5, "Blood Magus"),
        ("blood-magus-skin-acolyte", 15, "Acolyte of the Skin"),
    ] {
        let d = MinMaxBuildCase::load(id).unwrap().character(before);
        let prior = d
            .build_at(before, d.build_history.as_ref().unwrap().events.len())
            .unwrap();
        let report = e
            .class_entry(&prior, class, None)
            .unwrap_or_else(|err| panic!("{id} -> {class}: {err}"));
        assert!(
            report.qualified && report.requirements_met && !report.conditional,
            "{id} -> {class}: {report:?}"
        );
        assert!(!report.checks.is_empty());
        assert!(
            report.checks.iter().all(|c| c.satisfied == Some(true)),
            "{id} -> {class}: {report:?}"
        );
    }
}

#[test]
#[cfg_attr(
    not(pcgen_testdata),
    ignore = "requires ../raw/pcgen-master PCGen data"
)]
fn wave11_feature_thresholds_and_casting_schedules() {
    let e = engine();
    for (class, variable, milestones) in [
        (
            "Ironsoul Forgemaster",
            "IronsoulForgemasterSecretsOfTheForgeBonus",
            vec![(1, 1), (5, 5), (10, 10)],
        ),
        (
            "Ironsoul Forgemaster",
            "IronsoulForgemasterShieldBondEnergyResistance",
            vec![(1, 5), (10, 5)],
        ),
        (
            "Ironsoul Forgemaster",
            "IronsoulForgemasterArmorBondDR",
            vec![(4, 0), (5, 1), (10, 1)],
        ),
        (
            "Ironsoul Forgemaster",
            "IronsoulForgemasterWeaponBondDazeActive",
            vec![(8, 0), (9, 1)],
        ),
        (
            "Ironsoul Forgemaster",
            "IronsoulForgemasterForgeLoreMaxChakraTier",
            vec![(1, 0), (2, 1), (5, 1), (6, 2), (9, 2), (10, 3)],
        ),
        (
            "Sapphire Hierarch",
            "SapphireHierarchSmiteChaosUses",
            vec![(1, 1), (3, 1), (4, 2), (6, 2), (7, 3), (9, 3), (10, 4)],
        ),
        (
            "Sapphire Hierarch",
            "SapphireHierarchFavoredOfTheEidolonSR",
            vec![(1, 11), (10, 20)],
        ),
        (
            "Sapphire Hierarch",
            "SapphireHierarchDamageReductionLaw",
            vec![(2, 0), (3, 2), (5, 2), (6, 4), (8, 4), (9, 6)],
        ),
        (
            "Sapphire Hierarch",
            "SapphireHierarchTimelessBodyActive",
            vec![(9, 0), (10, 1)],
        ),
        (
            "Soulcaster",
            "SoulcasterArcaneInvestmentBonusDC",
            vec![(1, 1), (6, 1), (7, 2)],
        ),
        (
            "Soulcaster",
            "SoulcasterMagicalDistillationMaxEssentia",
            vec![(1, 0), (2, 1), (5, 1), (6, 2), (9, 2), (10, 3)],
        ),
        (
            "Soulcaster",
            "SoulcasterChakraBindsUnlockedTier",
            vec![(2, 0), (3, 1), (7, 1), (8, 2)],
        ),
        (
            "Sacred Fist",
            "SacredFistMonkProgressionLevel",
            vec![(1, 1), (10, 10)],
        ),
        (
            "Sacred Fist",
            "SacredFistSacredFlameUses",
            vec![(3, 0), (4, 1), (7, 1), (8, 2)],
        ),
        (
            "Sacred Fist",
            "SacredFistInnerArmorBonus",
            vec![(9, 0), (10, 4)],
        ),
        (
            "Sacred Fist",
            "SacredFistNoLightOrMediumArmorCode",
            vec![(1, 1), (10, 1)],
        ),
        (
            "Tattooed Monk",
            "TattooedMonkProgressionLevel",
            vec![(1, 1), (10, 10)],
        ),
        (
            "Tattooed Monk",
            "TattooedMonkTattooCount",
            vec![
                (1, 1),
                (2, 1),
                (3, 2),
                (4, 2),
                (5, 3),
                (6, 3),
                (7, 4),
                (8, 4),
                (9, 5),
                (10, 5),
            ],
        ),
        (
            "Tattooed Monk",
            "TattooedMonkDailyTattooUsesPerTattoo",
            vec![(1, 1), (10, 1)],
        ),
        (
            "Knight Phantom",
            "KnightPhantomPhantomSteedAspectTier",
            vec![(1, 1), (3, 1), (4, 2), (6, 2), (7, 3), (9, 3), (10, 4)],
        ),
        (
            "Knight Phantom",
            "KnightPhantomBonusFeats",
            vec![(2, 0), (3, 1), (6, 1), (7, 2), (10, 2)],
        ),
        (
            "Knight Phantom",
            "KnightPhantomIncorporealGazeActive",
            vec![(9, 0), (10, 1)],
        ),
        (
            "Hospitaler",
            "HospitalerBonusFeats",
            vec![(1, 0), (2, 1), (5, 1), (6, 2), (9, 2), (10, 3)],
        ),
        (
            "Hospitaler",
            "HospitalerLayOnHandsStackLevel",
            vec![(1, 1), (10, 10)],
        ),
        (
            "Hospitaler",
            "HospitalerRemoveDiseaseWeeklyUses",
            vec![(2, 0), (3, 1), (5, 1), (6, 2), (8, 2), (9, 3)],
        ),
        (
            "Cavalier",
            "CavalierDeadlyChargeUses",
            vec![(1, 0), (2, 1), (5, 1), (6, 2), (9, 2), (10, 3)],
        ),
        (
            "Cavalier",
            "CavalierMountedWeaponBonus",
            vec![(1, 1), (3, 1), (4, 2), (6, 2), (7, 3), (9, 3), (10, 4)],
        ),
        (
            "Cavalier",
            "CavalierUnstoppableChargeMultiplier",
            vec![(1, 3), (2, 4), (9, 4), (10, 5)],
        ),
        (
            "Cavalier",
            "CavalierFullMountedAttackActive",
            vec![(5, 0), (6, 1)],
        ),
        (
            "Blood Magus",
            "BloodMagusBloodComponentCasterLevelBonus",
            vec![(1, 1), (10, 1)],
        ),
        (
            "Blood Magus",
            "BloodMagusScarificationSlotCount",
            vec![(1, 1), (4, 4), (5, 5), (10, 5)],
        ),
        (
            "Blood Magus",
            "BloodMagusDurableCastingConcentrationBonus",
            vec![(1, 1), (10, 10)],
        ),
        (
            "Blood Magus",
            "BloodMagusDamageReduction",
            vec![(2, 0), (3, 1), (5, 1), (6, 2), (8, 2), (9, 3)],
        ),
        (
            "Blood Magus",
            "BloodMagusBloodwalkActive",
            vec![(9, 0), (10, 1)],
        ),
        (
            "Acolyte of the Skin",
            "AcolyteOfTheSkinNaturalArmorBonus",
            vec![(1, 1), (4, 1), (5, 2)],
        ),
        (
            "Acolyte of the Skin",
            "AcolyteOfTheSkinDexBonus",
            vec![(1, 2), (10, 2)],
        ),
        (
            "Acolyte of the Skin",
            "AcolyteOfTheSkinConBonus",
            vec![(2, 0), (3, 2)],
        ),
        (
            "Acolyte of the Skin",
            "AcolyteOfTheSkinIntBonus",
            vec![(4, 0), (5, 2)],
        ),
        (
            "Acolyte of the Skin",
            "AcolyteOfTheSkinSymbiosisOutsiderType",
            vec![(9, 0), (10, 1)],
        ),
    ] {
        for (level, expected) in milestones {
            assert_eq!(
                e.evaluate(&character(class, level)).variables.get(variable),
                Some(&expected),
                "{class} L{level}: {variable}"
            );
        }
    }
    for (class, levels, scope) in [
        ("Sapphire Hierarch", (1..=10).collect(), "Divine"),
        ("Soulcaster", (1..=10).collect(), "Arcane"),
        ("Sacred Fist", vec![1, 2, 3, 5, 6, 7, 9, 10], "Divine"),
        ("Knight Phantom", (2..=10).collect(), "Arcane"),
        ("Hospitaler", vec![1, 2, 4, 5, 7, 8, 10], "Divine"),
        ("Blood Magus", vec![2, 3, 4, 6, 7, 8, 9, 10], "Arcane"),
        ("Acolyte of the Skin", vec![2, 4, 6, 8, 10], "Arcane"),
    ] {
        let advances = &e.pack.classes[class].level_spellcaster_advance;
        assert_eq!(
            advances.keys().copied().collect::<Vec<_>>(),
            levels,
            "{class}"
        );
        assert!(
            advances
                .values()
                .all(|ss| ss.len() == 1 && ss[0].eq_ignore_ascii_case(scope)),
            "{class}"
        );
    }
    for class in ["Ironsoul Forgemaster", "Tattooed Monk", "Cavalier"] {
        assert!(
            e.pack.classes[class].level_spellcaster_advance.is_empty(),
            "{class}"
        );
    }
}

#[test]
#[cfg_attr(
    not(pcgen_testdata),
    ignore = "requires ../raw/pcgen-master PCGen data"
)]
fn wave11_sources_essentia_and_prerequisite_boundaries() {
    use pcgen_engine::minmax_cases::MinMaxBuildCase;
    let e = engine();
    let module: serde_json::Value =
        serde_json::from_str(include_str!("../../../data/rules/minmax-builds.rules.json")).unwrap();
    let wave: Vec<_> = module["rules"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|r| r["source"].as_str().is_some_and(|s| s.ends_with("_w11")))
        .collect();
    assert_eq!(wave.len(), 22);
    assert_eq!(
        wave.iter()
            .filter(|r| r["mechanics"]["kind"] == "class")
            .count(),
        10
    );
    for source in [
        "moi_w11", "cd_w11", "cw_w11", "fn_w11", "car_w11", "cad_w11", "cs_w11", "ph2_w11",
    ] {
        assert!(!module["sources"][source]["locator"]
            .as_str()
            .unwrap()
            .is_empty());
    }
    let directory = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../data/rules");
    for rule in wave {
        let name = rule["name"].as_str().unwrap();
        assert_eq!(rule["replaces_base"], false, "{name}");
        let mut count = 0;
        for entry in std::fs::read_dir(&directory).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_some_and(|s| s == "json") {
                let doc: serde_json::Value =
                    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
                count += doc["rules"]
                    .as_array()
                    .map(|rs| {
                        rs.iter()
                            .filter(|r| {
                                r["name"] == name
                                    && r["mechanics"]["kind"] == rule["mechanics"]["kind"]
                            })
                            .count()
                    })
                    .unwrap_or(0);
                if rule["mechanics"]["kind"] == "class" {
                    count += usize::from(doc["class_profiles"].get(name).is_some());
                }
            }
        }
        assert_eq!(count, 1, "{name} unique registration");
        for entry in std::fs::read_dir(
            directory.join("../../../raw/pcgen-master/data/35e/wizards_of_the_coast/rsrd/basics"),
        )
        .unwrap()
        {
            let path = entry.unwrap().path();
            if path.extension().is_some_and(|s| s == "lst") {
                for line in std::fs::read_to_string(path)
                    .unwrap()
                    .lines()
                    .filter(|l| !l.starts_with('#'))
                {
                    assert!(
                        !line
                            .split('\t')
                            .next()
                            .unwrap_or("")
                            .trim_start_matches("CLASS:")
                            .eq_ignore_ascii_case(name),
                        "{name} SRD collision"
                    );
                }
            }
        }
    }
    for (id, expected_pool) in [
        ("sapphire-forgemaster-hierarch", 5),
        ("soulcaster-blood-magus", 1),
        ("knight-phantom-cavalier", 1),
        ("hospitaler-cavalier-champion", 2),
        ("blood-magus-skin-acolyte", 1),
    ] {
        let d = MinMaxBuildCase::load(id)
            .unwrap()
            .character(20)
            .materialized()
            .unwrap();
        let snapshot = e.incarnum_snapshot(&d, &Default::default());
        assert!(snapshot.errors.is_empty(), "{id}: {:?}", snapshot.errors);
        assert_eq!(
            snapshot.pool, expected_pool,
            "{id}: permanent points exactly once, no invented meldshaping advancement"
        );
    }
    let c = MinMaxBuildCase::load("sacred-fist-tattooed-monk").unwrap();
    assert_eq!(
        c.monk_bonus_feats[&1],
        pcgen_core::character::MonkBonusFeat::StunningFist
    );
    assert_eq!(
        c.monk_bonus_feats[&2],
        pcgen_core::character::MonkBonusFeat::CombatReflexes
    );
    assert!(c
        .feats
        .iter()
        .any(|(l, n)| *l == 1 && n == "Improved Grapple"));
    assert!(!c.feats.iter().any(|(_, n)| n == "Stunning Fist"));
    let early = c.character(6).materialized().unwrap();
    assert_eq!(e.evaluate(&early).base_attack_bonus, 4);
    assert!(
        e.class_entry(&early, "Sacred Fist", None)
            .unwrap()
            .qualified
    );
    let grants = pcgen_engine::apply_effects(&e.pack, &early);
    let stunning = e
        .pack
        .entities
        .iter()
        .find(|entity| entity.name == "Stunning Fist")
        .unwrap();
    assert!(grants.active_abilities.contains(&stunning.id.key));
    let specs: serde_json::Value =
        serde_json::from_str(include_str!("../../../data/rules/minmax-builds.rules.json")).unwrap();
    for rule in specs["rules"].as_array().unwrap().iter().filter(|r| {
        r["source"].as_str().is_some_and(|s| s.ends_with("_w11"))
            && r["mechanics"]["kind"] == "feat"
    }) {
        let name = rule["name"].as_str().unwrap();
        let mut d = character("Fighter", 20);
        for stat in ["STR", "DEX", "CON", "INT", "WIS", "CHA"] {
            d.stats.insert(stat.into(), 18);
        }
        d.abilities = [
            "Combat Expertise",
            "Power Attack",
            "Improved Unarmed Strike",
            "Stunning Fist",
            "Fiery Fist",
        ]
        .into_iter()
        .map(|n| ("FEAT".into(), n.into()))
        .collect();
        d.abilities.retain(|(_, n)| n != name);
        let positive = e.feat_acquisition(&d, name, 20, true);
        assert!(
            positive
                .iter()
                .all(|p| p.status == pcgen_core::build::DecisionStatus::Satisfied),
            "{name}: positive prerequisites: {positive:?}"
        );
        d.abilities.push(("FEAT".into(), name.into()));
        let snapshot = e.evaluate(&d);
        for effect in rule["effects"].as_array().unwrap() {
            let variable = effect["action"]["name"].as_str().unwrap();
            let expected = effect["action"]["expression"]
                .as_str()
                .unwrap()
                .parse::<i32>()
                .unwrap();
            assert_eq!(
                snapshot.variables.get(variable),
                Some(&expected),
                "{name}: {variable}"
            );
        }
        d.abilities.retain(|(_, n)| n != name);
        if name.starts_with("Cobalt")
            || [
                "Sapphire Smite",
                "Incarnum Spellshaping",
                "Open Lesser Chakra",
                "Open Greater Chakra",
                "Expanded Soulmeld Capacity",
            ]
            .contains(&name)
        {
            d.stats.insert("CON".into(), 12);
        } else {
            d.abilities.clear();
        }
        assert!(
            e.feat_acquisition(&d, name, 20, true)
                .iter()
                .any(|p| p.status == pcgen_core::build::DecisionStatus::Failed),
            "{name}: reject missing requirements"
        );
    }
    let mut d = character("Fighter", 20);
    for stat in ["STR", "DEX", "CON", "INT", "WIS"] {
        d.stats.insert(stat.into(), 18);
    }
    // A pool accounting probe, not a claim of legal feat-slot allocation.
    d.abilities = [
        "Cobalt Rage",
        "Azure Toughness",
        "Cobalt Power",
        "Midnight Augmentation",
        "Midnight Metamagic",
        "Cobalt Expertise",
        "Sapphire Smite",
        "Cobalt Charge",
        "Incarnum Spellshaping",
    ]
    .into_iter()
    .map(|n| ("FEAT".into(), n.into()))
    .collect();
    assert_eq!(
        e.incarnum_snapshot(&d, &Default::default()).pool,
        9,
        "Wave 10 and 11 permanent grants share one pool"
    );
    d.stats.insert("CON".into(), 12);
    let invalid = e.incarnum_snapshot(&d, &Default::default());
    assert_eq!(invalid.pool, 0);
    assert!(invalid.errors.iter().any(|s| s.contains("CON 13")));
}

#[test]
#[cfg_attr(
    not(pcgen_testdata),
    ignore = "requires ../raw/pcgen-master PCGen data"
)]
fn wave12_build_values_and_historical_entries() {
    use pcgen_core::build::DecisionStatus;
    use pcgen_engine::minmax_cases::MinMaxBuildCase;
    let e = engine();
    {
        let case = MinMaxBuildCase::load("green-star-silver-pyromancer").unwrap();
        assert_eq!(case.levels.len(), 20);
        assert!(case.entry_rulings.is_empty() && case.pending_entry_evidence.is_empty());
        let d = case.character(20);
        let report = e.audit_minmax_case(&case.id).unwrap();
        assert!(
            report.acquisition.errors().is_empty(),
            "green-star-silver-pyromancer: {:?}",
            report.acquisition.errors()
        );
        assert!(!report
            .acquisition
            .decisions
            .iter()
            .any(|d| d.status == DecisionStatus::NeedsRuling));
        let snap = e.evaluate(&d);
        assert!(
            snap.diagnostics.is_empty(),
            "green-star-silver-pyromancer: {:?}",
            snap.diagnostics
        );
        assert_eq!(snap.base_attack_bonus, 11, "green-star-silver-pyromancer");
        assert_eq!(
            snap.variables.get("GreenStarAdeptSavvyCasterLevelBonus"),
            Some(&5),
            "green-star-silver-pyromancer: GreenStarAdeptSavvyCasterLevelBonus"
        );
        assert_eq!(
            snap.variables
                .get("GreenStarAdeptDamageReductionAdamantine"),
            Some(&10),
            "green-star-silver-pyromancer: GreenStarAdeptDamageReductionAdamantine"
        );
        assert_eq!(
            snap.variables.get("GreenStarAdeptNaturalArmorBonus"),
            Some(&8),
            "green-star-silver-pyromancer: GreenStarAdeptNaturalArmorBonus"
        );
        assert_eq!(
            snap.variables.get("GreenStarAdeptStrBonus"),
            Some(&8),
            "green-star-silver-pyromancer: GreenStarAdeptStrBonus"
        );
        assert_eq!(
            snap.variables
                .get("GreenStarAdeptEmeraldPerfectionConstruct"),
            Some(&1),
            "green-star-silver-pyromancer: GreenStarAdeptEmeraldPerfectionConstruct"
        );
        assert_eq!(
            snap.variables
                .get("SilverPyromancerSacredFlameCasterLevelBonus"),
            Some(&1),
            "green-star-silver-pyromancer: SilverPyromancerSacredFlameCasterLevelBonus"
        );
        assert_eq!(
            snap.variables.get("SilverPyromancerTurnUndeadStackLevel"),
            Some(&5),
            "green-star-silver-pyromancer: SilverPyromancerTurnUndeadStackLevel"
        );
        assert_eq!(
            snap.variables.get("SilverPyromancerSmiteEvilUses"),
            Some(&1),
            "green-star-silver-pyromancer: SilverPyromancerSmiteEvilUses"
        );
        assert_eq!(
            snap.variables.get("SilverPyromancerHolyFireSacredRatio"),
            Some(&100),
            "green-star-silver-pyromancer: SilverPyromancerHolyFireSacredRatio"
        );
        let mut errors = Vec::new();
        let tracks = pcgen_engine::magic::casting_levels(&e.pack, &d, &mut errors);
        assert!(errors.is_empty(), "{errors:?}");
        assert_eq!(tracks["Wizard"], 14);
        assert_eq!(snap.caster_levels["Wizard"], 18);
        assert!(snap.spell_slots["Wizard|7"] > 0);
    }
    {
        let case = MinMaxBuildCase::load("stormcaster-wavekeeper-tempest").unwrap();
        assert_eq!(case.levels.len(), 20);
        assert!(case.entry_rulings.is_empty() && case.pending_entry_evidence.is_empty());
        let d = case.character(20);
        let report = e.audit_minmax_case(&case.id).unwrap();
        assert!(
            report.acquisition.errors().is_empty(),
            "stormcaster-wavekeeper-tempest: {:?}",
            report.acquisition.errors()
        );
        assert!(!report
            .acquisition
            .decisions
            .iter()
            .any(|d| d.status == DecisionStatus::NeedsRuling));
        let snap = e.evaluate(&d);
        assert!(
            snap.diagnostics.is_empty(),
            "stormcaster-wavekeeper-tempest: {:?}",
            snap.diagnostics
        );
        assert_eq!(snap.base_attack_bonus, 13, "stormcaster-wavekeeper-tempest");
        assert_eq!(
            snap.variables.get("StormcasterThunderclapStunActive"),
            Some(&1),
            "stormcaster-wavekeeper-tempest: StormcasterThunderclapStunActive"
        );
        assert_eq!(
            snap.variables.get("StormcasterStormSpellCasterLevelBonus"),
            Some(&2),
            "stormcaster-wavekeeper-tempest: StormcasterStormSpellCasterLevelBonus"
        );
        assert_eq!(
            snap.variables.get("StormcasterElectricityResistance"),
            Some(&30),
            "stormcaster-wavekeeper-tempest: StormcasterElectricityResistance"
        );
        assert_eq!(
            snap.variables.get("StormcasterLordOfTheStormImmunity"),
            Some(&1),
            "stormcaster-wavekeeper-tempest: StormcasterLordOfTheStormImmunity"
        );
        assert_eq!(
            snap.variables.get("WavekeeperChosenWatersBonus"),
            Some(&4),
            "stormcaster-wavekeeper-tempest: WavekeeperChosenWatersBonus"
        );
        assert_eq!(
            snap.variables.get("WavekeeperSwimSpeedFeet"),
            Some(&30),
            "stormcaster-wavekeeper-tempest: WavekeeperSwimSpeedFeet"
        );
        assert_eq!(
            snap.variables.get("StormMagicWeatherCasterLevelBonus"),
            Some(&1),
            "stormcaster-wavekeeper-tempest: StormMagicWeatherCasterLevelBonus"
        );
        let mut errors = Vec::new();
        let tracks = pcgen_engine::magic::casting_levels(&e.pack, &d, &mut errors);
        assert!(errors.is_empty(), "{errors:?}");
        assert_eq!(tracks["Druid"], 19);
        assert_eq!(snap.caster_levels["Druid"], 20);
        assert!(snap.spell_slots["Druid|9"] > 0);
    }
    {
        let case = MinMaxBuildCase::load("dread-pirate-legendary-captain").unwrap();
        assert_eq!(case.levels.len(), 20);
        assert!(case.entry_rulings.is_empty() && case.pending_entry_evidence.is_empty());
        let d = case.character(20);
        let report = e.audit_minmax_case(&case.id).unwrap();
        assert!(
            report.acquisition.errors().is_empty(),
            "dread-pirate-legendary-captain: {:?}",
            report.acquisition.errors()
        );
        assert!(!report
            .acquisition
            .decisions
            .iter()
            .any(|d| d.status == DecisionStatus::NeedsRuling));
        let snap = e.evaluate(&d);
        assert!(
            snap.diagnostics.is_empty(),
            "dread-pirate-legendary-captain: {:?}",
            snap.diagnostics
        );
        assert_eq!(snap.base_attack_bonus, 17, "dread-pirate-legendary-captain");
        assert_eq!(
            snap.variables.get("DreadPirateSeamanshipBonus"),
            Some(&6),
            "dread-pirate-legendary-captain: DreadPirateSeamanshipBonus"
        );
        assert_eq!(
            snap.variables.get("DreadPirateFearsomeReputationBonus"),
            Some(&6),
            "dread-pirate-legendary-captain: DreadPirateFearsomeReputationBonus"
        );
        assert_eq!(
            snap.variables.get("DreadPirateAcrobaticChargeActive"),
            Some(&1),
            "dread-pirate-legendary-captain: DreadPirateAcrobaticChargeActive"
        );
        assert_eq!(
            snap.variables.get("DreadPirateScourgeOfTheSeasActive"),
            Some(&1),
            "dread-pirate-legendary-captain: DreadPirateScourgeOfTheSeasActive"
        );
        assert_eq!(
            snap.variables.get("DreadPiratePirateKingLeadershipActive"),
            Some(&1),
            "dread-pirate-legendary-captain: DreadPiratePirateKingLeadershipActive"
        );
        assert_eq!(
            snap.variables.get("LegendaryCaptainLeadershipScoreBonus"),
            Some(&3),
            "dread-pirate-legendary-captain: LegendaryCaptainLeadershipScoreBonus"
        );
        assert_eq!(
            snap.variables.get("LegendaryCaptainSteadyStanceBonus"),
            Some(&2),
            "dread-pirate-legendary-captain: LegendaryCaptainSteadyStanceBonus"
        );
        assert_eq!(
            snap.variables.get("LegendaryCaptainLuckyRerollDailyUses"),
            Some(&1),
            "dread-pirate-legendary-captain: LegendaryCaptainLuckyRerollDailyUses"
        );
        assert_eq!(
            snap.variables
                .get("LegendaryCaptainAlbatrossCharmSaveBonus"),
            Some(&1),
            "dread-pirate-legendary-captain: LegendaryCaptainAlbatrossCharmSaveBonus"
        );
        assert_eq!(
            snap.variables.get("UnderfootCombatSoftCoverACBonus"),
            Some(&4),
            "dread-pirate-legendary-captain: UnderfootCombatSoftCoverACBonus"
        );
        assert_eq!(
            snap.variables.get("ConfoundTheBigFolkKneeStrikerActive"),
            Some(&1),
            "dread-pirate-legendary-captain: ConfoundTheBigFolkKneeStrikerActive"
        );
    }
    {
        let case = MinMaxBuildCase::load("bloodhound-dark-hunter").unwrap();
        assert_eq!(case.levels.len(), 20);
        assert!(case.entry_rulings.is_empty() && case.pending_entry_evidence.is_empty());
        let d = case.character(20);
        let report = e.audit_minmax_case(&case.id).unwrap();
        assert!(
            report.acquisition.errors().is_empty(),
            "bloodhound-dark-hunter: {:?}",
            report.acquisition.errors()
        );
        assert!(!report
            .acquisition
            .decisions
            .iter()
            .any(|d| d.status == DecisionStatus::NeedsRuling));
        let snap = e.evaluate(&d);
        assert!(
            snap.diagnostics.is_empty(),
            "bloodhound-dark-hunter: {:?}",
            snap.diagnostics
        );
        assert_eq!(snap.base_attack_bonus, 20, "bloodhound-dark-hunter");
        assert_eq!(
            snap.variables.get("BloodhoundMaxMarksCount"),
            Some(&3),
            "bloodhound-dark-hunter: BloodhoundMaxMarksCount"
        );
        assert_eq!(
            snap.variables.get("BloodhoundMarkBonus"),
            Some(&5),
            "bloodhound-dark-hunter: BloodhoundMarkBonus"
        );
        assert_eq!(
            snap.variables.get("BloodhoundSwiftTrackerActive"),
            Some(&1),
            "bloodhound-dark-hunter: BloodhoundSwiftTrackerActive"
        );
        assert_eq!(
            snap.variables
                .get("BloodhoundBringEmBackAliveNonlethalNoPenalty"),
            Some(&1),
            "bloodhound-dark-hunter: BloodhoundBringEmBackAliveNonlethalNoPenalty"
        );
        assert_eq!(
            snap.variables.get("BloodhoundCripplingStrikeActive"),
            Some(&1),
            "bloodhound-dark-hunter: BloodhoundCripplingStrikeActive"
        );
        assert_eq!(
            snap.variables.get("DarkHunterStonecraftBonus"),
            Some(&2),
            "bloodhound-dark-hunter: DarkHunterStonecraftBonus"
        );
        assert_eq!(
            snap.variables.get("DarkHunterSneakAttackDice"),
            Some(&2),
            "bloodhound-dark-hunter: DarkHunterSneakAttackDice"
        );
        assert_eq!(
            snap.variables.get("DarkHunterDarkvisionRangeBonusFeet"),
            Some(&30),
            "bloodhound-dark-hunter: DarkHunterDarkvisionRangeBonusFeet"
        );
        assert_eq!(
            snap.variables.get("DarkHunterDeathAttackActive"),
            Some(&1),
            "bloodhound-dark-hunter: DarkHunterDeathAttackActive"
        );
        assert_eq!(
            snap.variables.get("StonePowerMaxTempHP"),
            Some(&10),
            "bloodhound-dark-hunter: StonePowerMaxTempHP"
        );
    }
    {
        let case = MinMaxBuildCase::load("brimstone-fiendbinder-truenamer").unwrap();
        assert_eq!(case.levels.len(), 20);
        assert!(case.entry_rulings.is_empty() && case.pending_entry_evidence.is_empty());
        let d = case.character(20);
        let report = e.audit_minmax_case(&case.id).unwrap();
        assert!(
            report.acquisition.errors().is_empty(),
            "brimstone-fiendbinder-truenamer: {:?}",
            report.acquisition.errors()
        );
        assert!(!report
            .acquisition
            .decisions
            .iter()
            .any(|d| d.status == DecisionStatus::NeedsRuling));
        let snap = e.evaluate(&d);
        assert!(
            snap.diagnostics.is_empty(),
            "brimstone-fiendbinder-truenamer: {:?}",
            snap.diagnostics
        );
        assert_eq!(
            snap.base_attack_bonus, 12,
            "brimstone-fiendbinder-truenamer"
        );
        assert_eq!(
            snap.variables.get("TruenamerEvolvingMindKnown"),
            Some(&17),
            "brimstone-fiendbinder-truenamer: TruenamerEvolvingMindKnown"
        );
        assert_eq!(
            snap.variables
                .get("BrimstoneSpeakerDelightOfBrimstoneFireDice"),
            Some(&4),
            "brimstone-fiendbinder-truenamer: BrimstoneSpeakerDelightOfBrimstoneFireDice"
        );
        assert_eq!(
            snap.variables.get("BrimstoneSpeakerTongueOfFireUses"),
            Some(&3),
            "brimstone-fiendbinder-truenamer: BrimstoneSpeakerTongueOfFireUses"
        );
        assert_eq!(
            snap.variables
                .get("BrimstoneSpeakerHeavenlyFireFlightActive"),
            Some(&1),
            "brimstone-fiendbinder-truenamer: BrimstoneSpeakerHeavenlyFireFlightActive"
        );
        assert_eq!(
            snap.variables.get("BrimstoneSpeakerSummonCriosphinxActive"),
            Some(&1),
            "brimstone-fiendbinder-truenamer: BrimstoneSpeakerSummonCriosphinxActive"
        );
        assert_eq!(
            snap.variables.get("FiendbinderBindFiendMaxCR"),
            Some(&9),
            "brimstone-fiendbinder-truenamer: FiendbinderBindFiendMaxCR"
        );
        assert_eq!(
            snap.variables.get("FiendbinderGiftOfTheFiendCount"),
            Some(&2),
            "brimstone-fiendbinder-truenamer: FiendbinderGiftOfTheFiendCount"
        );
        assert_eq!(
            snap.variables.get("FiendbinderCallForthFiendActive"),
            Some(&1),
            "brimstone-fiendbinder-truenamer: FiendbinderCallForthFiendActive"
        );
        assert_eq!(
            snap.variables.get("FiendbinderSummonTormentedSoulUses"),
            Some(&1),
            "brimstone-fiendbinder-truenamer: FiendbinderSummonTormentedSoulUses"
        );
        assert_eq!(
            snap.variables.get("UtteranceFocusDCBonus"),
            Some(&1),
            "brimstone-fiendbinder-truenamer: UtteranceFocusDCBonus"
        );
        assert_eq!(
            snap.variables.get("EmpowerUtteranceActive"),
            Some(&1),
            "brimstone-fiendbinder-truenamer: EmpowerUtteranceActive"
        );
        assert_eq!(
            snap.variables.get("ExtendUtteranceActive"),
            Some(&1),
            "brimstone-fiendbinder-truenamer: ExtendUtteranceActive"
        );
        assert_eq!(
            snap.variables.get("QuickenUtteranceActive"),
            Some(&1),
            "brimstone-fiendbinder-truenamer: QuickenUtteranceActive"
        );
    }
    {
        let case = MinMaxBuildCase::load("fiendbinder-brimstone-overlord").unwrap();
        assert_eq!(case.levels.len(), 20);
        assert!(case.entry_rulings.is_empty() && case.pending_entry_evidence.is_empty());
        let d = case.character(20);
        let report = e.audit_minmax_case(&case.id).unwrap();
        assert!(
            report.acquisition.errors().is_empty(),
            "fiendbinder-brimstone-overlord: {:?}",
            report.acquisition.errors()
        );
        assert!(!report
            .acquisition
            .decisions
            .iter()
            .any(|d| d.status == DecisionStatus::NeedsRuling));
        let snap = e.evaluate(&d);
        assert!(
            snap.diagnostics.is_empty(),
            "fiendbinder-brimstone-overlord: {:?}",
            snap.diagnostics
        );
        assert_eq!(snap.base_attack_bonus, 11, "fiendbinder-brimstone-overlord");
        assert_eq!(
            snap.variables.get("TruenamerEvolvingMindKnown"),
            Some(&17),
            "fiendbinder-brimstone-overlord: TruenamerEvolvingMindKnown"
        );
        assert_eq!(
            snap.variables.get("FiendbinderBindFiendMaxCR"),
            Some(&14),
            "fiendbinder-brimstone-overlord: FiendbinderBindFiendMaxCR"
        );
        assert_eq!(
            snap.variables.get("FiendbinderGiftOfTheFiendCount"),
            Some(&3),
            "fiendbinder-brimstone-overlord: FiendbinderGiftOfTheFiendCount"
        );
        assert_eq!(
            snap.variables.get("FiendbinderCallForthFiendActive"),
            Some(&1),
            "fiendbinder-brimstone-overlord: FiendbinderCallForthFiendActive"
        );
        assert_eq!(
            snap.variables.get("FiendbinderSummonTormentedSoulUses"),
            Some(&2),
            "fiendbinder-brimstone-overlord: FiendbinderSummonTormentedSoulUses"
        );
        assert_eq!(
            snap.variables.get("FiendbinderDoubleFiendBindActive"),
            Some(&1),
            "fiendbinder-brimstone-overlord: FiendbinderDoubleFiendBindActive"
        );
        assert_eq!(
            snap.variables
                .get("BrimstoneSpeakerDelightOfBrimstoneFireDice"),
            Some(&2),
            "fiendbinder-brimstone-overlord: BrimstoneSpeakerDelightOfBrimstoneFireDice"
        );
        assert_eq!(
            snap.variables.get("BrimstoneSpeakerTongueOfFireUses"),
            Some(&2),
            "fiendbinder-brimstone-overlord: BrimstoneSpeakerTongueOfFireUses"
        );
    }
    for (id, before, class) in [
        ("green-star-silver-pyromancer", 5, "Silver Pyromancer"),
        ("green-star-silver-pyromancer", 10, "Green Star Adept"),
        ("stormcaster-wavekeeper-tempest", 5, "Stormcaster"),
        ("stormcaster-wavekeeper-tempest", 15, "Wavekeeper"),
        ("dread-pirate-legendary-captain", 5, "Dread Pirate"),
        ("dread-pirate-legendary-captain", 15, "Legendary Captain"),
        ("bloodhound-dark-hunter", 5, "Bloodhound"),
        ("bloodhound-dark-hunter", 15, "Dark Hunter"),
        ("brimstone-fiendbinder-truenamer", 5, "Brimstone Speaker"),
        ("brimstone-fiendbinder-truenamer", 15, "Fiendbinder"),
        ("fiendbinder-brimstone-overlord", 5, "Fiendbinder"),
        ("fiendbinder-brimstone-overlord", 15, "Brimstone Speaker"),
    ] {
        let d = MinMaxBuildCase::load(id).unwrap().character(before);
        let prior = d
            .build_at(before, d.build_history.as_ref().unwrap().events.len())
            .unwrap();
        let report = e
            .class_entry(&prior, class, None)
            .unwrap_or_else(|err| panic!("{id} -> {class}: {err}"));
        assert!(
            report.qualified && report.requirements_met && !report.conditional,
            "{id} -> {class}: {report:?}"
        );
        assert!(!report.checks.is_empty());
        assert!(
            report.checks.iter().all(|c| c.satisfied == Some(true)),
            "{id} -> {class}: {report:?}"
        );
    }
}

#[test]
#[cfg_attr(
    not(pcgen_testdata),
    ignore = "requires ../raw/pcgen-master PCGen data"
)]
fn wave12_feature_thresholds_and_advancement_schedules() {
    let e = engine();
    for (class, variable, milestones) in [
        (
            "Green Star Adept",
            "GreenStarAdeptSavvyCasterLevelBonus",
            vec![(1, 1), (2, 1), (3, 2), (5, 3), (7, 4), (9, 5), (10, 5)],
        ),
        (
            "Green Star Adept",
            "GreenStarAdeptDamageReductionAdamantine",
            vec![(1, 1), (10, 10)],
        ),
        (
            "Green Star Adept",
            "GreenStarAdeptNaturalArmorBonus",
            vec![(1, 2), (3, 2), (4, 4), (6, 4), (7, 6), (9, 6), (10, 8)],
        ),
        (
            "Green Star Adept",
            "GreenStarAdeptStrBonus",
            vec![(1, 2), (3, 2), (4, 4), (6, 4), (7, 6), (9, 6), (10, 8)],
        ),
        (
            "Green Star Adept",
            "GreenStarAdeptEmeraldPerfectionConstruct",
            vec![(9, 0), (10, 1)],
        ),
        (
            "Silver Pyromancer",
            "SilverPyromancerSacredFlameCasterLevelBonus",
            vec![(1, 1), (5, 1)],
        ),
        (
            "Silver Pyromancer",
            "SilverPyromancerTurnUndeadStackLevel",
            vec![(1, 0), (2, 2), (5, 5)],
        ),
        (
            "Silver Pyromancer",
            "SilverPyromancerSmiteEvilUses",
            vec![(2, 0), (3, 1)],
        ),
        (
            "Silver Pyromancer",
            "SilverPyromancerHolyFireSacredRatio",
            vec![(3, 0), (4, 50), (5, 100)],
        ),
        (
            "Stormcaster",
            "StormcasterThunderclapStunActive",
            vec![(1, 1), (10, 1)],
        ),
        (
            "Stormcaster",
            "StormcasterStormSpellCasterLevelBonus",
            vec![(1, 0), (2, 1), (7, 1), (8, 2)],
        ),
        (
            "Stormcaster",
            "StormcasterElectricityResistance",
            vec![(3, 0), (4, 10), (8, 10), (9, 30)],
        ),
        (
            "Stormcaster",
            "StormcasterLordOfTheStormImmunity",
            vec![(9, 0), (10, 1)],
        ),
        (
            "Wavekeeper",
            "WavekeeperChosenWatersBonus",
            vec![(1, 2), (4, 2), (5, 4), (8, 4), (9, 6)],
        ),
        (
            "Wavekeeper",
            "WavekeeperSwimSpeedFeet",
            vec![(1, 0), (2, 30)],
        ),
        (
            "Wavekeeper",
            "WavekeeperMasterOfTheShoalsSpeedBonus",
            vec![(5, 0), (6, 10)],
        ),
        (
            "Wavekeeper",
            "WavekeeperSeaChangeElementalActive",
            vec![(9, 0), (10, 1)],
        ),
        (
            "Dread Pirate",
            "DreadPirateSeamanshipBonus",
            vec![(1, 0), (2, 2), (5, 2), (6, 4), (9, 4), (10, 6)],
        ),
        (
            "Dread Pirate",
            "DreadPirateFearsomeReputationBonus",
            vec![(1, 0), (2, 2), (4, 2), (5, 4), (7, 4), (8, 6)],
        ),
        (
            "Dread Pirate",
            "DreadPirateAcrobaticChargeActive",
            vec![(3, 0), (4, 1)],
        ),
        (
            "Dread Pirate",
            "DreadPirateScourgeOfTheSeasActive",
            vec![(8, 0), (9, 1)],
        ),
        (
            "Dread Pirate",
            "DreadPiratePirateKingLeadershipActive",
            vec![(9, 0), (10, 1)],
        ),
        (
            "Legendary Captain",
            "LegendaryCaptainLeadershipScoreBonus",
            vec![(1, 1), (2, 1), (3, 2), (5, 3), (7, 4), (9, 5)],
        ),
        (
            "Legendary Captain",
            "LegendaryCaptainSteadyStanceBonus",
            vec![(1, 0), (2, 2), (5, 2), (6, 4)],
        ),
        (
            "Legendary Captain",
            "LegendaryCaptainLuckyRerollDailyUses",
            vec![(1, 0), (2, 1), (5, 1), (6, 2), (9, 2), (10, 3)],
        ),
        (
            "Legendary Captain",
            "LegendaryCaptainAlbatrossCharmSaveBonus",
            vec![(3, 0), (4, 1)],
        ),
        (
            "Legendary Captain",
            "LegendaryCaptainWindAtYourBackSpeedBonus",
            vec![(7, 0), (8, 10)],
        ),
        (
            "Bloodhound",
            "BloodhoundMaxMarksCount",
            vec![(1, 1), (3, 1), (4, 2), (7, 2), (8, 3)],
        ),
        (
            "Bloodhound",
            "BloodhoundMarkBonus",
            vec![(1, 1), (2, 1), (3, 2), (5, 3), (7, 4), (9, 5)],
        ),
        (
            "Bloodhound",
            "BloodhoundSwiftTrackerActive",
            vec![(1, 0), (2, 1)],
        ),
        (
            "Bloodhound",
            "BloodhoundBringEmBackAliveNonlethalNoPenalty",
            vec![(2, 0), (3, 1)],
        ),
        (
            "Bloodhound",
            "BloodhoundCripplingStrikeActive",
            vec![(9, 0), (10, 1)],
        ),
        (
            "Dark Hunter",
            "DarkHunterStonecraftBonus",
            vec![(1, 2), (5, 2)],
        ),
        (
            "Dark Hunter",
            "DarkHunterSneakAttackDice",
            vec![(1, 0), (2, 1), (4, 1), (5, 2)],
        ),
        (
            "Dark Hunter",
            "DarkHunterDarkvisionRangeBonusFeet",
            vec![(2, 0), (3, 30)],
        ),
        (
            "Dark Hunter",
            "DarkHunterDeathAttackActive",
            vec![(4, 0), (5, 1)],
        ),
        (
            "Brimstone Speaker",
            "BrimstoneSpeakerDelightOfBrimstoneFireDice",
            vec![(1, 1), (3, 1), (4, 2), (6, 2), (7, 3), (9, 3), (10, 4)],
        ),
        (
            "Brimstone Speaker",
            "BrimstoneSpeakerTongueOfFireUses",
            vec![(1, 0), (2, 1), (4, 1), (5, 2), (7, 2), (8, 3)],
        ),
        (
            "Brimstone Speaker",
            "BrimstoneSpeakerHeavenlyFireFlightActive",
            vec![(5, 0), (6, 1)],
        ),
        (
            "Brimstone Speaker",
            "BrimstoneSpeakerSummonCriosphinxActive",
            vec![(9, 0), (10, 1)],
        ),
        (
            "Fiendbinder",
            "FiendbinderBindFiendMaxCR",
            vec![(1, 5), (10, 14)],
        ),
        (
            "Fiendbinder",
            "FiendbinderGiftOfTheFiendCount",
            vec![(1, 0), (2, 1), (4, 1), (5, 2), (7, 2), (8, 3)],
        ),
        (
            "Fiendbinder",
            "FiendbinderCallForthFiendActive",
            vec![(3, 0), (4, 1)],
        ),
        (
            "Fiendbinder",
            "FiendbinderSummonTormentedSoulUses",
            vec![(2, 0), (3, 1), (8, 1), (9, 2)],
        ),
        (
            "Fiendbinder",
            "FiendbinderDoubleFiendBindActive",
            vec![(9, 0), (10, 1)],
        ),
    ] {
        for (level, expected) in milestones {
            assert_eq!(
                e.evaluate(&character(class, level)).variables.get(variable),
                Some(&expected),
                "{class} L{level}: {variable}"
            );
        }
    }
    for (class, levels, scope) in [
        ("Green Star Adept", vec![2, 4, 6, 8, 10], "Arcane"),
        ("Silver Pyromancer", (2..=5).collect(), "Arcane"),
        (
            "Stormcaster",
            vec![1, 2, 3, 4, 6, 7, 8, 9, 10],
            "SPELLCASTER",
        ),
        ("Wavekeeper", (1..=10).collect(), "Divine"),
    ] {
        let advances = &e.pack.classes[class].level_spellcaster_advance;
        assert_eq!(
            advances.keys().copied().collect::<Vec<_>>(),
            levels,
            "{class}"
        );
        assert!(
            advances
                .values()
                .all(|ss| ss.len() == 1 && ss[0].eq_ignore_ascii_case(scope)),
            "{class}"
        );
    }
    for class in [
        "Dread Pirate",
        "Legendary Captain",
        "Bloodhound",
        "Dark Hunter",
        "Brimstone Speaker",
        "Fiendbinder",
    ] {
        assert!(
            e.pack.classes[class].level_spellcaster_advance.is_empty(),
            "{class}"
        );
    }
}

#[test]
#[cfg_attr(
    not(pcgen_testdata),
    ignore = "requires ../raw/pcgen-master PCGen data"
)]
fn wave12_additive_utterances_sources_and_feat_boundaries() {
    use pcgen_engine::minmax_cases::MinMaxBuildCase;
    let e = engine();
    let module: serde_json::Value =
        serde_json::from_str(include_str!("../../../data/rules/minmax-builds.rules.json")).unwrap();
    let wave: Vec<_> = module["rules"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|r| r["source"].as_str().is_some_and(|s| s.ends_with("_w12")))
        .collect();
    assert_eq!(wave.len(), 22);
    assert_eq!(
        wave.iter()
            .filter(|r| r["mechanics"]["kind"] == "class")
            .count(),
        10
    );
    for source in [
        "car_w12", "fn_w12", "sw_w12", "cad_w12", "cw_w12", "tom_w12", "boed_w12", "tob_w12",
        "moi_w12", "ua_w12", "rotw_w12",
    ] {
        assert!(!module["sources"][source]["locator"]
            .as_str()
            .unwrap()
            .is_empty());
    }
    let directory = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../data/rules");
    for rule in wave {
        let name = rule["name"].as_str().unwrap();
        assert_eq!(rule["replaces_base"], false, "{name}");
        let mut count = 0;
        for entry in std::fs::read_dir(&directory).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_some_and(|s| s == "json") {
                let doc: serde_json::Value =
                    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
                count += doc["rules"]
                    .as_array()
                    .map(|rs| {
                        rs.iter()
                            .filter(|r| {
                                r["name"] == name
                                    && r["mechanics"]["kind"] == rule["mechanics"]["kind"]
                            })
                            .count()
                    })
                    .unwrap_or(0);
                if rule["mechanics"]["kind"] == "class" {
                    count += usize::from(doc["class_profiles"].get(name).is_some());
                }
            }
        }
        assert_eq!(count, 1, "{name} unique registration");
        for entry in std::fs::read_dir(
            directory.join("../../../raw/pcgen-master/data/35e/wizards_of_the_coast/rsrd/basics"),
        )
        .unwrap()
        {
            let path = entry.unwrap().path();
            if path.extension().is_some_and(|s| s == "lst") {
                for line in std::fs::read_to_string(path)
                    .unwrap()
                    .lines()
                    .filter(|l| !l.starts_with('#'))
                {
                    assert!(
                        !line
                            .split('\t')
                            .next()
                            .unwrap_or("")
                            .trim_start_matches("CLASS:")
                            .eq_ignore_ascii_case(name),
                        "{name} SRD collision"
                    );
                }
            }
        }
    }
    for class in ["Brimstone Speaker", "Fiendbinder"] {
        let rule = module["rules"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["name"] == class)
            .unwrap();
        let modifier = rule["effects"]
            .as_array()
            .unwrap()
            .iter()
            .find(|e| e["action"]["action"] == "modify_variable")
            .unwrap();
        let action = &modifier["action"];
        assert_eq!(
            action["names"],
            serde_json::json!(["TruenamerEvolvingMindKnown"])
        );
        for key in ["bonus_type", "stack_key", "condition", "source"] {
            assert!(action.get(key).is_some(), "{class}: {key}");
        }
        for (level, added) in [
            (1, 0),
            (2, 1),
            (3, 2),
            (4, 3),
            (5, 4),
            (6, 4),
            (7, 5),
            (8, 6),
            (9, 7),
            (10, 8),
        ] {
            let mut d = character("Truenamer", 5);
            for n in 1..=level {
                d.advancement
                    .push(AdvancementFrame::single(5 + n, class, n, 0, 0));
            }
            let snap = e.evaluate(&d);
            assert!(
                snap.diagnostics.is_empty(),
                "{class} L{level}: {:?}",
                snap.diagnostics
            );
            assert_eq!(
                snap.variables.get("TruenamerEvolvingMindKnown"),
                Some(&(5 + added)),
                "{class} L{level}: adds instead of replaces"
            );
            assert_eq!(snap.variables.get("TruenamerCraftedToolKnown"), Some(&1));
            assert_eq!(snap.variables.get("TruenamerPerfectedMapKnown"), Some(&0));
            assert_eq!(snap.variables.get("TruenamerKnowledgeFocusBonus"), Some(&6));
        }
    }
    let mut d = character("Truenamer", 5);
    d.advancement
        .push(AdvancementFrame::single(6, "Brimstone Speaker", 1, 0, 0));
    d.advancement
        .push(AdvancementFrame::single(7, "Fiendbinder", 1, 0, 0));
    assert_eq!(
        e.evaluate(&d).variables.get("TruenamerEvolvingMindKnown"),
        Some(&5),
        "Floor each class contribution independently"
    );
    for id in [
        "brimstone-fiendbinder-truenamer",
        "fiendbinder-brimstone-overlord",
    ] {
        let case = MinMaxBuildCase::load(id).unwrap();
        let d = case.character(20);
        assert_eq!(
            e.evaluate(&d).variables.get("TruenamerEvolvingMindKnown"),
            Some(&17)
        );
        let mut baseline = d.materialized().unwrap();
        baseline.advancement.retain(|f| f.character_level <= 5);
        assert_eq!(
            e.evaluate(&baseline)
                .variables
                .get("TruenamerEvolvingMindKnown"),
            Some(&5)
        );
    }
    let case = MinMaxBuildCase::load("dread-pirate-legendary-captain").unwrap();
    let mut d = case.character(5).materialized().unwrap();
    assert!(d.abilities.iter().any(|(_, name)| name == "Weapon Finesse"));
    assert!(!case.feats.iter().any(|(_, name)| name == "Weapon Finesse"));
    d.stats.insert("STR".into(), 10);
    d.stats.insert("DEX".into(), 18);
    d.equipment.push("Rapier".into());
    let snapshot = e.evaluate(&d);
    assert!(snapshot.diagnostics.is_empty(),"Actual Fighter bonus feat must not evaluate the obsolete unconditional SHIELDACCHECK formula: {:?}",snapshot.diagnostics);
    let rapier = snapshot
        .equipment
        .iter()
        .find(|item| item.name == "Rapier")
        .unwrap()
        .id
        .clone();
    let queued = e
        .queue_weapon_finesse(
            &d,
            &rapier,
            true,
            2,
            "Wave 12 actual shield check penalty",
            true,
        )
        .unwrap();
    assert_eq!(
        queued.state.tactics.next_weapon_finesse[&rapier].shield_check_penalty,
        2
    );
    let case = MinMaxBuildCase::load("bloodhound-dark-hunter").unwrap();
    let d = case.character(1);
    assert!(pcgen_engine::apply_effects(&e.pack, &d)
        .active_abilities
        .contains("track"));
    assert!(!case.feats.iter().any(|(_, name)| name == "Track"));
    for rule in module["rules"].as_array().unwrap().iter().filter(|r| {
        r["source"].as_str().is_some_and(|s| s.ends_with("_w12"))
            && r["mechanics"]["kind"] == "feat"
    }) {
        let name = rule["name"].as_str().unwrap();
        let mut d = character("Rogue", 20);
        d.stats.insert("STR".into(), 18);
        d.skills.insert("Tumble".into(), 10.0);
        d.abilities = ["Dodge", "Underfoot Combat"]
            .into_iter()
            .filter(|n| *n != name)
            .map(|n| ("FEAT".into(), n.into()))
            .collect();
        let positive = e.feat_acquisition(&d, name, 20, true);
        assert!(
            positive
                .iter()
                .all(|p| p.status == pcgen_core::build::DecisionStatus::Satisfied),
            "{name}: {positive:?}"
        );
        d.abilities.push(("FEAT".into(), name.into()));
        let snap = e.evaluate(&d);
        for effect in rule["effects"].as_array().unwrap() {
            let variable = effect["action"]["name"].as_str().unwrap();
            let expected = effect["action"]["expression"]
                .as_str()
                .unwrap()
                .parse::<i32>()
                .unwrap();
            assert_eq!(
                snap.variables.get(variable),
                Some(&expected),
                "{name}: {variable}"
            );
        }
        d.abilities.retain(|(_, n)| n != name);
        if name == "Stone Power" {
            d.stats.insert("STR".into(), 12);
        } else if ["Underfoot Combat", "Confound the Big Folk"].contains(&name) {
            d.skills.insert("Tumble".into(), 9.0);
        } else {
            continue;
        }
        assert!(
            e.feat_acquisition(&d, name, 20, true)
                .iter()
                .any(|p| p.status == pcgen_core::build::DecisionStatus::Failed),
            "{name}: insufficient stat/ranks"
        );
    }
    for name in ["Purify Spell", "Consecrate Spell"] {
        let rule = module["rules"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["name"] == name)
            .unwrap();
        assert_eq!(rule["mechanics"]["types"], serde_json::json!(["Metamagic"]));
    }
}

#[test]
#[cfg_attr(
    not(pcgen_testdata),
    ignore = "requires ../raw/pcgen-master PCGen data"
)]
fn wave13_build_values_and_historical_entries() {
    use pcgen_core::build::DecisionStatus;
    use pcgen_engine::minmax_cases::MinMaxBuildCase;
    let e = engine();
    {
        let case = MinMaxBuildCase::load("shining-blade-exorcist").unwrap();
        assert_eq!(case.levels.len(), 20);
        assert!(case.entry_rulings.is_empty() && case.pending_entry_evidence.is_empty());
        let d = case.character(20);
        let report = e.audit_minmax_case(&case.id).unwrap();
        assert!(
            report.acquisition.errors().is_empty(),
            "shining-blade-exorcist: {:?}",
            report.acquisition.errors()
        );
        assert!(!report
            .acquisition
            .decisions
            .iter()
            .any(|d| d.status == DecisionStatus::NeedsRuling));
        let snap = e.evaluate(&d);
        assert!(
            snap.diagnostics.is_empty(),
            "shining-blade-exorcist: {:?}",
            snap.diagnostics
        );
        assert_eq!(snap.base_attack_bonus, 17, "shining-blade-exorcist");
        assert_eq!(
            snap.variables.get("ExorcistSilverFlameWeaponOfGoodTier"),
            Some(&2),
            "shining-blade-exorcist: ExorcistSilverFlameWeaponOfGoodTier"
        );
        assert_eq!(
            snap.variables
                .get("ExorcistSilverFlameResistFiendishLureBonus"),
            Some(&4),
            "shining-blade-exorcist: ExorcistSilverFlameResistFiendishLureBonus"
        );
        assert_eq!(
            snap.variables
                .get("ExorcistSilverFlameDetectThoughtsActive"),
            Some(&1),
            "shining-blade-exorcist: ExorcistSilverFlameDetectThoughtsActive"
        );
        assert_eq!(
            snap.variables.get("ShiningBladeShockBladeDailyUses"),
            Some(&5),
            "shining-blade-exorcist: ShiningBladeShockBladeDailyUses"
        );
        assert_eq!(
            snap.variables.get("ShiningBladeHolyBladeActive"),
            Some(&1),
            "shining-blade-exorcist: ShiningBladeHolyBladeActive"
        );
        assert_eq!(
            snap.variables.get("ShiningBladeBrilliantBladeActive"),
            Some(&1),
            "shining-blade-exorcist: ShiningBladeBrilliantBladeActive"
        );
        assert_eq!(
            snap.variables.get("ActionBoostDieStepBonus"),
            Some(&2),
            "shining-blade-exorcist: ActionBoostDieStepBonus"
        );
        assert_eq!(
            snap.variables.get("HeroicSpiritExtraActionPoints"),
            Some(&3),
            "shining-blade-exorcist: HeroicSpiritExtraActionPoints"
        );
        let mut errors = Vec::new();
        let tracks = pcgen_engine::magic::casting_levels(&e.pack, &d, &mut errors);
        assert!(errors.is_empty(), "{errors:?}");
        assert_eq!(tracks["Cleric"], 13);
        assert_eq!(snap.caster_levels["Cleric"], 17);
        assert!(snap.spell_slots["Cleric|7"] > 0);
    }
    {
        let case = MinMaxBuildCase::load("windwalker-darkwood-stalker").unwrap();
        assert_eq!(case.levels.len(), 20);
        assert!(case.entry_rulings.is_empty() && case.pending_entry_evidence.is_empty());
        let d = case.character(20);
        let report = e.audit_minmax_case(&case.id).unwrap();
        assert!(
            report.acquisition.errors().is_empty(),
            "windwalker-darkwood-stalker: {:?}",
            report.acquisition.errors()
        );
        assert!(!report
            .acquisition
            .decisions
            .iter()
            .any(|d| d.status == DecisionStatus::NeedsRuling));
        let snap = e.evaluate(&d);
        assert!(
            snap.diagnostics.is_empty(),
            "windwalker-darkwood-stalker: {:?}",
            snap.diagnostics
        );
        assert_eq!(snap.base_attack_bonus, 19, "windwalker-darkwood-stalker");
        assert_eq!(
            snap.variables.get("WindwalkerAirAndColdResistance"),
            Some(&15),
            "windwalker-darkwood-stalker: WindwalkerAirAndColdResistance"
        );
        assert_eq!(
            snap.variables.get("WindwalkerWindsongBonus"),
            Some(&3),
            "windwalker-darkwood-stalker: WindwalkerWindsongBonus"
        );
        assert_eq!(
            snap.variables.get("WindwalkerFlightSpeedFeet"),
            Some(&100),
            "windwalker-darkwood-stalker: WindwalkerFlightSpeedFeet"
        );
        assert_eq!(
            snap.variables.get("WindwalkerAirMasteryActive"),
            Some(&1),
            "windwalker-darkwood-stalker: WindwalkerAirMasteryActive"
        );
        assert_eq!(
            snap.variables.get("DarkwoodStalkerAncientFoeBonus"),
            Some(&2),
            "windwalker-darkwood-stalker: DarkwoodStalkerAncientFoeBonus"
        );
        assert_eq!(
            snap.variables.get("DarkwoodStalkerUncannyDodgeTier"),
            Some(&1),
            "windwalker-darkwood-stalker: DarkwoodStalkerUncannyDodgeTier"
        );
        assert_eq!(
            snap.variables.get("DarkwoodStalkerSneakAttackDice"),
            Some(&1),
            "windwalker-darkwood-stalker: DarkwoodStalkerSneakAttackDice"
        );
        assert_eq!(
            snap.variables.get("DarkwoodStalkerDarkvisionFeet"),
            Some(&30),
            "windwalker-darkwood-stalker: DarkwoodStalkerDarkvisionFeet"
        );
        assert_eq!(
            snap.variables.get("PhantomSparkSpeedBonusFeet"),
            Some(&10),
            "windwalker-darkwood-stalker: PhantomSparkSpeedBonusFeet"
        );
        let mut errors = Vec::new();
        let tracks = pcgen_engine::magic::casting_levels(&e.pack, &d, &mut errors);
        assert!(errors.is_empty(), "{errors:?}");
        assert_eq!(tracks["Druid"], 13);
        assert_eq!(snap.caster_levels["Druid"], 17);
        assert!(snap.spell_slots["Druid|7"] > 0);
    }
    {
        let case = MinMaxBuildCase::load("alchemist-savant-exorcist").unwrap();
        assert_eq!(case.levels.len(), 20);
        assert!(case.entry_rulings.is_empty() && case.pending_entry_evidence.is_empty());
        let d = case.character(20);
        let report = e.audit_minmax_case(&case.id).unwrap();
        assert!(
            report.acquisition.errors().is_empty(),
            "alchemist-savant-exorcist: {:?}",
            report.acquisition.errors()
        );
        assert!(!report
            .acquisition
            .decisions
            .iter()
            .any(|d| d.status == DecisionStatus::NeedsRuling));
        let snap = e.evaluate(&d);
        assert!(
            snap.diagnostics.is_empty(),
            "alchemist-savant-exorcist: {:?}",
            snap.diagnostics
        );
        assert_eq!(snap.base_attack_bonus, 12, "alchemist-savant-exorcist");
        assert_eq!(
            snap.variables.get("AlchemistSavantEfficientAlchemyFactor"),
            Some(&3),
            "alchemist-savant-exorcist: AlchemistSavantEfficientAlchemyFactor"
        );
        assert_eq!(
            snap.variables
                .get("AlchemistSavantBrewSpellvialMaxSpellLevel"),
            Some(&3),
            "alchemist-savant-exorcist: AlchemistSavantBrewSpellvialMaxSpellLevel"
        );
        assert_eq!(
            snap.variables.get("AlchemistSavantPoisonResistanceBonus"),
            Some(&4),
            "alchemist-savant-exorcist: AlchemistSavantPoisonResistanceBonus"
        );
        assert_eq!(
            snap.variables
                .get("AlchemistSavantUniversalBrewMaxSpellLevel"),
            Some(&4),
            "alchemist-savant-exorcist: AlchemistSavantUniversalBrewMaxSpellLevel"
        );
        assert_eq!(
            snap.variables.get("ExorcistSilverFlameWeaponOfGoodTier"),
            Some(&3),
            "alchemist-savant-exorcist: ExorcistSilverFlameWeaponOfGoodTier"
        );
        assert_eq!(
            snap.variables
                .get("ExorcistSilverFlameResistFiendishLureBonus"),
            Some(&4),
            "alchemist-savant-exorcist: ExorcistSilverFlameResistFiendishLureBonus"
        );
        assert_eq!(
            snap.variables
                .get("ExorcistSilverFlameDetectThoughtsActive"),
            Some(&1),
            "alchemist-savant-exorcist: ExorcistSilverFlameDetectThoughtsActive"
        );
        assert_eq!(
            snap.variables.get("ExorcistSilverFlameWardingFlameSRBonus"),
            Some(&1),
            "alchemist-savant-exorcist: ExorcistSilverFlameWardingFlameSRBonus"
        );
        let mut errors = Vec::new();
        let tracks = pcgen_engine::magic::casting_levels(&e.pack, &d, &mut errors);
        assert!(errors.is_empty(), "{errors:?}");
        assert_eq!(tracks["Cleric"], 19);
        assert_eq!(snap.caster_levels["Cleric"], 20);
        assert!(snap.spell_slots["Cleric|9"] > 0);
    }
    {
        let case = MinMaxBuildCase::load("flayerspawn-ectopic-adept").unwrap();
        assert_eq!(case.levels.len(), 20);
        assert!(case.entry_rulings.is_empty() && case.pending_entry_evidence.is_empty());
        let d = case.character(20);
        let report = e.audit_minmax_case(&case.id).unwrap();
        assert!(
            report.acquisition.errors().is_empty(),
            "flayerspawn-ectopic-adept: {:?}",
            report.acquisition.errors()
        );
        assert!(!report
            .acquisition
            .decisions
            .iter()
            .any(|d| d.status == DecisionStatus::NeedsRuling));
        let snap = e.evaluate(&d);
        assert!(
            snap.diagnostics.is_empty(),
            "flayerspawn-ectopic-adept: {:?}",
            snap.diagnostics
        );
        assert_eq!(snap.base_attack_bonus, 12, "flayerspawn-ectopic-adept");
        assert_eq!(
            snap.variables.get("FlayerspawnPsychicIllithidBonusFeats"),
            Some(&4),
            "flayerspawn-ectopic-adept: FlayerspawnPsychicIllithidBonusFeats"
        );
        assert_eq!(
            snap.variables
                .get("FlayerspawnPsychicIllithidBlastBonusUses"),
            Some(&3),
            "flayerspawn-ectopic-adept: FlayerspawnPsychicIllithidBlastBonusUses"
        );
        assert_eq!(
            snap.variables.get("EctopicAdeptResilientCreationHPBonus"),
            Some(&5),
            "flayerspawn-ectopic-adept: EctopicAdeptResilientCreationHPBonus"
        );
        assert_eq!(
            snap.variables.get("EctopicAdeptBonusEctopicForms"),
            Some(&2),
            "flayerspawn-ectopic-adept: EctopicAdeptBonusEctopicForms"
        );
        assert_eq!(
            snap.variables.get("EctopicAdeptDoubleCreationDailyUses"),
            Some(&2),
            "flayerspawn-ectopic-adept: EctopicAdeptDoubleCreationDailyUses"
        );
        assert_eq!(
            snap.variables
                .get("EctopicAdeptRapidCreationFullRoundActive"),
            Some(&1),
            "flayerspawn-ectopic-adept: EctopicAdeptRapidCreationFullRoundActive"
        );
        assert_eq!(
            snap.variables.get("IllithidHeritageSaveBonus"),
            Some(&1),
            "flayerspawn-ectopic-adept: IllithidHeritageSaveBonus"
        );
        assert_eq!(
            snap.variables.get("IllithidSkinNaturalArmorBonus"),
            Some(&1),
            "flayerspawn-ectopic-adept: IllithidSkinNaturalArmorBonus"
        );
        assert_eq!(
            snap.variables.get("IllithidBlastMindBlastActive"),
            Some(&1),
            "flayerspawn-ectopic-adept: IllithidBlastMindBlastActive"
        );
        assert_eq!(
            snap.variables.get("IllithidGrappleTentacleCount"),
            Some(&1),
            "flayerspawn-ectopic-adept: IllithidGrappleTentacleCount"
        );
        assert_eq!(
            snap.variables.get("EctopicFormAstralConstructActive"),
            Some(&1),
            "flayerspawn-ectopic-adept: EctopicFormAstralConstructActive"
        );
        assert_eq!(snap.manifester_levels["Psion"], 19);
        assert_eq!(
            snap.power_points["Psion"], 242,
            "Actual base progression PP plus INT 20 bonus at ML 19"
        );
        let mut raw = d.materialized().unwrap();
        raw.abilities
            .retain(|(_, name)| !name.starts_with("Practiced Manifester"));
        assert_eq!(
            e.evaluate(&raw).manifester_levels["Psion"],
            15,
            "Effective advancement does not include Practiced Manifester"
        );
    }
    {
        let case = MinMaxBuildCase::load("quori-mindhunter-ectopic").unwrap();
        assert_eq!(case.levels.len(), 20);
        assert!(case.entry_rulings.is_empty() && case.pending_entry_evidence.is_empty());
        let d = case.character(20);
        let report = e.audit_minmax_case(&case.id).unwrap();
        assert!(
            report.acquisition.errors().is_empty(),
            "quori-mindhunter-ectopic: {:?}",
            report.acquisition.errors()
        );
        assert!(!report
            .acquisition
            .decisions
            .iter()
            .any(|d| d.status == DecisionStatus::NeedsRuling));
        let snap = e.evaluate(&d);
        assert!(
            snap.diagnostics.is_empty(),
            "quori-mindhunter-ectopic: {:?}",
            snap.diagnostics
        );
        assert_eq!(snap.base_attack_bonus, 11, "quori-mindhunter-ectopic");
        assert_eq!(
            snap.variables.get("QuoriMindhunterQuoriDreadBonus"),
            Some(&3),
            "quori-mindhunter-ectopic: QuoriMindhunterQuoriDreadBonus"
        );
        assert_eq!(
            snap.variables.get("QuoriMindhunterNightmareTouchDice"),
            Some(&1),
            "quori-mindhunter-ectopic: QuoriMindhunterNightmareTouchDice"
        );
        assert_eq!(
            snap.variables.get("QuoriMindhunterRebukeQuoriActive"),
            Some(&1),
            "quori-mindhunter-ectopic: QuoriMindhunterRebukeQuoriActive"
        );
        assert_eq!(
            snap.variables.get("QuoriMindhunterExorcismOfDreamActive"),
            Some(&1),
            "quori-mindhunter-ectopic: QuoriMindhunterExorcismOfDreamActive"
        );
        assert_eq!(
            snap.variables.get("EctopicAdeptResilientCreationHPBonus"),
            Some(&5),
            "quori-mindhunter-ectopic: EctopicAdeptResilientCreationHPBonus"
        );
        assert_eq!(
            snap.variables.get("EctopicAdeptBonusEctopicForms"),
            Some(&2),
            "quori-mindhunter-ectopic: EctopicAdeptBonusEctopicForms"
        );
        assert_eq!(
            snap.variables.get("EctopicAdeptDoubleCreationDailyUses"),
            Some(&2),
            "quori-mindhunter-ectopic: EctopicAdeptDoubleCreationDailyUses"
        );
        assert_eq!(
            snap.variables
                .get("EctopicAdeptRapidCreationFullRoundActive"),
            Some(&1),
            "quori-mindhunter-ectopic: EctopicAdeptRapidCreationFullRoundActive"
        );
        assert_eq!(
            snap.variables.get("FlayerspawnPsychicIllithidBonusFeats"),
            Some(&2),
            "quori-mindhunter-ectopic: FlayerspawnPsychicIllithidBonusFeats"
        );
        assert_eq!(
            snap.variables
                .get("FlayerspawnPsychicIllithidBlastBonusUses"),
            Some(&1),
            "quori-mindhunter-ectopic: FlayerspawnPsychicIllithidBlastBonusUses"
        );
        assert_eq!(snap.manifester_levels["Psion"], 20);
        assert_eq!(
            snap.power_points["Psion"], 271,
            "Actual base progression PP plus INT 20 bonus at ML 20"
        );
        let mut raw = d.materialized().unwrap();
        raw.abilities
            .retain(|(_, name)| !name.starts_with("Practiced Manifester"));
        assert_eq!(
            e.evaluate(&raw).manifester_levels["Psion"],
            16,
            "Effective advancement does not include Practiced Manifester"
        );
    }
    {
        let case = MinMaxBuildCase::load("mindspy-master-inquisitive").unwrap();
        assert_eq!(case.levels.len(), 20);
        assert!(case.entry_rulings.is_empty() && case.pending_entry_evidence.is_empty());
        let d = case.character(20);
        let report = e.audit_minmax_case(&case.id).unwrap();
        assert!(
            report.acquisition.errors().is_empty(),
            "mindspy-master-inquisitive: {:?}",
            report.acquisition.errors()
        );
        assert!(!report
            .acquisition
            .decisions
            .iter()
            .any(|d| d.status == DecisionStatus::NeedsRuling));
        let snap = e.evaluate(&d);
        assert!(
            snap.diagnostics.is_empty(),
            "mindspy-master-inquisitive: {:?}",
            snap.diagnostics
        );
        assert_eq!(snap.base_attack_bonus, 17, "mindspy-master-inquisitive");
        assert_eq!(
            snap.variables.get("MasterInquisitiveBonusFeats"),
            Some(&2),
            "mindspy-master-inquisitive: MasterInquisitiveBonusFeats"
        );
        assert_eq!(
            snap.variables.get("MasterInquisitiveContactCount"),
            Some(&2),
            "mindspy-master-inquisitive: MasterInquisitiveContactCount"
        );
        assert_eq!(
            snap.variables.get("MasterInquisitiveDiscernLiesActive"),
            Some(&1),
            "mindspy-master-inquisitive: MasterInquisitiveDiscernLiesActive"
        );
        assert_eq!(
            snap.variables.get("MasterInquisitiveTrueSeeingDailyUses"),
            Some(&1),
            "mindspy-master-inquisitive: MasterInquisitiveTrueSeeingDailyUses"
        );
        assert_eq!(
            snap.variables.get("MindspyCombatTelepathyBonus"),
            Some(&5),
            "mindspy-master-inquisitive: MindspyCombatTelepathyBonus"
        );
        assert_eq!(
            snap.variables.get("MindspySphericalDetectThoughtsActive"),
            Some(&1),
            "mindspy-master-inquisitive: MindspySphericalDetectThoughtsActive"
        );
        assert_eq!(
            snap.variables.get("MindspyMultipleTargetsCount"),
            Some(&3),
            "mindspy-master-inquisitive: MindspyMultipleTargetsCount"
        );
        assert_eq!(
            snap.variables.get("MindspyInstantMindscanFreeAction"),
            Some(&1),
            "mindspy-master-inquisitive: MindspyInstantMindscanFreeAction"
        );
        assert_eq!(
            snap.variables.get("DarkwoodStalkerAncientFoeBonus"),
            Some(&2),
            "mindspy-master-inquisitive: DarkwoodStalkerAncientFoeBonus"
        );
        assert_eq!(
            snap.variables.get("DarkwoodStalkerUncannyDodgeTier"),
            Some(&1),
            "mindspy-master-inquisitive: DarkwoodStalkerUncannyDodgeTier"
        );
        assert_eq!(
            snap.variables.get("DarkwoodStalkerSneakAttackDice"),
            Some(&1),
            "mindspy-master-inquisitive: DarkwoodStalkerSneakAttackDice"
        );
        assert_eq!(
            snap.variables.get("InvestigateSearchClueActive"),
            Some(&1),
            "mindspy-master-inquisitive: InvestigateSearchClueActive"
        );
        assert_eq!(
            snap.variables.get("ResearchKnowledgeCheckActive"),
            Some(&1),
            "mindspy-master-inquisitive: ResearchKnowledgeCheckActive"
        );
        assert_eq!(
            snap.variables.get("UrbanTrackingGatherInfoActive"),
            Some(&1),
            "mindspy-master-inquisitive: UrbanTrackingGatherInfoActive"
        );
    }
    for (id, before, class) in [
        ("shining-blade-exorcist", 5, "Exorcist of the Silver Flame"),
        ("shining-blade-exorcist", 10, "Shining Blade of Heironeous"),
        ("windwalker-darkwood-stalker", 6, "Windwalker"),
        ("windwalker-darkwood-stalker", 16, "Darkwood Stalker"),
        ("alchemist-savant-exorcist", 5, "Alchemist Savant"),
        (
            "alchemist-savant-exorcist",
            10,
            "Exorcist of the Silver Flame",
        ),
        ("flayerspawn-ectopic-adept", 5, "Flayerspawn Psychic"),
        ("flayerspawn-ectopic-adept", 15, "Ectopic Adept"),
        ("quori-mindhunter-ectopic", 5, "Quori Mindhunter"),
        ("quori-mindhunter-ectopic", 10, "Ectopic Adept"),
        ("quori-mindhunter-ectopic", 15, "Flayerspawn Psychic"),
        ("mindspy-master-inquisitive", 6, "Master Inquisitive"),
        ("mindspy-master-inquisitive", 11, "Mindspy"),
        ("mindspy-master-inquisitive", 16, "Darkwood Stalker"),
    ] {
        let d = MinMaxBuildCase::load(id).unwrap().character(before);
        let prior = d
            .build_at(before, d.build_history.as_ref().unwrap().events.len())
            .unwrap();
        let report = e
            .class_entry(&prior, class, None)
            .unwrap_or_else(|err| panic!("{id} -> {class}: {err}"));
        assert!(
            report.qualified && report.requirements_met && !report.conditional,
            "{id} -> {class}: {report:?}"
        );
        assert!(!report.checks.is_empty());
        assert!(
            report.checks.iter().all(|c| c.satisfied == Some(true)),
            "{id} -> {class}: {report:?}"
        );
    }
}

#[test]
#[cfg_attr(
    not(pcgen_testdata),
    ignore = "requires ../raw/pcgen-master PCGen data"
)]
fn wave13_feature_thresholds_and_advancement_schedules() {
    let e = engine();
    for (class, variable, milestones) in [
        (
            "Shining Blade of Heironeous",
            "ShiningBladeShockBladeDailyUses",
            vec![(1, 1), (2, 1), (3, 2), (5, 3), (7, 4), (9, 5), (10, 5)],
        ),
        (
            "Shining Blade of Heironeous",
            "ShiningBladeHolyBladeActive",
            vec![(4, 0), (5, 1)],
        ),
        (
            "Shining Blade of Heironeous",
            "ShiningBladeBrilliantBladeActive",
            vec![(8, 0), (9, 1)],
        ),
        (
            "Windwalker",
            "WindwalkerAirAndColdResistance",
            vec![(1, 5), (2, 5), (3, 10), (6, 10), (7, 15)],
        ),
        (
            "Windwalker",
            "WindwalkerWindsongBonus",
            vec![(1, 0), (2, 1), (4, 1), (5, 2), (7, 2), (8, 3)],
        ),
        (
            "Windwalker",
            "WindwalkerFlightSpeedFeet",
            vec![(3, 0), (4, 60), (9, 60), (10, 100)],
        ),
        (
            "Windwalker",
            "WindwalkerAirMasteryActive",
            vec![(1, 0), (2, 1)],
        ),
        (
            "Exorcist of the Silver Flame",
            "ExorcistSilverFlameWeaponOfGoodTier",
            vec![(1, 0), (2, 1), (4, 1), (5, 2), (8, 2), (9, 3)],
        ),
        (
            "Exorcist of the Silver Flame",
            "ExorcistSilverFlameResistFiendishLureBonus",
            vec![(2, 0), (3, 4)],
        ),
        (
            "Exorcist of the Silver Flame",
            "ExorcistSilverFlameDetectThoughtsActive",
            vec![(1, 1), (10, 1)],
        ),
        (
            "Exorcist of the Silver Flame",
            "ExorcistSilverFlameWardingFlameSRBonus",
            vec![(9, 0), (10, 1)],
        ),
        (
            "Alchemist Savant",
            "AlchemistSavantEfficientAlchemyFactor",
            vec![(1, 2), (3, 2), (4, 3), (5, 3)],
        ),
        (
            "Alchemist Savant",
            "AlchemistSavantBrewSpellvialMaxSpellLevel",
            vec![(1, 0), (2, 3)],
        ),
        (
            "Alchemist Savant",
            "AlchemistSavantPoisonResistanceBonus",
            vec![(2, 0), (3, 4)],
        ),
        (
            "Alchemist Savant",
            "AlchemistSavantUniversalBrewMaxSpellLevel",
            vec![(4, 0), (5, 4)],
        ),
        (
            "Flayerspawn Psychic",
            "FlayerspawnPsychicIllithidBonusFeats",
            vec![(1, 1), (3, 1), (4, 2), (6, 2), (7, 3), (9, 3), (10, 4)],
        ),
        (
            "Flayerspawn Psychic",
            "FlayerspawnPsychicIllithidBlastBonusUses",
            vec![(2, 0), (3, 1), (5, 1), (6, 2), (8, 2), (9, 3)],
        ),
        (
            "Ectopic Adept",
            "EctopicAdeptResilientCreationHPBonus",
            vec![(1, 5), (5, 5)],
        ),
        (
            "Ectopic Adept",
            "EctopicAdeptBonusEctopicForms",
            vec![(1, 0), (2, 1), (3, 1), (4, 2)],
        ),
        (
            "Ectopic Adept",
            "EctopicAdeptDoubleCreationDailyUses",
            vec![(2, 0), (3, 1), (4, 1), (5, 2)],
        ),
        (
            "Ectopic Adept",
            "EctopicAdeptRapidCreationFullRoundActive",
            vec![(4, 0), (5, 1)],
        ),
        (
            "Quori Mindhunter",
            "QuoriMindhunterQuoriDreadBonus",
            vec![(1, 1), (2, 1), (3, 2), (4, 2), (5, 3)],
        ),
        (
            "Quori Mindhunter",
            "QuoriMindhunterNightmareTouchDice",
            vec![(1, 0), (2, 1)],
        ),
        (
            "Quori Mindhunter",
            "QuoriMindhunterRebukeQuoriActive",
            vec![(3, 0), (4, 1)],
        ),
        (
            "Quori Mindhunter",
            "QuoriMindhunterExorcismOfDreamActive",
            vec![(4, 0), (5, 1)],
        ),
        (
            "Darkwood Stalker",
            "DarkwoodStalkerAncientFoeBonus",
            vec![(1, 1), (3, 1), (4, 2), (6, 2), (7, 3), (9, 3), (10, 4)],
        ),
        (
            "Darkwood Stalker",
            "DarkwoodStalkerUncannyDodgeTier",
            vec![(1, 0), (2, 1), (4, 1), (5, 2)],
        ),
        (
            "Darkwood Stalker",
            "DarkwoodStalkerSneakAttackDice",
            vec![(2, 0), (3, 1), (5, 1), (6, 2), (8, 2), (9, 3)],
        ),
        (
            "Darkwood Stalker",
            "DarkwoodStalkerDarkvisionFeet",
            vec![(1, 30), (7, 30), (8, 60)],
        ),
        (
            "Darkwood Stalker",
            "DarkwoodStalkerDeathBlowActive",
            vec![(9, 0), (10, 1)],
        ),
        (
            "Mindspy",
            "MindspyCombatTelepathyBonus",
            vec![(1, 1), (5, 5)],
        ),
        (
            "Mindspy",
            "MindspySphericalDetectThoughtsActive",
            vec![(1, 0), (2, 1)],
        ),
        (
            "Mindspy",
            "MindspyMultipleTargetsCount",
            vec![(1, 1), (2, 2), (3, 2), (4, 3), (5, 3)],
        ),
        (
            "Mindspy",
            "MindspyInstantMindscanFreeAction",
            vec![(4, 0), (5, 1)],
        ),
        (
            "Master Inquisitive",
            "MasterInquisitiveBonusFeats",
            vec![(1, 0), (2, 1), (3, 1), (4, 2), (5, 2)],
        ),
        (
            "Master Inquisitive",
            "MasterInquisitiveContactCount",
            vec![(1, 1), (2, 1), (3, 2)],
        ),
        (
            "Master Inquisitive",
            "MasterInquisitiveDiscernLiesActive",
            vec![(2, 0), (3, 1)],
        ),
        (
            "Master Inquisitive",
            "MasterInquisitiveTrueSeeingDailyUses",
            vec![(4, 0), (5, 1)],
        ),
    ] {
        for (level, expected) in milestones {
            assert_eq!(
                e.evaluate(&character(class, level)).variables.get(variable),
                Some(&expected),
                "{class} L{level}: {variable}"
            );
        }
    }
    for (class, levels, scope) in [
        (
            "Shining Blade of Heironeous",
            vec![2, 4, 6, 8, 10],
            "Divine",
        ),
        ("Windwalker", (1..=10).collect(), "Divine"),
        ("Exorcist of the Silver Flame", (2..=10).collect(), "Divine"),
        ("Alchemist Savant", (1..=5).collect(), "SPELLCASTER"),
        ("Flayerspawn Psychic", vec![2, 4, 5, 7, 8, 10], "Psionic"),
        ("Ectopic Adept", (2..=5).collect(), "Psionic"),
        ("Quori Mindhunter", (1..=4).collect(), "Psionic"),
    ] {
        let advances = &e.pack.classes[class].level_spellcaster_advance;
        assert_eq!(
            advances.keys().copied().collect::<Vec<_>>(),
            levels,
            "{class}"
        );
        assert!(
            advances
                .values()
                .all(|ss| ss.len() == 1 && ss[0].eq_ignore_ascii_case(scope)),
            "{class}"
        );
    }
    for class in ["Darkwood Stalker", "Mindspy", "Master Inquisitive"] {
        assert!(
            e.pack.classes[class].level_spellcaster_advance.is_empty(),
            "{class}"
        );
    }
}

#[test]
#[cfg_attr(
    not(pcgen_testdata),
    ignore = "requires ../raw/pcgen-master PCGen data"
)]
fn wave13_sources_feats_and_psionic_grade_boundaries() {
    use pcgen_engine::minmax_cases::MinMaxBuildCase;
    let e = engine();
    let module: serde_json::Value =
        serde_json::from_str(include_str!("../../../data/rules/minmax-builds.rules.json")).unwrap();
    let wave: Vec<_> = module["rules"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|r| r["source"].as_str().is_some_and(|s| s.ends_with("_w13")))
        .collect();
    assert_eq!(wave.len(), 22);
    assert_eq!(
        wave.iter()
            .filter(|r| r["mechanics"]["kind"] == "class")
            .count(),
        10
    );
    for source in [
        "cd_w13", "fap_w13", "ecs_w13", "moe_w13", "cp_w13", "cw_w13", "ros_w13", "fn_w13",
    ] {
        assert!(!module["sources"][source]["locator"]
            .as_str()
            .unwrap()
            .is_empty());
    }
    let directory = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../data/rules");
    for rule in wave {
        let name = rule["name"].as_str().unwrap();
        assert_eq!(rule["replaces_base"], false, "{name}");
        let mut count = 0;
        for entry in std::fs::read_dir(&directory).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_some_and(|s| s == "json") {
                let doc: serde_json::Value =
                    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
                count += doc["rules"]
                    .as_array()
                    .map(|rs| {
                        rs.iter()
                            .filter(|r| {
                                r["name"] == name
                                    && r["mechanics"]["kind"] == rule["mechanics"]["kind"]
                            })
                            .count()
                    })
                    .unwrap_or(0);
                if rule["mechanics"]["kind"] == "class" {
                    count += usize::from(doc["class_profiles"].get(name).is_some());
                }
            }
        }
        assert_eq!(count, 1, "{name} unique registration");
        for entry in std::fs::read_dir(
            directory.join("../../../raw/pcgen-master/data/35e/wizards_of_the_coast/rsrd/basics"),
        )
        .unwrap()
        {
            let path = entry.unwrap().path();
            if path.extension().is_some_and(|s| s == "lst") {
                for line in std::fs::read_to_string(path)
                    .unwrap()
                    .lines()
                    .filter(|l| !l.starts_with('#'))
                {
                    assert!(
                        !line
                            .split('\t')
                            .next()
                            .unwrap_or("")
                            .trim_start_matches("CLASS:")
                            .eq_ignore_ascii_case(name),
                        "{name} SRD collision"
                    );
                }
            }
        }
    }
    for rule in module["rules"].as_array().unwrap().iter().filter(|r| {
        r["source"].as_str().is_some_and(|s| s.ends_with("_w13"))
            && r["mechanics"]["kind"] == "feat"
    }) {
        let name = rule["name"].as_str().unwrap();
        let mut d = character("Psion", 20);
        if name != "Illithid Heritage" {
            d.abilities
                .push(("FEAT".into(), "Illithid Heritage".into()));
        }
        let positive = e.feat_acquisition(&d, name, 20, true);
        assert!(
            positive
                .iter()
                .all(|p| p.status == pcgen_core::build::DecisionStatus::Satisfied),
            "{name}: {positive:?}"
        );
        d.abilities.push(("FEAT".into(), name.into()));
        let snap = e.evaluate(&d);
        for effect in rule["effects"].as_array().unwrap() {
            let variable = effect["action"]["name"].as_str().unwrap();
            let expected = effect["action"]["expression"]
                .as_str()
                .unwrap()
                .parse::<i32>()
                .unwrap();
            assert_eq!(
                snap.variables.get(variable),
                Some(&expected),
                "{name}: {variable}"
            );
        }
        assert!(
            e.feat_acquisition(&d, name, 20, true)
                .iter()
                .any(|p| p.status == pcgen_core::build::DecisionStatus::Failed),
            "{name}: not repeatable"
        );
        if ["Illithid Skin", "Illithid Blast", "Illithid Grapple"].contains(&name) {
            d.abilities.clear();
            assert!(
                e.feat_acquisition(&d, name, 20, true)
                    .iter()
                    .any(|p| p.status == pcgen_core::build::DecisionStatus::Failed),
                "{name}: missing heritage"
            );
        }
    }
    for id in ["flayerspawn-ectopic-adept", "quori-mindhunter-ectopic"] {
        let d = MinMaxBuildCase::load(id)
            .unwrap()
            .character(20)
            .materialized()
            .unwrap();
        for grade in [8, 9] {
            // Probe the real public entry predicate at the current progression,
            // without changing any level, power table or Practiced bonus.
            let mut pack = e.pack.clone();
            let probe = pack
                .entities
                .iter_mut()
                .find(|entity| entity.name == "Mindspy")
                .unwrap();
            probe.requirements = vec![serde_json::from_value(
                serde_json::json!({"spellcasting_level":{"level":grade,"scope":"psionic"}}),
            )
            .unwrap()];
            let engine = Engine::new(pack);
            let report = engine.class_entry(&d, "Mindspy", None).unwrap();
            assert_eq!(
                report.qualified,
                grade == 8,
                "{id}: ML does not unlock ninth-level powers: {report:?}"
            );
        }
    }
    for id in ["windwalker-darkwood-stalker", "mindspy-master-inquisitive"] {
        let c = MinMaxBuildCase::load(id).unwrap();
        let d = c.character(1);
        assert!(pcgen_engine::apply_effects(&e.pack, &d)
            .active_abilities
            .contains("track"));
        assert!(!c.feats.iter().any(|(_, name)| name == "Track"));
    }
    let c = MinMaxBuildCase::load("windwalker-darkwood-stalker").unwrap();
    assert!(pcgen_engine::apply_effects(&e.pack, &c.character(3))
        .active_abilities
        .contains("endurance"));
    assert!(!c.feats.iter().any(|(_, name)| name == "Endurance"));
    let d = c.character(20);
    assert_eq!(
        d.level_in_class("Druid"),
        3,
        "Windwalker casting advancement does not invent missing wild shape"
    );
    assert!(e
        .audit_minmax_case(&c.id)
        .unwrap()
        .assumptions
        .iter()
        .any(|note| note.contains("does not grant wild shape")));
}
