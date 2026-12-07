//! Engine-core integration tests for unified `CreatureBody`, `PRERACE` `counts_as`
//! ancestry closure, 3.5e vs PF1e Undead `RuleLens` projection, `Augmented <PriorType>`
//! preservation, template movement & Hit Die transforms, chronological `acquired_templates`
//! auditing, Racial `SlotTree` ART collision reporting, and Dread Necromancer runtime overlay.

use pcgen_core::build::{Acquisition, BuildEvent, BuildHistory, DecisionStatus};
use pcgen_core::coords::SlotPath;
use pcgen_core::creature_body::{
    AcquiredTemplateStep, AlternateRacialTrait, RacialTraitSlot, TemplateCostModel,
};
use pcgen_core::vocab::EntityCategory;
use pcgen_core::{
    AdvancementFrame, CharacterDraft, CompiledRulePack, EntityId, Predicate, RaceSpec,
};
use pcgen_engine_core::Engine;
use pcgen_test_support::{base_stats, official_core_engine, official_pack};

fn insert_prerace_feat(pack: &mut CompiledRulePack, id: &str, specs: Vec<RaceSpec>) {
    let Some(mut template_feat) = pack
        .entities
        .iter()
        .find(|e| e.category == EntityCategory::Feat)
        .cloned()
    else {
        panic!("expected at least one Feat entity in official pack");
    };
    template_feat.id = EntityId::new("35e", "test", "FEAT", id);
    template_feat.name = id.to_string();
    template_feat.effects.clear();
    template_feat.requirements = vec![Predicate::RaceMatches {
        specs,
        min_count: 1,
    }];
    pack.entities.push(template_feat);
}

#[test]
fn prerace_matches_counts_as_and_species_family_for_subraces_and_hybrids() {
    let mut pack = official_pack().clone();
    insert_prerace_feat(
        &mut pack,
        "Test Elf Heritage",
        vec![RaceSpec::Name("Elf".into())],
    );
    insert_prerace_feat(
        &mut pack,
        "Test Dwarf Heritage",
        vec![RaceSpec::Name("Dwarf".into())],
    );
    insert_prerace_feat(
        &mut pack,
        "Test Human Heritage",
        vec![RaceSpec::Name("Human".into())],
    );
    insert_prerace_feat(
        &mut pack,
        "Test Dragonblood Heritage",
        vec![RaceSpec::Name("Dragonblood".into())],
    );
    insert_prerace_feat(
        &mut pack,
        "Test Augmented Humanoid Feat",
        vec![RaceSpec::Subtype("Augmented Humanoid".into())],
    );

    let engine = Engine::new(pack);

    let cases: &[(&str, &[&str], &[&str])] = &[
        (
            "Forestlord Elf",
            &["Test Elf Heritage", "Test Dragonblood Heritage"],
            &["Test Dwarf Heritage"],
        ),
        (
            "Aquatic Dwarf",
            &["Test Dwarf Heritage"],
            &["Test Elf Heritage"],
        ),
        ("Sun Elf", &["Test Elf Heritage"], &["Test Dwarf Heritage"]),
        (
            "Half-Elf",
            &["Test Elf Heritage", "Test Human Heritage"],
            &["Test Dwarf Heritage"],
        ),
        (
            "Silverbrow Human",
            &["Test Human Heritage", "Test Dragonblood Heritage"],
            &["Test Elf Heritage"],
        ),
    ];

    for &(race_id, allowed_feats, denied_feats) in cases {
        for &feat in allowed_feats {
            let stats = base_stats(12);
            let draft = CharacterDraft {
                race_id: race_id.into(),
                abilities: vec![("FEAT".into(), feat.into())],
                advancement: vec![AdvancementFrame::single(1, "Fighter", 1, 10, 0)],
                stats: stats.clone(),
                build_history: Some(BuildHistory {
                    initial_stats: stats,
                    initial_alignment: "N".into(),
                    recorded_through: 1,
                    events: vec![BuildEvent {
                        level: 1,
                        action: Acquisition::Feat { name: feat.into() },
                    }],
                }),
                ..Default::default()
            };
            let audit = engine.audit_build(&draft);
            assert!(
                audit.decisions.iter().any(|d| {
                    d.subject.eq_ignore_ascii_case(feat) && d.status == DecisionStatus::Satisfied
                }),
                "expected '{race_id}' to satisfy PRERACE feat '{feat}', decisions: {:?}",
                audit.decisions
            );
            let snap = engine.evaluate(&draft);
            let Some(ref body) = snap.creature_body else {
                panic!("expected snapshot.creature_body for '{race_id}'");
            };
            assert_eq!(body.race_id, race_id);
        }

        for &feat in denied_feats {
            let stats = base_stats(12);
            let draft = CharacterDraft {
                race_id: race_id.into(),
                abilities: vec![("FEAT".into(), feat.into())],
                advancement: vec![AdvancementFrame::single(1, "Fighter", 1, 10, 0)],
                stats: stats.clone(),
                build_history: Some(BuildHistory {
                    initial_stats: stats,
                    initial_alignment: "N".into(),
                    recorded_through: 1,
                    events: vec![BuildEvent {
                        level: 1,
                        action: Acquisition::Feat { name: feat.into() },
                    }],
                }),
                ..Default::default()
            };
            let audit = engine.audit_build(&draft);
            assert!(
                audit.decisions.iter().any(|d| {
                    d.subject.eq_ignore_ascii_case(feat) && d.status == DecisionStatus::Failed
                }),
                "expected '{race_id}' NOT to satisfy PRERACE feat '{feat}', decisions: {:?}",
                audit.decisions
            );
        }
    }

    // Half-Celestial Human must satisfy PRERACE:1,RACESUBTYPE=Augmented Humanoid.
    let stats = base_stats(12);
    let aug_draft = CharacterDraft {
        race_id: "Human".into(),
        templates: vec!["Half-Celestial".into()],
        abilities: vec![("FEAT".into(), "Test Augmented Humanoid Feat".into())],
        advancement: vec![AdvancementFrame::single(1, "Fighter", 1, 10, 0)],
        stats: stats.clone(),
        build_history: Some(BuildHistory {
            initial_stats: stats,
            initial_alignment: "NG".into(),
            recorded_through: 1,
            events: vec![BuildEvent {
                level: 1,
                action: Acquisition::Feat {
                    name: "Test Augmented Humanoid Feat".into(),
                },
            }],
        }),
        ..Default::default()
    };
    let aug_audit = engine.audit_build(&aug_draft);
    assert!(
        aug_audit.decisions.iter().any(|d| {
            d.subject
                .eq_ignore_ascii_case("Test Augmented Humanoid Feat")
                && d.status == DecisionStatus::Satisfied
        }),
        "expected Half-Celestial Human to satisfy RACESUBTYPE=Augmented Humanoid: {:?}",
        aug_audit.decisions
    );
}

