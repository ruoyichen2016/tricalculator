use pcgen_ir::lower_records;
use pcgen_test_support::record;

#[test]
fn spell_and_domain_effects_are_counted_executable() {
    let records = vec![
        record("SPELL", "Test Spell", &[("BONUS", "SPELLDC|Test Spell|1")]),
        record(
            "DOMAIN",
            "Test Domain",
            &[("BONUS", "CASTERLEVEL.Test Domain|1")],
        ),
    ];
    let (pack, report) = lower_records(
        Some("3e".to_string()),
        vec!["spell-effects".to_string()],
        &records,
    );
    assert_eq!(report.spell_effects, 2);
    assert!(pack.entities.iter().any(|entity| {
        matches!(entity.category, pcgen_core::EntityCategory::Spell) && !entity.effects.is_empty()
    }));
    assert!(pack.entities.iter().any(|entity| {
        matches!(entity.category, pcgen_core::EntityCategory::Domain) && !entity.effects.is_empty()
    }));
}
