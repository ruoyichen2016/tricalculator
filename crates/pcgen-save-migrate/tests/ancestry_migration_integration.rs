//! Integration tests for externalized legacy ancestry, flat subrace, template
//! normalization, and `class_play.divine.necromancy.lich = true` upcasting into
//! `acquired_templates` (including strict fail-closed rejection of malformed JSON).

use pcgen_builder::{BuilderError, SAVE_SCHEMA};
use pcgen_core::creature_body::AcquiredTemplateStep;
use pcgen_save_migrate::{migrate_save_bytes, MigrateError};
use serde_json::{json, Value};

fn encode_json(value: &Value) -> Vec<u8> {
    match serde_json::to_vec_pretty(value) {
        Ok(bytes) => bytes,
        Err(err) => panic!("failed to encode test json: {err}"),
    }
}

fn legacy_dread_necro_payload(schema: u32, levels: u32, race_id: &str) -> Value {
    let advancement: Vec<Value> = (1..=levels)
        .map(|lvl| {
            json!({
                "character_level": lvl,
                "lanes": [{
                    "lane_id": "primary",
                    "class_id": "Dread Necromancer",
                    "class_level": lvl,
                    "hit_points_gained": 4
                }]
            })
        })
        .collect();
    let mut cp = pcgen_core::class_play::ClassPlay::default();
    cp.divine.make_mut().necromancy.lich = true;
    let cp_json = match serde_json::to_value(&cp) {
        Ok(v) => v,
        Err(err) => panic!("failed to serialize ClassPlay with lich=true: {err}"),
    };
    json!({
        "schema": schema,
        "application_version": "0.1.0",
        "rules_fingerprint": "fnv1a64:ancestrytest",
        "data_ref": null,
        "pcc": null,
        "character": {
            "id": "szass-legacy",
            "name": "Szass Legacy",
            "race_id": race_id,
            "campaign": "35e",
            "alignment": "NE",
            "stats": {
                "STR": 10, "DEX": 12, "CON": 12,
                "INT": 16, "WIS": 12, "CHA": 20
            },
            "advancement": advancement,
            "class_play": cp_json
        }
    })
}

#[test]
fn schema_2_and_3_legacy_lich_hydrates_acquired_templates_at_total_level_idempotently() {
    for schema in [2u32, SAVE_SCHEMA] {
        let payload = legacy_dread_necro_payload(schema, 20, "  Sun Elf  ");
        let bytes = encode_json(&payload);
        let (envelope, report) = match migrate_save_bytes(&bytes) {
            Ok(pair) => pair,
            Err(err) => panic!("schema {schema} lich migration failed: {err}"),
        };
        assert_eq!(envelope.schema, SAVE_SCHEMA);
        assert_eq!(envelope.character.race_id, "Sun Elf");
        assert_eq!(
            envelope.character.acquired_templates,
            vec![AcquiredTemplateStep {
                template_id: "Lich".to_string(),
                acquired_at_level: 20,
            }]
        );
        assert!(envelope.character.templates.is_empty());
        assert!(report
            .retired_fields_migrated
            .contains(&"class_play.necromancy.lich".to_string()));
        assert!(report
            .retired_fields_migrated
            .contains(&"character.race_id".to_string()));

        // Second pass must be strictly idempotent (zero duplicate Lich, changed() == false).
        let reencoded = match serde_json::to_vec(&envelope) {
            Ok(b) => b,
            Err(err) => panic!("re-encode migrated envelope failed: {err}"),
        };
        let (second_env, second_report) = match migrate_save_bytes(&reencoded) {
            Ok(pair) => pair,
            Err(err) => panic!("second pass migration failed: {err}"),
        };
        assert_eq!(
            second_env.character.acquired_templates,
            envelope.character.acquired_templates
        );
        assert!(!second_report.changed());
    }
}