#[test]
fn undead_rule_lens_projects_pf1e_cha_hp_and_fort_vs_35e_zero_con_hp() {
    let mut stats = base_stats(10);
    stats.insert("CON".into(), 16);
    stats.insert("CHA".into(), 18); // +4 base CHA, +2 Lich = 20 (+5)

    let draft = CharacterDraft {
        id: "lich-lens-test".into(),
        name: "Lich Lens Test".into(),
        race_id: "Human".into(),
        alignment: "NE".into(),
        advancement: (1..=4)
            .map(|lvl| AdvancementFrame::single(lvl, "Wizard", lvl, 4, 0))
            .collect(),
        acquired_templates: vec![AcquiredTemplateStep {
            template_id: "Lich".into(),
            acquired_at_level: 4,
        }],
        stats,
        ..Default::default()
    };

    // 3.5e lens: Undead CON = Nonability -> 0 bonus HP/HD, Fortitude ability mod = 0.
    let dnd35_engine = official_core_engine();
    let dnd35_snap = dnd35_engine.evaluate(&draft);
    assert!(
        dnd35_snap.is_available(),
        "diagnostics: {:?}",
        dnd35_snap.diagnostics
    );
    let Some(ref dnd35_body) = dnd35_snap.creature_body else {
        panic!("expected 3.5e creature_body");
    };
    assert_eq!(dnd35_body.creature_type, "Undead");
    assert_eq!(
        dnd35_body.augmented_subtypes,
        vec!["Augmented Humanoid".to_string()]
    );
    assert!(dnd35_body.nonabilities.contains("CON"));
    assert_eq!(dnd35_body.effective_hp_ability(), None);
    assert_eq!(dnd35_body.cost_model, TemplateCostModel::LevelAdjustment);
    assert_eq!(dnd35_body.level_adjustment, Some(4));
    assert_eq!(dnd35_snap.creature_type.as_deref(), Some("undead"));

    // PF1e lens: same pack projected under RuleLens::pf1_core() projects CHA (+5) to HP
    // (+20 over 4 HD) and Fortitude (+5 over base save)!
    let mut pf1_pack = official_pack().clone();
    let pf1_lens = pcgen_core::rule_lens::RuleLens::pf1_core();
    pf1_pack.default_lens_id = Some(pf1_lens.id.clone());
    pf1_pack.rule_lenses.insert(pf1_lens.id.clone(), pf1_lens);
    let pf1_engine = Engine::new(pf1_pack);
    let pf1_snap = pf1_engine.evaluate(&draft);
    assert!(
        pf1_snap.is_available(),
        "diagnostics: {:?}",
        pf1_snap.diagnostics
    );
    let Some(ref pf1_body) = pf1_snap.creature_body else {
        panic!("expected PF1e creature_body");
    };
    assert_eq!(pf1_body.effective_hp_ability(), Some("CHA"));
    assert_eq!(pf1_body.effective_fort_ability(), Some("CHA"));
    assert_eq!(pf1_body.cost_model, TemplateCostModel::CrAdjustment);
    assert_eq!(pf1_body.cr_adjustment, Some(2));

    let cha_score = pf1_snap.stats.get("CHA").copied().unwrap_or(10);
    let cha_mod = (cha_score - 10).div_euclid(2);
    assert!(cha_mod >= 5, "expected CHA mod >= 5, got {cha_mod}");
    assert_eq!(
        pf1_snap.hit_points - dnd35_snap.hit_points,
        4 * cha_mod,
        "PF1e Undead must gain CHA mod per HD over 3.5e Undead"
    );
    let dnd35_fort = dnd35_snap.saves.get("Fortitude").copied().unwrap_or(0);
    let pf1_fort = pf1_snap.saves.get("Fortitude").copied().unwrap_or(0);
    assert_eq!(
        pf1_fort - dnd35_fort,
        cha_mod,
        "PF1e Undead must add CHA mod to Fortitude over 3.5e Undead"
    );
}

