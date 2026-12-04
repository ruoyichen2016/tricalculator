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

    let formula_err = compute_recurring_rounds(Some("1 + * 2"), 6, &[])
        .expect_err("malformed recurring formula must fail");
    assert!(matches!(formula_err, EngineError::Formula(_)));

    let invalid_err =
        compute_recurring_rounds(Some("0"), 6, &[]).expect_err("zero recurring rounds must fail");
    assert!(matches!(invalid_err, EngineError::InvalidInput(_)));

    let overflow_err =
        compute_recurring_rounds(Some("CASTERLEVEL"), i32::MAX, &[SpellRule::Extend])
            .expect_err("extended duration overflow must fail");
    assert!(matches!(overflow_err, EngineError::ArithmeticOverflow(_)));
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
