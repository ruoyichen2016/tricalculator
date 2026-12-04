use super::*;
use pcgen_import::lower_records;

fn sample_pack() -> CompiledRulePack {
    let (mut pack, _) = lower_records(Some("3e".to_string()), Vec::new(), &[]);
    pack.races.insert(
        "Human".to_string(),
        pcgen_core::domain::RaceDefinition::new("Human", "Human"),
    );
    pack.classes.insert(
        "Fighter".to_string(),
        pcgen_core::domain::ClassDefinition::new("Fighter", "Fighter"),
    );
    pack.classes.insert(
        "Wizard".to_string(),
        pcgen_core::domain::ClassDefinition::new("Wizard", "Wizard"),
    );
    // The skill rules need a progression: without one the class has no
    // class-skill list, so every skill counts as cross-class and the
    // half-rate cap applies (SRD "Skills Summary").
    for class_id in ["Fighter", "Wizard"] {
        // Fighter/Wizard both get 2 skill points per level, x4 at 1st.
        let progression = pcgen_core::domain::ClassProgression {
            class_skills: vec!["Climb".to_string()],
            first_level_skill_points: 8,
            skill_points_per_level: 2,
            skill_multiplier: 4,
            ..Default::default()
        };
        pack.progressions.insert(class_id.to_string(), progression);
    }
    let mut two_handed =
        pcgen_core::VariantDefinition::new("Two-Handed Fighter", "Two-Handed Fighter");
    two_handed.applies_to = Some("Fighter".to_string());
    two_handed.replaces = vec!["Bravery".to_string()];
    two_handed.grants = vec!["Shattering Strike".to_string()];
    pack.variants
        .insert("Two-Handed Fighter".to_string(), two_handed);
    let mut substitution =
        pcgen_core::VariantDefinition::new("Wizard Substitution ~ level 1", "Wizard Substitution");
    substitution.applies_to = Some("Wizard".to_string());
    substitution.grants = vec!["Alternate Arcane Bond".to_string()];
    pack.variants
        .insert("Wizard Substitution ~ level 1".to_string(), substitution);
    pack.skills.insert(
        "Climb".to_string(),
        pcgen_core::domain::SkillDefinition::new("Climb", "Climb"),
    );
    // Spellcraft is deliberately *not* on the class lists above, so it
    // exercises the cross-class half-rate and half-cap rules.
    pack.skills.insert(
        "Spellcraft".to_string(),
        pcgen_core::domain::SkillDefinition::new("Spellcraft", "Spellcraft"),
    );
    pack.skills.get_mut("Climb").unwrap().key_stat = Some("STR".into());
    pack.skills.get_mut("Spellcraft").unwrap().key_stat = Some("INT".into());
    pack.ability_categories.insert(
        "FEAT".to_string(),
        pcgen_core::AbilityCategoryDefinition {
            choice_restrictions: Default::default(),
            id: "FEAT".to_string(),
            name: "FEAT".to_string(),
            ..Default::default()
        },
    );
    let mut longsword = pcgen_core::domain::EquipmentDefinition::new("Longsword", "Longsword");
    longsword.cost_gp = 15.0;
    pack.equipment.insert("Longsword".to_string(), longsword);
    let mut magic_missile =
        pcgen_core::domain::SpellDefinition::new("Magic Missile", "Magic Missile");
    magic_missile.class_levels.insert("Fighter".to_string(), 1);
    pack.spells
        .insert("Magic Missile".to_string(), magic_missile);
    pack.templates.insert(
        "Celestial".to_string(),
        pcgen_core::domain::TemplateDefinition::new("Celestial", "Celestial"),
    );
    pack
}

#[test]
fn plain_level_up_continues_explicit_advancement() {
    let pack = sample_pack();
    let draft = create_draft(
        &pack,
        &CreateRequest {
            name: "Web Hero".into(),
            race: "Human".into(),
            advancement: vec![CreateAdvancementFrame {
                character_level: 1,
                lanes: vec![CreateAdvancementLane {
                    class: "Fighter".into(),
                    ..Default::default()
                }],
            }],
            ..Default::default()
        },
    )
    .unwrap();
    let preview = preview_level_up(
        &pack,
        &draft,
        &LevelUpRequest {
            class_id: "Fighter".into(),
            hp_gained: Some(6),
            ..Default::default()
        },
        None,
    )
    .unwrap();
    assert_eq!(draft.total_level(), 1);
    assert_eq!(preview.total_level(), 2);
    assert_eq!(preview.advancement.len(), 2);
    assert_eq!(preview.advancement[1].lanes[0].class_level, 2);
    let engine = pcgen_engine_core::Engine::new(pack);
    assert_eq!(
        engine.evaluate(&preview).hit_points,
        engine.evaluate(&draft).hit_points + 6
    );
}

