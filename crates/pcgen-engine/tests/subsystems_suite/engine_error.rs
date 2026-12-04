use pcgen_core::build::DecisionStatus;
use pcgen_core::class_play::{
    AirMode, AirRequest, AirTarget, ControlEvent, ControlledSpell, DomainLevelRuling,
    SpellController, TapestryState, TriggerItem, TriggerKind, TriggerPower,
};
use pcgen_core::domain::{ClassDefinition, SpellDefinition};
use pcgen_core::magic::{
    ArmorContext, ArmorWeight, CastRequest, ShieldWeight, SpellCastingTime, SpellProfile,
    SpellRange, SpellRule,
};
use pcgen_core::{AdvancementFrame, CastingType, DraftSpell, RationalError, SpellPowerType};
use pcgen_engine::item_casting::item_templates;
use pcgen_engine::spell_features::{deity_favor, spellguard_range, DeityFavorRequest};
use pcgen_engine::spell_saves::SpellSaveAdjustments;
use pcgen_engine::targeting::range_feet;
use pcgen_engine::{evaluate_class_formula, CharacterDraft, Engine, EngineError, EngineResult};
use pcgen_engine_cases::cases::{joker_case, shadow_pounce_case, warforged_umbral_case};
use pcgen_engine_cases::minmax_cases::{MinMaxBuildCase, MinMaxCaseExpectations};
use pcgen_engine_cases::EngineCasesExt;
use pcgen_test_support::official_engine;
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

    let bad_level = deity_favor(DeityFavorRequest {
        actual_class_level: 4,
        selected: true,
        spell_class: "Favored Soul",
        spell_level: 10,
        affected_allies: 1,
        chosen_allies: 1,
        spell_temporary_hp: 0,
        spell_duration_rounds: 0,
    })
    .expect_err("spell level 10 is out of range");
    assert!(matches!(bad_level, EngineError::InvalidInput(_)));
    assert_eq!(bad_level.decision_status(), DecisionStatus::Failed);

    let ambiguous = deity_favor(DeityFavorRequest {
        actual_class_level: 4,
        selected: true,
        spell_class: "Favored Soul",
        spell_level: 4,
        affected_allies: 1,
        chosen_allies: 1,
        spell_temporary_hp: 12,
        spell_duration_rounds: 99,
    })
    .expect_err("equal temp HP with mismatched durations requires ruling");
    assert!(matches!(ambiguous, EngineError::NeedsRuling(_)));
    assert_eq!(ambiguous.decision_status(), DecisionStatus::NeedsRuling);
}

fn default_stats(cha: i32, int: i32, wis: i32) -> BTreeMap<String, i32> {
    BTreeMap::from([
        ("STR".into(), 10),
        ("DEX".into(), 12),
        ("CON".into(), 12),
        ("INT".into(), int),
        ("WIS".into(), wis),
        ("CHA".into(), cha),
    ])
}

fn synthetic_caster_engine(
    casting_time: Option<SpellCastingTime>,
    xp_cost: Option<u32>,
    somatic: Option<bool>,
) -> (Engine, CharacterDraft) {
    let mut pack = official_engine().pack().clone();

    let mut broken = ClassDefinition::new("BrokenCaster", "BrokenCaster");
    broken.hit_die = "d4".into();
    broken.spellcasting_ability = Some("CHA".into());
    broken.spell_power = SpellPowerType::Arcane;
    broken.casting_type = CastingType::Spontaneous;
    broken.spell_slots.insert(1, vec![]);
    pack.classes.insert("BrokenCaster".into(), broken);

    let mut bolt = SpellDefinition::new("synthetic_probe_bolt", "Synthetic Probe Bolt");
    bolt.class_levels.insert("Sorcerer".into(), 1);
    bolt.profile = SpellProfile {
        range: SpellRange::Close,
        casting_time,
        xp_cost,
        material_cost_gp: Some(0),
        somatic,
        verbal: Some(true),
        ..Default::default()
    };
    pack.spells.insert("synthetic_probe_bolt".into(), bolt);

    let mut draft = CharacterDraft {
        race_id: "Human".into(),
        alignment: "NG".into(),
        stats: default_stats(16, 12, 10),
        ..Default::default()
    };
    draft
        .advancement
        .push(AdvancementFrame::single(1, "Sorcerer", 1, 4, 0));
    draft.spells.push(DraftSpell {
        name: "Synthetic Probe Bolt".into(),
        level: 1,
        class_id: Some("Sorcerer".into()),
        times_memorized: 0,
        book: None,
    });
    (Engine::new(pack), draft)
}

