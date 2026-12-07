use super::ops::{
    choice, hide_context, non_empty_field, parse_impairments, parse_woodland_steps, TrackingOp,
};
use super::{execute, render};
use crate::forms::{FormError, NoticeBadge};
use pcgen_core::build::DecisionStatus;
use pcgen_core::tracking::{TrackSize, TrackSurface, TrackingPace, TrailPresence};
use pcgen_core::{AdvancementFrame, CompiledRulePack, SkillDefinition, StatDefinition};
use pcgen_engine::{CharacterDraft, Engine};
use std::collections::BTreeMap;

fn form(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
    pairs
        .iter()
        .map(|(k, v)| ((*k).to_string(), (*v).to_string()))
        .collect()
}

fn empty_engine() -> Engine {
    let mut pack = CompiledRulePack::default();
    for (id, name) in [("WIS", "Wisdom"), ("DEX", "Dexterity")] {
        pack.stats.insert(
            id.into(),
            StatDefinition {
                id: id.into(),
                name: name.into(),
                modifier_formula: Some("floor(SCORE/2)-5".into()),
            },
        );
    }
    for (skill, stat) in [("Survival", "WIS"), ("Hide", "DEX"), ("Spot", "WIS")] {
        let mut def = SkillDefinition::new(skill, skill);
        def.key_stat = Some(stat.into());
        pack.skills.insert(skill.into(), def);
    }
    Engine::new(pack)
}

fn minimal_draft() -> CharacterDraft {
    let mut draft = CharacterDraft::default();
    draft.stats.insert("WIS".into(), 10);
    draft.stats.insert("DEX".into(), 10);
    draft
}

#[test]
fn parses_all_bc09fc4_tracking_ops() {
    let cases = [
        ("age_transition", TrackingOp::AgeTransition),
        ("hide_opposed", TrackingOp::HideOpposed),
        ("hide_eligibility", TrackingOp::HideEligibility),
        ("scout_flawless_stride", TrackingOp::ScoutFlawlessStride),
        ("woodland_stride_move", TrackingOp::WoodlandStrideMove),
        ("undergrowth", TrackingOp::Undergrowth),
        ("trail_presence", TrackingOp::TrailPresence),
        ("tracking", TrackingOp::Tracking),
    ];

    for (raw, expected) in cases {
        assert_eq!(TrackingOp::parse(raw), Ok(expected));
        assert_eq!(TrackingOp::from_form(&form(&[("op", raw)])), Ok(expected));
        // Trimmed whitespace on `op` stays wire-compatible with `forms::value`.
        assert_eq!(
            TrackingOp::from_form(&form(&[("op", &format!("  {raw}  "))])),
            Ok(expected)
        );
    }
}

#[test]
fn rejects_missing_or_unknown_tracking_ops() {
    let missing = TrackingOp::from_form(&BTreeMap::new()).unwrap_err();
    assert_eq!(missing, FormError::invalid_field("Missing op"));
    assert_eq!(missing.decision_status(), DecisionStatus::Failed);
    assert_eq!(missing.notice_badge(), NoticeBadge::InvalidInput);
    for invalid in ["", "unknown_op", "AGE_TRANSITION", "hide", "tracking_extra"] {
        assert_eq!(
            TrackingOp::parse(invalid),
            Err(FormError::invalid_field("Unknown operation"))
        );
        assert_eq!(
            TrackingOp::from_form(&form(&[("op", invalid)])),
            Err(FormError::invalid_field("Unknown operation"))
        );
    }
}

#[test]
fn execute_rejects_unknown_op_and_revision_overflow() {
    let engine = empty_engine();
    let draft = CharacterDraft::default();

    let err = execute(&engine, &draft, &form(&[("op", "not_a_tracking_op")])).unwrap_err();
    assert_eq!(err, "Unknown operation");

    let missing = execute(&engine, &draft, &BTreeMap::new()).unwrap_err();
    assert_eq!(missing, "Missing op");

    let mut overflow_draft = CharacterDraft::default();
    overflow_draft.class_play.revision = u64::MAX;
    let overflow =
        execute(&engine, &overflow_draft, &form(&[("op", "trail_presence")])).unwrap_err();
    assert_eq!(overflow, "Revision overflow");
}

