use pcgen_import::{lower_records, patch_count};
use pcgen_test_support::record;

#[test]
fn lowering_preserves_identity_and_legacy_tags() {
    let mut rec = record("CLASS", "Fighter", &[("HD", "10"), ("UNKNOWN", "x")]);
    rec.raw = "Fighter\tHD:10\tUNKNOWN:x".to_string();
    let (pack, report) = lower_records(Some("3e".to_string()), vec!["test".to_string()], &[rec]);
    assert_eq!(pack.entities.len(), 1);
    assert_eq!(pack.entities[0].id.to_string(), "3e:test.pcc:class:fighter");
    assert_eq!(report.coverage.legacy_tags, 1);
    assert_eq!(patch_count(&[]), 0);
}

#[test]
fn lowers_simple_bonus_and_prevar_predicate() {
    let mut rec = record(
        "RACE",
        "Elf",
        &[
            ("BONUS", "STAT|DEX|2|TYPE=Racial|PREVARGTEQ:TestVar,1"),
            ("PREVARGTEQ", "TestVar,1"),
        ],
    );
    rec.raw =
        "Elf\tBONUS:STAT|DEX|2|TYPE=Racial|PREVARGTEQ:TestVar,1\tPREVARGTEQ:TestVar,1".to_string();
    let (pack, _) = lower_records(Some("3e".to_string()), vec!["test".to_string()], &[rec]);
    let entity = &pack.entities[0];
    assert_eq!(entity.effects.len(), 1);
    assert_eq!(entity.requirements.len(), 1);
    assert!(entity
        .effects
        .iter()
        .all(|effect| effect.source.source.contains("test.lst")));
}

#[test]
fn lowers_define_grants_choose_and_formula_bonus() {
    let mut rec = record(
        "RACE",
        "Test",
        &[
            ("DEFINE", "Foo|1"),
            ("BONUS", "VAR|Bar|(CL/2)"),
            ("ABILITY", "Feat|AUTOMATIC|Power Attack"),
            ("CHOOSE", "SKILL|Climb"),
            ("PRELEVEL", "3"),
        ],
    );
    rec.raw = "Test".to_string();
    let (pack, _) = lower_records(Some("3e".to_string()), vec!["test".to_string()], &[rec]);
    let entity = &pack.entities[0];
    assert_eq!(entity.effects.len(), 4);
    assert_eq!(entity.requirements.len(), 1);
    // `BONUS:VAR|Bar|(CL/2)` is a variable assignment, and its own action now:
    // the `VAR.` target prefix that used to mark it was PCGen syntax living in
    // the engine.  The expression is translated at this point, so `CL` is
    // already the owning class's level variable rather than a bare token.
    let variable = entity
        .effects
        .iter()
        .find_map(|effect| match &effect.action {
            pcgen_core::EffectAction::ModifyVariable {
                names, expression, ..
            } => Some((names.clone(), expression.clone())),
            _ => None,
        })
        .expect("a ModifyVariable effect");
    assert_eq!(variable.0, vec!["Bar".to_string()]);
    assert!(
        !variable.1.contains("CL") || variable.1.contains("ClassLevel_"),
        "the expression should be in the runtime vocabulary, got `{}`",
        variable.1
    );
    assert!(entity.effects.iter().any(|effect| matches!(
        effect.action,
        pcgen_core::EffectAction::DefineVariable { .. }
    )));
    assert!(entity
        .effects
        .iter()
        .any(|effect| matches!(effect.action, pcgen_core::EffectAction::Grant { .. })));
    assert!(entity
        .effects
        .iter()
        .any(|effect| matches!(effect.action, pcgen_core::EffectAction::Choose { .. })));
}