#[test]
fn magic_catalog_preview_and_entry_return_typed_engine_errors() {
    let (synth, mut draft) =
        synthetic_caster_engine(Some(SpellCastingTime::Standard), Some(0), None);

    // spell_catalog_checked: unknown class -> InvalidInput.
    let unknown_class = synth
        .spell_catalog_checked(&draft, "NoSuchClass")
        .expect_err("unknown casting class must fail");
    assert!(matches!(unknown_class, EngineError::InvalidInput(_)));
    assert_eq!(unknown_class.decision_status(), DecisionStatus::Failed);

    // spell_catalog_checked: unacquired track -> RuleFailure.
    let unacquired = synth
        .spell_catalog_checked(&draft, "BrokenCaster")
        .expect_err("unacquired track must fail");
    assert!(matches!(unacquired, EngineError::RuleFailure(_)));
    assert_eq!(unacquired.decision_status(), DecisionStatus::Failed);

    // spell_catalog_checked: empty spell-slot row -> RuleData.
    let mut broken_draft = CharacterDraft {
        stats: default_stats(16, 12, 10),
        ..Default::default()
    };
    broken_draft
        .advancement
        .push(AdvancementFrame::single(1, "BrokenCaster", 1, 4, 0));
    let empty_table = synth
        .spell_catalog_checked(&broken_draft, "BrokenCaster")
        .expect_err("empty spell-slot progression must fail as RuleData");
    assert!(matches!(empty_table, EngineError::RuleData(_)));
    assert_eq!(empty_table.decision_status(), DecisionStatus::Failed);

    // cast_preview: invalid armor failure percent (> 100) -> InvalidInput.
    let bad_armor_req = CastRequest {
        class_id: "Sorcerer".into(),
        spell: "Synthetic Probe Bolt".into(),
        armor: Some(ArmorContext {
            armor: ArmorWeight::Light,
            armor_failure: 120,
            shield: ShieldWeight::None,
            shield_failure: 0,
        }),
        ..Default::default()
    };
    let bad_armor = synth
        .cast_preview(&draft, &bad_armor_req)
        .expect_err("armor failure > 100 must fail");
    assert!(
        matches!(bad_armor, EngineError::InvalidInput(_)),
        "expected InvalidInput, got {bad_armor:?}"
    );
    assert_eq!(bad_armor.decision_status(), DecisionStatus::Failed);

    // cast_preview: missing somatic component profile with explicit armor -> MissingEvidence.
    let missing_somatic_req = CastRequest {
        class_id: "Sorcerer".into(),
        spell: "Synthetic Probe Bolt".into(),
        armor: Some(ArmorContext {
            armor: ArmorWeight::Light,
            armor_failure: 10,
            shield: ShieldWeight::None,
            shield_failure: 0,
        }),
        ..Default::default()
    };
    let missing_somatic = synth
        .cast_preview(&draft, &missing_somatic_req)
        .expect_err("unknown somatic component data must fail as MissingEvidence");
    assert!(matches!(missing_somatic, EngineError::MissingEvidence(_)));
    assert_eq!(
        missing_somatic.decision_status(),
        DecisionStatus::MissingEvidence
    );

    // cast_preview: Earth Spell + Versatile Spellcaster without virtual-slot ruling -> NeedsRuling.
    let official = official_engine();
    let mut earth_caster = CharacterDraft {
        race_id: "Human".into(),
        alignment: "NG".into(),
        stats: BTreeMap::from([
            ("STR".into(), 10),
            ("DEX".into(), 12),
            ("CON".into(), 14),
            ("INT".into(), 12),
            ("WIS".into(), 14),
            ("CHA".into(), 18),
        ]),
        ..Default::default()
    };
    for lvl in 1..=6 {
        earth_caster
            .advancement
            .push(AdvancementFrame::single(lvl, "Sorcerer", lvl, 4, 0));
    }
    earth_caster.spells.push(DraftSpell {
        name: "Shield".into(),
        level: 1,
        class_id: Some("Sorcerer".into()),
        times_memorized: 0,
        book: None,
    });
    for feat in [
        "Heighten Spell",
        "Earth Sense",
        "Earth Spell",
        "Versatile Spellcaster",
    ] {
        earth_caster.abilities.push(("FEAT".into(), feat.into()));
    }
    let earth_req = CastRequest {
        class_id: "Sorcerer".into(),
        spell: "Shield".into(),
        heighten_to: Some(2),
        earth: true,
        versatile: true,
        on_stone_or_unworked_earth: true,
        earth_uses_virtual_slot: false,
        ..Default::default()
    };
    let ruling_err = official
        .cast_preview(&earth_caster, &earth_req)
        .expect_err("Earth + Versatile without explicit virtual-slot ruling must require ruling");
    assert!(
        matches!(ruling_err, EngineError::NeedsRuling(_)),
        "expected NeedsRuling, got {ruling_err:?}"
    );
    assert_eq!(ruling_err.decision_status(), DecisionStatus::NeedsRuling);

    // cast_preview: duplicate metamagic feat -> InvalidInput.
    let mut still_caster = earth_caster.clone();
    still_caster.abilities = vec![("FEAT".into(), "Still Spell".into())];
    let dup_meta = official
        .cast_preview(
            &still_caster,
            &CastRequest {
                class_id: "Sorcerer".into(),
                spell: "Shield".into(),
                metamagic: vec![SpellRule::Still, SpellRule::Still],
                ..Default::default()
            },
        )
        .expect_err("duplicate metamagic feat must fail");
    assert!(matches!(dup_meta, EngineError::InvalidInput(_)));
    assert_eq!(dup_meta.decision_status(), DecisionStatus::Failed);

    // class_entry: already possessing target class -> InvalidInput.
    let already_taken = official
        .class_entry(&earth_caster, "Sorcerer", None)
        .expect_err("entry check for already-acquired class must fail");
    assert!(matches!(already_taken, EngineError::InvalidInput(_)));
    assert_eq!(already_taken.decision_status(), DecisionStatus::Failed);

    // class_entry: class with no native entry model -> NotImplemented.
    let no_model = official
        .class_entry(&earth_caster, "DefinitelyNotANativePrestigeClass", None)
        .expect_err("unknown entry model must fail as NotImplemented");
    assert!(matches!(no_model, EngineError::NotImplemented(_)));
    assert_eq!(no_model.decision_status(), DecisionStatus::NotImplemented);

    // cast_preview: casting while raging -> RuleFailure.
    draft.class_play.scene.encounter.rage = Some(pcgen_core::class_play::RageState {
        remaining_seconds: 30,
        ability_bonus: 4,
        will_bonus: 2,
        hp_bonus: 2,
        tireless: false,
    });
    let raging_err = synth
        .cast_preview(
            &draft,
            &CastRequest {
                class_id: "Sorcerer".into(),
                spell: "Synthetic Probe Bolt".into(),
                ..Default::default()
            },
        )
        .expect_err("raging caster cannot cast spells");
    assert!(matches!(raging_err, EngineError::RuleFailure(_)));
    assert_eq!(raging_err.decision_status(), DecisionStatus::Failed);
}

