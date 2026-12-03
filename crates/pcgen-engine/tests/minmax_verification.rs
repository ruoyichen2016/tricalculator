use pcgen_engine::minmax_cases::{
    MinMaxAssertion, MinMaxBuildCase, MinMaxCaseExpectations, MinMaxClaimSpec,
};
use pcgen_engine::Engine;
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::OnceLock;

fn engine() -> &'static Engine {
    static ENGINE: OnceLock<Engine> = OnceLock::new();
    ENGINE.get_or_init(|| {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let pack =
            pcgen_import::compile_toml_source(&root.join("data/profiles/wotc_official.toml"))
                .expect("compile wotc_official profile");
        Engine::new(pack)
    })
}

fn assert_single_tampered_claim_fails(
    case_id: &str,
    claim_index: usize,
    tamper: impl FnOnce(&mut MinMaxClaimSpec),
    expected_diagnostic_fragment: &str,
) {
    let e = engine();
    let case = MinMaxBuildCase::load(case_id).expect("load case");
    let mut expectations = MinMaxCaseExpectations::load(case_id).expect("load expectations");
    tamper(&mut expectations.claims[claim_index]);

    let report = e.audit_minmax_case_with(&case, &expectations);
    assert!(
        !report.verified,
        "tampered expectation on `{case_id}` claim #{claim_index} must fail verification"
    );

    let (label, text) = &report.claims[claim_index];
    assert!(
        text.starts_with("FAILED: "),
        "tampered `{case_id}` claim `{label}` must start with FAILED, got: {text}"
    );
    assert!(
        !text.contains("Verified"),
        "tampered `{case_id}` claim `{label}` must never contain Verified, got: {text}"
    );
    assert!(
        text.contains(expected_diagnostic_fragment),
        "tampered `{case_id}` claim `{label}` diagnostic should mention `{expected_diagnostic_fragment}`, got: {text}"
    );

    let failed_checks: Vec<_> = report.checks.iter().filter(|c| !c.passed).collect();
    assert!(
        !failed_checks.is_empty(),
        "tampered `{case_id}` must record at least one failed structured check"
    );
    assert!(
        failed_checks.iter().all(|c| c.diagnostic.is_some()),
        "every failed check must carry a diagnostic"
    );
}

#[test]
fn all_minmax_cases_have_matching_expectations_and_pass_honestly() {
    let e = engine();
    let builds = MinMaxBuildCase::load_all().expect("load minmax builds");
    let expectations = MinMaxCaseExpectations::load_all().expect("load minmax expectations");

    assert_eq!(builds.len(), 78, "expected 78 canonical MinMax builds");
    let build_keys: Vec<_> = builds.keys().cloned().collect();
    let expectation_keys: Vec<_> = expectations.keys().cloned().collect();
    assert_eq!(
        build_keys, expectation_keys,
        "minmax-builds.json and minmax-expectations.json must have identical case keys"
    );

    for (id, spec) in &expectations {
        assert!(
            !spec.claims.is_empty(),
            "case `{id}` must declare at least one claim"
        );
        for claim in &spec.claims {
            assert!(
                !claim.checks.is_empty(),
                "case `{id}` claim `{}` must declare at least one real assertion",
                claim.label
            );
        }

        let report = e
            .audit_minmax_case(id)
            .unwrap_or_else(|err| panic!("audit_minmax_case({id}) failed: {err}"));

        let failed_checks: Vec<_> = report.checks.iter().filter(|c| !c.passed).collect();
        assert!(
            report.verified && failed_checks.is_empty(),
            "case `{id}` failed real expectation verification: failed_checks={failed_checks:?}, acquisition_errors={:?}",
            report.acquisition.errors()
        );
        assert!(
            report.acquisition.errors().is_empty(),
            "case `{id}` had failed acquisition decisions: {:?}",
            report.acquisition.errors()
        );
        assert!(
            report.checks.iter().all(|c| c.diagnostic.is_none()),
            "passing checks on `{id}` should not carry failure diagnostics"
        );
        for (label, text) in &report.claims {
            assert!(
                !text.contains("FAILED"),
                "passing case `{id}` claim `{label}` unexpectedly reported failure: {text}"
            );
        }
        // Every expectation-backed claim row (first spec.claims.len() entries) must start with Verified.
        for (idx, claim_spec) in spec.claims.iter().enumerate() {
            let (label, text) = &report.claims[idx];
            assert_eq!(label, &claim_spec.label);
            assert!(
                text.starts_with("Verified: "),
                "passing claim `{id}` / `{label}` should report Verified, got: {text}"
            );
        }
    }

    // Spot-check that codzilla-dmm-cleric verifies the real ExtraGreaterTurningUses = 6 variable
    // (previously masked by a wrong variable name unconditionally printing Verified 0/day).
    let codzilla = e.audit_minmax_case("codzilla-dmm-cleric").unwrap();
    assert!(codzilla
        .checks
        .iter()
        .any(|c| c.check == "ExtraGreaterTurningUses" && c.actual == "6" && c.passed));
}

