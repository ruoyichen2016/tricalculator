use pcgen_core::build::DecisionStatus;
use pcgen_core::class_play::{TriggerItem, TriggerKind, TriggerPower};
use pcgen_core::domain::SpellDefinition;
use pcgen_core::magic::{SpellProfile, SpellRange};
use pcgen_core::{RationalError, SpellPowerType};
use pcgen_engine::cases::{joker_case, shadow_pounce_case, warforged_umbral_case};
use pcgen_engine::item_casting::item_templates;
use pcgen_engine::minmax_cases::{MinMaxBuildCase, MinMaxCaseExpectations};
use pcgen_engine::spell_features::{deity_favor, spellguard_range};
use pcgen_engine::spell_saves::SpellSaveAdjustments;
use pcgen_engine::targeting::range_feet;
use pcgen_engine::{evaluate_class_formula, Engine, EngineError, EngineResult};
use std::collections::BTreeMap;

fn empty_engine() -> Engine {
    let (pack, _) = pcgen_ir::lower_records(Some("35e".into()), Vec::new(), &[]);
    Engine::new(pack)
}

fn engine_with_fireball() -> Engine {
    let (mut pack, _) = pcgen_ir::lower_records(Some("35e".into()), Vec::new(), &[]);
    let mut fireball = SpellDefinition::new("fireball", "Fireball");
    fireball.class_levels.insert("Wizard".into(), 3);
    pack.spells.insert("fireball".into(), fireball);
    Engine::new(pack)
}

#[test]
fn all_engine_error_variants_map_exhaustively_to_decision_status_and_display() {
    let matrix = [
        (
            EngineError::InvalidInput("bad id".into()),
            "invalid input: bad id",
            "bad id",
            DecisionStatus::Failed,
        ),
        (
            EngineError::MissingEvidence("missing history".into()),
            "missing evidence: missing history",
            "missing history",
            DecisionStatus::MissingEvidence,
        ),
        (
            EngineError::NeedsRuling("ambiguous overlap".into()),
            "needs ruling: ambiguous overlap",
            "ambiguous overlap",
            DecisionStatus::NeedsRuling,
        ),
        (
            EngineError::NotImplemented("Sanctum Spell".into()),
            "not implemented: Sanctum Spell",
            "Sanctum Spell",
            DecisionStatus::NotImplemented,
        ),
        (
            EngineError::RuleData("corrupt json".into()),
            "rule data error: corrupt json",
            "corrupt json",
            DecisionStatus::Failed,
        ),
        (
            EngineError::Formula("bad expr".into()),
            "formula error: bad expr",
            "bad expr",
            DecisionStatus::Failed,
        ),
        (
            EngineError::ArithmeticOverflow("save bonus".into()),
            "arithmetic overflow: save bonus",
            "save bonus",
            DecisionStatus::Failed,
        ),
        (
            EngineError::RuleFailure("prerequisite unmet".into()),
            "rule failure: prerequisite unmet",
            "prerequisite unmet",
            DecisionStatus::Failed,
        ),
    ];

    for (err, expected_display, expected_message, expected_status) in matrix {
        // Verify Display, inner message, and std::error::Error compatibility.
        let dyn_err: &dyn std::error::Error = &err;
        assert_eq!(dyn_err.to_string(), expected_display);
        assert_eq!(err.message(), expected_message);

        // Verify DecisionStatus mapping via method and From impls.
        assert_eq!(err.decision_status(), expected_status);
        assert_eq!(DecisionStatus::from(&err), expected_status);
        assert_eq!(DecisionStatus::from(err.clone()), expected_status);

        // Verify outcome and RuleDecision helpers.
        assert_eq!(
            err.to_decision_outcome(),
            (expected_status, expected_display.to_string())
        );
        let decision = err.to_rule_decision(5, "Audit Subject", Some("SRD".into()));
        assert_eq!(decision.level, 5);
        assert_eq!(decision.subject, "Audit Subject");
        assert_eq!(decision.status, expected_status);
        assert_eq!(decision.explanation, expected_display);
        assert_eq!(decision.source.as_deref(), Some("SRD"));
    }
}

