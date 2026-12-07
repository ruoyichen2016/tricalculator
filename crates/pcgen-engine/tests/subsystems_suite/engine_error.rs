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
fn formula_rational_and_core_errors_interoperate_with_question_mark() {
    fn eval_unknown_var() -> EngineResult<i32> {
        let vars = BTreeMap::new();
        let value = evaluate_class_formula("UndefinedVar + 1", "Wizard", 5, 5, &vars)?;
        Ok(value)
    }

    let formula_err = require_err(eval_unknown_var(), "unknown formula variable must fail");
    assert!(matches!(formula_err, EngineError::Formula(_)));
    assert_eq!(formula_err.decision_status(), DecisionStatus::Failed);
    assert!(formula_err.to_string().contains("UndefinedVar"));

    fn divide_by_zero() -> EngineResult<pcgen_core::Rational> {
        let r = pcgen_core::Rational::new(1, 0)?;
        Ok(r)
    }

    let rational_err = require_err(divide_by_zero(), "zero denominator must fail");
    assert!(matches!(rational_err, EngineError::InvalidInput(_)));
    assert_eq!(rational_err.decision_status(), DecisionStatus::Failed);

    let overflow_err = EngineError::from(RationalError::Overflow);
    assert!(matches!(overflow_err, EngineError::ArithmeticOverflow(_)));
    assert_eq!(overflow_err.decision_status(), DecisionStatus::Failed);

    fn missing_build_history() -> EngineResult<CharacterDraft> {
        let draft = CharacterDraft::default();
        Ok(draft.build_at(1, 0)?)
    }

    let core_err = require_err(
        missing_build_history(),
        "build_at without history must propagate CoreError -> EngineError::MissingEvidence",
    );
    assert!(matches!(core_err, EngineError::MissingEvidence(_)));
    assert_eq!(core_err.decision_status(), DecisionStatus::MissingEvidence);
    assert!(core_err.to_string().contains("Acquisition history"));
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

    // air_pool without Air domain -> RuleFailure.
    let no_air = engine
        .air_pool(&draft)
        .expect_err("character without Air domain must fail");
    assert!(matches!(no_air, EngineError::RuleFailure(_)));
    assert_eq!(no_air.decision_status(), DecisionStatus::Failed);

    // Non-Cleric with Rainbow Servant 4 (Air domain granted independently, no Cleric levels)
    // -> air_attempt returns NeedsRuling.
    for lvl in 1..=4 {
        let mut frame = AdvancementFrame::single(6 + lvl, "Rainbow Servant", lvl, 3, 0);
        frame.lanes[0].advances.push("Warmage".into());
        draft.advancement.push(frame);
    }
    let pool = engine
        .air_pool(&draft)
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
        .air_attempt(&draft, &air_req)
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
        .air_pool(&draft)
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
        .air_attempt(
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
        .air_attempt(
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

    // air_manage: unknown op -> InvalidInput, uncommanded release -> RuleFailure.
    let bad_op = engine
        .air_manage(&draft, "bogus", "", 0)
        .expect_err("unknown air management operation must fail");
    assert!(matches!(bad_op, EngineError::InvalidInput(_)));
    let bad_release = engine
        .air_manage(&draft, "release", "elem", 0)
        .expect_err("releasing uncommanded target must fail");
    assert!(matches!(bad_release, EngineError::RuleFailure(_)));

    // register_spell_effect & spell_control.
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
        .register_spell_effect(&draft, "  ", spell.clone())
        .expect_err("blank effect id must fail");
    assert!(matches!(empty_id, EngineError::InvalidInput(_)));

    let mut self_spell = spell.clone();
    self_spell.original_caster = "Caster".into();
    let self_cast = engine
        .register_spell_effect(&draft, "eff1", self_spell)
        .expect_err("registering own spell for control must fail");
    assert!(matches!(self_cast, EngineError::RuleFailure(_)));

    draft.class_play = engine
        .register_spell_effect(&draft, "eff1", spell)
        .expect("valid effect registration should succeed")
        .state;

    let unknown_eff = engine
        .spell_control(&draft, "missing", &ControlEvent::Maintain)
        .expect_err("unknown effect id must fail");
    assert!(matches!(unknown_eff, EngineError::InvalidInput(_)));

    let zero_rounds = engine
        .spell_control(&draft, "eff1", &ControlEvent::AdvanceTime { rounds: 0 })
        .expect_err("advancing 0 rounds must fail");
    assert!(matches!(zero_rounds, EngineError::InvalidInput(_)));

    let not_seized = engine
        .spell_control(&draft, "eff1", &ControlEvent::Maintain)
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
        .queue_cast_deafness_roll(&draft, 0)
        .expect_err("0 is not a valid percentile");
    assert!(matches!(bad_deaf, EngineError::InvalidInput(_)));

    let bad_asf = empty
        .queue_cast_arcane_failure_roll(&draft, 101)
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
        .refresh_class_resources(&draft, "century")
        .expect_err("unknown refresh period must fail");
    assert!(matches!(bad_period, EngineError::InvalidInput(_)));

    let zero_time = empty
        .advance_class_time(&draft, 0)
        .expect_err("zero seconds must fail");
    assert!(matches!(zero_time, EngineError::InvalidInput(_)));

    // Drain recovery choices bounds validation.
    let blank_choice = empty
        .queue_drain_recovery_choices(&draft, vec!["   ".into()])
        .expect_err("blank recovery choice must fail");
    assert!(matches!(blank_choice, EngineError::InvalidInput(_)));

    // Weaving storage/release typed errors.
    let cast_req = CastRequest {
        class_id: "Sorcerer".into(),
        spell: "Synthetic Probe Bolt".into(),
        ..Default::default()
    };
    let no_tapestry = empty
        .store_weaving(&draft, &cast_req)
        .expect_err("storing weaving without tapestry must fail");
    assert!(matches!(no_tapestry, EngineError::RuleFailure(_)));

    draft.class_play.scene.resources.tapestry = Some(TapestryState {
        casting_track: "Sorcerer".into(),
        members: vec!["ally".into()],
        remaining_seconds: 3600,
        stored: vec![],
    });
    let no_targets = empty
        .store_weaving(&draft, &cast_req)
        .expect_err("storing weaving without planned recipients must fail as MissingEvidence");
    assert!(matches!(no_targets, EngineError::MissingEvidence(_)));
    assert_eq!(
        no_targets.decision_status(),
        DecisionStatus::MissingEvidence
    );

    let empty_release = empty
        .release_weaving(&draft, &[])
        .expect_err("releasing empty tapestry storage must fail");
    assert!(matches!(empty_release, EngineError::InvalidInput(_)));

    // Trigger item registration / use errors.
    let unknown_item = empty
        .use_trigger_item(&draft, "missing-wand", "fire", vec![])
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

fn require_ok<T, E: std::fmt::Display>(res: Result<T, E>, context: &str) -> T {
    match res {
        Ok(value) => value,
        Err(err) => panic!("{context}: {err}"),
    }
}

fn require_err<T: std::fmt::Debug>(res: EngineResult<T>, context: &str) -> EngineError {
    match res {
        Err(err) => err,
        Ok(value) => panic!("{context}: expected Err, got Ok({value:?})"),
    }
}

fn living_scene_actor(x: i32, y: i32) -> pcgen_core::class_play::SceneActor {
    pcgen_core::class_play::SceneActor {
        body: pcgen_core::class_play::TargetBody::Living,
        creature_type: "Humanoid".into(),
        dead: false,
        allied: false,
        willing: false,
        unconscious: false,
        x,
        y,
        space: 5,
        touch_reach_feet: 5,
        path: pcgen_core::class_play::TargetPath::Clear,
    }
}

fn collect_rs_files(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
    let entries = require_ok(std::fs::read_dir(dir), "read_dir failed");
    for entry in entries {
        let entry = require_ok(entry, "dir entry failed");
        let path = entry.path();
        if path.is_dir() {
            collect_rs_files(&path, out);
        } else if path.extension().and_then(|s| s.to_str()) == Some("rs") {
            out.push(path);
        }
    }
}

fn strip_cfg_test_items(src: &str) -> String {
    let mut out = String::with_capacity(src.len());
    let mut pending_cfg_test = false;
    let mut skip_depth: i32 = 0;
    let mut skipping_block = false;
    for line in src.lines() {
        let trimmed = line.trim();
        if skipping_block {
            skip_depth += line.chars().filter(|&c| c == '{').count() as i32;
            skip_depth -= line.chars().filter(|&c| c == '}').count() as i32;
            if skip_depth <= 0 {
                skipping_block = false;
                skip_depth = 0;
            }
            out.push('\n');
            continue;
        }
        if trimmed.starts_with("#[cfg(test)]") {
            pending_cfg_test = true;
            out.push('\n');
            continue;
        }
        if pending_cfg_test {
            if trimmed.is_empty() || trimmed.starts_with("#[") || trimmed.starts_with("//") {
                out.push('\n');
                continue;
            }
            let opens = line.chars().filter(|&c| c == '{').count() as i32;
            let closes = line.chars().filter(|&c| c == '}').count() as i32;
            if opens > closes {
                skipping_block = true;
                skip_depth = opens - closes;
                pending_cfg_test = false;
            } else if line.contains(';') {
                pending_cfg_test = false;
            }
            out.push('\n');
            continue;
        }
        out.push_str(line);
        out.push('\n');
    }
    out
}

fn strip_comments_and_strings(src: &str) -> String {
    let bytes = src.as_bytes();
    let mut out = String::with_capacity(src.len());
    let mut i = 0usize;
    let mut in_str = false;
    while i < bytes.len() {
        let b = bytes[i];
        if in_str {
            out.push(if b == b'\n' { '\n' } else { ' ' });
            if b == b'\\' && i + 1 < bytes.len() {
                out.push(if bytes[i + 1] == b'\n' { '\n' } else { ' ' });
                i += 2;
                continue;
            }
            if b == b'"' {
                in_str = false;
            }
            i += 1;
        } else if b == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'/' {
            while i < bytes.len() && bytes[i] != b'\n' {
                out.push(' ');
                i += 1;
            }
        } else if b == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'*' {
            let mut depth = 1usize;
            out.push_str("  ");
            i += 2;
            while i < bytes.len() && depth > 0 {
                if bytes[i] == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'*' {
                    depth += 1;
                    out.push_str("  ");
                    i += 2;
                } else if bytes[i] == b'*' && i + 1 < bytes.len() && bytes[i + 1] == b'/' {
                    depth -= 1;
                    out.push_str("  ");
                    i += 2;
                } else {
                    out.push(if bytes[i] == b'\n' { '\n' } else { ' ' });
                    i += 1;
                }
            }
        } else if b == b'"' {
            in_str = true;
            out.push(' ');
            i += 1;
        } else {
            out.push(b as char);
            i += 1;
        }
    }
    out
}

fn contains_string_result_signature(prod_src: &str) -> bool {
    let cleaned = strip_comments_and_strings(prod_src);
    let bytes = cleaned.as_bytes();
    let mut offset = 0usize;
    while let Some(rel) = cleaned[offset..].find("Result") {
        let pos = offset + rel;
        let prev_ok =
            pos == 0 || !(bytes[pos - 1].is_ascii_alphanumeric() || bytes[pos - 1] == b'_');
        let mut cursor = pos + "Result".len();
        while cursor < bytes.len() && bytes[cursor].is_ascii_whitespace() {
            cursor += 1;
        }
        if prev_ok && cursor < bytes.len() && bytes[cursor] == b'<' {
            let start = cursor + 1;
            let mut angle: i32 = 1;
            let mut paren: i32 = 0;
            let mut bracket: i32 = 0;
            let mut top_commas = Vec::new();
            let mut i = start;
            while i < bytes.len() && angle > 0 {
                match bytes[i] {
                    b'<' => angle += 1,
                    b'>' => angle -= 1,
                    b'(' => paren += 1,
                    b')' => paren = (paren - 1).max(0),
                    b'[' => bracket += 1,
                    b']' => bracket = (bracket - 1).max(0),
                    b',' if angle == 1 && paren == 0 && bracket == 0 => top_commas.push(i),
                    _ => {}
                }
                i += 1;
            }
            if angle == 0 && top_commas.len() == 1 {
                let err_type = cleaned[top_commas[0] + 1..i - 1]
                    .trim()
                    .trim_end_matches(',')
                    .trim();
                if matches!(
                    err_type,
                    "String" | "std::string::String" | "alloc::string::String"
                ) {
                    return true;
                }
            }
        }
        offset = pos + "Result".len();
    }
    false
}

#[test]
fn arcane_items_warlock_and_spell_defenses_have_zero_production_string_results() {
    let manifest = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let domains = [
        "src/arcane",
        "src/items_and_features",
        "src/warlock_blast",
        "src/spell_defenses",
    ];
    let mut total_files = 0usize;
    let mut violations = Vec::new();
    for rel_dir in domains {
        let mut files = Vec::new();
        collect_rs_files(&manifest.join(rel_dir), &mut files);
        for path in files {
            if path.file_name().and_then(|s| s.to_str()) == Some("tests.rs") {
                continue;
            }
            total_files += 1;
            let text = require_ok(std::fs::read_to_string(&path), "read source file");
            let prod = text.split("#[cfg(test)]").next().unwrap_or(&text);
            if contains_string_result_signature(prod) {
                violations.push(path.display().to_string());
            }
        }
    }
    assert!(
        total_files >= 65,
        "expected >= 65 production files across the 4 engine domains, scanned {total_files}"
    );
    assert!(
        violations.is_empty(),
        "production Result<_, String> found in migrated domains: {violations:?}"
    );
}

#[test]
fn arcane_and_warlock_errors_classify_decision_status_accurately() {
    use pcgen_core::{
        advancement::AdvancementLane, rule_lens::HorizonLens, tactics::DetectionEnvironment,
        warlock::SkillInvocationActivation,
    };

    let engine = official_engine();
    let draft = CharacterDraft {
        stats: default_stats(16, 14, 12),
        horizon_lens: Some(HorizonLens::dnd35()),
        ..Default::default()
    };

    // Arcane: concentration bad d20 -> InvalidInput (Failed).
    let bad_det = require_err(
        engine.resolve_detection_environment(
            &draft,
            "detect_magic",
            "evt1",
            DetectionEnvironment::VigorousMotion,
            "wind",
            0,
        ),
        "0 d20 must fail",
    );
    assert!(matches!(bad_det, EngineError::InvalidInput(_)));
    assert_eq!(bad_det.decision_status(), DecisionStatus::Failed);

    // Arcane: Hexblade curse without Hexblade levels -> RuleFailure (Failed).
    let no_hex = require_err(
        engine.use_hexblade_curse(&draft, "foe", 10, true),
        "non-Hexblade must fail",
    );
    assert!(matches!(no_hex, EngineError::RuleFailure(_)));
    assert_eq!(no_hex.decision_status(), DecisionStatus::Failed);

    // Arcane: Hexblade curse with level 1 + open turn but unregistered actors -> MissingEvidence.
    let mut hex_draft = draft.clone();
    hex_draft.advancement.push(AdvancementFrame::new(
        1,
        vec![AdvancementLane::primary("Hexblade", 1, 10, 0)],
    ));
    hex_draft.class_play.combat.tactics.reactive_actions =
        Some(pcgen_core::actions::ReactiveActions {
            turn: 1,
            own_turn_open: true,
            swift_used: false,
            blocked_through_turn: None,
            turn_ids: std::collections::BTreeSet::new(),
        });
    let missing_actor = require_err(
        engine.use_hexblade_curse(&hex_draft, "foe", 10, true),
        "unregistered actor must fail as MissingEvidence",
    );
    assert!(matches!(missing_actor, EngineError::MissingEvidence(_)));
    assert_eq!(
        missing_actor.decision_status(),
        DecisionStatus::MissingEvidence
    );

    // Arcane: Warlock invocation with unsupported invocation -> NotImplemented.
    let mut warlock_draft = draft.clone();
    warlock_draft.advancement.push(AdvancementFrame::new(
        1,
        vec![AdvancementLane::primary("Warlock", 1, 6, 0)],
    ));
    warlock_draft.warlock_invocations.insert(
        1,
        pcgen_core::warlock::InvocationAcquisition {
            learned: "Baleful Utterance".into(),
            replacement: None,
        },
    );
    let unimpl_inv = require_err(
        engine.activate_warlock_skill_invocation(
            &warlock_draft,
            &SkillInvocationActivation {
                name: "Baleful Utterance".into(),
                blast_shape: None,
                blast_essence: None,
                save: None,
                armor: ArmorContext {
                    armor: ArmorWeight::None,
                    armor_failure: 0,
                    shield: ShieldWeight::None,
                    shield_failure: 0,
                },
                standard_available: true,
                somatic_available: true,
                defensive_die: None,
                failure_die: None,
                injuries: Vec::new(),
            },
        ),
        "unsupported invocation activation must return NotImplemented",
    );
    assert!(matches!(unimpl_inv, EngineError::NotImplemented(_)));
    assert_eq!(unimpl_inv.decision_status(), DecisionStatus::NotImplemented);

    // Warlock Blast: out-of-range burning dice -> InvalidInput; no due burn -> RuleFailure.
    let bad_burn_dice = require_err(
        engine.resolve_brimstone_burning(&draft, "goblin", [0, 6], None),
        "0 d6 must fail as InvalidInput",
    );
    assert!(matches!(bad_burn_dice, EngineError::InvalidInput(_)));
    assert_eq!(bad_burn_dice.decision_status(), DecisionStatus::Failed);

    let no_due_burn = require_err(
        engine.resolve_brimstone_burning(&draft, "goblin", [3, 4], None),
        "missing due burn must fail as RuleFailure",
    );
    assert!(matches!(no_due_burn, EngineError::RuleFailure(_)));
    assert_eq!(no_due_burn.decision_status(), DecisionStatus::Failed);
}

#[test]
fn items_and_features_errors_classify_decision_status_accurately() {
    use pcgen_core::{
        encounter_ledger::EncounterLedger, magic_track::SlotPoolKind, mechanisms::ActorId,
        rule_lens::HorizonLens,
    };
    use pcgen_engine::item_casting::StaffRechargeRequest;

    let engine = official_engine();
    let draft = CharacterDraft {
        stats: default_stats(16, 14, 12),
        horizon_lens: Some(HorizonLens::dnd35()),
        ..Default::default()
    };

    // Items & Features: sleep in armor without registered self -> MissingEvidence.
    let no_self_sleep = require_err(
        engine.resolve_sleep_in_current_armor(&draft),
        "missing self actor for armor sleep must return MissingEvidence",
    );
    assert!(matches!(no_self_sleep, EngineError::MissingEvidence(_)));
    assert_eq!(
        no_self_sleep.decision_status(),
        DecisionStatus::MissingEvidence
    );

    // Items & Features: missing poison exposure -> MissingEvidence; bad duration/source -> InvalidInput.
    let missing_poison = require_err(
        engine.record_poison_temporary_condition(&draft, 0, "blinded", 6, "dart", true),
        "missing poison exposure must return MissingEvidence",
    );
    assert!(matches!(missing_poison, EngineError::MissingEvidence(_)));
    assert_eq!(
        missing_poison.decision_status(),
        DecisionStatus::MissingEvidence
    );
    let mut poison_draft = draft.clone();
    poison_draft
        .class_play
        .combat
        .tactics
        .poison_exposures
        .push(pcgen_core::tactics::PoisonExposure {
            origin: pcgen_core::necromancy::AfflictionOrigin::Unknown,
            origin_source: String::new(),
            target: "self".into(),
            poison: pcgen_core::tactics::WeaponPoison {
                dose_id: "dose-1".into(),
                name: "Blue Whinnis".into(),
                kind: pcgen_core::tactics::WeaponPoisonKind::Injury,
                source: "SRD".into(),
            },
            seconds: 0,
            circumstance: "dart".into(),
        });
    let bad_poison = require_err(
        engine.record_poison_temporary_condition(&poison_draft, 0, "blinded", 0, "   ", false),
        "invalid poison condition input must return InvalidInput",
    );
    assert!(matches!(bad_poison, EngineError::InvalidInput(_)));
    assert_eq!(bad_poison.decision_status(), DecisionStatus::Failed);

    // Items & Features: D&D 3.5e staff recharge forbidden -> RuleFailure.
    let mut ledger = EncounterLedger::new();
    let dnd35_staff = TriggerItem {
        kind: TriggerKind::Staff,
        caster_level: 8,
        casting_track: "Wizard".into(),
        charges: 40,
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
    let staff_err = require_err(
        engine.recharge_staff(
            &draft,
            &mut ledger,
            &StaffRechargeRequest {
                actor: ActorId::new("self"),
                staff_id: "staff_1".into(),
                staff: dnd35_staff,
                sacrificed_slot_level: 3,
                sacrificed_slot_pool: SlotPoolKind::General,
            },
        ),
        "3.5e staff recharge must fail as RuleFailure",
    );
    assert!(matches!(staff_err, EngineError::RuleFailure(_)));
    assert_eq!(staff_err.decision_status(), DecisionStatus::Failed);
}

#[test]
fn spell_defenses_errors_classify_decision_status_accurately() {
    use pcgen_core::{
        class_play::{DefenseRequest, SpellDefenses, TargetBody},
        magic::{SaveEffect, SaveKind, SpellDefenseRule},
        rule_lens::HorizonLens,
    };

    let mut pack = official_engine().pack().clone();
    let mut unknown_fort = SpellDefinition::new("unclassified_fort", "Unclassified Fortitude");
    unknown_fort.school = "Transmutation".into();
    unknown_fort.profile.defense = Some(SpellDefenseRule {
        save: SaveKind::Fortitude,
        on_save: SaveEffect::Negates,
        harmless: false,
        spell_resistance: false,
    });
    unknown_fort.profile.affects_objects = None;
    pack.spells.insert("unclassified_fort".into(), unknown_fort);
    let engine = Engine::new(pack);

    let mut draft = CharacterDraft {
        stats: default_stats(16, 14, 12),
        horizon_lens: Some(HorizonLens::dnd35()),
        ..Default::default()
    };

    // Spell Defenses: unregistered actor -> MissingEvidence; out-of-bounds save -> InvalidInput;
    // unclassified Fortitude effect on undead -> NeedsRuling.
    let missing_def_actor = require_err(
        engine.save_spell_defenses(
            &draft,
            "missing",
            SpellDefenses {
                fortitude: 2,
                reflex: 2,
                will: 2,
                spell_resistance: 0,
            },
        ),
        "unregistered actor must fail as MissingEvidence",
    );
    assert!(matches!(missing_def_actor, EngineError::MissingEvidence(_)));
    assert_eq!(
        missing_def_actor.decision_status(),
        DecisionStatus::MissingEvidence
    );

    draft
        .class_play
        .scene
        .actors
        .insert("self".into(), living_scene_actor(0, 0));
    let mut undead = living_scene_actor(10, 0);
    undead.body = TargetBody::Undead;
    undead.creature_type = "Undead".into();
    draft
        .class_play
        .scene
        .actors
        .insert("skeleton".into(), undead);

    let bad_bounds = require_err(
        engine.save_spell_defenses(
            &draft,
            "skeleton",
            SpellDefenses {
                fortitude: 10001,
                reflex: 0,
                will: 0,
                spell_resistance: 0,
            },
        ),
        "save > 10000 must fail as InvalidInput",
    );
    assert!(matches!(bad_bounds, EngineError::InvalidInput(_)));
    assert_eq!(bad_bounds.decision_status(), DecisionStatus::Failed);

    draft.class_play = require_ok(
        engine.save_spell_defenses(
            &draft,
            "skeleton",
            SpellDefenses {
                fortitude: 1,
                reflex: 1,
                will: 1,
                spell_resistance: 0,
            },
        ),
        "save skeleton defenses",
    )
    .state;
    draft.class_play = require_ok(
        engine.save_encounter_health(
            &draft,
            "skeleton",
            pcgen_core::class_play::HitPoints {
                maximum: 12,
                current: 12,
                temporary: 0,
                stable: true,
            },
            pcgen_core::class_play::Protections::default(),
        ),
        "save skeleton health and protections",
    )
    .state;
    let mut state = draft.class_play.clone();
    let cast_key = require_ok(
        engine.record_spell_like_effect(
            &draft,
            &mut state,
            "self",
            "Unclassified Fortitude",
            5,
            15,
        ),
        "record unclassified Fortitude SLA",
    );
    draft.class_play = state;

    let undead_ruling = require_err(
        engine.resolve_spell_defenses(
            &draft,
            &cast_key,
            &DefenseRequest {
                target: "skeleton".into(),
                save_roll: Some(10),
                ..Default::default()
            },
        ),
        "unclassified Fortitude spell on undead must return NeedsRuling",
    );
    assert!(
        matches!(undead_ruling, EngineError::NeedsRuling(_)),
        "expected NeedsRuling, got {undead_ruling:?}"
    );
    assert_eq!(undead_ruling.decision_status(), DecisionStatus::NeedsRuling);
}

#[test]
fn encounter_ledger_is_authoritative_for_hexblade_duskblade_and_metamagic() {
    use pcgen_core::{
        actions::ReactiveActions,
        advancement::AdvancementLane,
        class_play::SpellDefenses,
        encounter_ledger::{LockoutKey, RelationalMarkKey},
        mechanisms::{ActorId, PoolResetCadence},
    };
    use pcgen_engine::{
        duskblade_attunement::ledger::is_arcane_channeling_active,
        metamagic::ledger::metamagic_rod_pool_id,
        primitives::{
            pool::ledger_pool_counter,
            timed::{is_lockout_active, is_sustained_clock_active},
        },
    };

    let engine = official_engine();
    let self_actor = ActorId::new("self");

    // 1. Hexblade Curse: failed save records pool/clock/mark; successful save records 24h Table 7 lockout.
    let mut hex = CharacterDraft {
        stats: default_stats(16, 12, 10),
        ..Default::default()
    };
    for lvl in 1..=5 {
        hex.advancement.push(AdvancementFrame::new(
            lvl,
            vec![AdvancementLane::primary("Hexblade", lvl, 10, 0)],
        ));
    }
    hex.class_play
        .scene
        .actors
        .insert("self".into(), living_scene_actor(0, 0));
    hex.class_play
        .scene
        .actors
        .insert("bandit_a".into(), living_scene_actor(10, 0));
    hex.class_play
        .scene
        .actors
        .insert("bandit_b".into(), living_scene_actor(15, 0));
    hex.class_play.scene.defenses.insert(
        "bandit_a".into(),
        SpellDefenses {
            fortitude: 0,
            reflex: 0,
            will: 0,
            spell_resistance: 0,
        },
    );
    hex.class_play.scene.defenses.insert(
        "bandit_b".into(),
        SpellDefenses {
            fortitude: 0,
            reflex: 0,
            will: 20,
            spell_resistance: 0,
        },
    );
    hex.class_play.combat.tactics.reactive_actions = Some(ReactiveActions {
        turn: 1,
        own_turn_open: true,
        swift_used: false,
        blocked_through_turn: None,
        turn_ids: std::collections::BTreeSet::new(),
    });
    let play_a = require_ok(
        engine.use_hexblade_curse(&hex, "bandit_a", 2, true),
        "Hexblade curse on bandit_a",
    );
    assert!(play_a.success);
    assert!(play_a.ledger.is_some());
    play_a.apply_to(&mut hex);
    assert!(is_sustained_clock_active(
        &hex.encounter_ledger,
        &self_actor,
        "hexblade:curse:bandit_a"
    ));
    assert!(hex
        .encounter_ledger
        .relational_marks
        .contains_key(&RelationalMarkKey::new(
            self_actor.clone(),
            "hexblade_curse",
            ActorId::new("bandit_a"),
        )));

    hex.class_play.scene.encounter.seconds += 6;
    if let Some(turn) = hex.class_play.combat.tactics.reactive_actions.as_mut() {
        turn.turn = 2;
    }
    let play_b = require_ok(
        engine.use_hexblade_curse(&hex, "bandit_b", 15, true),
        "Hexblade curse saved by bandit_b",
    );
    assert!(!play_b.success);
    assert!(play_b.ledger.is_some());
    play_b.apply_to(&mut hex);
    assert!(is_lockout_active(
        &hex.encounter_ledger,
        &LockoutKey::per_target(
            self_actor.clone(),
            "hexblade_curse",
            ActorId::new("bandit_b"),
        ),
    ));
    // Clearing ClassPlay daily mirrors cannot bypass the authoritative Table 7 lockout.
    hex.class_play.scene.resources.daily.clear();
    if let Some(turn) = hex.class_play.combat.tactics.reactive_actions.as_mut() {
        turn.turn = 3;
    }
    let blocked_by_ledger = require_err(
        engine.use_hexblade_curse(&hex, "bandit_b", 2, true),
        "Table 7 lockout must block re-cursing bandit_b",
    );
    assert!(matches!(blocked_by_ledger, EngineError::RuleFailure(_)));

    // 2. Duskblade Arcane Channeling Table 3 window + level-13 full-attack gate.
    let mut dusk = CharacterDraft {
        stats: default_stats(10, 16, 10),
        ..Default::default()
    };
    for lvl in 1..=3 {
        dusk.advancement.push(AdvancementFrame::new(
            lvl,
            vec![AdvancementLane::primary("Duskblade", lvl, 8, 0)],
        ));
    }
    let dusk_play = require_ok(
        engine.begin_duskblade_arcane_channeling(&dusk, "Shocking Grasp", false),
        "Duskblade 3 standard Arcane Channeling",
    );
    assert!(dusk_play.ledger.is_some());
    dusk_play.apply_to(&mut dusk);
    assert!(is_arcane_channeling_active(
        &dusk.encounter_ledger,
        &self_actor
    ));
    let full_err = require_err(
        engine.begin_duskblade_arcane_channeling(&dusk, "Shocking Grasp", true),
        "Duskblade 3 cannot full-attack channel",
    );
    assert!(matches!(full_err, EngineError::RuleFailure(_)));

    // 3. Metamagic Rod daily pool depletion and daily cadence reset in Table 2.
    let rod_pool = require_ok(metamagic_rod_pool_id("lesser_extend"), "rod pool id");
    let rod_p1 = require_ok(
        engine.spend_metamagic_rod(&dusk, "lesser_extend", 2),
        "first rod charge",
    );
    assert!(rod_p1.ledger.is_some());
    rod_p1.apply_to(&mut dusk);
    let rod_p2 = require_ok(
        engine.spend_metamagic_rod(&dusk, "lesser_extend", 2),
        "second rod charge",
    );
    assert!(rod_p2.ledger.is_some());
    rod_p2.apply_to(&mut dusk);
    assert_eq!(
        ledger_pool_counter(&dusk.encounter_ledger, &self_actor, &rod_pool, 2).remaining(),
        0
    );
    dusk.class_play.scene.resources.daily.clear();
    let rod_exhausted = require_err(
        engine.spend_metamagic_rod(&dusk, "lesser_extend", 2),
        "exhausted rod must fail even with cleared ClassPlay daily mirror",
    );
    assert!(matches!(rod_exhausted, EngineError::RuleFailure(_)));
    dusk.encounter_ledger.reset_cadence(PoolResetCadence::Daily);
    assert_eq!(
        ledger_pool_counter(&dusk.encounter_ledger, &self_actor, &rod_pool, 2).remaining(),
        2
    );
}

#[test]
fn encounter_ledger_is_authoritative_for_warlock_invocations_and_resilience() {
    use pcgen_core::{
        actions::ReactiveActions,
        advancement::AdvancementLane,
        class_play::HitPoints,
        encounter_ledger::PoolKey,
        mechanisms::{ActorId, PoolId},
        warlock::{InvocationAcquisition, SkillInvocationActivation},
    };

    let engine = official_engine();
    let self_actor = ActorId::new("self");
    let mut warlock = CharacterDraft {
        stats: default_stats(16, 12, 10),
        ..Default::default()
    };
    for lvl in 1..=8 {
        warlock.advancement.push(AdvancementFrame::new(
            lvl,
            vec![AdvancementLane::primary("Warlock", lvl, 6, 0)],
        ));
    }
    warlock.warlock_invocations.insert(
        1,
        InvocationAcquisition {
            learned: "Devil's Sight".into(),
            replacement: None,
        },
    );
    warlock
        .class_play
        .scene
        .actors
        .insert("self".into(), living_scene_actor(0, 0));
    warlock.class_play.scene.health.insert(
        "self".into(),
        HitPoints {
            maximum: 48,
            current: 40,
            temporary: 0,
            stable: true,
        },
    );
    warlock.class_play.combat.tactics.reactive_actions = Some(ReactiveActions {
        turn: 1,
        own_turn_open: true,
        swift_used: false,
        blocked_through_turn: None,
        turn_ids: std::collections::BTreeSet::new(),
    });
    let inv_out = require_ok(
        engine.activate_warlock_skill_invocation(
            &warlock,
            &SkillInvocationActivation {
                name: "Devil's Sight".into(),
                blast_shape: None,
                blast_essence: None,
                save: None,
                armor: ArmorContext {
                    armor: ArmorWeight::None,
                    armor_failure: 0,
                    shield: ShieldWeight::None,
                    shield_failure: 0,
                },
                standard_available: true,
                somatic_available: true,
                defensive_die: None,
                failure_die: None,
                injuries: Vec::new(),
            },
        ),
        "activate Devil's Sight",
    );
    assert!(inv_out.ledger.is_some());
    inv_out.apply_to(&mut warlock);
    assert!(
        engine.is_warlock_invocation_active_in_ledger(&warlock.encounter_ledger, "Devil's Sight")
    );

    let res_out = require_ok(
        engine.activate_warlock_resilience(&warlock),
        "activate Fiendish Resilience",
    );
    assert!(res_out.ledger.is_some());
    res_out.apply_to(&mut warlock);
    let mut mirror_cleared = warlock.clone();
    mirror_cleared
        .class_play
        .scene
        .resources
        .daily
        .remove("warlock_fiendish_resilience");
    let second_res = require_err(
        engine.activate_warlock_resilience(&mirror_cleared),
        "EncounterLedger must reject second Fiendish Resilience use",
    );
    assert!(matches!(second_res, EngineError::RuleFailure(_)));

    if let Some(turn) = warlock.class_play.combat.tactics.reactive_actions.as_mut() {
        turn.turn = 2;
    }
    let dismissed = require_ok(
        engine.dismiss_warlock_skill_invocation(&warlock, "Devil's Sight", true),
        "dismiss Devil's Sight",
    );
    assert!(dismissed.ledger.is_some());
    dismissed.apply_to(&mut warlock);
    assert!(
        !engine.is_warlock_invocation_active_in_ledger(&warlock.encounter_ledger, "Devil's Sight")
    );
    assert!(warlock
        .encounter_ledger
        .pools
        .get(&PoolKey::new(
            self_actor,
            PoolId::new("warlock:fiendish_resilience"),
        ))
        .is_some_and(|pool| pool.remaining() == 0));
}

#[test]
fn encounter_ledger_is_authoritative_for_spellthief_flows() {
    use pcgen_core::{
        actions::ReactiveActions,
        advancement::AdvancementLane,
        mechanisms::{ActorId, PoolId},
        spelltheft::{StolenSpell, TheftSpell},
    };
    use pcgen_engine::{
        primitives::{pool::ledger_pool_counter, timed::is_sustained_clock_active},
        spellthief_theft::ledger::{ARCANE_SIGHT_CLOCK_ID, STOLEN_SPELL_STORAGE_POOL_ID},
    };

    let engine = official_engine();
    let self_actor = ActorId::new("self");
    let mut thief = CharacterDraft {
        stats: default_stats(16, 14, 10),
        ..Default::default()
    };
    for lvl in 1..=11 {
        thief.advancement.push(AdvancementFrame::new(
            lvl,
            vec![AdvancementLane::primary("Spellthief", lvl, 6, 0)],
        ));
    }
    thief
        .class_play
        .scene
        .actors
        .insert("self".into(), living_scene_actor(0, 0));
    thief.class_play.combat.tactics.reactive_actions = Some(ReactiveActions {
        turn: 1,
        own_turn_open: true,
        swift_used: false,
        blocked_through_turn: None,
        turn_ids: std::collections::BTreeSet::new(),
    });
    thief.class_play.combat.tactics.stolen_spells.insert(
        "stolen-fireball".into(),
        StolenSpell {
            owner: "rival_mage".into(),
            stolen_at: 0,
            expires: 3600,
            spell: TheftSpell {
                source_class: Some("Wizard".into()),
                spell: "Fireball".into(),
                level: 3,
                caster_level: 7,
                save_dc: 16,
                arcane: true,
                prepared_metamagic: Vec::new(),
            },
        },
    );
    let thief_ledger = require_ok(
        engine.sync_spellthief_encounter_ledger(&thief),
        "sync Spellthief ledger",
    );
    let storage = ledger_pool_counter(
        &thief_ledger,
        &self_actor,
        &PoolId::new(STOLEN_SPELL_STORAGE_POOL_ID),
        22,
    );
    assert_eq!(storage.spent, 6);
    assert_eq!(storage.remaining(), 16);

    thief.encounter_ledger = thief_ledger;
    let sight_out = require_ok(
        engine.start_spellthief_arcane_sight(&thief, true, true, false),
        "start Spellthief Arcane Sight",
    );
    assert!(sight_out.ledger.is_some());
    sight_out.apply_to(&mut thief);
    assert!(is_sustained_clock_active(
        &thief.encounter_ledger,
        &self_actor,
        ARCANE_SIGHT_CLOCK_ID
    ));
    let ended_sight = require_ok(
        engine.end_spellthief_arcane_sight(&thief, true),
        "end Spellthief Arcane Sight",
    );
    assert!(ended_sight.ledger.is_some());
    ended_sight.apply_to(&mut thief);
    assert!(!is_sustained_clock_active(
        &thief.encounter_ledger,
        &self_actor,
        ARCANE_SIGHT_CLOCK_ID
    ));
}

#[test]
fn encounter_ledger_is_authoritative_for_item_casting_and_spell_defenses() {
    use pcgen_core::{
        abstract_values::DiceTerm,
        advancement::AdvancementLane,
        encounter_ledger::EncounterLedger,
        magic_track::SlotPoolKind,
        mechanisms::{ActorId, DamageKindTag},
        rule_lens::{DrClosureLens, HorizonLens},
    };
    use pcgen_engine::{
        item_casting::{
            ledger::{item_charge_pool_id, sync_item_charges_to_ledger},
            StaffEditionRule, StaffRechargeRequest,
        },
        mechanism_vm::damage_pipeline::{DamagePipelineRequest, RawDamageComponent, TargetHpState},
        primitives::pool::ledger_pool_counter,
        spell_defenses::ledger::{
            active_energy_absorption_pools, is_spell_ward_active_in_ledger,
            record_spell_ward_in_ledger, register_energy_absorption_pool, SpellWardKind,
        },
    };
    use std::collections::BTreeSet;

    let engine = official_engine();
    let self_actor = ActorId::new("self");

    // 1. PF1 Staff recharge: updates EncounterLedger Table 2 charges + blocks same-day repeat via Table 7.
    let mut wizard = CharacterDraft {
        stats: default_stats(10, 18, 10),
        horizon_lens: Some(HorizonLens::pf1_core()),
        ..Default::default()
    };
    for lvl in 1..=5 {
        wizard.advancement.push(AdvancementFrame::new(
            lvl,
            vec![AdvancementLane::primary("Wizard", lvl, 4, 0)],
        ));
    }
    wizard.spells.push(DraftSpell {
        name: "Fireball".into(),
        level: 3,
        class_id: Some("Wizard".into()),
        times_memorized: 1,
        book: Some("Spellbook".into()),
    });
    let staff = TriggerItem {
        kind: TriggerKind::Staff,
        caster_level: 8,
        casting_track: "Wizard".into(),
        charges: 7,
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
    wizard
        .class_play
        .scene
        .resources
        .trigger_items
        .insert("staff_fire".into(), staff.clone());
    let mut item_ledger = EncounterLedger::new();
    require_ok(
        sync_item_charges_to_ledger(
            &wizard.class_play,
            StaffEditionRule::Pf1TenChargesRechargeable,
            &mut item_ledger,
        ),
        "sync PF1 staff charges",
    );
    let staff_pool = require_ok(item_charge_pool_id("staff_fire"), "staff pool id");
    assert_eq!(
        ledger_pool_counter(&item_ledger, &self_actor, &staff_pool, 10).remaining(),
        7
    );
    wizard.encounter_ledger = item_ledger;
    let recharged = require_ok(
        engine.commit_staff_recharge(
            &wizard,
            &StaffRechargeRequest {
                actor: self_actor.clone(),
                staff_id: "staff_fire".into(),
                staff: staff.clone(),
                sacrificed_slot_level: 3,
                sacrificed_slot_pool: SlotPoolKind::General,
            },
        ),
        "PF1 staff recharge",
    );
    assert_eq!(recharged.resolution.new_charges, 8);
    assert_eq!(recharged.pool_after.remaining(), 8);
    assert!(recharged.play.ledger.is_some());
    recharged.play.apply_to(&mut wizard);
    let repeat_err = require_err(
        engine.commit_staff_recharge(
            &wizard,
            &StaffRechargeRequest {
                actor: self_actor.clone(),
                staff_id: "staff_fire".into(),
                staff,
                sacrificed_slot_level: 3,
                sacrificed_slot_pool: SlotPoolKind::General,
            },
        ),
        "second same-day staff recharge must fail via Table 7 lockout",
    );
    assert!(matches!(repeat_err, EngineError::RuleFailure(_)));

    // 2. Spell Defenses: Table 2 energy absorption pool + Table 3 Shield ward.
    let mut def_ledger = EncounterLedger::new();
    require_ok(
        register_energy_absorption_pool(&mut def_ledger, &self_actor, DamageKindTag::Fire, 40),
        "register fire absorption pool",
    );
    require_ok(
        record_spell_ward_in_ledger(
            &mut def_ledger,
            &self_actor,
            SpellWardKind::Shield,
            None,
            Some(10),
        ),
        "register Shield ward",
    );
    assert!(is_spell_ward_active_in_ledger(
        &def_ledger,
        &self_actor,
        SpellWardKind::Shield
    ));
    wizard.encounter_ledger = def_ledger;
    let dmg_out = require_ok(
        engine.apply_spell_damage_pipeline(
            &wizard,
            &self_actor,
            &DamagePipelineRequest {
                components: vec![RawDamageComponent {
                    label: "Fireball".into(),
                    dice: DiceTerm::new(6, 6, 0),
                    rolled_dice_sum: 24,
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
                    max_hp: 30,
                    current_hp: 30,
                    current_temp_hp: 0,
                    con_score: 12,
                    rage_hp_mode: None,
                },
            },
        ),
        "apply spell damage pipeline",
    );
    assert_eq!(dmg_out.report.component_traces[0].absorbed_amount, 24);
    assert_eq!(dmg_out.report.lethal_hp_applied, 0);
    assert!(dmg_out.play.ledger.is_some());
    dmg_out.play.apply_to(&mut wizard);
    assert_eq!(
        active_energy_absorption_pools(&wizard.encounter_ledger, &self_actor)
            .get(&DamageKindTag::Fire),
        Some(&16)
    );
}

#[test]
fn all_workspace_production_sources_have_zero_string_results_and_retired_engine_string_bridge() {
    let manifest = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let workspace_root = match manifest.parent().and_then(|p| p.parent()) {
        Some(root) => root,
        None => panic!("expected workspace root two levels above pcgen-engine"),
    };

    let mut files = Vec::new();
    for container in ["crates", "extensions"] {
        let container_dir = workspace_root.join(container);
        if !container_dir.is_dir() {
            continue;
        }
        let entries = require_ok(std::fs::read_dir(&container_dir), "read container dir");
        for entry in entries {
            let entry = require_ok(entry, "container entry");
            let src_dir = entry.path().join("src");
            if src_dir.is_dir() {
                collect_rs_files(&src_dir, &mut files);
            }
        }
    }
    files.sort();

    let mut total_files = 0usize;
    let mut string_result_violations = Vec::new();
    let mut legacy_boilerplate_violations = Vec::new();
    for path in &files {
        if path.file_name().and_then(|s| s.to_str()) == Some("tests.rs") {
            continue;
        }
        total_files += 1;
        let text = require_ok(std::fs::read_to_string(path), "read workspace source file");
        let prod = strip_cfg_test_items(&text);
        if contains_string_result_signature(&prod) {
            string_result_violations.push(path.display().to_string());
        }
        if prod.contains("trait LegacyExt")
            || prod.contains("trait LegacyResultExt")
            || prod.contains("fn map_legacy_check_error")
            || prod.contains("EngineError::from_legacy")
        {
            legacy_boilerplate_violations.push(path.display().to_string());
        }
    }
    assert!(
        total_files >= 350,
        "expected >= 350 workspace production source files across crates/*/src and extensions/*/src, scanned {total_files}"
    );
    assert!(
        string_result_violations.is_empty(),
        "production Result<_, String> remaining across workspace: {string_result_violations:?}"
    );
    assert!(
        legacy_boilerplate_violations.is_empty(),
        "legacy string-error bridge boilerplate remaining across workspace: {legacy_boilerplate_violations:?}"
    );

    let error_rs_path = workspace_root.join("crates/pcgen-engine-core/src/error.rs");
    let error_rs = require_ok(std::fs::read_to_string(&error_rs_path), "read error.rs");
    assert!(
        !error_rs.contains("impl From<EngineError> for String"),
        "impl From<EngineError> for String must remain permanently retired from error.rs"
    );
    assert!(
        !error_rs.contains("fn from_legacy"),
        "EngineError::from_legacy must remain permanently retired from error.rs"
    );
}

#[test]
fn divine_and_spirit_errors_classify_decision_status_accurately() {
    use pcgen_core::druid::DruidFallReason;

    let engine = official_engine();
    let draft = CharacterDraft {
        stats: default_stats(14, 12, 16),
        ..Default::default()
    };

    // Divine: blank Druid fall note / non-Druid -> InvalidInput/RuleFailure (Failed);
    // unknown Turn Undead self actor / bad d20 -> InvalidInput/RuleFailure (Failed).
    let druid_err = require_err(
        engine.record_druid_fall(&draft, DruidFallReason::AbandonedNature, "   "),
        "blank Druid fall note must fail",
    );
    assert!(matches!(
        druid_err,
        EngineError::InvalidInput(_) | EngineError::RuleFailure(_)
    ));
    assert_eq!(druid_err.decision_status(), DecisionStatus::Failed);

    let turn_bad_die = require_err(
        engine.turn_undead(&draft, 0, [3, 4]),
        "0 d20 on Turn Undead must fail",
    );
    assert!(matches!(
        turn_bad_die,
        EngineError::InvalidInput(_) | EngineError::RuleFailure(_)
    ));
    assert_eq!(turn_bad_die.decision_status(), DecisionStatus::Failed);

    // Spirit: Spirit Form without registered self -> MissingEvidence; with self but without Spirit Shaman 9 -> RuleFailure.
    let no_spirit_self = require_err(
        engine.activate_spirit_form(&draft, "test", false),
        "Spirit Form without registered self must fail as MissingEvidence",
    );
    assert!(matches!(no_spirit_self, EngineError::MissingEvidence(_)));
    assert_eq!(
        no_spirit_self.decision_status(),
        DecisionStatus::MissingEvidence
    );
    let mut spirit_actor_draft = draft.clone();
    spirit_actor_draft
        .class_play
        .scene
        .actors
        .insert("self".into(), living_scene_actor(0, 0));
    let no_spirit_form = require_err(
        engine.activate_spirit_form(&spirit_actor_draft, "test", false),
        "non-Spirit Shaman Spirit Form must fail as RuleFailure",
    );
    assert!(matches!(no_spirit_form, EngineError::RuleFailure(_)));
    assert_eq!(no_spirit_form.decision_status(), DecisionStatus::Failed);

    let bad_possession = require_err(
        engine.record_spirit_possession_at(&draft, "host", "spirit", 0, "   ", true),
        "blank Spirit possession source must fail as InvalidInput",
    );
    assert!(matches!(bad_possession, EngineError::InvalidInput(_)));
    assert_eq!(bad_possession.decision_status(), DecisionStatus::Failed);
}

#[test]
fn combat_martial_and_tactics_errors_classify_decision_status_accurately() {
    use pcgen_core::{
        combat::{AttackWardKind, WeaponMaterial, WeaponSetup},
        tactics::NinjaGhostMode,
    };
    use pcgen_engine::attack_wards::ExternalAttackWardRequest;

    let engine = official_engine();
    let draft = CharacterDraft {
        stats: default_stats(14, 12, 16),
        ..Default::default()
    };

    // Combat: out-of-range blind melee percentile -> InvalidInput; unregistered target -> MissingEvidence;
    // standing unregistered actor -> MissingEvidence; unknown weapon setup -> InvalidInput.
    let bad_pct = require_err(
        engine.queue_blind_melee(&draft, "foe", 0, None),
        "0 percentile on blind melee must fail as InvalidInput",
    );
    assert!(matches!(bad_pct, EngineError::InvalidInput(_)));
    assert_eq!(bad_pct.decision_status(), DecisionStatus::Failed);

    let missing_target = require_err(
        engine.queue_blind_melee(&draft, "unregistered_foe", 50, None),
        "unregistered blind melee target must fail as MissingEvidence",
    );
    assert!(matches!(missing_target, EngineError::MissingEvidence(_)));
    assert_eq!(
        missing_target.decision_status(),
        DecisionStatus::MissingEvidence
    );

    let missing_stand = require_err(
        engine.stand_actor_from_prone(&draft, "ghost_actor", true, true),
        "unregistered actor standing from prone must fail as MissingEvidence",
    );
    assert!(matches!(missing_stand, EngineError::MissingEvidence(_)));
    assert_eq!(
        missing_stand.decision_status(),
        DecisionStatus::MissingEvidence
    );

    let unknown_weapon = require_err(
        engine.save_weapon_setup(
            &draft,
            WeaponSetup {
                equipment: "nonexistent_blade".into(),
                enhancement: 0,
                masterwork: false,
                two_handed: false,
                material: WeaponMaterial::Ordinary,
                alignments: Vec::new(),
            },
        ),
        "unknown RAW weapon must fail as InvalidInput",
    );
    assert!(matches!(unknown_weapon, EngineError::InvalidInput(_)));
    assert_eq!(unknown_weapon.decision_status(), DecisionStatus::Failed);

    let missing_stench = require_err(
        engine.resolve_stench_exposure_optional(&draft, "missing_exposure", Some(12)),
        "unknown stench exposure must fail as MissingEvidence",
    );
    assert!(matches!(missing_stench, EngineError::MissingEvidence(_)));
    assert_eq!(
        missing_stench.decision_status(),
        DecisionStatus::MissingEvidence
    );

    // Martial / Stealth: invalid Stunning Fist d20 -> InvalidInput/RuleFailure; Ninja Ghost without levels -> RuleFailure.
    let bad_stun = require_err(
        engine.declare_stunning_fist(&draft, "foe", 0),
        "invalid Stunning Fist roll must fail",
    );
    assert!(matches!(
        bad_stun,
        EngineError::InvalidInput(_) | EngineError::RuleFailure(_)
    ));
    assert_eq!(bad_stun.decision_status(), DecisionStatus::Failed);

    let no_ninja = require_err(
        engine.activate_ninja_ghost(&draft, NinjaGhostMode::InvisibleStep, true, true),
        "non-Ninja Ghost Step must fail as RuleFailure",
    );
    assert!(matches!(no_ninja, EngineError::RuleFailure(_)));
    assert_eq!(no_ninja.decision_status(), DecisionStatus::Failed);

    // Tactics: unregistered external ward recipient -> MissingEvidence; registered recipient with blank ID/source -> InvalidInput; Knight Shield Block without levels -> RuleFailure.
    let missing_ward_target = require_err(
        engine.record_external_attack_ward(
            &draft,
            ExternalAttackWardRequest {
                id: "ward_1",
                target: "unregistered_ally",
                kind: AttackWardKind::EntropicShield,
                remaining_seconds: 60,
                source: "Cleric",
                actual_effect: true,
            },
        ),
        "unregistered attack ward recipient must fail as MissingEvidence",
    );
    assert!(matches!(
        missing_ward_target,
        EngineError::MissingEvidence(_)
    ));
    assert_eq!(
        missing_ward_target.decision_status(),
        DecisionStatus::MissingEvidence
    );

    let mut ward_draft = draft.clone();
    ward_draft
        .class_play
        .scene
        .actors
        .insert("ally".into(), living_scene_actor(1, 0));
    let bad_ward = require_err(
        engine.record_external_attack_ward(
            &ward_draft,
            ExternalAttackWardRequest {
                id: "   ",
                target: "ally",
                kind: AttackWardKind::EntropicShield,
                remaining_seconds: 60,
                source: "   ",
                actual_effect: true,
            },
        ),
        "blank attack ward id/source must fail as InvalidInput",
    );
    assert!(matches!(bad_ward, EngineError::InvalidInput(_)));
    assert_eq!(bad_ward.decision_status(), DecisionStatus::Failed);

    let no_knight = require_err(
        engine.designate_shield_block(&draft, "foe", true),
        "non-Knight Shield Block must fail as RuleFailure",
    );
    assert!(matches!(no_knight, EngineError::RuleFailure(_)));
    assert_eq!(no_knight.decision_status(), DecisionStatus::Failed);
}

#[test]
fn encounter_ledger_is_authoritative_for_divine_trackers() {
    use pcgen_core::{
        advancement::AdvancementLane,
        druid::{
            ShapeAnatomy, ShapeKind, ShapeMovement, ShapeMovementMode, ShapePhysicalScores,
            ShapeSize, WildShapeForm,
        },
        encounter_ledger::PoolKey,
        mechanisms::{ActorId, PoolId},
    };
    use pcgen_engine::{
        necromancy::ledger::{
            active_smite_evil_target, is_wild_shape_active_in_ledger, PALADIN_SMITE_EVIL_POOL_ID,
            WILD_SHAPE_POOL_ID,
        },
        primitives::pool::ledger_pool_counter,
    };

    let engine = official_engine();
    let self_actor = ActorId::new("self");

    // 1. Divine: Druid Wild Shape Table 2 pool & Table 3 clock authority.
    let mut druid = CharacterDraft {
        race_id: "Human".into(),
        alignment: "NG".into(),
        stats: default_stats(12, 12, 16),
        ..Default::default()
    };
    for lvl in 1..=5 {
        druid.advancement.push(AdvancementFrame::new(
            lvl,
            vec![AdvancementLane::primary("Druid", lvl, 8, 0)],
        ));
    }
    let mut self_druid = living_scene_actor(0, 0);
    self_druid.allied = true;
    self_druid.willing = true;
    druid
        .class_play
        .scene
        .actors
        .insert("self".into(), self_druid);
    druid.class_play.scene.health.insert(
        "self".into(),
        pcgen_core::class_play::HitPoints {
            maximum: 40,
            current: 30,
            temporary: 0,
            stable: true,
        },
    );
    let wolf = WildShapeForm {
        natural_attacks: Vec::new(),
        movement: Some(ShapeMovement {
            speeds: BTreeMap::from([(ShapeMovementMode::Walk, 50)]),
            flight_maneuverability: None,
        }),
        anatomy: Some(ShapeAnatomy {
            aquatic: false,
            intelligible_speech: false,
            humanlike_hands: false,
            can_use_trigger_items: false,
            natural_armor: 2,
            reach_feet: 5,
        }),
        physical: Some(ShapePhysicalScores {
            strength: 13,
            dexterity: 15,
            constitution: 15,
        }),
        name: "Wolf".into(),
        source: "SRD".into(),
        kind: ShapeKind::Animal,
        size: ShapeSize::Medium,
        hit_dice: 2,
        familiar: true,
        templated: false,
    };
    let shaped = require_ok(
        engine.start_wild_shape(&druid, wolf.clone()),
        "start Wild Shape",
    );
    assert!(shaped.ledger.is_some());
    shaped.apply_to(&mut druid);
    assert!(is_wild_shape_active_in_ledger(
        &druid.encounter_ledger,
        &self_actor
    ));
    assert_eq!(
        ledger_pool_counter(
            &druid.encounter_ledger,
            &self_actor,
            &PoolId::new(WILD_SHAPE_POOL_ID),
            1,
        )
        .remaining(),
        0
    );
    // Clearing ClassPlay daily mirror cannot bypass exhausted EncounterLedger Wild Shape pool.
    let reverted = require_ok(engine.end_wild_shape(&druid), "end Wild Shape");
    assert!(reverted.ledger.is_some());
    reverted.apply_to(&mut druid);
    assert!(!is_wild_shape_active_in_ledger(
        &druid.encounter_ledger,
        &self_actor
    ));
    let mut tampered_druid = druid.clone();
    tampered_druid.class_play.scene.resources.daily.clear();
    let second_shape = require_err(
        engine.start_wild_shape(&tampered_druid, wolf),
        "EncounterLedger must reject second Wild Shape after 1/day pool exhausted",
    );
    assert!(matches!(second_shape, EngineError::RuleFailure(_)));

    // 2. Divine: Paladin Smite Evil Table 2 pool & Table 4 relational mark authority.
    let mut paladin = CharacterDraft {
        race_id: "Human".into(),
        alignment: "LG".into(),
        stats: default_stats(16, 10, 12),
        ..Default::default()
    };
    for lvl in 1..=5 {
        paladin.advancement.push(AdvancementFrame::new(
            lvl,
            vec![AdvancementLane::primary("Paladin", lvl, 10, 0)],
        ));
    }
    let mut self_pal = living_scene_actor(0, 0);
    self_pal.allied = true;
    self_pal.willing = true;
    paladin
        .class_play
        .scene
        .actors
        .insert("self".into(), self_pal);
    paladin
        .class_play
        .scene
        .actors
        .insert("fiend".into(), living_scene_actor(1, 0));
    paladin
        .class_play
        .scene
        .actor_evil
        .insert("fiend".into(), true);
    let smite = require_ok(
        engine.declare_smite_evil(&paladin, "fiend"),
        "declare Smite Evil",
    );
    assert!(smite.ledger.is_some());
    smite.apply_to(&mut paladin);
    assert_eq!(
        active_smite_evil_target(&paladin.encounter_ledger, &self_actor),
        Some(ActorId::new("fiend"))
    );
    assert!(paladin.encounter_ledger.pools.contains_key(&PoolKey::new(
        self_actor.clone(),
        PoolId::new(PALADIN_SMITE_EVIL_POOL_ID),
    )));
    paladin.class_play.scene.resources.daily.clear();
    let dup_smite = require_err(
        engine.declare_smite_evil(&paladin, "fiend"),
        "active Table 4 Smite mark must block re-declaring even if ClassPlay mirror cleared",
    );
    assert!(matches!(dup_smite, EngineError::RuleFailure(_)));
}

#[test]
fn encounter_ledger_is_authoritative_for_spirit_trackers() {
    use pcgen_core::{
        advancement::AdvancementLane,
        encounter_ledger::RelationalMarkKey,
        mechanisms::{ActorId, PoolId},
    };
    use pcgen_engine::{
        primitives::pool::ledger_pool_counter,
        spirit_shaman::ledger::{
            is_spirit_blessing_active, is_spirit_blessing_suppressed, is_spirit_form_active,
            SPIRIT_BLESSING_WARD_MARK_KIND, SPIRIT_FORM_POOL_ID,
        },
    };

    let engine = official_engine();
    let self_actor = ActorId::new("self");

    // Spirit: Spirit Form Table 2 pool + Table 3 clock + Blessing Table 4 ward & Table 8 suppression.
    let mut shaman = CharacterDraft {
        race_id: "Human".into(),
        alignment: "NG".into(),
        stats: default_stats(16, 10, 16),
        ..Default::default()
    };
    for lvl in 1..=9 {
        shaman.advancement.push(AdvancementFrame::new(
            lvl,
            vec![AdvancementLane::primary("Spirit Shaman", lvl, 8, 0)],
        ));
    }
    let mut self_shaman = living_scene_actor(0, 0);
    self_shaman.allied = true;
    self_shaman.willing = true;
    shaman
        .class_play
        .scene
        .actors
        .insert("self".into(), self_shaman);
    shaman.class_play.scene.encounter.combat.insert(
        "self".into(),
        pcgen_core::class_play::CombatFacts {
            fear_immune: false,
            touch_ac: 11,
            hit_dice: 9,
            intelligence: 10,
            sense_motive: 0,
            base_attack_bonus: 6,
        },
    );
    let mut blessing_draft = shaman.clone();
    let form = require_ok(
        engine.activate_spirit_form(&shaman, "Spirit Form", false),
        "activate Spirit Form",
    );
    assert!(form.ledger.is_some());
    form.apply_to(&mut shaman);
    assert!(is_spirit_form_active(&shaman.encounter_ledger, &self_actor));
    assert_eq!(
        ledger_pool_counter(
            &shaman.encounter_ledger,
            &self_actor,
            &PoolId::new(SPIRIT_FORM_POOL_ID),
            1,
        )
        .remaining(),
        0
    );
    let mut cleared_shaman = shaman.clone();
    cleared_shaman.class_play.spirit.spirit_forms.clear();
    cleared_shaman.class_play.scene.resources.daily.clear();
    let dup_form = require_err(
        engine.activate_spirit_form(&cleared_shaman, "Spirit Form", false),
        "EncounterLedger must reject duplicate Spirit Form even if ClassPlay mirror cleared",
    );
    assert!(matches!(dup_form, EngineError::RuleFailure(_)));

    let began = require_ok(
        engine.begin_spirit_blessing(
            &blessing_draft,
            "Blessing of the Spirits",
            None,
            true,
            false,
        ),
        "begin spirit blessing",
    );
    began.apply_to(&mut blessing_draft);
    blessing_draft.class_play.scene.encounter.seconds += 600;
    let blessed = require_ok(
        engine.complete_spirit_blessing(&blessing_draft, true, "Blessing of the Spirits"),
        "complete Spirit Blessing",
    );
    assert!(blessed.ledger.is_some());
    blessed.apply_to(&mut blessing_draft);
    assert!(is_spirit_blessing_active(
        &blessing_draft.encounter_ledger,
        &self_actor
    ));
    assert!(blessing_draft
        .encounter_ledger
        .relational_marks
        .contains_key(&RelationalMarkKey::new(
            self_actor.clone(),
            SPIRIT_BLESSING_WARD_MARK_KIND,
            self_actor.clone(),
        )));
    let suppressed = require_ok(
        engine.manage_spirit_blessing(&blessing_draft, "suppress", "Antimagic Field", true),
        "suppress Spirit Blessing",
    );
    assert!(suppressed.ledger.is_some());
    suppressed.apply_to(&mut blessing_draft);
    assert!(is_spirit_blessing_suppressed(
        &blessing_draft.encounter_ledger,
        &self_actor
    ));
}

#[test]
fn encounter_ledger_is_authoritative_for_combat_and_martial_trackers() {
    use pcgen_core::{
        advancement::AdvancementLane,
        mechanisms::{ActorId, ConditionId},
        tactics::NinjaGhostMode,
    };
    use pcgen_engine::{
        attack_wards::combat_ledger::{
            is_confusion_active_in_ledger, CombatConditionRequest, ConditionSuppressionPreset,
            COMBAT_CONDITION_CLOCK_PREFIX,
        },
        monk_actions::ledger::{
            martial_pool_counter, NINJA_GHOST_CLOCK_ID, NINJA_KI_POOL_ID, STUNNING_FIST_POOL_ID,
        },
        primitives::timed::is_sustained_clock_active,
    };

    let engine = official_engine();
    let self_actor = ActorId::new("self");

    // 1. Combat: Table 8 condition + Table 3 clock + non-destructive Unbreakable Heart suppression.
    let mut combat_draft = CharacterDraft {
        stats: default_stats(12, 12, 12),
        ..Default::default()
    };
    let mut self_c = living_scene_actor(0, 0);
    self_c.allied = true;
    self_c.willing = true;
    combat_draft
        .class_play
        .scene
        .actors
        .insert("self".into(), self_c.clone());
    let applied = require_ok(
        engine.apply_combat_condition(
            &combat_draft,
            CombatConditionRequest {
                target: "self",
                instance_key: "conf_spell",
                condition_name: "confused",
                source: "Confusion",
                duration_rounds: Some(5),
            },
        ),
        "apply confused condition",
    );
    assert!(applied.ledger.is_some());
    applied.apply_to(&mut combat_draft);
    assert!(is_confusion_active_in_ledger(
        &combat_draft.encounter_ledger,
        &self_actor
    ));
    assert!(is_sustained_clock_active(
        &combat_draft.encounter_ledger,
        &self_actor,
        &format!("{COMBAT_CONDITION_CLOCK_PREFIX}conf_spell"),
    ));
    let masked = require_ok(
        engine.suppress_combat_conditions(
            &combat_draft,
            "self",
            ConditionSuppressionPreset::UnbreakableHeart,
            Some(2),
        ),
        "apply Unbreakable Heart suppression mask",
    );
    assert!(masked.ledger.is_some());
    masked.apply_to(&mut combat_draft);
    assert!(!is_confusion_active_in_ledger(
        &combat_draft.encounter_ledger,
        &self_actor
    ));
    require_ok(
        combat_draft.encounter_ledger.advance_rounds(2),
        "advance suppression expiry",
    );
    assert!(is_confusion_active_in_ledger(
        &combat_draft.encounter_ledger,
        &self_actor
    ));

    // 2. Martial / Stealth: Monk Stunning Fist pool & Ninja Ghost Step pool/clock authority.
    let mut monk = CharacterDraft {
        race_id: "Human".into(),
        alignment: "LG".into(),
        stats: default_stats(10, 10, 14),
        ..Default::default()
    };
    monk.advancement.push(AdvancementFrame::new(
        1,
        vec![AdvancementLane::primary("Monk", 1, 8, 0)],
    ));
    monk.abilities.push(("FEAT".into(), "Stunning Fist".into()));
    monk.class_play
        .scene
        .actors
        .insert("self".into(), self_c.clone());
    monk.class_play
        .scene
        .actors
        .insert("bandit".into(), living_scene_actor(1, 0));
    let stun = require_ok(
        engine.declare_stunning_fist(&monk, "bandit", 10),
        "declare Stunning Fist",
    );
    assert!(stun.ledger.is_some());
    stun.apply_to(&mut monk);
    assert_eq!(
        martial_pool_counter(&monk.encounter_ledger, STUNNING_FIST_POOL_ID, 1).remaining(),
        0
    );
    // Even with ClassPlay daily counter cleared, EncounterLedger blocks 2nd 1/day Stunning Fist.
    monk.class_play.scene.resources.daily.clear();
    let second_stun = require_err(
        engine.declare_stunning_fist(&monk, "bandit", 10),
        "EncounterLedger must reject second 1/day Stunning Fist",
    );
    assert!(matches!(second_stun, EngineError::RuleFailure(_)));

    let mut ninja = CharacterDraft {
        race_id: "Human".into(),
        alignment: "N".into(),
        stats: default_stats(10, 12, 16),
        ..Default::default()
    };
    for lvl in 1..=2 {
        ninja.advancement.push(AdvancementFrame::new(
            lvl,
            vec![AdvancementLane::primary("Ninja", lvl, 6, 0)],
        ));
    }
    ninja
        .class_play
        .scene
        .actors
        .insert("self".into(), self_c.clone());
    let ghost = require_ok(
        engine.activate_ninja_ghost(&ninja, NinjaGhostMode::InvisibleStep, true, true),
        "activate Ninja Ghost Step",
    );
    assert!(ghost.ledger.is_some());
    ghost.apply_to(&mut ninja);
    assert_eq!(
        martial_pool_counter(&ninja.encounter_ledger, NINJA_KI_POOL_ID, 0).spent,
        1
    );
    assert!(is_sustained_clock_active(
        &ninja.encounter_ledger,
        &self_actor,
        NINJA_GHOST_CLOCK_ID,
    ));
    assert!(ninja
        .encounter_ledger
        .has_effective_condition(&self_actor, &ConditionId::new("invisible")));
}

#[test]
fn encounter_ledger_is_authoritative_for_tactics_trackers() {
    use pcgen_core::{
        actions::ReactiveActions, advancement::AdvancementLane, combat::AttackWardKind,
        encounter_ledger::RelationalMarkKey, mechanisms::ActorId, tactics::ShieldAllyMitigation,
    };
    use pcgen_engine::{
        attack_wards::ExternalAttackWardRequest,
        knight_defense::ledger::{
            is_external_attack_ward_active, is_shield_ally_active, SHIELD_ALLY_MARK_KIND,
            SHIELD_BLOCK_MARK_KIND,
        },
    };

    let engine = official_engine();
    let self_actor = ActorId::new("self");
    let mut self_c = living_scene_actor(0, 0);
    self_c.allied = true;
    self_c.willing = true;
    self_c.space = 1;

    // Tactics: Knight Shield Block / Shield Ally marks & clocks + External Attack Ward authority.
    let mut knight = CharacterDraft {
        race_id: "Human".into(),
        alignment: "LG".into(),
        stats: default_stats(14, 10, 12),
        ..Default::default()
    };
    for lvl in 1..=6 {
        knight.advancement.push(AdvancementFrame::new(
            lvl,
            vec![AdvancementLane::primary("Knight", lvl, 12, 0)],
        ));
    }
    knight.class_play.scene.actors.insert("self".into(), self_c);
    let mut ally = living_scene_actor(1, 0);
    ally.allied = true;
    ally.willing = true;
    ally.space = 1;
    knight.class_play.scene.actors.insert("ally".into(), ally);
    let mut ogre = living_scene_actor(2, 0);
    ogre.space = 1;
    knight.class_play.scene.actors.insert("ogre".into(), ogre);
    knight.class_play.combat.tactics.reactive_actions = Some(ReactiveActions {
        turn: 1,
        own_turn_open: true,
        swift_used: false,
        blocked_through_turn: None,
        turn_ids: std::collections::BTreeSet::new(),
    });
    let sb = require_ok(
        engine.designate_shield_block(&knight, "ogre", true),
        "designate Shield Block",
    );
    assert!(sb.ledger.is_some());
    sb.apply_to(&mut knight);
    assert!(knight
        .encounter_ledger
        .relational_marks
        .contains_key(&RelationalMarkKey::new(
            self_actor.clone(),
            SHIELD_BLOCK_MARK_KIND,
            ActorId::new("ogre"),
        )));
    let sa = require_ok(
        engine.activate_shield_ally(&knight, "ally", ShieldAllyMitigation::AfterAllyDr, true),
        "activate Shield Ally",
    );
    assert!(sa.ledger.is_some());
    sa.apply_to(&mut knight);
    assert!(is_shield_ally_active(&knight.encounter_ledger, &self_actor));
    assert!(knight
        .encounter_ledger
        .relational_marks
        .contains_key(&RelationalMarkKey::new(
            self_actor.clone(),
            SHIELD_ALLY_MARK_KIND,
            ActorId::new("ally"),
        )));
    // Clearing ClassPlay Shield Ally mirror cannot bypass active Table 3 clock.
    let mut cleared_knight = knight.clone();
    cleared_knight.class_play.combat.tactics.shield_ally = None;
    let dup_sa = require_err(
        engine.activate_shield_ally(
            &cleared_knight,
            "ally",
            ShieldAllyMitigation::AfterAllyDr,
            true,
        ),
        "active Shield Ally clock must reject reactivation",
    );
    assert!(matches!(dup_sa, EngineError::RuleFailure(_)));

    let ward = require_ok(
        engine.record_external_attack_ward(
            &knight,
            ExternalAttackWardRequest {
                id: "ward_entropic",
                target: "ally",
                kind: AttackWardKind::EntropicShield,
                remaining_seconds: 60,
                source: "Cleric ally",
                actual_effect: true,
            },
        ),
        "record external attack ward",
    );
    assert!(ward.ledger.is_some());
    ward.apply_to(&mut knight);
    assert!(is_external_attack_ward_active(
        &knight.encounter_ledger,
        &ActorId::new("ally"),
        "ward_entropic",
    ));
}

#[test]
fn pcgen_engine_sources_have_zero_with_ledger_dual_track_declarations() {
    let manifest = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let src_dir = manifest.join("src");
    let mut files = Vec::new();
    collect_rs_files(&src_dir, &mut files);
    assert!(
        !files.is_empty(),
        "expected Rust sources under {}",
        src_dir.display()
    );

    let mut offenders = Vec::new();
    for path in files {
        let raw = require_ok(
            std::fs::read_to_string(&path),
            &format!("read {}", path.display()),
        );
        let cleaned = strip_comments_and_strings(&raw);
        for (idx, line) in cleaned.lines().enumerate() {
            if let Some(after_fn) = line.split("fn ").nth(1) {
                let fn_name: String = after_fn
                    .trim_start()
                    .chars()
                    .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                    .collect();
                if fn_name.contains("_with_ledger") {
                    offenders.push(format!("{}:{}: fn {fn_name}", path.display(), idx + 1));
                }
            }
        }
    }

    assert!(
        offenders.is_empty(),
        "Found dual-track *_with_ledger function declarations in crates/pcgen-engine/src:\n{}",
        offenders.join("\n")
    );
}

#[test]
fn triaged_not_implemented_gaps_and_needs_ruling_sites_behave_accurately() {
    use pcgen_core::character::DivineMindPatron;
    use pcgen_core::domain::DeityDefinition;
    use pcgen_core::hexblade::FamiliarTouchDesignation;
    use pcgen_core::AdvancementLane;

    let engine = official_engine();

    // 1. Filled rule gap: Monk unarmed damage supports all 9 SRD size ranks (Fine 0..=Colossal 8).
    let mut monk = CharacterDraft::default();
    for lvl in 1..=20 {
        monk.advancement.push(AdvancementFrame::new(
            lvl,
            vec![AdvancementLane::primary("Monk", lvl, 8, 0)],
        ));
    }
    assert_eq!(
        require_ok(engine.monk_unarmed_damage_dice(&monk, 0), "Fine monk"),
        Some((1, 8))
    );
    assert_eq!(
        require_ok(engine.monk_unarmed_damage_dice(&monk, 2), "Tiny monk"),
        Some((2, 6))
    );
    assert_eq!(
        require_ok(engine.monk_unarmed_damage_dice(&monk, 4), "Medium monk"),
        Some((2, 10))
    );
    assert_eq!(
        require_ok(engine.monk_unarmed_damage_dice(&monk, 6), "Huge monk"),
        Some((6, 8))
    );
    assert_eq!(
        require_ok(engine.monk_unarmed_damage_dice(&monk, 8), "Colossal monk"),
        Some((12, 8))
    );
    let invalid_rank = require_err(
        engine.monk_unarmed_damage_dice(&monk, 9),
        "size rank 9 must fail as InvalidInput",
    );
    assert!(matches!(invalid_rank, EngineError::InvalidInput(_)));

    // 2. Reclassified NeedsRuling: familiar holding touch charge accidental object contact.
    let mut touch_draft = CharacterDraft::default();
    touch_draft.class_play.companions.familiar_touch_designation = Some(FamiliarTouchDesignation {
        casting: "cast-1".to_string(),
        familiar: "familiar".to_string(),
        seconds: 0,
        unavailable: None,
    });
    let touch_err = require_err(
        engine.record_charge_object_contact(&touch_draft),
        "familiar accidental object contact must classify as NeedsRuling",
    );
    assert!(matches!(touch_err, EngineError::NeedsRuling(_)));
    assert_eq!(touch_err.decision_status(), DecisionStatus::NeedsRuling);

    // 3. Reclassified NeedsRuling: custom campaign deity not in CPsi Table 1-4 for Divine Mind.
    let mut pack = engine.pack().clone();
    let mut custom_deity = DeityDefinition::new("homebrew_star_lord", "Homebrew Star Lord");
    custom_deity.alignment = Some("NG".to_string());
    pack.deities
        .insert("homebrew_star_lord".to_string(), custom_deity);
    let custom_engine = Engine::new(pack);
    let mut dm_draft = CharacterDraft {
        alignment: "NG".to_string(),
        divine_mind_patron: Some(DivineMindPatron {
            deity: "homebrew_star_lord".to_string(),
            deity_alignment: "NG".to_string(),
            character_alignment: "NG".to_string(),
            character_level: 1,
            source: "campaign".to_string(),
        }),
        ..Default::default()
    };
    dm_draft.advancement.push(AdvancementFrame::new(
        1,
        vec![AdvancementLane::primary("Divine Mind", 1, 10, 0)],
    ));
    let mantle_err = require_err(
        custom_engine.divine_mind_mantle_options(&dm_draft),
        "custom campaign deity not in CPsi Table 1-4 must classify as NeedsRuling",
    );
    assert!(matches!(mantle_err, EngineError::NeedsRuling(_)));
    assert_eq!(mantle_err.decision_status(), DecisionStatus::NeedsRuling);
}