#[test]
fn movement_and_hit_die_transforms_flow_into_snapshot_evaluation() {
    let engine = official_core_engine();

    // Half-Celestial Human gets fly = 2x land (60 ft) and Augmented Humanoid subtype.
    let hc_draft = CharacterDraft {
        race_id: "Human".into(),
        templates: vec!["Half-Celestial".into()],
        advancement: vec![AdvancementFrame::single(1, "Fighter", 1, 10, 0)],
        stats: base_stats(12),
        ..Default::default()
    };
    let hc_snap = engine.evaluate(&hc_draft);
    assert!(
        hc_snap.is_available(),
        "Half-Celestial diagnostics: {:?}",
        hc_snap.diagnostics
    );
    assert_eq!(hc_snap.movement.get("fly"), Some(&60));
    assert_eq!(hc_snap.creature_type.as_deref(), Some("outsider"));
    let Some(ref hc_body) = hc_snap.creature_body else {
        panic!("expected Half-Celestial creature_body");
    };
    assert!(hc_body
        .augmented_subtypes
        .iter()
        .any(|s| s == "Augmented Humanoid"));

    // Half-Dragon (Red) on Lizardfolk (2d8 RHD) steps RHD from d8 -> d10 while keeping class HD intact.
    let lizard_base = CharacterDraft {
        race_id: "Lizardfolk".into(),
        advancement: vec![AdvancementFrame::single(1, "Fighter", 1, 10, 0)],
        stats: base_stats(10),
        ..Default::default()
    };
    let lizard_hd = CharacterDraft {
        race_id: "Lizardfolk".into(),
        templates: vec!["Half-Dragon (Red)".into()],
        advancement: vec![AdvancementFrame::single(1, "Fighter", 1, 10, 0)],
        stats: base_stats(10),
        ..Default::default()
    };
    let base_snap = engine.evaluate(&lizard_base);
    let hd_snap = engine.evaluate(&lizard_hd);
    assert!(base_snap.is_available() && hd_snap.is_available());
    let Some(ref hd_body) = hd_snap.creature_body else {
        panic!("expected Half-Dragon Lizardfolk creature_body");
    };
    assert_eq!(hd_body.racial_hd, 2);
    assert_eq!(hd_body.effective_racial_hit_die(), Some(10));
    assert_eq!(hd_body.creature_type, "Dragon");
    assert!(hd_snap.hit_points > base_snap.hit_points);
}

