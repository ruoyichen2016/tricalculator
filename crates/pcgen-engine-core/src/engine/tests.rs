use super::evaluate::typed_bonuses::{
    ac_bonus_components, attack_bonus_targets, save_bonus_components, skill_bonus_components,
};
use super::movement::resolve_movement;
use super::stats::{parse_hit_die_rule, Adjustment, HitDieRule};
use super::*;
use crate::effects::TypedBonus;
use pcgen_core::magic::ClassMagic;
use pcgen_core::{CompiledEntity, EntityCategory, EntityId, EntityMetadata};

fn class_entity_with_magic(key: &str, name: &str, first_spell_level: u32) -> CompiledEntity {
    CompiledEntity {
        id: EntityId::new("35e", "test", "class", key),
        category: EntityCategory::Class,
        name: name.to_string(),
        type_tags: Vec::new(),
        effects: Vec::new(),
        requirements: Vec::new(),
        legacy_tags: Vec::new(),
        unsupported_tags: Vec::new(),
        source: "test".to_string(),
        ability_category: None,
        temporary_value: None,
        facts: BTreeMap::new(),
        traits: pcgen_core::CreatureTraits::default(),
        metadata: EntityMetadata {
            class_magic: Some(ClassMagic {
                first_spell_level,
                ..ClassMagic::default()
            }),
            ..EntityMetadata::default()
        },
    }
}

#[test]
fn engine_pack_access_and_once_lock_cache_lifecycle() {
    let (mut pack, _) = pcgen_ir::lower_records(Some("35e".into()), Vec::new(), &[]);
    pack.classes
        .insert("Fighter".into(), ClassDefinition::new("Fighter", "Fighter"));

    let engine = Engine::new(pack);
    assert!(engine.pack().classes.contains_key("Fighter"));
    assert!(engine.effect_index.get().is_none());
    assert!(format!("{engine:?}").contains("effect_index_initialized: false"));

    // Cloning before warming leaves both unwarmed and independently lazy.
    let unwarmed_clone = engine.clone();
    assert!(unwarmed_clone.effect_index.get().is_none());

    engine.warm_index();
    assert!(engine.effect_index.get().is_some());
    assert!(format!("{engine:?}").contains("effect_index_initialized: true"));

    let first_idx = Arc::clone(engine.effect_index());
    assert!(Arc::ptr_eq(&first_idx, engine.effect_index()));

    // Cloning after warming safely shares the immutable Arc<PackEffectIndex>.
    let warmed_clone = engine.clone();
    assert!(Arc::ptr_eq(&first_idx, warmed_clone.effect_index()));

    // with_progressions consumes self and resets the per-Engine cache cleanly.
    let mut custom_progressions = BTreeMap::new();
    custom_progressions.insert(
        "Fighter".to_string(),
        ClassProgress::from_class(warmed_clone.pack().classes.get("Fighter").unwrap()),
    );
    let with_prog = warmed_clone.with_progressions(custom_progressions);
    assert!(with_prog.effect_index.get().is_none());
    assert!(with_prog.pack().progressions.contains_key("Fighter"));
    assert!(!Arc::ptr_eq(&first_idx, with_prog.effect_index()));

    // into_pack recovers ownership; mutating and constructing a new Engine builds a fresh index.
    let mut mutated_pack = with_prog.into_pack();
    mutated_pack
        .classes
        .get_mut("Fighter")
        .unwrap()
        .type_tags
        .push("EngineProbeTag".into());
    let rebuilt = Engine::new(mutated_pack);
    let rebuilt_idx = rebuilt.effect_index();
    assert!(!Arc::ptr_eq(&first_idx, rebuilt_idx));
    assert!(rebuilt_idx
        .class_traits
        .get("Fighter")
        .is_some_and(|t| t.type_tags.iter().any(|tag| tag == "engineprobetag")));
    assert!(!engine
        .effect_index()
        .class_traits
        .get("Fighter")
        .is_some_and(|t| t.type_tags.iter().any(|tag| tag == "engineprobetag")));
}