#[test]
fn creates_level_three_fighter() {
    let pack = sample_pack();
    let request = CreateRequest {
        id: "hero".to_string(),
        name: "Hero".to_string(),
        race: "human".to_string(),
        class_id: "fighter".to_string(),
        level: 3,
        stats: BTreeMap::new(),
        point_buy_budget: Some(25),
        skills: [("climb".to_string(), 4.0)].into_iter().collect(),
        abilities: vec![("FEAT".to_string(), "Power Attack".to_string())],
        spells: Vec::new(),
        equipment: vec!["longsword".to_string()],
        ..CreateRequest::default()
    };
    let draft = create_draft(&pack, &request).unwrap();
    assert_eq!(draft.id, "hero");
    assert_eq!(draft.race_id, "Human");
    assert_eq!(draft.class_levels()[0].class_id, "Fighter");
    assert_eq!(draft.class_levels()[0].level, 3);
    assert_eq!(draft.skills.get("Climb"), Some(&4.0));
    assert_eq!(draft.equipment, vec!["Longsword".to_string()]);
}

/// SRD, "Skills Summary": "Your maximum rank in a class skill is your
/// character level + 3."
///
/// <https://www.d20srd.org/srd/skills/skillsSummary.htm>
#[test]
fn rejects_ranks_above_the_class_skill_cap() {
    let pack = sample_pack();
    let request = CreateRequest {
        id: "hero".to_string(),
        name: "Hero".to_string(),
        race: "human".to_string(),
        class_id: "fighter".to_string(),
        level: 1,
        stats: BTreeMap::new(),
        point_buy_budget: None,
        // Level 1 + 3 = 4 is the cap; 5 must be refused even though the
        // point budget would allow it.
        skills: [("climb".to_string(), 5.0)].into_iter().collect(),
        ..CreateRequest::default()
    };
    match create_draft(&pack, &request) {
        Err(BuilderError::SkillRankExceeded { max, .. }) => assert_eq!(max, 4.0),
        other => panic!("expected SkillRankExceeded, got {other:?}"),
    }
}

/// SRD, "Skills Summary": "Your maximum rank in a cross-class skill is
/// one-half of this number (do not round up or down)."
#[test]
fn cross_class_cap_is_half_the_class_skill_cap() {
    let pack = sample_pack();
    let request = CreateRequest {
        id: "hero".to_string(),
        name: "Hero".to_string(),
        race: "human".to_string(),
        class_id: "fighter".to_string(),
        level: 1,
        stats: BTreeMap::new(),
        point_buy_budget: None,
        // Spellcraft is not on the fixture's class list, so the cap is
        // (1 + 3) / 2 = 2.
        skills: [("spellcraft".to_string(), 2.5)].into_iter().collect(),
        ..CreateRequest::default()
    };
    match create_draft(&pack, &request) {
        Err(BuilderError::SkillRankExceeded { max, .. }) => assert_eq!(max, 2.0),
        other => panic!("expected SkillRankExceeded, got {other:?}"),
    }
}

/// SRD, "Skills Summary": "Each skill point you spend on a class skill gets
/// you 1 rank [...]. Each skill point you spend on a cross-class skill gets
/// your character ½ rank in that skill."
#[test]
fn cross_class_ranks_cost_two_points_each() {
    let pack = sample_pack();
    let fitting = CreateRequest {
        id: "hero".to_string(),
        name: "Hero".to_string(),
        race: "human".to_string(),
        class_id: "fighter".to_string(),
        level: 1,
        stats: BTreeMap::new(),
        point_buy_budget: None,
        skills: [("climb".to_string(), 4.0), ("spellcraft".to_string(), 2.0)]
            .into_iter()
            .collect(),
        ..CreateRequest::default()
    };
    let result = create_draft(&pack, &fitting);
    assert!(
        result.is_ok(),
        "4 class ranks + 2 cross-class ranks must fit the 8-point budget: {result:?}"
    );

    let over = CreateRequest {
        skills: [("climb".to_string(), 4.0), ("spellcraft".to_string(), 3.0)]
            .into_iter()
            .collect(),
        ..fitting
    };
    match create_draft(&pack, &over) {
        Err(BuilderError::SkillRankExceeded { max, .. }) => assert_eq!(max, 2.0),
        other => panic!("expected SkillRankExceeded, got {other:?}"),
    }
}

