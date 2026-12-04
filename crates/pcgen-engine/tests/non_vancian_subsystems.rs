//! End-to-end integration tests for all five non-Vancian subsystems against the
//! official compiled rulepack (`tome_of_magic`, `tome_of_battle`, `magic_of_incarnum`):
//! Pact Binding, Shadow Magic, Truenaming, Martial Adepts, and Magic of Incarnum.

use pcgen_core::class_play::{PactQuality, PlaySection};
use pcgen_core::shadow_magic::MysteryGrade;
use pcgen_core::truenaming::UtteranceLexicon;
use pcgen_core::AdvancementFrame;
use pcgen_engine::{CharacterDraft, EngineError};
use pcgen_test_support::{base_stats, official_engine};
use std::collections::BTreeMap;

fn build_draft(
    id: &str,
    alignment: &str,
    stats: BTreeMap<String, i32>,
    classes: &[(&str, u32, i32)],
) -> CharacterDraft {
    let mut advancement = Vec::new();
    let mut char_lvl = 0u32;
    let mut class_counts: BTreeMap<String, u32> = BTreeMap::new();
    for &(class_id, count, hp) in classes {
        for _ in 0..count {
            char_lvl += 1;
            let entry = class_counts.entry(class_id.to_string()).or_insert(0);
            *entry += 1;
            advancement.push(AdvancementFrame::single(char_lvl, class_id, *entry, hp, 0));
        }
    }
    CharacterDraft {
        id: id.into(),
        name: id.into(),
        race_id: "Human".into(),
        alignment: alignment.into(),
        stats,
        advancement,
        ..Default::default()
    }
}

#[test]
fn standard_character_leaves_non_vancian_none_and_rejects_actions() {
    let engine = official_engine();
    let fighter = build_draft("fighter", "TN", base_stats(14), &[("Fighter", 4, 6)]);

    let snap = engine.evaluate(&fighter);
    assert!(snap.is_available(), "{:?}", snap.diagnostics);
    assert!(snap.pact_binding.is_none());
    assert!(snap.shadow_magic.is_none());
    assert!(snap.truenaming.is_none());
    assert!(snap.martial_adept.is_none());
    assert!(snap.incarnum.is_none());

    let json = serde_json::to_value(&snap).expect("serialize standard snapshot");
    let obj = json.as_object().expect("snapshot JSON object");
    for key in [
        "pact_binding",
        "shadow_magic",
        "truenaming",
        "martial_adept",
        "incarnum",
    ] {
        assert!(
            !obj.contains_key(key),
            "standard Fighter JSON must omit `{key}`"
        );
    }

    assert!(matches!(
        engine.bind_vestige(&fighter, "Amon", 15, 0, false),
        Err(EngineError::RuleFailure(_))
    ));
    assert!(matches!(
        engine.cast_mystery(&fighter, "Steel Shadows"),
        Err(EngineError::RuleFailure(_))
    ));
    assert!(matches!(
        engine.speak_utterance(&fighter, "Universal Aptitude", 1, 15, 0),
        Err(EngineError::RuleFailure(_))
    ));
    assert!(matches!(
        engine.ready_maneuvers(&fighter, &["Steel Wind".into()]),
        Err(EngineError::RuleFailure(_))
    ));
    assert!(matches!(
        engine.shape_soulmeld(&fighter, "Blink Shirt"),
        Err(EngineError::RuleFailure(_))
    ));
}

