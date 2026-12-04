//! Standalone integration tests for `pcgen-engine-core` verifying character
//! evaluation, chronological build auditing, and non-Vancian snapshot summaries
//! without depending on the encounter-action crate `pcgen-engine`.

use pcgen_core::build::{Acquisition, BuildEvent, BuildHistory, DecisionStatus};
use pcgen_core::class_play::{BoundVestige, PactQuality};
use pcgen_core::AdvancementFrame;
use pcgen_engine_core::CharacterDraft;
use pcgen_test_support::{base_stats, core_engine_from_records, official_core_engine, record};

#[test]
fn standalone_core_engine_evaluates_official_pack_and_synthetic_records() {
    let synthetic = core_engine_from_records(&[record("RACE", "Human", &[("BONUS", "HP|5")])]);
    let snap = synthetic.evaluate(&CharacterDraft {
        race_id: "Human".into(),
        stats: base_stats(10),
        ..Default::default()
    });
    assert!(snap.is_available());
    assert_eq!(snap.hit_points, 6);

    let engine = official_core_engine();
    let draft = CharacterDraft {
        id: "core-cleric".into(),
        name: "Core Cleric".into(),
        race_id: "Human".into(),
        alignment: "NG".into(),
        deity: Some("Pelor".into()),
        domains: vec!["Good".into(), "Healing".into()],
        equipment: vec!["Heavy Mace".into()],
        advancement: (1..=4)
            .map(|lvl| AdvancementFrame::single(lvl, "Cleric", lvl, 8, 0))
            .collect(),
        stats: base_stats(14),
        ..Default::default()
    };
    let cleric = engine.evaluate(&draft);
    assert!(
        cleric.is_available(),
        "diagnostics: {:?}",
        cleric.diagnostics
    );
    assert_eq!(cleric.base_attack_bonus, 3);
    assert_eq!(cleric.saves.get("Fortitude"), Some(&6));
    assert_eq!(cleric.saves.get("Will"), Some(&6));
    assert!(cleric.pact_binding.is_none());
    assert!(cleric.martial_adept.is_none());
    assert!(cleric.incarnum.is_none());
}

#[test]
fn standalone_core_engine_audits_build_chronology_and_entry_spells() {
    let engine = official_core_engine();
    let mut stats = base_stats(14);
    stats.insert("STR".into(), 15);
    let draft = CharacterDraft {
        id: "core-audit-fighter".into(),
        name: "Core Audit Fighter".into(),
        race_id: "Human".into(),
        alignment: "NG".into(),
        advancement: vec![AdvancementFrame::single(1, "Fighter", 1, 10, 0)],
        stats: stats.clone(),
        build_history: Some(BuildHistory {
            initial_stats: stats,
            initial_alignment: "NG".into(),
            recorded_through: 1,
            events: vec![BuildEvent {
                level: 1,
                action: Acquisition::Feat {
                    name: "Power Attack".into(),
                },
            }],
        }),
        ..Default::default()
    };

    let audit = engine.audit_build(&draft);
    assert_eq!(audit.recorded_through, 1);
    assert!(
        !audit
            .decisions
            .iter()
            .any(|d| d.status == DecisionStatus::Failed),
        "unexpected failed decisions: {:?}",
        audit.decisions
    );
    assert!(audit.decisions.iter().any(|d| {
        d.subject.eq_ignore_ascii_case("Power Attack") && d.status == DecisionStatus::Satisfied
    }));
}

#[test]
fn standalone_core_engine_evaluates_non_vancian_snapshots() {
    let engine = official_core_engine();

    // Binder with a bound vestige in CoW ClassPlay state.
    let mut binder_draft = CharacterDraft {
        id: "core-binder".into(),
        name: "Core Binder".into(),
        race_id: "Human".into(),
        alignment: "N".into(),
        advancement: (1..=3)
            .map(|lvl| AdvancementFrame::single(lvl, "Binder", lvl, 8, 0))
            .collect(),
        stats: base_stats(14),
        ..Default::default()
    };
    binder_draft
        .class_play
        .non_vancian
        .bound_vestiges
        .push(BoundVestige {
            vestige_id: "Amon".into(),
            binding_check: 20,
            pact_quality: PactQuality::Good,
            sign_shown: true,
            ability_cooldowns: Default::default(),
        });
    let binder_snap = engine.evaluate(&binder_draft);
    assert!(
        binder_snap.is_available(),
        "diagnostics: {:?}",
        binder_snap.diagnostics
    );
    let pact = binder_snap
        .pact_binding
        .as_ref()
        .expect("Binder must produce pact_binding snapshot");
    assert_eq!(pact.effective_binder_level, 3);
    assert_eq!(pact.bound_vestiges.len(), 1);
    assert_eq!(pact.bound_vestiges[0].pact_quality, PactQuality::Good);

    // Warblade martial adept snapshot.
    let warblade_draft = CharacterDraft {
        id: "core-warblade".into(),
        name: "Core Warblade".into(),
        race_id: "Human".into(),
        alignment: "N".into(),
        advancement: (1..=5)
            .map(|lvl| AdvancementFrame::single(lvl, "Warblade", lvl, 12, 0))
            .collect(),
        stats: base_stats(14),
        ..Default::default()
    };
    let warblade_snap = engine.evaluate(&warblade_draft);
    assert!(
        warblade_snap.is_available(),
        "diagnostics: {:?}",
        warblade_snap.diagnostics
    );
    let martial = warblade_snap
        .martial_adept
        .as_ref()
        .expect("Warblade must produce martial_adept snapshot");
    assert_eq!(martial.tracks.len(), 1);
    assert_eq!(martial.tracks[0].initiator_level, 5);
}
