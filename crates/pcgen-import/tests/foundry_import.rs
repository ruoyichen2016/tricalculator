//! Tests for the bidirectional Foundry VTT D35E & PF1 Actor JSON importer.

use pcgen_core::coords::LensId;
use pcgen_core::rule_lens::{ContestLens, RuleLens};
use pcgen_import::{import_foundry_actor_json, FoundrySystemKind, ImportError};
use serde_json::json;

#[test]
fn imports_handcrafted_foundry_pf1_actor_json_with_skills_items_and_lens() {
    let pf1_actor = json!({
        "_id": "pf1-valeros-001",
        "name": "Valeros",
        "type": "character",
        "_stats": {
            "systemId": "pf1",
            "systemVersion": "10.8"
        },
        "system": {
            "abilities": {
                "str": { "value": 18, "total": 18, "mod": 4 },
                "dex": { "value": 15, "total": 15, "mod": 2 },
                "con": { "value": 14, "total": 14, "mod": 2 },
                "int": { "value": 10, "total": 10, "mod": 0 },
                "wis": { "value": 12, "total": 12, "mod": 1 },
                "cha": { "value": 11, "total": 11, "mod": 0 }
            },
            "attributes": {
                "cmb": { "total": 7 },
                "cmd": { "total": 19 },
                "savingThrows": {
                    "fort": { "total": 5 },
                    "ref": { "total": 3 },
                    "will": { "total": 2 }
                }
            },
            "traits": {
                "size": "med"
            },
            "details": {
                "alignment": "ng",
                "deity": "Cayden Cailean"
            },
            "skills": {
                "clm": { "rank": 3 },
                "per": { "rank": 2 },
                "crf": {
                    "rank": 0,
                    "subSkills": {
                        "crf1": { "name": "Armor", "rank": 2 }
                    }
                }
            }
        },
        "items": [
            { "name": "Human", "type": "race", "system": {} },
            { "name": "Fighter", "type": "class", "system": { "level": 3, "hp": 26 } },
            { "name": "Power Attack", "type": "feat", "system": { "subType": "feat" } },
            { "name": "Weapon Focus", "type": "feat", "system": { "subType": "feat" } },
            { "name": "Longsword", "type": "weapon", "system": { "equipped": true, "held": "1h" } },
            { "name": "Short Sword", "type": "weapon", "system": { "equipped": true, "held": "oh" } },
            { "name": "Chainmail", "type": "equipment", "system": { "equipped": true } }
        ]
    });

    let bytes = serde_json::to_vec(&pf1_actor).ok().unwrap_or_default();
    let report = match import_foundry_actor_json(&bytes) {
        Ok(report) => report,
        Err(err) => panic!("expected valid PF1 actor import, got error: {err}"),
    };

    assert_eq!(report.detected_system, FoundrySystemKind::Pf1);
    assert!(
        report.warnings.is_empty(),
        "warnings: {:?}",
        report.warnings
    );

    let draft = &report.draft;
    assert_eq!(draft.id, "pf1-valeros-001");
    assert_eq!(draft.name, "Valeros");
    assert_eq!(draft.race_id, "Human");
    assert_eq!(draft.alignment, "NG");
    assert_eq!(draft.deity.as_deref(), Some("Cayden Cailean"));
    assert_eq!(
        draft.choices.get("foundry.size").map(String::as_str),
        Some("Medium")
    );
    assert_eq!(draft.stats.get("STR").copied(), Some(18));
    assert_eq!(draft.stats.get("DEX").copied(), Some(15));
    assert_eq!(draft.stats.get("CON").copied(), Some(14));
    assert_eq!(draft.stats.get("INT").copied(), Some(10));
    assert_eq!(draft.stats.get("WIS").copied(), Some(12));
    assert_eq!(draft.stats.get("CHA").copied(), Some(11));

    assert_eq!(draft.total_level(), 3);
    assert_eq!(draft.level_in_class("Fighter"), 3);
    assert_eq!(draft.skills.get("Climb").copied(), Some(3.0));
    assert_eq!(draft.skills.get("Perception").copied(), Some(2.0));
    assert_eq!(draft.skills.get("Craft (Armor)").copied(), Some(2.0));

    assert!(draft
        .abilities
        .contains(&("FEAT".to_string(), "Power Attack".to_string())));
    assert!(draft
        .abilities
        .contains(&("FEAT".to_string(), "Weapon Focus".to_string())));
    assert_eq!(
        draft.equipment,
        vec!["Longsword", "Short Sword", "Chainmail"]
    );
    assert_eq!(
        draft.equip_slots.get("longsword").map(String::as_str),
        Some("primary")
    );
    assert_eq!(
        draft.equip_slots.get("short sword").map(String::as_str),
        Some("secondary")
    );

    assert_eq!(draft.active_lens_id, Some(LensId::new("pf1_core")));
    assert_eq!(draft.horizon_lens, Some(RuleLens::pf1_core().horizon));
}