#[test]
fn pact_binding_good_poor_caps_expel_improved_binding_and_prestige() {
    let engine = official_engine();
    let mut binder = build_draft("binder3", "TN", base_stats(14), &[("Binder", 3, 6)]);

    let snap = engine.evaluate(&binder);
    assert!(snap.is_available(), "{:?}", snap.diagnostics);
    let pact = snap.pact_binding.as_ref().expect("Binder 3 pact_binding");
    assert_eq!(pact.effective_binder_level, 3);
    assert_eq!(pact.binding_check_bonus, 5); // 3 + CHA(+2)
    assert_eq!(pact.max_vestige_level, 2);
    assert_eq!(pact.max_simultaneous_vestiges, 1);
    assert_eq!(pact.pact_augmentations, 1);
    assert!(pact.bound_vestiges.is_empty());

    // Level cap rejection: Focalor is 3rd-level, Binder 3 max is 2nd-level.
    let err = engine
        .bind_vestige(&binder, "Focalor", 20, 0, false)
        .expect_err("3rd-level vestige must fail at Binder 3");
    assert!(matches!(err, EngineError::RuleFailure(_)));

    // Good pact with Amon (L1, DC 20): d20 16 + bonus 5 = 21 >= 20, suppress sign allowed at Binder 2+.
    let good = engine
        .bind_vestige(&binder, "Amon", 16, 0, true)
        .expect("Good pact with Amon");
    assert!(good.success);
    assert_eq!(good.state.revision, 1);
    // CoW: only `non_vancian` detached; unrelated sections remain pointer-identical.
    assert!(PlaySection::ptr_eq(
        &binder.class_play.arcane,
        &good.state.arcane
    ));
    assert!(!PlaySection::ptr_eq(
        &binder.class_play.non_vancian,
        &good.state.non_vancian
    ));
    binder.class_play = good.state;

    let snap_after_good = engine.evaluate(&binder);
    let pact_good = snap_after_good.pact_binding.as_ref().unwrap();
    assert_eq!(pact_good.bound_vestiges.len(), 1);
    let amon = &pact_good.bound_vestiges[0];
    assert_eq!(amon.vestige_id, "Amon");
    assert_eq!(amon.level, 1);
    assert_eq!(amon.binding_dc, 20);
    assert_eq!(amon.binding_check, 21);
    assert_eq!(amon.pact_quality, PactQuality::Good);
    assert!(!amon.sign_shown);
    assert!(amon
        .granted_abilities
        .iter()
        .any(|a| a.contains("Fire Breath")));

    // Simultaneous cap rejection: max 1 vestige at Binder 3.
    let cap_err = engine
        .bind_vestige(&binder, "Aym", 15, 0, false)
        .expect_err("second simultaneous vestige must be rejected at Binder 3");
    assert!(matches!(cap_err, EngineError::RuleFailure(_)));

    // Expel Amon -> frees slot.
    let expelled = engine.expel_vestige(&binder, "Amon").expect("expel Amon");
    assert!(expelled.success);
    assert_eq!(expelled.state.revision, 2);
    binder.class_play = expelled.state;
    assert!(engine
        .evaluate(&binder)
        .pact_binding
        .unwrap()
        .bound_vestiges
        .is_empty());

    // Poor pact with Dahlver-Nar (L2, DC 17): d20 5 + bonus 5 = 10 < 17; sign forced shown!
    let poor = engine
        .bind_vestige(&binder, "Dahlver-Nar", 5, 0, true)
        .expect("Poor pact still binds vestige");
    assert!(
        !poor.success,
        "Poor pact reports check failure via success=false"
    );
    assert_eq!(poor.state.revision, 3);
    binder.class_play = poor.state;

    let snap_poor = engine.evaluate(&binder);
    let dahlver = &snap_poor.pact_binding.unwrap().bound_vestiges[0];
    assert_eq!(dahlver.vestige_id, "Dahlver-Nar");
    assert_eq!(dahlver.pact_quality, PactQuality::Poor);
    assert!(
        dahlver.sign_shown,
        "Poor pact cannot suppress physical sign"
    );

    // Improved Binding on Binder 1 boosts max vestige level (1 -> 2) without raising simultaneous cap or check bonus.
    let mut improved_binder = build_draft("binder1_ib", "TN", base_stats(14), &[("Binder", 1, 8)]);
    improved_binder
        .abilities
        .push(("FEAT".into(), "Improved Binding".into()));
    improved_binder.skills.insert("Intimidate".into(), 4.0);
    let ib_snap = engine.evaluate(&improved_binder);
    let ib_pact = ib_snap.pact_binding.as_ref().unwrap();
    assert_eq!(ib_pact.effective_binder_level, 1);
    assert_eq!(ib_pact.max_vestige_level, 2);
    assert_eq!(ib_pact.max_simultaneous_vestiges, 1);
    let bound_l2 = engine
        .bind_vestige(&improved_binder, "Malphas", 15, 0, false)
        .expect("Improved Binding allows 2nd-level vestige at Binder 1");
    assert!(bound_l2.success);

    // Binder 8 has 2 simultaneous vestiges and max vestige level 4.
    let mut binder8 = build_draft("binder8", "TN", base_stats(14), &[("Binder", 8, 6)]);
    let b8_snap = engine.evaluate(&binder8);
    assert_eq!(
        b8_snap
            .pact_binding
            .as_ref()
            .unwrap()
            .max_simultaneous_vestiges,
        2
    );
    binder8.class_play = engine
        .bind_vestige(&binder8, "Amon", 15, 0, false)
        .unwrap()
        .state;
    binder8.class_play = engine
        .bind_vestige(&binder8, "Aym", 15, 0, false)
        .unwrap()
        .state;
    assert!(engine
        .bind_vestige(&binder8, "Leraje", 15, 0, false)
        .is_err());

    // Prestige advancement: Binder 1 / Wizard 3 / Anima Mage 5 -> effective binder level 6, max vestige level 3.
    let mut anima = build_draft(
        "anima_mage",
        "TN",
        base_stats(16),
        &[("Binder", 1, 8), ("Wizard", 3, 4), ("Anima Mage", 5, 4)],
    );
    anima.skills.insert("Intimidate".into(), 4.0);
    anima.skills.insert("Knowledge (The Planes)".into(), 4.0);
    anima.abilities.push(("FEAT".into(), "Extend Spell".into()));
    let anima_snap = engine.evaluate(&anima);
    assert!(anima_snap.is_available(), "{:?}", anima_snap.diagnostics);
    let anima_pact = anima_snap.pact_binding.as_ref().unwrap();
    assert_eq!(anima_pact.effective_binder_level, 6);
    assert_eq!(anima_pact.max_vestige_level, 3);
}

