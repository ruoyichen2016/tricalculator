use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Command;

fn pcgen() -> Command {
    Command::new(env!("CARGO_BIN_EXE_pcgen"))
}

fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("canonical workspace root")
}

struct TempDirGuard(PathBuf);

impl TempDirGuard {
    fn new(label: &str) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "pcgen-cli-validation-{label}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create temp test dir");
        Self(dir)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn write_cleric_draft(path: &Path) {
    // Cleric is absent from the built-in 2-class demo engine (Fighter/Wizard only),
    // so evaluating this draft immediately distinguishes real RAW TOML rules from demo_engine().
    let draft = serde_json::json!({
        "id": "cli-cleric-probe",
        "name": "Cleric Probe",
        "race_id": "Human",
        "campaign": "35e",
        "alignment": "LG",
        "stats": {
            "STR": 14,
            "DEX": 10,
            "CON": 12,
            "INT": 10,
            "WIS": 16,
            "CHA": 12
        },
        "advancement": [
            { "character_level": 1, "lanes": [{ "lane_id": "primary", "class_id": "Cleric", "class_level": 1, "hit_points_gained": 8 }] },
            { "character_level": 2, "lanes": [{ "lane_id": "primary", "class_id": "Cleric", "class_level": 2, "hit_points_gained": 5 }] },
            { "character_level": 3, "lanes": [{ "lane_id": "primary", "class_id": "Cleric", "class_level": 3, "hit_points_gained": 5 }] },
            { "character_level": 4, "lanes": [{ "lane_id": "primary", "class_id": "Cleric", "class_level": 4, "hit_points_gained": 5 }] }
        ]
    });
    std::fs::write(path, serde_json::to_string_pretty(&draft).unwrap()).expect("write draft json");
}

fn write_fighter_draft(path: &Path) {
    let draft = serde_json::json!({
        "id": "cli-fighter-demo-probe",
        "name": "Fighter Demo Probe",
        "race_id": "Human",
        "campaign": "3e",
        "alignment": "N",
        "stats": {
            "STR": 14,
            "DEX": 12,
            "CON": 14,
            "INT": 10,
            "WIS": 10,
            "CHA": 10
        },
        "advancement": [
            { "character_level": 1, "lanes": [{ "lane_id": "primary", "class_id": "Fighter", "class_level": 1, "hit_points_gained": 10 }] }
        ]
    });
    std::fs::write(path, serde_json::to_string_pretty(&draft).unwrap())
        .expect("write fighter draft");
}

fn write_bard_rogue_pcg(path: &Path) {
    // Clean 3.5e Bard 4 / Rogue 1 PCG using standard 3.5e RAW classes and skills.
    // Neither Bard nor Rogue exists in the built-in 2-class demo engine (Fighter/Wizard only).
    let pcg = "\
PCGVERSION:2.0
CAMPAIGN:SRD 3.5 for Players
GAMEMODE:35e
CHARACTERNAME:RawBard
STAT:STR|SCORE:10
STAT:DEX|SCORE:12
STAT:CON|SCORE:10
STAT:INT|SCORE:10
STAT:WIS|SCORE:10
STAT:CHA|SCORE:15
ALIGN:CN
RACE:Human
CLASS:Bard|LEVEL:4
CLASS:Rogue|LEVEL:1
CLASSABILITIESLEVEL:Bard=1|HITPOINTS:6
CLASSABILITIESLEVEL:Bard=2|HITPOINTS:4
CLASSABILITIESLEVEL:Bard=3|HITPOINTS:4
CLASSABILITIESLEVEL:Bard=4|HITPOINTS:4
CLASSABILITIESLEVEL:Rogue=1|HITPOINTS:4
";
    std::fs::write(path, pcg).expect("write bard pcg");
}

#[test]
fn binary_rejects_invalid_format_flags_without_silent_fallback() {
    let cases: &[&[&str]] = &[
        &["parse-pcg", "nonexistent.pcg", "--format", "jsno"],
        &["evaluate", "nonexistent.json", "--format", "jsno"],
        &["evaluate-pcg", "nonexistent.pcg", "--format", "jsno"],
        &["history", "nonexistent.json", "--format", "jsno"],
        &[
            "list-variants",
            "--pcc",
            "nonexistent.pcc",
            "--format",
            "jsno",
        ],
        &[
            "list-templates",
            "--pcc",
            "nonexistent.pcc",
            "--format",
            "jsno",
        ],
        &["export", "nonexistent.pcg", "--format", "jsno"],
        &[
            "recalculate",
            "--pcc",
            "nonexistent.pcc",
            "nonexistent.pcg",
            "--format",
            "jsno",
        ],
        &[
            "create",
            "--pcc",
            "nonexistent.pcc",
            "--name",
            "Hero",
            "--race",
            "Human",
            "--class",
            "Fighter",
            "--format",
            "jsno",
        ],
    ];

    for args in cases {
        let output = pcgen().args(*args).output().expect("spawn pcgen binary");
        assert!(
            !output.status.success(),
            "expected non-zero exit for {args:?}, stdout={}",
            String::from_utf8_lossy(&output.stdout)
        );
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(
            stderr.contains("jsno") && stderr.contains("--format"),
            "expected invalid --format diagnostic for {args:?}, got stderr={stderr:?}"
        );
    }
}

#[test]
fn binary_rejects_invalid_spell_levels_without_coercing_to_zero() {
    for bad_spell in ["Fireball=three", "Fireball=-1", "Fireball=", "=2"] {
        let output = pcgen()
            .args([
                "create",
                "--pcc",
                "nonexistent.pcc",
                "--name",
                "Hero",
                "--race",
                "Human",
                "--class",
                "Wizard",
                "--spell",
                bad_spell,
            ])
            .output()
            .expect("spawn pcgen binary");
        assert!(
            !output.status.success(),
            "expected non-zero exit for --spell {bad_spell:?}"
        );
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(
            stderr.contains("--spell"),
            "expected --spell error for {bad_spell:?}, got stderr={stderr:?}"
        );
    }

    let level_up = pcgen()
        .args([
            "level-up",
            "nonexistent.json",
            "--pcc",
            "nonexistent.pcc",
            "--class",
            "Wizard",
            "--spell",
            "Magic Missile=notanumber",
        ])
        .output()
        .expect("spawn pcgen binary");
    assert!(!level_up.status.success());
    let stderr = String::from_utf8_lossy(&level_up.stderr);
    assert!(
        stderr.contains("invalid spell level") && stderr.contains("--spell"),
        "expected invalid spell level error, got stderr={stderr:?}"
    );
}

#[test]
fn evaluate_pcg_and_export_default_to_raw_toml_profile_not_demo_engine() {
    let root = workspace_root();
    let tmp = TempDirGuard::new("eval-pcg-default");
    let bard_pcg = tmp.path().join("raw_bard.pcg");
    write_bard_rogue_pcg(&bard_pcg);

    // `evaluate-pcg` without --pcc/--rule-profile/--demo must evaluate against
    // `data/profiles/wotc_official.toml`, giving Bard 4 / Rogue 1 real BAB=3 and real saves
    // (demo_engine only knows Fighter/Wizard and marks Bard/Rogue unknown/unavailable).
    let eval_out = pcgen()
        .current_dir(&root)
        .env_remove("PCGEN_DATA_ROOT")
        .env_remove("PCGEN_RULE_PROFILE")
        .args([
            "evaluate-pcg",
            bard_pcg.to_str().unwrap(),
            "--format",
            "json",
        ])
        .output()
        .expect("spawn pcgen evaluate-pcg");
    assert!(
        eval_out.status.success(),
        "evaluate-pcg failed: stderr={}",
        String::from_utf8_lossy(&eval_out.stderr)
    );
    let eval_stderr = String::from_utf8_lossy(&eval_out.stderr);
    assert!(
        !eval_stderr.contains("[demo]"),
        "default evaluate-pcg must not use demo engine, stderr={eval_stderr:?}"
    );
    let eval_snap: Value =
        serde_json::from_slice(&eval_out.stdout).expect("evaluate-pcg JSON output");
    assert_eq!(eval_snap["validity"]["status"], "available", "{eval_snap}");
    assert_eq!(
        eval_snap["base_attack_bonus"], 3,
        "Bard 4 / Rogue 1 BAB should be 3 under wotc_official.toml, got {eval_snap}"
    );
    assert_eq!(eval_snap["saves"]["Fortitude"], 1);
    assert_eq!(eval_snap["saves"]["Reflex"], 7);
    assert_eq!(eval_snap["saves"]["Will"], 4);

    // `export` without --pcc/--rule-profile/--demo must also use `wotc_official.toml`.
    let export_out = pcgen()
        .current_dir(&root)
        .env_remove("PCGEN_DATA_ROOT")
        .env_remove("PCGEN_RULE_PROFILE")
        .args(["export", bard_pcg.to_str().unwrap(), "--format", "json"])
        .output()
        .expect("spawn pcgen export");
    assert!(
        export_out.status.success(),
        "export failed: stderr={}",
        String::from_utf8_lossy(&export_out.stderr)
    );
    let export_stderr = String::from_utf8_lossy(&export_out.stderr);
    assert!(
        !export_stderr.contains("[demo]"),
        "default export must not use demo engine, stderr={export_stderr:?}"
    );
    let export_snap: Value =
        serde_json::from_slice(&export_out.stdout).expect("export JSON output");
    assert_eq!(export_snap["base_attack_bonus"], 3);
    assert_eq!(export_snap["saves"], eval_snap["saves"]);

    // Also verify the repository's `35e_Bard.pcg` fixture recognizes Bard/Rogue under default RAW
    // TOML (zero `unknown class` errors) instead of failing with `unknown class` under demo_engine.
    let fixture_bard = root.join("tests/fixtures/pcg/35e_Bard.pcg");
    let fixture_out = pcgen()
        .current_dir(&root)
        .env_remove("PCGEN_DATA_ROOT")
        .env_remove("PCGEN_RULE_PROFILE")
        .args([
            "evaluate-pcg",
            fixture_bard.to_str().unwrap(),
            "--format",
            "json",
        ])
        .output()
        .expect("spawn pcgen evaluate-pcg on fixture");
    assert!(fixture_out.status.success());
    let fixture_snap: Value = serde_json::from_slice(&fixture_out.stdout).expect("fixture JSON");
    let diags = fixture_snap["diagnostics"].to_string();
    assert!(
        !diags.contains("unknown class"),
        "wotc_official.toml must know Bard and Rogue, got diagnostics={diags}"
    );
}

