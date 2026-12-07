//! Integration tests for externalized legacy save migration (`SAVE_SCHEMA` 1/2 -> 3),
//! all 23 retired `ClassPlay` -> `EncounterLedger` mirrors, ancestry/template upcasting,
//! bundle & repository directory migration, standalone CLI binary execution, and strict
//! current-schema enforcement in `pcgen-builder`.

use pcgen_builder::{
    load_current_and_verify_bytes, AuditNotice, BuilderError, CharacterRepository, Diagnostic,
    DomainQuarantineStatus, NativeSaveEnvelope, SAVE_SCHEMA,
};
use pcgen_core::coords::{ExtensionPackId, LensId};
use pcgen_core::decisions::DecisionRecord;
use pcgen_core::rule_lens::{HorizonLens, SkillCutLens};
use pcgen_core::AdvancementFrame;
use pcgen_engine_core::{CharacterDraft, CharacterSnapshot, DomainValidity, SnapshotDomain};
use pcgen_import::books::extension_loader::load_extension_pack;
use pcgen_save_migrate::{
    list_migrating, load_migrating, load_migrating_with_extensions, migrate_and_verify_bytes,
    migrate_bundle_bytes, migrate_file, migrate_repository_dir, migrate_save_bytes, MigrateError,
    SavePayloadKind, LEGACY_SAVE_SCHEMA,
};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

struct TempDirGuard(PathBuf);

impl TempDirGuard {
    fn new(label: &str) -> Self {
        static SEQ: AtomicU64 = AtomicU64::new(1);
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let seq = SEQ.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "pcgen-save-mig-{label}-{stamp}-{}-{seq}",
            std::process::id()
        ));
        if let Err(err) = fs::create_dir_all(&path) {
            panic!("failed creating temp dir {}: {err}", path.display());
        }
        Self(path)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn pf1_crpg_extension_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("extensions")
        .join("pf1_crpg")
}

fn encode_json(val: &serde_json::Value) -> Vec<u8> {
    match serde_json::to_vec_pretty(val) {
        Ok(b) => b,
        Err(err) => panic!("failed serializing JSON fixture: {err}"),
    }
}

fn write_json(path: &Path, val: &serde_json::Value) {
    if let Some(parent) = path.parent() {
        if let Err(err) = fs::create_dir_all(parent) {
            panic!("failed creating parent dir {}: {err}", parent.display());
        }
    }
    if let Err(err) = fs::write(path, encode_json(val)) {
        panic!("failed writing {}: {err}", path.display());
    }
}

fn legacy_schema_2_json(id: &str) -> serde_json::Value {
    serde_json::json!({
        "schema": 2,
        "application_version": "0.1.0",
        "rules_fingerprint": "fnv1a64:legacyfp",
        "data_ref": "legacy-ref",
        "pcc": null,
        "character": {
            "id": id,
            "name": "Alden of Greyhawk",
            "race_id": "Human",
            "campaign": "35e",
            "alignment": "LG",
            "stats": { "STR": 16, "DEX": 14, "CON": 14, "INT": 12, "WIS": 10, "CHA": 10 },
            "advancement": [
                {
                    "character_level": 1,
                    "lanes": [
                        {
                            "lane_id": "primary",
                            "class_id": "Fighter",
                            "class_level": 1,
                            "hit_points_gained": 10,
                            "experience_gained": 0
                        }
                    ]
                }
            ],
            "skills": { "Jump": 4.0, "Climb": 4.0 },
            "choices": { "weapon_focus": "Longsword" },
            "abilities": [["FEAT", "Power Attack"]]
        }
    })
}

fn legacy_schema_1_json(id: &str) -> serde_json::Value {
    serde_json::json!({
        "schema": LEGACY_SAVE_SCHEMA,
        "application_version": "0.1.0",
        "rules_fingerprint": "fnv1a64:schema1",
        "data_ref": "schema1-ref",
        "pcc": null,
        "character": {
            "id": id,
            "name": "Kaelen the Elder",
            "race_id": "Elf",
            "campaign": "35e",
            "alignment": "CG",
            "stats": { "STR": 10, "DEX": 16, "CON": 12, "INT": 16, "WIS": 12, "CHA": 10 },
            "class_levels": [
                {
                    "class_id": "Wizard",
                    "level": 3,
                    "hit_points_gained": 10,
                    "hit_points_by_level": [4, 3, 3],
                    "experience_gained": 3000
                }
            ],
            "skills": { "Spellcraft": 6.0 }
        }
    })
}