#[test]
fn engine_class_magic_matches_standalone_class_magic_precedence() {
    let (mut pack, _) = pcgen_ir::lower_records(Some("35e".into()), Vec::new(), &[]);
    pack.entities = vec![
        class_entity_with_magic("base_key", "Test Class", 1),
        class_entity_with_magic("override_key", "Test Class", 2),
        class_entity_with_magic("spaced_class", "Spaced Display", 3),
    ];

    let engine = Engine::new(pack);
    for query in [
        "Test Class",
        "test class",
        "base_key",
        "override_key",
        "Spaced Class",
        "spaced_class",
        "Spaced Display",
        "Unknown",
    ] {
        let indexed = engine.class_magic(query).map(|m| m.first_spell_level);
        let standalone =
            crate::magic::class_magic(engine.pack(), query).map(|m| m.first_spell_level);
        let via_entity = engine
            .class_magic_entity(query)
            .and_then(|e| e.metadata.class_magic.as_ref())
            .map(|m| m.first_spell_level);
        assert_eq!(indexed, standalone, "mismatch for query `{query}`");
        assert_eq!(indexed, via_entity, "entity mismatch for query `{query}`");
    }
    assert_eq!(
        engine
            .class_magic("Test Class")
            .map(|m| m.first_spell_level),
        Some(2),
        "later entity with same display name must win"
    );
    assert_eq!(
        engine.class_magic("base_key").map(|m| m.first_spell_level),
        Some(1)
    );
    assert_eq!(
        engine
            .class_magic("Spaced Class")
            .map(|m| m.first_spell_level),
        Some(3)
    );
}

#[test]
fn engine_from_arc_pack_arc_clone_and_into_pack_ownership() {
    let (mut pack, _) = pcgen_ir::lower_records(Some("35e".into()), Vec::new(), &[]);
    pack.header.rules_fingerprint = "arc-zero-clone-probe".into();
    pack.classes
        .insert("Fighter".into(), ClassDefinition::new("Fighter", "Fighter"));

    let shared = Arc::new(pack);
    let original_fp_ptr = shared.header.rules_fingerprint.as_ptr();
    let engine = Engine::from_arc(Arc::clone(&shared));
    assert!(Arc::ptr_eq(&shared, &engine.pack_arc()));
    assert_eq!(Arc::strong_count(&shared), 2);

    // Clone shares the underlying Arc<CompiledRulePack> in O(1) without cloning the pack.
    let cloned = engine.clone();
    assert!(Arc::ptr_eq(&engine.pack_arc(), &cloned.pack_arc()));
    assert_eq!(Arc::strong_count(&shared), 3);

    // with_progressions on a shared Engine clones copy-on-write and leaves original untouched.
    let mut custom = BTreeMap::new();
    custom.insert(
        "Fighter".to_string(),
        ClassProgress::from_class(cloned.pack().classes.get("Fighter").unwrap()),
    );
    let with_prog = cloned.with_progressions(custom);
    assert!(!Arc::ptr_eq(&engine.pack_arc(), &with_prog.pack_arc()));
    assert!(with_prog.pack().progressions.contains_key("Fighter"));
    assert!(!engine.pack().progressions.contains_key("Fighter"));
    assert_eq!(Arc::strong_count(&shared), 2);

    // into_pack when shared clones via Arc::unwrap_or_clone and preserves the original Arc.
    let shared_copy = engine.clone();
    let mut mutated = shared_copy.into_pack();
    assert_ne!(mutated.header.rules_fingerprint.as_ptr(), original_fp_ptr);
    mutated.header.rules_fingerprint = "shared-cow-mutation".into();
    assert_eq!(
        engine.pack().header.rules_fingerprint,
        "arc-zero-clone-probe"
    );

    // into_pack when uniquely owned unwraps without cloning any heap buffer.
    drop(shared);
    assert_eq!(Arc::strong_count(&engine.pack), 1);
    let owned = engine.into_pack();
    assert_eq!(owned.header.rules_fingerprint.as_ptr(), original_fp_ptr);
    assert!(owned.classes.contains_key("Fighter"));
}

