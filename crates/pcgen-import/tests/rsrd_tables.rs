use pcgen_core::SaveKind;
use pcgen_import::compile_pcc;

#[test]
fn rsrd_class_tables_parse() {
    let Some(pack) = pcgen_test_support::rsrd_pack() else {
        eprintln!("skipping RSRD table test: RSRD testdata missing");
        return;
    };
    let fighter = pack.progressions.get("Fighter").expect("Fighter");
    assert_eq!(fighter.bab(4), 4);
    assert_eq!(fighter.save(4, SaveKind::Fortitude), 4);
    assert_eq!(fighter.save(4, SaveKind::Reflex), 1);

    let bard = pack.progressions.get("Bard").expect("Bard");
    assert_eq!(bard.bab(4), 3);
    assert_eq!(bard.save(4, SaveKind::Fortitude), 1);
    assert_eq!(bard.save(4, SaveKind::Reflex), 4);
    let bard_class = pack.classes.get("Bard").expect("Bard class");
    assert_eq!(
        bard_class.casting_type,
        pcgen_core::CastingType::Spontaneous
    );
    assert_eq!(bard_class.spell_slots.get(&1), Some(&vec![2]));
    assert_eq!(bard_class.spells_known.get(&1), Some(&vec![4]));
}

#[test]
fn killshot_real_campaign_compiles() {
    let Some(pcc) =
        pcgen_test_support::testdata_path("data/killshot/broken_ruler_games/killshot/killshot.pcc")
    else {
        eprintln!("skipping Killshot test: PCGen testdata missing");
        return;
    };
    let (pack, report) = compile_pcc(&pcc).expect("Killshot should compile");
    assert!(!pack.races.is_empty());
    assert!(!pack.classes.is_empty());
    assert!(!pack.equipment.is_empty());
    assert_eq!(report.error_diagnostics, 0);
}
