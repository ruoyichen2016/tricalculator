use pcgen_core::{
    actions::*, build::*, magic::CastRequest, AdvancementFrame, AdvancementLane, DraftSpell,
};
use pcgen_engine::CharacterDraft;
use pcgen_test_support::official_engine as wotc_engine;
use std::collections::BTreeMap;

#[test]
fn chronology_projection_and_atomic_operation_boundaries() {
    let e = wotc_engine();
    let mut d = CharacterDraft {
        stats: BTreeMap::from([("CHA".into(), 30), ("INT".into(), 30)]),
        ..Default::default()
    };
    for n in 1..=4 {
        d.advancement
            .push(AdvancementFrame::single(n, "Fighter", n, 5, 0));
    }
    let initial = BTreeMap::from([
        ("STR".into(), 14),
        ("DEX".into(), 14),
        ("CON".into(), 14),
        ("INT".into(), 12),
        ("WIS".into(), 12),
        ("CHA".into(), 18),
    ]);
    d.skills.insert("Knowledge (Arcana)".into(), 23.0);
    d.abilities.push(("FEAT".into(), "Combat Expertise".into()));
    d.build_history = Some(BuildHistory {
        initial_stats: initial.clone(),
        initial_alignment: "LG".into(),
        recorded_through: 4,
        events: vec![
            BuildEvent {
                level: 3,
                action: Acquisition::Feat {
                    name: "Combat Expertise".into(),
                },
            },
            BuildEvent {
                level: 4,
                action: Acquisition::AbilityIncrease {
                    ability: "INT".into(),
                },
            },
        ],
    });
    let before = d.build_at(2, 2).unwrap();
    assert!(before.abilities.is_empty());
    assert!(before.skills.is_empty());
    assert_eq!(before.stats["INT"], 12);
    assert_eq!(e.evaluate(&d).stats["INT"], 13); // Final stale input INT 30 never leaks into computation.
    let audit = e.audit_build(&d);
    assert!(audit.decisions.iter().any(|c| c.level == 3
        && c.subject == "Combat Expertise"
        && c.status == DecisionStatus::Failed));
    d.build_history.as_mut().unwrap().events.swap(0, 1);
    assert!(d.materialized().is_err());
    d.build_history.as_mut().unwrap().events.swap(0, 1);
    // Same-level ordering matters: later choices cannot satisfy an earlier feat.
    d.build_history
        .as_mut()
        .unwrap()
        .initial_stats
        .insert("INT".into(), 14);
    d.build_history.as_mut().unwrap().events = vec![
        BuildEvent {
            level: 3,
            action: Acquisition::Feat {
                name: "Improved Trip".into(),
            },
        },
        BuildEvent {
            level: 3,
            action: Acquisition::Feat {
                name: "Combat Expertise".into(),
            },
        },
    ];
    assert!(e
        .audit_build(&d)
        .decisions
        .iter()
        .any(|c| c.subject == "Improved Trip" && c.status == DecisionStatus::Failed));
    d.build_history.as_mut().unwrap().events.swap(0, 1);
    let reordered = e.audit_build(&d);
    assert!(
        !reordered
            .decisions
            .iter()
            .any(|c| c.subject == "Improved Trip" && c.status == DecisionStatus::Failed),
        "{:?}",
        reordered.decisions
    );
    // History-free input has unknown chronology; numerical evaluation does not certify it.
    assert_eq!(
        e.audit_build(&CharacterDraft::default()).status(),
        DecisionStatus::MissingEvidence
    );
    let mut caster = CharacterDraft {
        stats: initial,
        ..Default::default()
    };
    for n in 1..=4 {
        caster
            .advancement
            .push(AdvancementFrame::single(n, "Sorcerer", n, 2, 0));
    }
    caster.spells.push(DraftSpell {
        name: "Shield".into(),
        level: 1,
        class_id: Some("Sorcerer".into()),
        times_memorized: 0,
        book: None,
    });
    let request = CastRequest {
        class_id: "Sorcerer".into(),
        spell: "Shield".into(),
        ..Default::default()
    };
    let plan = e.plan_cast(&caster, &request).unwrap();
    assert_eq!(plan.resolution.action_cost, Some(ActionCost::Standard));
    assert!(caster.class_play.scene.resources.slots_spent.is_empty());
    assert!(e.execute_cast(&caster, &request, 1).is_err());
    assert!(caster.class_play.scene.resources.slots_spent.is_empty());
    let committed = e.execute_cast(&caster, &request, 0).unwrap();
    assert_eq!(committed.state.revision, 1);
    assert_eq!(
        committed.state.scene.resources.slots_spent["sorcerer"][&1],
        1
    );
    assert!(caster.class_play.scene.resources.slots_spent.is_empty());
    // Forged client balances cannot fund an exhausted operation.
    caster
        .class_play
        .scene
        .resources
        .slots_spent
        .insert("sorcerer".into(), BTreeMap::from([(1, 99)]));
    let prior = caster.class_play.clone();
    assert!(e.plan_cast(&caster, &request).is_err());
    assert!(e.execute_cast(&caster, &request, 0).is_err());
    assert_eq!(caster.class_play, prior);
    // Preparations never grant spell knowledge or travel back into acquisition history.
    let mut wizard = CharacterDraft {
        stats: caster.stats.clone(),
        ..Default::default()
    };
    for n in 1..=4 {
        wizard
            .advancement
            .push(AdvancementFrame::single(n, "Wizard", n, 2, 0));
    }
    let shield = DraftSpell {
        name: "Shield".into(),
        level: 1,
        class_id: Some("Wizard".into()),
        times_memorized: 0,
        book: None,
    };
    wizard.build_history = Some(BuildHistory {
        initial_stats: wizard.stats.clone(),
        initial_alignment: "LG".into(),
        recorded_through: 4,
        events: vec![BuildEvent {
            level: 1,
            action: Acquisition::Spell { spell: shield },
        }],
    });
    let wizard_cast = CastRequest {
        class_id: "Wizard".into(),
        spell: "Shield".into(),
        ..Default::default()
    };
    assert!(e.plan_cast(&wizard, &wizard_cast).is_err());
    assert!(e.prepare_spell(&wizard, "Wizard", "False Life", 1).is_err());
    wizard = e.prepare_spell(&wizard, "Wizard", "Shield", 1).unwrap();
    assert!(e.plan_cast(&wizard, &wizard_cast).is_ok());
    assert_eq!(
        wizard
            .build_at(1, 1)
            .unwrap()
            .prepared_copies("Wizard", "Shield")
            .unwrap(),
        0
    );
    wizard.preparations.push(DraftSpell {
        name: "False Life".into(),
        level: 2,
        class_id: Some("Wizard".into()),
        times_memorized: 1,
        book: None,
    });
    assert!(
        !e.spell_catalog(&wizard, "Wizard")
            .unwrap()
            .iter()
            .find(|s| s.spell == "False Life")
            .unwrap()
            .known
    );
    // A list entry is not permission to learn a ninth-level spell at level one.
    let mut early = caster.clone();
    early.advancement.truncate(1);
    early.build_history = Some(BuildHistory {
        initial_stats: early.stats.clone(),
        initial_alignment: "LG".into(),
        recorded_through: 1,
        events: vec![BuildEvent {
            level: 1,
            action: Acquisition::Spell {
                spell: DraftSpell {
                    name: "Wish".into(),
                    level: 9,
                    class_id: Some("Sorcerer".into()),
                    times_memorized: 0,
                    book: None,
                },
            },
        }],
    });
    assert!(e
        .audit_build(&early)
        .decisions
        .iter()
        .any(|d| d.subject == "Wish" && d.status == DecisionStatus::Failed));
    let mut budget = TurnBudget::default();
    budget.spend(ActionCost::Swift).unwrap();
    assert!(budget.spend(ActionCost::Swift).is_err());
    budget.grant(ActionCost::Swift).unwrap();
    budget.spend(ActionCost::Swift).unwrap();
    budget.spend(ActionCost::FullRound).unwrap();
    let prior = budget.clone();
    assert!(budget.spend(ActionCost::Standard).is_err());
    assert_eq!(budget, prior);
    let mut budget = TurnBudget::default();
    budget.spend(ActionCost::Move).unwrap();
    budget.spend(ActionCost::Move).unwrap();
    assert!(budget.spend(ActionCost::FullRound).is_err());

    // Identity-selected entity requirements gate in audit_build:
    // If a race or template has requirements that are not met, audit reports it.
    let mut illegal_race_hero = early.clone();
    illegal_race_hero.race_id = "Dragonborn".into();
    let race_audit = e.audit_build(&illegal_race_hero);
    assert!(race_audit.decisions.iter().any(|d| d.level == 1));
}