#[test]
fn typed_bonus_component_extractors_and_ac_stacking() {
    let bonuses = vec![
        TypedBonus {
            target: "AC".into(),
            value: 2,
            bonus_type: Some("NaturalArmor".into()),
            stack_key: None,
            source: None,
        },
        TypedBonus {
            target: "COMBAT.AC".into(),
            value: 4,
            bonus_type: Some("NaturalArmor".into()),
            stack_key: None,
            source: None,
        },
        TypedBonus {
            target: "AC".into(),
            value: 1,
            bonus_type: Some("Dodge".into()),
            stack_key: None,
            source: None,
        },
        TypedBonus {
            target: "AC".into(),
            value: 2,
            bonus_type: Some("Deflection".into()),
            stack_key: None,
            source: None,
        },
    ];
    // NaturalArmor(max=4) -> AC + Flat; Dodge(1) -> AC + Touch; Deflection(2) -> AC + Touch + Flat.
    assert_eq!(ac_bonus_components(&bonuses), (7, 3, 6));

    let save_bonus = TypedBonus {
        target: "SAVE.Fortitude,Reflex|Will".into(),
        value: 2,
        bonus_type: Some("Competence".into()),
        stack_key: None,
        source: None,
    };
    assert_eq!(
        save_bonus_components(&save_bonus),
        vec!["Fortitude", "Reflex", "Will"]
    );

    let skill_bonus = TypedBonus {
        target: "SKILL.Spot,Listen".into(),
        value: 3,
        bonus_type: None,
        stack_key: None,
        source: None,
    };
    assert_eq!(skill_bonus_components(&skill_bonus), vec!["Spot", "Listen"]);

    let attack_alias = TypedBonus {
        target: "COMBAT.TOHIT.MELEE".into(),
        value: 1,
        bonus_type: Some("Insight".into()),
        stack_key: None,
        source: None,
    };
    assert_eq!(attack_bonus_targets(&attack_alias), vec!["TOHIT.MELEE"]);
}

#[test]
fn hit_die_rules_and_move_clone_helpers() {
    assert_eq!(parse_hit_die_rule("d12"), Some(HitDieRule::Fixed(12)));
    assert_eq!(
        parse_hit_die_rule("d%up1|CLASS.TYPE=Monster"),
        Some(HitDieRule::Steps(1))
    );
    assert_eq!(parse_hit_die_rule("%Hdown2"), Some(HitDieRule::Steps(-2)));
    assert_eq!(
        parse_hit_die_rule("d%/8"),
        Some(HitDieRule::Adjust(Adjustment::Divide, 8))
    );
    assert_eq!(HitDieRule::Steps(1).apply(Some(8)), Some(10));
    assert_eq!(
        HitDieRule::Adjust(Adjustment::Divide, 8).apply(Some(8)),
        Some(1)
    );

    let base = BTreeMap::from([("walk".to_string(), 30)]);
    let moved = resolve_movement(&base, &["Walk,Fly,*2|Walk,Swim,*0.5".to_string()]);
    assert_eq!(moved.get("walk"), Some(&30));
    assert_eq!(moved.get("fly"), Some(&60));
    assert_eq!(moved.get("swim"), Some(&15));
}

#[test]
fn spell_save_context_applies_spellgrace_and_wu_jen_elemental_mastery() {
    let (mut pack, _) = pcgen_ir::lower_records(Some("35e".into()), Vec::new(), &[]);
    pack.classes.insert(
        "Spellthief".into(),
        ClassDefinition::new("Spellthief", "Spellthief"),
    );
    pack.classes
        .insert("Wu Jen".into(), ClassDefinition::new("Wu Jen", "Wu Jen"));

    let engine = Engine::new(pack);

    let spellthief_draft = CharacterDraft {
        id: "spellgrace-probe".into(),
        name: "Spellthief Probe".into(),
        advancement: (1..=11)
            .map(|lvl| pcgen_core::AdvancementFrame::single(lvl, "Spellthief", lvl, 6, 0))
            .collect(),
        ..Default::default()
    };

    let normal = engine.evaluate_class_spell_save_context(&spellthief_draft, false, false);
    let vs_spell = engine.evaluate_class_spell_save_context(&spellthief_draft, true, false);
    for save in ["Fortitude", "Reflex", "Will"] {
        assert_eq!(
            vs_spell.saves[save] - normal.saves[save],
            2,
            "11th-level Spellthief should gain +2 Spellgrace on {save} against spells"
        );
    }

    let wujen_draft = CharacterDraft {
        id: "wujen-probe".into(),
        name: "Wu Jen Probe".into(),
        advancement: (1..=6)
            .map(|lvl| pcgen_core::AdvancementFrame::single(lvl, "Wu Jen", lvl, 4, 0))
            .collect(),
        wu_jen_elemental_mastery: Some(pcgen_core::magic::WuJenElement::Fire),
        ..Default::default()
    };

    let base_wujen = engine.evaluate_class_spell_save_context(&wujen_draft, false, false);
    let mastery_wujen = engine.evaluate_class_spell_save_context(&wujen_draft, false, true);
    for save in ["Fortitude", "Reflex", "Will"] {
        assert_eq!(
            mastery_wujen.saves[save] - base_wujen.saves[save],
            2,
            "6th-level Wu Jen with elemental mastery should gain +2 competence on {save}"
        );
    }
}
