#[test]
fn rsrd_deities_and_domains_are_typed() {
    let Some(pack) = pcgen_test_support::rsrd_pack() else {
        return;
    };
    assert!(pack.deities.len() >= 2);
    assert!(pack.domains.len() >= 20);
    let healing = pack.domains.get("Healing").expect("Healing domain");
    assert!(healing
        .domain_spells
        .iter()
        .any(|spell| spell.name.contains("Cure Light Wounds")));
}