#[test]
fn execution_plan_cast_execute_cast_and_prepare_spell_return_typed_engine_errors() {
    let engine = official_engine();
    let mut sorcerer = CharacterDraft {
        stats: default_stats(18, 14, 12),
        ..Default::default()
    };
    for lvl in 1..=4 {
        sorcerer
            .advancement
            .push(AdvancementFrame::single(lvl, "Sorcerer", lvl, 4, 0));
    }
    sorcerer.spells.push(DraftSpell {
        name: "Shield".into(),
        level: 1,
        class_id: Some("Sorcerer".into()),
        times_memorized: 0,
        book: None,
    });
    let cast = CastRequest {
        class_id: "Sorcerer".into(),
        spell: "Shield".into(),
        ..Default::default()
    };

    // Valid plan_cast + execute_cast succeed with EngineResult.
    let plan = engine
        .plan_cast(&sorcerer, &cast)
        .expect("valid cast plan should succeed");
    assert_eq!(plan.revision, 0);
    let committed = engine
        .execute_cast(&sorcerer, &cast, 0)
        .expect("matching revision should commit");
    assert!(committed.success);

    // Stale revision on execute_cast -> RuleFailure.
    let stale = engine
        .execute_cast(&sorcerer, &cast, 99)
        .expect_err("stale revision must fail");
    assert!(matches!(stale, EngineError::RuleFailure(_)));
    assert_eq!(stale.decision_status(), DecisionStatus::Failed);

    // Unknown class on plan_cast -> InvalidInput.
    let bad_plan = engine
        .plan_cast(
            &sorcerer,
            &CastRequest {
                class_id: "BogusClass".into(),
                spell: "Shield".into(),
                ..Default::default()
            },
        )
        .expect_err("unknown class in plan_cast must fail");
    assert!(matches!(bad_plan, EngineError::InvalidInput(_)));
    assert_eq!(bad_plan.decision_status(), DecisionStatus::Failed);

    // prepare_spell: unknown track -> InvalidInput.
    let bad_track = engine
        .prepare_spell(&sorcerer, "NoSuchTrack", "Shield", 1)
        .expect_err("unknown preparation track must fail");
    assert!(matches!(bad_track, EngineError::InvalidInput(_)));
    assert_eq!(bad_track.decision_status(), DecisionStatus::Failed);

    // prepare_spell: spontaneous track -> RuleFailure.
    let spontaneous = engine
        .prepare_spell(&sorcerer, "Sorcerer", "Shield", 1)
        .expect_err("spontaneous track cannot prepare spells");
    assert!(matches!(spontaneous, EngineError::RuleFailure(_)));
    assert_eq!(spontaneous.decision_status(), DecisionStatus::Failed);

    // prepare_spell: revision u64::MAX -> ArithmeticOverflow.
    let mut wizard = CharacterDraft {
        stats: default_stats(10, 18, 12),
        ..Default::default()
    };
    wizard
        .advancement
        .push(AdvancementFrame::single(1, "Wizard", 1, 4, 0));
    wizard.spells.push(DraftSpell {
        name: "Shield".into(),
        level: 1,
        class_id: Some("Wizard".into()),
        times_memorized: 0,
        book: None,
    });
    wizard.class_play.revision = u64::MAX;
    let rev_overflow = engine
        .prepare_spell(&wizard, "Wizard", "Shield", 1)
        .expect_err("u64::MAX revision must overflow");
    assert!(matches!(rev_overflow, EngineError::ArithmeticOverflow(_)));
    assert_eq!(rev_overflow.decision_status(), DecisionStatus::Failed);
}