#[test]
fn audit_build_validates_chronological_acquired_templates_and_art_slot_conflicts() {
    let mut pack = official_pack().clone();
    if let Some(elf) = pack.races.get_mut("Elf") {
        elf.racial_traits = vec![
            RacialTraitSlot {
                slot: SlotPath::new("traits.keen_senses"),
                name: "Keen Senses".into(),
                summary: "+2 Perception".into(),
                ui_series_group: None,
            },
            RacialTraitSlot {
                slot: SlotPath::new("traits.weapon_familiarity"),
                name: "Weapon Familiarity".into(),
                summary: "Elven weapons".into(),
                ui_series_group: None,
            },
        ];
        elf.alternate_racial_traits = vec![
            AlternateRacialTrait {
                id: "arcane_focus".into(),
                name: "Arcane Focus".into(),
                replaces: vec![SlotPath::new("traits.weapon_familiarity")],
                target_slot: None,
                summary: "+2 defensive casting".into(),
            },
            AlternateRacialTrait {
                id: "fleet_footed".into(),
                name: "Fleet-Footed".into(),
                replaces: vec![
                    SlotPath::new("traits.keen_senses"),
                    SlotPath::new("traits.weapon_familiarity"),
                ],
                target_slot: Some(SlotPath::new("traits.fleet_footed")),
                summary: "Run + +2 initiative".into(),
            },
        ];
    }
    let engine = Engine::new(pack);

    // 1. Legal chronological acquired Lich at level 11 passes audit.
    let valid_lich = CharacterDraft {
        race_id: "Human".into(),
        alignment: "NE".into(),
        advancement: (1..=11)
            .map(|lvl| AdvancementFrame::single(lvl, "Wizard", lvl, 4, 0))
            .collect(),
        acquired_templates: vec![AcquiredTemplateStep {
            template_id: "Lich".into(),
            acquired_at_level: 11,
        }],
        stats: base_stats(14),
        build_history: Some(BuildHistory {
            initial_stats: base_stats(14),
            initial_alignment: "NE".into(),
            recorded_through: 11,
            events: Vec::new(),
        }),
        ..Default::default()
    };
    let valid_audit = engine.audit_build(&valid_lich);
    assert!(
        !valid_audit
            .decisions
            .iter()
            .any(|d| d.status == DecisionStatus::Failed),
        "unexpected audit failure: {:?}",
        valid_audit.decisions
    );

    // 2. Illegal Inherited template after Acquired template fails audit cleanly.
    let bad_order = CharacterDraft {
        race_id: "Human".into(),
        alignment: "NE".into(),
        templates: vec!["Lich".into(), "Half-Dragon (Red)".into()],
        advancement: vec![AdvancementFrame::single(1, "Wizard", 1, 4, 0)],
        stats: base_stats(14),
        ..Default::default()
    };
    let bad_order_audit = engine.audit_build(&bad_order);
    assert!(bad_order_audit
        .decisions
        .iter()
        .any(|d| d.status == DecisionStatus::Failed));

    // 3. Illegal Lich @ L11 followed by living-only Vampire @ L12 fails audit cleanly.
    let double_undead = CharacterDraft {
        race_id: "Human".into(),
        alignment: "NE".into(),
        advancement: (1..=12)
            .map(|lvl| AdvancementFrame::single(lvl, "Wizard", lvl, 4, 0))
            .collect(),
        acquired_templates: vec![
            AcquiredTemplateStep {
                template_id: "Lich".into(),
                acquired_at_level: 11,
            },
            AcquiredTemplateStep {
                template_id: "Vampire".into(),
                acquired_at_level: 12,
            },
        ],
        stats: base_stats(14),
        ..Default::default()
    };
    let double_undead_audit = engine.audit_build(&double_undead);
    assert!(double_undead_audit
        .decisions
        .iter()
        .any(|d| d.status == DecisionStatus::Failed));

    // 4. Colliding Alternate Racial Traits fail cleanly in both evaluate() and audit_build().
    let art_collision = CharacterDraft {
        race_id: "Elf".into(),
        racial_trait_patches: vec!["arcane_focus".into(), "fleet_footed".into()],
        advancement: vec![AdvancementFrame::single(1, "Wizard", 1, 4, 0)],
        stats: base_stats(14),
        ..Default::default()
    };
    let art_snap = engine.evaluate(&art_collision);
    assert!(art_snap
        .diagnostics
        .iter()
        .any(|d| d.contains("traits.weapon_familiarity")));
    let art_audit = engine.audit_build(&art_collision);
    assert!(art_audit
        .decisions
        .iter()
        .any(|d| d.status == DecisionStatus::Failed));
}