#[test]
fn builder_rejects_legacy_schemas_while_external_migrator_upgrades_schemas_1_and_2() {
    let guard = TempDirGuard::new("builder-purity-and-v1-v2-upcast");
    let repo = CharacterRepository::new(guard.path());

    let schema_2 = legacy_schema_2_json("legacy-hero");
    write_json(&guard.path().join("legacy-hero.json"), &schema_2);

    let schema_1 = legacy_schema_1_json("ancient-wizard");
    write_json(&guard.path().join("ancient-wizard.json"), &schema_1);

    // Pure `pcgen-builder` MUST reject schema 1 and schema 2 with LegacySchemaRequiresMigration!
    assert!(matches!(
        repo.load("legacy-hero"),
        Err(BuilderError::LegacySchemaRequiresMigration { found: 2, expected }) if expected == SAVE_SCHEMA
    ));
    assert!(matches!(
        repo.load_with_extensions("legacy-hero", &[]),
        Err(BuilderError::LegacySchemaRequiresMigration { found: 2, expected }) if expected == SAVE_SCHEMA
    ));
    assert!(matches!(
        repo.load("ancient-wizard"),
        Err(BuilderError::LegacySchemaRequiresMigration { found: 1, expected }) if expected == SAVE_SCHEMA
    ));
    // Pure `repo.list()` skips unmigrated legacy saves, whereas `list_migrating` surfaces both.
    let pure_list = match repo.list() {
        Ok(list) => list,
        Err(err) => panic!("pure list failed: {err}"),
    };
    assert!(pure_list.is_empty());
    let migrating_list = match list_migrating(&repo) {
        Ok(list) => list,
        Err(err) => panic!("list_migrating failed: {err}"),
    };
    assert_eq!(migrating_list.len(), 2);

    // Externalized `pcgen-save-migrate` upgrades schema 2 deterministically & losslessly.
    let first = match load_migrating_with_extensions(&repo, "legacy-hero", &[]) {
        Ok(v) => v,
        Err(err) => panic!("expected schema 2 migrating load to succeed: {err}"),
    };
    let second = match load_migrating_with_extensions(&repo, "legacy-hero", &[]) {
        Ok(v) => v,
        Err(err) => panic!("expected repeated schema 2 migrating load to succeed: {err}"),
    };
    assert_eq!(first, second);
    assert_eq!(first.envelope.schema, SAVE_SCHEMA);
    assert_eq!(first.migrated_from_schema, Some(2));
    assert!(first.diagnostics.is_empty());
    assert!(!first.is_quarantined());
    assert_eq!(
        first.audit_notices,
        vec![AuditNotice::UpcastedSchema {
            from: 2,
            to: SAVE_SCHEMA,
        }]
    );
    assert!(first.envelope.required_extensions.is_empty());
    assert_eq!(first.envelope.character.name, "Alden of Greyhawk");
    assert_eq!(first.envelope.character.skills.get("Jump"), Some(&4.0));
    assert_eq!(
        first
            .envelope
            .character
            .choices
            .get("weapon_focus")
            .map(String::as_str),
        Some("Longsword")
    );
    assert_eq!(
        first.envelope.character.abilities,
        vec![("FEAT".to_string(), "Power Attack".to_string())]
    );

    // Schema 1 `class_levels` upgrades losslessly to 3 canonical AdvancementFrames.
    let upgraded_s1 = match load_migrating(&repo, "ancient-wizard") {
        Ok(env) => env,
        Err(err) => panic!("expected schema 1 migrating load to succeed: {err}"),
    };
    assert_eq!(upgraded_s1.schema, SAVE_SCHEMA);
    assert_eq!(upgraded_s1.character.total_level(), 3);
    assert_eq!(upgraded_s1.character.advancement.len(), 3);
    assert_eq!(
        upgraded_s1.character.advancement[0].lanes[0].hit_points_gained,
        Some(4)
    );
    assert_eq!(
        upgraded_s1.character.advancement[0].lanes[0].experience_gained,
        3000
    );
    assert_eq!(
        upgraded_s1.character.advancement[2].lanes[0].hit_points_gained,
        Some(3)
    );
    assert_eq!(upgraded_s1.character.skills.get("Spellcraft"), Some(&6.0));

    // Schema 0 and future schema (`SAVE_SCHEMA + 1`) are rejected by both builder and migrator.
    let mut bad_zero = schema_2.clone();
    bad_zero["schema"] = serde_json::json!(0);
    write_json(&guard.path().join("bad-zero.json"), &bad_zero);
    assert!(matches!(
        repo.load("bad-zero"),
        Err(BuilderError::UnsupportedSchema { found: 0, max }) if max == SAVE_SCHEMA
    ));
    assert!(matches!(
        load_migrating(&repo, "bad-zero"),
        Err(MigrateError::UnsupportedSchema { found: 0, min, max })
            if min == LEGACY_SAVE_SCHEMA && max == SAVE_SCHEMA
    ));

    let mut bad_new = schema_2;
    bad_new["schema"] = serde_json::json!(SAVE_SCHEMA + 1);
    write_json(&guard.path().join("too-new.json"), &bad_new);
    assert!(matches!(
        repo.load("too-new"),
        Err(BuilderError::UnsupportedSchema { found, max })
            if found == SAVE_SCHEMA + 1 && max == SAVE_SCHEMA
    ));
    assert!(matches!(
        load_migrating(&repo, "too-new"),
        Err(MigrateError::UnsupportedSchema { found, min, max })
            if found == SAVE_SCHEMA + 1 && min == LEGACY_SAVE_SCHEMA && max == SAVE_SCHEMA
    ));

    // Malformed legacy schema 1 `class_levels` fails closed.
    let mut malformed_s1 = schema_1;
    malformed_s1["character"]["class_levels"] = serde_json::json!("not_an_array");
    let bad_s1_bytes = encode_json(&malformed_s1);
    assert!(matches!(
        migrate_save_bytes(&bad_s1_bytes),
        Err(MigrateError::MalformedLegacyField { path, .. }) if path == "character.class_levels"
    ));
}

#[test]
fn pure_tabletop_save_records_empty_required_extensions_even_when_pf1_crpg_is_mounted() {
    let pack = match load_extension_pack(&pf1_crpg_extension_dir()) {
        Ok(p) => p,
        Err(err) => panic!("failed loading real pf1_crpg extension: {err}"),
    };
    let mounted = vec![pack.manifest.clone()];

    let guard = TempDirGuard::new("tabletop-minimal-pins");
    let repo = CharacterRepository::new(guard.path());

    let tabletop = CharacterDraft {
        id: "tabletop-wizard".to_string(),
        name: "Merisiel".to_string(),
        race_id: "Elf".to_string(),
        active_lens_id: Some(LensId::new("pf1_core")),
        horizon_lens: Some(HorizonLens::pf1_core()),
        advancement: vec![AdvancementFrame::single(1, "Rogue", 1, 8, 0)],
        skills: BTreeMap::from([("Perception".to_string(), 1.0)]),
        ..CharacterDraft::default()
    };
    let envelope = NativeSaveEnvelope::new(tabletop, "fp-pf1", None);
    let saved = match repo.save_with_extensions(&envelope, &mounted) {
        Ok(e) => e,
        Err(err) => panic!("save_with_extensions failed: {err}"),
    };
    assert!(
        saved.required_extensions.is_empty(),
        "pure tabletop character must emit required_extensions: [] even when pf1_crpg is mounted"
    );
    assert!(saved.character.required_extensions.is_empty());

    let loaded = match repo.load_with_extensions("tabletop-wizard", &[]) {
        Ok(o) => o,
        Err(err) => panic!("tabletop load without extensions failed: {err}"),
    };
    assert!(!loaded.is_quarantined());
    assert!(loaded.diagnostics.is_empty());
    assert!(loaded.audit_notices.is_empty());
    assert!(loaded.suppressed_domains().is_empty());
}