#[test]
fn validates_spell_class_list() {
    let pack = sample_pack();
    let ok = CreateRequest {
        name: "Hero".to_string(),
        race: "Human".to_string(),
        class_id: "Fighter".to_string(),
        level: 1,
        spells: vec![CreateSpell {
            name: "Magic Missile".to_string(),
            level: 0,
            times_memorized: 1,
            book: None,
        }],
        ..CreateRequest::default()
    };
    let draft = create_draft(&pack, &ok).unwrap();
    assert_eq!(draft.spells[0].level, 1);

    let mut other = sample_pack();
    let mut fireball = pcgen_core::domain::SpellDefinition::new("Fireball", "Fireball");
    fireball.class_levels.insert("Wizard".to_string(), 3);
    other.spells.insert("Fireball".to_string(), fireball);
    let bad = CreateRequest {
        name: "Hero".to_string(),
        race: "Human".to_string(),
        class_id: "Fighter".to_string(),
        level: 1,
        spells: vec![CreateSpell {
            name: "Fireball".to_string(),
            level: 0,
            times_memorized: 1,
            book: None,
        }],
        ..CreateRequest::default()
    };
    assert!(matches!(
        create_draft(&other, &bad),
        Err(BuilderError::SpellNotOnClassList(_, _))
    ));
}

#[test]
fn validates_equipment_budget() {
    let pack = sample_pack();
    let base = CreateRequest {
        name: "Hero".to_string(),
        race: "Human".to_string(),
        class_id: "Fighter".to_string(),
        level: 1,
        equipment: vec!["Longsword".to_string()],
        ..CreateRequest::default()
    };
    let mut over = base.clone();
    over.equipment_budget = Some(10.0);
    assert!(matches!(
        create_draft(&pack, &over),
        Err(BuilderError::EquipmentBudgetExceeded { .. })
    ));
    let mut ok = base;
    ok.equipment_budget = Some(20.0);
    assert!(create_draft(&pack, &ok).is_ok());
}

#[test]
fn starting_gold_matches_class_profile() {
    assert_eq!(starting_gold_for_class("Fighter"), 150.0);
    assert_eq!(starting_gold_for_class("wizard"), 75.0);
    assert_eq!(starting_gold_for_class("Cleric"), 125.0);
}

#[test]
fn rejects_unknown_race_and_skill() {
    let pack = sample_pack();
    let mut request = CreateRequest {
        name: "Hero".to_string(),
        race: "Elf".to_string(),
        class_id: "Fighter".to_string(),
        level: 1,
        ..CreateRequest::default()
    };
    assert!(matches!(
        create_draft(&pack, &request),
        Err(BuilderError::UnknownRace(_))
    ));
    request.race = "Human".to_string();
    request.skills.insert("Swim".to_string(), 1.0);
    assert!(matches!(
        create_draft(&pack, &request),
        Err(BuilderError::UnknownSkill(_))
    ));
}