#[test]
fn shadow_magic_casting_daily_limits_grade_progression_and_noctumancer() {
    let engine = official_engine();
    let mut stats = base_stats(14);
    stats.insert("INT".into(), 16);
    stats.insert("CHA".into(), 14);
    let mut shadow1 = build_draft("shadow1", "TN", stats.clone(), &[("Shadowcaster", 1, 6)]);

    let snap1 = engine.evaluate(&shadow1);
    assert!(snap1.is_available(), "{:?}", snap1.diagnostics);
    let sm1 = snap1
        .shadow_magic
        .as_ref()
        .expect("Shadowcaster 1 snapshot");
    assert_eq!(sm1.effective_shadowcaster_level, 1);
    assert_eq!(sm1.casting_ability, "INT");
    assert_eq!(sm1.save_dc_ability, "CHA");
    assert_eq!(sm1.save_dc_base, 12); // 10 + CHA(+2)
    assert_eq!(sm1.max_mystery_level, 1);
    assert_eq!(sm1.max_mystery_grade, MysteryGrade::Apprentice);
    assert_eq!(
        sm1.uses_per_mystery_by_grade
            .get(&MysteryGrade::Apprentice)
            .copied(),
        Some(1)
    );

    // Initiate mystery (L4 Warp Spell) is rejected at level 1.
    assert!(matches!(
        engine.cast_mystery(&shadow1, "Warp Spell"),
        Err(EngineError::RuleFailure(_))
    ));

    // Cast Apprentice mystery "Steel Shadows" once -> succeeds, 0 remaining.
    let cast1 = engine
        .cast_mystery(&shadow1, "Steel Shadows")
        .expect("cast Steel Shadows");
    assert!(cast1.success);
    assert_eq!(cast1.state.revision, 1);
    shadow1.class_play = cast1.state;

    let snap_spent = engine.evaluate(&shadow1);
    let sm_spent = snap_spent.shadow_magic.as_ref().unwrap();
    assert_eq!(
        sm_spent.mysteries_cast_today.get("Steel Shadows").copied(),
        Some(1)
    );
    assert_eq!(
        sm_spent
            .mystery_uses_remaining
            .get("Steel Shadows")
            .copied(),
        Some(0)
    );

    // Second cast today fails daily limit (1/day at L1).
    assert!(matches!(
        engine.cast_mystery(&shadow1, "Steel Shadows"),
        Err(EngineError::RuleFailure(_))
    ));

    // Refresh resets daily uses.
    let refreshed = engine
        .refresh_mysteries(&shadow1)
        .expect("refresh mysteries");
    assert!(refreshed.success);
    assert_eq!(refreshed.state.revision, 2);
    shadow1.class_play = refreshed.state;
    assert!(engine.cast_mystery(&shadow1, "Steel Shadows").is_ok());

    // Shadowcaster 7: Apprentice becomes 2/day spell_like, Initiate unlocks 1/day arcane_spell (max L4).
    let mut shadow7 = build_draft("shadow7", "TN", stats.clone(), &[("Shadowcaster", 7, 4)]);
    let snap7 = engine.evaluate(&shadow7);
    let sm7 = snap7.shadow_magic.as_ref().unwrap();
    assert_eq!(sm7.max_mystery_level, 4);
    assert_eq!(sm7.max_mystery_grade, MysteryGrade::Initiate);
    assert_eq!(
        sm7.uses_per_mystery_by_grade
            .get(&MysteryGrade::Apprentice)
            .copied(),
        Some(2)
    );
    assert_eq!(
        sm7.uses_per_mystery_by_grade
            .get(&MysteryGrade::Initiate)
            .copied(),
        Some(1)
    );
    assert_eq!(
        sm7.cast_mode_by_grade
            .get(&MysteryGrade::Apprentice)
            .map(String::as_str),
        Some("spell_like")
    );
    shadow7.class_play = engine
        .cast_mystery(&shadow7, "Steel Shadows")
        .unwrap()
        .state;
    shadow7.class_play = engine
        .cast_mystery(&shadow7, "Steel Shadows")
        .unwrap()
        .state;
    assert!(engine.cast_mystery(&shadow7, "Steel Shadows").is_err());
    shadow7.class_play = engine.cast_mystery(&shadow7, "Warp Spell").unwrap().state;
    assert!(engine.cast_mystery(&shadow7, "Warp Spell").is_err());

    // Noctumancer advances Shadowcaster mystery level 10/10: Shadowcaster 3 / Wizard 3 / Noctumancer 4 = eff L7.
    let mut noct = build_draft(
        "noctumancer",
        "TN",
        stats,
        &[
            ("Shadowcaster", 3, 4),
            ("Wizard", 3, 4),
            ("Noctumancer", 4, 4),
        ],
    );
    noct.skills.insert("Knowledge (Arcana)".into(), 6.0);
    noct.skills.insert("Spellcraft".into(), 6.0);
    let noct_snap = engine.evaluate(&noct);
    assert!(noct_snap.is_available(), "{:?}", noct_snap.diagnostics);
    let noct_sm = noct_snap.shadow_magic.as_ref().unwrap();
    assert_eq!(noct_sm.effective_shadowcaster_level, 7);
    assert_eq!(noct_sm.max_mystery_level, 4);
    assert_eq!(noct_sm.max_mystery_grade, MysteryGrade::Initiate);
}

