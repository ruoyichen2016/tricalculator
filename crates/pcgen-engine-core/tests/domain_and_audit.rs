//! Integration tests for dependency-granular [`CharacterSnapshot`] validity,
//! deepened chronological build auditing (original-level retraining legality,
//! domain/equipment/equipmod requirements, pack-driven spontaneous spell quotas),
//! and structured [`EngineError`] returns in `pcgen-engine-core`.

use pcgen_core::build::{Acquisition, BuildEvent, BuildHistory, DecisionStatus};
use pcgen_core::class_play::{BoundVestige, PactQuality};
use pcgen_core::{AdvancementFrame, DraftSpell};
use pcgen_engine_core::{
    CharacterDraft, CharacterSnapshot, DomainValidity, DraftCompanion, EngineError, SnapshotDomain,
    SnapshotValidity,
};
use pcgen_test_support::{base_stats, core_engine_from_records, official_core_engine, record};
use std::collections::BTreeMap;

fn spell_event(level: u32, class_id: &str, spell_level: u32, name: &str) -> BuildEvent {
    BuildEvent {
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
    }
}

fn single_class_history_draft(
    race_id: &str,
    alignment: &str,
    class_id: &str,
    levels: u32,
    stats: BTreeMap<String, i32>,
    recorded_through: u32,
    events: Vec<BuildEvent>,
) -> CharacterDraft {
    CharacterDraft {
        id: format!("test-{class_id}-{levels}").to_ascii_lowercase(),
        name: format!("Test {class_id}"),
        race_id: race_id.into(),
        alignment: alignment.into(),
        advancement: (1..=levels)
            .map(|lvl| AdvancementFrame::single(lvl, class_id, lvl, 8, 0))
            .collect(),
        stats: stats.clone(),
        build_history: Some(BuildHistory {
            initial_stats: stats,
            initial_alignment: alignment.into(),
            recorded_through,
            events,
        }),
        ..Default::default()
    }
}

#[test]
fn isolated_companion_diagnostic_preserves_other_domains_and_json_fields() {
    let engine = official_core_engine();
    let mut draft = CharacterDraft {
        id: "fighter-bad-familiar".into(),
        name: "Fighter With Invalid Familiar".into(),
        race_id: "Human".into(),
        alignment: "NG".into(),
        advancement: (1..=4)
            .map(|lvl| AdvancementFrame::single(lvl, "Fighter", lvl, 10, 0))
            .collect(),
        stats: base_stats(14),
        skills: BTreeMap::from([("Climb".into(), 4.0)]),
        ..Default::default()
    };
    // Duplicate familiar triggers an isolated Companions diagnostic.
    draft.companions.push(DraftCompanion {
        companion_type: "Familiar".into(),
        master_level: 4,
        race_id: Some("Toad".into()),
    });
    draft.companions.push(DraftCompanion {
        companion_type: "Familiar".into(),
        master_level: 4,
        race_id: Some("Owl".into()),
    });

    let snap = engine.evaluate(&draft);
    assert!(!snap.is_available());
    assert!(matches!(
        snap.validity(),
        SnapshotValidity::Unavailable { .. }
    ));
    assert!(!snap.is_domain_available(SnapshotDomain::Companions));
    assert!(matches!(
        snap.domain_validity(SnapshotDomain::Companions),
        DomainValidity::Unavailable { ref reasons } if !reasons.is_empty()
    ));

    for domain in [
        SnapshotDomain::CoreStats,
        SnapshotDomain::Combat,
        SnapshotDomain::Skills,
        SnapshotDomain::Spellcasting,
        SnapshotDomain::Psionics,
        SnapshotDomain::NonVancian,
        SnapshotDomain::General,
    ] {
        assert!(
            snap.is_domain_available(domain),
            "domain {domain:?} must remain available despite isolated companion diagnostic: {:?}",
            snap.domain_validity(domain)
        );
        assert_eq!(snap.domain_validity(domain), DomainValidity::Available);
    }
    assert!(snap.any_domain_available());
    assert_eq!(
        snap.available_in(SnapshotDomain::Combat, snap.base_attack_bonus),
        Some(4)
    );
    assert_eq!(
        snap.available_in(SnapshotDomain::Companions, &snap.companions),
        None
    );

    let json = serde_json::to_value(&snap).expect("serialize snapshot");
    assert_eq!(json["validity"]["status"], "unavailable");
    assert_eq!(
        json["domain_validity"]["companions"]["status"],
        "unavailable"
    );
    assert_eq!(json["domain_validity"]["core_stats"]["status"], "available");
    assert_eq!(json["domain_validity"]["combat"]["status"], "available");
    assert_eq!(json["domain_validity"]["skills"]["status"], "available");
    assert!(json["companions"].is_null());
    assert_eq!(json["base_attack_bonus"], 4);
    assert!(json["hit_points"].is_number());
    assert!(json["stats"].is_object());
    assert!(json["saves"].is_object());
    assert!(json["skills"].is_object());
}