#[test]
fn evaluate_draft_uses_raw_toml_by_default_and_honors_explicit_rule_sources() {
    let root = workspace_root();
    let tmp = TempDirGuard::new("eval-draft");
    let draft_path = tmp.path().join("cleric4.json");
    write_cleric_draft(&draft_path);

    // Default `evaluate` uses `data/profiles/wotc_official.toml` -> Cleric 4 has BAB 3, Fort 5, Will 7.
    let default_out = pcgen()
        .current_dir(&root)
        .env_remove("PCGEN_DATA_ROOT")
        .env_remove("PCGEN_RULE_PROFILE")
        .args(["evaluate", draft_path.to_str().unwrap(), "--format", "json"])
        .output()
        .expect("spawn pcgen evaluate");
    assert!(
        default_out.status.success(),
        "evaluate failed: stderr={}",
        String::from_utf8_lossy(&default_out.stderr)
    );
    assert!(
        !String::from_utf8_lossy(&default_out.stderr).contains("[demo]"),
        "default evaluate must not use demo engine"
    );
    let default_snap: Value =
        serde_json::from_slice(&default_out.stdout).expect("evaluate JSON output");
    assert_eq!(default_snap["base_attack_bonus"], 3);
    assert_eq!(default_snap["saves"]["Fortitude"], 5);
    assert_eq!(default_snap["saves"]["Reflex"], 1);
    assert_eq!(default_snap["saves"]["Will"], 7);

    // Explicit `--rule-profile wotc_canonical_35e` (and `--profile` alias) works cleanly.
    let canonical_out = pcgen()
        .current_dir(&root)
        .env_remove("PCGEN_DATA_ROOT")
        .env_remove("PCGEN_RULE_PROFILE")
        .args([
            "evaluate",
            draft_path.to_str().unwrap(),
            "--profile",
            "wotc_canonical_35e",
            "--format",
            "json",
        ])
        .output()
        .expect("spawn pcgen evaluate --profile");
    assert!(
        canonical_out.status.success(),
        "evaluate --profile failed: stderr={}",
        String::from_utf8_lossy(&canonical_out.stderr)
    );
    let canonical_snap: Value =
        serde_json::from_slice(&canonical_out.stdout).expect("canonical JSON output");
    assert_eq!(canonical_snap["base_attack_bonus"], 3);

    // Explicit `--pcc` with a real `.pcc` fixture also works.
    let mini_pcc = root.join("tests/fixtures/campaign-mini/mini.pcc");
    let mini_pcg = root.join("tests/fixtures/campaign-mini/mini_character.pcg");
    let pcc_out = pcgen()
        .current_dir(&root)
        .env_remove("PCGEN_DATA_ROOT")
        .env_remove("PCGEN_RULE_PROFILE")
        .args([
            "evaluate-pcg",
            mini_pcg.to_str().unwrap(),
            "--pcc",
            mini_pcc.to_str().unwrap(),
            "--format",
            "json",
        ])
        .output()
        .expect("spawn pcgen evaluate-pcg --pcc");
    assert!(
        pcc_out.status.success(),
        "evaluate-pcg --pcc failed: stderr={}",
        String::from_utf8_lossy(&pcc_out.stderr)
    );
    let pcc_snap: Value = serde_json::from_slice(&pcc_out.stdout).expect("mini pcc JSON output");
    assert_eq!(pcc_snap["total_level"].as_u64(), Some(2));
    assert_eq!(pcc_snap["base_attack_bonus"], 2);
}

#[test]
fn explicit_demo_subcommand_and_demo_flag_are_clearly_labeled_opt_ins() {
    let root = workspace_root();
    let tmp = TempDirGuard::new("explicit-demo");
    let bard_pcg = tmp.path().join("raw_bard.pcg");
    let cleric_draft = tmp.path().join("cleric4.json");
    let fighter_draft = tmp.path().join("fighter1.json");
    write_bard_rogue_pcg(&bard_pcg);
    write_cleric_draft(&cleric_draft);
    write_fighter_draft(&fighter_draft);

    // `pcgen demo` renders a valid built-in Gestalt Demo snapshot and prints a [demo] notice on stderr.
    let demo_cmd = pcgen()
        .current_dir(&root)
        .arg("demo")
        .output()
        .expect("spawn pcgen demo");
    assert!(
        demo_cmd.status.success(),
        "pcgen demo failed: stderr={}",
        String::from_utf8_lossy(&demo_cmd.stderr)
    );
    let demo_stdout = String::from_utf8_lossy(&demo_cmd.stdout);
    let demo_stderr = String::from_utf8_lossy(&demo_cmd.stderr);
    assert!(
        demo_stdout.contains("Gestalt Demo") && demo_stdout.contains("BAB:        +1"),
        "expected rendered Gestalt Demo sheet, got stdout={demo_stdout}"
    );
    assert!(
        demo_stderr.contains("[demo]") && demo_stderr.contains("Fighter/Wizard"),
        "expected [demo] notice on stderr, got {demo_stderr:?}"
    );

    // Explicit `--demo` on a Fighter draft works even without any rule-pack directory on disk.
    let fighter_demo = pcgen()
        .current_dir(tmp.path())
        .env("PCGEN_DATA_ROOT", tmp.path())
        .args([
            "evaluate",
            fighter_draft.to_str().unwrap(),
            "--demo",
            "--format",
            "json",
        ])
        .output()
        .expect("spawn pcgen evaluate fighter --demo");
    assert!(
        fighter_demo.status.success(),
        "explicit --demo fighter failed: stderr={}",
        String::from_utf8_lossy(&fighter_demo.stderr)
    );
    let fighter_stderr = String::from_utf8_lossy(&fighter_demo.stderr);
    assert!(
        fighter_stderr.contains("[demo]") && fighter_stderr.contains("Fighter/Wizard"),
        "expected [demo] warning on stderr, got {fighter_stderr:?}"
    );
    let fighter_snap: Value =
        serde_json::from_slice(&fighter_demo.stdout).expect("fighter demo JSON");
    assert_eq!(fighter_snap["validity"]["status"], "available");
    assert_eq!(fighter_snap["base_attack_bonus"], 1);

    // Explicit `--demo` on non-Fighter/Wizard inputs (Bard/Rogue PCG, Cleric draft) keeps stdout
    // valid JSON, labels the demo engine on stderr, and exposes the 2-class demo boundary
    // (`unknown class` diagnostics -> `unavailable`).
    let demo_cases: &[&[&str]] = &[
        &[
            "evaluate-pcg",
            bard_pcg.to_str().unwrap(),
            "--demo",
            "--format",
            "json",
        ],
        &[
            "export",
            bard_pcg.to_str().unwrap(),
            "--demo",
            "--format",
            "json",
        ],
        &[
            "evaluate",
            cleric_draft.to_str().unwrap(),
            "--demo",
            "--format",
            "json",
        ],
    ];
    for args in demo_cases {
        let out = pcgen()
            .current_dir(tmp.path())
            .env("PCGEN_DATA_ROOT", tmp.path())
            .args(*args)
            .output()
            .expect("spawn pcgen --demo");
        assert!(
            out.status.success(),
            "explicit --demo should work even without data root for {args:?}: stderr={}",
            String::from_utf8_lossy(&out.stderr)
        );
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(
            stderr.contains("[demo]") && stderr.contains("Fighter/Wizard"),
            "expected [demo] warning on stderr for {args:?}, got {stderr:?}"
        );
        let snap: Value = serde_json::from_slice(&out.stdout)
            .unwrap_or_else(|e| panic!("expected valid JSON for {args:?}: {e}"));
        assert_eq!(snap["validity"]["status"], "unavailable", "snap={snap}");
        assert!(
            snap["diagnostics"].to_string().contains("unknown class"),
            "demo engine only knows Fighter/Wizard for {args:?}, got {snap}"
        );
    }
}

#[test]
fn missing_default_rule_profile_fails_explicitly_without_silent_demo_fallback() {
    let root = workspace_root();
    let bard_pcg = root.join("tests/fixtures/pcg/35e_Bard.pcg");
    let tmp = TempDirGuard::new("missing-profile");
    let draft_path = tmp.path().join("cleric4.json");
    write_cleric_draft(&draft_path);

    let eval_cases: &[&[&str]] = &[
        &[
            "evaluate-pcg",
            bard_pcg.to_str().unwrap(),
            "--format",
            "json",
        ],
        &["export", bard_pcg.to_str().unwrap(), "--format", "json"],
        &["evaluate", draft_path.to_str().unwrap(), "--format", "json"],
    ];
    for args in eval_cases {
        let out = pcgen()
            .current_dir(tmp.path())
            .env("PCGEN_DATA_ROOT", tmp.path())
            .env_remove("PCGEN_RULE_PROFILE")
            .args(*args)
            .output()
            .expect("spawn pcgen with empty data root");
        assert!(
            !out.status.success(),
            "expected error when default rule profile is missing for {args:?}; stdout={}",
            String::from_utf8_lossy(&out.stdout)
        );
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(
            stderr.contains("data/profiles/wotc_official.toml")
                && stderr.contains("--rule-profile")
                && stderr.contains("--pcc")
                && stderr.contains("--demo"),
            "expected actionable error for {args:?}, got stderr={stderr:?}"
        );
    }

    // `recalculate` also fails cleanly without suggesting `--demo`.
    let recalc_out = pcgen()
        .current_dir(tmp.path())
        .env("PCGEN_DATA_ROOT", tmp.path())
        .env_remove("PCGEN_RULE_PROFILE")
        .args([
            "recalculate",
            bard_pcg.to_str().unwrap(),
            "--format",
            "json",
        ])
        .output()
        .expect("spawn pcgen recalculate with empty data root");
    assert!(!recalc_out.status.success());
    let recalc_stderr = String::from_utf8_lossy(&recalc_out.stderr);
    assert!(
        recalc_stderr.contains("data/profiles/wotc_official.toml")
            && recalc_stderr.contains("--rule-profile")
            && !recalc_stderr.contains("--demo"),
        "expected actionable non-demo error for recalculate, got stderr={recalc_stderr:?}"
    );
}

#[test]
fn conflicting_or_unknown_rule_source_flags_fail_explicitly() {
    let root = workspace_root();
    let bard_pcg = root.join("tests/fixtures/pcg/35e_Bard.pcg");
    let mini_pcc = root.join("tests/fixtures/campaign-mini/mini.pcc");

    let bad_cases: &[&[&str]] = &[
        &[
            "evaluate-pcg",
            bard_pcg.to_str().unwrap(),
            "--pcc",
            mini_pcc.to_str().unwrap(),
            "--demo",
        ],
        &[
            "evaluate-pcg",
            bard_pcg.to_str().unwrap(),
            "--rule-profile",
            "wotc_official",
            "--demo",
        ],
        &["recalculate", bard_pcg.to_str().unwrap(), "--demo"],
    ];
    for args in bad_cases {
        let out = pcgen()
            .current_dir(&root)
            .args(*args)
            .output()
            .expect("spawn pcgen with invalid rule flags");
        assert!(!out.status.success(), "expected non-zero exit for {args:?}");
    }

    let unknown = pcgen()
        .current_dir(&root)
        .args([
            "evaluate-pcg",
            bard_pcg.to_str().unwrap(),
            "--rule-profile",
            "nonexistent_profile",
        ])
        .output()
        .expect("spawn pcgen with unknown profile");
    assert!(!unknown.status.success());
    let stderr = String::from_utf8_lossy(&unknown.stderr);
    assert!(
        stderr.contains("nonexistent_profile") && stderr.contains("wotc_official"),
        "expected helpful unknown-profile error, got stderr={stderr:?}"
    );
}