#[test]
fn truenaming_utterances_and_law_of_resistance_dc_escalation() {
    let engine = official_engine();
    let mut stats = base_stats(14);
    stats.insert("INT".into(), 16); // +3 INT
    stats.insert("CHA".into(), 14); // +2 CHA
    let mut truenamer = build_draft("truenamer5", "TN", stats, &[("Truenamer", 5, 4)]);
    truenamer.skills.insert("Truespeak".into(), 8.0); // 8 ranks + 3 INT = +11

    let snap = engine.evaluate(&truenamer);
    assert!(snap.is_available(), "{:?}", snap.diagnostics);
    let tn = snap.truenaming.as_ref().expect("Truenamer 5 snapshot");
    assert_eq!(tn.effective_truenamer_level, 5);
    assert_eq!(tn.truespeak_bonus, 11);
    assert_eq!(tn.save_dc_base, 12);
    assert_eq!(tn.evolving_mind_known_limit, 5);
    assert_eq!(tn.crafted_tool_known_limit, 1);
    assert_eq!(tn.perfected_map_known_limit, 0);
    assert_eq!(
        tn.max_level_by_lexicon
            .get(&UtteranceLexicon::EvolvingMind)
            .copied(),
        Some(2)
    );
    assert_eq!(
        tn.max_level_by_lexicon
            .get(&UtteranceLexicon::CraftedTool)
            .copied(),
        Some(1)
    );
    assert_eq!(
        tn.max_level_by_lexicon
            .get(&UtteranceLexicon::PerfectedMap)
            .copied(),
        Some(0)
    );

    // Crafted Tool L2 ("Agitate Metal") exceeds max CT level 1 at Truenamer 5.
    assert!(matches!(
        engine.speak_utterance(&truenamer, "Agitate Metal", 1, 20, 0),
        Err(EngineError::RuleFailure(_))
    ));

    // Crafted Tool L1 ("Fortify Armor") is accessible at Truenamer 5.
    let ct_res = engine
        .speak_utterance(&truenamer, "Fortify Armor", 1, 10, 0)
        .expect("Fortify Armor legal at Truenamer 5");
    assert!(ct_res.success); // 10 + 11 = 21 vs DC 17

    // Law of Resistance escalation on "Universal Aptitude" (EM L1) vs CR 3 (base DC = 15 + 6 = 21):
    // 1st attempt: d20 10 + 11 = 21 vs DC 21 -> success! Counter becomes 1 (+2 DC).
    let u1 = engine
        .speak_utterance(&truenamer, "Universal Aptitude", 3, 10, 0)
        .expect("1st utterance check");
    assert!(u1.success);
    assert_eq!(u1.state.revision, 1);
    truenamer.class_play = u1.state;
    assert_eq!(
        engine
            .evaluate(&truenamer)
            .truenaming
            .unwrap()
            .law_of_resistance_modifiers
            .get("Universal Aptitude")
            .copied(),
        Some(2)
    );

    // 2nd attempt: d20 11 + 11 = 22 vs DC 23 (21 + 2 LoR) -> failure! Counter stays 1 (+2 DC).
    let u2_fail = engine
        .speak_utterance(&truenamer, "Universal Aptitude", 3, 11, 0)
        .expect("failed Truespeak check returns PlayResult with success=false");
    assert!(!u2_fail.success);
    truenamer.class_play = u2_fail.state;
    assert_eq!(
        engine
            .evaluate(&truenamer)
            .truenaming
            .unwrap()
            .law_of_resistance_modifiers
            .get("Universal Aptitude")
            .copied(),
        Some(2)
    );

    // 3rd attempt: d20 12 + 11 = 23 vs DC 23 -> success! Counter becomes 2 (+4 DC, next DC 25).
    let u3 = engine
        .speak_utterance(&truenamer, "Universal Aptitude", 3, 12, 0)
        .expect("3rd utterance check");
    assert!(u3.success);
    truenamer.class_play = u3.state;
    assert_eq!(
        engine
            .evaluate(&truenamer)
            .truenaming
            .unwrap()
            .law_of_resistance_modifiers
            .get("Universal Aptitude")
            .copied(),
        Some(4)
    );

    // 4th attempt: d20 13 + 11 = 24 vs DC 25 -> failure!
    let u4_fail = engine
        .speak_utterance(&truenamer, "Universal Aptitude", 3, 13, 0)
        .expect("4th utterance check");
    assert!(!u4_fail.success);

    // Refresh resets Law of Resistance counters so DC returns to 21.
    truenamer.class_play = engine.refresh_utterances(&truenamer).unwrap().state;
    let after_refresh = engine
        .speak_utterance(&truenamer, "Universal Aptitude", 3, 10, 0)
        .expect("post-refresh check");
    assert!(after_refresh.success);
}

