use crate::{assert_wave_entities_unique_and_cited, character, engine};
use pcgen_core::{AdvancementFrame, DraftSpell};
use pcgen_engine_cases::EngineCasesExt;

#[test]
fn wave4_entry_choices_and_subsystem_tracks_are_bounded() {
    use pcgen_engine_cases::minmax_cases::MinMaxBuildCase;
    let e = engine();
    let c = MinMaxBuildCase::load("planar-shepherd").unwrap();
    let d = c.character(20);
    let history = d.build_history.as_ref().unwrap();
    let before = d.build_at(8, history.events.len()).unwrap();
    let after = d.build_at(9, history.events.len()).unwrap();
    assert!(!pcgen_engine::effects::class_skill_names(e.pack(), &before)
        .contains("knowledge (religion)"));
    assert!(
        pcgen_engine::effects::class_skill_names(e.pack(), &after).contains("knowledge (religion)")
    );
    let mut without_feat = after.clone();
    without_feat
        .abilities
        .retain(|(_, name)| name != "Knowledge Devotion");
    assert!(
        !pcgen_engine::effects::class_skill_names(e.pack(), &without_feat)
            .contains("knowledge (religion)")
    );
    let mut invalid = after.clone();
    invalid
        .choices
        .insert("knowledge_devotion_skill".into(), "Use Magic Device".into());
    assert!(
        !pcgen_engine::effects::class_skill_names(e.pack(), &invalid).contains("use magic device")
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
    pcgen_engine::magic::casting_levels(e.pack(), &warlock, &mut errors);
    assert!(!errors.is_empty());
    assert_eq!(
        e.pack().classes["Artificer"].spell_power,
        pcgen_core::SpellPowerType::Unknown
    );
    assert_eq!(
        e.pack().classes["Artificer"].spell_slots[&5],
        vec![0, 3, 3, 1]
    );
    assert_eq!(
        e.pack().classes["Beholder Mage"].spell_slots[&10],
        vec![6, 6, 6, 6, 6, 6, 6, 6, 6, 5]
    );
    let incarnate = e.evaluate(&character("Incarnate", 20));
    assert_eq!(incarnate.variables.get("IncarnateSoulmelds"), Some(&9));
    assert_eq!(incarnate.variables.get("IncarnateEssentia"), Some(&28));
    assert_eq!(incarnate.variables.get("IncarnateChakraBinds"), Some(&5));
}

#[test]
fn wave5_build_values_and_casting_tracks() {
    let e = engine();
    {
        let d = pcgen_engine_cases::minmax_cases::MinMaxBuildCase::load("dweomerkeeper-cheater")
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
        let tracks = pcgen_engine::magic::casting_levels(e.pack(), &d, &mut errors);
        assert!(errors.is_empty(), "{errors:?}");
        assert_eq!(tracks.get("Cleric").copied(), Some(20));
        assert_eq!(snap.caster_levels.get("Cleric").copied(), Some(20));
    }
    {
        let d = pcgen_engine_cases::minmax_cases::MinMaxBuildCase::load("spelldancer-persister")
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
        let tracks = pcgen_engine::magic::casting_levels(e.pack(), &d, &mut errors);
        assert!(errors.is_empty(), "{errors:?}");
        assert_eq!(tracks.get("Wizard").copied(), Some(20));
        assert_eq!(snap.caster_levels.get("Wizard").copied(), Some(20));
    }
    {
        let d = pcgen_engine_cases::minmax_cases::MinMaxBuildCase::load("ordained-holy-warrior")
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
        let tracks = pcgen_engine::magic::casting_levels(e.pack(), &d, &mut errors);
        assert!(errors.is_empty(), "{errors:?}");
        assert_eq!(tracks.get("Cleric").copied(), Some(15));
        assert_eq!(snap.caster_levels.get("Cleric").copied(), Some(19));
    }
    {
        let d = pcgen_engine_cases::minmax_cases::MinMaxBuildCase::load("halruaan-circle-archmage")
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
        let tracks = pcgen_engine::magic::casting_levels(e.pack(), &d, &mut errors);
        assert!(errors.is_empty(), "{errors:?}");
        assert_eq!(tracks.get("Wizard").copied(), Some(20));
        assert_eq!(snap.caster_levels.get("Wizard").copied(), Some(20));
    }
    {
        let d = pcgen_engine_cases::minmax_cases::MinMaxBuildCase::load("thrallherd-overlord")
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
        let _tracks = pcgen_engine::magic::casting_levels(e.pack(), &d, &mut errors);
        assert!(errors.is_empty(), "{errors:?}");
        let mut unpracticed = d.clone();
        unpracticed
            .abilities
            .retain(|(_, name)| name != "Practiced Manifester (Psion)");
        assert_eq!(e.evaluate(&unpracticed).manifester_levels["Psion"], 18);
        assert_eq!(snap.manifester_levels.get("Psion").copied(), Some(20));
    }
    {
        let d = pcgen_engine_cases::minmax_cases::MinMaxBuildCase::load("diplomancer-aura-king")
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
        let class = &e.pack().classes[name];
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
    let c = pcgen_engine_cases::minmax_cases::MinMaxBuildCase::load("halruaan-circle-archmage")
        .unwrap();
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
        let d = pcgen_engine_cases::minmax_cases::MinMaxBuildCase::load(id)
            .unwrap()
            .character(20);
        assert!(
            e.evaluate(&d).spell_slots[&format!("{class}|{spell_level}")] > 0,
            "{id}"
        );
    }
}

#[test]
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
        let class = &e.pack().classes[name];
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
    // Exercise repertoire eligibility directly against the native TOML psionic
    // power catalog (`e.pack().powers`) without loading any external .pcc file.
    let first = e
        .pack()
        .powers
        .values()
        .find(|power| power.classes.get("Psion") == Some(&1))
        .unwrap();
    let second = e
        .pack()
        .powers
        .values()
        .find(|power| power.classes.get("Psion") == Some(&2))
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
    let erudite = &e.pack().classes["Erudite"];
    assert!(erudite.is_psionic);
    assert_eq!(erudite.spellcasting_ability.as_deref(), Some("INT"));
    assert_eq!(
        e.evaluate(&character("Erudite", 20)).variables["NativePool_erudite_bonus_feat"],
        5
    );
}