#[test]
fn gestalt_npc_dual_prestige_generates_npc_tag_and_preserves_evaluation() {
    let e = wotc_engine();
    let mut d = CharacterDraft {
        alignment: "LG".into(),
        stats: BTreeMap::from([
            ("STR".into(), 10),
            ("DEX".into(), 10),
            ("CON".into(), 14),
            ("INT".into(), 14),
            ("WIS".into(), 14),
            ("CHA".into(), 18),
        ]),
        skills: BTreeMap::from([
            ("Knowledge (Arcana)".into(), 10.0),
            ("Knowledge (The Planes)".into(), 10.0),
            ("Knowledge (Religion)".into(), 10.0),
        ]),
        ..Default::default()
    };
    // 5 levels of Warmage on lane a and lane b
    for lvl in 1..=5 {
        d.advancement.push(AdvancementFrame {
            character_level: lvl,
            lanes: vec![
                AdvancementLane::new("a", "Warmage", lvl, 6, 0),
                AdvancementLane::new("b", "Warmage", lvl, 6, 0),
            ],
        });
    }
    // Level 6: dual prestige classes: Rainbow Servant and Sacred Exorcist!
    // Also simultaneously advancing Warmage casting track on both lanes.
    let mut lane_a = AdvancementLane::new("a", "Rainbow Servant", 1, 6, 0);
    lane_a.advances.push("Warmage".into());
    let mut lane_b = AdvancementLane::new("b", "Sacred Exorcist", 1, 8, 0);
    lane_b.advances.push("Warmage".into());

    d.advancement.push(AdvancementFrame {
        character_level: 6,
        lanes: vec![lane_a, lane_b],
    });
    d.build_history = Some(BuildHistory {
        initial_stats: d.stats.clone(),
        initial_alignment: "LG".into(),
        recorded_through: 6,
        events: vec![],
    });

    // 1. Numerical evaluation must succeed and remain available (not nulled/broken)
    let snapshot = e.evaluate(&d);
    assert!(
        snapshot.is_available(),
        "Numerical derive must succeed despite dual prestige NPC relaxation: {:?}",
        snapshot.diagnostics
    );
    assert_eq!(snapshot.total_level, 6);
    // Gestalt diagnostics records the UA p. 72 violation
    assert!(snapshot
        .gestalt
        .as_ref()
        .expect("Gestalt plan must be present")
        .diagnostics
        .iter()
        .any(|diag| diag.code == "gestalt.dual_prestige_lanes"));

    // 2. Audit check must produce NPC and Gestalt tags
    let audit = e.audit_build(&d);
    assert!(
        audit.tags.contains(&RuleTag::Gestalt),
        "Audit must be tagged as Gestalt"
    );
    assert!(
        audit.tags.contains(&RuleTag::Npc),
        "Audit must be tagged as NPC due to dual prestige rule relaxation"
    );
    assert!(audit.is_npc(), "audit.is_npc() must return true");

    // 3. Find the specific rule decisions for Level 6 dual prestige and dual casting advancement
    let dual_prc_decision = audit
        .decisions
        .iter()
        .find(|dec| dec.level == 6 && dec.subject == "Gestalt prestige")
        .expect("Must have a decision for Gestalt prestige at level 6");
    assert_eq!(dual_prc_decision.status, DecisionStatus::NeedsRuling);
    assert!(dual_prc_decision.tags.contains(&RuleTag::Npc));
    assert!(dual_prc_decision.tags.contains(&RuleTag::Gestalt));
    assert!(dual_prc_decision
        .explanation
        .contains("violates PC Gestalt RAW (UA p.72), relaxed as NPC"));

    let dual_casting_decision = audit
        .decisions
        .iter()
        .find(|dec| dec.level == 6 && dec.subject == "Casting advancement")
        .expect("Must have a decision for Casting advancement at level 6");
    assert_eq!(dual_casting_decision.status, DecisionStatus::NeedsRuling);
    assert!(dual_casting_decision.tags.contains(&RuleTag::Npc));
    assert!(dual_casting_decision.tags.contains(&RuleTag::Gestalt));
    assert!(dual_casting_decision.explanation.contains(
        "advances casting track `Warmage` on multiple lanes simultaneously; relaxed as NPC"
    ));
}

