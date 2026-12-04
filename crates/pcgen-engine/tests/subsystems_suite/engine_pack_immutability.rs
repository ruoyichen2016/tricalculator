use pcgen_core::domain::{ClassDefinition, RaceDefinition};
use pcgen_core::magic::ClassMagic;
use pcgen_core::{
    AdvancementFrame, CompiledEntity, CompiledRulePack, CreatureTraits, Effect, EffectAction,
    EffectPhase, EntityCategory, EntityId, EntityMetadata, Provenance,
};
use pcgen_engine::{apply_effects, CharacterDraft, Engine};
use std::collections::BTreeMap;

fn make_entity(key: &str, name: &str, category: EntityCategory) -> CompiledEntity {
    CompiledEntity {
        id: EntityId::new("35e", "test", category.as_str(), key),
        category,
        name: name.to_string(),
        type_tags: Vec::new(),
        effects: Vec::new(),
        requirements: Vec::new(),
        legacy_tags: Vec::new(),
        unsupported_tags: Vec::new(),
        source: "engine_pack_immutability_test".to_string(),
        ability_category: None,
        temporary_value: None,
        facts: BTreeMap::new(),
        traits: CreatureTraits::default(),
        metadata: EntityMetadata::default(),
    }
}

fn three_entity_pack() -> CompiledRulePack {
    let (mut pack, _) = pcgen_ir::lower_records(Some("35e".into()), Vec::new(), &[]);
    pack.header.rules_fingerprint = "fixed-fingerprint".into();
    pack.races
        .insert("Human".into(), RaceDefinition::new("Human", "Human"));
    pack.classes
        .insert("Fighter".into(), ClassDefinition::new("Fighter", "Fighter"));

    let first = make_entity("Human", "Human", EntityCategory::Race);
    let middle = make_entity("Fighter", "Fighter", EntityCategory::Class);
    let last = make_entity("Sentinel", "Sentinel", EntityCategory::Feat);
    pack.entities = vec![first, middle, last];
    pack
}

fn fighter_draft() -> CharacterDraft {
    CharacterDraft {
        id: "probe".into(),
        name: "Probe".into(),
        race_id: "Human".into(),
        alignment: "TN".into(),
        stats: BTreeMap::from([
            ("STR".into(), 10),
            ("DEX".into(), 10),
            ("CON".into(), 10),
            ("INT".into(), 10),
            ("WIS".into(), 10),
            ("CHA".into(), 10),
        ]),
        advancement: vec![AdvancementFrame::single(1, "Fighter", 1, 10, 0)],
        ..Default::default()
    }
}

#[test]
fn engine_pack_accessor_into_pack_and_clone_index_consistency() {
    let pack = three_entity_pack();
    let engine = Engine::new(pack);

    assert_eq!(engine.pack().header.rules_fingerprint, "fixed-fingerprint");
    assert_eq!(engine.pack().entities.len(), 3);
    assert!(engine.class_magic_entity("Fighter").is_none());
    assert!(engine.classes_with_magic().is_empty());

    // Clone after warming shares immutable pack semantics.
    engine.warm_index();
    let cloned = engine.clone();
    assert_eq!(cloned.pack().entities.len(), 3);
    assert!(cloned.class_magic_entity("Fighter").is_none());

    // Mutate only the middle entity and class type_tags before constructing a new Engine.
    // All collection lengths, first/last entity keys, and rules_fingerprint stay identical.
    let mut mutated = cloned.into_pack();
    mutated.entities[1].metadata.class_magic = Some(ClassMagic {
        first_spell_level: 1,
        ..ClassMagic::default()
    });
    mutated.entities[1].traits.spell_resistance = Some("15".into());
    mutated.entities[1].effects.push(Effect {
        phase: EffectPhase::Class,
        condition: None,
        action: EffectAction::DefineVariable {
            name: "ProbeVar".into(),
            expression: "7".into(),
        },
        source: Provenance::new("test", "probe"),
    });
    mutated
        .classes
        .get_mut("Fighter")
        .unwrap()
        .type_tags
        .push("CustomProbe".into());

    let updated_engine = Engine::new(mutated);
    let draft = fighter_draft();

    // New engine sees every middle-entity / class update cleanly.
    assert!(updated_engine.class_magic_entity("Fighter").is_some());
    assert_eq!(updated_engine.classes_with_magic().len(), 1);
    let updated_effects = updated_engine.apply_effects(&draft);
    assert_eq!(updated_effects.variables.get("ProbeVar"), Some(&7));
    assert!(updated_effects
        .class_traits
        .get("Fighter")
        .is_some_and(|t| t.type_tags.iter().any(|tag| tag == "customprobe")));
    let updated_snap = updated_engine.evaluate(&draft);
    assert_eq!(updated_snap.spell_resistance, Some(15));

    // Original engine retains its immutable pack and index untouched.
    assert!(engine.class_magic_entity("Fighter").is_none());
    assert!(engine.classes_with_magic().is_empty());
    let orig_effects = engine.apply_effects(&draft);
    assert!(!orig_effects.variables.contains_key("ProbeVar"));
    let orig_snap = engine.evaluate(&draft);
    assert_eq!(orig_snap.spell_resistance, None);
}

