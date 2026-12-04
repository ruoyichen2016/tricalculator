use crate::{assert_wave_entities_unique_and_cited, character, engine};
use pcgen_engine_cases::EngineCasesExt;

#[test]
fn wave10_build_values_and_historical_entries() {
    use pcgen_core::build::DecisionStatus;
    use pcgen_engine_cases::minmax_cases::MinMaxBuildCase;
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
        let tracks = pcgen_engine::magic::casting_levels(e.pack(), &d, &mut errors);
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
        let tracks = pcgen_engine::magic::casting_levels(e.pack(), &d, &mut errors);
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
        let tracks = pcgen_engine::magic::casting_levels(e.pack(), &d, &mut errors);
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
        "Hammer of Moradin",
        "Frostrager",
        "Totem Rager",
        "Order of the Bow Initiate",
        "Cragtop Archer",
        "Nightsong Enforcer",
        "Exemplar",
    ] {
        assert!(
            e.pack().classes[class].level_spellcaster_advance.is_empty(),
            "{class}"
        );
    }
}

#[test]
fn wave10_sources_grants_essentia_and_entry_boundaries() {
    use pcgen_engine_cases::minmax_cases::MinMaxBuildCase;
    let e = engine();
    assert_wave_entities_unique_and_cited(
        e,
        &[
            "Shadow Adept",
            "Wyrm Wizard",
            "Stormlord",
            "Hammer of Moradin",
            "Frostrager",
            "Totem Rager",
            "Order of the Bow Initiate",
            "Cragtop Archer",
            "Nightsong Enforcer",
            "Exemplar",
        ],
        &[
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
        ],
    );
    let case = MinMaxBuildCase::load("shadow-adept-wyrm-wizard").unwrap();
    for level in [5, 6] {
        let d = case.character(level);
        let state = e.apply_effects(&d);
        for feat in ["Insidious Magic", "Pernicious Magic", "Tenacious Magic"] {
            let entity = e
                .pack()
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
fn all_seventy_eight_minmax_reports_and_recorded_history_frames_remain_auditable() {
    use pcgen_core::build::{Acquisition, BuildEvent, BuildHistory};
    use pcgen_engine_cases::minmax_cases::MinMaxBuildCase;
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
fn wave11_build_values_and_historical_entries() {
    use pcgen_core::build::DecisionStatus;
    use pcgen_engine_cases::minmax_cases::MinMaxBuildCase;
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
        let tracks = pcgen_engine::magic::casting_levels(e.pack(), &d, &mut errors);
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
        let tracks = pcgen_engine::magic::casting_levels(e.pack(), &d, &mut errors);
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
        let tracks = pcgen_engine::magic::casting_levels(e.pack(), &d, &mut errors);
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
        let tracks = pcgen_engine::magic::casting_levels(e.pack(), &d, &mut errors);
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
        let tracks = pcgen_engine::magic::casting_levels(e.pack(), &d, &mut errors);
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
        assert_eq!(snap.base_attack_bonus, 10, "blood-magus-skin-acolyte");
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
        let tracks = pcgen_engine::magic::casting_levels(e.pack(), &d, &mut errors);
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
    for class in ["Ironsoul Forgemaster", "Tattooed Monk", "Cavalier"] {
        assert!(
            e.pack().classes[class].level_spellcaster_advance.is_empty(),
            "{class}"
        );
    }
}

#[test]
fn wave11_sources_essentia_and_prerequisite_boundaries() {
    use pcgen_engine_cases::minmax_cases::MinMaxBuildCase;
    let e = engine();
    let wave11_feats = [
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
    ];
    assert_wave_entities_unique_and_cited(
        e,
        &[
            "Ironsoul Forgemaster",
            "Sapphire Hierarch",
            "Soulcaster",
            "Sacred Fist",
            "Tattooed Monk",
            "Knight Phantom",
            "Hospitaler",
            "Cavalier",
            "Blood Magus",
            "Acolyte of the Skin",
        ],
        &wave11_feats,
    );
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
    let grants = e.apply_effects(&early);
    let stunning = e
        .pack()
        .entities
        .iter()
        .find(|entity| entity.name == "Stunning Fist")
        .unwrap();
    assert!(grants.active_abilities.contains(&stunning.id.key));
    for name in wave11_feats {
        let feat_entity = e
            .pack()
            .entities
            .iter()
            .find(|ent| ent.category == pcgen_core::EntityCategory::Feat && ent.name == name)
            .unwrap();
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
        for effect in &feat_entity.effects {
            if let pcgen_core::EffectAction::DefineVariable {
                name: variable,
                expression,
            } = &effect.action
            {
                if let Ok(expected) = expression.parse::<i32>() {
                    assert_eq!(
                        snapshot.variables.get(variable),
                        Some(&expected),
                        "{name}: {variable}"
                    );
                }
            }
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