#[test]
fn missing_extension_quarantines_dependent_domains_losslessly_and_hash_drift_is_non_fatal() {
    let pack = match load_extension_pack(&pf1_crpg_extension_dir()) {
        Ok(p) => p,
        Err(err) => panic!("failed loading real pf1_crpg extension: {err}"),
    };
    let mounted = vec![pack.manifest.clone()];

    let guard = TempDirGuard::new("ext-quarantine");
    let repo = CharacterRepository::new(guard.path());

    let mut crpg_horizon = HorizonLens::pf1_core();
    crpg_horizon.skill_cut = SkillCutLens::new("ext:pf1_crpg:11skill");

    let crpg_draft = CharacterDraft {
        id: "baron-valerie".to_string(),
        name: "Valerie".to_string(),
        race_id: "Human".to_string(),
        active_lens_id: Some(LensId::new("ext:pf1_crpg:11skill")),
        horizon_lens: Some(crpg_horizon),
        advancement: vec![AdvancementFrame::single(1, "Fighter", 1, 10, 0)],
        skills: BTreeMap::from([
            ("Perception".to_string(), 1.0),
            ("Persuasion".to_string(), 1.0),
        ]),
        choices: BTreeMap::from([("deity".to_string(), "Atheist".to_string())]),
        decisions: vec![DecisionRecord::permanent(
            "features.fighter.bonus_feat_1",
            1,
            "Tower Shield Proficiency",
        )],
        ..CharacterDraft::default()
    };

    let envelope = NativeSaveEnvelope::new(crpg_draft, "fp-crpg", None);
    let saved = match repo.save_with_extensions(&envelope, &mounted) {
        Ok(e) => e,
        Err(err) => panic!("save_with_extensions failed: {err}"),
    };
    assert_eq!(saved.required_extensions, vec![pack.manifest.to_pin()]);

    let clean = match repo.load_with_extensions("baron-valerie", &mounted) {
        Ok(o) => o,
        Err(err) => panic!("load with mounted extension failed: {err}"),
    };
    assert!(!clean.is_quarantined());
    assert!(clean.diagnostics.is_empty());
    assert!(clean.audit_notices.is_empty());
    assert!(clean.suppressed_domains().is_empty());

    let quarantined = match repo.load_with_extensions("baron-valerie", &[]) {
        Ok(o) => o,
        Err(err) => panic!("missing extension must load losslessly into quarantine: {err}"),
    };
    assert!(quarantined.is_quarantined());
    assert_eq!(quarantined.diagnostics.len(), 1);
    match &quarantined.diagnostics[0] {
        Diagnostic::MissingExtension {
            pack_id,
            semver,
            referenced_symbols,
            dependent_domains,
        } => {
            assert_eq!(*pack_id, ExtensionPackId::new("pf1_crpg"));
            assert_eq!(semver, "1.0.0");
            assert_eq!(
                referenced_symbols,
                &vec!["ext:pf1_crpg:11skill".to_string()]
            );
            assert!(dependent_domains.contains(&SnapshotDomain::Skills));
            assert!(dependent_domains.contains(&SnapshotDomain::General));
        }
    }
    assert!(quarantined.is_domain_suppressed(SnapshotDomain::Skills));
    assert!(quarantined.is_domain_suppressed(SnapshotDomain::General));
    assert_eq!(
        quarantined.domain_status.get(&SnapshotDomain::Combat),
        Some(&DomainQuarantineStatus::Active)
    );

    assert_eq!(
        quarantined.envelope.character.active_lens_id,
        Some(LensId::new("ext:pf1_crpg:11skill"))
    );
    assert_eq!(
        quarantined.envelope.character.skills.get("Perception"),
        Some(&1.0)
    );
    assert_eq!(
        quarantined.envelope.character.skills.get("Persuasion"),
        Some(&1.0)
    );
    assert_eq!(
        quarantined
            .envelope
            .character
            .choices
            .get("deity")
            .map(String::as_str),
        Some("Atheist")
    );
    assert_eq!(quarantined.envelope.character.decisions.len(), 1);

    let mut snapshot = CharacterSnapshot::default();
    quarantined.apply_quarantine_to_snapshot(&mut snapshot);
    assert!(matches!(
        snapshot.domain_validity(SnapshotDomain::Skills),
        DomainValidity::Unavailable { .. }
    ));
    assert!(matches!(
        snapshot.domain_validity(SnapshotDomain::General),
        DomainValidity::Unavailable { .. }
    ));
    assert!(snapshot.is_domain_available(SnapshotDomain::Combat));

    let mut drifted_manifest = pack.manifest.clone();
    drifted_manifest.content_sha256 = "f".repeat(64);
    let drifted = match repo.load_with_extensions("baron-valerie", &[drifted_manifest]) {
        Ok(o) => o,
        Err(err) => panic!("hash drift must be non-fatal: {err}"),
    };
    assert!(!drifted.is_quarantined());
    assert!(drifted.diagnostics.is_empty());
    assert!(drifted.suppressed_domains().is_empty());
    assert_eq!(
        drifted.audit_notices,
        vec![AuditNotice::ExtensionHashChanged {
            pack_id: ExtensionPackId::new("pf1_crpg"),
            expected_sha256: pack.manifest.content_sha256,
            actual_sha256: "f".repeat(64),
        }]
    );
}

#[test]
fn unpinned_mounted_extension_emits_no_false_hash_drift_and_nested_subordinate_suppresses_companions(
) {
    let pack = match load_extension_pack(&pf1_crpg_extension_dir()) {
        Ok(p) => p,
        Err(err) => panic!("failed loading real pf1_crpg extension: {err}"),
    };
    let mounted = vec![pack.manifest.clone()];

    let mut unpinned_draft = CharacterDraft {
        id: "unpinned-crpg".to_string(),
        name: "Unpinned".to_string(),
        active_lens_id: Some(LensId::new("ext:pf1_crpg:11skill")),
        ..CharacterDraft::default()
    };
    let unpinned_env = NativeSaveEnvelope::new(unpinned_draft.clone(), "fp-unpinned", None);
    let raw_bytes = match serde_json::to_vec(&unpinned_env) {
        Ok(b) => b,
        Err(err) => panic!("serialize failed: {err}"),
    };
    let loaded_mounted = match load_current_and_verify_bytes(&raw_bytes, &mounted) {
        Ok(o) => o,
        Err(err) => panic!("load_current_and_verify_bytes failed: {err}"),
    };
    assert!(!loaded_mounted.is_quarantined());
    assert!(
        loaded_mounted.audit_notices.is_empty(),
        "unpinned symbol with mounted extension must not trigger ExtensionHashChanged: {:?}",
        loaded_mounted.audit_notices
    );

    let mut nested_familiar = pcgen_core::subordinates::SubordinateEntity::toad_familiar(
        "fam:nested_toad",
        "Nested Toad",
    );
    nested_familiar.master_grants[0].channel_modifiers.push((
        pcgen_core::coords::ChannelId::new("ext:pf1_crpg:mythic_hp"),
        pcgen_core::stat_dag::ChannelModifier::new(
            "fam:mythic",
            "Mythic Toad",
            pcgen_core::stat_dag::BonusType::Untyped,
            5,
        ),
    ));
    let mut cohort = pcgen_core::subordinates::SubordinateEntity::bonded_weapon(
        "cohort:squire",
        "Squire",
        10,
        20,
        1,
    );
    cohort.nested_subordinates.push(nested_familiar);

    unpinned_draft.active_lens_id = None;
    unpinned_draft.subordinates.push(cohort);
    let sub_env = NativeSaveEnvelope::new(unpinned_draft, "fp-sub", None);
    let sub_bytes = match serde_json::to_vec(&sub_env) {
        Ok(b) => b,
        Err(err) => panic!("serialize sub_env failed: {err}"),
    };
    let sub_quarantined = match load_current_and_verify_bytes(&sub_bytes, &[]) {
        Ok(o) => o,
        Err(err) => panic!("subordinate quarantine load failed: {err}"),
    };
    assert!(sub_quarantined.is_quarantined());
    assert!(
        sub_quarantined.is_domain_suppressed(SnapshotDomain::Companions),
        "missing extension in nested subordinate master_grants must suppress Companions"
    );
}

