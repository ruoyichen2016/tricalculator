use super::{
    profiles::validate_defense_bounds,
    recording::{compute_recurring_rounds, derive_undead_immunity},
    resistance::validate_defense_d20_rolls,
};
use crate::EngineError;
use pcgen_core::{
    class_play::{DefenseRequest, SpellDefenses},
    domain::SpellDefinition,
    magic::{SaveEffect, SaveKind, SpellDefenseRule, SpellRule},
};

#[test]
fn recurring_rounds_handles_metamagic_formulas_and_error_kinds() {
    assert_eq!(compute_recurring_rounds(None, 5, &[]), Ok(1));
    assert_eq!(
        compute_recurring_rounds(Some("floor(CASTERLEVEL / 3) + 1"), 6, &[]),
        Ok(3)
    );
    assert_eq!(
        compute_recurring_rounds(Some("floor(CASTERLEVEL / 3) + 1"), 6, &[SpellRule::Extend]),
        Ok(6)
    );
    assert_eq!(
        compute_recurring_rounds(
            Some("floor(CASTERLEVEL / 3) + 1"),
            6,
            &[SpellRule::Persistent]
        ),
        Ok(14400)
    );

    assert!(matches!(
        compute_recurring_rounds(Some("1 + * 2"), 6, &[]),
        Err(EngineError::Formula(_))
    ));
    assert!(matches!(
        compute_recurring_rounds(Some("0"), 6, &[]),
        Err(EngineError::InvalidInput(_))
    ));
    assert!(matches!(
        compute_recurring_rounds(Some("CASTERLEVEL"), i32::MAX, &[SpellRule::Extend]),
        Err(EngineError::ArithmeticOverflow(_))
    ));
}

#[test]
fn undead_immunity_classifies_school_descriptors_and_fortitude_object_rule() {
    let mut charm = SpellDefinition::new("charm", "Charm Person");
    charm.school = "Enchantment".into();
    assert_eq!(derive_undead_immunity(&charm), Some(true));

    let mut death = SpellDefinition::new("slay", "Slay Living");
    death.school = "Necromancy".into();
    death.descriptors.push("Death".into());
    assert_eq!(derive_undead_immunity(&death), Some(true));

    let mut fort_unknown = SpellDefinition::new("disintegrate", "Disintegrate");
    fort_unknown.school = "Transmutation".into();
    fort_unknown.profile.defense = Some(SpellDefenseRule {
        save: SaveKind::Fortitude,
        on_save: SaveEffect::Partial,
        harmless: false,
        spell_resistance: true,
    });
    assert_eq!(derive_undead_immunity(&fort_unknown), None);

    fort_unknown.profile.affects_objects = Some(true);
    assert_eq!(derive_undead_immunity(&fort_unknown), Some(false));

    fort_unknown.profile.affects_objects = Some(false);
    assert_eq!(derive_undead_immunity(&fort_unknown), Some(true));

    let mut fireball = SpellDefinition::new("fireball", "Fireball");
    fireball.school = "Evocation".into();
    assert_eq!(derive_undead_immunity(&fireball), Some(false));
}

#[test]
fn defense_bounds_and_d20_validation_return_invalid_input() {
    let valid = SpellDefenses {
        fortitude: -10000,
        reflex: 0,
        will: 10000,
        spell_resistance: 10000,
    };
    assert_eq!(validate_defense_bounds(&valid), Ok(()));

    for bad in [
        SpellDefenses {
            fortitude: 10001,
            ..valid.clone()
        },
        SpellDefenses {
            reflex: -10001,
            ..valid.clone()
        },
        SpellDefenses {
            will: 10001,
            ..valid.clone()
        },
        SpellDefenses {
            spell_resistance: 10001,
            ..valid
        },
    ] {
        assert!(matches!(
            validate_defense_bounds(&bad),
            Err(EngineError::InvalidInput(_))
        ));
    }

    let ok_req = DefenseRequest {
        sr_roll: Some(1),
        save_roll: Some(20),
        massive_roll: Some(10),
        ..Default::default()
    };
    assert_eq!(validate_defense_d20_rolls(&ok_req), Ok(()));

    for bad_req in [
        DefenseRequest {
            sr_roll: Some(0),
            ..Default::default()
        },
        DefenseRequest {
            save_roll: Some(21),
            ..Default::default()
        },
        DefenseRequest {
            massive_roll: Some(0),
            ..Default::default()
        },
    ] {
        assert!(matches!(
            validate_defense_d20_rolls(&bad_req),
            Err(EngineError::InvalidInput(_))
        ));
    }
}