#[test]
fn recalculate_and_create_support_default_raw_toml_profile() {
    let root = workspace_root();
    let tmp = TempDirGuard::new("recalc-create-default");
    let bard_pcg = tmp.path().join("raw_bard.pcg");
    write_bard_rogue_pcg(&bard_pcg);

    let recalc = pcgen()
        .current_dir(&root)
        .env_remove("PCGEN_DATA_ROOT")
        .env_remove("PCGEN_RULE_PROFILE")
        .args([
            "recalculate",
            bard_pcg.to_str().unwrap(),
            "--format",
            "json",
        ])
        .output()
        .expect("spawn pcgen recalculate");
    assert!(
        recalc.status.success(),
        "recalculate default failed: stderr={}",
        String::from_utf8_lossy(&recalc.stderr)
    );
    let recalc_snap: Value =
        serde_json::from_slice(&recalc.stdout).expect("recalculate JSON output");
    assert_eq!(recalc_snap["validity"]["status"], "available");
    assert_eq!(recalc_snap["base_attack_bonus"], 3);

    let created = pcgen()
        .current_dir(&root)
        .env_remove("PCGEN_DATA_ROOT")
        .env_remove("PCGEN_RULE_PROFILE")
        .args([
            "create", "--name", "CLI Hero", "--race", "Human", "--class", "Cleric", "--level", "2",
            "--format", "json",
        ])
        .output()
        .expect("spawn pcgen create");
    assert!(
        created.status.success(),
        "create default failed: stderr={}",
        String::from_utf8_lossy(&created.stderr)
    );
    let create_snap: Value = serde_json::from_slice(&created.stdout).expect("create JSON output");
    assert_eq!(create_snap["total_level"].as_u64(), Some(2));
    assert_eq!(create_snap["base_attack_bonus"], 1);

    // `create --out` + `level-up --preview` also work end-to-end on the default RAW TOML profile.
    let save_path = tmp.path().join("cli_hero.json");
    let saved = pcgen()
        .current_dir(&root)
        .env_remove("PCGEN_DATA_ROOT")
        .env_remove("PCGEN_RULE_PROFILE")
        .args([
            "create",
            "--name",
            "CLI Hero",
            "--race",
            "Human",
            "--class",
            "Cleric",
            "--level",
            "2",
            "--out",
            save_path.to_str().unwrap(),
        ])
        .output()
        .expect("spawn pcgen create --out");
    assert!(
        saved.status.success(),
        "create --out default failed: stderr={}",
        String::from_utf8_lossy(&saved.stderr)
    );
    let preview = pcgen()
        .current_dir(&root)
        .env_remove("PCGEN_DATA_ROOT")
        .env_remove("PCGEN_RULE_PROFILE")
        .args([
            "level-up",
            save_path.to_str().unwrap(),
            "--class",
            "Cleric",
            "--hp",
            "5",
            "--preview",
        ])
        .output()
        .expect("spawn pcgen level-up --preview");
    assert!(
        preview.status.success(),
        "level-up --preview default failed: stderr={}",
        String::from_utf8_lossy(&preview.stderr)
    );
    let leveled_snap: Value =
        serde_json::from_slice(&preview.stdout).expect("level-up preview JSON output");
    assert_eq!(leveled_snap["total_level"].as_u64(), Some(3));
    assert_eq!(leveled_snap["base_attack_bonus"], 2);
}

#[test]
fn export_recalculate_and_create_support_statblock_and_foundry_vtt_formats() {
    let root = workspace_root();
    let tmp = TempDirGuard::new("statblock-foundry-export");
    let bard_pcg = tmp.path().join("raw_bard.pcg");
    write_bard_rogue_pcg(&bard_pcg);

    // `pcgen export --help` documents the new formats.
    let help = pcgen()
        .args(["export", "--help"])
        .output()
        .expect("spawn pcgen export --help");
    assert!(help.status.success());
    let help_text = String::from_utf8_lossy(&help.stdout);
    assert!(
        help_text.contains("statblock") && help_text.contains("foundry-vtt"),
        "expected export --help to list statblock and foundry-vtt, got:\n{help_text}"
    );

    // 1. `export --format statblock` and alias `--format sb`.
    let sb = pcgen()
        .current_dir(&root)
        .env_remove("PCGEN_DATA_ROOT")
        .env_remove("PCGEN_RULE_PROFILE")
        .args([
            "export",
            bard_pcg.to_str().unwrap(),
            "--format",
            "statblock",
        ])
        .output()
        .expect("spawn pcgen export --format statblock");
    assert!(
        sb.status.success(),
        "export --format statblock failed: stderr={}",
        String::from_utf8_lossy(&sb.stderr)
    );
    let sb_text = String::from_utf8_lossy(&sb.stdout);
    for expected in [
        "RawBard", "Human", "Bard 4", "Rogue 1", "DEFENSE", "OFFENSE", "AC ", "hp ",
    ] {
        assert!(
            sb_text.contains(expected),
            "expected statblock output to contain {expected:?}, got:\n{sb_text}"
        );
    }

    let sb_alias = pcgen()
        .current_dir(&root)
        .env_remove("PCGEN_DATA_ROOT")
        .env_remove("PCGEN_RULE_PROFILE")
        .args(["export", bard_pcg.to_str().unwrap(), "--format", "sb"])
        .output()
        .expect("spawn pcgen export --format sb");
    assert!(sb_alias.status.success());
    assert_eq!(sb_alias.stdout, sb.stdout);

    // 2. `export --format foundry-vtt` and aliases (`foundry`, `d35e`).
    let foundry = pcgen()
        .current_dir(&root)
        .env_remove("PCGEN_DATA_ROOT")
        .env_remove("PCGEN_RULE_PROFILE")
        .args([
            "export",
            bard_pcg.to_str().unwrap(),
            "--format",
            "foundry-vtt",
        ])
        .output()
        .expect("spawn pcgen export --format foundry-vtt");
    assert!(
        foundry.status.success(),
        "export --format foundry-vtt failed: stderr={}",
        String::from_utf8_lossy(&foundry.stderr)
    );
    let actor: Value =
        serde_json::from_slice(&foundry.stdout).expect("foundry-vtt output must be valid JSON");
    assert_eq!(actor["name"], "RawBard");
    assert_eq!(actor["type"], "character");
    assert!(actor["system"]["abilities"].is_object());
    assert!(actor["system"]["attributes"].is_object());
    assert!(actor["system"]["saves"].is_object());
    assert!(
        actor["items"]
            .as_array()
            .is_some_and(|items| !items.is_empty()),
        "expected non-empty Foundry items array, got {actor}"
    );
    assert_eq!(
        actor["flags"]["gladius"]["exporter"],
        "pcgen-output/foundry-vtt-d35e"
    );
    assert!(actor["flags"]["gladius"]["domain_validity"].is_object());

    for alias in ["foundry", "d35e"] {
        let alias_out = pcgen()
            .current_dir(&root)
            .env_remove("PCGEN_DATA_ROOT")
            .env_remove("PCGEN_RULE_PROFILE")
            .args(["export", bard_pcg.to_str().unwrap(), "--format", alias])
            .output()
            .unwrap_or_else(|e| panic!("spawn pcgen export --format {alias}: {e}"));
        assert!(alias_out.status.success());
        assert_eq!(alias_out.stdout, foundry.stdout);
    }

    // 3. `recalculate --format foundry-vtt` and `create --format statblock` work end-to-end.
    let recalc_foundry = pcgen()
        .current_dir(&root)
        .env_remove("PCGEN_DATA_ROOT")
        .env_remove("PCGEN_RULE_PROFILE")
        .args([
            "recalculate",
            bard_pcg.to_str().unwrap(),
            "--format",
            "foundry-vtt",
        ])
        .output()
        .expect("spawn pcgen recalculate --format foundry-vtt");
    assert!(
        recalc_foundry.status.success(),
        "recalculate --format foundry-vtt failed: stderr={}",
        String::from_utf8_lossy(&recalc_foundry.stderr)
    );
    assert_eq!(recalc_foundry.stdout, foundry.stdout);

    let create_sb = pcgen()
        .current_dir(&root)
        .env_remove("PCGEN_DATA_ROOT")
        .env_remove("PCGEN_RULE_PROFILE")
        .args([
            "create",
            "--name",
            "Statblock Cleric",
            "--race",
            "Human",
            "--class",
            "Cleric",
            "--level",
            "2",
            "--format",
            "statblock",
        ])
        .output()
        .expect("spawn pcgen create --format statblock");
    assert!(
        create_sb.status.success(),
        "create --format statblock failed: stderr={}",
        String::from_utf8_lossy(&create_sb.stderr)
    );
    let create_sb_text = String::from_utf8_lossy(&create_sb.stdout);
    assert!(
        create_sb_text.contains("Statblock Cleric")
            && create_sb_text.contains("Cleric 2")
            && create_sb_text.contains("DEFENSE"),
        "unexpected create --format statblock output:\n{create_sb_text}"
    );
}

#[test]
fn export_supports_tex_and_pdf_with_neo_arcane_and_ink_saver_themes() {
    let root = workspace_root();
    let tmp = TempDirGuard::new("tex-pdf-export");
    let bard_pcg = tmp.path().join("raw_bard.pcg");
    write_bard_rogue_pcg(&bard_pcg);
    let pcg_arg = bard_pcg.to_string_lossy().into_owned();

    // 1. Default theme is `neo-arcane` Warm Ivory (#FAF6EE).
    let tex_default = match pcgen()
        .current_dir(&root)
        .env_remove("PCGEN_DATA_ROOT")
        .env_remove("PCGEN_RULE_PROFILE")
        .args(["export", &pcg_arg, "--format", "tex"])
        .output()
    {
        Ok(out) => out,
        Err(err) => panic!("spawn pcgen export --format tex failed: {err}"),
    };
    assert!(
        tex_default.status.success(),
        "export --format tex failed: stderr={}",
        String::from_utf8_lossy(&tex_default.stderr)
    );
    let tex_default_src = String::from_utf8_lossy(&tex_default.stdout);
    assert!(tex_default_src.contains("\\documentclass[neo-arcane]{gladius-sheet}"));
    assert!(tex_default_src.contains("bg=#FAF6EE"));
    assert!(tex_default_src.contains("RawBard"));

    // 2. `--theme ink-saver` switches to `#FFFFFF`.
    let tex_ink = match pcgen()
        .current_dir(&root)
        .env_remove("PCGEN_DATA_ROOT")
        .env_remove("PCGEN_RULE_PROFILE")
        .args([
            "export",
            &pcg_arg,
            "--format",
            "tex",
            "--theme",
            "ink-saver",
        ])
        .output()
    {
        Ok(out) => out,
        Err(err) => panic!("spawn pcgen export --format tex --theme ink-saver failed: {err}"),
    };
    assert!(
        tex_ink.status.success(),
        "export --format tex --theme ink-saver failed: stderr={}",
        String::from_utf8_lossy(&tex_ink.stderr)
    );
    let tex_ink_src = String::from_utf8_lossy(&tex_ink.stdout);
    assert!(tex_ink_src.contains("\\documentclass[ink-saver]{gladius-sheet}"));
    assert!(tex_ink_src.contains("bg=#FFFFFF"));

    // 3. Invalid `--theme` is rejected cleanly.
    let bad_theme = match pcgen()
        .current_dir(&root)
        .args([
            "export",
            &pcg_arg,
            "--format",
            "tex",
            "--theme",
            "neon-pink",
        ])
        .output()
    {
        Ok(out) => out,
        Err(err) => panic!("spawn pcgen bad theme failed: {err}"),
    };
    assert!(!bad_theme.status.success());

    // 4. `--format pdf` compiles deterministic 4-page PDFs for both themes when lualatex is present.
    if Path::new("/usr/bin/lualatex").is_file() {
        let pdf_neo_path = tmp.path().join("hero_neo.pdf");
        let pdf_neo_path_2 = tmp.path().join("hero_neo_2.pdf");
        let pdf_ink_path = tmp.path().join("hero_ink.pdf");

        for (out_path, theme_args) in [
            (&pdf_neo_path, vec!["--theme", "neo-arcane"]),
            (&pdf_neo_path_2, vec![]),
            (&pdf_ink_path, vec!["--theme", "ink-saver"]),
        ] {
            let out_arg = out_path.to_string_lossy().into_owned();
            let mut argv = vec!["export", &pcg_arg, "--format", "pdf", "--out", &out_arg];
            argv.extend(theme_args);
            let res = match pcgen()
                .current_dir(&root)
                .env_remove("PCGEN_DATA_ROOT")
                .env_remove("PCGEN_RULE_PROFILE")
                .args(&argv)
                .output()
            {
                Ok(out) => out,
                Err(err) => panic!("spawn pcgen export --format pdf failed: {err}"),
            };
            assert!(
                res.status.success(),
                "export --format pdf ({argv:?}) failed: stderr={}",
                String::from_utf8_lossy(&res.stderr)
            );
        }

        let neo_bytes_1 = match std::fs::read(&pdf_neo_path) {
            Ok(b) => b,
            Err(err) => panic!("read neo pdf 1 failed: {err}"),
        };
        let neo_bytes_2 = match std::fs::read(&pdf_neo_path_2) {
            Ok(b) => b,
            Err(err) => panic!("read neo pdf 2 failed: {err}"),
        };
        let ink_bytes = match std::fs::read(&pdf_ink_path) {
            Ok(b) => b,
            Err(err) => panic!("read ink pdf failed: {err}"),
        };

        assert!(neo_bytes_1.starts_with(b"%PDF-"));
        assert!(ink_bytes.starts_with(b"%PDF-"));
        assert_eq!(
            neo_bytes_1, neo_bytes_2,
            "default theme PDF must be byte-identical to explicit --theme neo-arcane"
        );
        assert_ne!(
            neo_bytes_1, ink_bytes,
            "ink-saver PDF must differ from neo-arcane Warm Ivory PDF"
        );
    }
}

