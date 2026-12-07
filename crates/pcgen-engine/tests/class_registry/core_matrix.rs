use crate::{character, engine, prepared, request};
use pcgen_core::AdvancementFrame;

#[test]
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
        assert_eq!(e.pack().classes[class].hit_die, format!("d{hd}"), "{class}");
        assert_eq!(
            e.pack().classes[class].skill_points_per_level,
            skills,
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
        let definition = &e.pack().classes[class];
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
    beg.choices.insert(
        "Beguiler.AdvancedLearning.3".into(),
        "Nystul's Magic Aura".into(),
    );
    assert!(e
        .spell_catalog(&beg, "Beguiler")
        .unwrap()
        .iter()
        .any(|s| s.spell == "Nystul's Magic Aura" && s.known));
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
                if e.pack().classes[class]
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
fn casting_modes_zero_base_slots_and_cloaked_casting() {
    let e = engine();
    for (class, spell) in [("Paladin", "Bless Weapon"), ("Ranger", "Entangle")] {
        let mut d = character(class, 4);
        prepared(&mut d, class, spell, 1);
        let r = e.cast_preview(&d, &request(class, spell)).unwrap();
        assert_eq!(r.caster_level, 2);
        let Ok(res) = e.cast_and_record(&d, &request(class, spell)) else {
            panic!("first cast_and_record should succeed");
        };
        res.apply_to(&mut d);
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