#[test]
fn formula_and_rational_errors_and_string_bridge_interoperate_with_question_mark() {
    fn eval_unknown_var() -> EngineResult<i32> {
        let vars = BTreeMap::new();
        let value = evaluate_class_formula("UndefinedVar + 1", "Wizard", 5, 5, &vars)?;
        Ok(value)
    }

    let formula_err = eval_unknown_var().expect_err("unknown formula variable must fail");
    assert!(matches!(formula_err, EngineError::Formula(_)));
    assert_eq!(formula_err.decision_status(), DecisionStatus::Failed);
    assert!(formula_err.to_string().contains("UndefinedVar"));

    fn divide_by_zero() -> EngineResult<pcgen_core::Rational> {
        let r = pcgen_core::Rational::new(1, 0)?;
        Ok(r)
    }

    let rational_err = divide_by_zero().expect_err("zero denominator must fail");
    assert!(matches!(rational_err, EngineError::InvalidInput(_)));
    assert_eq!(rational_err.decision_status(), DecisionStatus::Failed);

    let overflow_err = EngineError::from(RationalError::Overflow);
    assert!(matches!(overflow_err, EngineError::ArithmeticOverflow(_)));
    assert_eq!(overflow_err.decision_status(), DecisionStatus::Failed);

    // Bridge EngineResult -> Result<_, String> seamlessly using `?`.
    fn legacy_wrapper() -> Result<i32, String> {
        let bonus = SpellSaveAdjustments {
            class_spell: i32::MAX,
            natures_lure: 1,
            ..Default::default()
        }
        .over_save_bonus()?;
        Ok(bonus)
    }

    let legacy_msg = legacy_wrapper().expect_err("legacy wrapper should capture overflow string");
    assert_eq!(
        legacy_msg,
        "arithmetic overflow: conditional spell save bonus"
    );

    // Explicit bridge from legacy String into EngineError.
    let bridged = EngineError::from_legacy("unmigrated rule violation");
    assert_eq!(
        bridged,
        EngineError::RuleFailure("unmigrated rule violation".into())
    );
    assert_eq!(bridged.decision_status(), DecisionStatus::Failed);
}

#[test]
fn spell_save_adjustments_over_save_bonus_returns_typed_overflow() {
    let ok = SpellSaveAdjustments {
        class_spell: 2,
        natures_lure: 4,
        courage: 1,
        devotion: 3,
        spirit_resistance: 5,
        familiar_resistance: 2,
        ..Default::default()
    };
    assert_eq!(ok.over_save_bonus(), Ok(2 + 4 + 3 + (5 - 2)));

    let overflow = SpellSaveAdjustments {
        psychic_aura: i32::MAX,
        arcane_resistance: 1,
        ..Default::default()
    };
    let err = overflow
        .over_save_bonus()
        .expect_err("stacked conditional bonuses overflowing i32 must return EngineError");
    assert!(matches!(err, EngineError::ArithmeticOverflow(_)));
    assert_eq!(err.decision_status(), DecisionStatus::Failed);
}

#[test]
fn targeting_range_feet_returns_typed_invalid_input_and_overflow() {
    assert_eq!(range_feet(SpellRange::Close, 6, 1, None), Ok(Some(40)));

    let neg = range_feet(SpellRange::Medium, -1, 1, None)
        .expect_err("negative caster level must fail with InvalidInput");
    assert!(matches!(neg, EngineError::InvalidInput(_)));
    assert_eq!(neg.decision_status(), DecisionStatus::Failed);

    let overflow = range_feet(SpellRange::Long, i32::MAX, u32::MAX, None)
        .expect_err("multiplied range exceeding u32::MAX must fail with ArithmeticOverflow");
    assert!(matches!(overflow, EngineError::ArithmeticOverflow(_)));
    assert_eq!(overflow.decision_status(), DecisionStatus::Failed);
}