#[test]
fn dread_necromancer_runtime_lich_flag_routes_through_creature_body_overlay() {
    let engine = official_core_engine();
    let mut stats = base_stats(10);
    stats.insert("CON".into(), 16);
    stats.insert("CHA".into(), 18);

    let mut draft = CharacterDraft {
        race_id: "Human".into(),
        alignment: "NE".into(),
        advancement: vec![AdvancementFrame::single(1, "Wizard", 1, 4, 0)],
        stats,
        ..Default::default()
    };
    draft.class_play.divine.necromancy.lich = true;

    let snap = engine.evaluate(&draft);
    assert!(snap.is_available(), "diagnostics: {:?}", snap.diagnostics);
    assert_eq!(snap.creature_type.as_deref(), Some("undead"));
    assert!(
        snap.vision.iter().any(|v| v.contains("Darkvision (60")),
        "expected Darkvision 60 in vision: {:?}",
        snap.vision
    );
    let Some(ref body) = snap.creature_body else {
        panic!("expected creature_body for runtime Dread Necromancer Lich overlay");
    };
    assert_eq!(body.creature_type, "Undead");
    assert!(body.nonabilities.contains("CON"));
    assert_eq!(body.level_adjustment, Some(0));
    assert_eq!(body.concentration_ability_override.as_deref(), Some("CHA"));
}

#[test]
fn warforged_living_construct_retains_con_hp_and_fortitude_while_standard_construct_does_not() {
    let engine = official_core_engine();
    let mut stats = base_stats(10);
    stats.insert("CON".into(), 14); // Warforged +2 racial CON -> 16 (+3 mod)

    let warforged_draft = CharacterDraft {
        race_id: "Warforged".into(),
        alignment: "N".into(),
        advancement: vec![AdvancementFrame::single(1, "Fighter", 1, 10, 0)],
        stats: stats.clone(),
        ..Default::default()
    };
    let wf_snap = engine.evaluate(&warforged_draft);
    assert!(
        wf_snap.is_available(),
        "Warforged diagnostics: {:?}",
        wf_snap.diagnostics
    );
    let Some(ref wf_body) = wf_snap.creature_body else {
        panic!("expected Warforged creature_body");
    };
    assert_eq!(wf_body.creature_type, "Construct");
    assert!(!wf_body.nonabilities.contains("CON"));
    assert_eq!(wf_body.effective_hp_ability(), Some("CON"));
    assert_eq!(wf_body.effective_fort_ability(), Some("CON"));
    assert_eq!(wf_snap.stats.get("CON"), Some(&16));
    assert_eq!(wf_snap.hit_points, 13); // 10 base + 3 CON
    assert_eq!(wf_snap.saves.get("Fortitude"), Some(&5)); // +2 Fighter base + 3 CON

    let construct_draft = CharacterDraft {
        race_id: "Shield Guardian".into(),
        alignment: "N".into(),
        advancement: vec![AdvancementFrame::single(1, "Fighter", 1, 10, 0)],
        stats,
        ..Default::default()
    };
    let construct_snap = engine.evaluate(&construct_draft);
    let Some(ref construct_body) = construct_snap.creature_body else {
        panic!("expected Shield Guardian creature_body");
    };
    assert_eq!(construct_body.creature_type, "Construct");
    assert!(construct_body.nonabilities.contains("CON"));
    assert_eq!(construct_body.effective_hp_ability(), None);
    assert_eq!(construct_body.effective_fort_ability(), None);
}

