use std::process::Command;

fn pcgen() -> Command {
    Command::new(env!("CARGO_BIN_EXE_pcgen"))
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