#[test]
fn class_play_air_and_spell_control_return_typed_engine_errors() {
    let engine = official_engine();
    let mut draft = CharacterDraft {
        id: "caster".into(),
        name: "Caster".into(),
        race_id: "Human".into(),
        alignment: "NG".into(),
        stats: default_stats(16, 12, 12),
        ..Default::default()
    };
    for lvl in 1..=6 {
        draft
            .advancement
            .push(AdvancementFrame::single(lvl, "Warmage", lvl, 4, 0));
    }

    // air_pool_checked without Air domain -> RuleFailure.
    let no_air = engine
        .air_pool_checked(&draft)
        .expect_err("character without Air domain must fail");
    assert!(matches!(no_air, EngineError::RuleFailure(_)));
    assert_eq!(no_air.decision_status(), DecisionStatus::Failed);

    // Non-Cleric with Rainbow Servant 4 (Air domain granted independently, no Cleric levels)
    // -> air_attempt_checked returns NeedsRuling.
    for lvl in 1..=4 {
        let mut frame = AdvancementFrame::single(6 + lvl, "Rainbow Servant", lvl, 3, 0);
        frame.lanes[0].advances.push("Warmage".into());
        draft.advancement.push(frame);
    }
    let pool = engine
        .air_pool_checked(&draft)
        .expect("Air pool daily count is known without effective level");
    assert_eq!(pool.effective_level, None);

    let air_req = AirRequest {
        mode: AirMode::TurnEarth,
        roll: 12,
        damage_die_1: 3,
        damage_die_2: 4,
        targets: vec![],
        original_turning_check: None,
    };
    let needs_ruling = engine
        .air_attempt_checked(&draft, &air_req)
        .expect_err("non-Cleric Air attempt without effective-level ruling must require ruling");
    assert!(matches!(needs_ruling, EngineError::NeedsRuling(_)));
    assert_eq!(needs_ruling.decision_status(), DecisionStatus::NeedsRuling);

    // Invalid Air ruling (empty reason) -> InvalidInput.
    draft.domain_level_rulings.insert(
        "Air".into(),
        DomainLevelRuling {
            level: 5,
            reason: "   ".into(),
        },
    );
    let bad_ruling = engine
        .air_pool_checked(&draft)
        .expect_err("blank Air ruling reason must fail");
    assert!(matches!(bad_ruling, EngineError::InvalidInput(_)));

    // Valid Air ruling: DispelTurning without original_turning_check -> MissingEvidence.
    draft.domain_level_rulings.insert(
        "Air".into(),
        DomainLevelRuling {
            level: 5,
            reason: "DM ruling: character level".into(),
        },
    );
    let missing_orig = engine
        .air_attempt_checked(
            &draft,
            &AirRequest {
                mode: AirMode::DispelTurning,
                roll: 10,
                damage_die_1: 2,
                damage_die_2: 3,
                targets: vec![],
                original_turning_check: None,
            },
        )
        .expect_err("DispelTurning without original check must fail as MissingEvidence");
    assert!(matches!(missing_orig, EngineError::MissingEvidence(_)));
    assert_eq!(
        missing_orig.decision_status(),
        DecisionStatus::MissingEvidence
    );

    // Target HD overflow -> ArithmeticOverflow.
    let hd_overflow = engine
        .air_attempt_checked(
            &draft,
            &AirRequest {
                mode: AirMode::TurnEarth,
                roll: 10,
                damage_die_1: 2,
                damage_die_2: 3,
                targets: vec![AirTarget {
                    id: "elem".into(),
                    hit_dice: u32::MAX,
                    turning_resistance: 1,
                    distance_feet: 20,
                    total_cover: false,
                    air: false,
                    earth: true,
                }],
                original_turning_check: None,
            },
        )
        .expect_err("u32::MAX HD + 1 turning resistance must overflow");
    assert!(matches!(hd_overflow, EngineError::ArithmeticOverflow(_)));

    // air_manage_checked: unknown op -> InvalidInput, uncommanded release -> RuleFailure.
    let bad_op = engine
        .air_manage_checked(&draft, "bogus", "", 0)
        .expect_err("unknown air management operation must fail");
    assert!(matches!(bad_op, EngineError::InvalidInput(_)));
    let bad_release = engine
        .air_manage_checked(&draft, "release", "elem", 0)
        .expect_err("releasing uncommanded target must fail");
    assert!(matches!(bad_release, EngineError::RuleFailure(_)));

    // register_spell_effect_checked & spell_control_checked.
    let spell = ControlledSpell {
        spell: "Silent Image".into(),
        original_caster: "rival".into(),
        original_caster_level: 7,
        spell_level: 1,
        original_divine: false,
        concentration: true,
        controllable: true,
        dismissible: true,
        remaining_rounds: Some(5),
        concentration_tail_rounds: 0,
        tail_remaining: None,
        variables: BTreeMap::new(),
        controller: SpellController::Original,
        control_mode: None,
        awaiting_reassertion: false,
        ended: None,
    };
    let empty_id = engine
        .register_spell_effect_checked(&draft, "  ", spell.clone())
        .expect_err("blank effect id must fail");
    assert!(matches!(empty_id, EngineError::InvalidInput(_)));

    let mut self_spell = spell.clone();
    self_spell.original_caster = "Caster".into();
    let self_cast = engine
        .register_spell_effect_checked(&draft, "eff1", self_spell)
        .expect_err("registering own spell for control must fail");
    assert!(matches!(self_cast, EngineError::RuleFailure(_)));

    draft.class_play = engine
        .register_spell_effect_checked(&draft, "eff1", spell)
        .expect("valid effect registration should succeed")
        .state;

    let unknown_eff = engine
        .spell_control_checked(&draft, "missing", &ControlEvent::Maintain)
        .expect_err("unknown effect id must fail");
    assert!(matches!(unknown_eff, EngineError::InvalidInput(_)));

    let zero_rounds = engine
        .spell_control_checked(&draft, "eff1", &ControlEvent::AdvanceTime { rounds: 0 })
        .expect_err("advancing 0 rounds must fail");
    assert!(matches!(zero_rounds, EngineError::InvalidInput(_)));

    let not_seized = engine
        .spell_control_checked(&draft, "eff1", &ControlEvent::Maintain)
        .expect_err("maintaining unseized spell must fail");
    assert!(matches!(not_seized, EngineError::RuleFailure(_)));
}