#[test]
fn acquired_template_cannot_self_bootstrap_its_own_prerequisite() {
    let engine = official_core_engine();

    // Ghost grants +4 CHA and requires CHA >= 6. A base CHA 4 character must fail audit.
    let mut low_cha = base_stats(10);
    low_cha.insert("CHA".into(), 4);
    let low_cha_ghost = CharacterDraft {
        race_id: "Human".into(),
        alignment: "N".into(),
        advancement: vec![AdvancementFrame::single(1, "Fighter", 1, 10, 0)],
        acquired_templates: vec![AcquiredTemplateStep {
            template_id: "Ghost".into(),
            acquired_at_level: 1,
        }],
        stats: low_cha.clone(),
        build_history: Some(BuildHistory {
            initial_stats: low_cha,
            initial_alignment: "N".into(),
            recorded_through: 1,
            events: Vec::new(),
        }),
        ..Default::default()
    };
    let low_audit = engine.audit_build(&low_cha_ghost);
    assert!(
        low_audit
            .decisions
            .iter()
            .any(|d| d.status == DecisionStatus::Failed),
        "CHA 4 Human must fail Ghost's CHA >= 6 prerequisite without self-bootstrapping: {:?}",
        low_audit.decisions
    );

    // Base CHA 6 meets Ghost's prerequisite cleanly.
    let mut ok_cha = base_stats(10);
    ok_cha.insert("CHA".into(), 6);
    let ok_cha_ghost = CharacterDraft {
        race_id: "Human".into(),
        alignment: "N".into(),
        advancement: vec![AdvancementFrame::single(1, "Fighter", 1, 10, 0)],
        acquired_templates: vec![AcquiredTemplateStep {
            template_id: "Ghost".into(),
            acquired_at_level: 1,
        }],
        stats: ok_cha.clone(),
        build_history: Some(BuildHistory {
            initial_stats: ok_cha,
            initial_alignment: "N".into(),
            recorded_through: 1,
            events: Vec::new(),
        }),
        ..Default::default()
    };
    let ok_audit = engine.audit_build(&ok_cha_ghost);
    assert!(
        !ok_audit
            .decisions
            .iter()
            .any(|d| d.status == DecisionStatus::Failed),
        "CHA 6 Human should satisfy Ghost prerequisite: {:?}",
        ok_audit.decisions
    );
}

#[test]
fn unsorted_acquired_templates_apply_hit_die_overrides_in_chronological_order() {
    let mut pack = official_pack().clone();

    let mut early_d8 = pcgen_core::TemplateDefinition::new("EarlyD8", "EarlyD8");
    early_d8.kind = pcgen_core::TemplateKind::Acquired;
    early_d8.hit_die_transform = pcgen_core::HitDieTransform::OverrideAll(8);
    pack.templates.insert("EarlyD8".into(), early_d8);

    let mut late_d12 = pcgen_core::TemplateDefinition::new("LateD12", "LateD12");
    late_d12.kind = pcgen_core::TemplateKind::Acquired;
    late_d12.hit_die_transform = pcgen_core::HitDieTransform::OverrideAll(12);
    pack.templates.insert("LateD12".into(), late_d12);

    let engine = Engine::new(pack);
    let frames: Vec<AdvancementFrame> = (1..=5)
        .map(|lvl| {
            let mut frame = AdvancementFrame::single(lvl, "Wizard", lvl, 0, 0);
            if let Some(lane) = frame.lanes.first_mut() {
                lane.hit_points_gained = None;
            }
            frame
        })
        .collect();

    let sorted_draft = CharacterDraft {
        race_id: "Human".into(),
        advancement: frames.clone(),
        acquired_templates: vec![
            AcquiredTemplateStep {
                template_id: "EarlyD8".into(),
                acquired_at_level: 2,
            },
            AcquiredTemplateStep {
                template_id: "LateD12".into(),
                acquired_at_level: 5,
            },
        ],
        stats: base_stats(10),
        ..Default::default()
    };
    let unsorted_draft = CharacterDraft {
        race_id: "Human".into(),
        advancement: frames,
        acquired_templates: vec![
            AcquiredTemplateStep {
                template_id: "LateD12".into(),
                acquired_at_level: 5,
            },
            AcquiredTemplateStep {
                template_id: "EarlyD8".into(),
                acquired_at_level: 2,
            },
        ],
        stats: base_stats(10),
        ..Default::default()
    };

    let sorted_snap = engine.evaluate(&sorted_draft);
    let unsorted_snap = engine.evaluate(&unsorted_draft);
    assert!(sorted_snap.is_available() && unsorted_snap.is_available());
    assert_eq!(sorted_snap.hit_points, unsorted_snap.hit_points);
    assert_eq!(sorted_snap.creature_body, unsorted_snap.creature_body);
    let Some(ref body) = unsorted_snap.creature_body else {
        panic!("expected creature_body");
    };
    assert_eq!(body.all_hit_die_override, Some(12));
    // 5 unrolled levels with chronological d12 override (5 * (12/2 + 1) = 35),
    // proving LateD12 @ L5 wins over EarlyD8 @ L2 (which would yield 25) even when unsorted.
    assert_eq!(unsorted_snap.hit_points, 35);
}