fn flat_stats(score: i32) -> BTreeMap<String, i32> {
    BTreeMap::from([
        ("STR".into(), score),
        ("DEX".into(), score),
        ("CON".into(), score),
        ("INT".into(), score),
        ("WIS".into(), score),
        ("CHA".into(), score),
    ])
}

fn single_class_draft(
    race_id: &str,
    class_id: &str,
    levels: u32,
    stats: BTreeMap<String, i32>,
    recorded_through: u32,
    events: Vec<BuildEvent>,
) -> CharacterDraft {
    let mut d = CharacterDraft {
        race_id: race_id.into(),
        alignment: "LG".into(),
        stats: stats.clone(),
        ..Default::default()
    };
    for n in 1..=levels {
        d.advancement
            .push(AdvancementFrame::single(n, class_id, n, 6, 0));
    }
    d.build_history = Some(BuildHistory {
        initial_stats: stats,
        initial_alignment: "LG".into(),
        recorded_through,
        events,
    });
    d
}

#[test]
fn skill_point_budget_audit_covers_normal_human_int_gestalt_cross_class_and_incomplete() {
    let e = wotc_engine();

    // 1. Dwarf Fighter 1-3, INT 10 (+0): L1 budget = 8, L2 = 2, L3 = 2.
    //    L1 spends 4 class (Climb) + 2 cross-class (Spot = 4 pts) = 8/8.
    //    L2 spends 1 class (Climb) = 1/2 (unspent allowed -> Satisfied).
    //    L3 spends 0.5 cross-class (Spot = 1 pt) + 1 class (Climb = 1 pt) = 2/2.
    let valid_events = vec![
        BuildEvent {
            level: 1,
            action: Acquisition::Skill {
                name: "Climb".into(),
                ranks: 4.0,
            },
        },
        BuildEvent {
            level: 1,
            action: Acquisition::Skill {
                name: "Spot".into(),
                ranks: 2.0,
            },
        },
        BuildEvent {
            level: 2,
            action: Acquisition::Skill {
                name: "Climb".into(),
                ranks: 1.0,
            },
        },
        BuildEvent {
            level: 3,
            action: Acquisition::Skill {
                name: "Spot".into(),
                ranks: 0.5,
            },
        },
        BuildEvent {
            level: 3,
            action: Acquisition::Skill {
                name: "Climb".into(),
                ranks: 1.0,
            },
        },
    ];
    let ok = single_class_draft("Dwarf", "Fighter", 3, flat_stats(10), 3, valid_events);
    let audit = e.audit_build(&ok);
    assert!(
        audit.errors().is_empty(),
        "valid skill spending should have no errors: {:?}",
        audit.errors()
    );
    assert_eq!(audit.verified_status(), DecisionStatus::Satisfied);
    for lvl in 1..=3 {
        assert!(
            audit.decisions.iter().any(|d| d.level == lvl
                && d.subject == "Skill points"
                && d.status == DecisionStatus::Satisfied),
            "expected Satisfied skill-point decision at level {lvl}: {:?}",
            audit.decisions
        );
    }

    // 2. Overspending on level 1 via cross-class half-rank while rank caps still pass:
    //    Climb 4 (4 pts) + Spot 2.0 (4 pts) + Listen 0.5 (1 pt) = 9 > 8.
    let mut over_l1 = ok.clone();
    over_l1.build_history.as_mut().unwrap().events.insert(
        2,
        BuildEvent {
            level: 1,
            action: Acquisition::Skill {
                name: "Listen".into(),
                ranks: 0.5,
            },
        },
    );
    let over_l1_audit = e.audit_build(&over_l1);
    assert!(
        over_l1_audit.decisions.iter().any(|d| d.level == 1
            && d.subject == "Skill points"
            && d.status == DecisionStatus::Failed),
        "expected L1 skill overspend failure: {:?}",
        over_l1_audit.decisions
    );

    // 3. Per-level budget prevents banking L1 unspent points to overspend L2:
    //    L1 spends 0 of 8, L2 spends 3 of 2 -> Failed at L2.
    let banked = single_class_draft(
        "Dwarf",
        "Fighter",
        2,
        flat_stats(10),
        2,
        vec![BuildEvent {
            level: 2,
            action: Acquisition::Skill {
                name: "Climb".into(),
                ranks: 3.0,
            },
        }],
    );
    let banked_audit = e.audit_build(&banked);
    assert!(banked_audit.decisions.iter().any(|d| d.level == 1
        && d.subject == "Skill points"
        && d.status == DecisionStatus::Satisfied));
    assert!(banked_audit.decisions.iter().any(|d| d.level == 2
        && d.subject == "Skill points"
        && d.status == DecisionStatus::Failed));

    // 4. Low INT minimum-1 floor + Human racial bonus (+1/level, x4 at L1):
    //    INT 6 (-2) Fighter: Elf gets max(2-2, 1)*4 = 4; Human gets (max(2-2, 1)+1)*4 = 8.
    let mut low_int = flat_stats(10);
    low_int.insert("INT".into(), 6);
    let human_low = single_class_draft(
        "Human",
        "Fighter",
        1,
        low_int.clone(),
        1,
        vec![
            BuildEvent {
                level: 1,
                action: Acquisition::Skill {
                    name: "Climb".into(),
                    ranks: 4.0,
                },
            },
            BuildEvent {
                level: 1,
                action: Acquisition::Skill {
                    name: "Jump".into(),
                    ranks: 4.0,
                },
            },
        ],
    );
    assert!(
        e.audit_build(&human_low).errors().is_empty(),
        "Human INT 6 Fighter 1 should get 8 skill points"
    );
    let mut elf_low = human_low.clone();
    elf_low.race_id = "Elf".into();
    assert!(
        e.audit_build(&elf_low)
            .decisions
            .iter()
            .any(|d| d.level == 1
                && d.subject == "Skill points"
                && d.status == DecisionStatus::Failed),
        "Elf INT 6 Fighter 1 only gets 4 skill points; spending 8 must fail"
    );

    // 5. Level-4 INT AbilityIncrease increases L4 budget from 2 to 3 (not retroactive to L3).
    let mut int11 = flat_stats(10);
    int11.insert("INT".into(), 11);
    let int_bump = single_class_draft(
        "Dwarf",
        "Fighter",
        4,
        int11,
        4,
        vec![
            BuildEvent {
                level: 3,
                action: Acquisition::Skill {
                    name: "Climb".into(),
                    ranks: 2.0,
                },
            },
            BuildEvent {
                level: 4,
                action: Acquisition::AbilityIncrease {
                    ability: "INT".into(),
                },
            },
            BuildEvent {
                level: 4,
                action: Acquisition::Skill {
                    name: "Climb".into(),
                    ranks: 3.0,
                },
            },
        ],
    );
    assert!(
        e.audit_build(&int_bump).errors().is_empty(),
        "L4 INT increase (11->12) should unlock 3 skill points at L4: {:?}",
        e.audit_build(&int_bump).errors()
    );
    let mut retro_cheat = int_bump.clone();
    retro_cheat.build_history.as_mut().unwrap().events[0].action = Acquisition::Skill {
        name: "Climb".into(),
        ranks: 3.0,
    };
    assert!(
        e.audit_build(&retro_cheat)
            .decisions
            .iter()
            .any(|d| d.level == 3
                && d.subject == "Skill points"
                && d.status == DecisionStatus::Failed),
        "L4 INT increase must not retroactively expand L3 budget"
    );

    // 6. Multiclass cross-class purchase cost vs cumulative class-skill rank cap:
    //    Human Fighter 1 / Wizard 1 (INT 10 -> L2 Wizard budget = 2 + 0 + 1 = 3).
    //    Climb is a Fighter class skill (rank cap 5 at L2) but cross-class for Wizard (2 pts/rank).
    let mut multiclass = CharacterDraft {
        race_id: "Human".into(),
        alignment: "LG".into(),
        stats: flat_stats(10),
        advancement: vec![
            AdvancementFrame::single(1, "Fighter", 1, 10, 0),
            AdvancementFrame::single(2, "Wizard", 1, 4, 0),
        ],
        build_history: Some(BuildHistory {
            initial_stats: flat_stats(10),
            initial_alignment: "LG".into(),
            recorded_through: 2,
            events: vec![BuildEvent {
                level: 2,
                action: Acquisition::Skill {
                    name: "Climb".into(),
                    ranks: 2.0,
                },
            }],
        }),
        ..Default::default()
    };
    let mc_over = e.audit_build(&multiclass);
    assert!(mc_over
        .decisions
        .iter()
        .any(|d| d.level == 2 && d.subject == "Climb" && d.status == DecisionStatus::Satisfied));
    assert!(
        mc_over.decisions.iter().any(|d| d.level == 2
            && d.subject == "Skill points"
            && d.status == DecisionStatus::Failed),
        "Buying 2 ranks of Climb on a Wizard level costs 4 pts > 3 budget: {:?}",
        mc_over.decisions
    );
    multiclass.build_history.as_mut().unwrap().events[0].action = Acquisition::Skill {
        name: "Climb".into(),
        ranks: 1.5,
    };
    assert!(
        e.audit_build(&multiclass).errors().is_empty(),
        "Buying 1.5 cross-class ranks of Climb on Wizard level costs 3 pts == 3 budget"
    );

    // 7. Gestalt max-of-lanes: Dwarf Fighter (2) // Rogue (8) at L1, INT 10 -> 8 * 4 = 32 pts.
    let mut gestalt_events = Vec::new();
    for skill in [
        "Hide",
        "Move Silently",
        "Spot",
        "Listen",
        "Search",
        "Disable Device",
        "Open Lock",
        "Tumble",
    ] {
        gestalt_events.push(BuildEvent {
            level: 1,
            action: Acquisition::Skill {
                name: skill.into(),
                ranks: 4.0,
            },
        });
    }
    let mut gestalt = CharacterDraft {
        race_id: "Dwarf".into(),
        alignment: "LG".into(),
        stats: flat_stats(10),
        advancement: vec![AdvancementFrame {
            character_level: 1,
            lanes: vec![
                AdvancementLane::new("a", "Fighter", 1, 10, 0),
                AdvancementLane::new("b", "Rogue", 1, 6, 0),
            ],
        }],
        build_history: Some(BuildHistory {
            initial_stats: flat_stats(10),
            initial_alignment: "LG".into(),
            recorded_through: 1,
            events: gestalt_events,
        }),
        ..Default::default()
    };
    assert!(
        e.audit_build(&gestalt).errors().is_empty(),
        "Gestalt Fighter//Rogue L1 should have 32 skill points"
    );
    gestalt
        .build_history
        .as_mut()
        .unwrap()
        .events
        .push(BuildEvent {
            level: 1,
            action: Acquisition::Skill {
                name: "Climb".into(),
                ranks: 1.0,
            },
        });
    assert!(e
        .audit_build(&gestalt)
        .decisions
        .iter()
        .any(|d| d.level == 1
            && d.subject == "Skill points"
            && d.status == DecisionStatus::Failed));

    // 8. Incomplete history (recorded_through == 0 / audit_sequence):
    //    Never emits false Failed on unrecorded levels -> emits MissingEvidence.
    let unrecorded = single_class_draft("Dwarf", "Fighter", 2, flat_stats(10), 0, vec![]);
    let unrec_audit = e.audit_build(&unrecorded);
    assert!(unrec_audit.errors().is_empty());
    assert!(unrec_audit.decisions.iter().any(|d| d.level == 1
        && d.subject == "Skill points"
        && d.status == DecisionStatus::MissingEvidence));
    assert!(unrec_audit.decisions.iter().any(|d| d.level == 2
        && d.subject == "Skill points"
        && d.status == DecisionStatus::MissingEvidence));
}