#[test]
fn isolated_exotic_variable_invalidates_general_only_and_consumer_formula_invalidates_its_domain() {
    let isolated_engine = core_engine_from_records(&[record(
        "RACE",
        "Human",
        &[
            ("DEFINE", "ExoticCounter|0"),
            ("BONUS", "VAR|ExoticCounter|MissingExoticSource+1"),
            ("BONUS", "HP|5"),
        ],
    )]);
    let snap = isolated_engine.evaluate(&CharacterDraft {
        race_id: "Human".into(),
        stats: base_stats(12),
        ..Default::default()
    });
    assert!(!snap.is_available());
    assert!(!snap.is_domain_available(SnapshotDomain::General));
    assert!(snap.is_domain_available(SnapshotDomain::CoreStats));
    assert!(snap.is_domain_available(SnapshotDomain::Combat));
    assert!(snap.is_domain_available(SnapshotDomain::Skills));
    assert!(snap.is_domain_available(SnapshotDomain::Spellcasting));
    assert!(snap.is_domain_available(SnapshotDomain::Psionics));
    assert!(snap.is_domain_available(SnapshotDomain::Companions));
    assert!(snap.is_domain_available(SnapshotDomain::NonVancian));

    let json = serde_json::to_value(&snap).expect("serialize exotic-var snapshot");
    assert_eq!(json["domain_validity"]["general"]["status"], "unavailable");
    assert_eq!(json["domain_validity"]["combat"]["status"], "available");
    assert!(json["variables"].is_null());
    assert_eq!(json["hit_points"], 6);
    assert_eq!(json["stats"]["STR"], 12);

    // When Combat consumes the broken variable, both General and Combat fail,
    // while CoreStats and Skills remain available.
    let combat_consumer_engine = core_engine_from_records(&[record(
        "RACE",
        "Human",
        &[
            ("DEFINE", "ExoticCounter|0"),
            ("BONUS", "VAR|ExoticCounter|MissingExoticSource+1"),
            ("BONUS", "COMBAT|AC|ExoticCounter"),
        ],
    )]);
    let snap2 = combat_consumer_engine.evaluate(&CharacterDraft {
        race_id: "Human".into(),
        stats: base_stats(12),
        ..Default::default()
    });
    assert!(!snap2.is_domain_available(SnapshotDomain::General));
    assert!(!snap2.is_domain_available(SnapshotDomain::Combat));
    assert!(snap2.is_domain_available(SnapshotDomain::CoreStats));
    assert!(snap2.is_domain_available(SnapshotDomain::Skills));
    let json2 = serde_json::to_value(&snap2).expect("serialize combat-consumer snapshot");
    assert!(json2["armor_class"].is_null());
    assert!(json2["variables"].is_null());
    assert_eq!(json2["stats"]["STR"], 12);
}