fn run_pcgen_ok(root: &Path, args: &[&str]) -> Vec<u8> {
    let out = match pcgen()
        .current_dir(root)
        .env_remove("PCGEN_DATA_ROOT")
        .env_remove("PCGEN_RULE_PROFILE")
        .args(args)
        .output()
    {
        Ok(o) => o,
        Err(err) => panic!("spawn pcgen {args:?} failed: {err}"),
    };
    assert!(
        out.status.success(),
        "pcgen {args:?} failed: stderr={}",
        String::from_utf8_lossy(&out.stderr)
    );
    out.stdout
}

fn read_json_file(path: &Path) -> Value {
    let text = match std::fs::read_to_string(path) {
        Ok(s) => s,
        Err(err) => panic!("read {} failed: {err}", path.display()),
    };
    match serde_json::from_str(&text) {
        Ok(v) => v,
        Err(err) => panic!("parse {} failed: {err}", path.display()),
    }
}

#[test]
fn cli_extension_loading_pins_and_quarantine_work_cleanly() {
    let root = workspace_root();
    let tmp = TempDirGuard::new("cli-extension");
    let pure_save = tmp.path().join("pure_hero.json");
    let ext_save = tmp.path().join("crpg_hero.json");
    let ext_dir_arg = root
        .join("extensions")
        .join("pf1_crpg")
        .to_string_lossy()
        .into_owned();
    let pure_save_arg = pure_save.to_string_lossy().into_owned();
    let ext_save_arg = ext_save.to_string_lossy().into_owned();

    // 1. Pure tabletop character created with `--extension pf1_crpg` mounted emits empty `required_extensions`.
    run_pcgen_ok(
        &root,
        &[
            "create",
            "--extension",
            "pf1_crpg",
            "--name",
            "Pure Tabletop",
            "--race",
            "Human",
            "--class",
            "Fighter",
            "--level",
            "1",
            "--out",
            &pure_save_arg,
        ],
    );
    let pure_json = read_json_file(&pure_save);
    assert!(
        pure_json.get("required_extensions").is_none()
            || pure_json["required_extensions"]
                .as_array()
                .is_some_and(Vec::is_empty),
        "pure tabletop character must not pin optional extensions: {pure_json}"
    );

    // 2. Character created with `--extension <dir>` + `--lens ext:pf1_crpg:11skill` pins `pf1_crpg`.
    run_pcgen_ok(
        &root,
        &[
            "create",
            "--extension",
            &ext_dir_arg,
            "--lens",
            "ext:pf1_crpg:11skill",
            "--name",
            "Kingmaker Scout",
            "--race",
            "Human",
            "--class",
            "Fighter",
            "--level",
            "1",
            "--out",
            &ext_save_arg,
        ],
    );
    let ext_json = read_json_file(&ext_save);
    assert_eq!(ext_json["required_extensions"][0]["pack_id"], "pf1_crpg");
    assert_eq!(
        ext_json["character"]["active_lens_id"],
        "ext:pf1_crpg:11skill"
    );

    // 3. Evaluating WITH `--extension pf1_crpg` projects 11 Kingmaker skills cleanly.
    let eval_ext_bytes = run_pcgen_ok(
        &root,
        &[
            "evaluate",
            &ext_save_arg,
            "--extension",
            "pf1_crpg",
            "--format",
            "json",
        ],
    );
    let snap_with_ext: Value = match serde_json::from_slice(&eval_ext_bytes) {
        Ok(v) => v,
        Err(err) => panic!("parse evaluate json failed: {err}"),
    };
    assert_eq!(
        snap_with_ext["active_rule_lens"]["id"],
        "ext:pf1_crpg:11skill"
    );
    assert_eq!(
        snap_with_ext["domain_validity"]["skills"]["status"],
        "available"
    );
    assert_eq!(
        snap_with_ext["projected_skills"]["skills"]
            .as_array()
            .map(Vec::len),
        Some(11)
    );

    // 4. Evaluating WITHOUT `--extension pf1_crpg` triggers fail-closed quarantine on Skills.
    let eval_q_bytes = run_pcgen_ok(&root, &["evaluate", &ext_save_arg, "--format", "json"]);
    let snap_quarantined: Value = match serde_json::from_slice(&eval_q_bytes) {
        Ok(v) => v,
        Err(err) => panic!("parse quarantined json failed: {err}"),
    };
    assert_eq!(
        snap_quarantined["domain_validity"]["skills"]["status"],
        "unavailable"
    );
    assert_eq!(
        snap_quarantined["domain_validity"]["combat"]["status"],
        "available"
    );
    assert_eq!(
        snap_quarantined["missing_extensions"][0]["kind"],
        "missing_extension"
    );
    assert_eq!(
        snap_quarantined["missing_extensions"][0]["pack_id"],
        "pf1_crpg"
    );

    // 5. Unknown `--extension` fails cleanly with non-zero exit status.
    let missing_ext_flag = match pcgen()
        .current_dir(&root)
        .args([
            "evaluate",
            &pure_save_arg,
            "--extension",
            "nonexistent_ext_pack",
        ])
        .output()
    {
        Ok(out) => out,
        Err(err) => panic!("spawn bad extension failed: {err}"),
    };
    assert!(!missing_ext_flag.status.success());
}

#[test]
fn cli_level_up_lens_recomputes_pins_and_demo_rejects_unknown_lens() {
    let root = workspace_root();
    let tmp = TempDirGuard::new("cli-levelup-lens");
    let pure_save = tmp.path().join("pure_hero.json");
    let leveled_save = tmp.path().join("leveled_ext.json");
    let pure_save_arg = pure_save.to_string_lossy().into_owned();
    let leveled_save_arg = leveled_save.to_string_lossy().into_owned();

    run_pcgen_ok(
        &root,
        &[
            "create",
            "--name",
            "Pure Tabletop",
            "--race",
            "Human",
            "--class",
            "Fighter",
            "--level",
            "1",
            "--out",
            &pure_save_arg,
        ],
    );

    // `level-up --extension pf1_crpg --lens ext:pf1_crpg:11skill` activates the lens AND recomputes extension pins.
    let _ = run_pcgen_ok(
        &root,
        &[
            "level-up",
            &pure_save_arg,
            "--class",
            "Fighter",
            "--hp",
            "6",
            "--extension",
            "pf1_crpg",
            "--lens",
            "ext:pf1_crpg:11skill",
            "--out",
            &leveled_save_arg,
        ],
    );
    let leveled_json = read_json_file(&leveled_save);
    assert_eq!(
        leveled_json["character"]["active_lens_id"],
        "ext:pf1_crpg:11skill"
    );
    assert_eq!(
        leveled_json["required_extensions"][0]["pack_id"],
        "pf1_crpg"
    );

    // `--demo --lens <bogus>` rejects unknown lenses explicitly instead of silently ignoring them.
    let bogus_demo_lens = match pcgen()
        .current_dir(&root)
        .args([
            "evaluate",
            &pure_save_arg,
            "--demo",
            "--lens",
            "bogus_lens_id",
        ])
        .output()
    {
        Ok(out) => out,
        Err(err) => panic!("spawn bogus demo lens failed: {err}"),
    };
    assert!(!bogus_demo_lens.status.success());
    let bogus_stderr = String::from_utf8_lossy(&bogus_demo_lens.stderr);
    assert!(
        bogus_stderr.contains("unknown rule lens"),
        "expected unknown rule lens error under --demo, got: {bogus_stderr}"
    );
}

#[test]
fn cli_create_and_level_up_fractional_fcb_persists_schema_3() {
    let root = workspace_root();
    let tmp = TempDirGuard::new("cli-pf1-fcb");
    let rogue_save = tmp.path().join("merisiel.json");
    let rogue_arg = rogue_save.to_string_lossy().into_owned();

    // 1. Create a PF1 Core level-3 Elf Rogue with 3x (+1/6 Rogue Talent) FCBs.
    let _ = run_pcgen_ok(
        &root,
        &[
            "create",
            "--rule-profile",
            "pf1_core",
            "--name",
            "Merisiel",
            "--race",
            "Elf",
            "--class",
            "Rogue",
            "--level",
            "3",
            "--fcb",
            "rogue:talent=1/6",
            "--fcb",
            "rogue:talent=1/6",
            "--fcb",
            "rogue:talent=1/6",
            "--out",
            &rogue_arg,
        ],
    );
    let saved_lvl3 = read_json_file(&rogue_save);
    assert_eq!(saved_lvl3["schema"], 3);
    let fcb_arr = match saved_lvl3["character"]["fcb_choices"].as_array() {
        Some(a) => a,
        None => panic!("expected fcb_choices array in SAVE_SCHEMA=3 envelope"),
    };
    assert_eq!(fcb_arr.len(), 3);
    assert_eq!(fcb_arr[0]["slope"]["numerator"], 1);
    assert_eq!(fcb_arr[0]["slope"]["denominator"], 6);

    // 2. Level up through levels 4, 5, 6 with --fcb rogue:talent=1/6; preview at level 6 reports 6/6 = +1 Bonus Slot.
    for _ in 4..=5u32 {
        let _ = run_pcgen_ok(
            &root,
            &[
                "level-up",
                &rogue_arg,
                "--rule-profile",
                "pf1_core",
                "--class",
                "Rogue",
                "--fcb",
                "rogue:talent=1/6",
                "--out",
                &rogue_arg,
            ],
        );
    }
    let preview_lvl6 = match pcgen()
        .current_dir(&root)
        .args([
            "level-up",
            &rogue_arg,
            "--rule-profile",
            "pf1_core",
            "--class",
            "Rogue",
            "--fcb",
            "rogue:talent=1/6",
            "--preview",
        ])
        .output()
    {
        Ok(o) => o,
        Err(err) => panic!("spawn level-up --preview failed: {err}"),
    };
    assert!(
        preview_lvl6.status.success(),
        "level-up --preview failed: {}",
        String::from_utf8_lossy(&preview_lvl6.stderr)
    );
    let preview_stderr = String::from_utf8_lossy(&preview_lvl6.stderr);
    assert!(
        preview_stderr.contains("6/6 = +1 Bonus Slot"),
        "expected 6/6 = +1 Bonus Slot in preview stderr, got: {preview_stderr}"
    );
    let _snap: Value = match serde_json::from_slice(&preview_lvl6.stdout) {
        Ok(v) => v,
        Err(err) => panic!("preview stdout must remain valid JSON: {err}"),
    };

    // 3. D&D 3.5e profile rejects PF1 --fcb selections cleanly.
    let bad_dnd35 = match pcgen()
        .current_dir(&root)
        .args([
            "create",
            "--rule-profile",
            "wotc_official",
            "--name",
            "Bad35",
            "--race",
            "Human",
            "--class",
            "Fighter",
            "--level",
            "1",
            "--fcb",
            "fighter:hp",
        ])
        .output()
    {
        Ok(o) => o,
        Err(err) => panic!("spawn dnd35 fcb check failed: {err}"),
    };
    assert!(!bad_dnd35.status.success());
}