#[test]
fn tampered_expectations_fail_across_all_assertion_kinds() {
    // 1. BaseAttackBonus
    assert_single_tampered_claim_fails(
        "sorcadin",
        0,
        |claim| {
            claim.checks[0] = MinMaxAssertion::BaseAttackBonus { expected: 17 };
        },
        "BAB expected +17, got +16",
    );

    // 2. Save
    assert_single_tampered_claim_fails(
        "sorcadin",
        1,
        |claim| {
            claim.checks[0] = MinMaxAssertion::Save {
                save: "Fortitude".into(),
                expected: 99,
            };
        },
        "Fortitude save expected +99, got +16",
    );

    // 3. CastingLevel
    assert_single_tampered_claim_fails(
        "sorcadin",
        0,
        |claim| {
            claim.checks[1] = MinMaxAssertion::CastingLevel {
                class_id: "Sorcerer".into(),
                expected: 19,
            };
        },
        "Sorcerer effective casting expected 19, got 18",
    );

    // 4. SpellSlotsAtLeast
    assert_single_tampered_claim_fails(
        "sorcadin",
        0,
        |claim| {
            claim.checks[2] = MinMaxAssertion::SpellSlotsAtLeast {
                class_id: "Sorcerer".into(),
                spell_level: 9,
                min: 99,
            };
        },
        "Sorcerer level-9 spell slots expected >= 99",
    );

    // 5. CasterLevel
    assert_single_tampered_claim_fails(
        "sorcadin",
        0,
        |claim| {
            claim.checks[3] = MinMaxAssertion::CasterLevel {
                class_id: "Sorcerer".into(),
                expected: 21,
            };
        },
        "Sorcerer caster level expected 21, got 20",
    );

    // 6. TurningActive
    assert_single_tampered_claim_fails(
        "sorcadin",
        1,
        |claim| {
            claim.checks[5] = MinMaxAssertion::TurningActive { expected: false };
        },
        "Turn/Rebuke Undead active expected false, got true",
    );

    // 7. Variable
    assert_single_tampered_claim_fails(
        "sorcadin",
        1,
        |claim| {
            claim.checks[3] = MinMaxAssertion::Variable {
                name: "AbjurantArmorBonus".into(),
                expected: 9,
            };
        },
        "AbjurantArmorBonus expected 9, got 5",
    );

    // 8. ClassLevel
    assert_single_tampered_claim_fails(
        "ubercharger",
        0,
        |claim| {
            claim.checks[1] = MinMaxAssertion::ClassLevel {
                class_id: "Frenzied Berserker".into(),
                expected: 11,
            };
        },
        "Frenzied Berserker class level expected 11, got 10",
    );

    // 9. SkirmishSummary
    assert_single_tampered_claim_fails(
        "swift-hunter",
        0,
        |claim| {
            claim.checks[3] = MinMaxAssertion::SkirmishSummary {
                effective_level: 20,
                dice: 6,
                ac_bonus: 5,
            };
        },
        "Skirmish summary expected",
    );

    // 10. HasFeat
    assert_single_tampered_claim_fails(
        "swift-hunter",
        1,
        |claim| {
            claim.checks[0] = MinMaxAssertion::HasFeat {
                name: "Nonexistent CharOp Feat".into(),
                min_count: 1,
            };
        },
        "feat `Nonexistent CharOp Feat` expected >= 1, got 0",
    );

    // 11. InitiatorLevel
    assert_single_tampered_claim_fails(
        "ruby-knight-windicator",
        0,
        |claim| {
            claim.checks[4] = MinMaxAssertion::InitiatorLevel {
                class_id: "Crusader".into(),
                at_level: None,
                expected: 16,
            };
        },
        "Crusader initiator level at L20 expected 16, got 15",
    );

    // 12. PsionicLevel, ManifesterLevel, PowerPoints
    assert_single_tampered_claim_fails(
        "king-of-smack",
        0,
        |claim| {
            claim.checks[1] = MinMaxAssertion::PsionicLevel {
                class_id: "Psychic Warrior".into(),
                expected: 20,
            };
        },
        "Psychic Warrior effective manifesting expected 20, got 19",
    );
    assert_single_tampered_claim_fails(
        "king-of-smack",
        0,
        |claim| {
            claim.checks[2] = MinMaxAssertion::ManifesterLevel {
                class_id: "Psychic Warrior".into(),
                expected: 21,
            };
        },
        "Psychic Warrior manifester level expected 21, got 20",
    );
    assert_single_tampered_claim_fails(
        "king-of-smack",
        0,
        |claim| {
            claim.checks[3] = MinMaxAssertion::PowerPoints {
                class_id: "Psychic Warrior".into(),
                expected: 999,
            };
        },
        "Psychic Warrior power points expected 999, got 155",
    );

    // 13. SpellCatalogMin
    assert_single_tampered_claim_fails(
        "rainbow-warsnake",
        0,
        |claim| {
            claim.checks[3] = MinMaxAssertion::SpellCatalogMin {
                class_id: "Warmage".into(),
                min: 99999,
            };
        },
        "Warmage spell catalog expected >= 99999 spells",
    );

    // 14. BasePowerPoints
    assert_single_tampered_claim_fails(
        "anarchic-constructor-savant",
        1,
        |claim| {
            claim.checks[0] = MinMaxAssertion::BasePowerPoints {
                class_id: "Psion".into(),
                expected: 312,
            };
        },
        "Psion base power points expected 312, got 311",
    );

    // 15. Map assertions: CastingTracks, CasterLevels, PsionicTracks, ManifesterLevels, PowerPointsMap
    assert_single_tampered_claim_fails(
        "planar-shepherd",
        0,
        |claim| {
            claim.checks[1] = MinMaxAssertion::CastingTracks {
                expected: BTreeMap::from([("Druid".into(), 19)]),
            };
        },
        "effective casting expected [Druid 19], got [Druid 20]",
    );
    assert_single_tampered_claim_fails(
        "planar-shepherd",
        0,
        |claim| {
            claim.checks[2] = MinMaxAssertion::CasterLevels {
                expected: BTreeMap::from([("Druid".into(), 19)]),
            };
        },
        "caster levels expected [Druid 19], got [Druid 20]",
    );
    assert_single_tampered_claim_fails(
        "anarchic-constructor-savant",
        0,
        |claim| {
            claim.checks[3] = MinMaxAssertion::PsionicTracks {
                expected: BTreeMap::from([("Psion".into(), 20)]),
            };
        },
        "effective manifesting expected [Psion 20], got [Psion 19]",
    );
    assert_single_tampered_claim_fails(
        "anarchic-constructor-savant",
        0,
        |claim| {
            claim.checks[4] = MinMaxAssertion::ManifesterLevels {
                expected: BTreeMap::from([("Psion".into(), 19)]),
            };
        },
        "manifester levels expected [Psion 19], got [Psion 20]",
    );
    assert_single_tampered_claim_fails(
        "anarchic-constructor-savant",
        0,
        |claim| {
            claim.checks[5] = MinMaxAssertion::PowerPointsMap {
                expected: BTreeMap::from([("Psion".into(), 300)]),
            };
        },
        "power points expected [Psion 300], got [Psion 361]",
    );

    // 16. HellfireBeyondCapProjection
    assert_single_tampered_claim_fails(
        "uncanny-legacy-hellfire",
        4,
        |claim| {
            claim.checks[0] = MinMaxAssertion::HellfireBeyondCapProjection {
                expected_native_dice: 6,
                expected_extra_stages: 7,
                expected_projected_dice: 22,
            };
        },
        "Hellfire beyond-cap projection expected",
    );
}