#[test]
fn martial_adepts_initiator_level_ready_initiate_recover_and_stance() {
    let engine = official_engine();
    // Fighter 4 / Warblade 2: Warblade IL = 2 + 4/2 = 4 (max maneuver level 2), readied cap = 3.
    let mut wb = build_draft(
        "fighter4_warblade2",
        "TN",
        base_stats(14),
        &[("Fighter", 4, 6), ("Warblade", 2, 7)],
    );

    let snap = engine.evaluate(&wb);
    assert!(snap.is_available(), "{:?}", snap.diagnostics);
    let martial = snap.martial_adept.as_ref().expect("Warblade martial_adept");
    assert_eq!(martial.tracks.len(), 1);
    assert_eq!(martial.tracks[0].class_id, "Warblade");
    assert_eq!(martial.tracks[0].initiator_level, 4);
    assert_eq!(martial.tracks[0].max_maneuver_level, 2);
    assert_eq!(martial.tracks[0].maneuvers_readied_limit, 3);
    assert_eq!(martial.highest_initiator_level, 4);
    assert_eq!(martial.total_readied_limit, 3);

    // Discipline rejection: Shadow Hand is not a Warblade discipline.
    assert!(matches!(
        engine.ready_maneuvers(&wb, &["Cloak of Deception".into()]),
        Err(EngineError::RuleFailure(_))
    ));
    // Initiator level rejection: Iron Heart Surge is L3 (needs IL 5, current IL 4).
    assert!(matches!(
        engine.ready_maneuvers(&wb, &["Iron Heart Surge".into()]),
        Err(EngineError::RuleFailure(_))
    ));
    // Stance cannot be readied as a maneuver.
    assert!(matches!(
        engine.ready_maneuvers(&wb, &["Punishing Stance".into()]),
        Err(EngineError::RuleFailure(_))
    ));
    // Readied cap rejection (4 > 3).
    assert!(matches!(
        engine.ready_maneuvers(
            &wb,
            &[
                "Steel Wind".into(),
                "Moment of Perfect Mind".into(),
                "Mountain Hammer".into(),
                "Leading the Attack".into(),
            ]
        ),
        Err(EngineError::RuleFailure(_))
    ));

    // Ready 3 valid maneuvers (L1 & L2).
    let readied = engine
        .ready_maneuvers(
            &wb,
            &[
                "Steel Wind".into(),
                "Moment of Perfect Mind".into(),
                "Mountain Hammer".into(),
            ],
        )
        .expect("ready 3 valid maneuvers");
    assert!(readied.success);
    assert_eq!(readied.state.revision, 1);
    wb.class_play = readied.state;

    // Initiate Steel Wind -> expended; re-initiating while expended fails.
    let init = engine
        .initiate_maneuver(&wb, "Steel Wind")
        .expect("initiate Steel Wind");
    assert!(init.success);
    wb.class_play = init.state;

    let snap_exp = engine.evaluate(&wb);
    let m_exp = snap_exp.martial_adept.as_ref().unwrap();
    assert_eq!(m_exp.expended_maneuvers, vec!["Steel Wind".to_string()]);
    assert_eq!(
        m_exp.available_maneuvers,
        vec![
            "Moment of Perfect Mind".to_string(),
            "Mountain Hammer".to_string()
        ]
    );
    assert!(matches!(
        engine.initiate_maneuver(&wb, "Steel Wind"),
        Err(EngineError::RuleFailure(_))
    ));

    // Recover all expended maneuvers.
    let rec = engine
        .recover_maneuvers(&wb, None)
        .expect("recover all expended maneuvers");
    wb.class_play = rec.state;
    assert!(engine
        .evaluate(&wb)
        .martial_adept
        .unwrap()
        .expended_maneuvers
        .is_empty());

    // Switch stance to Punishing Stance; non-stance rejected.
    assert!(matches!(
        engine.switch_stance(&wb, "Steel Wind"),
        Err(EngineError::RuleFailure(_))
    ));
    let stance = engine
        .switch_stance(&wb, "Punishing Stance")
        .expect("switch to Punishing Stance");
    wb.class_play = stance.state;
    assert_eq!(
        engine
            .evaluate(&wb)
            .martial_adept
            .unwrap()
            .active_stance
            .as_deref(),
        Some("Punishing Stance")
    );

    // Multiclass Crusader 2 / Swordsage 2: each track gets IL = 2 + 2/2 = 3 (max L2),
    // and single-maneuver recovery works cleanly.
    let mut dual = build_draft(
        "crusader2_swordsage2",
        "LG",
        base_stats(14),
        &[("Crusader", 2, 6), ("Swordsage", 2, 5)],
    );
    let dual_snap = engine.evaluate(&dual);
    assert!(dual_snap.is_available(), "{:?}", dual_snap.diagnostics);
    let dual_m = dual_snap.martial_adept.as_ref().unwrap();
    assert_eq!(dual_m.tracks.len(), 2);
    for track in &dual_m.tracks {
        assert_eq!(track.initiator_level, 3);
        assert_eq!(track.max_maneuver_level, 2);
    }
    dual.class_play = engine
        .ready_maneuvers(&dual, &["Crusader's Strike".into(), "Shadow Jaunt".into()])
        .unwrap()
        .state;
    dual.class_play = engine
        .initiate_maneuver(&dual, "Crusader's Strike")
        .unwrap()
        .state;
    dual.class_play = engine
        .initiate_maneuver(&dual, "Shadow Jaunt")
        .unwrap()
        .state;
    dual.class_play = engine
        .recover_maneuvers(&dual, Some("Shadow Jaunt"))
        .unwrap()
        .state;
    let after_one = engine.evaluate(&dual).martial_adept.unwrap();
    assert_eq!(
        after_one.expended_maneuvers,
        vec!["Crusader's Strike".to_string()]
    );
    assert_eq!(
        after_one.available_maneuvers,
        vec!["Shadow Jaunt".to_string()]
    );
}

