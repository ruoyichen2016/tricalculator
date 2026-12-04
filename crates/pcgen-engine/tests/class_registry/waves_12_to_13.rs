use crate::{assert_wave_entities_unique_and_cited, character, engine};
use pcgen_core::AdvancementFrame;
use pcgen_engine::Engine;
use pcgen_engine_cases::EngineCasesExt;

#[test]
fn wave12_build_values_and_historical_entries() {
    use pcgen_core::build::DecisionStatus;
    use pcgen_engine_cases::minmax_cases::MinMaxBuildCase;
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
        let tracks = pcgen_engine::magic::casting_levels(e.pack(), &d, &mut errors);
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
        assert_eq!(snap.base_attack_bonus, 11, "stormcaster-wavekeeper-tempest");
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
        let tracks = pcgen_engine::magic::casting_levels(e.pack(), &d, &mut errors);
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
    for class in [
        "Dread Pirate",
        "Legendary Captain",
        "Bloodhound",
        "Dark Hunter",
        "Brimstone Speaker",
        "Fiendbinder",
    ] {
        assert!(
            e.pack().classes[class].level_spellcaster_advance.is_empty(),
            "{class}"
        );
    }
}

#[test]
fn wave12_additive_utterances_sources_and_feat_boundaries() {
    use pcgen_engine_cases::minmax_cases::MinMaxBuildCase;
    let e = engine();
    let wave12_feats = [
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
    ];
    assert_wave_entities_unique_and_cited(
        e,
        &[
            "Green Star Adept",
            "Silver Pyromancer",
            "Stormcaster",
            "Wavekeeper",
            "Dread Pirate",
            "Legendary Captain",
            "Bloodhound",
            "Dark Hunter",
            "Brimstone Speaker",
            "Fiendbinder",
        ],
        &wave12_feats,
    );
    for class in ["Brimstone Speaker", "Fiendbinder"] {
        let entity = e
            .pack()
            .entities
            .iter()
            .find(|ent| ent.category == pcgen_core::EntityCategory::Class && ent.name == class)
            .unwrap();
        assert!(
            entity.effects.iter().any(|eff| matches!(
                &eff.action,
                pcgen_core::EffectAction::ModifyVariable { names, .. }
                    if names == &vec!["TruenamerEvolvingMindKnown".to_string()]
            )),
            "{class}: missing additive TruenamerEvolvingMindKnown modifier"
        );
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
        queued.state.combat.tactics.next_weapon_finesse[&rapier].shield_check_penalty,
        2
    );
    let case = MinMaxBuildCase::load("bloodhound-dark-hunter").unwrap();
    let d = case.character(1);
    assert!(e.apply_effects(&d).active_abilities.contains("track"));
    assert!(!case.feats.iter().any(|(_, name)| name == "Track"));
    for name in wave12_feats {
        let feat_entity = e
            .pack()
            .entities
            .iter()
            .find(|ent| ent.category == pcgen_core::EntityCategory::Feat && ent.name == name)
            .unwrap();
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
        for effect in &feat_entity.effects {
            if let pcgen_core::EffectAction::DefineVariable {
                name: variable,
                expression,
            } = &effect.action
            {
                if let Ok(expected) = expression.parse::<i32>() {
                    assert_eq!(
                        snap.variables.get(variable),
                        Some(&expected),
                        "{name}: {variable}"
                    );
                }
            }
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
        let feat_entity = e
            .pack()
            .entities
            .iter()
            .find(|ent| ent.category == pcgen_core::EntityCategory::Feat && ent.name == name)
            .unwrap();
        assert!(
            feat_entity.type_tags.iter().any(|t| t == "Metamagic"),
            "{name}: {:?}",
            feat_entity.type_tags
        );
    }
}

#[test]
fn wave13_build_values_and_historical_entries() {
    use pcgen_core::build::DecisionStatus;
    use pcgen_engine_cases::minmax_cases::MinMaxBuildCase;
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
        let tracks = pcgen_engine::magic::casting_levels(e.pack(), &d, &mut errors);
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
        let tracks = pcgen_engine::magic::casting_levels(e.pack(), &d, &mut errors);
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
        let tracks = pcgen_engine::magic::casting_levels(e.pack(), &d, &mut errors);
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
        assert_eq!(snap.base_attack_bonus, 10, "flayerspawn-ectopic-adept");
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
        assert_eq!(snap.base_attack_bonus, 10, "quori-mindhunter-ectopic");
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
    for class in ["Darkwood Stalker", "Mindspy", "Master Inquisitive"] {
        assert!(
            e.pack().classes[class].level_spellcaster_advance.is_empty(),
            "{class}"
        );
    }
}

#[test]
fn wave13_sources_feats_and_psionic_grade_boundaries() {
    use pcgen_engine_cases::minmax_cases::MinMaxBuildCase;
    let e = engine();
    let wave13_feats = [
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
    assert_wave_entities_unique_and_cited(
        e,
        &[
            "Shining Blade of Heironeous",
            "Windwalker",
            "Exorcist of the Silver Flame",
            "Alchemist Savant",
            "Flayerspawn Psychic",
            "Ectopic Adept",
            "Quori Mindhunter",
            "Darkwood Stalker",
            "Mindspy",
            "Master Inquisitive",
        ],
        &wave13_feats,
    );
    for name in wave13_feats {
        let feat_entity = e
            .pack()
            .entities
            .iter()
            .find(|ent| ent.category == pcgen_core::EntityCategory::Feat && ent.name == name)
            .unwrap();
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
        for effect in &feat_entity.effects {
            if let pcgen_core::EffectAction::DefineVariable {
                name: variable,
                expression,
            } = &effect.action
            {
                if let Ok(expected) = expression.parse::<i32>() {
                    assert_eq!(
                        snap.variables.get(variable),
                        Some(&expected),
                        "{name}: {variable}"
                    );
                }
            }
        }
        if !["Illithid Skin", "Illithid Grapple", "Ectopic Form"].contains(&name) {
            // Illithid Skin (up to 3x), Illithid Grapple (up to 4x), and Ectopic Form are repeatable per Complete Psionic.
            assert!(
                e.feat_acquisition(&d, name, 20, true)
                    .iter()
                    .any(|p| p.status == pcgen_core::build::DecisionStatus::Failed),
                "{name}: not repeatable"
            );
        }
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
            let mut pack = e.pack().clone();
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
        assert!(e.apply_effects(&d).active_abilities.contains("track"));
        assert!(!c.feats.iter().any(|(_, name)| name == "Track"));
    }
    let c = MinMaxBuildCase::load("windwalker-darkwood-stalker").unwrap();
    assert!(e
        .apply_effects(&c.character(3))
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