#[test]
fn creates_per_level_multiclass() {
    let pack = sample_pack();
    let request = CreateRequest {
        name: "Multi".to_string(),
        race: "Human".to_string(),
        class_id: "Fighter".to_string(),
        level: 1,
        advancement: vec![
            CreateAdvancementFrame {
                character_level: 1,
                lanes: vec![CreateAdvancementLane {
                    class: "Fighter".to_string(),
                    hit_points_gained: None,
                    ..Default::default()
                }],
            },
            CreateAdvancementFrame {
                character_level: 2,
                lanes: vec![CreateAdvancementLane {
                    class: "Wizard".to_string(),
                    hit_points_gained: None,
                    ..Default::default()
                }],
            },
            CreateAdvancementFrame {
                character_level: 3,
                lanes: vec![CreateAdvancementLane {
                    class: "fighter".to_string(),
                    hit_points_gained: None,
                    ..Default::default()
                }],
            },
        ],
        ..CreateRequest::default()
    };
    let draft = create_draft(&pack, &request).unwrap();
    assert!(!draft.advancement.is_empty());
    assert_eq!(draft.advancement.len(), 3);
    assert_eq!(draft.total_level(), 3);
    assert_eq!(draft.advancement[0].lanes[0].class_id, "Fighter");
    assert_eq!(draft.advancement[0].lanes[0].class_level, 1);
    assert_eq!(draft.advancement[1].lanes[0].class_id, "Wizard");
    assert_eq!(draft.advancement[1].lanes[0].class_level, 1);
    assert_eq!(draft.advancement[2].lanes[0].class_id, "Fighter");
    assert_eq!(draft.advancement[2].lanes[0].class_level, 2);
}

#[test]
fn creates_gestalt_advancement() {
    let pack = sample_pack();
    let request = CreateRequest {
        name: "Gestalt".to_string(),
        race: "Human".to_string(),
        class_id: "Fighter".to_string(),
        level: 1,
        advancement: vec![
            CreateAdvancementFrame {
                character_level: 1,
                lanes: vec![
                    CreateAdvancementLane {
                        class: "Fighter".to_string(),
                        hit_points_gained: None,
                        ..Default::default()
                    },
                    CreateAdvancementLane {
                        class: "Wizard".to_string(),
                        hit_points_gained: None,
                        ..Default::default()
                    },
                ],
            },
            CreateAdvancementFrame {
                character_level: 2,
                lanes: vec![
                    CreateAdvancementLane {
                        class: "Fighter".to_string(),
                        hit_points_gained: None,
                        ..Default::default()
                    },
                    CreateAdvancementLane {
                        class: "Wizard".to_string(),
                        hit_points_gained: None,
                        ..Default::default()
                    },
                ],
            },
        ],
        ..CreateRequest::default()
    };
    let draft = create_draft(&pack, &request).unwrap();
    assert!(draft.is_gestalt());
    assert!(!draft.advancement.is_empty());
    assert_eq!(draft.advancement.len(), 2);
    assert_eq!(draft.advancement[0].lanes.len(), 2);
    assert_eq!(draft.total_level(), 2);
    assert_eq!(draft.advancement[1].lanes[0].class_level, 2);
    assert_eq!(draft.advancement[1].lanes[1].class_level, 2);
}

#[test]
fn creates_advancement_with_archetype_and_substitution() {
    let pack = sample_pack();
    let request = CreateRequest {
        name: "Variant Hero".to_string(),
        race: "Human".to_string(),
        class_id: "Fighter".to_string(),
        level: 2,
        advancement: vec![
            CreateAdvancementFrame {
                character_level: 1,
                lanes: vec![CreateAdvancementLane {
                    class: "Fighter".to_string(),
                    hit_points_gained: None,
                    archetype: Some("Two-Handed Fighter".to_string()),
                    substitution_level: None,
                    subclass: None,
                }],
            },
            CreateAdvancementFrame {
                character_level: 2,
                lanes: vec![CreateAdvancementLane {
                    class: "Wizard".to_string(),
                    hit_points_gained: None,
                    archetype: None,
                    substitution_level: Some("Wizard Substitution ~ level 1".to_string()),
                    subclass: None,
                }],
            },
        ],
        ..CreateRequest::default()
    };
    let draft = create_draft(&pack, &request).unwrap();
    assert_eq!(
        draft.advancement[0].lanes[0].archetype.as_deref(),
        Some("Two-Handed Fighter")
    );
    assert_eq!(
        draft.advancement[1].lanes[0].substitution_level.as_deref(),
        Some("Wizard Substitution ~ level 1")
    );
}