#[test]
fn spell_damage_pipeline_enforces_orthogonal_empower_maximize_and_defenses() {
    use crate::mechanism_vm::damage_pipeline::{
        DamagePipelineRequest, RawDamageComponent, SaveMitigationInput, TargetHpState,
    };
    use crate::{CharacterDraft, Engine};
    use pcgen_core::abstract_values::DiceTerm;
    use pcgen_core::mechanisms::{DamageKindTag, SaveDamageEffect};
    use pcgen_core::rule_lens::{DrClosureLens, HorizonLens};
    use pcgen_core::CompiledRulePack;
    use std::collections::{BTreeMap, BTreeSet};

    let engine = Engine::new(CompiledRulePack::default());
    let draft = CharacterDraft {
        horizon_lens: Some(HorizonLens::pf1_core()),
        ..Default::default()
    };

    // 2d8 + 10 with roll=10: Maximize = 26, Empower bonus = floor((10 + 10) / 2) = 10 -> 36.
    let dice = DiceTerm::new(2, 8, 10);
    assert_eq!(
        engine.resolve_spell_dice_empower_maximize(
            dice,
            10,
            &[SpellRule::Empower, SpellRule::Maximize]
        ),
        36
    );
    assert_eq!(
        engine.resolve_spell_dice_empower_maximize(dice, 10, &[SpellRule::Maximize]),
        26
    );
    assert_eq!(
        engine.resolve_spell_dice_empower_maximize(dice, 10, &[SpellRule::Empower]),
        30
    );

    let req = DamagePipelineRequest {
        components: vec![RawDamageComponent {
            label: "Empowered Maximized Fireball".to_string(),
            dice,
            rolled_dice_sum: 10,
            empowered: true,
            maximized: true,
            kind: DamageKindTag::Fire,
            bypass_traits: BTreeSet::new(),
            weapon_enhancement: 0,
            dr_closure: DrClosureLens::Dnd35Strict,
        }],
        save: Some(SaveMitigationInput {
            saved: true,
            effect: SaveDamageEffect::Half,
        }),
        vulnerabilities: BTreeSet::from([DamageKindTag::Fire]),
        immunities: BTreeSet::new(),
        absorb_pools: BTreeMap::from([(DamageKindTag::Fire, 10)]),
        dr_entries: Vec::new(),
        energy_resistances: BTreeMap::from([(DamageKindTag::Fire, 5)]),
        splits: Vec::new(),
        target_hp: TargetHpState {
            max_hp: 50,
            current_hp: 40,
            current_temp_hp: 4,
            con_score: 14,
            rage_hp_mode: None,
        },
    };
    let report = match engine.resolve_spell_damage_pipeline_for_draft(&draft, &req) {
        Ok(r) => r,
        Err(err) => panic!("spell damage pipeline failed: {err}"),
    };
    // Raw 36 -> Save(half) 18 -> Vuln(x1.5) 27 -> Absorb(10) 17 -> Resist(5) 12 -> TempHP(4) + Lethal(8)
    assert_eq!(report.component_traces[0].stage_1_raw, 36);
    assert_eq!(report.component_traces[0].stage_2_after_save, 18);
    assert_eq!(report.component_traces[0].stage_3_after_vulnerability, 27);
    assert_eq!(report.component_traces[0].stage_4_after_immunity_absorb, 17);
    assert_eq!(report.component_traces[0].stage_5_after_dr_resist, 12);
    assert_eq!(report.temp_hp_absorbed, 4);
    assert_eq!(report.lethal_hp_applied, 8);
    assert_eq!(report.resulting_hp.current_hp, 32);
}