#[test]
fn parses_helpers_with_wire_compatibility() {
    let ctx_empty = hide_context(&BTreeMap::new());
    assert!(!ctx_empty.natural_terrain);
    assert!(!ctx_empty.cover_or_concealment);
    assert!(!ctx_empty.observed);
    assert!(!ctx_empty.diversion);
    assert!(!ctx_empty.hiding_place_reachable);

    let ctx_full = hide_context(&form(&[
        ("natural", "on"),
        ("cover", "on"),
        ("observed", "on"),
        ("diversion", "on"),
        ("reachable", "on"),
    ]));
    assert!(ctx_full.natural_terrain);
    assert!(ctx_full.cover_or_concealment);
    assert!(ctx_full.observed);
    assert!(ctx_full.diversion);
    assert!(ctx_full.hiding_place_reachable);

    assert_eq!(
        parse_impairments(&form(&[("impairments", "  thorns \n\n  mud  \n   ")])),
        vec!["thorns".to_string(), "mud".to_string()]
    );
    assert!(parse_impairments(&BTreeMap::new()).is_empty());

    assert_eq!(
        parse_woodland_steps(&form(&[("woodland_steps", "[[0,0],[1,0]]")])).unwrap(),
        vec![[0, 0], [1, 0]]
    );
    assert_eq!(
        parse_woodland_steps(&BTreeMap::new()).unwrap_err(),
        "Missing woodland_steps"
    );
    let bad_route = parse_woodland_steps(&form(&[("woodland_steps", "bad")])).unwrap_err();
    assert!(matches!(bad_route, FormError::InvalidField(_)));
    assert!(bad_route
        .to_string()
        .starts_with("Invalid Woodland Stride route:"));

    let fields = form(&[
        ("empty", ""),
        ("spaces", "   \t\n "),
        ("keep_padding", "  event-1  "),
    ]);
    assert_eq!(non_empty_field(&fields, "missing"), None);
    assert_eq!(non_empty_field(&fields, "empty"), None);
    assert_eq!(non_empty_field(&fields, "spaces"), None);
    assert_eq!(
        non_empty_field(&fields, "keep_padding"),
        Some("  event-1  ")
    );

    let choices = form(&[
        ("presence", "trackless_step"),
        ("surface", "very_soft"),
        ("largest_size", "large"),
        ("pace", "half"),
        ("bad", "bogus"),
    ]);
    assert_eq!(
        choice::<TrailPresence>(&choices, "presence").unwrap(),
        TrailPresence::TracklessStep
    );
    assert!(matches!(
        choice::<TrackSurface>(&choices, "surface").unwrap(),
        TrackSurface::VerySoft
    ));
    assert_eq!(
        choice::<TrackSize>(&choices, "largest_size").unwrap(),
        TrackSize::Large
    );
    assert_eq!(
        choice::<TrackingPace>(&choices, "pace").unwrap(),
        TrackingPace::Half
    );
    assert_eq!(
        choice::<TrailPresence>(&choices, "bad").unwrap_err(),
        "Invalid bad"
    );
    assert_eq!(
        choice::<TrailPresence>(&choices, "missing").unwrap_err(),
        "Missing missing"
    );
}