const RETIRED_TOP_LEVEL_CLASS_PLAY_KEYS: &[&str] = &[
    "air_commands",
    "air_effects",
    "air_spent",
    "ascetic_mage_empowerment",
    "bard_suggestion_suppressions",
    "cleric_domain_slots_spent",
    "countersong_retries",
    "dimension_door_action_turn",
    "dimension_door_actions_until",
    "disease_cure_blocks",
    "divine_mind_aura_suppression",
    "draconic_vigor_last_turn",
    "druid_equipment_lockout_until",
    "druid_prohibited_equipment_worn",
    "fascinate_immunity",
    "fate_mantle_concentration",
    "fate_mantle_melee",
    "favored_soul_suppression",
    "frightful_presence_save_immunity",
    "hexblade_curse_save_immunity",
    "hexblade_curse_turn",
    "hexblade_supernatural_suppressed",
    "hexblade_unluck_until",
    "knight_foe_turn_history",
    "lurk_deceptive_strike",
    "lurk_ghost_touch",
    "lurk_ignore_concealment",
    "lurk_power_drain",
    "lurk_sneak_constructs",
    "lurk_sneak_undead",
    "monk_diamond_body_suppressions",
    "monk_ki_strike_suppressions",
    "mounted_combat_used_turn",
    "native_attack_roll_turn",
    "next_incorporeal_melee",
    "ordinary_movement_turn",
    "paladin_courage_suppression",
    "paladin_courage_suppressions",
    "pending_quivering_palm",
    "pending_smite_target",
    "power_attack_round",
    "quivering_palms",
    "repose_declaration",
    "samurai_advancement_lock",
    "samurai_kiai_bonus",
    "samurai_kiai_turn",
    "samurai_native_draw_events",
    "spell_defense_times",
    "spirit_possession_bans",
    "stunning_fist_used_turn",
    "synaptic_blocks",
    "wild_shape_end_source",
];

const RETIRED_RESOURCE_KEYS: &[&str] = &[
    "instant_spent",
    "sudden_spent",
    "wings_seconds",
    "prepared_spent",
    "weekly",
    "exorcised",
];
const RETIRED_TACTICS_KEYS: &[&str] = &["spellthief_next_swift", "warlock_supernatural_suppressed"];
const RETIRED_ENCOUNTER_KEYS: &[&str] = &[
    "cooldowns",
    "last_used",
    "rage_used",
    "feints",
    "fear_immunity",
];

fn insert_newly_retired_mirrors(cp_obj: &mut serde_json::Map<String, serde_json::Value>) {
    if let Some(res) = cp_obj
        .get_mut("resources")
        .and_then(serde_json::Value::as_object_mut)
    {
        res.insert(
            "prepared_spent".into(),
            serde_json::json!({ "Wizard:1:Magic Missile": 2 }),
        );
        res.insert(
            "weekly".into(),
            serde_json::json!({
                "paladin_remove_disease": 1,
                "monk_quivering_palm": 1,
                "spirit_shaman_recall": 2,
                "sacred_spell:dispel_evil": 3
            }),
        );
        res.insert(
            "exorcised".into(),
            serde_json::json!({ "victim_a": { "ghost_b": 43_200 } }),
        );
    }
    if let Some(enc) = cp_obj
        .get_mut("encounter")
        .and_then(serde_json::Value::as_object_mut)
    {
        enc.insert("cooldowns".into(), serde_json::json!({ "breath": 144 }));
        enc.insert("last_used".into(), serde_json::json!({ "smite": 114 }));
        enc.insert("rage_used".into(), serde_json::json!(true));
        enc.insert("feints".into(), serde_json::json!({ "goblin": 126 }));
        enc.insert(
            "fear_immunity".into(),
            serde_json::json!({ "dragon_fear": 86_520 }),
        );
    }
    for (k, v) in [
        ("samurai_kiai_bonus", serde_json::json!(4)),
        ("air_commands", serde_json::json!({ "air_elem": 5 })),
        ("pending_quivering_palm", serde_json::json!("boss_ogre")),
        (
            "next_incorporeal_melee",
            serde_json::json!(["wraith", 120, 62]),
        ),
        ("hexblade_curse_turn", serde_json::json!(7)),
        (
            "countersong_retries",
            serde_json::json!({ "song_1": { "bard_ally": 132 } }),
        ),
        ("native_attack_roll_turn", serde_json::json!(8)),
        ("mounted_combat_used_turn", serde_json::json!(9)),
        ("ordinary_movement_turn", serde_json::json!(10)),
        (
            "knight_foe_turn_history",
            serde_json::json!([["ogre", "t3"], ["troll", "t4"]]),
        ),
        ("samurai_kiai_turn", serde_json::json!(11)),
        (
            "samurai_native_draw_events",
            serde_json::json!(["katana_draw_1"]),
        ),
        (
            "power_attack_round",
            serde_json::json!({ "own_turn": 8, "penalty": 3, "source": "Power Attack" }),
        ),
        (
            "air_effects",
            serde_json::json!({
                "earth_elem": { "outcome": "turned", "rounds": 9, "effective_hit_dice": 4 }
            }),
        ),
        ("stunning_fist_used_turn", serde_json::json!(12)),
        ("dimension_door_actions_until", serde_json::json!(132)),
        ("dimension_door_action_turn", serde_json::json!(12)),
        (
            "quivering_palms",
            serde_json::json!({ "boss_ogre": 604_800 }),
        ),
        (
            "ascetic_mage_empowerment",
            serde_json::json!({ "bonus": 2, "expires": 150, "ends_at_turn": 14 }),
        ),
        (
            "spell_defense_times",
            serde_json::json!({ "src_1": { "def_1": 120 } }),
        ),
        (
            "lurk_ghost_touch",
            serde_json::json!({ "activated_turn": 3, "expires": 132, "source": "Lurk 1" }),
        ),
        (
            "lurk_ignore_concealment",
            serde_json::json!({ "activated_turn": 4, "expires": 138, "source": "Lurk 3" }),
        ),
        (
            "lurk_deceptive_strike",
            serde_json::json!({ "activated_turn": 5, "expires": 144, "source": "Lurk 5" }),
        ),
        (
            "lurk_sneak_undead",
            serde_json::json!({ "activated_turn": 6, "expires": 150, "source": "Lurk 6" }),
        ),
        (
            "lurk_sneak_constructs",
            serde_json::json!({ "activated_turn": 7, "expires": 156, "source": "Lurk 8" }),
        ),
        (
            "lurk_power_drain",
            serde_json::json!({
                "activated_turn": 8,
                "expires": 162,
                "greater": true,
                "source": "Lurk 14"
            }),
        ),
        (
            "synaptic_blocks",
            serde_json::json!([{
                "target": "psion_foe",
                "expires": 156,
                "ends_on_turn": 14,
                "source": "Synaptic Disconnect"
            }]),
        ),
        (
            "repose_declaration",
            serde_json::json!({ "seconds": 120, "turn": 12, "source": "Repose" }),
        ),
        (
            "fate_mantle_melee",
            serde_json::json!({
                "target": "dragon",
                "class_id": "Ardent",
                "seconds": 120,
                "source": "Fate Mantle"
            }),
        ),
        (
            "fate_mantle_concentration",
            serde_json::json!({
                "class_id": "Ardent",
                "seconds": 120,
                "source": "Fate Mantle"
            }),
        ),
        ("samurai_advancement_lock", serde_json::json!("dishonored")),
        ("druid_prohibited_equipment_worn", serde_json::json!(true)),
        ("wild_shape_end_source", serde_json::json!("antimagic")),
        (
            "disease_cure_blocks",
            serde_json::json!({ "ally": ["mummy_rot"] }),
        ),
    ] {
        cp_obj.insert(k.into(), v);
    }
}