#[test]
fn cli_level_up_preview_archetype_slot_tree_conflict_and_fcb_shorthands() {
    let root = workspace_root();
    let tmp = TempDirGuard::new("cli-pf1-arch");
    let fighter_save = tmp.path().join("valeros_pf1.json");
    let fighter_arg = fighter_save.to_string_lossy().into_owned();

    let _ = run_pcgen_ok(
        &root,
        &[
            "create",
            "--rule-profile",
            "pf1_core",
            "--name",
            "Valeros",
            "--race",
            "Human",
            "--class",
            "Fighter",
            "--level",
            "2",
            "--archetype",
            "Two-Handed Fighter",
            "--fcb",
            "fighter:hp",
            "--fcb",
            "fighter:skill",
            "--out",
            &fighter_arg,
        ],
    );
    let saved_fighter = read_json_file(&fighter_save);
    assert_eq!(
        saved_fighter["character"]["fcb_choices"][0]["option_id"],
        "hp"
    );
    assert_eq!(
        saved_fighter["character"]["fcb_choices"][1]["option_id"],
        "skill_point"
    );

    // SlotTree ⊗ archetype conflict preview rejects Two-Handed Fighter ⊗ Tower Shield Specialist
    // WITHOUT mutating the saved character on disk.
    let before_bytes = match std::fs::read(&fighter_save) {
        Ok(b) => b,
        Err(err) => panic!("read fighter save before preview failed: {err}"),
    };
    let conflict_preview = match pcgen()
        .current_dir(&root)
        .args([
            "level-up",
            &fighter_arg,
            "--rule-profile",
            "pf1_core",
            "--class",
            "Fighter",
            "--archetype",
            "Tower Shield Specialist",
            "--preview",
        ])
        .output()
    {
        Ok(o) => o,
        Err(err) => panic!("spawn archetype conflict preview failed: {err}"),
    };
    assert!(!conflict_preview.status.success());
    let conflict_stderr = String::from_utf8_lossy(&conflict_preview.stderr);
    assert!(
        conflict_stderr.contains("bravery")
            && conflict_stderr.contains("Two-Handed Fighter")
            && conflict_stderr.contains("Tower Shield Specialist"),
        "expected Bravery collision path & both archetype names, got: {conflict_stderr}"
    );
    let after_bytes = match std::fs::read(&fighter_save) {
        Ok(b) => b,
        Err(err) => panic!("read fighter save after preview failed: {err}"),
    };
    assert_eq!(
        before_bytes, after_bytes,
        "conflicting --preview must never mutate save file"
    );
}

#[test]
fn cli_migrate_save_and_boundary_evaluate_upgrade_legacy_schema_2_saves() {
    let root = workspace_root();
    let tmp = TempDirGuard::new("cli-migrate-save");
    let legacy_path = tmp.path().join("legacy_cleric.json");
    let migrated_path = tmp.path().join("migrated_cleric.json");
    let legacy_payload = serde_json::json!({
        "schema": 2,
        "application_version": "0.1.0",
        "rules_fingerprint": "fnv1a64:legacycli",
        "data_ref": null,
        "pcc": null,
        "character": {
            "id": "legacy-cleric",
            "name": "Legacy Cleric",
            "race_id": "Human",
            "campaign": "35e",
            "alignment": "LG",
            "stats": { "STR": 14, "DEX": 10, "CON": 12, "INT": 10, "WIS": 16, "CHA": 12 },
            "advancement": [
                {
                    "character_level": 1,
                    "lanes": [{ "lane_id": "primary", "class_id": "Cleric", "class_level": 1, "hit_points_gained": 8 }]
                }
            ],
            "class_play": {
                "air_spent": 2
            }
        }
    });
    let encoded = match serde_json::to_vec_pretty(&legacy_payload) {
        Ok(b) => b,
        Err(err) => panic!("serialize legacy payload failed: {err}"),
    };
    if let Err(err) = std::fs::write(&legacy_path, encoded) {
        panic!("write legacy save failed: {err}");
    }

    // 1. `pcgen evaluate` loads legacy schema 2 cleanly at the CLI boundary.
    let eval_out = match pcgen()
        .current_dir(&root)
        .args([
            "evaluate",
            legacy_path.to_string_lossy().as_ref(),
            "--format",
            "json",
        ])
        .output()
    {
        Ok(o) => o,
        Err(err) => panic!("spawn pcgen evaluate failed: {err}"),
    };
    assert!(
        eval_out.status.success(),
        "evaluate on legacy schema 2 failed: {}",
        String::from_utf8_lossy(&eval_out.stderr)
    );
    let eval_snap: Value = match serde_json::from_slice(&eval_out.stdout) {
        Ok(v) => v,
        Err(err) => panic!("parse evaluate snapshot failed: {err}"),
    };
    assert_eq!(eval_snap["validity"]["status"], "available");

    // 2. `pcgen migrate-save --in ... --out ... --json` upgrades schema 2 + retired key to clean schema 3.
    let mig_out = match pcgen()
        .current_dir(&root)
        .args([
            "migrate-save",
            "--in",
            legacy_path.to_string_lossy().as_ref(),
            "--out",
            migrated_path.to_string_lossy().as_ref(),
            "--json",
        ])
        .output()
    {
        Ok(o) => o,
        Err(err) => panic!("spawn pcgen migrate-save failed: {err}"),
    };
    assert!(
        mig_out.status.success(),
        "migrate-save failed: {}",
        String::from_utf8_lossy(&mig_out.stderr)
    );
    let mig_summary: Value = match serde_json::from_slice(&mig_out.stdout) {
        Ok(v) => v,
        Err(err) => panic!("parse migrate-save summary failed: {err}"),
    };
    assert_eq!(mig_summary["target"], "file");
    assert_eq!(mig_summary["wrote"], serde_json::json!(true));
    assert_eq!(
        mig_summary["reports"][0]["from_schema"],
        serde_json::json!(2)
    );
    assert_eq!(mig_summary["reports"][0]["to_schema"], serde_json::json!(3));

    let migrated_json = read_json_file(&migrated_path);
    assert_eq!(migrated_json["schema"], serde_json::json!(3));
    assert!(migrated_json["character"]["class_play"]
        .as_object()
        .is_some_and(|cp| !cp.contains_key("air_spent")));
}

#[test]
fn cli_list_races_groups_families_and_isolates_monsters_by_default() {
    let root = workspace_root();

    // 1. Default playable species tree isolates MonsterAgeTier and PrebakedTemplate.
    let playable_json_bytes = run_pcgen_ok(
        &root,
        &[
            "list-races",
            "--rule-profile",
            "wotc_canonical_35e",
            "--format",
            "json",
        ],
    );
    let playable: Value = match serde_json::from_slice(&playable_json_bytes) {
        Ok(v) => v,
        Err(err) => panic!("parse list-races json failed: {err}"),
    };
    assert_eq!(playable["include_monsters"], serde_json::json!(false));
    assert!(playable["monster_age_tier_count"].as_u64().unwrap_or(0) >= 100);
    assert!(playable["prebaked_template_count"].as_u64().unwrap_or(0) >= 10);
    assert_eq!(
        playable["non_playable_families"]
            .as_array()
            .map(Vec::len)
            .unwrap_or(99),
        0
    );
    let playable_families = match playable["playable_families"].as_array() {
        Some(a) => a,
        None => panic!("expected playable_families array"),
    };
    assert!(playable_families
        .iter()
        .any(|group| group["family"] == "Elf"));
    for group in playable_families {
        if let Some(base) = group["base"].as_object() {
            assert_ne!(base["branch_axis"], "monster_age_tier");
            assert_ne!(base["branch_axis"], "prebaked_template");
        }
        if let Some(branches) = group["branches"].as_array() {
            for branch in branches {
                assert_ne!(branch["branch_axis"], "monster_age_tier");
                assert_ne!(branch["branch_axis"], "prebaked_template");
            }
        }
    }

    // 2. `--include-monsters` surfaces MonsterAgeTier and PrebakedTemplate in text & JSON.
    let monsters_text_bytes = run_pcgen_ok(
        &root,
        &[
            "list-races",
            "--rule-profile",
            "wotc_canonical_35e",
            "--include-monsters",
        ],
    );
    let monsters_text = String::from_utf8_lossy(&monsters_text_bytes);
    assert!(monsters_text.contains("[family] Elf"));
    assert!(monsters_text.contains("non_playable_and_monsters:"));
    assert!(monsters_text.contains("[monster_age_tier]"));
    assert!(monsters_text.contains("[prebaked_template]"));
    assert!(monsters_text.contains("[advanced_variant]"));
    assert!(monsters_text.contains("Black Dragon [true_dragon: 12 tiers, Wyrmling..Great Wyrm]"));
    assert!(monsters_text.contains("Hydra [hydra_heads: 8 tiers, 5-Headed..12-Headed]"));
}

fn write_parametric_monster_fixture_book(dir: &Path) -> String {
    let book_path = dir.join("book.toml");
    let mod_path = dir.join("races.toml");
    let book_toml = r#"format = "gladius.book"
id = "monster_cli_fixture"
title = "Monster CLI Fixture"
publisher = "Test"
edition = "3.5e"
tier = "wotc_core"
stage = "rewritten"
ruleset = "dnd35"
includes = ["races.toml"]
"#;
    let mod_toml = r#"format = "gladius.module"

[[races]]
id = "Elf"
name = "Elf"
size = "M"
speed_feet = 30
playability = "playable"

[[races]]
id = "Greater Barghest"
name = "Greater Barghest"
species_family = "Barghest"
branch_axis = "advanced_variant"
size = "L"
speed_feet = 30
racial_hd = 9
racial_hit_die = 8
playability = "non_playable"

[[true_dragons]]
species_id = "dragon_black"
species_name = "Black Dragon"
id_prefix = "Dragon (Black "
subtypes = ["Water"]
speed_feet = 60
base_hd = 4
tiers = [
  { size = "T", playability = "playable", level_adjustment = 3 },
  { size = "S", playability = "playable", level_adjustment = 3 },
  { size = "M", playability = "playable", level_adjustment = 3 },
  { size = "M", playability = "playable", level_adjustment = 4 },
  { size = "L" },
  { size = "L" },
  { size = "H" },
  { size = "H" },
  { size = "H" },
  { size = "H" },
  { size = "G" },
  { size = "G" },
]

[[parametric_species]]
kind = "hydra"
species_id = "hydra"
min_heads = 5
max_heads = 12
"#;
    if let Err(err) = std::fs::write(&book_path, book_toml) {
        panic!("write fixture book failed: {err}");
    }
    if let Err(err) = std::fs::write(&mod_path, mod_toml) {
        panic!("write fixture races failed: {err}");
    }
    book_path.to_string_lossy().into_owned()
}