#[test]
fn feat_slot_quota_audit_covers_progression_human_flaw_pools_auto_grants_and_incomplete() {
    let e = wotc_engine();
    let stats = flat_stats(14);

    // 1. Elf Fighter 1 (recorded_through = 1): 1 ordinary slot.
    let ok_elf = single_class_draft(
        "Elf",
        "Fighter",
        1,
        stats.clone(),
        1,
        vec![BuildEvent {
            level: 1,
            action: Acquisition::Feat {
                name: "Power Attack".into(),
            },
        }],
    );
    let ok_audit = e.audit_build(&ok_elf);
    assert!(ok_audit.errors().is_empty(), "{:?}", ok_audit.errors());
    assert!(ok_audit.decisions.iter().any(|d| d.level == 1
        && d.subject == "Feat slots"
        && d.status == DecisionStatus::Satisfied));

    // Second ordinary Acquisition::Feat on Elf Fighter 1 -> Failed (2 > 1).
    let mut over_elf = ok_elf.clone();
    over_elf
        .build_history
        .as_mut()
        .unwrap()
        .events
        .push(BuildEvent {
            level: 1,
            action: Acquisition::Feat {
                name: "Iron Will".into(),
            },
        });
    assert!(
        e.audit_build(&over_elf)
            .decisions
            .iter()
            .any(|d| d.level == 1
                && d.subject == "Feat slots"
                && d.status == DecisionStatus::Failed),
        "2 ordinary feats at L1 for Elf must exceed 1 ordinary slot"
    );

    // 2. Human Fighter 1: 2 ordinary slots (1 level + 1 racial).
    let mut human = over_elf.clone();
    human.race_id = "Human".into();
    assert!(
        e.audit_build(&human).errors().is_empty(),
        "Human should have 2 ordinary feat slots at L1"
    );
    human
        .build_history
        .as_mut()
        .unwrap()
        .events
        .push(BuildEvent {
            level: 1,
            action: Acquisition::Feat {
                name: "Toughness".into(),
            },
        });
    assert!(e
        .audit_build(&human)
        .decisions
        .iter()
        .any(|d| d.level == 1 && d.subject == "Feat slots" && d.status == DecisionStatus::Failed));

    // 3. BonusFirstLevelFeat-only race (Silverbrow Human): 2 ordinary slots at L1.
    let mut silverbrow = over_elf.clone();
    silverbrow.race_id = "Silverbrow Human".into();
    assert!(
        e.audit_build(&silverbrow).errors().is_empty(),
        "Silverbrow Human should have 2 ordinary feat slots at L1: {:?}",
        e.audit_build(&silverbrow).errors()
    );

    // 4. Flaw bonus feat grants +1 ordinary feat slot at level 1.
    let mut with_flaw = over_elf.clone();
    with_flaw
        .build_history
        .as_mut()
        .unwrap()
        .events
        .push(BuildEvent {
            level: 1,
            action: Acquisition::PoolFeat {
                name: "Inattentive".into(),
                pool: "Flaw".into(),
            },
        });
    assert!(
        e.audit_build(&with_flaw).errors().is_empty(),
        "Elf with 1 Flaw should have 2 ordinary feat slots at L1: {:?}",
        e.audit_build(&with_flaw).errors()
    );

    // 5. PoolFeat draws from Fighter Feat pool, NOT ordinary feat slots.
    let pool_fighter = single_class_draft(
        "Elf",
        "Fighter",
        1,
        stats.clone(),
        1,
        vec![
            BuildEvent {
                level: 1,
                action: Acquisition::Feat {
                    name: "Iron Will".into(),
                },
            },
            BuildEvent {
                level: 1,
                action: Acquisition::PoolFeat {
                    name: "Power Attack".into(),
                    pool: "Fighter Feat".into(),
                },
            },
        ],
    );
    let pool_audit = e.audit_build(&pool_fighter);
    assert!(
        pool_audit.errors().is_empty(),
        "Fighter bonus PoolFeat must not consume ordinary feat slot: {:?}",
        pool_audit.errors()
    );

    // 6. Automatic class bonus feat grants (Wizard 1 Scribe Scroll, Ranger 1 Track)
    //    do not consume ordinary feat slots when recorded in history.
    let auto_wizard = single_class_draft(
        "Elf",
        "Wizard",
        1,
        stats.clone(),
        1,
        vec![
            BuildEvent {
                level: 1,
                action: Acquisition::Feat {
                    name: "Spell Focus (Evocation)".into(),
                },
            },
            BuildEvent {
                level: 1,
                action: Acquisition::Feat {
                    name: "Scribe Scroll".into(),
                },
            },
        ],
    );
    assert!(
        e.audit_build(&auto_wizard).errors().is_empty(),
        "Wizard 1 automatic Scribe Scroll must not consume ordinary slot: {:?}",
        e.audit_build(&auto_wizard).errors()
    );
    let auto_ranger = single_class_draft(
        "Elf",
        "Ranger",
        1,
        stats.clone(),
        1,
        vec![
            BuildEvent {
                level: 1,
                action: Acquisition::Feat {
                    name: "Point Blank Shot".into(),
                },
            },
            BuildEvent {
                level: 1,
                action: Acquisition::Feat {
                    name: "Track".into(),
                },
            },
        ],
    );
    assert!(
        e.audit_build(&auto_ranger).errors().is_empty(),
        "Ranger 1 automatic Track must not consume ordinary slot: {:?}",
        e.audit_build(&auto_ranger).errors()
    );

    // 7. Incomplete history (audit_sequence / recorded_through == 0):
    //    Excess feats emit MissingEvidence (never false Failed) because bonus/flaw sources may be omitted.
    let seq_draft = CharacterDraft {
        race_id: "Elf".into(),
        alignment: "LG".into(),
        stats,
        advancement: vec![AdvancementFrame::single(1, "Fighter", 1, 10, 0)],
        ..Default::default()
    };
    let seq_audit = e.audit_sequence(
        &seq_draft,
        &[
            (1, "Power Attack".into()),
            (1, "Iron Will".into()),
            (1, "Toughness".into()),
        ],
    );
    assert!(
        seq_audit.errors().is_empty(),
        "audit_sequence must not emit false Failed on unrecorded feat sources: {:?}",
        seq_audit.errors()
    );
    assert!(seq_audit.decisions.iter().any(|d| d.level == 1
        && d.subject == "Feat slots"
        && d.status == DecisionStatus::MissingEvidence));
}