#[test]
fn rejects_substitution_level_for_wrong_class_level() {
    let pack = sample_pack();
    let request = CreateRequest {
        name: "Bad Sub".to_string(),
        race: "Human".to_string(),
        class_id: "Wizard".to_string(),
        level: 2,
        advancement: vec![
            CreateAdvancementFrame {
                character_level: 1,
                lanes: vec![CreateAdvancementLane {
                    class: "Wizard".to_string(),
                    hit_points_gained: None,
                    archetype: None,
                    substitution_level: None,
                    subclass: None,
                }],
            },
            CreateAdvancementFrame {
                character_level: 2,
                lanes: vec![CreateAdvancementLane {
                    class: "Wizard".to_string(),
                    hit_points_gained: None,
                    archetype: None,
                    substitution_level: Some("Wizard Substitution ~ level 1".to_string()),
                    subclass: None,
                }],
            },
        ],
        ..CreateRequest::default()
    };
    assert!(matches!(
        create_draft(&pack, &request),
        Err(BuilderError::InvalidSubstitutionLevel { .. })
    ));
}

#[test]
fn level_up_adds_class_level_and_skills() {
    let pack = sample_pack();
    let mut draft = create_draft(
        &pack,
        &CreateRequest {
            name: "Hero".to_string(),
            race: "Human".to_string(),
            class_id: "Fighter".to_string(),
            level: 1,
            ..CreateRequest::default()
        },
    )
    .unwrap();
    let request = LevelUpRequest {
        class_id: "Fighter".to_string(),
        hp_gained: Some(6),
        skills: [("Climb".to_string(), 2.0)].into_iter().collect(),
        ..LevelUpRequest::default()
    };
    level_up_draft(&pack, &mut draft, &request).unwrap();
    assert_eq!(draft.total_level(), 2);
    assert_eq!(
        draft.class_levels()[0].hit_points_by_level,
        vec![Some(5), Some(6)]
    );
    assert_eq!(draft.skills.get("Climb"), Some(&2.0));
}

#[test]
fn create_resolves_templates_by_name() {
    let pack = sample_pack();
    let draft = create_draft(
        &pack,
        &CreateRequest {
            name: "Hero".to_string(),
            race: "Human".to_string(),
            class_id: "Fighter".to_string(),
            level: 1,
            templates: vec!["celestial".to_string()],
            ..CreateRequest::default()
        },
    )
    .unwrap();
    assert_eq!(draft.templates, vec!["Celestial".to_string()]);
}

#[test]
fn level_up_appends_templates_without_duplicates() {
    let pack = sample_pack();
    let mut draft = create_draft(
        &pack,
        &CreateRequest {
            name: "Hero".to_string(),
            race: "Human".to_string(),
            class_id: "Fighter".to_string(),
            level: 1,
            ..CreateRequest::default()
        },
    )
    .unwrap();
    let request = LevelUpRequest {
        class_id: "Fighter".to_string(),
        templates: vec!["Celestial".to_string(), "celestial".to_string()],
        ..LevelUpRequest::default()
    };
    level_up_draft(&pack, &mut draft, &request).unwrap();
    assert_eq!(draft.templates, vec!["Celestial".to_string()]);
    assert_eq!(draft.total_level(), 2);
}

#[test]
fn level_up_applies_archetype_and_subclass() {
    let pack = sample_pack();
    let mut draft = create_draft(
        &pack,
        &CreateRequest {
            name: "Hero".to_string(),
            race: "Human".to_string(),
            class_id: "Fighter".to_string(),
            level: 1,
            ..CreateRequest::default()
        },
    )
    .unwrap();
    let request = LevelUpRequest {
        class_id: "Fighter".to_string(),
        archetype: Some("Two-Handed Fighter".to_string()),
        subclass: Some("Weapon Master".to_string()),
        hp_gained: Some(6),
        ..LevelUpRequest::default()
    };
    level_up_draft(&pack, &mut draft, &request).unwrap();
    assert_eq!(draft.advancement.len(), 2);
    let lane = &draft.advancement[1].lanes[0];
    assert_eq!(lane.class_id, "Fighter");
    assert_eq!(lane.class_level, 2);
    assert_eq!(lane.archetype.as_deref(), Some("Two-Handed Fighter"));
    assert_eq!(lane.subclass.as_deref(), Some("Weapon Master"));
    assert_eq!(draft.class_levels()[0].level, 2);
    assert_eq!(
        draft.class_subclasses.get("Fighter").map(String::as_str),
        Some("Weapon Master")
    );
}

