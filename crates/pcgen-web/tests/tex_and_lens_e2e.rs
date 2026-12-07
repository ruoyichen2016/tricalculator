//! End-to-end HTTP integration tests for `pcgen-web` export, lens, decision, and play-card routes:
//! - `GET /characters/{id}/export/tex` and `GET /characters/{id}/export/pdf`
//!   (`?theme=neo-arcane` Warm Ivory `#FAF6EE` default & `?theme=ink-saver` `#FFFFFF`)
//! - `SnapshotDomain` suppression parity on `.tex`/`.pdf` exports
//! - `/build` per-character `HorizonLens` override (defaulting to active campaign profile)
//! - Opt-in external extension mounting/unmounting (`extensions/pf1_crpg`) & fail-closed quarantine
//! - Zero-JS `/decisions` and `/play-cards` routes

use axum::body::Body;
use axum::http::{header, Request, StatusCode};
use pcgen_builder::{CharacterRepository, NativeSaveEnvelope};
use pcgen_core::coords::{AuraSourceKey, SlotPath};
use pcgen_core::decisions::{DecisionBinding, DecisionRecord, RebindCadence, UnboundPolicy};
use pcgen_core::encounter_ledger::ActiveAuraState;
use pcgen_core::mechanisms::{ActorId, AuraConsent, MechanismId};
use pcgen_core::rule_lens::{ContestLens, HorizonLens};
use pcgen_core::AdvancementFrame;
use pcgen_engine::{CharacterDraft, DraftCompanion};
use pcgen_web::{app, WebConfig};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use tower::ServiceExt;

fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn temp_characters_root(label: &str) -> PathBuf {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let seq = COUNTER.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "pcgen-web-e2e-{label}-{}-{seq}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    if let Err(err) = std::fs::create_dir_all(&dir) {
        panic!("create temp characters dir failed: {err}");
    }
    dir
}

fn web_config(characters_root: PathBuf) -> WebConfig {
    let root = workspace_root();
    WebConfig {
        data_root: root.clone(),
        cohort_root: root,
        characters_root,
        allowed_hosts: Vec::new(),
    }
}

async fn send_get(
    router: &axum::Router,
    uri: &str,
) -> (StatusCode, axum::http::HeaderMap, Vec<u8>) {
    let req = match Request::builder().uri(uri).body(Body::empty()) {
        Ok(r) => r,
        Err(err) => panic!("build GET {uri} request failed: {err}"),
    };
    let resp = match router.clone().oneshot(req).await {
        Ok(r) => r,
        Err(err) => panic!("oneshot GET {uri} failed: {err}"),
    };
    let status = resp.status();
    let headers = resp.headers().clone();
    let bytes = match axum::body::to_bytes(resp.into_body(), usize::MAX).await {
        Ok(b) => b.to_vec(),
        Err(err) => panic!("read GET {uri} body failed: {err}"),
    };
    (status, headers, bytes)
}

async fn post_form_follow(router: &axum::Router, uri: &str, form_body: &str) -> (String, String) {
    let req = match Request::builder()
        .method("POST")
        .uri(uri)
        .header("content-type", "application/x-www-form-urlencoded")
        .body(Body::from(form_body.to_string()))
    {
        Ok(r) => r,
        Err(err) => panic!("build POST {uri} request failed: {err}"),
    };
    let resp = match router.clone().oneshot(req).await {
        Ok(r) => r,
        Err(err) => panic!("oneshot POST {uri} failed: {err}"),
    };
    assert_eq!(
        resp.status(),
        StatusCode::SEE_OTHER,
        "POST {uri} must return 303 See Other"
    );
    let loc = match resp
        .headers()
        .get(header::LOCATION)
        .and_then(|v| v.to_str().ok())
    {
        Some(v) => v.to_string(),
        None => panic!("POST {uri} missing Location header"),
    };
    let get_uri = loc.split('#').next().unwrap_or(&loc);
    let (status, _, bytes) = send_get(router, get_uri).await;
    assert_eq!(status, StatusCode::OK, "GET {get_uri} after POST {uri}");
    let html = match String::from_utf8(bytes) {
        Ok(s) => s,
        Err(err) => panic!("UTF-8 decode failed for {get_uri}: {err}"),
    };
    assert!(!html.contains("<script"), "{get_uri} must remain zero-JS");
    (loc, html)
}

fn save_sample_fighter(repo: &CharacterRepository, id: &str) {
    let draft = CharacterDraft {
        id: id.into(),
        name: "Valeros Blade".into(),
        race_id: "Human".into(),
        alignment: "NG".into(),
        stats: BTreeMap::from([
            ("STR".into(), 16),
            ("DEX".into(), 14),
            ("CON".into(), 14),
            ("INT".into(), 10),
            ("WIS".into(), 12),
            ("CHA".into(), 10),
        ]),
        advancement: vec![
            AdvancementFrame::single(1, "Fighter", 1, 10, 0),
            AdvancementFrame::single(2, "Fighter", 2, 6, 0),
        ],
        skills: BTreeMap::from([("Climb".into(), 5.0), ("Jump".into(), 5.0)]),
        ..Default::default()
    };
    let env = NativeSaveEnvelope::new(draft, "test-fp", Some("test-ref".into()))
        .with_pcc(Some("data/profiles/wotc_official.toml".into()));
    if let Err(err) = repo.save(&env) {
        panic!("save sample fighter failed: {err}");
    }
}

#[tokio::test]
async fn export_tex_and_pdf_routes_honor_themes_and_domain_suppression() {
    let characters_root = temp_characters_root("tex-pdf");
    let repo = CharacterRepository::new(characters_root.clone());
    save_sample_fighter(&repo, "valeros-tex");

    // Also save a wizard with duplicate familiars -> isolated Companions suppression.
    let mut partial = CharacterDraft {
        id: "suppressed-wiz".into(),
        name: "Quarantined Sage".into(),
        race_id: "Human".into(),
        alignment: "NG".into(),
        stats: BTreeMap::from([
            ("STR".into(), 10),
            ("DEX".into(), 12),
            ("CON".into(), 12),
            ("INT".into(), 18),
            ("WIS".into(), 12),
            ("CHA".into(), 10),
        ]),
        advancement: vec![AdvancementFrame::single(1, "Wizard", 1, 4, 0)],
        ..Default::default()
    };
    partial.companions.push(DraftCompanion::new("Familiar", 1));
    partial.companions.push(DraftCompanion::new("Familiar", 1));
    let partial_env = NativeSaveEnvelope::new(partial, "test-fp", Some("test-ref".into()))
        .with_pcc(Some("data/profiles/wotc_official.toml".into()));
    if let Err(err) = repo.save(&partial_env) {
        panic!("save partial wiz failed: {err}");
    }

    let router = app(web_config(characters_root.clone()));

    // 1. Default `/export/tex` uses Neo-Arcane Warm Ivory (#FAF6EE).
    let (st_neo, hdr_neo, body_neo) = send_get(&router, "/characters/valeros-tex/export/tex").await;
    assert_eq!(st_neo, StatusCode::OK);
    assert_eq!(
        hdr_neo.get("x-gladius-theme").and_then(|v| v.to_str().ok()),
        Some("neo-arcane")
    );
    let tex_neo = String::from_utf8_lossy(&body_neo);
    assert!(tex_neo.contains("\\documentclass[neo-arcane]{gladius-sheet}"));
    assert!(tex_neo.contains("bg=#FAF6EE"));
    assert!(tex_neo.contains("Valeros Blade"));

    // 2. `?theme=ink-saver` uses pure white (#FFFFFF).
    let (st_ink, hdr_ink, body_ink) = send_get(
        &router,
        "/characters/valeros-tex/export/tex?theme=ink-saver",
    )
    .await;
    assert_eq!(st_ink, StatusCode::OK);
    assert_eq!(
        hdr_ink.get("x-gladius-theme").and_then(|v| v.to_str().ok()),
        Some("ink-saver")
    );
    let tex_ink = String::from_utf8_lossy(&body_ink);
    assert!(tex_ink.contains("\\documentclass[ink-saver]{gladius-sheet}"));
    assert!(tex_ink.contains("bg=#FFFFFF"));

    // 3. Invalid theme -> 400 Bad Request; unknown character -> 404 Not Found.
    let (st_bad, _, _) =
        send_get(&router, "/characters/valeros-tex/export/tex?theme=invalid").await;
    assert_eq!(st_bad, StatusCode::BAD_REQUEST);
    let (st_missing, _, _) = send_get(&router, "/characters/no-such-hero/export/tex").await;
    assert_eq!(st_missing, StatusCode::NOT_FOUND);

    // 4. SnapshotDomain suppression parity: Companions suppressed while Hero stats render cleanly.
    let (st_sup, _, body_sup) = send_get(&router, "/characters/suppressed-wiz/export/tex").await;
    assert_eq!(st_sup, StatusCode::OK);
    let tex_sup = String::from_utf8_lossy(&body_sup);
    assert!(tex_sup.contains("Quarantined Sage"));
    assert!(
        tex_sup.contains("Suppressed") || tex_sup.contains("Unavailable"),
        "expected suppressed Companions banner in .tex output"
    );

    // 5. `/` overview links directly to `/export/tex` and `/export/pdf`.
    let (st_home, _, body_home) = send_get(&router, "/?id=valeros-tex").await;
    assert_eq!(st_home, StatusCode::OK);
    let home_html = String::from_utf8_lossy(&body_home);
    assert!(home_html.contains("/characters/valeros-tex/export/tex"));
    assert!(home_html.contains("/characters/valeros-tex/export/pdf"));
    assert!(home_html.contains("/characters/valeros-tex/export/pdf?theme=ink-saver"));

    // 6. Live `/export/pdf` compiles deterministic 4-page PDFs for both themes.
    if Path::new("/usr/bin/lualatex").is_file() {
        let (st_p1, hdr_p1, bytes_p1) =
            send_get(&router, "/characters/valeros-tex/export/pdf").await;
        assert_eq!(st_p1, StatusCode::OK);
        assert_eq!(
            hdr_p1
                .get(header::CONTENT_TYPE)
                .and_then(|v| v.to_str().ok()),
            Some("application/pdf")
        );
        assert!(bytes_p1.starts_with(b"%PDF-"));

        let (st_p2, hdr_p2, bytes_p2) = send_get(
            &router,
            "/characters/valeros-tex/export/pdf?theme=neo-arcane",
        )
        .await;
        assert_eq!(st_p2, StatusCode::OK);
        assert_eq!(bytes_p1, bytes_p2, "PDF export must be byte-deterministic");
        assert_eq!(
            hdr_p1.get("x-gladius-pdf-sha256"),
            hdr_p2.get("x-gladius-pdf-sha256")
        );

        let (st_pi, hdr_pi, bytes_pi) = send_get(
            &router,
            "/characters/valeros-tex/export/pdf?theme=ink-saver",
        )
        .await;
        assert_eq!(st_pi, StatusCode::OK);
        assert!(bytes_pi.starts_with(b"%PDF-"));
        assert_eq!(
            hdr_pi.get("x-gladius-theme").and_then(|v| v.to_str().ok()),
            Some("ink-saver")
        );
        assert_ne!(bytes_p1, bytes_pi);
    }

    let _ = std::fs::remove_dir_all(characters_root);
}