#[test]
fn core_stats_and_unattributed_diagnostics_cascade_to_all_domains() {
    let broken_stat_engine = core_engine_from_records(&[
        record("RACE", "Human", &[]),
        record(
            "TEMPLATE",
            "BrokenStatTemplate",
            &[("BONUS", "STAT|STR|UnresolvedCoreVar+1")],
        ),
    ]);
    let snap = broken_stat_engine.evaluate(&CharacterDraft {
        race_id: "Human".into(),
        templates: vec!["BrokenStatTemplate".into()],
        stats: base_stats(14),
        ..Default::default()
    });
    assert!(!snap.is_available());
    assert!(!snap.any_domain_available());
    for &domain in SnapshotDomain::ALL {
        assert!(
            !snap.is_domain_available(domain),
            "CoreStats failure must cascade to {domain:?}"
        );
    }
    let json = serde_json::to_value(&snap).expect("serialize core-failed snapshot");
    for field in [
        "stats",
        "hit_points",
        "base_attack_bonus",
        "skills",
        "spell_slots",
        "power_points",
        "companions",
        "variables",
    ] {
        assert!(json[field].is_null(), "field `{field}` must be null");
    }

    // Legacy direct construction with flat `diagnostics` and empty `domain_diagnostics`
    // must still invalidate every domain and suppress all computed + non-Vancian fields.
    let legacy = CharacterSnapshot {
        name: "Legacy Invalid".into(),
        hit_points: 777,
        base_attack_bonus: 12,
        diagnostics: vec!["legacy unattributed diagnostic".into()],
        ..Default::default()
    };
    assert!(!legacy.is_available());
    assert!(!legacy.any_domain_available());
    for &domain in SnapshotDomain::ALL {
        assert_eq!(
            legacy.domain_validity(domain),
            DomainValidity::Unavailable {
                reasons: vec!["legacy unattributed diagnostic".into()],
            }
        );
    }
    let legacy_json = serde_json::to_value(&legacy).expect("serialize legacy invalid snapshot");
    assert!(legacy_json["hit_points"].is_null());
    assert!(legacy_json["base_attack_bonus"].is_null());
    assert!(legacy_json["companions"].is_null());
}

#[test]
fn skills_failure_isolates_binder_non_vancian_but_cascades_to_truenamer() {
    let engine = official_core_engine();

    // Binder does not depend on skills: unknown skill invalidates Skills only.
    let mut binder = CharacterDraft {
        id: "binder-bad-skill".into(),
        name: "Binder Bad Skill".into(),
        race_id: "Human".into(),
        alignment: "N".into(),
        advancement: (1..=3)
            .map(|lvl| AdvancementFrame::single(lvl, "Binder", lvl, 8, 0))
            .collect(),
        stats: base_stats(14),
        skills: BTreeMap::from([("Nonexistent Skill".into(), 2.0)]),
        ..Default::default()
    };
    binder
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
    let binder_snap = engine.evaluate(&binder);
    assert!(!binder_snap.is_domain_available(SnapshotDomain::Skills));
    assert!(binder_snap.is_domain_available(SnapshotDomain::Combat));
    assert!(binder_snap.is_domain_available(SnapshotDomain::NonVancian));
    let binder_json = serde_json::to_value(&binder_snap).expect("serialize binder snapshot");
    assert!(binder_json["skills"].is_null());
    assert_eq!(binder_json["pact_binding"]["effective_binder_level"], 3);

    // Truenamer reads skills.get("Truespeak"): unknown skill cascades to NonVancian.
    let truenamer = CharacterDraft {
        id: "truenamer-bad-skill".into(),
        name: "Truenamer Bad Skill".into(),
        race_id: "Human".into(),
        alignment: "N".into(),
        advancement: (1..=3)
            .map(|lvl| AdvancementFrame::single(lvl, "Truenamer", lvl, 6, 0))
            .collect(),
        stats: base_stats(14),
        skills: BTreeMap::from([("Nonexistent Skill".into(), 2.0)]),
        ..Default::default()
    };
    let tn_snap = engine.evaluate(&truenamer);
    assert!(!tn_snap.is_domain_available(SnapshotDomain::Skills));
    assert!(!tn_snap.is_domain_available(SnapshotDomain::NonVancian));
    assert!(tn_snap.is_domain_available(SnapshotDomain::Combat));
    let tn_json = serde_json::to_value(&tn_snap).expect("serialize truenamer snapshot");
    assert!(tn_json["skills"].is_null());
    assert!(tn_json["truenaming"].is_null());
    assert!(tn_json["hit_points"].is_number());
}

