use pcgen_import::compile_pcc;

#[test]
fn real_srd_typed_smoke() {
    let Some(path) =
        pcgen_test_support::testdata_path("data/3e/wizards_of_the_coast/srd/basics/srdbasic.pcc")
    else {
        eprintln!("skipping real SRD smoke: PCGen testdata not available");
        return;
    };
    let (pack, report) = compile_pcc(&path).expect("real SRD should compile");
    assert!(pack.races.len() >= 50);
    assert!(pack.classes.len() >= 40);
    assert!(pack.skills.len() >= 80);
    assert!(pack.spells.len() >= 300);
    assert!(pack.equipment.len() >= 300);
    assert!(pack.progressions.len() >= 40);
    assert!(report.coverage.lowered_effects > 2_000);
    assert!(report.coverage.unsupported_tags < 800);
    assert!(report.coverage.tag_occurrences > 10_000);
}

#[test]
fn real_rsrd_companion_rows_are_preserved() {
    let Some(pack) = pcgen_test_support::rsrd_pack() else {
        eprintln!("skipping companion row check: RSRD testdata not available");
        return;
    };
    let row_count: usize = pack.companion_mods.values().map(Vec::len).sum();
    assert!(
        row_count >= 100,
        "expected all FOLLOWER rows to be preserved, got {row_count}"
    );
    assert!(
        pack.companion_mods.len() >= 30,
        "expected grouped companion ids, got {}",
        pack.companion_mods.len()
    );
}