#[test]
fn spell_defenses_ledger_tracks_absorption_pools_and_active_wards() {
    use super::ledger::{
        active_energy_absorption_pools, consume_energy_absorption_pool, end_spell_ward_in_ledger,
        is_spell_ward_active_in_ledger, record_spell_ward_in_ledger,
        register_energy_absorption_pool, sync_spell_defenses_to_ledger, SpellWardKind,
    };
    use crate::mechanism_vm::damage_pipeline::{
        DamagePipelineRequest, RawDamageComponent, TargetHpState,
    };
    use crate::{CharacterDraft, Engine};
    use pcgen_core::{
        abstract_values::DiceTerm,
        class_play::ClassPlay,
        encounter_ledger::EncounterLedger,
        mechanisms::{ActorId, DamageKindTag},
        rule_lens::DrClosureLens,
        CompiledRulePack,
    };
    use std::collections::{BTreeMap, BTreeSet};

    let mut ledger = EncounterLedger::default();
    let actor = ActorId::new("self");

    // Register Protection from Energy (Fire 60) and Shield ward on EncounterLedger.
    assert!(register_energy_absorption_pool(&mut ledger, &actor, DamageKindTag::Fire, 60).is_ok());
    assert_eq!(
        active_energy_absorption_pools(&ledger, &actor).get(&DamageKindTag::Fire),
        Some(&60)
    );
    assert!(
        record_spell_ward_in_ledger(&mut ledger, &actor, SpellWardKind::Shield, None, Some(5))
            .is_ok()
    );
    assert!(is_spell_ward_active_in_ledger(
        &ledger,
        &actor,
        SpellWardKind::Shield
    ));

    // Direct pool consumption deducts cleanly and clamps to remaining capacity.
    let (absorbed, remaining_dmg, pool_rem) =
        match consume_energy_absorption_pool(&mut ledger, &actor, DamageKindTag::Fire, 25) {
            Ok(tuple) => tuple,
            Err(err) => panic!("absorption spend failed: {err}"),
        };
    assert_eq!(absorbed, 25);
    assert_eq!(remaining_dmg, 0);
    assert_eq!(pool_rem, 35);
    assert_eq!(
        active_energy_absorption_pools(&ledger, &actor).get(&DamageKindTag::Fire),
        Some(&35)
    );

    // Damage pipeline reads canonical absorption pools from EncounterLedger and deducts absorbed amount.
    let engine = Engine::new(CompiledRulePack::default());
    let mut draft = CharacterDraft {
        encounter_ledger: ledger,
        ..Default::default()
    };
    let req = DamagePipelineRequest {
        components: vec![RawDamageComponent {
            label: "Fireball".into(),
            dice: DiceTerm::new(10, 6, 0),
            rolled_dice_sum: 20,
            empowered: false,
            maximized: false,
            kind: DamageKindTag::Fire,
            bypass_traits: BTreeSet::new(),
            weapon_enhancement: 0,
            dr_closure: DrClosureLens::Dnd35Strict,
        }],
        save: None,
        vulnerabilities: BTreeSet::new(),
        immunities: BTreeSet::new(),
        absorb_pools: BTreeMap::new(),
        dr_entries: Vec::new(),
        energy_resistances: BTreeMap::new(),
        splits: Vec::new(),
        target_hp: TargetHpState {
            max_hp: 40,
            current_hp: 40,
            current_temp_hp: 0,
            con_score: 12,
            rage_hp_mode: None,
        },
    };
    let outcome = match engine.apply_spell_damage_pipeline(&draft, &actor, &req) {
        Ok(out) => out,
        Err(err) => panic!("ledger-backed spell damage pipeline failed: {err}"),
    };
    assert_eq!(outcome.report.component_traces[0].absorbed_amount, 20);
    assert_eq!(outcome.report.lethal_hp_applied, 0);
    assert!(outcome.play.ledger.is_some());
    outcome.play.apply_to(&mut draft);
    assert_eq!(
        active_energy_absorption_pools(&draft.encounter_ledger, &actor).get(&DamageKindTag::Fire),
        Some(&15)
    );

    // Ceasing the Shield ward updates EncounterLedger immediately.
    let mut ward_ledger = draft.encounter_ledger;
    assert!(end_spell_ward_in_ledger(&mut ward_ledger, &actor, SpellWardKind::Shield).is_ok());
    assert!(!is_spell_ward_active_in_ledger(
        &ward_ledger,
        &actor,
        SpellWardKind::Shield
    ));

    // Syncing a ClassPlay with active Aura of Unluck projects wards onto ledger.
    let mut play = ClassPlay::default();
    play.scene.encounter.seconds = 12;
    ward_ledger.set_hexblade_unluck_until(Some(24));
    assert!(sync_spell_defenses_to_ledger(&play, &mut ward_ledger).is_ok());
    assert!(is_spell_ward_active_in_ledger(
        &ward_ledger,
        &actor,
        SpellWardKind::AuraOfUnluck
    ));
}