#[test]
fn level_up_rejects_substitution_for_wrong_level() {
    let pack = sample_pack();
    let mut draft = create_draft(
        &pack,
        &CreateRequest {
            name: "Hero".to_string(),
            race: "Human".to_string(),
            class_id: "Wizard".to_string(),
            level: 1,
            ..CreateRequest::default()
        },
    )
    .unwrap();
    // The only substitution variant in the sample pack targets level 1,
    // but this level-up advances the Wizard to level 2.
    let request = LevelUpRequest {
        class_id: "Wizard".to_string(),
        substitution_level: Some("Wizard Substitution ~ level 1".to_string()),
        ..LevelUpRequest::default()
    };
    assert!(matches!(
        level_up_draft(&pack, &mut draft, &request),
        Err(BuilderError::InvalidSubstitutionLevel { .. })
    ));
}

#[test]
fn level_up_replace_templates_clears_existing() {
    let pack = sample_pack();
    let mut draft = create_draft(
        &pack,
        &CreateRequest {
            name: "Hero".to_string(),
            race: "Human".to_string(),
            class_id: "Fighter".to_string(),
            level: 1,
            templates: vec!["Celestial".to_string()],
            ..CreateRequest::default()
        },
    )
    .unwrap();
    assert_eq!(draft.templates, vec!["Celestial".to_string()]);
    let request = LevelUpRequest {
        class_id: "Fighter".to_string(),
        templates: Vec::new(),
        replace_templates: true,
        ..LevelUpRequest::default()
    };
    level_up_draft(&pack, &mut draft, &request).unwrap();
    assert!(draft.templates.is_empty());
}

#[test]
fn level_up_advances_two_lanes_in_one_level() {
    let pack = sample_pack();
    let mut draft = create_draft(
        &pack,
        &CreateRequest {
            name: "Gestalt".to_string(),
            race: "Human".to_string(),
            class_id: "Fighter".to_string(),
            level: 1,
            ..CreateRequest::default()
        },
    )
    .unwrap();
    let request = LevelUpRequest {
        class_id: "Fighter".to_string(),
        hp_gained: Some(6),
        lanes: vec![LevelUpLane {
            class_id: "Wizard".to_string(),
            hp_gained: Some(3),
            ..LevelUpLane::default()
        }],
        ..LevelUpRequest::default()
    };
    level_up_draft(&pack, &mut draft, &request).unwrap();
    // Two advanced classes still add only one character level.
    assert_eq!(draft.total_level(), 2);
    let fighter = draft
        .class_levels()
        .into_iter()
        .find(|entry| entry.class_id == "Fighter")
        .unwrap();
    let wizard = draft
        .class_levels()
        .into_iter()
        .find(|entry| entry.class_id == "Wizard")
        .unwrap();
    assert_eq!(fighter.level, 2);
    assert_eq!(wizard.level, 1);
}

#[test]
fn multi_lane_level_up_uses_single_frame() {
    let pack = sample_pack();
    let mut draft = create_draft(
        &pack,
        &CreateRequest {
            name: "Gestalt".to_string(),
            race: "Human".to_string(),
            class_id: "Fighter".to_string(),
            level: 1,
            ..CreateRequest::default()
        },
    )
    .unwrap();
    let request = LevelUpRequest {
        class_id: "Fighter".to_string(),
        hp_gained: Some(6),
        lanes: vec![LevelUpLane {
            class_id: "Wizard".to_string(),
            hp_gained: Some(3),
            substitution_level: Some("Wizard Substitution ~ level 1".to_string()),
            ..LevelUpLane::default()
        }],
        ..LevelUpRequest::default()
    };
    level_up_draft(&pack, &mut draft, &request).unwrap();
    assert_eq!(draft.advancement.len(), 2, "both lanes share the new frame");
    let frame = &draft.advancement[1];
    assert_eq!(frame.lanes.len(), 2);
    let wizard_lane = frame
        .lanes
        .iter()
        .find(|lane| lane.class_id == "Wizard")
        .unwrap();
    assert_eq!(
        wizard_lane.substitution_level.as_deref(),
        Some("Wizard Substitution ~ level 1")
    );
}