#[test]
fn retrain_audit_enforces_original_acquisition_time_legality_and_chains() {
    let engine = official_core_engine();

    // 1. Retraining a L1 feat into Great Cleave (requires BAB +4) at Fighter 4:
    //    BAB is +4 at L4 so current-level prerequisites pass, but at original level 1
    //    BAB was +1 -> must Fail original-acquisition-time legality.
    let bab_cheat = single_class_history_draft(
        "Human",
        "LG",
        "Fighter",
        4,
        base_stats(16),
        4,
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
                level: 1,
                action: Acquisition::Feat {
                    name: "Toughness".into(),
                },
            },
            BuildEvent {
                level: 4,
                action: Acquisition::RetrainFeat {
                    old: "Toughness".into(),
                    new: "Great Cleave".into(),
                },
            },
        ],
    );
    let bab_audit = engine.audit_build(&bab_cheat);
    assert!(
        bab_audit.decisions.iter().any(|d| d.level == 4
            && d.subject == "Great Cleave"
            && d.status == DecisionStatus::Failed
            && d.explanation
                .contains("original-acquisition-time legality at level 1")),
        "Retraining L1 Toughness into BAB+4 Great Cleave at L4 must fail original-level check: {:?}",
        bab_audit.decisions
    );

    // 2. Retraining a L1 feat into Combat Expertise (requires INT 13) after L4 +1 INT bump:
    //    INT is 13 at L4, but was 12 at L1 -> must Fail original-acquisition-time legality.
    let mut int12 = base_stats(14);
    int12.insert("INT".into(), 12);
    let stat_cheat = single_class_history_draft(
        "Human",
        "LG",
        "Fighter",
        4,
        int12,
        4,
        vec![
            BuildEvent {
                level: 1,
                action: Acquisition::Feat {
                    name: "Toughness".into(),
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
                action: Acquisition::RetrainFeat {
                    old: "Toughness".into(),
                    new: "Combat Expertise".into(),
                },
            },
        ],
    );
    let stat_audit = engine.audit_build(&stat_cheat);
    assert!(
        stat_audit.decisions.iter().any(|d| d.level == 4
            && d.subject == "Combat Expertise"
            && d.status == DecisionStatus::Failed
            && d.explanation
                .contains("original-acquisition-time legality at level 1")),
        "Retraining L1 Toughness into INT-13 Combat Expertise after L4 INT increase must fail: {:?}",
        stat_audit.decisions
    );

    // 3. Chained retraining (L1 Toughness -> L2 Iron Will -> L4 Great Cleave) must trace
    //    back to original level 1, not intermediate level 2.
    let chained = single_class_history_draft(
        "Human",
        "LG",
        "Fighter",
        4,
        base_stats(16),
        4,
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
                level: 1,
                action: Acquisition::Feat {
                    name: "Toughness".into(),
                },
            },
            BuildEvent {
                level: 2,
                action: Acquisition::RetrainFeat {
                    old: "Toughness".into(),
                    new: "Iron Will".into(),
                },
            },
            BuildEvent {
                level: 4,
                action: Acquisition::RetrainFeat {
                    old: "Iron Will".into(),
                    new: "Great Cleave".into(),
                },
            },
        ],
    );
    let chained_audit = engine.audit_build(&chained);
    assert!(
        chained_audit.decisions.iter().any(|d| d.level == 4
            && d.subject == "Great Cleave"
            && d.status == DecisionStatus::Failed
            && d.explanation
                .contains("original-acquisition-time legality at level 1")),
        "Chained retraining must check original level 1: {:?}",
        chained_audit.decisions
    );

    // 4. Incomplete history (`recorded_through = 0`) emits MissingEvidence when
    //    original-level skill/feat prerequisite cannot be certified.
    let synth = core_engine_from_records(&[
        record("RACE", "Human", &[]),
        record("CLASS", "Fighter", &[("HD", "10"), ("MAXLEVEL", "20")]),
        record("SKILL", "Tumble", &[("KEYSTAT", "DEX")]),
        record("FEAT", "Toughness", &[]),
        record("FEAT", "Nimble Strike", &[("PRESKILL", "1,Tumble=1")]),
        record("FEAT", "Exotic Style", &[("PREUNKNOWN", "SpecialDMGate")]),
    ]);
    let incomplete = single_class_history_draft(
        "Human",
        "LG",
        "Fighter",
        3,
        base_stats(14),
        0,
        vec![
            BuildEvent {
                level: 1,
                action: Acquisition::Feat {
                    name: "Toughness".into(),
                },
            },
            BuildEvent {
                level: 3,
                action: Acquisition::Skill {
                    name: "Tumble".into(),
                    ranks: 2.0,
                },
            },
            BuildEvent {
                level: 3,
                action: Acquisition::RetrainFeat {
                    old: "Toughness".into(),
                    new: "Nimble Strike".into(),
                },
            },
        ],
    );
    let incomplete_audit = synth.audit_build(&incomplete);
    assert!(
        incomplete_audit.decisions.iter().any(|d| d.level == 3
            && d.subject == "Nimble Strike"
            && d.status == DecisionStatus::MissingEvidence
            && d.explanation.contains("original level 1")),
        "Incomplete history at original level must emit MissingEvidence: {:?}",
        incomplete_audit.decisions
    );

    // 5. Legal original-acquisition-time retraining (L1 Toughness -> L3 Iron Will)
    //    emits Satisfied for original-level check and NeedsRuling for PHB II table approval.
    let legal = single_class_history_draft(
        "Human",
        "LG",
        "Fighter",
        3,
        base_stats(14),
        3,
        vec![
            BuildEvent {
                level: 1,
                action: Acquisition::Feat {
                    name: "Toughness".into(),
                },
            },
            BuildEvent {
                level: 3,
                action: Acquisition::RetrainFeat {
                    old: "Toughness".into(),
                    new: "Iron Will".into(),
                },
            },
        ],
    );
    let legal_audit = engine.audit_build(&legal);
    assert!(
        legal_audit.errors().is_empty(),
        "Legal retraining must have zero Failed decisions: {:?}",
        legal_audit.errors()
    );
    assert!(legal_audit.decisions.iter().any(|d| d.level == 3
        && d.subject == "Iron Will"
        && d.status == DecisionStatus::Satisfied
        && d.explanation
            .contains("Original-acquisition-time legality verified at level 1")));
    assert!(legal_audit.decisions.iter().any(|d| d.level == 3
        && d.subject == "Iron Will"
        && d.status == DecisionStatus::NeedsRuling));
}