#[test]
fn standalone_apply_effects_never_returns_stale_index_after_middle_mutation() {
    let mut pack = three_entity_pack();
    let draft = fighter_draft();

    let before = apply_effects(&pack, &draft);
    assert!(!before.variables.contains_key("MiddleVar"));
    assert!(!before
        .class_traits
        .get("Fighter")
        .is_some_and(|t| t.type_tags.iter().any(|tag| tag == "midtag")));

    // Mutate middle entity & class tags in-place with identical lengths and first/last keys.
    pack.entities[1].effects.push(Effect {
        phase: EffectPhase::Class,
        condition: None,
        action: EffectAction::DefineVariable {
            name: "MiddleVar".into(),
            expression: "42".into(),
        },
        source: Provenance::new("test", "probe"),
    });
    pack.classes
        .get_mut("Fighter")
        .unwrap()
        .type_tags
        .push("MidTag".into());

    let after = apply_effects(&pack, &draft);
    assert_eq!(after.variables.get("MiddleVar"), Some(&42));
    assert!(after
        .class_traits
        .get("Fighter")
        .is_some_and(|t| t.type_tags.iter().any(|tag| tag == "midtag")));
}

#[test]
fn engine_new_discards_preexisting_runtime_cache_on_pack() {
    let mut pack = three_entity_pack();
    // Pre-populate pack.runtime_cache with an arbitrary marker before mutating and passing to Engine::new.
    let marker = pack.get_or_build_runtime_cache(12345, |_| "stale-marker".to_string());
    assert_eq!(*marker, "stale-marker");

    pack.entities[1].metadata.class_magic = Some(ClassMagic {
        first_spell_level: 1,
        ..ClassMagic::default()
    });
    let engine = Engine::new(pack);
    assert!(engine.class_magic_entity("Fighter").is_some());
    // The pre-existing slot on engine.pack() was cleared at construction.
    let fresh = engine
        .pack()
        .get_or_build_runtime_cache(12345, |_| "fresh-marker".to_string());
    assert_eq!(*fresh, "fresh-marker");
}

#[test]
fn engine_from_arc_shares_pack_and_clone_is_o1() {
    let shared = std::sync::Arc::new(three_entity_pack());
    let engine = Engine::from_arc(std::sync::Arc::clone(&shared));

    assert!(std::sync::Arc::ptr_eq(&shared, &engine.pack_arc()));
    assert_eq!(std::sync::Arc::strong_count(&shared), 2);

    let cloned = engine.clone();
    assert!(std::sync::Arc::ptr_eq(&shared, &cloned.pack_arc()));
    assert!(std::sync::Arc::ptr_eq(
        &engine.pack_arc(),
        &cloned.pack_arc()
    ));
    assert_eq!(std::sync::Arc::strong_count(&shared), 3);

    // into_pack on a shared Engine clones copy-on-write and leaves siblings untouched.
    let mut extracted = cloned.into_pack();
    assert_eq!(std::sync::Arc::strong_count(&shared), 2);
    extracted.header.rules_fingerprint = "mutated-copy".into();
    assert_eq!(engine.pack().header.rules_fingerprint, "fixed-fingerprint");

    // Dropping the external Arc makes `engine` the sole owner; into_pack unwraps with zero clone.
    drop(shared);
    assert_eq!(std::sync::Arc::strong_count(&engine.pack_arc()), 2); // 1 in engine + 1 temp
    let unique_pack = engine.into_pack();
    assert_eq!(unique_pack.header.rules_fingerprint, "fixed-fingerprint");
    assert_eq!(unique_pack.entities.len(), 3);
}

#[test]
fn engine_from_arc_ignores_preexisting_runtime_cache_on_shared_pack() {
    let mut pack = three_entity_pack();
    let stale = pack.get_or_build_runtime_cache(99999, |_| "stale-shared-marker".to_string());
    assert_eq!(*stale, "stale-shared-marker");

    pack.entities[1].metadata.class_magic = Some(ClassMagic {
        first_spell_level: 1,
        ..ClassMagic::default()
    });
    pack.entities[1].effects.push(Effect {
        phase: EffectPhase::Class,
        condition: None,
        action: EffectAction::DefineVariable {
            name: "SharedArcVar".into(),
            expression: "19".into(),
        },
        source: Provenance::new("test", "from_arc"),
    });

    let shared = std::sync::Arc::new(pack);
    let engine = Engine::from_arc(std::sync::Arc::clone(&shared));
    assert!(std::sync::Arc::ptr_eq(&shared, &engine.pack_arc()));
    assert!(engine.class_magic_entity("Fighter").is_some());
    assert_eq!(
        engine
            .apply_effects(&fighter_draft())
            .variables
            .get("SharedArcVar"),
        Some(&19)
    );
}