fn legacy_save_with_all_retired_mirrors(schema: u32) -> serde_json::Value {
    let mut base_cp = pcgen_core::class_play::ClassPlay {
        revision: 7,
        ..Default::default()
    };
    base_cp.scene.encounter.seconds = 120;
    let mut cp_val = match serde_json::to_value(&base_cp) {
        Ok(v) => v,
        Err(err) => panic!("failed serializing base ClassPlay: {err}"),
    };
    let Some(cp_obj) = cp_val.as_object_mut() else {
        panic!("serialized ClassPlay must be a JSON object");
    };
    if let Some(res) = cp_obj
        .get_mut("resources")
        .and_then(serde_json::Value::as_object_mut)
    {
        res.insert("instant_spent".into(), serde_json::json!(2));
        res.insert("sudden_spent".into(), serde_json::json!({ "empower": 1 }));
        res.insert("wings_seconds".into(), serde_json::json!(180));
    }
    if let Some(tactics) = cp_obj
        .get_mut("tactics")
        .and_then(serde_json::Value::as_object_mut)
    {
        tactics.insert("spellthief_next_swift".into(), serde_json::json!(126));
        tactics.insert(
            "warlock_supernatural_suppressed".into(),
            serde_json::json!(true),
        );
    }
    for (k, v) in [
        (
            "cleric_domain_slots_spent",
            serde_json::json!({ "1": 1, "3": 1 }),
        ),
        ("air_spent", serde_json::json!(2)),
        ("pending_smite_target", serde_json::json!("balor")),
        (
            "hexblade_curse_save_immunity",
            serde_json::json!({ "bandit": 86520 }),
        ),
        ("hexblade_unluck_until", serde_json::json!(156)),
        ("druid_equipment_lockout_until", serde_json::json!(86520)),
        ("draconic_vigor_last_turn", serde_json::json!(4)),
        ("fascinate_immunity", serde_json::json!({ "guard": 86520 })),
        (
            "spirit_possession_bans",
            serde_json::json!({ "host_a": { "ghost_x": 86520 } }),
        ),
        (
            "frightful_presence_save_immunity",
            serde_json::json!({ "red_dragon": { "ally_1": 86520 } }),
        ),
        ("hexblade_supernatural_suppressed", serde_json::json!(true)),
        (
            "paladin_courage_suppression",
            serde_json::json!("legacy_antimagic"),
        ),
        (
            "paladin_courage_suppressions",
            serde_json::json!(["curse_zone"]),
        ),
        (
            "favored_soul_suppression",
            serde_json::json!("antimagic_field"),
        ),
        (
            "divine_mind_aura_suppression",
            serde_json::json!([120, "null_psionics_field"]),
        ),
        (
            "bard_suggestion_suppressions",
            serde_json::json!({ "sug_1": ["antimagic_cone"] }),
        ),
        (
            "monk_ki_strike_suppressions",
            serde_json::json!(["dead_magic_zone"]),
        ),
        (
            "monk_diamond_body_suppressions",
            serde_json::json!(["suppressed_temple"]),
        ),
    ] {
        cp_obj.insert(k.into(), v);
    }
    insert_newly_retired_mirrors(cp_obj);
    serde_json::json!({
        "schema": schema,
        "application_version": "0.1.0",
        "rules_fingerprint": "fnv1a64:mirrorupcast",
        "data_ref": "mirror-upcast-ref",
        "pcc": null,
        "character": {
            "id": format!("mirror-hero-s{schema}"),
            "name": "Mirrored Veteran",
            "race_id": "Human",
            "campaign": "35e",
            "alignment": "LG",
            "stats": { "STR": 14, "DEX": 12, "CON": 14, "INT": 12, "WIS": 14, "CHA": 16 },
            "class_play": cp_val
        }
    })
}

fn assert_original_23_mirrors_hydrated(ledger: &pcgen_core::encounter_ledger::EncounterLedger) {
    assert_eq!(ledger.cleric_domain_slot_spent(1), 1);
    assert_eq!(ledger.cleric_domain_slot_spent(3), 1);
    assert_eq!(ledger.air_domain_spent(), 2);
    assert_eq!(ledger.pending_smite_target(), Some("balor"));
    assert_eq!(
        ledger.hexblade_curse_save_immunity_until("bandit"),
        Some(86_520)
    );
    assert_eq!(ledger.hexblade_unluck_until(), Some(156));
    assert_eq!(ledger.druid_equipment_lockout_until(), Some(86_520));
    assert_eq!(ledger.draconic_vigor_last_turn(), Some(4));
    assert_eq!(ledger.bard_fascinate_immunity_until("guard"), Some(86_520));
    assert_eq!(
        ledger.spirit_possession_ban_until("host_a", "ghost_x"),
        Some(86_520)
    );
    assert_eq!(
        ledger.frightful_presence_immunity_until("red_dragon", "ally_1"),
        Some(86_520)
    );
    assert!(ledger.is_hexblade_supernatural_suppressed());
    let courage = ledger.paladin_courage_suppressions();
    assert!(courage.contains("legacy_antimagic"));
    assert!(courage.contains("curse_zone"));
    assert_eq!(ledger.favored_soul_suppression(), Some("antimagic_field"));
    assert_eq!(
        ledger.divine_mind_aura_suppression(),
        Some((120, "null_psionics_field"))
    );
    assert!(ledger
        .bard_suggestion_suppressions("sug_1")
        .contains("antimagic_cone"));
    assert!(ledger
        .monk_ki_strike_suppressions()
        .contains("dead_magic_zone"));
    assert!(ledger
        .monk_diamond_body_suppressions()
        .contains("suppressed_temple"));
    assert_eq!(ledger.instant_metamagic_spent(), 2);
    assert_eq!(ledger.sudden_metamagic_spent("empower"), 1);
    assert_eq!(ledger.favored_soul_wings_seconds_spent(), 180);
    assert_eq!(ledger.spellthief_next_swift(), 126);
    assert!(ledger.is_warlock_supernatural_suppressed());
}

