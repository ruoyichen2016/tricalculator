use super::*;
use crate::draft::CharacterDraft;
use pcgen_core::progression::SaveKind;
use pcgen_core::Predicate;
use std::sync::Arc;

#[test]
fn the_old_base_save_predicate_still_evaluates() {
    // `PRECHECKBASE` used to lower to `BaseSave`.  Packs written then still
    // have to answer, so the variant is kept alongside `Check`.
    let mut state = EffectState::default();
    state.base_saves.insert(SaveKind::Will, 3);
    let draft = CharacterDraft::default();
    assert!(predicate_holds(
        Some(&Predicate::BaseSave {
            save: "Will".to_string(),
            min: 2,
        }),
        &draft,
        &state
    ));
    assert!(!predicate_holds(
        Some(&Predicate::BaseSave {
            save: "Will".to_string(),
            min: 4,
        }),
        &draft,
        &state
    ));
}

#[test]
fn pack_effect_index_never_returns_stale_data_across_clone_or_inplace_mutation() {
    let (mut pack_a, _) = pcgen_ir::lower_records(Some("35e".into()), Vec::new(), &[]);
    pack_a.classes.insert(
        "Fighter".into(),
        pcgen_core::domain::ClassDefinition::new("Fighter", "Fighter"),
    );

    let engine_a = crate::Engine::new(pack_a.clone());
    let first_idx = Arc::clone(engine_a.effect_index());
    assert!(Arc::ptr_eq(&first_idx, engine_a.effect_index()));

    // Cloning a warmed Engine shares the immutable Arc<PackEffectIndex>.
    let engine_a_clone = engine_a.clone();
    assert!(Arc::ptr_eq(&first_idx, engine_a_clone.effect_index()));

    // Extract pack, mutate class type_tags in-place without changing collection lengths
    // or first/last entity keys, and build a fresh Engine: must rebuild index cleanly.
    let mut pack_b = engine_a_clone.into_pack();
    if let Some(class_def) = pack_b.classes.get_mut("Fighter") {
        class_def.type_tags.push("ReloadProbeTag".to_string());
    }
    let engine_b = crate::Engine::new(pack_b);
    let idx_b = engine_b.effect_index();
    assert!(!Arc::ptr_eq(&first_idx, idx_b));
    assert!(idx_b
        .class_traits
        .values()
        .any(|t| t.type_tags.iter().any(|tag| tag == "reloadprobetag")));
    // Original engine_a remains completely unaffected.
    assert!(!engine_a
        .effect_index()
        .class_traits
        .values()
        .any(|t| t.type_tags.iter().any(|tag| tag == "reloadprobetag")));

    // Standalone apply_effects on a mutable CompiledRulePack also never sees stale data,
    // even when mutated in-place without changing collection lengths or entity keys.
    let draft = CharacterDraft::default();
    let before = apply_effects(&pack_a, &draft);
    assert!(!before
        .class_traits
        .values()
        .any(|t| t.type_tags.iter().any(|tag| tag == "inplacetag")));
    if let Some(class_def) = pack_a.classes.get_mut("Fighter") {
        class_def.type_tags.push("InPlaceTag".to_string());
    }
    let after = apply_effects(&pack_a, &draft);
    assert!(after
        .class_traits
        .values()
        .any(|t| t.type_tags.iter().any(|tag| tag == "inplacetag")));
}