#[test]
fn imports_handcrafted_foundry_d35e_actor_json_with_spells_and_dnd35_lens() {
    let d35e_actor = json!({
        "_id": "d35e-mialee-001",
        "name": "Mialee",
        "type": "character",
        "system": {
            "abilities": {
                "str": { "value": 10 },
                "dex": { "value": 16 },
                "con": { "value": 12 },
                "int": { "value": 18 },
                "wis": { "value": 13 },
                "cha": { "value": 8 }
            },
            "saves": {
                "fort": { "total": 2 },
                "ref": { "total": 4 },
                "will": { "total": 5 }
            },
            "details": {
                "race": { "value": "Elf" },
                "alignment": { "value": "Neutral Good" },
                "deity": { "value": "Boccob" },
                "size": "med"
            },
            "skills": {
                "spl": { "rank": 8 },
                "con": { "rank": 8 },
                "kar": { "rank": 7 }
            }
        },
        "items": [
            { "name": "Wizard", "type": "class", "system": { "levels": 5 } },
            { "name": "Scribe Scroll", "type": "feat", "system": { "featType": "feat" } },
            { "name": "Spell Penetration", "type": "feat", "system": { "featType": "feat" } },
            {
                "name": "Fireball",
                "type": "spell",
                "system": {
                    "level": 3,
                    "source": "Wizard",
                    "spellbook": "primary",
                    "preparation": { "preparedAmount": 2 }
                }
            },
            { "name": "Quarterstaff", "type": "weapon", "system": { "equipped": true, "held": "2h" } }
        ]
    });

    let bytes = serde_json::to_vec(&d35e_actor).ok().unwrap_or_default();
    let report = match import_foundry_actor_json(&bytes) {
        Ok(report) => report,
        Err(err) => panic!("expected valid D35E actor import, got error: {err}"),
    };

    assert_eq!(report.detected_system, FoundrySystemKind::D35E);
    let draft = &report.draft;
    assert_eq!(draft.name, "Mialee");
    assert_eq!(draft.race_id, "Elf");
    assert_eq!(draft.alignment, "NG");
    assert_eq!(draft.deity.as_deref(), Some("Boccob"));
    assert_eq!(draft.stats.get("INT").copied(), Some(18));
    assert_eq!(draft.total_level(), 5);
    assert_eq!(draft.level_in_class("Wizard"), 5);
    assert_eq!(draft.skills.get("Spellcraft").copied(), Some(8.0));
    assert_eq!(draft.skills.get("Concentration").copied(), Some(8.0));
    assert_eq!(draft.skills.get("Knowledge (Arcana)").copied(), Some(7.0));
    assert_eq!(draft.spells.len(), 1);
    assert_eq!(draft.spells[0].name, "Fireball");
    assert_eq!(draft.spells[0].level, 3);
    assert_eq!(draft.spells[0].class_id.as_deref(), Some("Wizard"));
    assert_eq!(draft.spells[0].times_memorized, 2);
    assert_eq!(draft.spells[0].book.as_deref(), Some("primary"));
    assert_eq!(
        draft.equip_slots.get("quarterstaff").map(String::as_str),
        Some("two_hands")
    );
    assert_eq!(draft.active_lens_id, Some(LensId::new("dnd35")));
    assert_eq!(draft.horizon_lens, Some(RuleLens::dnd35().horizon));
}