#[test]
fn class_resources_and_cast_and_record_return_typed_engine_errors() {
    let empty = empty_engine();
    let mut draft = CharacterDraft {
        stats: default_stats(16, 12, 12),
        ..Default::default()
    };

    // Roll queuing bounds & precondition errors.
    let bad_deaf = empty
        .queue_cast_deafness_roll_checked(&draft, 0)
        .expect_err("0 is not a valid percentile");
    assert!(matches!(bad_deaf, EngineError::InvalidInput(_)));

    let bad_asf = empty
        .queue_cast_arcane_failure_roll_checked(&draft, 101)
        .expect_err("101 is not a valid percentile");
    assert!(matches!(bad_asf, EngineError::InvalidInput(_)));

    let bad_grapple_die = empty
        .queue_grappled_casting_check(&draft, 21, true)
        .expect_err("21 is not a valid d20");
    assert!(matches!(bad_grapple_die, EngineError::InvalidInput(_)));

    let not_grappled = empty
        .queue_grappled_casting_check(&draft, 10, true)
        .expect_err("queuing grapple casting while not grappled must fail");
    assert!(matches!(not_grappled, EngineError::RuleFailure(_)));

    // Calendar refresh & time advancement validation.
    let bad_period = empty
        .refresh_class_resources_checked(&draft, "century")
        .expect_err("unknown refresh period must fail");
    assert!(matches!(bad_period, EngineError::InvalidInput(_)));

    let zero_time = empty
        .advance_class_time_checked(&draft, 0)
        .expect_err("zero seconds must fail");
    assert!(matches!(zero_time, EngineError::InvalidInput(_)));

    // Drain recovery choices bounds validation.
    let blank_choice = empty
        .queue_drain_recovery_choices_checked(&draft, vec!["   ".into()])
        .expect_err("blank recovery choice must fail");
    assert!(matches!(blank_choice, EngineError::InvalidInput(_)));

    // Weaving storage/release typed errors.
    let cast_req = CastRequest {
        class_id: "Sorcerer".into(),
        spell: "Synthetic Probe Bolt".into(),
        ..Default::default()
    };
    let no_tapestry = empty
        .store_weaving_checked(&draft, &cast_req)
        .expect_err("storing weaving without tapestry must fail");
    assert!(matches!(no_tapestry, EngineError::RuleFailure(_)));

    draft.class_play.scene.resources.tapestry = Some(TapestryState {
        casting_track: "Sorcerer".into(),
        members: vec!["ally".into()],
        remaining_seconds: 3600,
        stored: vec![],
    });
    let no_targets = empty
        .store_weaving_checked(&draft, &cast_req)
        .expect_err("storing weaving without planned recipients must fail as MissingEvidence");
    assert!(matches!(no_targets, EngineError::MissingEvidence(_)));
    assert_eq!(
        no_targets.decision_status(),
        DecisionStatus::MissingEvidence
    );

    let empty_release = empty
        .release_weaving_checked(&draft, &[])
        .expect_err("releasing empty tapestry storage must fail");
    assert!(matches!(empty_release, EngineError::InvalidInput(_)));

    // Trigger item registration / use errors.
    let unknown_item = empty
        .use_trigger_item_checked(&draft, "missing-wand", "fire", vec![])
        .expect_err("unknown trigger item must fail");
    assert!(matches!(unknown_item, EngineError::InvalidInput(_)));

    // cast_and_record: missing XP cost -> MissingEvidence.
    let (no_xp_engine, no_xp_draft) =
        synthetic_caster_engine(Some(SpellCastingTime::Standard), None, Some(false));
    let missing_xp = no_xp_engine
        .cast_and_record(&no_xp_draft, &cast_req)
        .expect_err("unknown spell XP cost must fail as MissingEvidence");
    assert!(matches!(missing_xp, EngineError::MissingEvidence(_)));
    assert_eq!(
        missing_xp.decision_status(),
        DecisionStatus::MissingEvidence
    );

    // cast_and_record: unknown casting time (no action cost) -> NotImplemented.
    let (no_time_engine, no_time_draft) = synthetic_caster_engine(None, Some(0), Some(false));
    let unmodeled_time = no_time_engine
        .cast_and_record(&no_time_draft, &cast_req)
        .expect_err("spell without verified action cost must fail as NotImplemented");
    assert!(
        matches!(unmodeled_time, EngineError::NotImplemented(_)),
        "expected NotImplemented, got {unmodeled_time:?}"
    );
    assert_eq!(
        unmodeled_time.decision_status(),
        DecisionStatus::NotImplemented
    );

    // cast_and_record: revision u64::MAX -> ArithmeticOverflow.
    let (ok_engine, mut overflow_draft) =
        synthetic_caster_engine(Some(SpellCastingTime::Standard), Some(0), Some(false));
    overflow_draft.class_play.revision = u64::MAX;
    let rev_overflow = ok_engine
        .cast_and_record(&overflow_draft, &cast_req)
        .expect_err("u64::MAX revision on cast_and_record must overflow");
    assert!(matches!(rev_overflow, EngineError::ArithmeticOverflow(_)));
    assert_eq!(rev_overflow.decision_status(), DecisionStatus::Failed);
}