#[test]
fn known_spell_quota_audit_covers_spontaneous_prestige_prepared_fixed_list_and_unmodeled() {
    let e = wotc_engine();
    let stats = flat_stats(18);
    let spell_ev = |level: u32, class_id: &str, spell_level: u32, name: &str| BuildEvent {
        level,
        action: Acquisition::Spell {
            spell: DraftSpell {
                name: name.into(),
                level: spell_level,
                class_id: Some(class_id.into()),
                times_memorized: 0,
                book: None,
            },
        },
    };

    // 1. Sorcerer 1 (spells_known[1] = [4, 2]): 2 L1 spells OK, 3rd L1 spell Fails.
    let sorc_ok = single_class_draft(
        "Human",
        "Sorcerer",
        1,
        stats.clone(),
        1,
        vec![
            spell_ev(1, "Sorcerer", 1, "Shield"),
            spell_ev(1, "Sorcerer", 1, "Magic Missile"),
        ],
    );
    let sorc_ok_audit = e.audit_build(&sorc_ok);
    assert!(
        sorc_ok_audit.errors().is_empty(),
        "Sorcerer 1 learning 2 L1 spells should pass: {:?}",
        sorc_ok_audit.errors()
    );
    assert!(sorc_ok_audit
        .decisions
        .iter()
        .any(|d| d.subject == "Magic Missile"
            && d.status == DecisionStatus::Satisfied
            && d.explanation.contains("2 of 2")));

    let mut sorc_over = sorc_ok.clone();
    sorc_over
        .build_history
        .as_mut()
        .unwrap()
        .events
        .push(spell_ev(1, "Sorcerer", 1, "Grease"));
    let sorc_over_audit = e.audit_build(&sorc_over);
    assert!(
        sorc_over_audit
            .decisions
            .iter()
            .any(|d| d.subject == "Grease"
                && d.status == DecisionStatus::Failed
                && d.explanation.contains("exceeds quota")),
        "3rd L1 spell at Sorcerer 1 must fail known-spell quota: {:?}",
        sorc_over_audit.decisions
    );

    // Duplicate spell on spontaneous track also fails.
    let mut sorc_dup = single_class_draft(
        "Human",
        "Sorcerer",
        1,
        stats.clone(),
        1,
        vec![
            spell_ev(1, "Sorcerer", 1, "Shield"),
            spell_ev(1, "Sorcerer", 1, "Shield"),
        ],
    );
    assert!(
        e.audit_build(&sorc_dup)
            .decisions
            .iter()
            .any(|d| d.subject == "Shield"
                && d.status == DecisionStatus::Failed
                && d.explanation.contains("already known")),
        "Duplicate known spell on Sorcerer must fail"
    );

    // Learning 3rd L1 spell at Sorcerer 3 (spells_known[3] = [5, 3]) succeeds.
    let sorc_l3 = single_class_draft(
        "Human",
        "Sorcerer",
        3,
        stats.clone(),
        3,
        vec![
            spell_ev(1, "Sorcerer", 1, "Shield"),
            spell_ev(1, "Sorcerer", 1, "Magic Missile"),
            spell_ev(3, "Sorcerer", 1, "Grease"),
        ],
    );
    assert!(
        e.audit_build(&sorc_l3).errors().is_empty(),
        "Sorcerer 3 learning 3rd L1 spell should pass: {:?}",
        e.audit_build(&sorc_l3).errors()
    );

    // Prestige-advanced spontaneous casting uses effective casting level:
    // Sorcerer 4 (1 L2 known) + Sacred Exorcist 1 advancing Sorcerer -> effective level 5 (2 L2 known).
    let mut prc_sorc = CharacterDraft {
        race_id: "Human".into(),
        alignment: "LG".into(),
        stats: stats.clone(),
        advancement: vec![
            AdvancementFrame::single(1, "Sorcerer", 1, 4, 0),
            AdvancementFrame::single(2, "Sorcerer", 2, 4, 0),
            AdvancementFrame::single(3, "Sorcerer", 3, 4, 0),
            AdvancementFrame::single(4, "Sorcerer", 4, 4, 0),
        ],
        build_history: Some(BuildHistory {
            initial_stats: stats.clone(),
            initial_alignment: "LG".into(),
            recorded_through: 5,
            events: vec![
                spell_ev(5, "Sorcerer", 2, "Web"),
                spell_ev(5, "Sorcerer", 2, "Invisibility"),
            ],
        }),
        ..Default::default()
    };
    let mut prc_frame = AdvancementFrame::single(5, "Sacred Exorcist", 1, 8, 0);
    prc_frame.lanes[0].advances.push("Sorcerer".into());
    prc_sorc.advancement.push(prc_frame);
    let prc_sorc_audit = e.audit_build(&prc_sorc);
    assert!(
        prc_sorc_audit.decisions.iter().any(|d| d.level == 5
            && d.subject == "Invisibility"
            && d.status == DecisionStatus::Satisfied
            && d.explanation.contains("2 of 2")
            && d.explanation.contains("effective casting level 5")),
        "Prestige-advanced Sorcerer effective level 5 should allow 2 L2 spells known: {:?}",
        prc_sorc_audit.decisions
    );

    // 2. Bonus domain spell does not consume Sorcerer's base known-spell quota:
    //    Fire domain grants Burning Hands (L1); with 2 base L1 spells + Burning Hands -> Satisfied.
    sorc_dup.domains.push("Fire".into());
    sorc_dup.build_history.as_mut().unwrap().events = vec![
        spell_ev(1, "Sorcerer", 1, "Shield"),
        spell_ev(1, "Sorcerer", 1, "Magic Missile"),
        spell_ev(1, "Sorcerer", 1, "Burning Hands"),
    ];
    let domain_audit = e.audit_build(&sorc_dup);
    assert!(
        domain_audit.errors().is_empty(),
        "Domain bonus spell should not consume base known-spell quota: {:?}",
        domain_audit.errors()
    );
    assert!(domain_audit
        .decisions
        .iter()
        .any(|d| d.subject == "Burning Hands"
            && d.status == DecisionStatus::Satisfied
            && d.explanation.contains("Bonus/domain/expanded")));

    // 3. Prepared caster (Wizard) is excluded from spontaneous known-spell quota.
    let wizard = single_class_draft(
        "Human",
        "Wizard",
        1,
        stats.clone(),
        1,
        vec![
            spell_ev(1, "Wizard", 1, "Shield"),
            spell_ev(1, "Wizard", 1, "Magic Missile"),
            spell_ev(1, "Wizard", 1, "Grease"),
            spell_ev(1, "Wizard", 1, "Mage Armor"),
        ],
    );
    let wiz_audit = e.audit_build(&wizard);
    assert!(wiz_audit.errors().is_empty(), "{:?}", wiz_audit.errors());
    assert_eq!(wiz_audit.verified_status(), DecisionStatus::Satisfied);

    // 4. Entire-list spontaneous caster (Warmage) is excluded from fixed known-spell quota.
    let warmage = single_class_draft(
        "Human",
        "Warmage",
        1,
        stats.clone(),
        1,
        vec![
            spell_ev(1, "Warmage", 1, "Magic Missile"),
            spell_ev(1, "Warmage", 1, "Burning Hands"),
            spell_ev(1, "Warmage", 1, "Shocking Grasp"),
            spell_ev(1, "Warmage", 1, "True Strike"),
        ],
    );
    let wm_audit = e.audit_build(&warmage);
    assert!(wm_audit.errors().is_empty(), "{:?}", wm_audit.errors());
    assert_eq!(wm_audit.verified_status(), DecisionStatus::Satisfied);

    // 5. Spontaneous caster with no modeled spells_known table (Duskblade) emits NotImplemented.
    let duskblade = single_class_draft(
        "Human",
        "Duskblade",
        1,
        stats,
        1,
        vec![spell_ev(1, "Duskblade", 1, "Shocking Grasp")],
    );
    let db_audit = e.audit_build(&duskblade);
    assert!(db_audit.errors().is_empty(), "{:?}", db_audit.errors());
    assert!(
        db_audit
            .decisions
            .iter()
            .any(|d| d.subject == "Shocking Grasp"
                && d.status == DecisionStatus::NotImplemented
                && d.explanation.contains("no modeled spells_known table")),
        "Duskblade should emit NotImplemented known-spell quota note: {:?}",
        db_audit.decisions
    );
}