#[test]
fn multi_lane_lane_metadata_is_supported() {
    let pack = sample_pack();
    let mut draft = create_draft(
        &pack,
        &CreateRequest {
            name: "Gestalt".to_string(),
            race: "Human".to_string(),
            class_id: "Fighter".to_string(),
            level: 1,
            ..CreateRequest::default()
        },
    )
    .unwrap();
    let request = LevelUpRequest {
        class_id: "Fighter".to_string(),
        hp_gained: Some(6),
        archetype: Some("Two-Handed Fighter".to_string()),
        lanes: vec![LevelUpLane {
            class_id: "Wizard".to_string(),
            hp_gained: Some(3),
            subclass: Some("Evoker".to_string()),
            ..LevelUpLane::default()
        }],
        ..LevelUpRequest::default()
    };
    level_up_draft(&pack, &mut draft, &request).unwrap();
    let frame = &draft.advancement[1];
    let fighter_lane = frame
        .lanes
        .iter()
        .find(|lane| lane.class_id == "Fighter")
        .unwrap();
    let wizard_lane = frame
        .lanes
        .iter()
        .find(|lane| lane.class_id == "Wizard")
        .unwrap();
    assert_eq!(
        fighter_lane.archetype.as_deref(),
        Some("Two-Handed Fighter")
    );
    assert_eq!(wizard_lane.subclass.as_deref(), Some("Evoker"));
    assert_eq!(
        draft.class_subclasses.get("Wizard").map(String::as_str),
        Some("Evoker")
    );
}

#[test]
fn preview_level_up_does_not_mutate_source() {
    let pack = sample_pack();
    let draft = create_draft(
        &pack,
        &CreateRequest {
            name: "Hero".to_string(),
            race: "Human".to_string(),
            class_id: "Fighter".to_string(),
            level: 1,
            templates: vec!["Celestial".to_string()],
            ..CreateRequest::default()
        },
    )
    .unwrap();
    let request = LevelUpRequest {
        class_id: "Fighter".to_string(),
        templates: Vec::new(),
        replace_templates: true,
        ..LevelUpRequest::default()
    };
    let preview = preview_level_up(&pack, &draft, &request, None).unwrap();
    assert_eq!(preview.total_level(), 2);
    assert!(preview.templates.is_empty());
    // Source draft is untouched.
    assert_eq!(draft.total_level(), 1);
    assert_eq!(draft.templates, vec!["Celestial".to_string()]);
}

#[test]
fn level_up_rejects_unknown_template() {
    let pack = sample_pack();
    let mut draft = create_draft(
        &pack,
        &CreateRequest {
            name: "Hero".to_string(),
            race: "Human".to_string(),
            class_id: "Fighter".to_string(),
            level: 1,
            ..CreateRequest::default()
        },
    )
    .unwrap();
    let request = LevelUpRequest {
        class_id: "Fighter".to_string(),
        templates: vec!["NoSuchTemplate".to_string()],
        ..LevelUpRequest::default()
    };
    assert!(matches!(
        level_up_draft(&pack, &mut draft, &request),
        Err(BuilderError::UnknownTemplate(_))
    ));
}

#[test]
fn create_draft_with_engine_matches_create_draft_and_enforces_skill_budget() {
    let shared = std::sync::Arc::new(sample_pack());
    let engine = pcgen_engine_core::Engine::from_arc(std::sync::Arc::clone(&shared));
    engine.warm_index();

    let valid = CreateRequest {
        id: "arc-hero".to_string(),
        name: "Arc Hero".to_string(),
        race: "Human".to_string(),
        class_id: "Fighter".to_string(),
        level: 1,
        skills: [("Climb".to_string(), 4.0)].into_iter().collect(),
        ..CreateRequest::default()
    };
    let via_engine = create_draft_with_engine(&engine, &valid).unwrap();
    let via_pack = create_draft(&shared, &valid).unwrap();
    assert_eq!(via_engine, via_pack);
    assert!(std::sync::Arc::ptr_eq(&shared, &engine.pack_arc()));

    // Exceeding skill budget fails identically via create_draft_with_engine.
    let over_budget = CreateRequest {
        id: "arc-over".to_string(),
        name: "Arc Over".to_string(),
        race: "Human".to_string(),
        class_id: "Fighter".to_string(),
        level: 1,
        stats: [("INT".to_string(), 6)].into_iter().collect(),
        skills: [("Climb".to_string(), 4.0), ("Spellcraft".to_string(), 2.0)]
            .into_iter()
            .collect(),
        ..CreateRequest::default()
    };
    assert!(matches!(
        create_draft_with_engine(&engine, &over_budget),
        Err(BuilderError::SkillPointsExceeded { .. })
    ));
}