#[test]
fn execute_dispatches_each_tracking_op_domain_handler() {
    let engine = empty_engine();
    let draft = minimal_draft();

    let hide = execute(
        &engine,
        &draft,
        &form(&[
            ("op", "hide_eligibility"),
            ("natural", "on"),
            ("cover", "on"),
        ]),
    )
    .unwrap();
    assert_eq!(hide.state.revision, 1);
    assert!(!hide.facts.is_empty());

    let undergrowth = execute(
        &engine,
        &draft,
        &form(&[
            ("op", "undergrowth"),
            ("undergrowth", "on"),
            ("cost", "2"),
            ("damage", "0"),
        ]),
    )
    .unwrap();
    assert!(undergrowth.success);
    assert!(undergrowth.facts[0].contains("Woodland stride applies:"));

    let trail = execute(
        &engine,
        &draft,
        &form(&[("op", "trail_presence"), ("natural", "on")]),
    )
    .unwrap();
    assert!(trail.success);
    assert!(trail.facts[0].contains("Trail presence for this journey:"));

    let tracking = execute(
        &engine,
        &draft,
        &form(&[
            ("op", "tracking"),
            ("presence", "present"),
            ("surface", "soft"),
            ("largest_size", "medium"),
            ("pace", "normal"),
            ("creatures", "1"),
            ("age_hours", "0"),
            ("rain_hours", "0"),
            ("die", "10"),
        ]),
    )
    .unwrap();
    assert!(tracking.facts[0].contains("Tracking total"));

    assert_eq!(
        execute(
            &engine,
            &draft,
            &form(&[("op", "age_transition"), ("age_stage", "invalid_stage")]),
        )
        .unwrap_err(),
        "Invalid age stage"
    );
    assert_eq!(
        execute(
            &engine,
            &draft,
            &form(&[
                ("op", "hide_opposed"),
                ("observer", "guard"),
                ("hide_die", "10"),
                ("spot_die", "10"),
                ("spot_bonus", "abc"),
                ("movement_penalty", "0"),
            ]),
        )
        .unwrap_err(),
        "Invalid observer Spot modifier"
    );
    let flawless = execute(
        &engine,
        &draft,
        &form(&[
            ("op", "scout_flawless_stride"),
            ("cost", "2"),
            ("damage", "0"),
            ("impairments", "mud\n"),
        ]),
    )
    .unwrap();
    assert!(!flawless.success);
    assert!(flawless.facts[0].contains("Flawless Stride applies false"));
    assert!(flawless.facts[0].contains("mud"));
    assert!(execute(
        &engine,
        &draft,
        &form(&[
            ("op", "woodland_stride_move"),
            ("woodland_steps", "not-json"),
        ]),
    )
    .unwrap_err()
    .to_string()
    .starts_with("Invalid Woodland Stride route:"));
}

#[test]
fn render_emits_core_tracking_and_class_sections() {
    let engine = empty_engine();
    let mut draft = CharacterDraft::default();
    let mut base_html = String::new();
    render(&mut base_html, "char-1", &draft, &engine);
    for op in [
        "native_initiative",
        "grapple_escape_skill",
        "feint_ac_provenance",
        "incorporeal_melee_queue",
        "native_melee_flank",
        "nonlethal_wounds",
        "single_ray_deliver",
        "encounter_familiar",
        "confusion_cannot_act",
        "reactive_init",
        "grappled_casting_check",
        "cast_arcane_failure_roll",
        "hide_eligibility",
        "hide_opposed",
        "undergrowth",
        "woodland_stride_move",
        "age_transition",
        "tracking",
        "trail_presence",
    ] {
        assert!(
            base_html.contains(&format!("name=\"op\" value=\"{op}\"")),
            "missing op {op} in rendered HTML"
        );
    }

    for (level, class_id) in [
        (1, "Cleric"),
        (1, "Bard"),
        (4, "Hexblade"),
        (1, "Duskblade"),
        (12, "Lurk"),
        (20, "Favored Soul"),
        (20, "Monk"),
        (4, "Divine Mind"),
        (14, "Dragon Shaman"),
        (15, "Spellthief"),
        (12, "Warlock"),
        (11, "Swashbuckler"),
        (1, "Rogue"),
        (16, "Ninja"),
        (18, "Scout"),
    ] {
        draft
            .advancement
            .push(AdvancementFrame::single(1, class_id, level, 0, 0));
    }
    let mut full_html = String::new();
    render(&mut full_html, "char-1", &draft, &engine);
    for class_op in [
        "cleric_faith_event",
        "bardic_knack_select",
        "dark_companion_select",
        "duskblade_ghost_sound",
        "lurk_stygian_activate",
        "favored_soul_wings",
        "monk_ki_suppression",
        "divine_mind_patron",
        "dragon_totem_begin",
        "spelltheft_effect_touch",
        "warlock_blast_deliver",
        "swashbuckler_dodge_target",
        "rogue_sneak_queue",
        "ninja_poison_apply",
        "scout_flawless_stride",
    ] {
        assert!(
            full_html.contains(&format!("name=\"op\" value=\"{class_op}\"")),
            "missing class op {class_op} in rendered HTML"
        );
    }
}
