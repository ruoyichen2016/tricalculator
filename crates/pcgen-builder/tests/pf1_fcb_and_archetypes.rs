//! Integration tests for per-level fractional Favored Class Bonus (`FCB`) creation,
//! level-up, strict per-key isolation, `FavoredClassLens` enforcement, `SAVE_SCHEMA = 3`
//! persistence round-trips, and commutative `SlotTree ⊗` multi-archetype conflict preview.

use pcgen_builder::{
    create_draft, evaluate_draft_fcbs, format_fcb_progress_label, level_up_draft,
    load_current_and_verify_bytes, parse_fcb_spec, preview_archetype_stack,
    preview_draft_archetypes, validate_archetype_stack, BuilderError, CharacterRepository,
    CreateRequest, LevelUpRequest, NativeSaveEnvelope, SAVE_SCHEMA,
};
use pcgen_core::coords::{ChannelId, LensId, SlotPath};
use pcgen_core::decisions::{FcbChoice, FcbChoiceTarget};
use pcgen_core::rational::Rational;
use pcgen_core::rule_lens::RuleLens;
use pcgen_core::{CompiledRulePack, VariantDefinition};
use pcgen_import::lower_records;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

fn rat(n: i64, d: i64) -> Rational {
    match Rational::new(n, d) {
        Ok(val) => val,
        Err(err) => panic!("invalid test rational {n}/{d}: {err}"),
    }
}

fn temp_repo_dir(label: &str) -> PathBuf {
    static SEQ: AtomicU64 = AtomicU64::new(0);
    let n = SEQ.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "pcgen-builder-pf1-ux-{label}-{}-{n}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    if let Err(err) = std::fs::create_dir_all(&dir) {
        panic!("failed to create temp repo dir: {err}");
    }
    dir
}

fn pf1_test_pack() -> CompiledRulePack {
    let (mut pack, _) = lower_records(Some("pf1".to_string()), Vec::new(), &[]);
    pack.rule_lenses
        .insert(LensId::new("pf1_core"), RuleLens::pf1_core());
    pack.rule_lenses
        .insert(LensId::new("dnd35"), RuleLens::dnd35());
    pack.default_lens_id = Some(LensId::new("pf1_core"));

    for race_id in ["Human", "Elf", "Half-Elf"] {
        pack.races.insert(
            race_id.to_string(),
            pcgen_core::domain::RaceDefinition::new(race_id, race_id),
        );
    }
    for class_id in ["Fighter", "Rogue", "Slayer", "Inquisitor", "Magus", "Monk"] {
        let mut def = pcgen_core::domain::ClassDefinition::new(class_id, class_id);
        def.hit_die = "d8".to_string();
        def.max_level = 20;
        pack.classes.insert(class_id.to_string(), def);
    }

    // Two conflicting Fighter archetypes both replacing Bravery.
    let mut thf =
        VariantDefinition::new("pf1_crb:archetype:two_handed_fighter", "Two-Handed Fighter");
    thf.applies_to = Some("Fighter".to_string());
    thf.replaces = vec!["Bravery".to_string(), "Armor Training 1".to_string()];
    thf.grants = vec!["Shattering Strike|PRECLASS:1,Fighter=2".to_string()];
    pack.variants.insert(thf.id.clone(), thf);

    let mut tss = VariantDefinition::new(
        "pf1_crb:archetype:tower_shield_specialist",
        "Tower Shield Specialist",
    );
    tss.applies_to = Some("Fighter".to_string());
    tss.replaces = vec!["Bravery".to_string(), "Weapon Training 1".to_string()];
    tss.grants = vec!["Burst Barrier|PRECLASS:1,Fighter=2".to_string()];
    pack.variants.insert(tss.id.clone(), tss);

    // Two disjoint, commutatively stackable Inquisitor archetypes.
    let mut huntsmaster =
        VariantDefinition::new("pf1_crb:archetype:sacred_huntsmaster", "Sacred Huntsmaster");
    huntsmaster.applies_to = Some("Inquisitor".to_string());
    huntsmaster.replaces = vec!["Judgment".to_string(), "Second Judgment".to_string()];
    huntsmaster.grants = vec!["Animal Companion|PRECLASS:1,Inquisitor=1".to_string()];
    pack.variants.insert(huntsmaster.id.clone(), huntsmaster);

    let mut ravener = VariantDefinition::new("pf1_crb:archetype:ravener_hunter", "Ravener Hunter");
    ravener.applies_to = Some("Inquisitor".to_string());
    ravener.replaces = vec!["Domain".to_string(), "Solo Tactics".to_string()];
    ravener.grants = vec!["Holy Magic|PRECLASS:1,Inquisitor=1".to_string()];
    pack.variants.insert(ravener.id.clone(), ravener);

    pack
}

