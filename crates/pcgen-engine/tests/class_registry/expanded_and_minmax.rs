use crate::{character, engine};
use pcgen_core::AdvancementFrame;
use pcgen_engine::{CharacterDraft, Engine};
use pcgen_engine_cases::EngineCasesExt;

#[test]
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
        let def = &e.pack().classes[class];
        assert_eq!(def.hit_die, hd, "{class} hit die");
        assert!(!def.is_prestige, "{class} should be base class");

        let mut d = character(class, 20);
        if class == "Psion" {
            d.choices.insert("Psion.Discipline".into(), "Seer".into());
        }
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
        let def = &e.pack().classes[prestige];
        assert!(def.is_prestige, "{prestige} should be marked as prestige");
        let has_magic = e.pack().entities.iter().any(|ent| {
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
fn minmax_builds_and_full_classes_audit() {
    let e = engine();
    audit_minmax_full_classes(e);
    audit_minmax_feats_and_invocations(e);
    audit_all_seventy_eight_minmax_cases(e);
    audit_wave6_minmax_builds(e);
    audit_wave7_minmax_builds(e);
    audit_core_minmax_builds(e);
    audit_wave4_minmax_builds(e);
}

fn audit_minmax_full_classes(e: &Engine) {
    // Verify total registered PC classes reaches 200 (50 Base + 150 Prestige)
    assert!(
        e.pack().classes.len() >= 200,
        "Expected at least 200 full-level classes in rulepack, found {}",
        e.pack().classes.len()
    );

    // Imported monster/NPC class entries are outside the native full-level inventory.
    let full_classes: Vec<_> = e
        .pack()
        .entities
        .iter()
        .filter(|entity| entity.metadata.class_magic.is_some())
        .filter_map(|entity| e.pack().classes.get(&entity.name))
        .collect();
    assert!(full_classes.iter().filter(|c| !c.is_prestige).count() >= 50);
    assert!(full_classes.iter().filter(|c| c.is_prestige).count() >= 150);

    // 1. Audit all 122 MinMax Classes across their full level range (1..=max_level)
    let minmax_classes = [
        ("Spellsword", 10u32, 8u32, true, 10i32, 7i32, 3i32, 7i32),
        ("Dervish", 10, 10, true, 10, 3, 7, 7),
        ("Ultimate Magus", 10, 4, true, 5, 3, 3, 7),
        ("Master Specialist", 10, 4, true, 5, 3, 3, 7),
        ("Shadowcraft Mage", 5, 4, true, 2, 1, 1, 4),
        ("Ur-Priest", 10, 8, true, 7, 3, 3, 7),
        ("Mindbender", 10, 8, true, 5, 7, 3, 7),
        ("Illithid Slayer", 10, 8, true, 10, 3, 3, 7),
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
        ("Soulbow", 10, 10, true, 7, 3, 7, 7),
        ("Bloodstorm Blade", 10, 12, true, 10, 7, 3, 3),
        ("Hellfire Warlock", 3, 6, true, 2, 1, 1, 3),
        ("Marshal", 20, 8, false, 15, 12, 6, 12),
        ("Truenamer", 20, 6, false, 15, 6, 6, 12),
        ("Telflammar Shadowlord", 6, 6, true, 4, 2, 5, 2),
        ("Spelldancer", 5, 6, true, 2, 1, 4, 4),
        ("Dweomerkeeper", 10, 6, true, 5, 3, 3, 7),
        ("Hathran", 10, 4, true, 5, 7, 3, 7),
        ("Halruaan Elder", 10, 4, true, 5, 3, 3, 7),
        ("Thrallherd", 10, 4, true, 5, 3, 3, 7),
        ("Sanctified Mind", 6, 8, true, 6, 5, 2, 5),
        ("Ordained Champion", 5, 8, true, 5, 4, 1, 4),
        ("Shadowcaster", 20, 6, false, 10, 12, 6, 12),
        ("Erudite", 20, 4, false, 10, 6, 6, 12),
        ("Noctumancer", 10, 4, true, 5, 7, 3, 7),
        ("Master of Masks", 10, 6, true, 7, 3, 7, 7),
        ("Geomancer", 10, 6, true, 7, 7, 3, 7),
        ("Lyric Thaumaturge", 10, 6, true, 7, 3, 7, 7),
        ("Fochlucan Lyrist", 10, 6, true, 10, 3, 7, 7),
        ("Legacy Champion", 10, 8, true, 7, 3, 3, 7),
        ("Uncanny Trickster", 3, 6, true, 2, 1, 3, 1),
        ("Hulking Hurler", 3, 10, true, 3, 1, 3, 1),
        ("Suel Arcanamach", 10, 8, true, 7, 3, 7, 7),
        ("Virtuoso", 10, 6, true, 5, 3, 3, 7),
        ("Master Thrower", 5, 8, true, 5, 1, 4, 1),
        ("Crinti Shadow Marauder", 5, 8, true, 3, 1, 4, 1),
        ("Halfling Outrider", 10, 8, true, 10, 3, 7, 3),
        ("Sand Shaper", 10, 6, true, 5, 3, 3, 7),
        ("Walker in the Waste", 10, 8, true, 7, 7, 3, 7),
        ("Beastmaster", 10, 10, true, 10, 7, 7, 3),
        ("Wild Plains Outrider", 3, 8, true, 3, 3, 1, 1),
        ("Whisperknife", 10, 8, true, 10, 3, 7, 3),
        ("Arcane Hierophant", 10, 6, true, 7, 3, 3, 7),
        ("Frost Mage", 10, 4, true, 5, 7, 3, 7),
        ("Fatespinner", 5, 4, true, 2, 1, 1, 4),
        ("Wild Mage", 10, 4, true, 5, 3, 3, 7),
        ("Revenant Blade", 5, 10, true, 5, 4, 4, 1),
        ("Exotic Weapon Master", 3, 10, true, 3, 3, 1, 1),
        ("Tempest", 5, 10, true, 5, 4, 1, 1),
        ("Anarchic Initiate", 10, 6, true, 7, 3, 3, 7),
        ("Constructor", 10, 4, true, 5, 3, 3, 7),
        ("War Mind", 10, 10, true, 10, 7, 7, 3),
        ("Enlightened Fist", 10, 8, true, 7, 3, 7, 7),
        ("Fist of Zuoken", 10, 6, true, 7, 3, 7, 7),
        ("Runescarred Berserker", 10, 10, true, 10, 7, 3, 3),
        ("Nature's Warrior", 5, 10, true, 5, 4, 1, 1),
        ("Bone Knight", 10, 10, true, 7, 7, 3, 7),
        ("Pious Templar", 10, 10, true, 10, 7, 3, 7),
        ("Elemental Savant", 10, 4, true, 5, 3, 3, 7),
        ("Geometer", 5, 4, true, 2, 1, 1, 4),
        ("Invisible Blade", 5, 6, true, 5, 1, 4, 1),
        ("Scarlet Corsair", 10, 8, true, 10, 3, 7, 3),
        ("Shadow Adept", 10, 4, true, 5, 3, 3, 7),
        ("Wyrm Wizard", 10, 4, true, 5, 3, 3, 7),
        ("Stormlord", 10, 8, true, 7, 7, 3, 7),
        ("Hammer of Moradin", 10, 10, true, 10, 7, 3, 7),
        ("Frostrager", 5, 12, true, 5, 4, 1, 1),
        ("Totem Rager", 10, 10, true, 7, 7, 7, 3),
        ("Order of the Bow Initiate", 10, 8, true, 10, 3, 7, 7),
        ("Cragtop Archer", 5, 8, true, 5, 4, 4, 1),
        ("Nightsong Enforcer", 10, 8, true, 10, 3, 7, 3),
        ("Exemplar", 10, 6, true, 7, 3, 3, 7),
        ("Ironsoul Forgemaster", 10, 8, true, 7, 7, 3, 7),
        ("Sapphire Hierarch", 10, 8, true, 7, 7, 3, 7),
        ("Soulcaster", 10, 4, true, 5, 3, 3, 7),
        ("Sacred Fist", 10, 8, true, 10, 7, 7, 7),
        ("Tattooed Monk", 10, 8, true, 7, 7, 7, 7),
        ("Knight Phantom", 10, 8, true, 10, 7, 3, 7),
        ("Hospitaler", 10, 8, true, 10, 7, 3, 3),
        ("Cavalier", 10, 10, true, 10, 7, 3, 7),
        ("Blood Magus", 10, 6, true, 5, 7, 3, 3),
        ("Acolyte of the Skin", 10, 8, true, 7, 7, 3, 7),
        ("Green Star Adept", 10, 8, true, 7, 3, 3, 7),
        ("Silver Pyromancer", 5, 6, true, 2, 1, 1, 4),
        ("Stormcaster", 10, 4, true, 5, 7, 3, 7),
        ("Wavekeeper", 10, 8, true, 7, 7, 3, 7),
        ("Dread Pirate", 10, 8, true, 10, 3, 7, 3),
        ("Legendary Captain", 10, 8, true, 7, 7, 3, 7),
        ("Bloodhound", 10, 10, true, 10, 7, 7, 3),
        ("Dark Hunter", 5, 8, true, 5, 4, 1, 1),
        ("Brimstone Speaker", 10, 8, true, 7, 7, 3, 7),
        ("Fiendbinder", 10, 6, true, 5, 3, 3, 7),
        ("Shining Blade of Heironeous", 10, 8, true, 10, 7, 3, 7),
        ("Windwalker", 10, 8, true, 10, 3, 3, 7),
        ("Exorcist of the Silver Flame", 10, 8, true, 7, 7, 3, 7),
        ("Alchemist Savant", 5, 4, true, 2, 4, 1, 4),
        ("Flayerspawn Psychic", 10, 6, true, 5, 3, 3, 7),
        ("Ectopic Adept", 5, 4, true, 3, 1, 1, 4),
        ("Quori Mindhunter", 5, 8, true, 3, 1, 1, 4),
        ("Darkwood Stalker", 10, 8, true, 10, 7, 7, 3),
        ("Mindspy", 5, 8, true, 5, 1, 1, 4),
        ("Master Inquisitive", 5, 8, true, 3, 1, 4, 4),
    ];

    assert_eq!(minmax_classes.len(), 122);
    assert_eq!(
        pcgen_engine_cases::minmax_cases::MinMaxBuildCase::load_all()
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
            .pack()
            .classes
            .get(name)
            .unwrap_or_else(|| panic!("Missing MinMax class `{name}`"));
        assert_eq!(cls.max_level, max_lvl, "{name} max_level");
        assert_eq!(cls.hit_die, format!("d{hd}"), "{name} hit_die");
        assert_eq!(cls.is_prestige, is_prestige, "{name} is_prestige");

        let entity = e
            .pack()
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
}

fn audit_minmax_feats_and_invocations(e: &Engine) {
    // 2. Verify all 177 MinMax Forum Feats are registered in the compiled rulepack
    let minmax_feats = [
        "Devoted Tracker",
        "Sword of the Arcane Order",
        "Battle Blessing",
        "Touchstone",
        "Heat Endurance",
        "Searing Spell",
        "Shadow Blade",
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
    assert_eq!(minmax_feats.len(), 176);
    for feat in minmax_feats {
        assert!(
            e.pack()
                .entities
                .iter()
                .any(|ent| ent.name.eq_ignore_ascii_case(feat)),
            "Missing MinMax feat `{feat}`"
        );
    }
    assert!(
        e.pack()
            .invocations
            .values()
            .any(|inv| inv.name.eq_ignore_ascii_case("Eldritch Glaive")),
        "Missing Warlock invocation `Eldritch Glaive`"
    );
}

fn audit_all_seventy_eight_minmax_cases(e: &Engine) {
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
}

fn audit_wave6_minmax_builds(e: &Engine) {
    // Wave 6: actual numerical values; acquisition evidence is audited above.
    {
        let d = pcgen_engine_cases::minmax_cases::MinMaxBuildCase::load("sublime-fochlucan-lyrist")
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
        let tracks = pcgen_engine::magic::casting_levels(e.pack(), &d, &mut errors);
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
        let d =
            pcgen_engine_cases::minmax_cases::MinMaxBuildCase::load("dragonfire-snowflake-bard")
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
        let tracks = pcgen_engine::magic::casting_levels(e.pack(), &d, &mut errors);
        assert!(errors.is_empty(), "{errors:?}");
        assert_eq!(tracks.get("Bard"), Some(&14));
        assert_eq!(
            e.bardic_music_daily_limit(&d),
            22,
            "Bard 8 + Lyric 6 + two Extra Music feats"
        );
    }
    {
        let d = pcgen_engine_cases::minmax_cases::MinMaxBuildCase::load("noctumancer-shadow-lord")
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
        let tracks = pcgen_engine::magic::casting_levels(e.pack(), &d, &mut errors);
        assert!(errors.is_empty(), "{errors:?}");
        assert_eq!(tracks.get("Wizard"), Some(&17));
        assert_eq!(snap.caster_levels.get("Wizard"), Some(&20));
        assert!(snap.spell_slots["Wizard|9"] > 0);
    }
    {
        let d = pcgen_engine_cases::minmax_cases::MinMaxBuildCase::load("spell-to-power-erudite")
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
        let tracks = pcgen_engine::magic::casting_levels(e.pack(), &d, &mut errors);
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
        let d =
            pcgen_engine_cases::minmax_cases::MinMaxBuildCase::load("hulking-bloodstorm-hurler")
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
        let tracks = pcgen_engine::magic::casting_levels(e.pack(), &d, &mut errors);
        assert!(errors.is_empty(), "{errors:?}");
        assert!(tracks.is_empty());
        assert_eq!(d.level_in_class("Hulking Hurler"), 3);
    }
    {
        let d = pcgen_engine_cases::minmax_cases::MinMaxBuildCase::load("uncanny-legacy-hellfire")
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
        let tracks = pcgen_engine::magic::casting_levels(e.pack(), &d, &mut errors);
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
}

fn audit_wave7_minmax_builds(e: &Engine) {
    // Wave 7 numerical acceptance; explicit pending entry rulings remain visible.
    {
        let d = pcgen_engine_cases::minmax_cases::MinMaxBuildCase::load(
            "dweomerkeeper-supernatural-spell",
        )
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
        let tracks = pcgen_engine::magic::casting_levels(e.pack(), &d, &mut errors);
        assert!(errors.is_empty(), "{errors:?}");
        assert_eq!(tracks["Cleric"], 19);
        assert!(snap.spell_slots["Cleric|9"] > 0);
    }
    {
        let d = pcgen_engine_cases::minmax_cases::MinMaxBuildCase::load("suel-arcanamach-virtuoso")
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
        let tracks = pcgen_engine::magic::casting_levels(e.pack(), &d, &mut errors);
        assert!(errors.is_empty(), "{errors:?}");
        assert_eq!(tracks["Suel Arcanamach"], 9);
        assert_eq!(tracks["Sublime Chord"], 4);
        assert_eq!(e.bardic_music_daily_limit(&d), 5);
    }
    {
        let d =
            pcgen_engine_cases::minmax_cases::MinMaxBuildCase::load("shadow-pouncer-shadowlord")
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
        let tracks = pcgen_engine::magic::casting_levels(e.pack(), &d, &mut errors);
        assert!(errors.is_empty(), "{errors:?}");
        assert!(tracks.is_empty() || !tracks.contains_key("Cleric"));
    }
    {
        let d =
            pcgen_engine_cases::minmax_cases::MinMaxBuildCase::load("supermount-halfling-outrider")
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
        let tracks = pcgen_engine::magic::casting_levels(e.pack(), &d, &mut errors);
        assert!(errors.is_empty(), "{errors:?}");
        assert!(tracks.is_empty() || !tracks.contains_key("Cleric"));
    }
    {
        let d = pcgen_engine_cases::minmax_cases::MinMaxBuildCase::load("sand-shaper-dry-lich")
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
        let tracks = pcgen_engine::magic::casting_levels(e.pack(), &d, &mut errors);
        assert!(errors.is_empty(), "{errors:?}");
        assert_eq!(tracks["Cleric"], 11);
        assert_eq!(tracks["Wizard"], 6);
    }
    {
        let d =
            pcgen_engine_cases::minmax_cases::MinMaxBuildCase::load("thrallherd-mind-controller")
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
        let tracks = pcgen_engine::magic::casting_levels(e.pack(), &d, &mut errors);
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
}

fn audit_core_minmax_builds(e: &Engine) {
    // 4. Verify specific mechanical assertions on the 12 MinMax Forum Builds
    // 4a. Sorcadin: BAB 16, Sorcerer effective level 18, Sorcerer CL 20 (with Practiced Spellcaster)
    let sorcadin = pcgen_engine_cases::minmax_cases::MinMaxBuildCase::load("sorcadin")
        .unwrap()
        .character(20);
    let sorc_snap = e.evaluate(&sorcadin);
    let mut sorc_errs = Vec::new();
    let sorc_tracks = pcgen_engine::magic::casting_levels(e.pack(), &sorcadin, &mut sorc_errs);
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
    let ubercharger = pcgen_engine_cases::minmax_cases::MinMaxBuildCase::load("ubercharger")
        .unwrap()
        .character(20);
    let uber_snap = e.evaluate(&ubercharger);
    assert_eq!(uber_snap.base_attack_bonus, 20);
    assert_eq!(uber_snap.variables["FrenzyStrBonus"], 10);
    assert_eq!(uber_snap.variables["FrenzyUsesPerDay"], 5);

    // 4c. Swift Hunter: Scout 4 / Ranger 16 -> BAB 19, Skirmish 7d6 (5d6 + 2d6 Improved Skirmish), +5 AC, Favored Enemy level 20
    let swift_hunter = pcgen_engine_cases::minmax_cases::MinMaxBuildCase::load("swift-hunter")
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
    let um = pcgen_engine_cases::minmax_cases::MinMaxBuildCase::load("ultimate-magus")
        .unwrap()
        .character(20);
    let um_snap = e.evaluate(&um);
    let mut um_errs = Vec::new();
    let um_tracks = pcgen_engine::magic::casting_levels(e.pack(), &um, &mut um_errs);
    assert_eq!(um_tracks["Wizard"], 18);
    assert_eq!(um_tracks["Beguiler"], 9);
    assert_eq!(um_snap.variables["UltimateMagusSpellPower"], 4);
    assert_eq!(
        um_snap.caster_levels["Wizard"], 22,
        "Wizard 18 + Arcane Spell Power (+4) = CL 22"
    );

    // 4e. Killer Gnome: Wizard 3 / Master Specialist 4 / Shadowcraft Mage 5 / Archmage 3 / Incantatrix 5 -> 20/20 Wizard
    let kg = pcgen_engine_cases::minmax_cases::MinMaxBuildCase::load("killer-gnome")
        .unwrap()
        .character(20);
    let kg_snap = e.evaluate(&kg);
    let mut kg_errs = Vec::new();
    let kg_tracks = pcgen_engine::magic::casting_levels(e.pack(), &kg, &mut kg_errs);
    assert_eq!(kg_tracks["Wizard"], 20);
    assert_eq!(kg_snap.variables["ShadowIllusionRealityBonus"], 20);
    assert_eq!(kg_snap.variables["CloakOfShadowMissChance"], 40);

    // 4f. Ur-Theurge: Wizard 5 / Mindbender 1 / Ur-Priest 2 / Mystic Theurge 8 / Archmage 4
    // Dual 9th-level Arcane (Wizard 18) & 9th-level Divine (Ur-Priest 10)
    let ut = pcgen_engine_cases::minmax_cases::MinMaxBuildCase::load("ur-theurge")
        .unwrap()
        .character(20);
    let ut_snap = e.evaluate(&ut);
    let mut ut_errs = Vec::new();
    let ut_tracks = pcgen_engine::magic::casting_levels(e.pack(), &ut, &mut ut_errs);
    assert_eq!(ut_tracks["Wizard"], 18);
    assert_eq!(ut_tracks["Ur-Priest"], 10);
    assert!(ut_snap.spell_slots["Wizard|9"] >= 2);
    assert_eq!(ut_snap.spell_slots["Ur-Priest|9"], 1);
    assert_eq!(ut_snap.variables["TelepathyRangeFeet"], 100);
    assert_eq!(ut_snap.variables["UrPriestDivineSR"], 0); // Ur-Priest class level is 2 (casting level is 10)

    // 4g. Ruby Knight Windicator: Cleric 4 / Crusader 1 / Ruby Knight Vindicator 10 / Sacred Exorcist 5
    // BAB 17, Cleric effective level 17 (9th-level spells), CL 20 (Practiced Spellcaster), Crusader IL 15
    let rkw = pcgen_engine_cases::minmax_cases::MinMaxBuildCase::load("ruby-knight-windicator")
        .unwrap()
        .character(20);
    let rkw_snap = e.evaluate(&rkw);
    let mut rkw_errs = Vec::new();
    let rkw_tracks = pcgen_engine::magic::casting_levels(e.pack(), &rkw, &mut rkw_errs);
    assert_eq!(rkw_snap.base_attack_bonus, 17);
    assert_eq!(rkw_tracks["Cleric"], 17);
    assert_eq!(rkw_snap.caster_levels["Cleric"], 20);
    assert!(rkw_snap.spell_slots["Cleric|9"] >= 2);
    assert_eq!(e.initiator_level(&rkw, "Crusader", 20).unwrap(), 15);

    // 4h. King of Smack: Psychic Warrior 10 / Slayer 10
    // BAB 17, Effective Manifester Level 19 (10 + 9), ML 20 with Practiced Manifester
    let kos = pcgen_engine_cases::minmax_cases::MinMaxBuildCase::load("king-of-smack")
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
    let mailman = pcgen_engine_cases::minmax_cases::MinMaxBuildCase::load("mailman")
        .unwrap()
        .character(20);
    let mm_snap = e.evaluate(&mailman);
    let mut mm_errs = Vec::new();
    let mm_tracks = pcgen_engine::magic::casting_levels(e.pack(), &mailman, &mut mm_errs);
    assert_eq!(mm_snap.base_attack_bonus, 9);
    assert_eq!(mm_tracks["Sorcerer"], 20);
    assert_eq!(mm_snap.caster_levels["Sorcerer"], 20);
    assert_eq!(mm_snap.variables["TelepathyRangeFeet"], 100);

    // 4j. Rainbow Warsnake: Warmage 6 / Rainbow Servant 10 / Sacred Exorcist 1 / Abjurant Champion 3
    // BAB 11, Warmage effective level 16 (20 CL with Practiced Spellcaster), Cleric spell list access, Turn Undead active
    let rws = pcgen_engine_cases::minmax_cases::MinMaxBuildCase::load("rainbow-warsnake")
        .unwrap()
        .character(20);
    let rws_snap = e.evaluate(&rws);
    let mut rws_errs = Vec::new();
    let rws_tracks = pcgen_engine::magic::casting_levels(e.pack(), &rws, &mut rws_errs);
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
    let jpg = pcgen_engine_cases::minmax_cases::MinMaxBuildCase::load("jade-phoenix-gish")
        .unwrap()
        .character(20);
    let jpg_snap = e.evaluate(&jpg);
    let mut jpg_errs = Vec::new();
    let jpg_tracks = pcgen_engine::magic::casting_levels(e.pack(), &jpg, &mut jpg_errs);
    assert_eq!(jpg_snap.base_attack_bonus, 17);
    assert_eq!(jpg_tracks["Wizard"], 17);
    assert_eq!(jpg_snap.caster_levels["Wizard"], 20);
    assert_eq!(jpg_snap.variables["JadePhoenixMysticStanceDR"], 10);
    assert_eq!(e.initiator_level(&jpg, "Crusader", 20).unwrap(), 15);

    // 4l. CoDzilla DMM Cleric: Cleric 5 / Divine Oracle 2 / Radiant Servant of Pelor 5 / Contemplative 8
    // BAB 11, Cleric effective level 20, Cleric CL 20, Prescient Sense + Contemplative DR 10/magic
    let cod = pcgen_engine_cases::minmax_cases::MinMaxBuildCase::load("codzilla-dmm-cleric")
        .unwrap()
        .character(20);
    let cod_snap = e.evaluate(&cod);
    let mut cod_errs = Vec::new();
    let cod_tracks = pcgen_engine::magic::casting_levels(e.pack(), &cod, &mut cod_errs);
    assert_eq!(cod_snap.base_attack_bonus, 11);
    assert_eq!(cod_tracks["Cleric"], 20);
    assert_eq!(cod_snap.caster_levels["Cleric"], 20);
    assert_eq!(cod_snap.variables["PrescientSenseHeavyEvasion"], 1);
    assert_eq!(cod_snap.variables["ContemplativeSpellResistance"], 23);
    assert_eq!(cod_snap.variables["ContemplativeWholenessHP"], 32);

    // 4m. Anima Mage: Binder 1 / Wizard 3 / Anima Mage 10 / Incantatrix 6
    // Wizard effective level 19, SoulBindingEffectiveLevel = 13 (1 + 10 + 2), VestigeMetamagicUses = 3
    let am = pcgen_engine_cases::minmax_cases::MinMaxBuildCase::load("anima-mage")
        .unwrap()
        .character(20);
    let am_snap = e.evaluate(&am);
    let mut am_errs = Vec::new();
    let am_tracks = pcgen_engine::magic::casting_levels(e.pack(), &am, &mut am_errs);
    assert_eq!(am_tracks["Wizard"], 19);
    assert_eq!(am_snap.caster_levels["Wizard"], 19);
    assert_eq!(am_snap.variables["SoulBindingEffectiveLevel"], 13);
    assert_eq!(am_snap.variables["VestigeMetamagicUses"], 3);

    // 4n. Bear Warrior Warshaper (MoMF / Warshaper Shifter): Druid 5 / Master of Many Forms 7 / Warshaper 5 / Druid +3
    // BAB 14 (Druid 8 = 6, MoMF 7 = 5, Warshaper 5 = 3), ExtraordinaryWildShape = 1, MorphicBodyStrBonus = 4
    let bww = pcgen_engine_cases::minmax_cases::MinMaxBuildCase::load("bear-warrior-warshaper")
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
    let cf = pcgen_engine_cases::minmax_cases::MinMaxBuildCase::load("chameleon-factotum")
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
    let dod = pcgen_engine_cases::minmax_cases::MinMaxBuildCase::load("daring-outlaw-dervish")
        .unwrap()
        .character(20);
    let dod_snap = e.evaluate(&dod);
    assert_eq!(dod_snap.base_attack_bonus, 19);
    assert_eq!(dod_snap.variables["DaringOutlawSneakAttackDice"], 5);
    assert_eq!(dod_snap.variables["DervishDanceBonus"], 5);
    assert_eq!(dod_snap.variables["DervishACBonus"], 3);

    // 4q. Cerebremancer Theurge: Wizard 3 / Psion 3 / Cerebremancer 10 / Archmage 4
    // Wizard effective level 17 (CL 20 with Practiced Spellcaster), Psion effective level 13 (ML 17 with Practiced Manifester)
    let ct = pcgen_engine_cases::minmax_cases::MinMaxBuildCase::load("cerebremancer-theurge")
        .unwrap()
        .character(20);
    let ct_snap = e.evaluate(&ct);
    let mut ct_errs = Vec::new();
    let ct_tracks = pcgen_engine::magic::casting_levels(e.pack(), &ct, &mut ct_errs);
    assert_eq!(ct_tracks["Wizard"], 17);
    assert_eq!(ct_snap.caster_levels["Wizard"], 20);
    assert_eq!(ct_snap.manifester_levels["Psion"], 17);

    // 4r. Swiftblade Gish: Wizard 6 / Swiftblade 10 / Abjurant Champion 4
    // BAB 17, Wizard effective level 16 (CL 20 with Practiced Spellcaster), Blurred Alacrity 50%, Perpetual Options = 1, Innervated Speed = 1
    let sb = pcgen_engine_cases::minmax_cases::MinMaxBuildCase::load("swiftblade-gish")
        .unwrap()
        .character(20);
    let sb_snap = e.evaluate(&sb);
    let mut sb_errs = Vec::new();
    let sb_tracks = pcgen_engine::magic::casting_levels(e.pack(), &sb, &mut sb_errs);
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
}

fn audit_wave4_minmax_builds(e: &Engine) {
    // Wave 4 numerical regression assertions.
    {
        let d = pcgen_engine_cases::minmax_cases::MinMaxBuildCase::load("planar-shepherd")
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
        let tracks = pcgen_engine::magic::casting_levels(e.pack(), &d, &mut errors);
        assert!(errors.is_empty(), "{errors:?}");
        assert_eq!(tracks.get("Druid").copied(), Some(20));
        assert_eq!(snap.caster_levels.get("Druid").copied(), Some(20));
    }
    {
        let d = pcgen_engine_cases::minmax_cases::MinMaxBuildCase::load("hellfire-glaivelock")
            .unwrap()
            .character(20);
        let snap = e.evaluate(&d);
        let mut errors = Vec::new();
        let tracks = pcgen_engine::magic::casting_levels(e.pack(), &d, &mut errors);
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
        let d = pcgen_engine_cases::minmax_cases::MinMaxBuildCase::load("blastificer")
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
        let d = pcgen_engine_cases::minmax_cases::MinMaxBuildCase::load("bear-fist-brawler")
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
        let d = pcgen_engine_cases::minmax_cases::MinMaxBuildCase::load("soulbow-zen-archer")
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
        let d = pcgen_engine_cases::minmax_cases::MinMaxBuildCase::load("malconvoker-summoner")
            .unwrap()
            .character(20);
        let snap = e.evaluate(&d);
        assert_eq!(
            snap.variables.get("FiendishLegionExtraCreature").copied(),
            Some(1),
            "malconvoker-summoner: FiendishLegionExtraCreature"
        );
        let mut errors = Vec::new();
        let tracks = pcgen_engine::magic::casting_levels(e.pack(), &d, &mut errors);
        assert!(errors.is_empty(), "{errors:?}");
        assert_eq!(tracks.get("Wizard").copied(), Some(19));
        assert_eq!(snap.caster_levels.get("Wizard").copied(), Some(20));
    }
}