#[test]
fn identity_audit_checks_domain_equipment_and_equipmod_requirements() {
    // 1. Synthetic Domain, Equipment, and EquipMod entities with PREALIGN / PRESTAT gates.
    let synth = core_engine_from_records(&[
        record("RACE", "Human", &[]),
        record("CLASS", "Cleric", &[("HD", "8"), ("MAXLEVEL", "20")]),
        record("DOMAIN", "Sanctified", &[("PREALIGN", "LG")]),
        record(
            "EQUIPMENT",
            "Sunblade Prototype",
            &[("PREALIGN", "LG"), ("PRESTAT", "1,STR=15")],
        ),
        record("EQUIPMOD", "Holy Ward", &[("PREALIGN", "LG")]),
    ]);

    let mut legal =
        single_class_history_draft("Human", "LG", "Cleric", 1, base_stats(16), 1, vec![]);
    legal.domains.push("Sanctified".into());
    legal.equipment.push("Sunblade Prototype".into());
    legal
        .equipment_modifiers
        .insert("sunblade prototype".into(), vec!["Holy Ward".into()]);
    let legal_audit = synth.audit_build(&legal);
    assert!(
        legal_audit.errors().is_empty(),
        "Qualified LG character must satisfy Domain/Equipment/EquipMod requirements: {:?}",
        legal_audit.errors()
    );
    for subject in ["Sanctified", "Sunblade Prototype", "Holy Ward"] {
        assert!(
            legal_audit
                .decisions
                .iter()
                .any(|d| d.subject == subject && d.status == DecisionStatus::Satisfied),
            "expected Satisfied decision for `{subject}`: {:?}",
            legal_audit.decisions
        );
    }

    let mut illegal =
        single_class_history_draft("Human", "CE", "Cleric", 1, base_stats(10), 1, vec![]);
    illegal.domains.push("Sanctified".into());
    illegal.equipment.push("Sunblade Prototype".into());
    illegal
        .equipment_modifiers
        .insert("sunblade prototype".into(), vec!["Holy Ward".into()]);
    let illegal_audit = synth.audit_build(&illegal);
    for subject in ["Sanctified", "Sunblade Prototype", "Holy Ward"] {
        assert!(
            illegal_audit
                .decisions
                .iter()
                .any(|d| d.subject == subject && d.status == DecisionStatus::Failed),
            "expected Failed decision for `{subject}` on CE STR 10 character: {:?}",
            illegal_audit.decisions
        );
    }

    // 2. Official pack TOML-lowered EQUIPMOD requirements (`Armor ~ Anchoring` requires
    //    `TYPE=Enhancement.Armor` or `TYPE=Enhancement.Shield`; `Shield ~ Soulbound (Greater)`
    //    requires `TYPE=Enhancement.Shield` and `Shield ~ Soulbound`).
    let official = official_core_engine();
    let mut unenhanced_armor =
        single_class_history_draft("Human", "LG", "Fighter", 3, base_stats(14), 3, vec![]);
    unenhanced_armor.equipment.push("Chain Shirt".into());
    unenhanced_armor
        .equipment_modifiers
        .insert("chain shirt".into(), vec!["Armor ~ Anchoring".into()]);
    let unenhanced_audit = official.audit_build(&unenhanced_armor);
    assert!(
        unenhanced_audit
            .decisions
            .iter()
            .any(|d| d.subject == "Anchoring" && d.status == DecisionStatus::Failed),
        "Armor ~ Anchoring on non-enhanced Chain Shirt must fail: {:?}",
        unenhanced_audit.decisions
    );

    unenhanced_armor.equipment_modifiers.insert(
        "chain shirt".into(),
        vec!["PLUS1A".into(), "Armor ~ Anchoring".into()],
    );
    let enhanced_audit = official.audit_build(&unenhanced_armor);
    assert!(
        enhanced_audit
            .decisions
            .iter()
            .any(|d| d.subject == "Anchoring" && d.status == DecisionStatus::Satisfied),
        "Armor ~ Anchoring on +1 enhanced Chain Shirt must pass: {:?}",
        enhanced_audit.decisions
    );

    // Synergy EQUIPMOD (`Shield ~ Soulbound (Greater)`) requires `Shield ~ Soulbound`.
    let mut shield_draft =
        single_class_history_draft("Human", "LG", "Fighter", 3, base_stats(14), 3, vec![]);
    shield_draft.equipment.push("Heavy Steel Shield".into());
    shield_draft.equipment_modifiers.insert(
        "heavy steel shield".into(),
        vec!["PLUS1S".into(), "Shield ~ Soulbound (Greater)".into()],
    );
    let missing_prereq_audit = official.audit_build(&shield_draft);
    assert!(
        missing_prereq_audit
            .decisions
            .iter()
            .any(|d| d.subject == "Soulbound (Greater)" && d.status == DecisionStatus::Failed),
        "Shield ~ Soulbound (Greater) without Shield ~ Soulbound must fail: {:?}",
        missing_prereq_audit.decisions
    );

    shield_draft.equipment_modifiers.insert(
        "heavy steel shield".into(),
        vec![
            "PLUS1S".into(),
            "Shield ~ Soulbound".into(),
            "Shield ~ Soulbound (Greater)".into(),
        ],
    );
    let full_shield_audit = official.audit_build(&shield_draft);
    assert!(
        !full_shield_audit
            .decisions
            .iter()
            .any(|d| d.subject == "Soulbound (Greater)" && d.status == DecisionStatus::Failed),
        "Shield ~ Soulbound (Greater) with +1 and Shield ~ Soulbound must pass: {:?}",
        full_shield_audit.decisions
    );
}