#[test]
fn incarnum_totemist_and_incarnate_shaping_binds_capacity_and_pool() {
    let engine = official_engine();

    // Totemist 2 (CON 14): ML 2, pool 2, max soulmelds 3, max binds 1, unlocked ["Totem"],
    // base capacity 1, Totem chakra capacity bonus +1.
    let mut tot = build_draft("totemist2", "TN", base_stats(14), &[("Totemist", 2, 6)]);
    let tot_snap = engine.evaluate(&tot);
    assert!(tot_snap.is_available(), "{:?}", tot_snap.diagnostics);
    let inc = tot_snap.incarnum.as_ref().expect("Totemist 2 incarnum");
    assert_eq!(inc.meldshaper_level, 2);
    assert_eq!(inc.essentia_pool, 2);
    assert_eq!(inc.max_soulmelds, 3);
    assert_eq!(inc.max_chakra_binds, 1);
    assert_eq!(inc.base_essentia_capacity, 1);
    assert_eq!(inc.totem_capacity_bonus, 1);
    assert_eq!(inc.unlocked_chakras, vec!["Totem".to_string()]);

    // Class list enforcement: Crystal Helm is Incarnate/Soulborn only, not Totemist.
    assert!(matches!(
        engine.shape_soulmeld(&tot, "Crystal Helm"),
        Err(EngineError::RuleFailure(_))
    ));

    // Shape Blink Shirt and Wormtail Belt.
    tot.class_play = engine.shape_soulmeld(&tot, "Blink Shirt").unwrap().state;
    tot.class_play = engine.shape_soulmeld(&tot, "Wormtail Belt").unwrap().state;

    // Locked chakra rejection: Heart is not unlocked at Totemist 2.
    assert!(matches!(
        engine.bind_chakra(&tot, "Blink Shirt", "Heart"),
        Err(EngineError::RuleFailure(_))
    ));

    // Bind Blink Shirt to Totem chakra -> boosts Blink Shirt capacity to 2!
    tot.class_play = engine
        .bind_chakra(&tot, "Blink Shirt", "Totem")
        .unwrap()
        .state;
    // Binding a 2nd meld fails (Totem occupied & bind limit 1).
    assert!(matches!(
        engine.bind_chakra(&tot, "Wormtail Belt", "Totem"),
        Err(EngineError::RuleFailure(_))
    ));

    let bound_snap = engine.evaluate(&tot).incarnum.unwrap();
    assert_eq!(
        bound_snap.receptacle_capacities.get("Blink Shirt").copied(),
        Some(2)
    );
    assert_eq!(
        bound_snap
            .receptacle_capacities
            .get("Wormtail Belt")
            .copied(),
        Some(1)
    );

    // Capacity enforcement: Wormtail Belt capacity is 1, so investing 2 fails.
    assert!(matches!(
        engine.invest_essentia(&tot, "Wormtail Belt", 2),
        Err(EngineError::RuleFailure(_))
    ));

    // Invest 2 into Totem-bound Blink Shirt (capacity 2, pool 2).
    tot.class_play = engine
        .invest_essentia(&tot, "Blink Shirt", 2)
        .unwrap()
        .state;
    let inv_snap = engine.evaluate(&tot).incarnum.unwrap();
    assert_eq!(inv_snap.invested_essentia_total, 2);
    assert_eq!(inv_snap.uninvested_essentia, 0);

    // Pool budget enforcement: 0 uninvested remains, so investing 1 in Wormtail Belt fails.
    assert!(matches!(
        engine.invest_essentia(&tot, "Wormtail Belt", 1),
        Err(EngineError::RuleFailure(_))
    ));

    // Reallocate 1 from Blink Shirt to Wormtail Belt.
    tot.class_play = engine
        .invest_essentia(&tot, "Blink Shirt", 1)
        .unwrap()
        .state;
    tot.class_play = engine
        .invest_essentia(&tot, "Wormtail Belt", 1)
        .unwrap()
        .state;
    let realloc_snap = engine.evaluate(&tot).incarnum.unwrap();
    assert_eq!(
        realloc_snap.invested_essentia.get("Blink Shirt").copied(),
        Some(1)
    );
    assert_eq!(
        realloc_snap.invested_essentia.get("Wormtail Belt").copied(),
        Some(1)
    );
    assert_eq!(realloc_snap.uninvested_essentia, 0);

    // Unshape clears shaped melds, binds, and investments.
    tot.class_play = engine.unshape_soulmelds(&tot).unwrap().state;
    let cleared = engine.evaluate(&tot).incarnum.unwrap();
    assert!(cleared.shaped_soulmelds.is_empty());
    assert!(cleared.chakra_binds.is_empty());
    assert!(cleared.invested_essentia.is_empty());
    assert_eq!(cleared.uninvested_essentia, 2);

    // Incarnate 6 with CON 16 + Bonus Essentia feat:
    // ML 6, pool 8 + 2 = 10, max soulmelds 4, max binds 2, base capacity 2 + Incarnate +1 = 3.
    let mut incarnate = build_draft("incarnate6", "NG", base_stats(16), &[("Incarnate", 6, 4)]);
    incarnate
        .abilities
        .push(("FEAT".into(), "Bonus Essentia".into()));
    let inc_snap = engine.evaluate(&incarnate);
    assert!(inc_snap.is_available(), "{:?}", inc_snap.diagnostics);
    let inc_data = inc_snap.incarnum.as_ref().expect("Incarnate 6 incarnum");
    assert_eq!(inc_data.meldshaper_level, 6);
    assert_eq!(inc_data.essentia_pool, 10);
    assert_eq!(inc_data.max_soulmelds, 4);
    assert_eq!(inc_data.max_chakra_binds, 2);
    assert_eq!(inc_data.base_essentia_capacity, 2);
    assert_eq!(inc_data.soulmeld_capacity_bonus, 1);

    incarnate.class_play = engine
        .shape_soulmeld(&incarnate, "Crystal Helm")
        .unwrap()
        .state;
    incarnate.class_play = engine
        .shape_soulmeld(&incarnate, "Impulse Boots")
        .unwrap()
        .state;
    incarnate.class_play = engine
        .bind_chakra(&incarnate, "Crystal Helm", "Crown")
        .unwrap()
        .state;
    incarnate.class_play = engine
        .bind_chakra(&incarnate, "Impulse Boots", "Feet")
        .unwrap()
        .state;
    // Expanded Soulmeld Capacity lets Incarnate 6 invest 3 into Crystal Helm, rejecting 4.
    incarnate.class_play = engine
        .invest_essentia(&incarnate, "Crystal Helm", 3)
        .unwrap()
        .state;
    assert!(matches!(
        engine.invest_essentia(&incarnate, "Crystal Helm", 4),
        Err(EngineError::RuleFailure(_))
    ));
    let final_inc = engine.evaluate(&incarnate).incarnum.unwrap();
    assert_eq!(final_inc.invested_essentia_total, 3);
    assert_eq!(final_inc.uninvested_essentia, 7);
    assert_eq!(
        final_inc.chakra_binds.get("Crown").map(String::as_str),
        Some("Crystal Helm")
    );
    assert_eq!(
        final_inc.chakra_binds.get("Feet").map(String::as_str),
        Some("Impulse Boots")
    );
}