fn assert_newly_retired_42_mirrors_hydrated(
    ledger: &pcgen_core::encounter_ledger::EncounterLedger,
) {
    assert_eq!(ledger.prepared_spell_spent("Wizard:1:Magic Missile"), 2);
    assert_eq!(ledger.weekly_resource_spent("paladin_remove_disease"), 1);
    assert_eq!(ledger.weekly_resource_spent("monk_quivering_palm"), 1);
    assert_eq!(ledger.weekly_resource_spent("spirit_shaman_recall"), 2);
    assert_eq!(ledger.weekly_resource_spent("sacred_spell:dispel_evil"), 3);
    assert_eq!(
        ledger.exorcised_remaining("victim_a", "ghost_b"),
        Some(43_200)
    );
    assert_eq!(ledger.encounter_cooldown_until("breath"), Some(144));
    assert_eq!(ledger.encounter_last_used("smite"), Some(114));
    assert!(ledger.encounter_rage_used());
    assert_eq!(ledger.encounter_feint_until("goblin"), Some(126));
    assert_eq!(
        ledger.encounter_fear_immunity_until("dragon_fear"),
        Some(86_520)
    );
    assert_eq!(ledger.samurai_kiai_bonus(), Some(4));
    assert_eq!(ledger.air_commands().get("air_elem"), Some(&5));
    assert_eq!(ledger.pending_quivering_palm(), Some("boss_ogre"));
    assert_eq!(
        ledger.next_incorporeal_melee(),
        Some(("wraith".to_string(), 120, 62))
    );
    assert_eq!(ledger.hexblade_curse_turn(), Some(7));
    assert_eq!(
        ledger.countersong_retry_until("song_1", "bard_ally"),
        Some(132)
    );
    assert_eq!(ledger.native_attack_roll_turn(), Some(8));
    assert_eq!(ledger.mounted_combat_used_turn(), Some(9));
    assert_eq!(ledger.ordinary_movement_turn(), Some(10));
    assert!(ledger.has_knight_foe_turn("ogre", "t3"));
    assert!(ledger.has_knight_foe_turn("troll", "t4"));
    assert_eq!(ledger.samurai_kiai_turn(), Some(11));
    assert!(ledger.has_samurai_native_draw_event("katana_draw_1"));
    assert_eq!(
        ledger
            .power_attack_round()
            .map(|pa| (pa.own_turn, pa.penalty)),
        Some((8, 3))
    );
    assert_eq!(
        ledger
            .air_effect("earth_elem")
            .map(|e| (e.rounds, e.effective_hit_dice)),
        Some((9, Some(4)))
    );
    assert_eq!(ledger.stunning_fist_used_turn(), Some(12));
    assert_eq!(ledger.dimension_door_actions_until(), Some(132));
    assert_eq!(ledger.dimension_door_action_turn(), Some(12));
    assert_eq!(ledger.quivering_palm_until("boss_ogre"), Some(604_800));
    assert_eq!(
        ledger
            .ascetic_mage_empowerment()
            .map(|e| (e.bonus, e.expires, e.ends_at_turn)),
        Some((2, 150, 14))
    );
    assert_eq!(ledger.spell_defense_time("src_1", "def_1"), Some(120));
    assert_eq!(
        ledger
            .lurk_ghost_touch()
            .map(|g| (g.activated_turn, g.expires)),
        Some((Some(3), 132))
    );
    assert_eq!(
        ledger
            .lurk_ignore_concealment()
            .map(|g| (g.activated_turn, g.expires)),
        Some((Some(4), 138))
    );
    assert_eq!(
        ledger
            .lurk_deceptive_strike()
            .map(|g| (g.activated_turn, g.expires)),
        Some((Some(5), 144))
    );
    assert_eq!(
        ledger
            .lurk_sneak_undead()
            .map(|g| (g.activated_turn, g.expires)),
        Some((Some(6), 150))
    );
    assert_eq!(
        ledger
            .lurk_sneak_constructs()
            .map(|g| (g.activated_turn, g.expires)),
        Some((Some(7), 156))
    );
    assert_eq!(
        ledger
            .lurk_power_drain()
            .map(|d| (d.activated_turn, d.expires, d.greater)),
        Some((8, 162, true))
    );
    let blocks = ledger.synaptic_blocks();
    assert_eq!(blocks.len(), 1);
    assert_eq!(blocks[0].target, "psion_foe");
    assert_eq!(blocks[0].ends_on_turn, Some(14));
    assert_eq!(
        ledger.repose_declaration().map(|r| (r.seconds, r.turn)),
        Some((120, 12))
    );
    assert_eq!(
        ledger
            .fate_mantle_melee()
            .map(|f| (f.target, f.class_id, f.seconds)),
        Some(("dragon".to_string(), "Ardent".to_string(), 120))
    );
    assert_eq!(
        ledger
            .fate_mantle_concentration()
            .map(|f| (f.class_id, f.seconds)),
        Some(("Ardent".to_string(), 120))
    );
    assert_eq!(ledger.samurai_advancement_lock(), Some("dishonored"));
    assert!(ledger.is_druid_prohibited_equipment_worn());
    assert_eq!(ledger.wild_shape_end_source(), Some("antimagic"));
    assert_eq!(
        ledger.disease_cure_blocks_for("ally"),
        vec!["mummy_rot".to_string()]
    );
}

fn assert_all_65_mirrors_hydrated(ledger: &pcgen_core::encounter_ledger::EncounterLedger) {
    assert_original_23_mirrors_hydrated(ledger);
    assert_newly_retired_42_mirrors_hydrated(ledger);
}

