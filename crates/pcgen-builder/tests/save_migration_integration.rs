//! Integration tests for `SAVE_SCHEMA 2 -> 3` upcasting, minimal `ExtensionPin`
//! computation, fail-closed missing-extension quarantine, and SHA-256 drift notices.

use pcgen_builder::{
    load_and_verify_bytes, AuditNotice, BuilderError, CharacterRepository, Diagnostic,
    DomainQuarantineStatus, NativeSaveEnvelope, LEGACY_SAVE_SCHEMA, SAVE_SCHEMA,
};
use pcgen_core::coords::{ExtensionPackId, LensId};
use pcgen_core::decisions::DecisionRecord;
use pcgen_core::rule_lens::{HorizonLens, SkillCutLens};
use pcgen_core::AdvancementFrame;
use pcgen_engine_core::{CharacterDraft, CharacterSnapshot, DomainValidity, SnapshotDomain};
use pcgen_import::books::extension_loader::load_extension_pack;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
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

#[test]
fn upcasts_legacy_schema_2_save_deterministically_and_losslessly() {
    let guard = TempDirGuard::new("v2-upcast");
    let repo = CharacterRepository::new(guard.path());

    // Hand-authored schema 2 payload (missing v3 fields `required_extensions`, `horizon_lens`, etc.).
    let legacy_json = serde_json::json!({
        "schema": LEGACY_SAVE_SCHEMA,
        "application_version": "0.1.0",
        "rules_fingerprint": "fnv1a64:legacyfp",
        "data_ref": "legacy-ref",
        "pcc": null,
        "character": {
            "id": "legacy-hero",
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
    });
    let encoded = match serde_json::to_vec_pretty(&legacy_json) {
        Ok(b) => b,
        Err(err) => panic!("failed serializing legacy json: {err}"),
    };
    if let Err(err) = fs::write(guard.path().join("legacy-hero.json"), &encoded) {
        panic!("failed writing legacy save: {err}");
    }

    // Deterministic upcast across repeated loads.
    let first = match repo.load_with_extensions("legacy-hero", &[]) {
        Ok(v) => v,
        Err(err) => panic!("expected schema 2 load to succeed: {err}"),
    };
    let second = match repo.load_with_extensions("legacy-hero", &[]) {
        Ok(v) => v,
        Err(err) => panic!("expected repeated schema 2 load to succeed: {err}"),
    };
    assert_eq!(first, second);
    assert_eq!(first.envelope.schema, SAVE_SCHEMA);
    assert_eq!(first.migrated_from_schema, Some(LEGACY_SAVE_SCHEMA));
    assert!(first.diagnostics.is_empty());
    assert!(!first.is_quarantined());
    assert_eq!(
        first.audit_notices,
        vec![AuditNotice::UpcastedSchema {
            from: LEGACY_SAVE_SCHEMA,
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

    // Schema 1 and future schema (SAVE_SCHEMA + 1) are rejected cleanly.
    let mut bad_old = legacy_json.clone();
    bad_old["schema"] = serde_json::json!(1);
    if let Err(err) = fs::write(
        guard.path().join("too-old.json"),
        match serde_json::to_vec(&bad_old) {
            Ok(b) => b,
            Err(err) => panic!("serialize bad_old failed: {err}"),
        },
    ) {
        panic!("write too-old failed: {err}");
    }
    assert!(matches!(
        repo.load("too-old"),
        Err(BuilderError::UnsupportedSchema { found: 1, max }) if max == SAVE_SCHEMA
    ));

    let mut bad_new = legacy_json;
    bad_new["schema"] = serde_json::json!(SAVE_SCHEMA + 1);
    if let Err(err) = fs::write(
        guard.path().join("too-new.json"),
        match serde_json::to_vec(&bad_new) {
            Ok(b) => b,
            Err(err) => panic!("serialize bad_new failed: {err}"),
        },
    ) {
        panic!("write too-new failed: {err}");
    }
    assert!(matches!(
        repo.load("too-new"),
        Err(BuilderError::UnsupportedSchema { found, max }) if found == SAVE_SCHEMA + 1 && max == SAVE_SCHEMA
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

    // Opening later with ZERO mounted extensions succeeds with zero diagnostics or suppression.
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

    // 1. Mounted with exact matching SHA-256: completely clean!
    let clean = match repo.load_with_extensions("baron-valerie", &mounted) {
        Ok(o) => o,
        Err(err) => panic!("load with mounted extension failed: {err}"),
    };
    assert!(!clean.is_quarantined());
    assert!(clean.diagnostics.is_empty());
    assert!(clean.audit_notices.is_empty());
    assert!(clean.suppressed_domains().is_empty());

    // 2. Opened WITHOUT extensions/pf1_crpg: fail-closed quarantine, ZERO data stripped!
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

    // Character ranks, choices, decisions, and active_lens_id remain 100% intact!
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

    // Applying quarantine to a CharacterSnapshot suppresses Skills & General while preserving Combat.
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

    // 3. Opened WITH pf1_crpg whose content_sha256 has drifted: non-fatal AuditNotice!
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

    // Case A: Legacy / unpinned save referencing an extension symbol (no required_extensions pin)
    // opened WHILE the extension IS mounted -> MUST NOT emit false-positive ExtensionHashChanged!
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
    let loaded_mounted = match load_and_verify_bytes(&raw_bytes, &mounted) {
        Ok(o) => o,
        Err(err) => panic!("load_and_verify_bytes failed: {err}"),
    };
    assert!(!loaded_mounted.is_quarantined());
    assert!(
        loaded_mounted.audit_notices.is_empty(),
        "unpinned symbol with mounted extension must not trigger ExtensionHashChanged: {:?}",
        loaded_mounted.audit_notices
    );

    // Case B: Extension symbol referenced only inside a nested subordinate's master_grants ->
    // opening WITHOUT the extension MUST quarantine SnapshotDomain::Companions!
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
    let sub_quarantined = match load_and_verify_bytes(&sub_bytes, &[]) {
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
    "cleric_domain_slots_spent",
    "air_spent",
    "pending_smite_target",
    "hexblade_curse_save_immunity",
    "hexblade_unluck_until",
    "druid_equipment_lockout_until",
    "draconic_vigor_last_turn",
    "fascinate_immunity",
    "spirit_possession_bans",
    "frightful_presence_save_immunity",
    "hexblade_supernatural_suppressed",
    "paladin_courage_suppression",
    "paladin_courage_suppressions",
    "favored_soul_suppression",
    "divine_mind_aura_suppression",
    "bard_suggestion_suppressions",
    "monk_ki_strike_suppressions",
    "monk_diamond_body_suppressions",
];

const RETIRED_RESOURCE_KEYS: &[&str] = &["instant_spent", "sudden_spent", "wings_seconds"];
const RETIRED_TACTICS_KEYS: &[&str] = &["spellthief_next_swift", "warlock_supernatural_suppressed"];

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

fn assert_all_23_mirrors_hydrated(ledger: &pcgen_core::encounter_ledger::EncounterLedger) {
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

#[test]
fn upcasts_all_23_retired_class_play_mirrors_into_encounter_ledger_and_reserializes_cleanly() {
    for schema in [LEGACY_SAVE_SCHEMA, SAVE_SCHEMA] {
        let payload = legacy_save_with_all_retired_mirrors(schema);
        let raw_bytes = match serde_json::to_vec(&payload) {
            Ok(b) => b,
            Err(err) => panic!("failed serializing legacy mirror payload (schema {schema}): {err}"),
        };
        let loaded = match load_and_verify_bytes(&raw_bytes, &[]) {
            Ok(o) => o,
            Err(err) => panic!("failed upcasting legacy mirrors (schema {schema}): {err}"),
        };
        assert_eq!(loaded.envelope.schema, SAVE_SCHEMA);
        assert_eq!(loaded.envelope.character.class_play.revision, 7);
        assert_eq!(
            loaded.envelope.character.class_play.scene.encounter.seconds,
            120
        );
        assert_all_23_mirrors_hydrated(&loaded.envelope.character.encounter_ledger);

        // Re-serialization must emit clean SAVE_SCHEMA = 3 JSON with ZERO retired ClassPlay keys.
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

        // Second round-trip from clean JSON preserves every EncounterLedger value identically.
        let reencoded_bytes = match serde_json::to_vec(&reencoded_val) {
            Ok(b) => b,
            Err(err) => panic!("failed encoding clean envelope bytes: {err}"),
        };
        let reloaded = match load_and_verify_bytes(&reencoded_bytes, &[]) {
            Ok(o) => o,
            Err(err) => panic!("failed second round-trip load: {err}"),
        };
        assert_eq!(
            reloaded.envelope.character.encounter_ledger,
            loaded.envelope.character.encounter_ledger
        );
        assert_all_23_mirrors_hydrated(&reloaded.envelope.character.encounter_ledger);
    }
}

#[test]
fn authoritative_encounter_ledger_takes_precedence_and_malformed_retired_mirror_fails_closed() {
    let mut existing = pcgen_core::encounter_ledger::EncounterLedger::default();
    existing.set_air_domain_spent(5);
    existing.set_pending_smite_target(Some("lich"));
    existing.set_druid_equipment_lockout_until(Some(99_999));

    let mut payload = legacy_save_with_all_retired_mirrors(SAVE_SCHEMA);
    let existing_val = match serde_json::to_value(&existing) {
        Ok(v) => v,
        Err(err) => panic!("serialize existing ledger failed: {err}"),
    };
    payload["character"]["encounter_ledger"] = existing_val;

    let bytes = match serde_json::to_vec(&payload) {
        Ok(b) => b,
        Err(err) => panic!("serialize precedence payload failed: {err}"),
    };
    let loaded = match load_and_verify_bytes(&bytes, &[]) {
        Ok(o) => o,
        Err(err) => panic!("load precedence payload failed: {err}"),
    };
    let ledger = &loaded.envelope.character.encounter_ledger;
    assert_eq!(ledger.air_domain_spent(), 5);
    assert_eq!(ledger.pending_smite_target(), Some("lich"));
    assert_eq!(ledger.druid_equipment_lockout_until(), Some(99_999));
    // Non-conflicting retired fields still hydrate cleanly alongside existing entries.
    assert_eq!(ledger.cleric_domain_slot_spent(1), 1);
    assert!(ledger.is_warlock_supernatural_suppressed());

    // Malformed retired mirror values fail closed with BuilderError::Json rather than silently dropping data.
    let mut malformed = legacy_save_with_all_retired_mirrors(SAVE_SCHEMA);
    malformed["character"]["class_play"]["air_spent"] = serde_json::json!("not_a_number");
    let bad_bytes = match serde_json::to_vec(&malformed) {
        Ok(b) => b,
        Err(err) => panic!("serialize malformed payload failed: {err}"),
    };
    assert!(matches!(
        load_and_verify_bytes(&bad_bytes, &[]),
        Err(BuilderError::Json(_))
    ));
}