#[test]
fn cli_list_races_groups_parametric_progressions_and_labels_advanced_variants() {
    let root = workspace_root();
    let tmp = TempDirGuard::new("cli-parametric-races");
    let book_arg = write_parametric_monster_fixture_book(tmp.path());

    // 1. Default list-races stays strictly playable species only.
    let playable_json_bytes = run_pcgen_ok(
        &root,
        &[
            "list-races",
            "--rule-profile",
            &book_arg,
            "--format",
            "json",
        ],
    );
    let playable: Value = match serde_json::from_slice(&playable_json_bytes) {
        Ok(v) => v,
        Err(err) => panic!("parse default list-races json failed: {err}"),
    };
    assert_eq!(playable["playable_race_count"], serde_json::json!(1));
    assert_eq!(playable["monster_age_tier_count"], serde_json::json!(20));
    assert_eq!(playable["advanced_variant_count"], serde_json::json!(1));
    assert_eq!(
        playable["non_playable_families"].as_array().map(Vec::len),
        Some(0)
    );
    assert_eq!(
        playable["progression_groups"].as_array().map(Vec::len),
        Some(0)
    );

    let default_text = String::from_utf8_lossy(&run_pcgen_ok(
        &root,
        &["list-races", "--rule-profile", &book_arg],
    ))
    .into_owned();
    assert!(default_text.contains("[family] Elf"));
    assert!(!default_text.contains("Black Dragon [true_dragon"));
    assert!(!default_text.contains("Hydra [hydra_heads"));
    assert!(!default_text.contains("Greater Barghest"));

    // 2. `--include-monsters` groups parametric tiers cleanly and labels AdvancedVariant.
    let monster_text = String::from_utf8_lossy(&run_pcgen_ok(
        &root,
        &[
            "list-races",
            "--rule-profile",
            &book_arg,
            "--include-monsters",
        ],
    ))
    .into_owned();
    assert!(
        monster_text.contains("Black Dragon [true_dragon: 12 tiers, Wyrmling..Great Wyrm]"),
        "expected grouped Black Dragon summary, got:\n{monster_text}"
    );
    assert!(
        monster_text.contains("Hydra [hydra_heads: 8 tiers, 5-Headed..12-Headed]"),
        "expected grouped Hydra summary, got:\n{monster_text}"
    );
    assert!(
        monster_text.contains("Greater Barghest\t[advanced_variant]"),
        "expected advanced_variant label, got:\n{monster_text}"
    );

    let monster_json_bytes = run_pcgen_ok(
        &root,
        &[
            "list-races",
            "--rule-profile",
            &book_arg,
            "--include-monsters",
            "--format",
            "json",
        ],
    );
    let monster_json: Value = match serde_json::from_slice(&monster_json_bytes) {
        Ok(v) => v,
        Err(err) => panic!("parse monster list-races json failed: {err}"),
    };
    let groups = match monster_json["progression_groups"].as_array() {
        Some(arr) => arr,
        None => panic!("expected progression_groups array"),
    };
    assert_eq!(groups.len(), 2);
    assert_eq!(groups[0]["chassis"], "true_dragon");
    assert_eq!(groups[0]["species_id"], "dragon_black");
    assert_eq!(groups[0]["tier_count"], 12);
    assert_eq!(groups[0]["first_tier_label"], "Wyrmling");
    assert_eq!(groups[0]["last_tier_label"], "Great Wyrm");
    assert_eq!(groups[1]["chassis"], "hydra_heads");
    assert_eq!(groups[1]["species_id"], "hydra");
    assert_eq!(groups[1]["tier_count"], 8);
    assert_eq!(groups[1]["first_tier_label"], "5-Headed");
    assert_eq!(groups[1]["last_tier_label"], "12-Headed");
}

#[test]
fn cli_create_racial_traits_preview_conflict_rejection_and_schema3_save() {
    let root = workspace_root();
    let tmp = TempDirGuard::new("cli-ancestry-art");
    let art_save = tmp.path().join("valeros_art.json");
    let art_arg = art_save.to_string_lossy().into_owned();

    // 1. Compatible PF1 Human ARTs with --preview report SlotTree ⊗ stack & CreatureBody.
    let preview_ok = match pcgen()
        .current_dir(&root)
        .args([
            "create",
            "--rule-profile",
            "pf1_core",
            "--name",
            "Valeros",
            "--race",
            "Human",
            "--class",
            "Fighter",
            "--level",
            "1",
            "--racial-trait",
            "focused_study",
            "--racial-trait",
            "silver_tongued",
            "--preview",
        ])
        .output()
    {
        Ok(o) => o,
        Err(err) => panic!("spawn create --preview failed: {err}"),
    };
    assert!(
        preview_ok.status.success(),
        "create --preview failed: {}",
        String::from_utf8_lossy(&preview_ok.stderr)
    );
    let preview_stderr = String::from_utf8_lossy(&preview_ok.stderr);
    assert!(
        preview_stderr.contains("Focused Study")
            && preview_stderr.contains("Silver Tongued")
            && preview_stderr.contains("creature_body: Humanoid"),
        "expected ART stack & creature_body summary on stderr, got: {preview_stderr}"
    );

    // 2. Colliding PF1 Human ARTs fail closed with exact traits.skilled path.
    let conflict = match pcgen()
        .current_dir(&root)
        .args([
            "create",
            "--rule-profile",
            "pf1_core",
            "--name",
            "Bad Arts",
            "--race",
            "Human",
            "--class",
            "Fighter",
            "--level",
            "1",
            "--racial-trait",
            "heart_of_the_fields",
            "--racial-trait",
            "silver_tongued",
            "--preview",
        ])
        .output()
    {
        Ok(o) => o,
        Err(err) => panic!("spawn colliding ART create failed: {err}"),
    };
    assert!(!conflict.status.success());
    let conflict_stderr = String::from_utf8_lossy(&conflict.stderr);
    assert!(
        conflict_stderr.contains("traits.skilled"),
        "expected traits.skilled conflict on stderr, got: {conflict_stderr}"
    );

    // 3. Persist compatible ARTs into SAVE_SCHEMA = 3.
    let _ = run_pcgen_ok(
        &root,
        &[
            "create",
            "--rule-profile",
            "pf1_core",
            "--name",
            "Valeros",
            "--race",
            "Human",
            "--class",
            "Fighter",
            "--level",
            "1",
            "--racial-trait",
            "focused_study",
            "--racial-trait",
            "silver_tongued",
            "--out",
            &art_arg,
        ],
    );
    let saved_art = read_json_file(&art_save);
    assert_eq!(saved_art["schema"], serde_json::json!(3));
    assert_eq!(
        saved_art["character"]["racial_trait_patches"],
        serde_json::json!(["focused_study", "silver_tongued"])
    );
}

#[test]
fn cli_level_up_acquired_template_preview_and_schema3_persistence() {
    let root = workspace_root();
    let tmp = TempDirGuard::new("cli-acquired-template");
    let lich_save = tmp.path().join("szass.json");
    let lich_arg = lich_save.to_string_lossy().into_owned();

    // Create a level-10 Wizard in 3.5e and acquire Lich@11 via level-up + --preview.
    let _ = run_pcgen_ok(
        &root,
        &[
            "create",
            "--rule-profile",
            "wotc_canonical_35e",
            "--name",
            "Szass",
            "--race",
            "Human",
            "--class",
            "Wizard",
            "--level",
            "10",
            "--stat",
            "INT=18",
            "--stat",
            "CHA=16",
            "--out",
            &lich_arg,
        ],
    );
    let lich_preview = match pcgen()
        .current_dir(&root)
        .args([
            "level-up",
            &lich_arg,
            "--rule-profile",
            "wotc_canonical_35e",
            "--class",
            "Wizard",
            "--acquired-template",
            "Lich@11",
            "--preview",
        ])
        .output()
    {
        Ok(o) => o,
        Err(err) => panic!("spawn lich level-up --preview failed: {err}"),
    };
    assert!(
        lich_preview.status.success(),
        "lich level-up --preview failed: {}",
        String::from_utf8_lossy(&lich_preview.stderr)
    );
    let lich_stderr = String::from_utf8_lossy(&lich_preview.stderr);
    assert!(
        lich_stderr.contains("creature_body: Undead")
            && lich_stderr.contains("Augmented Humanoid")
            && lich_stderr.contains("nonabilities=[CON]"),
        "expected Undead Augmented Humanoid CON nonability on stderr, got: {lich_stderr}"
    );
    let _ = run_pcgen_ok(
        &root,
        &[
            "level-up",
            &lich_arg,
            "--rule-profile",
            "wotc_canonical_35e",
            "--class",
            "Wizard",
            "--acquired-template",
            "Lich@11",
            "--out",
            &lich_arg,
        ],
    );
    let saved_lich = read_json_file(&lich_save);
    assert_eq!(
        saved_lich["character"]["acquired_templates"],
        serde_json::json!([{ "template_id": "Lich", "acquired_at_level": 11 }])
    );
}

#[test]
fn cli_compare_lenses_renders_text_markdown_json_and_lens_files() {
    let root = workspace_root();
    let tmp = TempDirGuard::new("cli-compare-lenses");
    let chars_dir = tmp.path().join("chars");
    if let Err(err) = std::fs::create_dir_all(&chars_dir) {
        panic!("create chars dir failed: {err}");
    }

    let draft_path = chars_dir.join("hero_diff.json");
    let draft_json = serde_json::json!({
        "id": "hero_diff",
        "name": "Hero Diff",
        "race_id": "Human",
        "campaign": "35e",
        "alignment": "NG",
        "stats": {
            "STR": 16,
            "DEX": 14,
            "CON": 14,
            "INT": 12,
            "WIS": 12,
            "CHA": 10
        },
        "advancement": [
            { "character_level": 1, "lanes": [{ "lane_id": "primary", "class_id": "Fighter", "class_level": 1, "hit_points_gained": 10 }] },
            { "character_level": 2, "lanes": [{ "lane_id": "primary", "class_id": "Wizard", "class_level": 1, "hit_points_gained": 4 }] },
            { "character_level": 3, "lanes": [{ "lane_id": "primary", "class_id": "Fighter", "class_level": 2, "hit_points_gained": 6 }] },
            { "character_level": 4, "lanes": [{ "lane_id": "primary", "class_id": "Wizard", "class_level": 2, "hit_points_gained": 3 }] },
            { "character_level": 5, "lanes": [{ "lane_id": "primary", "class_id": "Wizard", "class_level": 3, "hit_points_gained": 3 }] }
        ]
    });
    let draft_text = match serde_json::to_string_pretty(&draft_json) {
        Ok(s) => s,
        Err(err) => panic!("serialize draft failed: {err}"),
    };
    if let Err(err) = std::fs::write(&draft_path, draft_text) {
        panic!("write draft failed: {err}");
    }

    let custom_lens_path = tmp.path().join("house_lens.json");
    let custom_lens = serde_json::json!({
        "id": "house_custom",
        "frame": {
            "skill_rank_model": "pf1_class_bonus",
            "favored_class": { "mode": "pf1_bonus", "allowed_count": 2 },
            "prc_save": "reduced_startup"
        },
        "horizon": {
            "skill_cut": "pf1_core",
            "feat_cadence": "every2_levels",
            "aggregation": "fractional_unified",
            "contest": "pf1_cmb_cmd",
            "crit_stack": "additive_d20_mult",
            "die_size_chart": "pf1_unified2015",
            "concentration": "caster_check",
            "dr_closure": "pf1_enhancement_closure"
        }
    });
    let custom_lens_text = match serde_json::to_string_pretty(&custom_lens) {
        Ok(s) => s,
        Err(err) => panic!("serialize custom lens failed: {err}"),
    };
    if let Err(err) = std::fs::write(&custom_lens_path, custom_lens_text) {
        panic!("write custom lens failed: {err}");
    }

    let chars_dir_arg = chars_dir.to_string_lossy().into_owned();
    let custom_lens_arg = custom_lens_path.to_string_lossy().into_owned();
    let toml_lens_arg = root
        .join("data/lenses/pf1_core.toml")
        .to_string_lossy()
        .into_owned();

    // JSON output via character ID + --characters-dir + --lens-file (JSON + TOML)
    let json_bytes = run_pcgen_ok(
        &root,
        &[
            "compare-lenses",
            "hero_diff",
            "--characters-dir",
            &chars_dir_arg,
            "--demo",
            "--lenses",
            "dnd35,pf1_core,pf1_unchained",
            "--lens-file",
            &custom_lens_arg,
            "--lens-file",
            &toml_lens_arg,
            "--format",
            "json",
        ],
    );
    let json_stdout = String::from_utf8_lossy(&json_bytes);
    let parsed: Value = match serde_json::from_str(&json_stdout) {
        Ok(v) => v,
        Err(err) => panic!("invalid compare-lenses JSON: {err}\n{json_stdout}"),
    };
    assert_eq!(parsed["character_name"], "Hero Diff");
    let cols = match parsed["columns"].as_array() {
        Some(a) => a,
        None => panic!("expected columns array in JSON output"),
    };
    assert_eq!(cols.len(), 4);
    assert_eq!(cols[0]["lens_id"], "dnd35");
    assert_eq!(cols[1]["lens_id"], "pf1_core");
    assert_eq!(cols[2]["lens_id"], "pf1_unchained");
    assert_eq!(cols[3]["lens_id"], "house_custom");
    assert_eq!(cols[0]["maneuver_label"], "Grapple");
    assert!(cols[0]["cmd"].is_null());
    assert_eq!(cols[1]["maneuver_label"], "CMB / CMD");
    assert!(cols[1]["cmd"].is_i64());

    // Markdown output
    let md_bytes = run_pcgen_ok(
        &root,
        &[
            "compare-lenses",
            "hero_diff",
            "--characters-dir",
            &chars_dir_arg,
            "--demo",
            "--format",
            "markdown",
            "--only-changes",
        ],
    );
    let md_stdout = String::from_utf8_lossy(&md_bytes);
    assert!(md_stdout.contains("# Lens Diff: Hero Diff"));
    assert!(md_stdout.contains("| Δ | Category | Metric |"));
    assert!(md_stdout.contains("CMB / CMD"));

    // Plain text output
    let txt_bytes = run_pcgen_ok(
        &root,
        &[
            "compare-lenses",
            "hero_diff",
            "--characters-dir",
            &chars_dir_arg,
            "--demo",
            "--format",
            "text",
        ],
    );
    let txt_stdout = String::from_utf8_lossy(&txt_bytes);
    assert!(txt_stdout.contains("Lens Diff: Hero Diff"));
    assert!(txt_stdout.contains("D&D 3.5e"));
    assert!(txt_stdout.contains("PF1 Core"));
    assert!(txt_stdout.contains("PF1 Unchained"));
}

