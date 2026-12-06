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