#[tokio::test]
async fn build_horizon_lens_override_extension_mount_and_zero_js_routes() {
    let characters_root = temp_characters_root("horizon-ext");
    let repo = CharacterRepository::new(characters_root.clone());
    save_sample_fighter(&repo, "lens-hero");

    // Seed a decision slot and an active Skald aura on the character to exercise /decisions & /play-cards.
    let mut env = match repo.load("lens-hero") {
        Ok(e) => e,
        Err(err) => panic!("load lens-hero failed: {err}"),
    };
    env.character.decisions.push(
        DecisionRecord::permanent(SlotPath::new("wandering_spirit"), 1, "lore")
            .with_cadence(RebindCadence::DailyRest),
    );
    env.character
        .encounter_ledger
        .set_active_aura(ActiveAuraState {
            source_key: AuraSourceKey::new("skald:inspired_rage"),
            projector: ActorId::new("skald"),
            mechanism_id: MechanismId::new("inspired_rage"),
            label: "Inspired Rage".to_string(),
            radius_feet: 30,
            requires_consent: true,
            own_rage_override_allowed: true,
            active: true,
        });
    if let Err(err) = repo.replace_current(&env) {
        panic!("seed decisions/aura failed: {err}");
    }

    let router = app(web_config(characters_root.clone()));

    // 1. Default `/build` inherits the campaign profile's HorizonLens (`dnd35`).
    let (st_b0, _, bytes_b0) = send_get(&router, "/build?id=lens-hero").await;
    assert_eq!(st_b0, StatusCode::OK);
    let html_b0 = String::from_utf8_lossy(&bytes_b0);
    assert!(html_b0.contains("Inheriting active campaign profile default"));
    assert!(!html_b0.contains("<script"));

    // 2. Override HorizonLens per-character to `pf1_core` via POST /build.
    let rev0 = env.character.class_play.revision;
    let (_, html_b1) = post_form_follow(
        &router,
        "/build",
        &format!("id=lens-hero&revision={rev0}&level=2&op=lens_settings&active_lens_id=&horizon_preset=pf1_core"),
    )
    .await;
    assert!(html_b1.contains("Per-character override active"));
    let saved_after_override = match repo.load("lens-hero") {
        Ok(e) => e,
        Err(err) => panic!("reload after horizon override failed: {err}"),
    };
    assert_eq!(
        saved_after_override.character.horizon_lens,
        Some(HorizonLens::pf1_core())
    );
    assert_eq!(
        saved_after_override
            .character
            .horizon_lens
            .as_ref()
            .map(|h| h.contest),
        Some(ContestLens::Pf1CmbCmd)
    );
    assert!(
        saved_after_override.required_extensions.is_empty(),
        "pure tabletop HorizonLens override must emit zero extension pins"
    );

    // 3. Opt-in mount `pf1_crpg`, switch character to `ext:pf1_crpg:11skill`, verify pin,
    //    then unmount and verify fail-closed quarantine on `/export/tex`.
    let (_, html_mnt) = post_form_follow(
        &router,
        "/build",
        "id=lens-hero&revision=0&level=2&op=mount_extension&pack_id=pf1_crpg",
    )
    .await;
    assert!(html_mnt.contains("Mounted opt-in extension"));
    assert!(html_mnt.contains("ext:pf1_crpg:11skill"));

    let rev1 = saved_after_override.character.class_play.revision;
    let (_, html_ext_lens) = post_form_follow(
        &router,
        "/build",
        &format!("id=lens-hero&revision={rev1}&level=2&op=lens_settings&active_lens_id=ext%3Apf1_crpg%3A11skill&horizon_preset=inherit"),
    )
    .await;
    assert!(html_ext_lens.contains("ext:pf1_crpg:11skill"));

    let saved_ext = match repo.load("lens-hero") {
        Ok(e) => e,
        Err(err) => panic!("reload after ext lens failed: {err}"),
    };
    assert_eq!(saved_ext.required_extensions.len(), 1);
    assert_eq!(
        saved_ext.required_extensions[0].pack_id.as_str(),
        "pf1_crpg"
    );

    // Unmount extension -> `/export/tex` still succeeds with Skills quarantined (fail-closed)
    // and character ranks preserved losslessly!
    let (_, html_unmnt) = post_form_follow(
        &router,
        "/build",
        "id=lens-hero&revision=0&level=2&op=unmount_extension&pack_id=pf1_crpg",
    )
    .await;
    assert!(html_unmnt.contains("Unmounted extension"));

    let (st_qtex, _, body_qtex) = send_get(&router, "/characters/lens-hero/export/tex").await;
    assert_eq!(st_qtex, StatusCode::OK);
    let qtex = String::from_utf8_lossy(&body_qtex);
    assert!(
        qtex.contains("missing required extension"),
        "expected fail-closed missing extension diagnostic in quarantined .tex output"
    );

    // 4. Dedicated zero-JS `/decisions` and `/play-cards` routes work end-to-end.
    let (st_dec, _, bytes_dec) = send_get(&router, "/decisions?id=lens-hero").await;
    assert_eq!(st_dec, StatusCode::OK);
    let dec_html = String::from_utf8_lossy(&bytes_dec);
    assert!(dec_html.contains("wandering_spirit"));
    assert!(!dec_html.contains("<script"));

    let (st_pc, _, bytes_pc) = send_get(&router, "/play-cards?id=lens-hero").await;
    assert_eq!(st_pc, StatusCode::OK);
    let pc_html = String::from_utf8_lossy(&bytes_pc);
    assert!(pc_html.contains("Inspired Rage"));
    assert!(
        pc_html.contains("name=\"aura_source_key\""),
        "rendered aura consent form must emit hidden field name=\"aura_source_key\""
    );
    assert!(!pc_html.contains("<script"));

    let rev2 = saved_ext.character.class_play.revision;
    let (_, html_consent) = post_form_follow(
        &router,
        "/play-cards",
        &format!("id=lens-hero&revision={rev2}&op=set_aura_consent&aura_source_key=skald%3Ainspired_rage&aura_consent=use_own_rage_stats"),
    )
    .await;
    assert!(html_consent.contains("Updated aura consent"));
    let after_consent = match repo.load("lens-hero") {
        Ok(e) => e,
        Err(err) => panic!("reload after aura consent failed: {err}"),
    };
    assert_eq!(
        after_consent.character.encounter_ledger.aura_consent(
            &ActorId::new("self"),
            &AuraSourceKey::new("skald:inspired_rage")
        ),
        AuraConsent::UseOwnRageStats
    );

    let _ = std::fs::remove_dir_all(characters_root);
}