#[test]
fn case_and_minmax_loaders_return_typed_engine_errors_for_missing_ids() {
    // Embedded case accessors succeed with typed EngineResult.
    assert!(!joker_case().expect("joker case").name.is_empty());
    assert!(!shadow_pounce_case()
        .expect("shadow-pounce case")
        .name
        .is_empty());
    assert!(!warforged_umbral_case()
        .expect("warforged-umbral case")
        .name
        .is_empty());
    assert!(!item_templates().expect("item templates").is_empty());

    let engine = empty_engine();
    assert!(!engine
        .native_power_definitions()
        .expect("native powers")
        .is_empty());
    assert!(!engine
        .native_divine_mind_power_definitions()
        .expect("divine mind native powers")
        .is_empty());

    let missing_build =
        MinMaxBuildCase::load("definitely-not-a-case").expect_err("missing MinMax case must fail");
    assert!(matches!(missing_build, EngineError::InvalidInput(_)));
    assert_eq!(missing_build.decision_status(), DecisionStatus::Failed);
    assert!(missing_build.to_string().contains("definitely-not-a-case"));

    let missing_exp = MinMaxCaseExpectations::load("definitely-not-a-case")
        .expect_err("missing MinMax expectations must fail");
    assert!(matches!(missing_exp, EngineError::InvalidInput(_)));
    assert_eq!(missing_exp.decision_status(), DecisionStatus::Failed);

    let missing_audit = engine
        .audit_minmax_case("definitely-not-a-case")
        .expect_err("missing MinMax audit must fail");
    assert!(matches!(missing_audit, EngineError::InvalidInput(_)));
    assert_eq!(missing_audit.decision_status(), DecisionStatus::Failed);

    let unknown_summary = engine
        .case_summary("definitely-not-a-case")
        .expect_err("unknown case_summary id must fail");
    assert!(matches!(unknown_summary, EngineError::InvalidInput(_)));
    assert_eq!(unknown_summary.decision_status(), DecisionStatus::Failed);
}

#[test]
fn trigger_item_validation_returns_typed_invalid_input_errors() {
    let engine = engine_with_fireball();

    // Valid wand of Fireball (3rd-level Wizard spell, 1 base charge, CL 5, 50 charges).
    let valid_wand = TriggerItem {
        kind: TriggerKind::Wand,
        caster_level: 5,
        casting_track: "Wizard".into(),
        charges: 50,
        powers: BTreeMap::from([(
            "fire".into(),
            TriggerPower {
                spell: "Fireball".into(),
                spell_list: "Wizard".into(),
                base_charges: 1,
                heightened_level: None,
            },
        )]),
    };
    assert_eq!(engine.validate_trigger_item(&valid_wand), Ok(()));

    // Empty powers rejected as InvalidInput.
    let mut empty = valid_wand.clone();
    empty.powers.clear();
    let err = engine
        .validate_trigger_item(&empty)
        .expect_err("wand without powers must fail");
    assert!(matches!(err, EngineError::InvalidInput(_)));
    assert_eq!(err.decision_status(), DecisionStatus::Failed);

    // Unknown spell rejected as InvalidInput.
    let mut unknown_spell = valid_wand.clone();
    unknown_spell.powers.get_mut("fire").unwrap().spell = "Nonexistent Spell".into();
    let err = engine
        .validate_trigger_item(&unknown_spell)
        .expect_err("unknown spell must fail");
    assert!(matches!(err, EngineError::InvalidInput(_)));
    assert_eq!(err.decision_status(), DecisionStatus::Failed);

    // Invalid Heighten level (> 4 for a wand) rejected as InvalidInput.
    let mut bad_heighten = valid_wand;
    bad_heighten
        .powers
        .get_mut("fire")
        .unwrap()
        .heightened_level = Some(5);
    let err = engine
        .validate_trigger_item(&bad_heighten)
        .expect_err("heightened wand spell above level 4 must fail");
    assert!(matches!(err, EngineError::InvalidInput(_)));
    assert_eq!(err.decision_status(), DecisionStatus::Failed);
}

#[test]
fn spell_features_return_typed_rule_failure_invalid_input_and_needs_ruling() {
    let defensive_personal = SpellProfile {
        range: SpellRange::Personal,
        spellguard_defensive: true,
        ..Default::default()
    };
    assert_eq!(
        spellguard_range(4, SpellPowerType::Arcane, &defensive_personal),
        Ok(SpellRange::Touch)
    );

    let divine_err = spellguard_range(4, SpellPowerType::Divine, &defensive_personal)
        .expect_err("divine spell cannot convert via Spellguard");
    assert!(matches!(divine_err, EngineError::RuleFailure(_)));
    assert_eq!(divine_err.decision_status(), DecisionStatus::Failed);

    let bad_level = deity_favor(4, true, "Favored Soul", 10, 1, 1, 0, 0)
        .expect_err("spell level 10 is out of range");
    assert!(matches!(bad_level, EngineError::InvalidInput(_)));
    assert_eq!(bad_level.decision_status(), DecisionStatus::Failed);

    let ambiguous = deity_favor(4, true, "Favored Soul", 4, 1, 1, 12, 99)
        .expect_err("equal temp HP with mismatched durations requires ruling");
    assert!(matches!(ambiguous, EngineError::NeedsRuling(_)));
    assert_eq!(ambiguous.decision_status(), DecisionStatus::NeedsRuling);
}