#[test]
fn cli_compare_lenses_undead_lich_shows_pf1_cha_to_hp_and_fort_delta() {
    let root = workspace_root();
    let tmp = TempDirGuard::new("cli-compare-lenses-lich");
    let save_path = tmp.path().join("lich_cmp.json");
    let save_arg = save_path.to_string_lossy().into_owned();

    let _ = run_pcgen_ok(
        &root,
        &[
            "create",
            "--rule-profile",
            "wotc_canonical_35e",
            "--name",
            "Malakor",
            "--race",
            "Human",
            "--class",
            "Wizard",
            "--level",
            "5",
            "--stat",
            "INT=18",
            "--stat",
            "CHA=20",
            "--acquired-template",
            "Lich@5",
            "--out",
            &save_arg,
        ],
    );

    let json_bytes = run_pcgen_ok(
        &root,
        &[
            "compare-lenses",
            &save_arg,
            "--rule-profile",
            "wotc_canonical_35e",
            "--lenses",
            "dnd35,pf1_core,pf1_unchained",
            "--format",
            "json",
        ],
    );
    let json_stdout = String::from_utf8_lossy(&json_bytes);
    let parsed: Value = match serde_json::from_str(&json_stdout) {
        Ok(v) => v,
        Err(err) => panic!("invalid compare-lenses JSON: {err}\n{json_stdout}"),
    };
    let cols = match parsed["columns"].as_array() {
        Some(a) => a,
        None => panic!("expected columns array"),
    };
    assert_eq!(cols.len(), 3);
    let hp_35 = cols[0]["hp"].as_i64().unwrap_or(0);
    let hp_pf1 = cols[1]["hp"].as_i64().unwrap_or(0);
    let fort_35 = cols[0]["fort"].as_i64().unwrap_or(0);
    let fort_pf1 = cols[1]["fort"].as_i64().unwrap_or(0);
    assert!(
        hp_pf1 > hp_35,
        "expected PF1 CHA-to-HP ({hp_pf1}) > 3.5e 0-CON-HP ({hp_35})"
    );
    assert!(
        fort_pf1 > fort_35,
        "expected PF1 CHA-to-Fort ({fort_pf1}) > 3.5e 0-CON-Fort ({fort_35})"
    );
    let skill_count_pf1 = cols[1]["projected_skill_count"].as_u64().unwrap_or(0);
    let skill_count_unchained = cols[2]["projected_skill_count"].as_u64().unwrap_or(0);
    assert!(
        skill_count_pf1 > skill_count_unchained,
        "expected PF1 Core skill cut ({skill_count_pf1}) > PF1 Unchained ({skill_count_unchained})"
    );
}

#[test]
fn cli_import_foundry_d35e_pf1_and_live_exporter_roundtrip() {
    let root = workspace_root();
    let tmp = TempDirGuard::new("import-foundry");

    // 1. Hand-crafted PF1 actor JSON -> import-foundry -> SAVE_SCHEMA = 3 envelope
    let pf1_actor_path = tmp.path().join("valeros_pf1.json");
    let pf1_save_path = tmp.path().join("valeros_save.json");
    let pf1_actor = serde_json::json!({
        "_id": "pf1-valeros",
        "name": "Valeros",
        "type": "character",
        "_stats": { "systemId": "pf1" },
        "system": {
            "abilities": {
                "str": { "value": 16 },
                "dex": { "value": 15 },
                "con": { "value": 14 },
                "int": { "value": 10 },
                "wis": { "value": 12 },
                "cha": { "value": 11 }
            },
            "attributes": { "cmb": { "total": 4 }, "cmd": { "total": 16 } },
            "traits": { "size": "med" },
            "details": { "alignment": "ng", "deity": "Cayden Cailean" },
            "skills": { "clm": { "rank": 2 }, "per": { "rank": 2 } }
        },
        "items": [
            { "name": "Human", "type": "race", "system": {} },
            { "name": "Fighter", "type": "class", "system": { "level": 2 } },
            { "name": "Power Attack", "type": "feat", "system": { "subType": "feat" } },
            { "name": "Longsword", "type": "weapon", "system": { "equipped": true } }
        ]
    });
    if let Err(err) = std::fs::write(&pf1_actor_path, pf1_actor.to_string()) {
        panic!("failed to write pf1 fixture: {err}");
    }
    let pf1_actor_arg = pf1_actor_path.to_string_lossy().to_string();
    let pf1_save_arg = pf1_save_path.to_string_lossy().to_string();
    let pf1_stdout = run_pcgen_ok(
        &root,
        &[
            "import-foundry",
            &pf1_actor_arg,
            "--out",
            &pf1_save_arg,
            "--id",
            "valeros-cli",
        ],
    );
    let pf1_text = String::from_utf8_lossy(&pf1_stdout);
    assert!(pf1_text.contains("system: pf1"), "stdout={pf1_text}");
    assert!(pf1_text.contains("lens: pf1_core"), "stdout={pf1_text}");
    assert!(pf1_text.contains("schema: 3"), "stdout={pf1_text}");

    let saved_bytes = match std::fs::read(&pf1_save_path) {
        Ok(b) => b,
        Err(err) => panic!("failed to read saved pf1 envelope: {err}"),
    };
    let saved_json: Value = match serde_json::from_slice(&saved_bytes) {
        Ok(v) => v,
        Err(err) => panic!("invalid saved pf1 envelope JSON: {err}"),
    };
    assert_eq!(saved_json["schema"], 3);
    assert_eq!(saved_json["character"]["id"], "valeros-cli");
    assert_eq!(saved_json["character"]["active_lens_id"], "pf1_core");
    assert_eq!(saved_json["character"]["stats"]["STR"], 16);

    // 2. Live D35E export via `pcgen export --format foundry-vtt` -> `pcgen import-foundry` round-trip
    let d35e_origin_save = tmp.path().join("tordek_origin.json");
    let d35e_exported_foundry = tmp.path().join("tordek_foundry.json");
    let d35e_roundtrip_save = tmp.path().join("tordek_roundtrip.json");
    let d35e_origin_arg = d35e_origin_save.to_string_lossy().to_string();
    let d35e_foundry_arg = d35e_exported_foundry.to_string_lossy().to_string();
    let d35e_rt_arg = d35e_roundtrip_save.to_string_lossy().to_string();

    run_pcgen_ok(
        &root,
        &[
            "create",
            "--rule-profile",
            "wotc_official",
            "--name",
            "Tordek",
            "--race",
            "Dwarf",
            "--class",
            "Fighter",
            "--level",
            "3",
            "--stat",
            "STR=16",
            "--stat",
            "CON=16",
            "--ability",
            "FEAT=Power Attack",
            "--out",
            &d35e_origin_arg,
        ],
    );
    run_pcgen_ok(
        &root,
        &[
            "export",
            &d35e_origin_arg,
            "--rule-profile",
            "wotc_official",
            "--format",
            "foundry-vtt",
            "--out",
            &d35e_foundry_arg,
        ],
    );
    let d35e_stdout = run_pcgen_ok(
        &root,
        &[
            "import-foundry",
            &d35e_foundry_arg,
            "--out",
            &d35e_rt_arg,
            "--profile",
            "wotc_official",
        ],
    );
    let d35e_text = String::from_utf8_lossy(&d35e_stdout);
    assert!(d35e_text.contains("system: d35e"), "stdout={d35e_text}");
    assert!(d35e_text.contains("lens: dnd35"), "stdout={d35e_text}");
    let rt_bytes = match std::fs::read(&d35e_roundtrip_save) {
        Ok(b) => b,
        Err(err) => panic!("failed to read roundtrip save: {err}"),
    };
    let rt_json: Value = match serde_json::from_slice(&rt_bytes) {
        Ok(v) => v,
        Err(err) => panic!("invalid roundtrip JSON: {err}"),
    };
    assert_eq!(rt_json["schema"], 3);
    assert_eq!(rt_json["character"]["name"], "Tordek");
    assert_eq!(rt_json["character"]["race_id"], "Dwarf");
    assert_eq!(rt_json["character"]["active_lens_id"], "dnd35");
    assert_eq!(
        rt_json["character"]["advancement"].as_array().map(Vec::len),
        Some(3)
    );
}

