use pcgen_engine::Engine;
use pcgen_engine_cases::pf1_golden_builds::{
    project_pf1_rule_pack, Pf1GoldenBuildCase, Pf1SubsystemProbe,
};
use pcgen_engine_cases::EngineCasesExt;
use pcgen_test_support::bahamut_pack;
use std::sync::OnceLock;

fn pf1_core_engine() -> &'static Engine {
    static ENGINE: OnceLock<Engine> = OnceLock::new();
    ENGINE.get_or_init(|| Engine::new(project_pf1_rule_pack(bahamut_pack(), false, "pf1_core")))
}

fn pf1_unchained_engine() -> &'static Engine {
    static ENGINE: OnceLock<Engine> = OnceLock::new();
    ENGINE.get_or_init(|| {
        Engine::new(project_pf1_rule_pack(
            bahamut_pack(),
            false,
            "pf1_unchained",
        ))
    })
}

fn pf35_hybrid_engine() -> &'static Engine {
    static ENGINE: OnceLock<Engine> = OnceLock::new();
    ENGINE.get_or_init(|| Engine::new(project_pf1_rule_pack(bahamut_pack(), true, "pf1_core")))
}

fn engine_for_profile(profile: &str) -> &'static Engine {
    match profile {
        "pf1_unchained" => pf1_unchained_engine(),
        "pf35_hybrid" => pf35_hybrid_engine(),
        _ => pf1_core_engine(),
    }
}

#[test]
fn all_pf1_and_hybrid_golden_builds_verify_honestly() {
    let builds = match Pf1GoldenBuildCase::load_all() {
        Ok(map) => map,
        Err(err) => panic!("load pf1-golden-builds.json failed: {err}"),
    };
    assert!(
        builds.len() >= 15,
        "expected at least 15 canonical PF1 & mixed-edition golden builds, got {}",
        builds.len()
    );

    for expected_id in [
        "warblade-eldritch-scion",
        "flying-blade-warpriest",
        "arcanist-quick-study-metamixing",
        "mystic-theurge-dual",
        "sorcerer-dragon-disciple",
        "cleric-evangelist-aligned",
        "inquisitor-dual-pet-cap",
        "brawler-martial-flexibility",
        "skald-inspired-rage",
        "scaled-fist-unchained-monk",
        "witch-hexes-cackle",
        "angel-blooded-aasimar-oracle",
        "oni-spawn-tiefling-bladebound-magus",
        "dhampir-alchemist-discoveries",
        "sylph-arcanist-headband",
    ] {
        assert!(
            builds.contains_key(expected_id),
            "missing required PF1 golden build `{expected_id}`"
        );
    }

    let mut all_failures = Vec::new();
    for (id, case) in &builds {
        let engine = engine_for_profile(&case.profile);
        let report = match engine.audit_pf1_golden_build(id) {
            Ok(rep) => rep,
            Err(err) => panic!("audit_pf1_golden_build({id}) failed: {err}"),
        };
        let failed: Vec<_> = report.checks.iter().filter(|c| !c.passed).collect();
        if !report.verified || !failed.is_empty() {
            let snap = engine.evaluate(&case.to_draft());
            all_failures.push(format!(
                "=== `{id}` ===\n  failed={failed:#?}\n  diagnostics={:?}\n  spell_slots={:?}\n  caster_levels={:?}\n  projected_skills_len={:?}\n  stats={:?}",
                snap.diagnostics,
                snap.spell_slots,
                snap.caster_levels,
                snap.projected_skills.as_ref().map(|t| t.skills.len()),
                snap.stats
            ));
        }
        assert!(
            report.checks.len() >= 10,
            "PF1 golden build `{id}` should execute comprehensive numeric/structural checks, got {}",
            report.checks.len()
        );
    }
    assert!(
        all_failures.is_empty(),
        "PF1 golden builds failed verification:\n{}",
        all_failures.join("\n")
    );

    // Verify EngineCasesExt::case_summary routes PF1 golden builds cleanly too.
    let summary = match pf1_core_engine().case_summary("arcanist-quick-study-metamixing") {
        Ok(s) => s,
        Err(err) => panic!("case_summary failed: {err}"),
    };
    assert_eq!(summary.id, "arcanist-quick-study-metamixing");
    assert!(!summary.claims.is_empty());
}

#[test]
fn tampered_pf1_golden_build_expectations_fail_with_diagnostics() {
    let mut case = match Pf1GoldenBuildCase::load("sorcerer-dragon-disciple") {
        Ok(c) => c,
        Err(err) => panic!("load sorcerer-dragon-disciple failed: {err}"),
    };
    case.expected.base_attack_bonus += 2;
    case.expected.cmb += 3;
    case.expected.subsystem_probes = vec![Pf1SubsystemProbe::DragonDiscipleSplitTracks {
        expected_draconic_bloodline_level: 99,
        expected_sorcerer_table_level: 8,
        expected_effective_str: 14,
    }];

    let report = pf1_core_engine().audit_pf1_golden_build_with(&case);
    assert!(
        !report.verified,
        "tampered PF1 golden build expectations must fail verification"
    );
    let failed: Vec<_> = report.checks.iter().filter(|c| !c.passed).collect();
    assert_eq!(
        failed.len(),
        3,
        "expected 3 tampered checks to fail: {failed:?}"
    );
    assert!(failed.iter().all(|c| c.diagnostic.is_some()));
}