#[test]
fn upcasts_all_65_retired_class_play_mirrors_into_encounter_ledger_and_reserializes_cleanly() {
    for schema in [LEGACY_SAVE_SCHEMA, 2, SAVE_SCHEMA] {
        let payload = legacy_save_with_all_retired_mirrors(schema);
        let raw_bytes = encode_json(&payload);
        let (migrated_env, report) = match migrate_save_bytes(&raw_bytes) {
            Ok(pair) => pair,
            Err(err) => panic!("failed migrating legacy mirrors (schema {schema}): {err}"),
        };
        assert_eq!(report.from_schema, schema);
        assert_eq!(report.to_schema, SAVE_SCHEMA);
        assert_eq!(report.retired_fields_migrated.len(), 65);

        let loaded = match migrate_and_verify_bytes(&raw_bytes, &[]) {
            Ok(o) => o,
            Err(err) => panic!("failed upcasting legacy mirrors (schema {schema}): {err}"),
        };
        assert_eq!(loaded.envelope, migrated_env);
        assert_eq!(loaded.envelope.schema, SAVE_SCHEMA);
        assert_eq!(loaded.envelope.character.class_play.revision, 7);
        assert_eq!(
            loaded.envelope.character.class_play.scene.encounter.seconds,
            120
        );
        assert_all_65_mirrors_hydrated(&loaded.envelope.character.encounter_ledger);

        let reencoded_val = match serde_json::to_value(&loaded.envelope) {
            Ok(v) => v,
            Err(err) => panic!("failed re-serializing upcasted envelope: {err}"),
        };
        let cp = match reencoded_val
            .pointer("/character/class_play")
            .and_then(serde_json::Value::as_object)
        {
            Some(obj) => obj,
            None => panic!("re-serialized envelope missing /character/class_play object"),
        };
        for key in RETIRED_TOP_LEVEL_CLASS_PLAY_KEYS {
            assert!(
                !cp.contains_key(*key),
                "re-serialized class_play must not contain retired mirror key `{key}`"
            );
        }
        if let Some(res) = cp.get("resources").and_then(serde_json::Value::as_object) {
            for key in RETIRED_RESOURCE_KEYS {
                assert!(
                    !res.contains_key(*key),
                    "re-serialized class_play.resources must not contain retired key `{key}`"
                );
            }
        }
        if let Some(tactics) = cp.get("tactics").and_then(serde_json::Value::as_object) {
            for key in RETIRED_TACTICS_KEYS {
                assert!(
                    !tactics.contains_key(*key),
                    "re-serialized class_play.tactics must not contain retired key `{key}`"
                );
            }
        }
        if let Some(enc) = cp.get("encounter").and_then(serde_json::Value::as_object) {
            for key in RETIRED_ENCOUNTER_KEYS {
                assert!(
                    !enc.contains_key(*key),
                    "re-serialized class_play.encounter must not contain retired key `{key}`"
                );
            }
        }

        // Pure `pcgen-builder` accepts the migrated schema-3 save with zero shims!
        let reencoded_bytes = encode_json(&reencoded_val);
        let reloaded = match load_current_and_verify_bytes(&reencoded_bytes, &[]) {
            Ok(o) => o,
            Err(err) => panic!("pure builder load of migrated save failed: {err}"),
        };
        assert_eq!(
            reloaded.envelope.character.encounter_ledger,
            loaded.envelope.character.encounter_ledger
        );
        assert_all_65_mirrors_hydrated(&reloaded.envelope.character.encounter_ledger);
    }
}

#[test]
fn authoritative_encounter_ledger_takes_precedence_and_malformed_retired_mirror_fails_closed() {
    let mut existing = pcgen_core::encounter_ledger::EncounterLedger::default();
    existing.set_air_domain_spent(5);
    existing.set_pending_smite_target(Some("lich"));
    existing.set_druid_equipment_lockout_until(Some(99_999));
    existing.set_samurai_kiai_bonus(Some(9));
    existing.set_prepared_spell_spent("Wizard:1:Magic Missile", 4);
    existing.set_encounter_feint("goblin", 999);

    let mut payload = legacy_save_with_all_retired_mirrors(SAVE_SCHEMA);
    let existing_val = match serde_json::to_value(&existing) {
        Ok(v) => v,
        Err(err) => panic!("serialize existing ledger failed: {err}"),
    };
    payload["character"]["encounter_ledger"] = existing_val;

    let bytes = encode_json(&payload);
    let loaded = match migrate_and_verify_bytes(&bytes, &[]) {
        Ok(o) => o,
        Err(err) => panic!("load precedence payload failed: {err}"),
    };
    let ledger = &loaded.envelope.character.encounter_ledger;
    assert_eq!(ledger.air_domain_spent(), 5);
    assert_eq!(ledger.pending_smite_target(), Some("lich"));
    assert_eq!(ledger.druid_equipment_lockout_until(), Some(99_999));
    assert_eq!(ledger.samurai_kiai_bonus(), Some(9));
    assert_eq!(ledger.prepared_spell_spent("Wizard:1:Magic Missile"), 4);
    assert_eq!(ledger.encounter_feint_until("goblin"), Some(999));
    assert_eq!(ledger.cleric_domain_slot_spent(1), 1);
    assert!(ledger.is_warlock_supernatural_suppressed());
    assert_eq!(ledger.hexblade_curse_turn(), Some(7));

    let mut malformed = legacy_save_with_all_retired_mirrors(SAVE_SCHEMA);
    malformed["character"]["class_play"]["air_spent"] = serde_json::json!("not_a_number");
    let bad_bytes = encode_json(&malformed);
    assert!(matches!(
        migrate_and_verify_bytes(&bad_bytes, &[]),
        Err(MigrateError::MalformedLegacyField { path, .. }) if path == "class_play.air_spent"
    ));

    let mut bad_turn = legacy_save_with_all_retired_mirrors(SAVE_SCHEMA);
    bad_turn["character"]["class_play"]["samurai_kiai_turn"] = serde_json::json!("bad_turn");
    assert!(matches!(
        migrate_and_verify_bytes(&encode_json(&bad_turn), &[]),
        Err(MigrateError::MalformedLegacyField { path, .. }) if path == "class_play.samurai_kiai_turn"
    ));

    let mut bad_res = legacy_save_with_all_retired_mirrors(SAVE_SCHEMA);
    bad_res["character"]["class_play"]["resources"]["prepared_spent"] =
        serde_json::json!("not_a_map");
    assert!(matches!(
        migrate_and_verify_bytes(&encode_json(&bad_res), &[]),
        Err(MigrateError::MalformedLegacyField { path, .. })
            if path == "class_play.resources.prepared_spent"
    ));

    let mut bad_enc = legacy_save_with_all_retired_mirrors(SAVE_SCHEMA);
    bad_enc["character"]["class_play"]["encounter"]["rage_used"] = serde_json::json!("not_a_bool");
    assert!(matches!(
        migrate_and_verify_bytes(&encode_json(&bad_enc), &[]),
        Err(MigrateError::MalformedLegacyField { path, .. })
            if path == "class_play.encounter.rage_used"
    ));
}

#[test]
fn ancestry_upcast_inherits_lich_template_idempotently_and_fails_closed_on_malformed_flag() {
    let mut payload = legacy_schema_2_json("dread-necro");
    let mut cp = pcgen_core::class_play::ClassPlay::default();
    cp.divine.necromancy.lich = true;
    payload["character"]["class_play"] = match serde_json::to_value(&cp) {
        Ok(v) => v,
        Err(err) => panic!("serialize ClassPlay with lich=true failed: {err}"),
    };
    let bytes = encode_json(&payload);
    let (envelope, report) = match migrate_save_bytes(&bytes) {
        Ok(pair) => pair,
        Err(err) => panic!("lich ancestry upcast failed: {err}"),
    };
    let expected_level = envelope.character.total_level().max(1);
    assert!(envelope.character.acquired_templates.iter().any(|step| {
        step.template_id.eq_ignore_ascii_case("Lich") && step.acquired_at_level == expected_level
    }));
    assert!(!envelope
        .character
        .templates
        .iter()
        .any(|t| t.eq_ignore_ascii_case("Lich")));
    assert!(report
        .retired_fields_migrated
        .contains(&"class_play.necromancy.lich".to_string()));

    // Second pass is strictly idempotent: no duplicate `"Lich"` entry.
    let reencoded = match serde_json::to_vec(&envelope) {
        Ok(b) => b,
        Err(err) => panic!("re-encode failed: {err}"),
    };
    let (second_env, second_report) = match migrate_save_bytes(&reencoded) {
        Ok(pair) => pair,
        Err(err) => panic!("second pass failed: {err}"),
    };
    assert_eq!(
        second_env
            .character
            .acquired_templates
            .iter()
            .filter(|step| step.template_id.eq_ignore_ascii_case("Lich"))
            .count(),
        1
    );
    assert!(!second_report.changed());

    // Non-boolean `lich` value fails closed.
    payload["character"]["class_play"]["necromancy"]["lich"] = serde_json::json!("yes_please");
    let bad_bytes = encode_json(&payload);
    assert!(matches!(
        migrate_save_bytes(&bad_bytes),
        Err(MigrateError::MalformedLegacyField { path, .. })
            if path == "class_play.necromancy.lich"
    ));
}