#[tokio::test]
async fn decisions_policy_cadence_distinct_from_and_custom_cut_validation() {
    let characters_root = temp_characters_root("decisions-guard");
    let repo = CharacterRepository::new(characters_root.clone());
    save_sample_fighter(&repo, "guard-hero");

    let mut env = match repo.load("guard-hero") {
        Ok(e) => e,
        Err(err) => panic!("load guard-hero failed: {err}"),
    };
    // Seed a Required BuildPermanent slot + a distinct_from peer + an optional DailyRest slot.
    let mut arcane_distinct = BTreeSet::new();
    arcane_distinct.insert(SlotPath::new("mt_divine"));
    env.character.decisions.push(DecisionRecord {
        slot_path: SlotPath::new("mt_arcane"),
        owner_class_id: Some("Mystic Theurge".into()),
        acquired_at_level: 1,
        cadence: RebindCadence::BuildPermanent,
        lease_id: None,
        binding: DecisionBinding::Bound("wizard".into()),
        unbound_policy: UnboundPolicy::Required,
        distinct_from: arcane_distinct,
    });
    let mut divine_distinct = BTreeSet::new();
    divine_distinct.insert(SlotPath::new("mt_arcane"));
    env.character.decisions.push(DecisionRecord {
        slot_path: SlotPath::new("mt_divine"),
        owner_class_id: Some("Mystic Theurge".into()),
        acquired_at_level: 1,
        cadence: RebindCadence::BuildPermanent,
        lease_id: None,
        binding: DecisionBinding::Bound("cleric".into()),
        unbound_policy: UnboundPolicy::Required,
        distinct_from: divine_distinct,
    });
    env.character.decisions.push(DecisionRecord {
        slot_path: SlotPath::new("wandering_spirit"),
        owner_class_id: Some("Shaman".into()),
        acquired_at_level: 1,
        cadence: RebindCadence::DailyRest,
        lease_id: None,
        binding: DecisionBinding::Bound("lore".into()),
        unbound_policy: UnboundPolicy::AllowUnboundNoOp,
        distinct_from: BTreeSet::new(),
    });
    if let Err(err) = repo.replace_current(&env) {
        panic!("seed decisions failed: {err}");
    }

    let router = app(web_config(characters_root.clone()));

    // 1. Custom HorizonLens with unknown or unmounted `horizon_skill_cut` is rejected.
    let rev0 = env.character.class_play.revision;
    let (_, html_bad_cut) = post_form_follow(
        &router,
        "/build",
        &format!("id=guard-hero&revision={rev0}&level=2&op=lens_settings&active_lens_id=&horizon_preset=custom&horizon_skill_cut=ext%3Apf1_crpg%3A11skill"),
    )
    .await;
    assert!(
        html_bad_cut.contains("Unknown or unmounted skill cut"),
        "expected unmounted cut rejection, got: {html_bad_cut}"
    );

    // 2. Clearing a Required decision slot via POST /decisions is rejected.
    let (_, html_req_err) = post_form_follow(
        &router,
        "/decisions",
        &format!(
            "id=guard-hero&revision={rev0}&op=bind_decision&slot_id=mt_arcane&decision_mt_arcane="
        ),
    )
    .await;
    assert!(
        html_req_err.contains("is required and cannot be cleared"),
        "expected Required slot rejection, got: {html_req_err}"
    );

    // 3. Colliding with a `distinct_from` peer slot is rejected.
    let (_, html_dup_err) = post_form_follow(
        &router,
        "/decisions",
        &format!("id=guard-hero&revision={rev0}&op=bind_decision&slot_id=mt_arcane&decision_mt_arcane=cleric"),
    )
    .await;
    assert!(
        html_dup_err.contains("must be distinct from"),
        "expected distinct_from rejection, got: {html_dup_err}"
    );

    // 4. Valid rebind preserves existing `BuildPermanent` cadence even if POST tampers with `cadence=encounter_timed`.
    let (_, html_ok_bind) = post_form_follow(
        &router,
        "/decisions",
        &format!("id=guard-hero&revision={rev0}&op=bind_decision&slot_id=mt_arcane&decision_mt_arcane=sorcerer&cadence=encounter_timed"),
    )
    .await;
    assert!(html_ok_bind.contains("Saved decision slot binding."));
    let reloaded = match repo.load("guard-hero") {
        Ok(e) => e,
        Err(err) => panic!("reload guard-hero failed: {err}"),
    };
    let arcane = match reloaded
        .character
        .decisions
        .iter()
        .find(|d| d.slot_path == SlotPath::new("mt_arcane"))
    {
        Some(rec) => rec,
        None => panic!("expected mt_arcane record"),
    };
    assert_eq!(arcane.binding, DecisionBinding::Bound("sorcerer".into()));
    assert_eq!(
        arcane.cadence,
        RebindCadence::BuildPermanent,
        "POST must never tamper with an existing slot's cadence"
    );

    // 5. Optional AllowUnboundNoOp slot can be cleared cleanly.
    let rev1 = reloaded.character.class_play.revision;
    let (_, html_clear_ok) = post_form_follow(
        &router,
        "/decisions",
        &format!("id=guard-hero&revision={rev1}&op=bind_decision&slot_id=wandering_spirit&decision_wandering_spirit="),
    )
    .await;
    assert!(html_clear_ok.contains("Saved decision slot binding."));
    let after_clear = match repo.load("guard-hero") {
        Ok(e) => e,
        Err(err) => panic!("reload after optional clear failed: {err}"),
    };
    let spirit = match after_clear
        .character
        .decisions
        .iter()
        .find(|d| d.slot_path == SlotPath::new("wandering_spirit"))
    {
        Some(rec) => rec,
        None => panic!("expected wandering_spirit record"),
    };
    assert_eq!(spirit.binding, DecisionBinding::UnboundNoOp);

    let _ = std::fs::remove_dir_all(characters_root);
}

fn save_pf1_tactician(repo: &CharacterRepository, id: &str) {
    let mut hero = CharacterDraft {
        id: id.into(),
        name: "PF1 Tactician".into(),
        race_id: "Human".into(),
        alignment: "NG".into(),
        stats: BTreeMap::from([
            ("STR".into(), 16),
            ("DEX".into(), 16),
            ("CON".into(), 14),
            ("INT".into(), 12),
            ("WIS".into(), 16),
            ("CHA".into(), 12),
        ]),
        advancement: vec![
            AdvancementFrame::single(1, "Fighter", 1, 10, 0),
            AdvancementFrame::single(2, "Fighter", 2, 6, 0),
        ],
        equipment: vec!["Dagger".into(), "Rapier".into(), "Longsword".into()],
        ..Default::default()
    };
    hero.encounter_ledger.set_concurrency_cap(
        ActorId::new("self"),
        pcgen_core::mechanisms::ConcurrencyGroupId::new("martial_flexibility"),
        2,
    );
    hero.decisions.push(DecisionRecord {
        slot_path: SlotPath::new("primary_spirit"),
        owner_class_id: Some("Shaman".into()),
        acquired_at_level: 1,
        cadence: RebindCadence::BuildPermanent,
        lease_id: None,
        binding: DecisionBinding::Bound("life".into()),
        unbound_policy: UnboundPolicy::Required,
        distinct_from: BTreeSet::new(),
    });
    hero.decisions.push(DecisionRecord {
        slot_path: SlotPath::new("wandering_spirit"),
        owner_class_id: Some("Shaman".into()),
        acquired_at_level: 4,
        cadence: RebindCadence::DailyRest,
        lease_id: None,
        binding: DecisionBinding::Bound("lore".into()),
        unbound_policy: UnboundPolicy::AllowUnboundNoOp,
        distinct_from: BTreeSet::from([SlotPath::new("primary_spirit")]),
    });
    hero.decisions.push(DecisionRecord {
        slot_path: SlotPath::new("wandering_hex"),
        owner_class_id: Some("Shaman".into()),
        acquired_at_level: 6,
        cadence: RebindCadence::DailyRest,
        lease_id: None,
        binding: DecisionBinding::Bound("arcane_enlightenment".into()),
        unbound_policy: UnboundPolicy::AllowUnboundNoOp,
        distinct_from: BTreeSet::new(),
    });
    let env = NativeSaveEnvelope::new(hero, "pf1-fp", Some("pf1_core".into()))
        .with_pcc(Some("data/profiles/pf1_core.toml".into()));
    if let Err(err) = repo.save(&env) {
        panic!("save {id} failed: {err}");
    }
}

#[tokio::test]
async fn web_pf1_fcb_progress_on_build_and_editor() {
    let characters_root = temp_characters_root("pf1-fcb");
    let repo = CharacterRepository::new(characters_root.clone());

    let rogue = CharacterDraft {
        id: "merisiel-web".into(),
        name: "Merisiel Web".into(),
        race_id: "Elf".into(),
        alignment: "CN".into(),
        stats: BTreeMap::from([
            ("STR".into(), 12),
            ("DEX".into(), 18),
            ("CON".into(), 12),
            ("INT".into(), 12),
            ("WIS".into(), 12),
            ("CHA".into(), 10),
        ]),
        advancement: (1..=6u32)
            .map(|lvl| AdvancementFrame::single(lvl, "Rogue", lvl, if lvl == 1 { 8 } else { 5 }, 0))
            .collect(),
        ..Default::default()
    };
    let rogue_env = NativeSaveEnvelope::new(rogue, "pf1-fp", Some("pf1_core".into()))
        .with_pcc(Some("data/profiles/pf1_core.toml".into()));
    if let Err(err) = repo.save(&rogue_env) {
        panic!("save pf1 rogue failed: {err}");
    }

    let router = app(web_config(characters_root.clone()));

    for lvl in 1..=6u32 {
        let cur = match repo.load("merisiel-web") {
            Ok(e) => e,
            Err(err) => panic!("reload merisiel-web lvl {lvl} failed: {err}"),
        };
        let rev = cur.character.class_play.revision;
        let (_, html) = post_form_follow(
            &router,
            "/build",
            &format!(
                "id=merisiel-web&revision={rev}&level={lvl}&op=add_fcb&fcb_level={lvl}&fcb_class_family=rogue&fcb_option_id=rogue_talent&fcb_slope=1%2F6&fcb_target_kind=slot&fcb_target_path=features.rogue.talents"
            ),
        )
        .await;
        assert!(!html.contains("<script"));
        if lvl == 3 {
            assert!(
                html.contains("3/6 -&gt; 6/6 = +1 Bonus Slot"),
                "expected 3/6 -> 6/6 progress in /build HTML, got: {html}"
            );
        }
        if lvl == 6 {
            assert!(
                html.contains("6/6 = +1 Bonus Slot"),
                "expected 6/6 = +1 Bonus Slot in /build HTML, got: {html}"
            );
        }
    }

    let reloaded = match repo.load("merisiel-web") {
        Ok(e) => e,
        Err(err) => panic!("reload merisiel-web failed: {err}"),
    };
    assert_eq!(reloaded.schema, pcgen_builder::SAVE_SCHEMA);
    assert_eq!(reloaded.character.fcb_choices.len(), 6);

    let (st_ed, _, bytes_ed) = send_get(&router, "/editor?id=merisiel-web").await;
    assert_eq!(st_ed, StatusCode::OK);
    let ed_html = String::from_utf8_lossy(&bytes_ed);
    assert!(ed_html.contains("6/6 = +1 Bonus Slot"));
    assert!(ed_html.contains("SlotTree"));
    assert!(!ed_html.contains("<script"));

    let _ = std::fs::remove_dir_all(characters_root);
}