#[test]
fn fcb_creation_level_up_fractional_accumulation_and_schema_3_round_trip() {
    let pack = pf1_test_pack();
    let talent_slot = SlotPath::new("features.rogue.talents");

    let initial_fcbs: Vec<FcbChoice> = (1..=3u32)
        .map(|lvl| {
            FcbChoice::new(
                lvl,
                "rogue",
                "rogue_talent",
                rat(1, 6),
                Some(FcbChoiceTarget::DecisionBudget(talent_slot.clone())),
            )
        })
        .collect();

    let mut draft = match create_draft(
        &pack,
        &CreateRequest {
            id: "merisiel-fcb".to_string(),
            name: "Merisiel".to_string(),
            race: "Elf".to_string(),
            class_id: "Rogue".to_string(),
            level: 3,
            active_lens_id: Some(LensId::new("pf1_core")),
            fcb_choices: initial_fcbs,
            ..CreateRequest::default()
        },
    ) {
        Ok(d) => d,
        Err(err) => panic!("expected PF1 Rogue FCB create to succeed: {err}"),
    };

    assert_eq!(draft.fcb_choices.len(), 3);
    let eval_lvl3 = evaluate_draft_fcbs(&pack, &draft);
    assert!(eval_lvl3.diagnostics.is_empty());
    assert_eq!(eval_lvl3.granted_for("rogue", "rogue_talent"), 0);
    let key = pcgen_engine_core::lens_eval::FcbKey::new("rogue", "rogue_talent");
    let summary_3 = match eval_lvl3.by_key.get(&key) {
        Some(s) => s,
        None => panic!("expected rogue_talent FCB summary at level 3"),
    };
    assert_eq!(
        format_fcb_progress_label(summary_3, &draft.fcb_choices),
        "3/6 -> 6/6 = +1 Bonus Slot"
    );

    // Level up 3 more times (levels 4, 5, 6), adding +1/6 Rogue Talent each level -> 6/6 = +1 Bonus Slot!
    for lvl in 4..=6u32 {
        let req = LevelUpRequest {
            class_id: "Rogue".to_string(),
            fcb_choices: vec![FcbChoice::new(
                lvl,
                "rogue",
                "rogue_talent",
                rat(1, 6),
                Some(FcbChoiceTarget::DecisionBudget(talent_slot.clone())),
            )],
            ..LevelUpRequest::default()
        };
        if let Err(err) = level_up_draft(&pack, &mut draft, &req) {
            panic!("expected level {lvl} FCB level-up to succeed: {err}");
        }
    }

    let eval_lvl6 = evaluate_draft_fcbs(&pack, &draft);
    assert!(eval_lvl6.diagnostics.is_empty());
    assert_eq!(eval_lvl6.granted_for("rogue", "rogue_talent"), 1);
    assert_eq!(eval_lvl6.decision_budget_grants.get(&talent_slot), Some(&1));
    let summary_6 = match eval_lvl6.by_key.get(&key) {
        Some(s) => s,
        None => panic!("expected rogue_talent FCB summary at level 6"),
    };
    assert_eq!(
        format_fcb_progress_label(summary_6, &draft.fcb_choices),
        "6/6 = +1 Bonus Slot"
    );

    // SAVE_SCHEMA = 3 persistence & lossless round-trip.
    let dir = temp_repo_dir("fcb-schema3");
    let repo = CharacterRepository::new(dir.clone());
    let envelope = NativeSaveEnvelope::new(draft.clone(), "fp-pf1", Some("pf1_core".to_string()));
    assert_eq!(envelope.schema, SAVE_SCHEMA);
    assert_eq!(SAVE_SCHEMA, 3);
    if let Err(err) = repo.save(&envelope) {
        panic!("repository save failed: {err}");
    }
    let raw_bytes = match std::fs::read(dir.join("merisiel-fcb.json")) {
        Ok(b) => b,
        Err(err) => panic!("read saved json failed: {err}"),
    };
    let outcome = match load_current_and_verify_bytes(&raw_bytes, &[]) {
        Ok(o) => o,
        Err(err) => panic!("load_current_and_verify_bytes failed: {err}"),
    };
    assert_eq!(outcome.envelope.schema, SAVE_SCHEMA);
    assert!(outcome.diagnostics.is_empty());
    assert_eq!(outcome.envelope.character.fcb_choices, draft.fcb_choices);
    assert_eq!(outcome.envelope.character.fcb_choices[0].slope, rat(1, 6));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn fcb_enforces_lens_slope_and_strict_per_key_isolation_for_half_elf() {
    let pack = pf1_test_pack();

    // 1. Disallowed under D&D 3.5e XP-penalty lens.
    let dnd35_err = create_draft(
        &pack,
        &CreateRequest {
            name: "Dnd35 Fighter".to_string(),
            race: "Human".to_string(),
            class_id: "Fighter".to_string(),
            level: 1,
            active_lens_id: Some(LensId::new("dnd35")),
            fcb_choices: vec![FcbChoice::hit_point(1, "fighter")],
            ..CreateRequest::default()
        },
    );
    assert!(matches!(dnd35_err, Err(BuilderError::InvalidFcb(_))));

    // 2. Unsupported non-standard slope (e.g. 2/5) rejected.
    let bad_slope = create_draft(
        &pack,
        &CreateRequest {
            name: "Bad Slope".to_string(),
            race: "Elf".to_string(),
            class_id: "Rogue".to_string(),
            level: 1,
            active_lens_id: Some(LensId::new("pf1_core")),
            fcb_choices: vec![FcbChoice::new(1, "rogue", "talent", rat(2, 5), None)],
            ..CreateRequest::default()
        },
    );
    assert!(matches!(bad_slope, Err(BuilderError::InvalidFcb(_))));

    // 3. Human (allowed_count = 1) cannot declare 2 distinct favored classes across levels.
    let mut human = match create_draft(
        &pack,
        &CreateRequest {
            name: "Human Rogue".to_string(),
            race: "Human".to_string(),
            class_id: "Rogue".to_string(),
            level: 1,
            active_lens_id: Some(LensId::new("pf1_core")),
            fcb_choices: vec![FcbChoice::hit_point(1, "rogue")],
            ..CreateRequest::default()
        },
    ) {
        Ok(d) => d,
        Err(err) => panic!("human create failed: {err}"),
    };
    let second_class_err = level_up_draft(
        &pack,
        &mut human,
        &LevelUpRequest {
            class_id: "Slayer".to_string(),
            fcb_choices: vec![FcbChoice::hit_point(2, "slayer")],
            ..LevelUpRequest::default()
        },
    );
    assert!(matches!(second_class_err, Err(BuilderError::InvalidFcb(_))));
    assert_eq!(
        human.total_level(),
        1,
        "failed level-up must not mutate draft"
    );

    // 4. Half-Elf (Multitalented, allowed_count = 2) allows Rogue + Slayer,
    //    and 3x (+1/6 Rogue Talent) + 3x (+1/6 Slayer Talent) yields 0 + 0 = 0!
    let mut half_elf = match create_draft(
        &pack,
        &CreateRequest {
            name: "Multitalented".to_string(),
            race: "Half-Elf".to_string(),
            class_id: "Rogue".to_string(),
            level: 3,
            active_lens_id: Some(LensId::new("pf1_core")),
            fcb_choices: vec![
                FcbChoice::new(1, "rogue", "talent", rat(1, 6), None),
                FcbChoice::new(2, "rogue", "talent", rat(1, 6), None),
                FcbChoice::new(3, "rogue", "talent", rat(1, 6), None),
            ],
            ..CreateRequest::default()
        },
    ) {
        Ok(d) => d,
        Err(err) => panic!("half-elf create failed: {err}"),
    };
    for lvl in 4..=6u32 {
        if let Err(err) = level_up_draft(
            &pack,
            &mut half_elf,
            &LevelUpRequest {
                class_id: "Slayer".to_string(),
                fcb_choices: vec![FcbChoice::new(lvl, "slayer", "talent", rat(1, 6), None)],
                ..LevelUpRequest::default()
            },
        ) {
            panic!("half-elf slayer level {lvl} failed: {err}");
        }
    }
    let eval = evaluate_draft_fcbs(&pack, &half_elf);
    assert!(eval.diagnostics.is_empty());
    assert_eq!(eval.granted_for("rogue", "talent"), 0);
    assert_eq!(eval.granted_for("slayer", "talent"), 0);
    assert_eq!(eval.total_granted_across_keys(), 0);
}

#[test]
fn parse_fcb_spec_supports_shorthands_and_explicit_targets() {
    let hp = match parse_fcb_spec("rogue:hp", 1) {
        Ok(c) => c,
        Err(err) => panic!("rogue:hp parse failed: {err}"),
    };
    assert_eq!(hp.slope, Rational::ONE);
    assert_eq!(
        hp.target,
        Some(FcbChoiceTarget::Channel(ChannelId::new("vitality.hp")))
    );

    let skill = match parse_fcb_spec("rogue:skill", 2) {
        Ok(c) => c,
        Err(err) => panic!("rogue:skill parse failed: {err}"),
    };
    assert_eq!(skill.option_id.as_str(), "skill_point");
    assert_eq!(
        skill.target,
        Some(FcbChoiceTarget::Channel(ChannelId::new("skill.points")))
    );

    let talent = match parse_fcb_spec("rogue:talent=1/6", 3) {
        Ok(c) => c,
        Err(err) => panic!("rogue:talent=1/6 parse failed: {err}"),
    };
    assert_eq!(talent.slope, rat(1, 6));
    assert_eq!(
        talent.target,
        Some(FcbChoiceTarget::DecisionBudget(SlotPath::new(
            "features.rogue.talent"
        )))
    );

    let explicit = match parse_fcb_spec("magus:arcane_pool=1/4:channel:pool.arcane", 4) {
        Ok(c) => c,
        Err(err) => panic!("explicit channel fcb parse failed: {err}"),
    };
    assert_eq!(explicit.slope, rat(1, 4));
    assert_eq!(
        explicit.target,
        Some(FcbChoiceTarget::Channel(ChannelId::new("pool.arcane")))
    );

    assert!(parse_fcb_spec("rogue:talent=1/5", 1).is_err());
    assert!(parse_fcb_spec("rogue:unknown_without_slope", 1).is_err());
}

#[test]
fn slot_tree_archetype_preview_rejects_conflicts_and_accepts_commutative_stacks() {
    let pack = pf1_test_pack();

    // 1. Conflicting Fighter archetypes (Two-Handed Fighter ⊗ Tower Shield Specialist collide on Bravery).
    let conflict_preview = match preview_archetype_stack(
        &pack,
        "Fighter",
        &[
            "pf1_crb:archetype:two_handed_fighter".to_string(),
            "pf1_crb:archetype:tower_shield_specialist".to_string(),
        ],
    ) {
        Ok(p) => p,
        Err(err) => panic!("conflict preview should return Ok(incompatible): {err}"),
    };
    assert!(!conflict_preview.compatible);
    assert!(conflict_preview.composed_patch_fingerprint.is_none());
    assert!(
        conflict_preview
            .conflicts
            .iter()
            .any(|c| c.path.as_str().contains("bravery")
                && c.archetypes.iter().any(|a| a == "Two-Handed Fighter")
                && c.archetypes.iter().any(|a| a == "Tower Shield Specialist")),
        "expected Bravery collision with both archetype names, got {:?}",
        conflict_preview.conflicts
    );

    // Attempting to stack them during creation or level-up rejects atomically without mutating draft.
    let create_conflict = create_draft(
        &pack,
        &CreateRequest {
            name: "Bad Fighter".to_string(),
            race: "Human".to_string(),
            class_id: "Fighter".to_string(),
            level: 2,
            archetypes: vec![
                "Two-Handed Fighter".to_string(),
                "Tower Shield Specialist".to_string(),
            ],
            ..CreateRequest::default()
        },
    );
    assert!(matches!(
        create_conflict,
        Err(BuilderError::ArchetypeConflict { .. })
    ));

    let mut fighter = match create_draft(
        &pack,
        &CreateRequest {
            name: "Single Archetype".to_string(),
            race: "Human".to_string(),
            class_id: "Fighter".to_string(),
            level: 1,
            archetypes: vec!["Two-Handed Fighter".to_string()],
            ..CreateRequest::default()
        },
    ) {
        Ok(d) => d,
        Err(err) => panic!("single archetype create failed: {err}"),
    };
    let lvl_conflict = level_up_draft(
        &pack,
        &mut fighter,
        &LevelUpRequest {
            class_id: "Fighter".to_string(),
            archetype: Some("Tower Shield Specialist".to_string()),
            ..LevelUpRequest::default()
        },
    );
    assert!(matches!(
        lvl_conflict,
        Err(BuilderError::ArchetypeConflict { .. })
    ));
    assert_eq!(
        fighter.total_level(),
        1,
        "conflict must leave draft unmutated"
    );

    // 2. Compatible disjoint Inquisitor stack is strictly commutative (P1 ⊗ P2 == P2 ⊗ P1).
    let stack_ab = match validate_archetype_stack(
        &pack,
        "Inquisitor",
        &[
            "pf1_crb:archetype:sacred_huntsmaster".to_string(),
            "pf1_crb:archetype:ravener_hunter".to_string(),
        ],
    ) {
        Ok(p) => p,
        Err(err) => panic!("expected compatible Inquisitor stack A⊗B: {err}"),
    };
    let stack_ba = match validate_archetype_stack(
        &pack,
        "Inquisitor",
        &[
            "pf1_crb:archetype:ravener_hunter".to_string(),
            "pf1_crb:archetype:sacred_huntsmaster".to_string(),
        ],
    ) {
        Ok(p) => p,
        Err(err) => panic!("expected compatible Inquisitor stack B⊗A: {err}"),
    };
    assert!(stack_ab.compatible);
    assert!(stack_ba.compatible);
    assert_eq!(
        stack_ab.composed_patch_fingerprint, stack_ba.composed_patch_fingerprint,
        "P1 ⊗ P2 fingerprint must equal P2 ⊗ P1"
    );

    let inq = match create_draft(
        &pack,
        &CreateRequest {
            name: "Imrijka".to_string(),
            race: "Half-Elf".to_string(),
            class_id: "Inquisitor".to_string(),
            level: 2,
            archetypes: vec![
                "Sacred Huntsmaster".to_string(),
                "Ravener Hunter".to_string(),
            ],
            ..CreateRequest::default()
        },
    ) {
        Ok(d) => d,
        Err(err) => panic!("compatible Inquisitor stack creation failed: {err}"),
    };
    let draft_previews = match preview_draft_archetypes(&pack, &inq, None, &[]) {
        Ok(p) => p,
        Err(err) => panic!("preview_draft_archetypes failed: {err}"),
    };
    assert_eq!(draft_previews.len(), 1);
    assert!(draft_previews[0].compatible);
    assert_eq!(draft_previews[0].archetypes.len(), 2);
}
