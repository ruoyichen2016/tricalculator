use crate::{assert_wave_entities_unique_and_cited, character, engine};
use pcgen_engine_cases::EngineCasesExt;

#[test]
fn wave8_build_values_and_entry_evidence() {
    use pcgen_core::build::DecisionStatus;
    use pcgen_engine_cases::minmax_cases::MinMaxBuildCase;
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
        let tracks = pcgen_engine::magic::casting_levels(e.pack(), &d, &mut errors);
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
        let tracks = pcgen_engine::magic::casting_levels(e.pack(), &d, &mut errors);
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
        let tracks = pcgen_engine::magic::casting_levels(e.pack(), &d, &mut errors);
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
        assert_eq!(snap.base_attack_bonus, 11, "anarchic-constructor-savant");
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
        ("warmind-sweeping-slayer", 16, "Illithid Slayer"),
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
        let advances = &e.pack().classes[class].level_spellcaster_advance;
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
fn wave8_native_sources_uniqueness_and_grade_boundaries() {
    use pcgen_engine_cases::minmax_cases::MinMaxBuildCase;
    let e = engine();
    assert_wave_entities_unique_and_cited(
        e,
        &[
            "Arcane Hierophant",
            "Frost Mage",
            "Fatespinner",
            "Wild Mage",
            "Revenant Blade",
            "Exotic Weapon Master",
            "Tempest",
            "Anarchic Initiate",
            "Constructor",
            "War Mind",
        ],
        &[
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
        ],
    );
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
        let state = e.apply_effects(&d);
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
fn wave8_bonus_feat_pool_records_reject_unavailable_or_ineligible_rewards() {
    use pcgen_core::build::Acquisition;
    use pcgen_engine_cases::minmax_cases::MinMaxBuildCase;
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
fn wave9_build_values_and_historical_entries() {
    use pcgen_core::build::DecisionStatus;
    use pcgen_engine_cases::minmax_cases::MinMaxBuildCase;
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
        let tracks = pcgen_engine::magic::casting_levels(e.pack(), &d, &mut errors);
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
        let state = e.apply_effects(&raw);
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
        let tracks = pcgen_engine::magic::casting_levels(e.pack(), &d, &mut errors);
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
        let tracks = pcgen_engine::magic::casting_levels(e.pack(), &d, &mut errors);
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
        let tracks = pcgen_engine::magic::casting_levels(e.pack(), &d, &mut errors);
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
        if e.pack().classes[class].is_prestige {
            assert!(!report.checks.is_empty());
        }
    }
}

#[test]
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
        let advances = &e.pack().classes[class].level_spellcaster_advance;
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
        .pack()
        .entities
        .iter()
        .find(|r| r.name == "Nature's Warrior" && r.metadata.class_magic.is_some())
        .unwrap();
    assert_eq!(
        entity.id.as_string(),
        "dnd35:complete_warrior:class:nature's_warrior"
    );
    let draft = character("Nature's Warrior", 5);
    let snap = e.evaluate(&draft);
    assert_eq!(snap.variables["ClassLevel_nature_27s_20warrior"], 5);
    assert_eq!(snap.variables["ClassLevel_natures_20warrior"], 5);
}

#[test]
fn wave9_sources_feat_values_and_historical_boundaries() {
    use pcgen_engine_cases::minmax_cases::MinMaxBuildCase;
    let e = engine();
    assert_wave_entities_unique_and_cited(
        e,
        &[
            "Enlightened Fist",
            "Fist of Zuoken",
            "Runescarred Berserker",
            "Nature's Warrior",
            "Bone Knight",
            "Pious Templar",
            "Elemental Savant",
            "Geometer",
            "Invisible Blade",
            "Scarlet Corsair",
        ],
        &[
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
        ],
    );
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
fn wave9_authorized_flaw_and_divine_philosophy_are_source_scoped() {
    use pcgen_core::build::{Acquisition, DecisionStatus};
    use pcgen_engine_cases::minmax_cases::MinMaxBuildCase;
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