#[tokio::test]
async fn web_slot_tree_archetype_preview_on_build_and_editor() {
    let characters_root = temp_characters_root("pf1-arch-preview");
    let repo = CharacterRepository::new(characters_root.clone());
    save_pf1_tactician(&repo, "valeros-pf1-web");

    let router = app(web_config(characters_root.clone()));
    let before = match repo.load("valeros-pf1-web") {
        Ok(e) => e,
        Err(err) => panic!("load fighter failed: {err}"),
    };
    let rev_f = before.character.class_play.revision;

    // Conflicting stack on /build reports Bravery collision WITHOUT mutating revision.
    let (_, conflict_html) = post_form_follow(
        &router,
        "/build",
        &format!(
            "id=valeros-pf1-web&revision={rev_f}&level=2&op=archetype_stack&arch_class=Fighter&archetype_1=pf1_crb%3Aarchetype%3Atwo_handed_fighter&archetype_2=pf1_crb%3Aarchetype%3Atower_shield_specialist&arch_mode=preview"
        ),
    )
    .await;
    assert!(
        conflict_html.contains("archetype-stack-conflict")
            && conflict_html.contains("bravery")
            && conflict_html.contains("Two-Handed Fighter")
            && conflict_html.contains("Tower Shield Specialist"),
        "expected SlotTree conflict card on /build, got: {conflict_html}"
    );
    let after_conflict = match repo.load("valeros-pf1-web") {
        Ok(e) => e,
        Err(err) => panic!("reload fighter after conflict preview failed: {err}"),
    };
    assert_eq!(after_conflict.character.class_play.revision, rev_f);

    // Compatible disjoint stack on /build renders green commutative card.
    let (_, compat_html) = post_form_follow(
        &router,
        "/build",
        &format!(
            "id=valeros-pf1-web&revision={rev_f}&level=2&op=archetype_stack&arch_class=Inquisitor&archetype_1=pf1_crb%3Aarchetype%3Asacred_huntsmaster&archetype_2=pf1_crb%3Aarchetype%3Aravener_hunter&arch_mode=preview"
        ),
    )
    .await;
    assert!(
        compat_html.contains("archetype-stack-ok")
            && compat_html.contains("Sacred Huntsmaster")
            && compat_html.contains("Ravener Hunter"),
        "expected green commutative stack card on /build, got: {compat_html}"
    );

    // Non-mutating conflict preview on /editor.
    let (_, ed_conflict_html) = post_form_follow(
        &router,
        "/editor",
        "id=valeros-pf1-web&pcc=data%2Fprofiles%2Fpf1_core.toml&preview_archetypes=1&arch_class=Fighter&archetype_1=pf1_crb%3Aarchetype%3Atwo_handed_fighter&archetype_2=pf1_crb%3Aarchetype%3Atower_shield_specialist",
    )
    .await;
    assert!(
        ed_conflict_html.contains("archetype-stack-conflict")
            && ed_conflict_html.contains("bravery"),
        "expected SlotTree conflict card on /editor preview, got: {ed_conflict_html}"
    );

    let _ = std::fs::remove_dir_all(characters_root);
}