#[test]
fn migrates_legacy_bundles_and_repository_directories_and_cli_binary() {
    let guard = TempDirGuard::new("bundle-dir-and-cli");

    // 1. Bundle migration (mixed schema 1 + schema 2 + schema 3 with retired mirrors).
    let bundle_val = serde_json::json!({
        "schema": 2,
        "application_version": "0.1.0",
        "characters": [
            legacy_schema_1_json("bundle-s1"),
            legacy_schema_2_json("bundle-s2"),
            legacy_save_with_all_retired_mirrors(SAVE_SCHEMA),
        ]
    });
    let bundle_bytes = encode_json(&bundle_val);
    let (envelopes, reports) = match migrate_bundle_bytes(&bundle_bytes) {
        Ok(pair) => pair,
        Err(err) => panic!("migrate_bundle_bytes failed: {err}"),
    };
    assert_eq!(envelopes.len(), 3);
    assert_eq!(reports.len(), 3);
    assert!(envelopes.iter().all(|e| e.schema == SAVE_SCHEMA));
    assert_eq!(envelopes[0].character.total_level(), 3);
    assert_all_65_mirrors_hydrated(&envelopes[2].character.encounter_ledger);

    let bundle_in = guard.path().join("legacy-bundle.json");
    let bundle_out = guard.path().join("migrated-bundle.json");
    write_json(&bundle_in, &bundle_val);
    let file_outcome = match migrate_file(&bundle_in, Some(&bundle_out), false) {
        Ok(o) => o,
        Err(err) => panic!("migrate_file on bundle failed: {err}"),
    };
    assert_eq!(file_outcome.kind, SavePayloadKind::Bundle);
    assert!(file_outcome.changed);
    assert!(file_outcome.wrote);
    let migrated_bundle_raw = match fs::read_to_string(&bundle_out) {
        Ok(s) => s,
        Err(err) => panic!("read migrated bundle failed: {err}"),
    };
    let migrated_bundle_json: serde_json::Value = match serde_json::from_str(&migrated_bundle_raw) {
        Ok(v) => v,
        Err(err) => panic!("parse migrated bundle failed: {err}"),
    };
    assert_eq!(
        migrated_bundle_json["schema"],
        serde_json::json!(SAVE_SCHEMA)
    );

    // 2. Repository directory migration (dry-run preserves legacy files; real run upgrades live + .history).
    let repo_dir = guard.path().join("repo");
    write_json(
        &repo_dir.join("legacy-hero.json"),
        &legacy_schema_2_json("legacy-hero"),
    );
    write_json(
        &repo_dir.join(".history/legacy-hero/000001.json"),
        &legacy_schema_1_json("legacy-hero"),
    );
    let clean_env = NativeSaveEnvelope::new(
        CharacterDraft {
            id: "already-clean".to_string(),
            name: "Already Clean".to_string(),
            race_id: "Human".to_string(),
            ..CharacterDraft::default()
        },
        "fp-clean",
        None,
    );
    let repo = CharacterRepository::new(&repo_dir);
    if let Err(err) = repo.save(&clean_env) {
        panic!("saving clean_env failed: {err}");
    }

    // Dry-run reports 2 legacy files needing migration + 1 unchanged, without touching disk.
    let dry = match migrate_repository_dir(&repo_dir, true) {
        Ok(s) => s,
        Err(err) => panic!("dry-run directory migration failed: {err}"),
    };
    assert!(dry.dry_run);
    assert_eq!(dry.scanned, 3);
    assert_eq!(dry.migrated, 2);
    assert_eq!(dry.unchanged, 1);
    assert!(matches!(
        repo.load("legacy-hero"),
        Err(BuilderError::LegacySchemaRequiresMigration { found: 2, .. })
    ));

    // Real migration upgrades both live and `.history` saves in place so pure builder loads cleanly!
    let live = match migrate_repository_dir(&repo_dir, false) {
        Ok(s) => s,
        Err(err) => panic!("in-place directory migration failed: {err}"),
    };
    assert!(!live.dry_run);
    assert_eq!(live.migrated, 2);
    assert_eq!(live.unchanged, 1);

    let loaded_pure = match repo.load("legacy-hero") {
        Ok(env) => env,
        Err(err) => panic!("pure builder load after directory migration failed: {err}"),
    };
    assert_eq!(loaded_pure.schema, SAVE_SCHEMA);
    let restored_history = match repo.peek_undo("legacy-hero") {
        Ok(env) => env,
        Err(err) => panic!("pure builder peek_undo after directory migration failed: {err}"),
    };
    assert_eq!(restored_history.schema, SAVE_SCHEMA);
    assert_eq!(restored_history.character.total_level(), 3);

    // 3. Standalone binary `pcgen-save-migrate --in ... --out ... --json`.
    let bin_in = guard.path().join("cli-legacy.json");
    let bin_out = guard.path().join("cli-migrated.json");
    write_json(&bin_in, &legacy_save_with_all_retired_mirrors(2));
    let output = match Command::new(env!("CARGO_BIN_EXE_pcgen-save-migrate"))
        .args([
            "--in",
            bin_in.to_string_lossy().as_ref(),
            "--out",
            bin_out.to_string_lossy().as_ref(),
            "--json",
        ])
        .output()
    {
        Ok(o) => o,
        Err(err) => panic!("failed spawning pcgen-save-migrate binary: {err}"),
    };
    assert!(
        output.status.success(),
        "pcgen-save-migrate failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let cli_report: serde_json::Value = match serde_json::from_slice(&output.stdout) {
        Ok(v) => v,
        Err(err) => panic!("failed parsing CLI JSON report: {err}"),
    };
    assert_eq!(cli_report["target"], "file");
    assert_eq!(cli_report["wrote"], serde_json::json!(true));
    let out_bytes = match fs::read(&bin_out) {
        Ok(b) => b,
        Err(err) => panic!("reading migrated CLI output failed: {err}"),
    };
    let pure_check = match load_current_and_verify_bytes(&out_bytes, &[]) {
        Ok(o) => o,
        Err(err) => panic!("pure builder verification of CLI output failed: {err}"),
    };
    assert_eq!(pure_check.envelope.schema, SAVE_SCHEMA);
    assert_all_65_mirrors_hydrated(&pure_check.envelope.character.encounter_ledger);
}