#[test]
fn spontaneous_spell_quota_audit_is_pack_driven_across_classes_and_updates_coverage() {
    let engine = official_core_engine();
    let stats = base_stats(18);

    // 1. Favored Soul 1 (Complete Divine pack table: spells_known[1] = [4, 3]).
    let favored_soul_ok = single_class_history_draft(
        "Human",
        "LG",
        "Favored Soul",
        1,
        stats.clone(),
        1,
        vec![
            spell_event(1, "Favored Soul", 1, "Bless"),
            spell_event(1, "Favored Soul", 1, "Shield of Faith"),
            spell_event(1, "Favored Soul", 1, "Divine Favor"),
        ],
    );
    let fs_ok_audit = engine.audit_build(&favored_soul_ok);
    assert!(
        fs_ok_audit.errors().is_empty(),
        "Favored Soul 1 learning 3 L1 spells must satisfy pack quota: {:?}",
        fs_ok_audit.errors()
    );
    assert!(fs_ok_audit
        .decisions
        .iter()
        .any(|d| d.subject == "Divine Favor"
            && d.status == DecisionStatus::Satisfied
            && d.explanation.contains("3 of 3")));

    let mut favored_soul_over = favored_soul_ok.clone();
    favored_soul_over
        .build_history
        .as_mut()
        .expect("history")
        .events
        .push(spell_event(1, "Favored Soul", 1, "Protection from Evil"));
    let fs_over_audit = engine.audit_build(&favored_soul_over);
    assert!(
        fs_over_audit
            .decisions
            .iter()
            .any(|d| d.subject == "Protection from Evil"
                && d.status == DecisionStatus::Failed
                && d.explanation.contains("exceeds quota (3)")),
        "4th L1 spell on Favored Soul 1 must fail pack quota: {:?}",
        fs_over_audit.decisions
    );

    // 2. Hexblade 4 (Complete Warrior pack table: first_spell_level = 1, spells_known[4] = [0, 2]).
    let hexblade_ok = single_class_history_draft(
        "Human",
        "CN",
        "Hexblade",
        4,
        stats.clone(),
        4,
        vec![
            spell_event(4, "Hexblade", 1, "Expeditious Retreat"),
            spell_event(4, "Hexblade", 1, "Sleep"),
        ],
    );
    let hex_ok_audit = engine.audit_build(&hexblade_ok);
    assert!(
        hex_ok_audit.errors().is_empty(),
        "Hexblade 4 learning 2 L1 spells must satisfy pack quota: {:?}",
        hex_ok_audit.errors()
    );
    let mut hexblade_over = hexblade_ok.clone();
    hexblade_over
        .build_history
        .as_mut()
        .expect("history")
        .events
        .push(spell_event(4, "Hexblade", 1, "Charm Person"));
    assert!(engine
        .audit_build(&hexblade_over)
        .decisions
        .iter()
        .any(|d| {
            d.subject == "Charm Person"
                && d.status == DecisionStatus::Failed
                && d.explanation.contains("exceeds quota (2)")
        }));

    // 3. Row-0 Coverage note accurately reflects all newly closed automated checks.
    let coverage = fs_ok_audit
        .decisions
        .iter()
        .find(|d| d.level == 0 && d.subject == "Coverage")
        .expect("row-0 Coverage decision must exist");
    assert_eq!(coverage.status, DecisionStatus::NotImplemented);
    assert!(coverage
        .explanation
        .contains("race/template/domain/equipment/equipment-modifier requirements"));
    assert!(coverage
        .explanation
        .contains("pack-driven modeled spontaneous known-spell quotas"));
    assert!(coverage
        .explanation
        .contains("original-acquisition-time retraining legality are audited"));
}

#[test]
fn migrated_play_queries_and_magic_helpers_return_structured_engine_errors() {
    assert!(matches!(
        pcgen_engine_core::play_queries::divine_mind::axes("NotAnAlignment"),
        Err(EngineError::InvalidInput(_))
    ));
    assert!(matches!(
        pcgen_engine_core::play_queries::spontaneous_domain::cleric_alignment_axes("???"),
        Err(EngineError::InvalidInput(_))
    ));
    assert!(matches!(
        pcgen_engine_core::play_queries::wizard_specialization::canonical("Universal"),
        Err(EngineError::InvalidInput(_))
    ));
    assert!(matches!(
        pcgen_engine_core::play_queries::mantle_senses::sense("Darkvision (bad)"),
        Err(EngineError::InvalidInput(_))
    ));
}