#[test]
fn wave6_sources_prerequisites_and_boundaries() {
    use pcgen_core::build::DecisionStatus;
    let e = engine();
    let wave6_classes = [
        "Shadowcaster",
        "Erudite",
        "Noctumancer",
        "Master of Masks",
        "Geomancer",
        "Lyric Thaumaturge",
        "Fochlucan Lyrist",
        "Legacy Champion",
        "Uncanny Trickster",
        "Hulking Hurler",
    ];
    let wave6_feats = [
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
    ];
    assert_wave_entities_unique_and_cited(e, &wave6_classes, &wave6_feats);
    assert!(e.pack().invocations.contains_key("Eldritch Glaive"));
    for name in wave6_classes {
        let entity = e
            .pack()
            .entities
            .iter()
            .find(|ent| ent.category == pcgen_core::EntityCategory::Class && ent.name == name)
            .unwrap();
        let magic = entity.metadata.class_magic.as_ref().unwrap();
        assert!(!magic.feature_values.is_empty(), "{name}");
        for row in &magic.progression {
            assert!(
                row.coverage.note.starts_with("Boundary:"),
                "{name} row {}: {}",
                row.name,
                row.coverage.note
            );
            assert!(
                row.summary.contains("p. "),
                "{name} source locator: {}",
                row.summary
            );
        }
    }
    for (name, points) in [
        ("Shadowcaster", 2),
        ("Erudite", 2),
        ("Noctumancer", 2),
        ("Master of Masks", 4),
        ("Geomancer", 4),
        ("Lyric Thaumaturge", 4),
        ("Fochlucan Lyrist", 6),
        ("Legacy Champion", 4),
        ("Uncanny Trickster", 8),
        ("Hulking Hurler", 2),
    ] {
        assert_eq!(
            e.pack().classes[name].skill_points_per_level,
            points,
            "{name}"
        );
        assert!(!e.pack().classes[name].class_skills.is_empty());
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
    for (feat, cls) in [("Extra Music", "Bard"), ("Favored Mystery", "Shadowcaster")] {
        let mut d = character(cls, 10);
        d.abilities.push(("FEAT".into(), feat.into()));
        assert!(
            e.feat_acquisition(&d, feat, 10, true)
                .iter()
                .all(|r| r.status != DecisionStatus::Failed),
            "{feat} repeats"
        );
    }
    let case =
        pcgen_engine_cases::minmax_cases::MinMaxBuildCase::load("uncanny-legacy-hellfire").unwrap();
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
        let advances = &e.pack().classes[class].level_spellcaster_advance;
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
    let suel = &e.pack().classes["Suel Arcanamach"];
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
fn wave7_entry_boundaries_and_music_progression_are_explicit() {
    use pcgen_core::build::DecisionStatus;
    let e = engine();
    let case = pcgen_engine_cases::minmax_cases::MinMaxBuildCase::load("shadow-pouncer-shadowlord")
        .unwrap();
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
    psion
        .choices
        .insert("Psion.Discipline".into(), "Telepath".into());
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
    psion
        .choices
        .insert("Psion.Discipline".into(), "Telepath".into());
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
    expanded
        .choices
        .insert("Psion.Discipline".into(), "Seer".into());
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