#[test]
fn legacy_lich_skips_duplication_when_already_present_in_templates_or_acquired_templates() {
    // 1. Already present in legacy `templates`: does not duplicate into `acquired_templates`.
    let mut with_legacy_tmpl = legacy_dread_necro_payload(2, 11, "Gold Dwarf");
    with_legacy_tmpl["character"]["templates"] = json!(["Half-Dragon (Red)", "lich", "Lich"]);
    let (env1, report1) = match migrate_save_bytes(&encode_json(&with_legacy_tmpl)) {
        Ok(pair) => pair,
        Err(err) => panic!("migration with existing templates failed: {err}"),
    };
    assert_eq!(env1.character.race_id, "Gold Dwarf");
    assert_eq!(
        env1.character.templates,
        vec!["Half-Dragon (Red)".to_string(), "lich".to_string()]
    );
    assert!(env1.character.acquired_templates.is_empty());
    assert!(!report1
        .retired_fields_migrated
        .contains(&"class_play.necromancy.lich".to_string()));

    // 2. Overlapping `templates` and `acquired_templates` deduplicates cleanly in favor of `acquired_templates`.
    let mut overlapping = legacy_dread_necro_payload(SAVE_SCHEMA, 15, "Arctic Elf");
    overlapping["character"]["templates"] = json!(["Celestial", "Lich", "celestial"]);
    overlapping["character"]["acquired_templates"] = json!([
        { "template_id": "Lich", "acquired_at_level": 11 },
        { "template_id": "lich", "acquired_at_level": 15 }
    ]);
    overlapping["character"]["racial_trait_patches"] =
        json!([" focused_study ", "silver_tongued", "FOCUSED_STUDY"]);
    let (env2, report2) = match migrate_save_bytes(&encode_json(&overlapping)) {
        Ok(pair) => pair,
        Err(err) => panic!("migration with overlapping templates failed: {err}"),
    };
    assert_eq!(env2.character.templates, vec!["Celestial".to_string()]);
    assert_eq!(
        env2.character.acquired_templates,
        vec![AcquiredTemplateStep {
            template_id: "Lich".to_string(),
            acquired_at_level: 11,
        }]
    );
    assert_eq!(
        env2.character.racial_trait_patches,
        vec!["focused_study".to_string(), "silver_tongued".to_string()]
    );
    assert!(report2
        .retired_fields_migrated
        .contains(&"character.templates_dedup".to_string()));
    assert!(report2
        .retired_fields_migrated
        .contains(&"character.racial_trait_patches".to_string()));

    // Second pass is strictly idempotent.
    let reencoded = match serde_json::to_vec(&env2) {
        Ok(b) => b,
        Err(err) => panic!("re-encode env2 failed: {err}"),
    };
    let (_, report2_second) = match migrate_save_bytes(&reencoded) {
        Ok(pair) => pair,
        Err(err) => panic!("second pass on env2 failed: {err}"),
    };
    assert!(!report2_second.changed());
}

#[test]
fn malformed_acquired_templates_racial_trait_patches_and_lich_flag_fail_closed() {
    // 1. Malformed `acquired_templates` JSON (wrong type).
    let mut bad_acquired = legacy_dread_necro_payload(SAVE_SCHEMA, 5, "Human");
    bad_acquired["character"]["acquired_templates"] = json!("not-an-array");
    assert!(matches!(
        migrate_save_bytes(&encode_json(&bad_acquired)),
        Err(MigrateError::MalformedLegacyField { path, .. })
            if path == "character.acquired_templates"
    ));

    // 2. Malformed `acquired_templates` entry (unknown field rejected by deny_unknown_fields).
    let mut bad_acquired_field = legacy_dread_necro_payload(SAVE_SCHEMA, 5, "Human");
    bad_acquired_field["character"]["acquired_templates"] = json!([
        { "template_id": "Lich", "acquired_at_level": 5, "bogus": true }
    ]);
    assert!(matches!(
        migrate_save_bytes(&encode_json(&bad_acquired_field)),
        Err(MigrateError::MalformedLegacyField { path, .. })
            if path == "character.acquired_templates"
    ));

    // 3. Invalid level 0 on `acquired_templates` fails closed.
    let mut zero_level = legacy_dread_necro_payload(SAVE_SCHEMA, 5, "Human");
    zero_level["character"]["acquired_templates"] = json!([
        { "template_id": "Lich", "acquired_at_level": 0 }
    ]);
    assert!(matches!(
        migrate_save_bytes(&encode_json(&zero_level)),
        Err(MigrateError::Builder(BuilderError::InvalidLevel(0)))
    ));

    // 4. Malformed `racial_trait_patches` JSON fails closed.
    let mut bad_arts = legacy_dread_necro_payload(SAVE_SCHEMA, 5, "Human");
    bad_arts["character"]["racial_trait_patches"] = json!({ "focused_study": true });
    assert!(matches!(
        migrate_save_bytes(&encode_json(&bad_arts)),
        Err(MigrateError::MalformedLegacyField { path, .. })
            if path == "character.racial_trait_patches"
    ));

    // 5. Malformed non-boolean `class_play.necromancy.lich` fails closed.
    let mut bad_lich = legacy_dread_necro_payload(2, 5, "Human");
    bad_lich["character"]["class_play"]["necromancy"]["lich"] = json!("yes");
    assert!(matches!(
        migrate_save_bytes(&encode_json(&bad_lich)),
        Err(MigrateError::MalformedLegacyField { path, .. })
            if path == "class_play.necromancy.lich"
    ));
}