fn create_seeded_play_brawler(root: &Path, save_path: &Path) -> String {
    let save_arg = save_path.to_string_lossy().to_string();
    run_pcgen_ok(
        root,
        &[
            "create",
            "--rule-profile",
            "pf1_core",
            "--name",
            "Krag",
            "--race",
            "Human",
            "--class",
            "Fighter",
            "--level",
            "6",
            "--stat",
            "STR=18",
            "--stat",
            "DEX=14",
            "--out",
            &save_arg,
        ],
    );
    let raw_bytes = match std::fs::read(save_path) {
        Ok(b) => b,
        Err(err) => panic!("failed to read brawler save: {err}"),
    };
    let mut env_val: Value = match serde_json::from_slice(&raw_bytes) {
        Ok(v) => v,
        Err(err) => panic!("invalid save JSON: {err}"),
    };
    env_val["character"]["encounter_ledger"] = serde_json::json!({
        "clock": { "round": 1, "turn_index": 0, "elapsed_seconds": 0, "active_actor": null, "next_lease_id": 1 },
        "pools": [
            [
                { "actor": "self", "pool_id": "martial_flexibility_uses" },
                { "capacity": 5, "spent": 3, "cadence": "daily" }
            ],
            [
                { "actor": "self", "pool_id": "panache" },
                { "capacity": 3, "spent": 2, "cadence": "encounter" }
            ]
        ]
    });
    env_val["character"]["decisions"] = serde_json::json!([
        {
            "slot_path": "features.shaman.primary_spirit",
            "acquired_at_level": 1,
            "cadence": "build_permanent",
            "binding": { "kind": "bound", "value": "life" },
            "unbound_policy": "required"
        },
        {
            "slot_path": "features.shaman.wandering_spirit",
            "acquired_at_level": 4,
            "cadence": "daily_rest",
            "binding": { "kind": "bound", "value": "lore" },
            "unbound_policy": "allow_unbound_no_op"
        }
    ]);
    if let Err(err) = std::fs::write(save_path, env_val.to_string()) {
        panic!("failed to update seeded save: {err}");
    }
    save_arg
}

#[test]
fn cli_play_wield_flex_and_aura() {
    let root = workspace_root();
    let tmp = TempDirGuard::new("play-wield-flex-aura");
    let save_path = tmp.path().join("brawler.json");
    let save_arg = create_seeded_play_brawler(&root, &save_path);

    let wield_out = run_pcgen_ok(
        &root,
        &[
            "play",
            "wield",
            &save_arg,
            "--weapon",
            "Longsword",
            "--topology",
            "two-handed",
        ],
    );
    let wield_text = String::from_utf8_lossy(&wield_out);
    assert!(
        wield_text.contains("two_hand_power_eligible=true"),
        "wield={wield_text}"
    );
    assert!(
        wield_text.contains("parry_eligible=true"),
        "wield={wield_text}"
    );

    let thrown_out = run_pcgen_ok(
        &root,
        &[
            "play",
            "wield",
            &save_arg,
            "--weapon",
            "Dagger",
            "--topology",
            "thrown",
        ],
    );
    let thrown_text = String::from_utf8_lossy(&thrown_out);
    assert!(
        thrown_text.contains("two_hand_power_eligible=false"),
        "thrown={thrown_text}"
    );
    assert!(
        thrown_text.contains("parry_eligible=false"),
        "thrown={thrown_text}"
    );

    let flex1 = run_pcgen_ok(
        &root,
        &[
            "play",
            "flex",
            &save_arg,
            "--acquire",
            "Power Attack",
            "--cap",
            "2",
        ],
    );
    assert!(String::from_utf8_lossy(&flex1).contains("lease:1"));

    let flex2 = run_pcgen_ok(&root, &["play", "flex", &save_arg, "--acquire", "Cleave"]);
    let flex2_text = String::from_utf8_lossy(&flex2);
    assert!(flex2_text.contains("lease:2"), "flex2={flex2_text}");
    assert!(flex2_text.contains("occupancy=2/2"), "flex2={flex2_text}");

    let flex3_err = pcgen()
        .current_dir(&root)
        .args(["play", "flex", &save_arg, "--acquire", "Improved Trip"])
        .output();
    match flex3_err {
        Ok(out) => assert!(
            !out.status.success(),
            "expected concurrency cap enforcement error, stdout={}",
            String::from_utf8_lossy(&out.stdout)
        ),
        Err(err) => panic!("failed to spawn pcgen play flex: {err}"),
    }

    let evict_out = run_pcgen_ok(&root, &["play", "flex", &save_arg, "--evict", "1"]);
    assert!(String::from_utf8_lossy(&evict_out).contains("evicted lease:1"));

    let aura_accept = run_pcgen_ok(
        &root,
        &[
            "play",
            "aura",
            &save_arg,
            "--ally",
            "valeros",
            "--consent",
            "accept",
        ],
    );
    assert!(String::from_utf8_lossy(&aura_accept).contains("AcceptExternal"));
    let aura_decline = run_pcgen_ok(
        &root,
        &[
            "play",
            "aura",
            &save_arg,
            "--ally",
            "merisiel",
            "--consent",
            "decline",
        ],
    );
    assert!(String::from_utf8_lossy(&aura_decline).contains("Decline"));
}

#[test]
fn cli_play_status_and_rest() {
    let root = workspace_root();
    let tmp = TempDirGuard::new("play-status-rest");
    let save_path = tmp.path().join("brawler.json");
    let save_arg = create_seeded_play_brawler(&root, &save_path);

    run_pcgen_ok(
        &root,
        &["play", "flex", &save_arg, "--acquire", "Power Attack"],
    );
    run_pcgen_ok(
        &root,
        &[
            "play",
            "aura",
            &save_arg,
            "--ally",
            "valeros",
            "--consent",
            "accept",
        ],
    );

    let status_out = run_pcgen_ok(&root, &["play", "status", &save_arg]);
    let status_text = String::from_utf8_lossy(&status_out);
    assert!(status_text.contains("lease:1"), "status={status_text}");
    assert!(status_text.contains("valeros"), "status={status_text}");
    assert!(
        status_text.contains("martial_flexibility_uses"),
        "status={status_text}"
    );
    assert!(
        status_text.contains("WieldTopology"),
        "status={status_text}"
    );

    let rest_enc = run_pcgen_ok(&root, &["play", "rest", &save_arg, "--kind", "encounter"]);
    assert!(
        String::from_utf8_lossy(&rest_enc).contains("expired_leases=1"),
        "rest_enc={}",
        String::from_utf8_lossy(&rest_enc)
    );
    let after_enc_bytes = match std::fs::read(&save_path) {
        Ok(b) => b,
        Err(err) => panic!("read after encounter rest: {err}"),
    };
    let after_enc: Value = match serde_json::from_slice(&after_enc_bytes) {
        Ok(v) => v,
        Err(err) => panic!("parse after encounter rest: {err}"),
    };
    assert_eq!(
        after_enc["character"]["decisions"][1]["binding"]["kind"], "bound",
        "DailyRest slot must stay bound across encounter rest"
    );

    let rest_daily = run_pcgen_ok(&root, &["play", "rest", &save_arg, "--kind", "daily"]);
    assert!(
        String::from_utf8_lossy(&rest_daily).contains("reset_daily_decisions=1"),
        "rest_daily={}",
        String::from_utf8_lossy(&rest_daily)
    );
    let after_daily_bytes = match std::fs::read(&save_path) {
        Ok(b) => b,
        Err(err) => panic!("read after daily rest: {err}"),
    };
    let after_daily: Value = match serde_json::from_slice(&after_daily_bytes) {
        Ok(v) => v,
        Err(err) => panic!("parse after daily rest: {err}"),
    };
    let decisions = match after_daily["character"]["decisions"].as_array() {
        Some(arr) => arr,
        None => panic!("expected decisions array preserved after daily rest: {after_daily}"),
    };
    assert_eq!(decisions.len(), 2, "slot definitions must be preserved");
    assert_eq!(decisions[0]["slot_path"], "features.shaman.primary_spirit");
    assert_eq!(decisions[0]["binding"]["kind"], "bound");
    assert_eq!(decisions[0]["binding"]["value"], "life");
    assert_eq!(
        decisions[1]["slot_path"],
        "features.shaman.wandering_spirit"
    );
    assert_eq!(
        decisions[1]["binding"]["kind"], "unbound_no_op",
        "DailyRest slot must transition to unbound_no_op: {after_daily}"
    );
}

#[test]
fn cli_batch_export_multi_character_directory_to_statblock_foundry_and_tex() {
    let root = workspace_root();
    let tmp = TempDirGuard::new("batch-export");
    let chars_dir = tmp.path().join("chars");
    let out_dir = tmp.path().join("exports");
    if let Err(err) = std::fs::create_dir_all(&chars_dir) {
        panic!("failed to create chars dir: {err}");
    }

    let hero1_path = chars_dir.join("hero_fighter.json");
    let hero2_path = chars_dir.join("hero_wizard.json");
    let hero1_arg = hero1_path.to_string_lossy().to_string();
    let hero2_arg = hero2_path.to_string_lossy().to_string();

    run_pcgen_ok(
        &root,
        &[
            "create",
            "--rule-profile",
            "wotc_official",
            "--name",
            "Regdar",
            "--race",
            "Human",
            "--class",
            "Fighter",
            "--level",
            "3",
            "--stat",
            "STR=16",
            "--out",
            &hero1_arg,
        ],
    );
    run_pcgen_ok(
        &root,
        &[
            "create",
            "--rule-profile",
            "wotc_official",
            "--name",
            "Mialee",
            "--race",
            "Elf",
            "--class",
            "Wizard",
            "--level",
            "3",
            "--stat",
            "INT=17",
            "--out",
            &hero2_arg,
        ],
    );

    let chars_arg = chars_dir.to_string_lossy().to_string();
    let out_arg = out_dir.to_string_lossy().to_string();
    let batch_out = run_pcgen_ok(
        &root,
        &[
            "batch-export",
            &chars_arg,
            "--out-dir",
            &out_arg,
            "--formats",
            "statblock,foundry-vtt,tex",
            "--profile",
            "wotc_official",
            "--theme",
            "ink-saver",
        ],
    );
    let batch_text = String::from_utf8_lossy(&batch_out);
    assert!(
        batch_text.contains("batch-exported 2 character(s)"),
        "batch_out={batch_text}"
    );
    assert!(batch_text.contains("6 file(s)"), "batch_out={batch_text}");

    let manifest_bytes = match std::fs::read(out_dir.join("manifest.json")) {
        Ok(b) => b,
        Err(err) => panic!("failed to read batch-export manifest.json: {err}"),
    };
    let manifest: Value = match serde_json::from_slice(&manifest_bytes) {
        Ok(v) => v,
        Err(err) => panic!("invalid manifest.json: {err}"),
    };
    assert_eq!(manifest["character_count"], 2);
    assert_eq!(manifest["exported_files"], 6);
    assert_eq!(manifest["theme"], "ink-saver");

    let chars_arr = match manifest["characters"].as_array() {
        Some(arr) => arr,
        None => panic!("expected characters array in manifest"),
    };
    assert_eq!(chars_arr.len(), 2);
    for entry in chars_arr {
        let files = match entry["files"].as_array() {
            Some(f) => f,
            None => panic!("expected files array for character entry"),
        };
        assert_eq!(files.len(), 3);
        for file_obj in files {
            let filename = file_obj["file"].as_str().unwrap_or("");
            let full = out_dir.join(filename);
            assert!(full.is_file(), "missing exported file {}", full.display());
            let content = match std::fs::read_to_string(&full) {
                Ok(c) => c,
                Err(err) => panic!("failed reading {}: {err}", full.display()),
            };
            assert!(!content.trim().is_empty(), "empty file {}", full.display());
            if filename.ends_with(".foundry.json") {
                let parsed: Value = match serde_json::from_str(&content) {
                    Ok(v) => v,
                    Err(err) => panic!("invalid foundry json {}: {err}", full.display()),
                };
                assert_eq!(parsed["type"], "character");
            } else if filename.ends_with(".tex") {
                assert!(
                    content.contains("\\documentclass"),
                    "expected valid LaTeX source in {}",
                    full.display()
                );
            }
        }
    }
}