#[test]
fn imports_pcgen_output_gladius_foundry_vtt_exports_honoring_rule_lens() {
    let gladius_pf1_unchained = json!({
        "name": "Seoni",
        "type": "character",
        "system": {
            "abilities": {
                "str": { "value": 8, "total": 8, "mod": -1 },
                "dex": { "value": 14, "total": 14, "mod": 2 },
                "con": { "value": 12, "total": 12, "mod": 1 },
                "int": { "value": 12, "total": 12, "mod": 1 },
                "wis": { "value": 10, "total": 10, "mod": 0 },
                "cha": { "value": 18, "total": 18, "mod": 4 }
            },
            "attributes": {
                "cmb": { "total": 1 },
                "cmd": { "total": 13 },
                "savingThrows": {
                    "fort": { "label": "Fortitude", "total": 2 },
                    "ref": { "label": "Reflex", "total": 3 },
                    "will": { "label": "Will", "total": 4 }
                }
            },
            "traits": { "size": "med" },
            "details": {
                "race": "Human",
                "level": { "value": 4 },
                "size": "med",
                "ruleLens": "pf1_unchained"
            },
            "skills": {
                "spl": { "label": "Spellcraft", "name": "Spellcraft", "mod": 8, "total": 8 }
            }
        },
        "items": [
            { "_id": "cls1", "name": "Sorcerer", "type": "class", "system": { "levels": 4 } },
            { "_id": "ft1", "name": "Eschew Materials", "type": "feat", "system": { "featType": "feat" } },
            { "_id": "sp1", "name": "Magic Missile", "type": "spell", "system": { "saveDc": 15, "preparation": { "preparedAmount": 1 }, "source": "Sorcerer" } },
            { "_id": "wp1", "name": "Dagger", "type": "weapon", "system": { "equipped": true } }
        ],
        "flags": {
            "gladius": {
                "schemaVersion": "1.0",
                "exporter": "pcgen-output/foundry-vtt-pf1",
                "system": "pf1",
                "ruleLens": "pf1_unchained",
                "draftId": "seoni-unchained"
            }
        }
    });

    let bytes = serde_json::to_vec(&gladius_pf1_unchained)
        .ok()
        .unwrap_or_default();
    let report = match import_foundry_actor_json(&bytes) {
        Ok(report) => report,
        Err(err) => panic!("expected Gladius PF1 export to import cleanly: {err}"),
    };

    assert_eq!(report.detected_system, FoundrySystemKind::Pf1);
    assert_eq!(report.draft.id, "seoni-unchained");
    assert_eq!(
        report.draft.active_lens_id,
        Some(LensId::new("pf1_unchained"))
    );
    assert_eq!(
        report.draft.horizon_lens,
        Some(RuleLens::pf1_unchained().horizon)
    );
    assert_eq!(
        report.draft.horizon_lens.as_ref().map(|h| h.contest),
        Some(ContestLens::Pf1CmbCmd)
    );
    assert_eq!(report.draft.total_level(), 4);
    assert_eq!(report.draft.level_in_class("Sorcerer"), 4);
    assert!(report.draft.equipment.contains(&"Dagger".to_string()));
    assert!(!report.warnings.is_empty());

    // Also verify snake_case `flags.gladius.rule_lens` override on D35E export
    let gladius_d35e = json!({
        "name": "Tordek",
        "type": "character",
        "system": {
            "abilities": {
                "str": { "value": 16 },
                "dex": { "value": 12 },
                "con": { "value": 16 },
                "int": { "value": 10 },
                "wis": { "value": 12 },
                "cha": { "value": 8 }
            },
            "details": { "race": "Dwarf", "size": "med" }
        },
        "items": [
            { "name": "Fighter", "type": "class", "system": { "levels": 2 } }
        ],
        "flags": {
            "gladius": {
                "exporter": "pcgen-output/foundry-vtt-d35e",
                "rule_lens": "dnd30",
                "draftId": "tordek-30"
            }
        }
    });
    let d35e_bytes = serde_json::to_vec(&gladius_d35e).ok().unwrap_or_default();
    let d35e_report = match import_foundry_actor_json(&d35e_bytes) {
        Ok(report) => report,
        Err(err) => panic!("expected Gladius D35E export to import cleanly: {err}"),
    };
    assert_eq!(d35e_report.detected_system, FoundrySystemKind::D35E);
    assert_eq!(d35e_report.draft.active_lens_id, Some(LensId::new("dnd30")));
    assert_eq!(
        d35e_report.draft.horizon_lens,
        Some(RuleLens::dnd30().horizon)
    );
}

#[test]
fn fails_closed_on_malformed_json_and_unsupported_actor_types() {
    let malformed = import_foundry_actor_json(b"{ not valid json");
    assert!(
        matches!(malformed, Err(ImportError::JsonEncode(_))),
        "expected JsonEncode error for malformed JSON, got: {malformed:?}"
    );

    let non_object = import_foundry_actor_json(b"[1, 2, 3]");
    assert!(
        matches!(non_object, Err(ImportError::Validation(_))),
        "expected Validation error for non-object root, got: {non_object:?}"
    );

    let npc_actor = json!({
        "name": "Goblin Raider",
        "type": "npc",
        "system": {}
    });
    let npc_bytes = serde_json::to_vec(&npc_actor).ok().unwrap_or_default();
    let npc_err = import_foundry_actor_json(&npc_bytes);
    assert!(
        matches!(npc_err, Err(ImportError::UnsupportedFormat { .. })),
        "expected UnsupportedFormat for npc actor, got: {npc_err:?}"
    );

    let vehicle_actor = json!({
        "name": "Airship",
        "type": "vehicle",
        "system": {}
    });
    let vehicle_bytes = serde_json::to_vec(&vehicle_actor).ok().unwrap_or_default();
    let vehicle_err = import_foundry_actor_json(&vehicle_bytes);
    assert!(
        matches!(vehicle_err, Err(ImportError::UnsupportedFormat { .. })),
        "expected UnsupportedFormat for vehicle actor, got: {vehicle_err:?}"
    );

    let missing_name = json!({
        "name": "   ",
        "type": "character",
        "system": {}
    });
    let missing_name_bytes = serde_json::to_vec(&missing_name).ok().unwrap_or_default();
    assert!(matches!(
        import_foundry_actor_json(&missing_name_bytes),
        Err(ImportError::Validation(_))
    ));

    let missing_system = json!({
        "name": "No System",
        "type": "character"
    });
    let missing_system_bytes = serde_json::to_vec(&missing_system).ok().unwrap_or_default();
    assert!(matches!(
        import_foundry_actor_json(&missing_system_bytes),
        Err(ImportError::Validation(_))
    ));
}