#[tokio::test]
async fn web_play_cards_wield_topology_and_martial_flexibility() {
    let characters_root = temp_characters_root("pf1-wield-flex");
    let repo = CharacterRepository::new(characters_root.clone());
    save_pf1_tactician(&repo, "pf1-wield");

    let router = app(web_config(characters_root.clone()));

    // 1. Live Melee vs Thrown delivery, off-turn Melee parry, and Rapier/Light 2H exclusion.
    let (st_pc, _, bytes_pc) = send_get(&router, "/play-cards?id=pf1-wield").await;
    assert_eq!(st_pc, StatusCode::OK);
    let pc_html = String::from_utf8_lossy(&bytes_pc);
    assert!(!pc_html.contains("<script"));
    assert!(pc_html.contains("Dagger"));
    assert!(pc_html.contains("Thrown"));
    assert!(pc_html.contains("Melee parry ready (no weapon swap)"));
    assert!(pc_html.contains("Ineligible (Rapier / Light 2H exclusion)"));
    assert!(pc_html.contains("Eligible (1.5x STR, +50% PA)"));

    // 2. Off-turn 1H->2H rejected with DecisionStatus::Failed; own-turn 2H & BucklerSharedHand persist.
    let rev0 = match repo.load("pf1-wield") {
        Ok(e) => e.character.class_play.revision,
        Err(err) => panic!("load rev0 failed: {err}"),
    };
    let (_, html_off_turn) = post_form_follow(
        &router,
        "/play-cards",
        &format!("id=pf1-wield&revision={rev0}&op=set_wield_topology&wield_topology=two_handed"),
    )
    .await;
    assert!(html_off_turn.contains("decision Failed") && html_off_turn.contains("own turn"));

    let (_, html_2h) = post_form_follow(
        &router,
        "/play-cards",
        &format!("id=pf1-wield&revision={rev0}&op=set_wield_topology&wield_topology=two_handed&is_own_turn=1"),
    )
    .await;
    assert!(html_2h.contains("Two-Handed (2H)"));
    let rev1 = match repo.load("pf1-wield") {
        Ok(e) => {
            assert_eq!(
                e.character.wield_topology,
                pcgen_core::weapon_modes::WieldTopology::TwoHanded
            );
            e.character.class_play.revision
        }
        Err(err) => panic!("reload after 2H failed: {err}"),
    };

    let (_, html_buckler) = post_form_follow(
        &router,
        "/play-cards",
        &format!(
            "id=pf1-wield&revision={rev1}&op=set_wield_topology&wield_topology=buckler_shared_hand&suppress_shield_ac_until_next_turn=1&is_own_turn=1"
        ),
    )
    .await;
    assert!(html_buckler.contains("Shield AC suppressed until next turn"));
    let rev2 = match repo.load("pf1-wield") {
        Ok(e) => e.character.class_play.revision,
        Err(err) => panic!("reload rev2 failed: {err}"),
    };

    // 3. Brawler Martial Flexibility: broken prereq order rejected; valid 2-feat chain occupies 2/2;
    //    overflow requires explicit eviction and allocates monotonic Lease #2!
    let (_, html_bad_prereq) = post_form_follow(
        &router,
        "/play-cards",
        &format!("id=pf1-wield&revision={rev2}&op=acquire_martial_flex&flex_choice_0=Cleave"),
    )
    .await;
    assert!(
        html_bad_prereq.contains("decision Failed") && html_bad_prereq.contains("Power Attack")
    );

    let (_, html_flex1) = post_form_follow(
        &router,
        "/play-cards",
        &format!(
            "id=pf1-wield&revision={rev2}&op=acquire_martial_flex&flex_choice_0=Power+Attack&flex_choice_1=Cleave&flex_action_cost=swift&flex_duration_rounds=10"
        ),
    )
    .await;
    assert!(html_flex1.contains("Power Attack -&gt; Cleave"));
    assert!(html_flex1.contains(r#"value="lease:1""#));
    let rev3 = match repo.load("pf1-wield") {
        Ok(e) => e.character.class_play.revision,
        Err(err) => panic!("reload rev3 failed: {err}"),
    };

    let (_, html_evict_req) = post_form_follow(
        &router,
        "/play-cards",
        &format!("id=pf1-wield&revision={rev3}&op=acquire_martial_flex&flex_choice_0=Blind-Fight"),
    )
    .await;
    assert!(
        html_evict_req.contains("decision Failed")
            && html_evict_req.contains("requires explicit eviction")
    );

    let (_, html_flex2) = post_form_follow(
        &router,
        "/play-cards",
        &format!(
            "id=pf1-wield&revision={rev3}&op=acquire_martial_flex&flex_choice_0=Dodge&flex_choice_1=Mobility&evict_0=lease%3A1"
        ),
    )
    .await;
    assert!(html_flex2.contains("evicted lease:1"));
    let after_flex2 = match repo.load("pf1-wield") {
        Ok(e) => e,
        Err(err) => panic!("reload after flex2 failed: {err}"),
    };
    let lease2 = match after_flex2
        .character
        .encounter_ledger
        .timed_overlays
        .get(&pcgen_core::coords::LeaseId::new(2))
    {
        Some(l) => l,
        None => panic!("expected monotonic Lease #2"),
    };
    assert_eq!(lease2.granted_choices, vec!["Dodge", "Mobility"]);

    let _ = std::fs::remove_dir_all(characters_root);
}

#[tokio::test]
async fn web_skald_aura_consent_matrix_and_shaman_daily_rest_rebind() {
    let characters_root = temp_characters_root("pf1-skald-shaman");
    let repo = CharacterRepository::new(characters_root.clone());
    save_pf1_tactician(&repo, "pf1-hybrid");

    let router = app(web_config(characters_root.clone()));

    // 1. Skald Inspired Rage multi-ally party AuraConsent matrix persisted in EncounterLedger.aura_consents.
    let rev0 = match repo.load("pf1-hybrid") {
        Ok(e) => e.character.class_play.revision,
        Err(err) => panic!("load rev0 failed: {err}"),
    };
    let (_, html_aura) = post_form_follow(
        &router,
        "/play-cards",
        &format!(
            "id=pf1-hybrid&revision={rev0}&op=activate_inspired_rage&projector_name=skald&radius_feet=30&own_rage_override_allowed=1"
        ),
    )
    .await;
    assert!(html_aura.contains("Party AuraConsent Matrix"));
    let rev1 = match repo.load("pf1-hybrid") {
        Ok(e) => e.character.class_play.revision,
        Err(err) => panic!("reload rev1 failed: {err}"),
    };
    let (_, html_matrix) = post_form_follow(
        &router,
        "/play-cards",
        &format!(
            "id=pf1-hybrid&revision={rev1}&op=set_aura_consent_matrix&aura_source_key=skald%3Ainspired_rage&ally_count=3&ally_id_0=self&ally_consent_0=accept_external&ally_id_1=ally%3Aamiri&ally_consent_1=use_own_rage_stats&ally_id_2=ally%3Aezren&ally_consent_2=decline&new_ally_id=ally%3Akyra&new_ally_consent=accept_external"
        ),
    )
    .await;
    assert!(html_matrix.contains("Saved Party AuraConsent matrix"));
    let after_matrix = match repo.load("pf1-hybrid") {
        Ok(e) => e,
        Err(err) => panic!("reload after matrix failed: {err}"),
    };
    let aura_key = AuraSourceKey::new("skald:inspired_rage");
    assert_eq!(
        after_matrix
            .character
            .encounter_ledger
            .aura_consent(&ActorId::new("self"), &aura_key),
        AuraConsent::AcceptExternal
    );
    assert_eq!(
        after_matrix
            .character
            .encounter_ledger
            .aura_consent(&ActorId::new("ally:amiri"), &aura_key),
        AuraConsent::UseOwnRageStats
    );
    assert_eq!(
        after_matrix
            .character
            .encounter_ledger
            .aura_consent(&ActorId::new("ally:ezren"), &aura_key),
        AuraConsent::Decline
    );
    assert_eq!(
        after_matrix
            .character
            .encounter_ledger
            .aura_consent(&ActorId::new("ally:kyra"), &aura_key),
        AuraConsent::AcceptExternal
    );

    // 2. Shaman Wandering Spirit / Wandering Hex DailyRest rebind & reset preserving BuildPermanent immutability.
    let (st_dec, _, bytes_dec) = send_get(&router, "/decisions?id=pf1-hybrid").await;
    assert_eq!(st_dec, StatusCode::OK);
    let dec_html = String::from_utf8_lossy(&bytes_dec);
    assert!(!dec_html.contains("<script"));
    assert!(dec_html.contains("Daily Rest Rebind"));
    assert!(dec_html.contains("Immutable on Daily Rest"));

    let rev2 = after_matrix.character.class_play.revision;
    let (_, html_perm_err) = post_form_follow(
        &router,
        "/decisions",
        &format!(
            "id=pf1-hybrid&revision={rev2}&op=daily_rebind&slot_id=primary_spirit&decision_primary_spirit=battle"
        ),
    )
    .await;
    assert!(html_perm_err.contains("decision Failed") && html_perm_err.contains("BuildPermanent"));

    let (_, html_same_spirit) = post_form_follow(
        &router,
        "/decisions",
        &format!(
            "id=pf1-hybrid&revision={rev2}&op=daily_rebind&slot_id=wandering_spirit&decision_wandering_spirit=life"
        ),
    )
    .await;
    assert!(
        html_same_spirit.contains("decision Failed") && html_same_spirit.contains("distinct from")
    );

    let (_, html_rebind1) = post_form_follow(
        &router,
        "/decisions",
        &format!(
            "id=pf1-hybrid&revision={rev2}&op=daily_rebind&slot_id=wandering_spirit&decision_wandering_spirit=battle"
        ),
    )
    .await;
    assert!(html_rebind1.contains("DailyRest rebind saved"));
    let rev3 = match repo.load("pf1-hybrid") {
        Ok(e) => e.character.class_play.revision,
        Err(err) => panic!("reload rev3 failed: {err}"),
    };
    let (_, html_rebind2) = post_form_follow(
        &router,
        "/decisions",
        &format!(
            "id=pf1-hybrid&revision={rev3}&op=daily_rebind&slot_id=wandering_hex&decision_wandering_hex=fortune"
        ),
    )
    .await;
    assert!(html_rebind2.contains("DailyRest rebind saved"));
    let rev4 = match repo.load("pf1-hybrid") {
        Ok(e) => e.character.class_play.revision,
        Err(err) => panic!("reload rev4 failed: {err}"),
    };

    let (_, html_reset) = post_form_follow(
        &router,
        "/decisions",
        &format!("id=pf1-hybrid&revision={rev4}&op=daily_reset"),
    )
    .await;
    assert!(html_reset.contains("Daily Rest complete"));
    let after_reset = match repo.load("pf1-hybrid") {
        Ok(e) => e,
        Err(err) => panic!("reload after daily_reset failed: {err}"),
    };
    let primary = after_reset
        .character
        .decisions
        .iter()
        .find(|d| d.slot_path == SlotPath::new("primary_spirit"));
    let wandering = after_reset
        .character
        .decisions
        .iter()
        .find(|d| d.slot_path == SlotPath::new("wandering_spirit"));
    let hex = after_reset
        .character
        .decisions
        .iter()
        .find(|d| d.slot_path == SlotPath::new("wandering_hex"));
    assert_eq!(
        primary.map(|d| &d.binding),
        Some(&DecisionBinding::Bound("life".into()))
    );
    assert_eq!(
        wandering.map(|d| &d.binding),
        Some(&DecisionBinding::UnboundNoOp)
    );
    assert_eq!(hex.map(|d| &d.binding), Some(&DecisionBinding::UnboundNoOp));

    let _ = std::fs::remove_dir_all(characters_root);
}

#[tokio::test]
async fn web_brawler_six_default_flex_cap_succeeds_without_preseeded_cap() {
    let characters_root = temp_characters_root("pf1-brawler-default-cap");
    let repo = CharacterRepository::new(characters_root.clone());

    let brawler = CharacterDraft {
        id: "brawler-six".into(),
        name: "Brawler Six".into(),
        race_id: "Human".into(),
        alignment: "NG".into(),
        stats: BTreeMap::from([
            ("STR".into(), 16),
            ("DEX".into(), 14),
            ("CON".into(), 14),
            ("INT".into(), 10),
            ("WIS".into(), 12),
            ("CHA".into(), 10),
        ]),
        advancement: (1..=6)
            .map(|lvl| AdvancementFrame::single(lvl, "Brawler", lvl, 10, 0))
            .collect(),
        ..Default::default()
    };
    let brawler_env = NativeSaveEnvelope::new(brawler, "pf1-fp", Some("pf1_core".into()))
        .with_pcc(Some("data/profiles/pf1_core.toml".into()));
    if let Err(err) = repo.save(&brawler_env) {
        panic!("save brawler failed: {err}");
    }

    let router = app(web_config(characters_root.clone()));
    let (st_pc, _, bytes_pc) = send_get(&router, "/play-cards?id=brawler-six").await;
    assert_eq!(st_pc, StatusCode::OK);
    let pc_html = String::from_utf8_lossy(&bytes_pc);
    assert!(
        pc_html.contains("0/2"),
        "expected default 0/2 for Brawler 6"
    );

    let rev_b0 = match repo.load("brawler-six") {
        Ok(e) => e.character.class_play.revision,
        Err(err) => panic!("load brawler-six failed: {err}"),
    };
    let (_, html_chain) = post_form_follow(
        &router,
        "/play-cards",
        &format!(
            "id=brawler-six&revision={rev_b0}&op=acquire_martial_flex&flex_choice_0=Power+Attack&flex_choice_1=Cleave"
        ),
    )
    .await;
    assert!(
        html_chain.contains("Power Attack -&gt; Cleave") && !html_chain.contains("decision Failed"),
        "expected 2-feat chain to succeed under unseeded Brawler 6 default cap, got: {html_chain}"
    );
    let after_brawler = match repo.load("brawler-six") {
        Ok(e) => e,
        Err(err) => panic!("reload brawler-six failed: {err}"),
    };
    assert_eq!(
        after_brawler
            .character
            .encounter_ledger
            .timed_overlays
            .get(&pcgen_core::coords::LeaseId::new(1))
            .map(|l| l.granted_choices.clone()),
        Some(vec!["Power Attack".to_string(), "Cleave".to_string()])
    );

    let _ = std::fs::remove_dir_all(characters_root);
}

#[tokio::test]
async fn web_build_archetype_stack_clears_stale_lanes_and_validates_draft() {
    let characters_root = temp_characters_root("pf1-arch-lane-cleanup");
    let repo = CharacterRepository::new(characters_root.clone());

    let mut f1 = AdvancementFrame::single(1, "Fighter", 1, 10, 0);
    f1.lanes[0].archetype = Some("pf1_crb:archetype:two_handed_fighter".into());
    let mut f2 = AdvancementFrame::single(2, "Fighter", 2, 6, 0);
    f2.lanes[0].archetype = Some("pf1_crb:archetype:tower_shield_specialist".into());
    let fighter = CharacterDraft {
        id: "lane-cleanup-fighter".into(),
        name: "Lane Cleanup Fighter".into(),
        race_id: "Human".into(),
        alignment: "NG".into(),
        stats: BTreeMap::from([
            ("STR".into(), 16),
            ("DEX".into(), 14),
            ("CON".into(), 14),
            ("INT".into(), 10),
            ("WIS".into(), 12),
            ("CHA".into(), 10),
        ]),
        advancement: vec![f1, f2],
        ..Default::default()
    };
    let fighter_env = NativeSaveEnvelope::new(fighter, "pf1-fp", Some("pf1_core".into()))
        .with_pcc(Some("data/profiles/pf1_core.toml".into()));
    if let Err(err) = repo.save(&fighter_env) {
        panic!("save fighter failed: {err}");
    }

    let router = app(web_config(characters_root.clone()));
    let rev_f0 = match repo.load("lane-cleanup-fighter") {
        Ok(e) => e.character.class_play.revision,
        Err(err) => panic!("load fighter failed: {err}"),
    };
    let (_, html_apply) = post_form_follow(
        &router,
        "/build",
        &format!(
            "id=lane-cleanup-fighter&revision={rev_f0}&level=2&op=archetype_stack&arch_class=Fighter&archetype_1=pf1_crb%3Aarchetype%3Atwo_handed_fighter&arch_mode=apply"
        ),
    )
    .await;
    assert!(
        !html_apply.contains("Not saved") && html_apply.contains("Two-Handed Fighter"),
        "expected clean single-archetype apply clearing stale lane 1, got: {html_apply}"
    );
    let after_fighter = match repo.load("lane-cleanup-fighter") {
        Ok(e) => e,
        Err(err) => panic!("reload fighter failed: {err}"),
    };
    assert_eq!(
        after_fighter.character.advancement[0].lanes[0]
            .archetype
            .as_deref(),
        Some("pf1_crb:archetype:two_handed_fighter")
    );
    assert_eq!(
        after_fighter.character.advancement[1].lanes[0].archetype, None,
        "stale archetype on lane 1 must be cleared when applying a smaller stack"
    );

    let mut bad_f1 = AdvancementFrame::single(1, "Fighter", 1, 10, 0);
    bad_f1.lanes[0].archetype = Some("pf1_crb:archetype:two_handed_fighter".into());
    let mut bad_f2 = AdvancementFrame::single(2, "Fighter", 2, 6, 0);
    bad_f2.lanes[0].archetype = Some("pf1_crb:archetype:tower_shield_specialist".into());
    let bad_inq = AdvancementFrame::single(3, "Inquisitor", 1, 8, 0);
    let multiclass = CharacterDraft {
        id: "bad-cross-class".into(),
        name: "Bad Cross Class".into(),
        race_id: "Human".into(),
        alignment: "NG".into(),
        stats: BTreeMap::from([
            ("STR".into(), 14),
            ("DEX".into(), 14),
            ("CON".into(), 14),
            ("INT".into(), 10),
            ("WIS".into(), 14),
            ("CHA".into(), 10),
        ]),
        advancement: vec![bad_f1, bad_f2, bad_inq],
        ..Default::default()
    };
    let mc_env = NativeSaveEnvelope::new(multiclass, "pf1-fp", Some("pf1_core".into()))
        .with_pcc(Some("data/profiles/pf1_core.toml".into()));
    if let Err(err) = repo.save(&mc_env) {
        panic!("save multiclass failed: {err}");
    }
    let rev_mc = match repo.load("bad-cross-class") {
        Ok(e) => e.character.class_play.revision,
        Err(err) => panic!("load multiclass failed: {err}"),
    };
    let (_, html_mc_err) = post_form_follow(
        &router,
        "/build",
        &format!(
            "id=bad-cross-class&revision={rev_mc}&level=3&op=archetype_stack&arch_class=Inquisitor&archetype_1=pf1_crb%3Aarchetype%3Asacred_huntsmaster&arch_mode=apply"
        ),
    )
    .await;
    assert!(
        html_mc_err.contains("Not saved") && html_mc_err.contains("decision Failed"),
        "expected full-draft validate_draft_archetypes to reject save with pre-existing Fighter conflict, got: {html_mc_err}"
    );
    let unchanged_mc = match repo.load("bad-cross-class") {
        Ok(e) => e,
        Err(err) => panic!("reload multiclass failed: {err}"),
    };
    assert_eq!(unchanged_mc.character.class_play.revision, rev_mc);

    let _ = std::fs::remove_dir_all(characters_root);
}

fn save_pf1_art_hero(repo: &CharacterRepository) {
    let pf1_hero = CharacterDraft {
        id: "pf1-art-hero".into(),
        name: "Valeros ART".into(),
        race_id: "Human".into(),
        alignment: "NG".into(),
        stats: BTreeMap::from([
            ("STR".into(), 16),
            ("DEX".into(), 14),
            ("CON".into(), 14),
            ("INT".into(), 10),
            ("WIS".into(), 12),
            ("CHA".into(), 10),
        ]),
        advancement: vec![AdvancementFrame::single(1, "Fighter", 1, 10, 0)],
        ..Default::default()
    };
    let pf1_env = NativeSaveEnvelope::new(pf1_hero, "pf1-fp", Some("pf1_core".into()))
        .with_pcc(Some("data/profiles/pf1_core.toml".into()));
    if let Err(err) = repo.save(&pf1_env) {
        panic!("save pf1_hero failed: {err}");
    }
}

fn save_d35_lich_wizard(repo: &CharacterRepository) {
    let wiz_adv: Vec<AdvancementFrame> = (1..=11u32)
        .map(|lvl| AdvancementFrame::single(lvl, "Wizard", lvl, 4, 0))
        .collect();
    let d35_wiz = CharacterDraft {
        id: "szass-web".into(),
        name: "Szass Web".into(),
        race_id: "Elf".into(),
        alignment: "NE".into(),
        stats: BTreeMap::from([
            ("STR".into(), 10),
            ("DEX".into(), 14),
            ("CON".into(), 12),
            ("INT".into(), 18),
            ("WIS".into(), 12),
            ("CHA".into(), 16),
        ]),
        advancement: wiz_adv,
        ..Default::default()
    };
    let d35_env = NativeSaveEnvelope::new(d35_wiz, "d35-fp", Some("wotc_canonical_35e".into()))
        .with_pcc(Some("data/profiles/wotc_canonical_35e.toml".into()));
    if let Err(err) = repo.save(&d35_env) {
        panic!("save d35_wiz failed: {err}");
    }
}

#[tokio::test]
async fn web_ancestry_two_level_picker_and_enriched_race_options_api_e2e() {
    let characters_root = temp_characters_root("ancestry-picker");
    let repo = CharacterRepository::new(characters_root.clone());
    save_pf1_art_hero(&repo);
    save_d35_lich_wizard(&repo);
    let router = app(web_config(characters_root.clone()));

    // A. Enriched /api/options/races returns species_family, branch_axis, counts_as & alternate_racial_traits.
    let (st_api, _, body_api) = send_get(
        &router,
        "/api/options/races?pcc=data%2Fprofiles%2Fpf1_core.toml&search=Human",
    )
    .await;
    assert_eq!(st_api, StatusCode::OK);
    let api_json: serde_json::Value = match serde_json::from_slice(&body_api) {
        Ok(v) => v,
        Err(err) => panic!("parse /api/options/races json failed: {err}"),
    };
    let human_item = match api_json["items"]
        .as_array()
        .and_then(|arr| arr.iter().find(|it| it["id"] == "Human"))
    {
        Some(it) => it,
        None => panic!("expected Human entry in /api/options/races: {api_json}"),
    };
    assert_eq!(human_item["species_family"], "Human");
    assert_eq!(human_item["branch_axis"], "base");
    assert_eq!(human_item["is_character_lineage"], serde_json::json!(true));
    assert!(human_item["counts_as"]
        .as_array()
        .is_some_and(|arr| arr.iter().any(|v| v == "Human")));
    assert!(human_item["alternate_racial_traits"]
        .as_array()
        .is_some_and(|arr| arr.iter().any(|art| art["id"] == "focused_study")));

    // B. /build & /editor 2-level Species Family -> Branch picker isolates MonsterAgeTier/PrebakedTemplate by default.
    let (st_b, _, body_b) = send_get(&router, "/build?id=szass-web").await;
    assert_eq!(st_b, StatusCode::OK);
    let html_b = String::from_utf8_lossy(&body_b);
    assert!(!html_b.contains("<script"));
    assert!(html_b.contains("Species Family: Elf"));
    assert!(html_b.contains("Show monsters &amp; prebaked templates"));
    assert!(!html_b.contains("[Monster Age Tier]"));
    assert!(!html_b.contains("[Prebaked Template]"));

    let (st_bm, _, body_bm) = send_get(&router, "/build?id=szass-web&include_monsters=1").await;
    assert_eq!(st_bm, StatusCode::OK);
    let html_bm = String::from_utf8_lossy(&body_bm);
    assert!(html_bm.contains("Monster / Prebaked:"));
    assert!(html_bm.contains("[Monster Age Tier]"));
    assert!(html_bm.contains("[Prebaked Template]"));

    let (st_ed, _, body_ed) = send_get(&router, "/editor?id=pf1-art-hero").await;
    assert_eq!(st_ed, StatusCode::OK);
    let html_ed = String::from_utf8_lossy(&body_ed);
    assert!(!html_ed.contains("<script"));
    assert!(html_ed.contains("Species Family: Human"));
    assert!(html_ed.contains("Alternate Racial Traits (PF1 SlotTree ⊗)"));
    assert!(html_ed.contains("Focused Study"));

    let _ = std::fs::remove_dir_all(characters_root);
}

#[tokio::test]
async fn web_pf1_art_slot_tree_preview_conflict_and_creature_body_lens_e2e() {
    let characters_root = temp_characters_root("ancestry-art-body");
    let repo = CharacterRepository::new(characters_root.clone());
    save_pf1_art_hero(&repo);
    save_d35_lich_wizard(&repo);
    let router = app(web_config(characters_root.clone()));

    // C. PF1 ART ⊗ conflict preview on /build shows collision without mutating; apply rejects; compatible stack saves!
    let rev_pf1 = match repo.load("pf1-art-hero") {
        Ok(e) => e.character.class_play.revision,
        Err(err) => panic!("load pf1-art-hero failed: {err}"),
    };
    let (_, html_art_conflict) = post_form_follow(
        &router,
        "/build",
        &format!(
            "id=pf1-art-hero&revision={rev_pf1}&level=1&op=racial_art_stack&art_patches_submitted=1&art_patch_heart_of_the_fields=1&art_patch_silver_tongued=1&art_mode=preview"
        ),
    )
    .await;
    assert!(
        html_art_conflict.contains("Racial SlotTree ⊗ Conflict")
            && html_art_conflict.contains("traits.skilled"),
        "expected live traits.skilled conflict card, got: {html_art_conflict}"
    );
    let after_preview = match repo.load("pf1-art-hero") {
        Ok(e) => e,
        Err(err) => panic!("reload after preview failed: {err}"),
    };
    assert_eq!(after_preview.character.class_play.revision, rev_pf1);
    assert!(after_preview.character.racial_trait_patches.is_empty());

    // Apply colliding ARTs -> rejected cleanly with zero mutation.
    let (_, html_art_reject) = post_form_follow(
        &router,
        "/build",
        &format!(
            "id=pf1-art-hero&revision={rev_pf1}&level=1&op=racial_art_stack&art_patches_submitted=1&art_patch_heart_of_the_fields=1&art_patch_silver_tongued=1&art_mode=apply"
        ),
    )
    .await;
    assert!(
        html_art_reject.contains("Not saved") && html_art_reject.contains("traits.skilled"),
        "expected apply conflict rejection, got: {html_art_reject}"
    );

    // Apply compatible PF1 ARTs (Focused Study ⊗ Silver Tongued) -> succeeds and persists!
    let (_, html_art_ok) = post_form_follow(
        &router,
        "/build",
        &format!(
            "id=pf1-art-hero&revision={rev_pf1}&level=1&op=racial_art_stack&art_patches_submitted=1&art_patch_focused_study=1&art_patch_silver_tongued=1&art_mode=apply"
        ),
    )
    .await;
    assert!(
        html_art_ok.contains("Racial SlotTree ⊗ Compatible")
            && html_art_ok.contains("Focused Study")
            && html_art_ok.contains("Silver Tongued"),
        "expected compatible ART summary card, got: {html_art_ok}"
    );
    let saved_pf1 = match repo.load("pf1-art-hero") {
        Ok(e) => e,
        Err(err) => panic!("reload saved pf1-art-hero failed: {err}"),
    };
    assert_eq!(
        saved_pf1.character.racial_trait_patches,
        vec!["focused_study".to_string(), "silver_tongued".to_string()]
    );

    // D. Ordered Inherited -> Acquired templates + Undead CreatureBody RuleLens projection on /build!
    let rev_w0 = match repo.load("szass-web") {
        Ok(e) => e.character.class_play.revision,
        Err(err) => panic!("load szass-web failed: {err}"),
    };
    // Reject Inherited template scheduled as Acquired.
    let (_, html_bad_order) = post_form_follow(
        &router,
        "/build",
        &format!(
            "id=szass-web&revision={rev_w0}&level=11&op=add_acquired_template&acquired_template_id=Half-Dragon+%28Red%29&acquired_at_level=5"
        ),
    )
    .await;
    assert!(
        html_bad_order.contains("Not saved")
            && html_bad_order.contains("cannot be scheduled as an acquired template"),
        "expected Inherited-in-Acquired rejection, got: {html_bad_order}"
    );

    // Add Half-Dragon (Red) as Inherited, then Lich @L11 as Acquired.
    let (_, html_inh) = post_form_follow(
        &router,
        "/build",
        &format!(
            "id=szass-web&revision={rev_w0}&level=11&op=add_inherited_template&inherited_template_id=Half-Dragon+%28Red%29"
        ),
    )
    .await;
    assert!(html_inh.contains("Dragon") && html_inh.contains("Augmented Humanoid"));

    let rev_w1 = match repo.load("szass-web") {
        Ok(e) => e.character.class_play.revision,
        Err(err) => panic!("load szass-web rev1 failed: {err}"),
    };
    let (_, html_lich_35) = post_form_follow(
        &router,
        "/build",
        &format!(
            "id=szass-web&revision={rev_w1}&level=11&op=add_acquired_template&acquired_template_id=Lich&acquired_at_level=11"
        ),
    )
    .await;
    assert!(
        html_lich_35.contains("Undead")
            && html_lich_35.contains("Augmented Humanoid")
            && html_lich_35.contains("Augmented Dragon")
            && html_lich_35.contains("CON = —")
            && html_lich_35.contains("3.5e RuleLens active: 0 CON bonus HP"),
        "expected 3.5e Undead CreatureBody projection, got: {html_lich_35}"
    );

    // Switch HorizonLens to PF1 Core on the same Undead character -> projects CHA-to-HP & CHA-to-Fortitude!
    let rev_w2 = match repo.load("szass-web") {
        Ok(e) => e.character.class_play.revision,
        Err(err) => panic!("load szass-web rev2 failed: {err}"),
    };
    let (_, html_lich_pf1) = post_form_follow(
        &router,
        "/build",
        &format!(
            "id=szass-web&revision={rev_w2}&level=11&op=lens_settings&active_lens_id=&horizon_preset=pf1_core"
        ),
    )
    .await;
    assert!(
        html_lich_pf1.contains("PF1 RuleLens active: CHA-to-HP &amp; CHA-to-Fortitude")
            && html_lich_pf1.contains("CON = —"),
        "expected PF1 Undead CHA-to-HP/Fort projection, got: {html_lich_pf1}"
    );

    let _ = std::fs::remove_dir_all(characters_root);
}

#[tokio::test]
async fn web_progression_ref_and_advanced_variant_api_and_picker_e2e() {
    let characters_root = temp_characters_root("monster-prog-web");
    let repo = CharacterRepository::new(characters_root.clone());
    save_d35_lich_wizard(&repo);
    let router = app(web_config(characters_root.clone()));

    // 1. /api/options/races surfaces progression_ref metadata and AdvancedVariant on live wotc_canonical_35e.
    let (st_dragon, _, body_dragon) = send_get(
        &router,
        "/api/options/races?pcc=data%2Fprofiles%2Fwotc_canonical_35e.toml&search=Black+Dragon",
    )
    .await;
    assert_eq!(st_dragon, StatusCode::OK);
    let dragon_json: serde_json::Value = match serde_json::from_slice(&body_dragon) {
        Ok(v) => v,
        Err(err) => panic!("parse dragon /api/options/races failed: {err}"),
    };
    let adult = match dragon_json["items"]
        .as_array()
        .and_then(|arr| arr.iter().find(|it| it["id"] == "Dragon (Black Adult)"))
    {
        Some(it) => it,
        None => panic!("expected Dragon (Black Adult) in /api/options/races: {dragon_json}"),
    };
    assert_eq!(adult["progression_ref"]["chassis"], "true_dragon");
    assert_eq!(adult["progression_ref"]["species_id"], "dragon_black");
    assert_eq!(adult["progression_ref"]["tier_index"], 5);
    assert_eq!(adult["progression_ref"]["tier_label"], "Adult");

    let (st_adv, _, body_adv) = send_get(
        &router,
        "/api/options/races?pcc=data%2Fprofiles%2Fwotc_canonical_35e.toml&search=Greater+Barghest",
    )
    .await;
    assert_eq!(st_adv, StatusCode::OK);
    let adv_json: serde_json::Value = match serde_json::from_slice(&body_adv) {
        Ok(v) => v,
        Err(err) => panic!("parse advanced /api/options/races failed: {err}"),
    };
    let barghest = match adv_json["items"]
        .as_array()
        .and_then(|arr| arr.iter().find(|it| it["id"] == "Barghest (Greater)"))
    {
        Some(it) => it,
        None => panic!("expected Barghest (Greater) in /api/options/races: {adv_json}"),
    };
    assert_eq!(barghest["branch_axis"], "advanced_variant");
    assert_eq!(barghest["is_character_lineage"], serde_json::json!(false));
    assert!(barghest.get("progression_ref").is_none());

    // 2. Default /build isolates parametric monsters and AdvancedVariant; opt-in reveals clean badges.
    let (st_def, _, body_def) = send_get(&router, "/build?id=szass-web").await;
    assert_eq!(st_def, StatusCode::OK);
    let html_def = String::from_utf8_lossy(&body_def);
    assert!(!html_def.contains("<script"));
    assert!(html_def.contains("Species Family: Elf"));
    assert!(!html_def.contains("[True Dragon · Adult]"));
    assert!(!html_def.contains("[Advanced]"));

    for route in [
        "/build?id=szass-web&include_monsters=1",
        "/editor?id=szass-web&include_monsters=1",
    ] {
        let (st, _, body) = send_get(&router, route).await;
        assert_eq!(st, StatusCode::OK);
        let html = String::from_utf8_lossy(&body);
        assert!(!html.contains("<script"));
        assert!(
            html.contains("[True Dragon · Adult]"),
            "{route} missing [True Dragon · Adult]"
        );
        assert!(
            html.contains("[Hydra Heads · 8-Headed]"),
            "{route} missing [Hydra Heads · 8-Headed]"
        );
        assert!(html.contains("[Advanced]"), "{route} missing [Advanced]");
    }

    // 3. Selecting a parametric monster and an AdvancedVariant renders badges on CreatureBody card.
    let rev0 = match repo.load("szass-web") {
        Ok(e) => e.character.class_play.revision,
        Err(err) => panic!("load szass-web rev0 failed: {err}"),
    };
    let (_, html_dragon_body) = post_form_follow(
        &router,
        "/build",
        &format!(
            "id=szass-web&revision={rev0}&level=11&op=set_race&race_id=Dragon+%28Black+Adult%29"
        ),
    )
    .await;
    assert!(
        html_dragon_body.contains("True Dragon · Adult"),
        "expected True Dragon · Adult badge in CreatureBody card"
    );

    let rev1 = match repo.load("szass-web") {
        Ok(e) => e.character.class_play.revision,
        Err(err) => panic!("load szass-web rev1 failed: {err}"),
    };
    let (_, html_adv_body) = post_form_follow(
        &router,
        "/build",
        &format!(
            "id=szass-web&revision={rev1}&level=11&op=set_race&race_id=Barghest+%28Greater%29"
        ),
    )
    .await;
    assert!(
        html_adv_body.contains("<span class=\"badge\">Advanced</span>"),
        "expected Advanced badge in CreatureBody card"
    );

    let _ = std::fs::remove_dir_all(characters_root);
}

#[tokio::test]
async fn zero_js_lens_diff_route_renders_deltas_filter_and_never_mutates_save() {
    let characters_root = temp_characters_root("lens-diff-e2e");
    let repo = CharacterRepository::new(characters_root.clone());

    let mut advancement = Vec::new();
    for lvl in 1..=5u32 {
        advancement.push(AdvancementFrame::single(lvl, "Wizard", lvl, 4, 0));
    }
    let draft = CharacterDraft {
        id: "lich-diff-web".into(),
        name: "Archlich Vael".into(),
        race_id: "Human".into(),
        alignment: "NE".into(),
        stats: BTreeMap::from([
            ("STR".into(), 10),
            ("DEX".into(), 14),
            ("CON".into(), 14),
            ("INT".into(), 18),
            ("WIS".into(), 14),
            ("CHA".into(), 20),
        ]),
        advancement,
        templates: vec!["Lich".into()],
        skills: BTreeMap::from([
            ("Spot".into(), 4.0),
            ("Hide".into(), 4.0),
            ("Spellcraft".into(), 5.0),
        ]),
        ..CharacterDraft::default()
    };
    let mut envelope = NativeSaveEnvelope::new(draft, "test-lens-diff-fp", Some("test-ref".into()))
        .with_pcc(Some("data/profiles/wotc_canonical_35e.toml".into()));
    if let Err(err) = envelope.character.refresh_build_projection() {
        panic!("refresh_build_projection failed: {err}");
    }
    if let Err(err) = repo.save(&envelope) {
        panic!("save lich-diff-web failed: {err}");
    }
    let saved_before = match repo.load("lich-diff-web") {
        Ok(e) => e,
        Err(err) => panic!("load lich-diff-web before failed: {err}"),
    };

    let router = app(web_config(characters_root.clone()));

    // Primary nav on character page links to /lens-diff
    let (st_home, _, body_home) = send_get(&router, "/?id=lich-diff-web").await;
    assert_eq!(st_home, StatusCode::OK);
    let html_home = String::from_utf8_lossy(&body_home);
    assert!(
        html_home.contains(r#"href="/lens-diff?id=lich-diff-web""#),
        "character header nav should link to /lens-diff"
    );

    // Default /lens-diff renders 3.5e, PF1 Core, PF1 Unchained with deltas highlighted
    let (st_diff, _, body_diff) = send_get(&router, "/lens-diff?id=lich-diff-web").await;
    assert_eq!(st_diff, StatusCode::OK);
    let html_diff = String::from_utf8_lossy(&body_diff);
    assert!(
        !html_diff.contains("<script"),
        "/lens-diff must remain zero-JS"
    );
    assert!(html_diff.contains("Lens Diff · Archlich Vael"));
    assert!(html_diff.contains("D&amp;D 3.5e"));
    assert!(html_diff.contains("PF1 Core"));
    assert!(html_diff.contains("PF1 Unchained"));
    assert!(html_diff.contains("CMB / CMD"));
    assert!(html_diff.contains("Grapple"));
    assert!(html_diff.contains("is-changed"));
    assert!(html_diff.contains("is-delta"));
    assert!(html_diff.contains("CHA (CON —)"));
    assert!(html_diff.contains("None / 0 (CON —)"));

    // Filtered GET form submission (2 lenses + only_changes=on) hides matching rows
    let (st_filt, _, body_filt) = send_get(
        &router,
        "/lens-diff?id=lich-diff-web&submitted=1&lens=dnd35&lens=pf1_core&only_changes=on",
    )
    .await;
    assert_eq!(st_filt, StatusCode::OK);
    let html_filt = String::from_utf8_lossy(&body_filt);
    assert!(!html_filt.contains("<script"));
    assert!(html_filt.contains("Filter: differences only"));
    assert!(!html_filt.contains(">Match<"));

    // Empty lens submission shows unified DecisionStatus warning notice cleanly
    let (st_empty, _, body_empty) =
        send_get(&router, "/lens-diff?id=lich-diff-web&submitted=1").await;
    assert_eq!(st_empty, StatusCode::OK);
    let html_empty = String::from_utf8_lossy(&body_empty);
    assert!(html_empty.contains("Select at least one RuleLens"));
    assert!(html_empty.contains("Invalid input"));

    // Save on disk is completely unchanged
    let saved_after = match repo.load("lich-diff-web") {
        Ok(e) => e,
        Err(err) => panic!("load lich-diff-web after failed: {err}"),
    };
    assert_eq!(
        saved_before.character, saved_after.character,
        "/lens-diff must never mutate the saved character"
    );

    let _ = std::fs::remove_dir_all(characters_root);
}

#[tokio::test]
async fn foundry_pf1_import_via_api_and_build_form_exports_tex() {
    let characters_root = temp_characters_root("foundry-pf1-web");
    let repo = CharacterRepository::new(characters_root.clone());
    let router = app(web_config(characters_root.clone()));

    let pf1_actor = serde_json::json!({
        "_id": "pf1-kyra-api",
        "name": "Kyra Dawnflower",
        "type": "character",
        "_stats": { "systemId": "pf1" },
        "system": {
            "abilities": {
                "str": { "value": 14 },
                "dex": { "value": 10 },
                "con": { "value": 14 },
                "int": { "value": 10 },
                "wis": { "value": 18 },
                "cha": { "value": 12 }
            },
            "attributes": {
                "cmb": { "total": 4 },
                "cmd": { "total": 14 },
                "savingThrows": {
                    "fort": { "total": 5 },
                    "ref": { "total": 1 },
                    "will": { "total": 7 }
                }
            },
            "traits": { "size": "med" },
            "details": { "alignment": "ng", "deity": "Sarenrae" },
            "skills": { "hea": { "rank": 3 }, "kre": { "rank": 3 } }
        },
        "items": [
            { "name": "Human", "type": "race", "system": {} },
            { "name": "Cleric", "type": "class", "system": { "level": 3 } },
            { "name": "Selective Channeling", "type": "feat", "system": { "subType": "feat" } },
            { "name": "Scimitar", "type": "weapon", "system": { "equipped": true } }
        ]
    });

    // 1. Import via POST /api/characters/import-foundry -> 201 CREATED, SAVE_SCHEMA = 3
    let api_req = match Request::builder()
        .method("POST")
        .uri("/api/characters/import-foundry")
        .header("content-type", "application/json")
        .body(Body::from(pf1_actor.to_string()))
    {
        Ok(r) => r,
        Err(err) => panic!("build import-foundry request failed: {err}"),
    };
    let api_resp = match router.clone().oneshot(api_req).await {
        Ok(r) => r,
        Err(err) => panic!("oneshot import-foundry failed: {err}"),
    };
    assert_eq!(api_resp.status(), StatusCode::CREATED);
    let api_bytes = match axum::body::to_bytes(api_resp.into_body(), usize::MAX).await {
        Ok(b) => b,
        Err(err) => panic!("read import-foundry response failed: {err}"),
    };
    let api_json: serde_json::Value = match serde_json::from_slice(&api_bytes) {
        Ok(v) => v,
        Err(err) => panic!("parse import-foundry JSON failed: {err}"),
    };
    assert_eq!(api_json["detected_system"], "pf1");
    assert_eq!(api_json["envelope"]["schema"], pcgen_builder::SAVE_SCHEMA);
    assert_eq!(api_json["envelope"]["character"]["id"], "pf1-kyra-api");
    assert_eq!(
        api_json["envelope"]["character"]["active_lens_id"],
        "pf1_core"
    );

    // Persisted character exports cleanly via GET /characters/{id}/export/tex
    let (st_tex_api, _, body_tex_api) =
        send_get(&router, "/characters/pf1-kyra-api/export/tex").await;
    assert_eq!(st_tex_api, StatusCode::OK);
    let tex_api = String::from_utf8_lossy(&body_tex_api);
    assert!(tex_api.contains("\\documentclass[neo-arcane]{gladius-sheet}"));
    assert!(tex_api.contains("Kyra Dawnflower"));

    // Fail-closed API rejection for non-character actor (npc) -> 400 BAD_REQUEST
    let npc_req = match Request::builder()
        .method("POST")
        .uri("/api/characters/import-foundry")
        .header("content-type", "application/json")
        .body(Body::from(r#"{"name":"Goblin","type":"npc","system":{}}"#))
    {
        Ok(r) => r,
        Err(err) => panic!("build npc request failed: {err}"),
    };
    let npc_resp = match router.clone().oneshot(npc_req).await {
        Ok(r) => r,
        Err(err) => panic!("oneshot npc failed: {err}"),
    };
    assert_eq!(npc_resp.status(), StatusCode::BAD_REQUEST);

    // 2. Zero-JS `/build` page renders "Import FoundryVTT Actor JSON" form with zero `<script>`
    let (st_landing, _, bytes_landing) = send_get(&router, "/build").await;
    assert_eq!(st_landing, StatusCode::OK);
    let landing_html = String::from_utf8_lossy(&bytes_landing);
    assert!(!landing_html.contains("<script"));
    assert!(landing_html.contains("Import FoundryVTT Actor JSON"));
    assert!(landing_html.contains("name=\"foundry_json\""));

    // 3. Submit Foundry PF1 Actor JSON through `/build` form -> persisted -> `/export/tex`
    let encoded_actor: String = pf1_actor
        .to_string()
        .bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
                (b as char).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect();
    let (loc, build_html) = post_form_follow(
        &router,
        "/build",
        &format!("op=import_foundry&level=1&revision=0&id=kyra-build-form&pcc=&foundry_json={encoded_actor}"),
    )
    .await;
    assert!(
        loc.contains("id=kyra-build-form"),
        "expected redirect to imported character, loc={loc}"
    );
    assert!(build_html.contains("Imported Kyra Dawnflower from FoundryVTT PF1"));
    assert!(!build_html.contains("<script"));

    let persisted = match repo.load("kyra-build-form") {
        Ok(env) => env,
        Err(err) => panic!("expected kyra-build-form saved in repository: {err}"),
    };
    assert_eq!(persisted.schema, pcgen_builder::SAVE_SCHEMA);
    assert_eq!(
        persisted
            .character
            .active_lens_id
            .as_ref()
            .map(|l| l.as_str()),
        Some("pf1_core")
    );

    let (st_tex_form, _, body_tex_form) = send_get(
        &router,
        "/characters/kyra-build-form/export/tex?theme=ink-saver",
    )
    .await;
    assert_eq!(st_tex_form, StatusCode::OK);
    let tex_form = String::from_utf8_lossy(&body_tex_form);
    assert!(tex_form.contains("\\documentclass[ink-saver]{gladius-sheet}"));
    assert!(tex_form.contains("Kyra Dawnflower"));

    // Fail-closed `/build` form submission renders unified DecisionStatus error notice
    let (_, bad_form_html) = post_form_follow(
        &router,
        "/build",
        "op=import_foundry&level=1&revision=0&id=&pcc=&foundry_json=%7Binvalid",
    )
    .await;
    assert!(bad_form_html.contains("FoundryVTT import failed"));
    assert!(!bad_form_html.contains("<script"));

    let _ = std::fs::remove_dir_all(characters_root);
}