#[test]
fn retrain_feat_audit_detects_later_feat_prc_and_self_dependencies() {
    let e = wotc_engine();
    let stats = flat_stats(16);

    // 1. Retraining a feat required by a LATER feat -> Failed naming the dependent feat.
    let later_feat_broken = single_class_draft(
        "Human",
        "Fighter",
        3,
        stats.clone(),
        3,
        vec![
            BuildEvent {
                level: 1,
                action: Acquisition::Feat {
                    name: "Power Attack".into(),
                },
            },
            BuildEvent {
                level: 2,
                action: Acquisition::RetrainFeat {
                    old: "Power Attack".into(),
                    new: "Toughness".into(),
                },
            },
            BuildEvent {
                level: 3,
                action: Acquisition::Feat {
                    name: "Cleave".into(),
                },
            },
        ],
    );
    let audit1 = e.audit_build(&later_feat_broken);
    assert!(
        audit1.decisions.iter().any(|d| d.level == 2
            && d.subject == "Toughness"
            && d.status == DecisionStatus::Failed
            && d.explanation.contains("Cleave")),
        "Retraining Power Attack before Cleave must fail naming Cleave: {:?}",
        audit1.decisions
    );

    // 2. Retraining a feat required by an ALREADY-ACQUIRED active feat -> Failed.
    let active_feat_broken = single_class_draft(
        "Human",
        "Fighter",
        2,
        stats.clone(),
        2,
        vec![
            BuildEvent {
                level: 1,
                action: Acquisition::Feat {
                    name: "Power Attack".into(),
                },
            },
            BuildEvent {
                level: 1,
                action: Acquisition::Feat {
                    name: "Cleave".into(),
                },
            },
            BuildEvent {
                level: 2,
                action: Acquisition::RetrainFeat {
                    old: "Power Attack".into(),
                    new: "Toughness".into(),
                },
            },
        ],
    );
    let audit2 = e.audit_build(&active_feat_broken);
    assert!(
        audit2.decisions.iter().any(|d| d.level == 2
            && d.subject == "Toughness"
            && d.status == DecisionStatus::Failed
            && d.explanation.contains("Cleave")),
        "Retraining Power Attack while Cleave remains active must fail: {:?}",
        audit2.decisions
    );

    // 3. Retraining a prerequisite directly into its dependent (Power Attack -> Cleave) -> Failed.
    let self_broken = single_class_draft(
        "Human",
        "Fighter",
        2,
        stats.clone(),
        2,
        vec![
            BuildEvent {
                level: 1,
                action: Acquisition::Feat {
                    name: "Power Attack".into(),
                },
            },
            BuildEvent {
                level: 2,
                action: Acquisition::RetrainFeat {
                    old: "Power Attack".into(),
                    new: "Cleave".into(),
                },
            },
        ],
    );
    let audit3 = e.audit_build(&self_broken);
    assert!(
        audit3
            .decisions
            .iter()
            .any(|d| d.level == 2 && d.subject == "Cleave" && d.status == DecisionStatus::Failed),
        "Retraining Power Attack into Cleave must fail: {:?}",
        audit3.decisions
    );

    // 4. Retraining a feat required by a LATER prestige class entry (Abjurant Champion requires Combat Casting) -> Failed.
    //    Fighter 5 / Wizard 1 does NOT grant Combat Casting automatically, so retraining it breaks Abjurant Champion at level 7.
    let prc_broken = CharacterDraft {
        race_id: "Human".into(),
        alignment: "LG".into(),
        stats: stats.clone(),
        advancement: vec![
            AdvancementFrame::single(1, "Fighter", 1, 10, 0),
            AdvancementFrame::single(2, "Fighter", 2, 10, 0),
            AdvancementFrame::single(3, "Fighter", 3, 10, 0),
            AdvancementFrame::single(4, "Fighter", 4, 10, 0),
            AdvancementFrame::single(5, "Fighter", 5, 10, 0),
            AdvancementFrame::single(6, "Wizard", 1, 4, 0),
            AdvancementFrame::single(7, "Abjurant Champion", 1, 10, 0),
        ],
        build_history: Some(BuildHistory {
            initial_stats: stats.clone(),
            initial_alignment: "LG".into(),
            recorded_through: 7,
            events: vec![
                BuildEvent {
                    level: 1,
                    action: Acquisition::Feat {
                        name: "Combat Casting".into(),
                    },
                },
                BuildEvent {
                    level: 6,
                    action: Acquisition::RetrainFeat {
                        old: "Combat Casting".into(),
                        new: "Toughness".into(),
                    },
                },
            ],
        }),
        ..Default::default()
    };
    let audit4 = e.audit_build(&prc_broken);
    assert!(
        audit4.decisions.iter().any(|d| d.level == 6
            && d.subject == "Toughness"
            && d.status == DecisionStatus::Failed
            && d.explanation.contains("Abjurant Champion")),
        "Retraining Combat Casting before Abjurant Champion entry must fail naming Abjurant Champion: {:?}",
        audit4.decisions
    );

    // 5. Replacing a Metamagic feat with another Metamagic feat before Incantatrix does NOT break
    //    Incantatrix's `TYPE.Metamagic` requirement (stays NeedsRuling, not Failed).
    let mut incantatrix_ok = CharacterDraft {
        race_id: "Human".into(),
        alignment: "LG".into(),
        stats: stats.clone(),
        advancement: vec![
            AdvancementFrame::single(1, "Wizard", 1, 4, 0),
            AdvancementFrame::single(2, "Wizard", 2, 4, 0),
            AdvancementFrame::single(3, "Wizard", 3, 4, 0),
            AdvancementFrame::single(4, "Wizard", 4, 4, 0),
            AdvancementFrame::single(5, "Wizard", 5, 4, 0),
            AdvancementFrame::single(6, "Incantatrix", 1, 4, 0),
        ],
        build_history: Some(BuildHistory {
            initial_stats: stats.clone(),
            initial_alignment: "LG".into(),
            recorded_through: 6,
            events: vec![
                BuildEvent {
                    level: 1,
                    action: Acquisition::Feat {
                        name: "Iron Will".into(),
                    },
                },
                BuildEvent {
                    level: 1,
                    action: Acquisition::Feat {
                        name: "Empower Spell".into(),
                    },
                },
                BuildEvent {
                    level: 5,
                    action: Acquisition::RetrainFeat {
                        old: "Empower Spell".into(),
                        new: "Extend Spell".into(),
                    },
                },
            ],
        }),
        ..Default::default()
    };
    let audit5 = e.audit_build(&incantatrix_ok);
    assert!(
        audit5.decisions.iter().any(|d| d.level == 5
            && d.subject == "Extend Spell"
            && d.status == DecisionStatus::NeedsRuling),
        "Swapping one Metamagic feat for another should keep NeedsRuling: {:?}",
        audit5.decisions
    );
    assert!(
        !audit5.decisions.iter().any(|d| d.level == 5
            && d.subject == "Extend Spell"
            && d.status == DecisionStatus::Failed),
        "Swapping one Metamagic feat for another must not fail retraining dependency check"
    );

    // Swapping the sole Metamagic feat for Toughness DOES break Incantatrix -> Failed!
    incantatrix_ok.build_history.as_mut().unwrap().events[2].action = Acquisition::RetrainFeat {
        old: "Empower Spell".into(),
        new: "Toughness".into(),
    };
    let audit5_bad = e.audit_build(&incantatrix_ok);
    assert!(
        audit5_bad.decisions.iter().any(|d| d.level == 5
            && d.subject == "Toughness"
            && d.status == DecisionStatus::Failed
            && d.explanation.contains("Incantatrix")),
        "Retraining sole Metamagic feat to Toughness before Incantatrix must fail: {:?}",
        audit5_bad.decisions
    );

    // 6. Independent feat retraining & retraining dependent first then prereq -> NeedsRuling (no Failed).
    let independent = single_class_draft(
        "Human",
        "Fighter",
        3,
        stats,
        3,
        vec![
            BuildEvent {
                level: 1,
                action: Acquisition::Feat {
                    name: "Power Attack".into(),
                },
            },
            BuildEvent {
                level: 1,
                action: Acquisition::Feat {
                    name: "Cleave".into(),
                },
            },
            BuildEvent {
                level: 2,
                action: Acquisition::RetrainFeat {
                    old: "Cleave".into(),
                    new: "Iron Will".into(),
                },
            },
            BuildEvent {
                level: 3,
                action: Acquisition::RetrainFeat {
                    old: "Power Attack".into(),
                    new: "Toughness".into(),
                },
            },
        ],
    );
    let audit6 = e.audit_build(&independent);
    assert!(
        audit6.errors().is_empty(),
        "Retraining Cleave away before retraining Power Attack should not fail: {:?}",
        audit6.errors()
    );
    assert!(audit6.decisions.iter().any(|d| d.level == 3
        && d.subject == "Toughness"
        && d.status == DecisionStatus::NeedsRuling));

    // 7. Re-acquiring `old` before the dependent feat does NOT falsely fail retraining.
    let reacquired = single_class_draft(
        "Human",
        "Fighter",
        6,
        flat_stats(16),
        6,
        vec![
            BuildEvent {
                level: 1,
                action: Acquisition::Feat {
                    name: "Power Attack".into(),
                },
            },
            BuildEvent {
                level: 2,
                action: Acquisition::RetrainFeat {
                    old: "Power Attack".into(),
                    new: "Toughness".into(),
                },
            },
            BuildEvent {
                level: 3,
                action: Acquisition::Feat {
                    name: "Power Attack".into(),
                },
            },
            BuildEvent {
                level: 6,
                action: Acquisition::Feat {
                    name: "Cleave".into(),
                },
            },
        ],
    );
    let audit7 = e.audit_build(&reacquired);
    assert!(
        audit7.errors().is_empty(),
        "Re-acquiring Power Attack before Cleave must not trigger false retraining failure: {:?}",
        audit7.errors()
    );
    assert!(audit7.decisions.iter().any(|d| d.level == 2
        && d.subject == "Toughness"
        && d.status == DecisionStatus::NeedsRuling));

    // Row-0 Coverage note accurately reflects the closed audit gaps.
    let coverage = audit6
        .decisions
        .iter()
        .find(|d| d.level == 0 && d.subject == "Coverage")
        .expect("row-0 Coverage decision must exist");
    assert_eq!(coverage.status, DecisionStatus::NotImplemented);
    assert!(coverage
        .explanation
        .contains("per-level skill-point budgets"));
    assert!(coverage
        .explanation
        .contains("ordinary/pool feat slot quotas"));
    assert!(coverage
        .explanation
        .contains("modeled spontaneous known-spell quotas"));
    assert!(coverage
        .explanation
        .contains("recorded feat retraining dependencies"));
}
