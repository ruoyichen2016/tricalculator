/// Monster classes have no static BAB table; their progression comes from
/// `BONUS:COMBAT|BASEAB|classlevel()*3/4`.  `classlevel()` has *empty*
/// parentheses, which a naive regex misses — that bug zeroed monster BAB.
#[test]
fn monster_class_bab_formula_is_evaluated() {
    let Some(pack) = pcgen_test_support::rsrd_pack() else {
        return;
    };
    let giant = pack
        .progressions
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case("Giant"))
        .map(|(_, v)| v)
        .expect("Giant class should have a progression");

    // 3/4 progression: level 4 -> 3, level 8 -> 6.
    assert_eq!(giant.bab(4), 3, "Giant BAB at level 4");
    assert_eq!(giant.bab(8), 6, "Giant BAB at level 8");
    assert!(
        giant.base_attack_bonus.iter().any(|v| *v > 0),
        "Giant BAB table must not be all zeros"
    );
}