#[test]
fn empty_expectations_never_pass_as_verified() {
    let e = engine();
    let case = MinMaxBuildCase::load("sorcadin").unwrap();

    // Completely empty expectations object must fail verification.
    let empty_spec = MinMaxCaseExpectations {
        claims: Vec::new(),
        assumptions: Vec::new(),
    };
    let report = e.audit_minmax_case_with(&case, &empty_spec);
    assert!(!report.verified);

    // Claim with zero assertions must fail and never emit Verified.
    let claim_without_checks = MinMaxCaseExpectations {
        claims: vec![MinMaxClaimSpec {
            label: "Unchecked claim".into(),
            checks: Vec::new(),
            note: Some("Should never pass".into()),
        }],
        assumptions: Vec::new(),
    };
    let report = e.audit_minmax_case_with(&case, &claim_without_checks);
    assert!(!report.verified);
    assert_eq!(report.claims.len(), 1);
    assert!(report.claims[0].1.starts_with("FAILED:"));
    assert!(!report.claims[0].1.contains("Verified"));
    assert!(report.checks.iter().any(|c| !c.passed));
}

#[test]
fn tampered_build_inputs_fail_real_expectations() {
    let e = engine();

    // Remove Practiced Spellcaster (Sorcerer) from sorcadin -> real expectations must fail.
    let mut sorcadin = MinMaxBuildCase::load("sorcadin").unwrap();
    let sorcadin_exp = MinMaxCaseExpectations::load("sorcadin").unwrap();
    sorcadin
        .feats
        .retain(|(_, feat)| feat != "Practiced Spellcaster (Sorcerer)");
    let report = e.audit_minmax_case_with(&sorcadin, &sorcadin_exp);
    assert!(!report.verified);
    assert!(report.claims[0].1.starts_with("FAILED: "));
    assert!(!report.claims[0].1.contains("Verified"));
    assert!(report.claims[0]
        .1
        .contains("Sorcerer caster level expected 20, got 18"));
    // Claim 2 (saves/abjurant/turning) is unaffected and remains verified.
    assert!(report.claims[1].1.starts_with("Verified: "));

    // Drop one Frenzied Berserker level from ubercharger -> BAB and class level checks must fail.
    let mut uber = MinMaxBuildCase::load("ubercharger").unwrap();
    let uber_exp = MinMaxCaseExpectations::load("ubercharger").unwrap();
    if let Some(pos) = uber.levels.iter().rposition(|c| c == "Frenzied Berserker") {
        uber.levels.remove(pos);
    }
    let report = e.audit_minmax_case_with(&uber, &uber_exp);
    assert!(!report.verified);
    assert!(report.claims[0].1.starts_with("FAILED: "));
    assert!(!report.claims[0].1.contains("Verified"));
    assert!(report.claims[0].1.contains("BAB expected +20, got +19"));
    assert!(report.claims[0]
        .1
        .contains("Frenzied Berserker class level expected 10, got 9"));

    // Break alignment prerequisite on sorcadin (Paladin requires LG) -> acquisition fails -> report.verified must be false.
    let mut illegal_sorcadin = MinMaxBuildCase::load("sorcadin").unwrap();
    illegal_sorcadin.alignment = "CE".into();
    let report = e.audit_minmax_case_with(&illegal_sorcadin, &sorcadin_exp);
    assert!(!report.acquisition.errors().is_empty());
    assert!(!report.verified);
}

#[test]
fn migrated_case_fixtures_live_under_data_cases() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    for name in [
        "minmax-builds.json",
        "minmax-expectations.json",
        "joker.json",
        "shadow-pounce.json",
        "warforged-umbral.json",
    ] {
        assert!(
            root.join("data/cases").join(name).is_file(),
            "missing canonical case fixture data/cases/{name}"
        );
    }
    for migrated in [
        "minmax-builds.json",
        "joker.json",
        "shadow-pounce.json",
        "warforged-umbral.json",
    ] {
        assert!(
            !root
                .join("tests/fixtures/forum-builds")
                .join(migrated)
                .exists(),
            "migrated fixture tests/fixtures/forum-builds/{migrated} should be removed"
        );
    }

    let e = engine();
    for id in ["joker", "shadow-pounce", "warforged-umbral", "sorcadin"] {
        let summary = e
            .case_summary(id)
            .unwrap_or_else(|err| panic!("case_summary({id}) failed: {err}"));
        assert!(!summary.claims.is_empty(), "{id} should emit claims");
    }
}
