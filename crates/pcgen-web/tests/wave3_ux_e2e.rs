//! Wave 3 HTTP end-to-end integration tests for `pcgen-web`:
//! - HTML-native zero-JS Undo / Redo / History restore round-trip (`POST /undo`, `/redo`, `/history/restore`)
//! - Domain-granular `CharacterSnapshot` partial-availability rendering on `/`, `/build`, `/spellcasting`, `/class-play`
//! - Server-side pagination + query filtering (`?q=&page=&per_page=`) on `/classes` and `/spellcasting`
//! - Semantic ARIA landmarks, `:focus-visible`, and `@media print` CSS contracts
//! - `OutputFormat::Statblock` (`statblock`) and `OutputFormat::FoundryVtt` (`foundry-vtt`) via `/api/export` and `/`
//! - Structured `EngineError` & `409 Conflict` stale-revision HTTP error mapping

use axum::body::Body;
use axum::http::{Request, StatusCode};
use pcgen_builder::{CharacterRepository, NativeSaveEnvelope};
use pcgen_core::AdvancementFrame;
use pcgen_engine::{CharacterDraft, DraftCompanion};
use pcgen_web::{app, WebConfig};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use tower::ServiceExt;

fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn temp_characters_root(label: &str) -> PathBuf {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let seq = COUNTER.fetch_add(1, Ordering::Relaxed);
    let dir =
        std::env::temp_dir().join(format!("pcgen-web-w3-{label}-{}-{seq}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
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

async fn get_text(router: &axum::Router, uri: &str) -> (StatusCode, String) {
    let resp = router
        .clone()
        .oneshot(Request::builder().uri(uri).body(Body::empty()).unwrap())
        .await
        .unwrap();
    let status = resp.status();
    let bytes = axum::body::to_bytes(resp.into_body(), usize::MAX)
        .await
        .unwrap();
    (status, String::from_utf8(bytes.to_vec()).unwrap())
}

async fn post_form_follow(router: &axum::Router, uri: &str, form_body: &str) -> (String, String) {
    let resp = router
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(uri)
                .header("content-type", "application/x-www-form-urlencoded")
                .body(Body::from(form_body.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(
        resp.status(),
        StatusCode::SEE_OTHER,
        "POST {uri} must return 303 See Other"
    );
    let loc = resp.headers()["location"].to_str().unwrap().to_string();
    let get_uri = loc.split('#').next().unwrap();
    let (status, html) = get_text(router, get_uri).await;
    assert_eq!(status, StatusCode::OK, "GET {get_uri} after POST {uri}");
    assert!(!html.contains("<script"), "{get_uri} must remain zero-JS");
    (loc, html)
}

#[tokio::test]
async fn html_undo_redo_and_history_restore_round_trip() {
    let characters_root = temp_characters_root("html-undo-redo");
    let router = app(web_config(characters_root.clone()));

    // 1. Create a level-1 Fighter on /build (revision = 1).
    let (loc1, html1) = post_form_follow(
        &router,
        "/build",
        "op=create&id=undo-ui-hero&name=Alden&race_id=Human&alignment=NG&class=Fighter&hp=10&STR=16&DEX=12&CON=14&INT=10&WIS=10&CHA=10",
    )
    .await;
    assert!(loc1.starts_with("/build?id=undo-ui-hero&level=1&flash="));
    assert!(html1.contains("Alden"));
    assert!(html1.contains("Undo (0)"));
    assert!(html1.contains("Redo (0)"));

    // 2. Add level 2 Fighter via /build (revision 1 -> 2, records revision #1 in .history/).
    let (_, html2) = post_form_follow(
        &router,
        "/build",
        "id=undo-ui-hero&revision=1&level=2&op=class&class=Fighter&hp=8&track=",
    )
    .await;
    assert!(html2.contains("Saved acquisition inputs."));
    assert!(html2.contains("Undo (1)"));
    assert!(html2.contains("History (1 saved revisions)"));

    // 3. Add a feat via /build (revision 2 -> 3, records revision #2 in .history/).
    let (_, html3) = post_form_follow(
        &router,
        "/build",
        "id=undo-ui-hero&revision=2&level=1&op=feat&name=Power+Attack",
    )
    .await;
    assert!(html3.contains("Undo (2)"));
    assert!(html3.contains("Power Attack"));

    // Verify history bar also renders on / and /class-play.
    let (home_status, home_html) = get_text(&router, "/?id=undo-ui-hero").await;
    assert_eq!(home_status, StatusCode::OK);
    assert!(home_html.contains("Undo (2)"));
    assert!(home_html.contains("Power Attack"));
    assert!(home_html.contains("action=\"/undo\""));
    assert!(home_html.contains("action=\"/redo\""));
    assert!(home_html.contains("action=\"/history/restore\""));

    let (play_status, play_html) = get_text(&router, "/class-play?id=undo-ui-hero").await;
    assert_eq!(play_status, StatusCode::OK);
    assert!(play_html.contains("Undo (2)"));

    // 4. HTML Undo via POST /undo -> rolls back feat Power Attack, increments Redo (1).
    let (undo_loc, undo_html) =
        post_form_follow(&router, "/undo", "id=undo-ui-hero&return_to=/build&level=1").await;
    assert!(undo_loc.starts_with("/build?id=undo-ui-hero&flash="));
    assert!(undo_html.contains("Undid last change for Alden"));
    assert!(undo_html.contains("aria-live=\"polite\""));
    assert!(undo_html.contains("Undo (1)"));
    assert!(undo_html.contains("Redo (1)"));
    assert!(!undo_html.contains("<li><div class=\"event-row\"><span>Feat: Power Attack"));

    // 5. HTML Redo via POST /redo -> re-applies feat Power Attack and returns to `/`.
    let (redo_loc, redo_html) =
        post_form_follow(&router, "/redo", "id=undo-ui-hero&return_to=/").await;
    assert!(redo_loc.starts_with("/?id=undo-ui-hero&flash="));
    assert!(redo_html.contains("Redid change for Alden"));
    assert!(redo_html.contains("Power Attack"));
    assert!(redo_html.contains("Undo (2)"));
    assert!(redo_html.contains("Redo (0)"));

    // 6. HTML History Restore via POST /history/restore -> restores level-1 revision #1.
    let (restore_loc, restore_html) = post_form_follow(
        &router,
        "/history/restore",
        "id=undo-ui-hero&index=1&return_to=/class-play&view=scene",
    )
    .await;
    assert!(restore_loc.starts_with("/class-play?id=undo-ui-hero&flash="));
    assert!(restore_loc.contains("view=scene"));
    assert!(restore_html.contains("Restored revision #1 for Alden (level 1)."));

    // 7. Untrusted return_to cannot open-redirect off-origin.
    let (safe_loc, _) = post_form_follow(
        &router,
        "/undo",
        "id=undo-ui-hero&return_to=https://evil.example/phish",
    )
    .await;
    assert!(
        safe_loc.starts_with("/?id=undo-ui-hero&flash="),
        "external return_to must fall back to `/`, got {safe_loc}"
    );

    let _ = std::fs::remove_dir_all(characters_root);
}

#[tokio::test]
async fn partial_domain_snapshot_rendering_isolates_degraded_domain() {
    let characters_root = temp_characters_root("partial-domain");
    let repo = CharacterRepository::new(characters_root.clone());

    // Build a Wizard 4 with duplicate familiars -> isolated Companions diagnostic while
    // CoreStats, Combat, Skills, and Spellcasting remain healthy!
    let mut draft = CharacterDraft {
        id: "partial-wiz".into(),
        name: "Sable Archivist".into(),
        race_id: "Human".into(),
        alignment: "NG".into(),
        stats: BTreeMap::from([
            ("STR".into(), 10),
            ("DEX".into(), 14),
            ("CON".into(), 12),
            ("INT".into(), 18),
            ("WIS".into(), 12),
            ("CHA".into(), 10),
        ]),
        advancement: (1..=4)
            .map(|lvl| AdvancementFrame::single(lvl, "Wizard", lvl, 4, 0))
            .collect(),
        skills: BTreeMap::from([("Spellcraft".into(), 7.0)]),
        ..Default::default()
    };
    draft.companions.push(DraftCompanion {
        companion_type: "Familiar".into(),
        master_level: 4,
        race_id: Some("Toad".into()),
    });
    draft.companions.push(DraftCompanion {
        companion_type: "Familiar".into(),
        master_level: 4,
        race_id: Some("Owl".into()),
    });
    let envelope = NativeSaveEnvelope::new(draft, "test-fp", Some("test-ref".to_string()))
        .with_pcc(Some("data/profiles/wotc_official.toml".into()));
    repo.save(&envelope).unwrap();

    let router = app(web_config(characters_root.clone()));

    // 1. Character overview `/` keeps CoreStats + Combat + Skills rendered and flags Companions.
    let (status, home_html) = get_text(&router, "/?id=partial-wiz").await;
    assert_eq!(status, StatusCode::OK);
    assert!(home_html.contains("Partially available (scoped diagnostics)"));
    assert!(home_html.contains("Partial snapshot availability"));
    assert!(home_html.contains("data-domain=\"companions\""));
    assert!(home_html.contains("Companions unavailable"));
    assert!(home_html.contains("stat-card"));
    assert!(home_html.contains("Armor Class"));
    assert!(home_html.contains("Spellcraft"));
    assert!(!home_html.contains("Derived combat and ability totals are currently unavailable"));

    // 2. `/build`, `/spellcasting`, and `/class-play` also surface scoped domain banners cleanly.
    for uri in [
        "/build?id=partial-wiz",
        "/spellcasting?id=partial-wiz",
        "/class-play?id=partial-wiz",
    ] {
        let (st, html) = get_text(&router, uri).await;
        assert_eq!(st, StatusCode::OK, "{uri}");
        assert!(
            html.contains("Partial snapshot availability"),
            "{uri} should render partial domain summary"
        );
        assert!(
            html.contains("Companions"),
            "{uri} should attribute diagnostic to Companions"
        );
        assert!(!html.contains("<script"), "{uri} must remain zero-JS");
    }

    let _ = std::fs::remove_dir_all(characters_root);
}

#[tokio::test]
async fn classes_and_spellcasting_server_side_pagination_and_filtering() {
    let characters_root = temp_characters_root("pagination");
    let router = app(web_config(characters_root.clone()));

    // 1. `/classes` pagination + query filtering.
    let (st1, page1) = get_text(&router, "/classes?per_page=5&page=1").await;
    assert_eq!(st1, StatusCode::OK);
    assert!(page1.contains(r#"aria-label="Class catalog pagination""#));
    assert!(page1.contains("Showing 1–5 of"));
    assert!(page1.contains("Page 1 /"));
    assert!(page1.contains("Next →"));
    assert!(!page1.contains("← Previous"));
    assert!(!page1.contains("<script"));

    let (st2, page2) = get_text(&router, "/classes?per_page=5&page=2").await;
    assert_eq!(st2, StatusCode::OK);
    assert!(page2.contains("Showing 6–10 of"));
    assert!(page2.contains("Page 2 /"));
    assert!(page2.contains("← Previous"));
    assert!(page2.contains("Next →"));

    let (st_q, filtered) = get_text(&router, "/classes?q=Wizard&per_page=5&page=1").await;
    assert_eq!(st_q, StatusCode::OK);
    assert!(filtered.contains("Wizard"));
    assert!(filtered.contains("value=\"Wizard\""));

    let (st_none, empty_q) = get_text(&router, "/classes?q=NoSuchClassXYZ999").await;
    assert_eq!(st_none, StatusCode::OK);
    assert!(empty_q.contains("No matching classes"));

    // 2. `/spellcasting` known & available spell pagination + search filtering.
    let (_, _) = post_form_follow(
        &router,
        "/build",
        "op=create&id=paged-warmage&name=Paged+Warmage&race_id=Human&alignment=NG&class=Warmage&hp=6&STR=10&DEX=12&CON=14&INT=14&WIS=10&CHA=16",
    )
    .await;

    let (sp_st1, sp_p1) = get_text(
        &router,
        "/spellcasting?id=paged-warmage&track=Warmage&per_page=3&page=1",
    )
    .await;
    assert_eq!(sp_st1, StatusCode::OK);
    assert!(sp_p1.contains(r#"aria-label="Known spells pagination""#));
    assert!(sp_p1.contains("Showing 1–3 of"));
    assert!(sp_p1.contains("Next →"));
    assert!(!sp_p1.contains("<script"));

    let (sp_st2, sp_p2) = get_text(
        &router,
        "/spellcasting?id=paged-warmage&track=Warmage&per_page=3&page=2",
    )
    .await;
    assert_eq!(sp_st2, StatusCode::OK);
    assert!(sp_p2.contains("Showing 4–6 of"));
    assert!(sp_p2.contains("← Previous"));

    let (sp_q_st, sp_q) = get_text(
        &router,
        "/spellcasting?id=paged-warmage&track=Warmage&q=Magic+Missile&per_page=5&page=1",
    )
    .await;
    assert_eq!(sp_q_st, StatusCode::OK);
    assert!(sp_q.contains("Magic Missile"));
    assert!(sp_q.contains("Showing 1–1 of 1"));

    let _ = std::fs::remove_dir_all(characters_root);
}

#[tokio::test]
async fn aria_landmarks_focus_styles_and_print_css_contracts() {
    let characters_root = temp_characters_root("aria-print");
    let router = app(web_config(characters_root.clone()));

    for uri in [
        "/",
        "/build",
        "/spellcasting",
        "/class-play",
        "/classes",
        "/editor",
        "/workbench",
    ] {
        let (status, html) = get_text(&router, uri).await;
        assert_eq!(status, StatusCode::OK, "{uri}");
        assert!(
            html.contains(
                r##"<a class="skip-link" href="#main-content">Skip to main content</a>"##
            ),
            "{uri} missing skip-to-main-content landmark"
        );
        assert!(
            html.contains(r#"<main id="main-content" tabindex="-1">"#),
            "{uri} missing #main-content landmark"
        );
        assert!(
            html.contains(r#"aria-label="Main navigation""#),
            "{uri} missing labeled primary nav"
        );
        assert!(
            !html.contains("<nav>"),
            "{uri} must label every <nav> landmark with aria-label"
        );
        assert!(!html.contains("<script"), "{uri} must remain zero-JS");
    }

    let (css_status, css) = get_text(&router, "/assets/workbench.css").await;
    assert_eq!(css_status, StatusCode::OK);
    assert!(css.contains("@page"));
    assert!(css.contains("@media print"));
    assert!(css.contains("break-inside: avoid"));
    assert!(css.contains(":focus-visible"));
    assert!(css.contains(".history-bar"));
    assert!(css.contains("#333333"));

    let _ = std::fs::remove_dir_all(characters_root);
}

#[tokio::test]
async fn export_statblock_and_foundry_vtt_via_api_and_home_links() {
    let characters_root = temp_characters_root("export-formats");
    let router = app(web_config(characters_root.clone()));

    let (_, _) = post_form_follow(
        &router,
        "/build",
        "op=create&id=export-hero&name=Export+Hero&race_id=Human&alignment=LG&class=Fighter&hp=10&STR=16&DEX=12&CON=14&INT=10&WIS=12&CHA=10",
    )
    .await;

    // 1. Home page `/` displays direct Statblock & Foundry VTT export links.
    let (home_st, home_html) = get_text(&router, "/?id=export-hero").await;
    assert_eq!(home_st, StatusCode::OK);
    assert!(home_html.contains(r#"aria-label="Character exports""#));
    assert!(home_html.contains("/api/export?id=export-hero&amp;format=statblock"));
    assert!(home_html.contains("/api/export?id=export-hero&amp;format=foundry-vtt"));

    // 2. Direct GET `/api/export?id=export-hero&format=statblock`.
    let sb_resp = router
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/export?id=export-hero&format=statblock")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(sb_resp.status(), StatusCode::OK);
    assert_eq!(
        sb_resp.headers()["content-type"],
        "text/plain; charset=utf-8"
    );
    let sb_text = String::from_utf8(
        axum::body::to_bytes(sb_resp.into_body(), usize::MAX)
            .await
            .unwrap()
            .to_vec(),
    )
    .unwrap();
    assert!(sb_text.contains("Export Hero"));
    assert!(sb_text.contains("DEFENSE") && sb_text.contains("AC "));
    assert!(sb_text.contains("STR 16 (+3)"));

    // 3. Direct GET `/api/export?id=export-hero&format=foundry-vtt`.
    let fv_resp = router
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/export?id=export-hero&format=foundry-vtt")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(fv_resp.status(), StatusCode::OK);
    assert_eq!(
        fv_resp.headers()["content-type"],
        "application/json; charset=utf-8"
    );
    let fv_json: serde_json::Value = serde_json::from_slice(
        &axum::body::to_bytes(fv_resp.into_body(), usize::MAX)
            .await
            .unwrap(),
    )
    .unwrap();
    assert_eq!(fv_json["name"], "Export Hero");
    assert_eq!(fv_json["type"], "character");
    assert!(fv_json["system"]["abilities"]["str"].is_object());
    assert!(fv_json["flags"]["gladius"].is_object());

    // 4. POST `/api/export` with `format: "statblock"` and `format: "foundry-vtt"`.
    for (fmt, expected_mime) in [
        ("statblock", "text/plain; charset=utf-8"),
        ("foundry-vtt", "application/json; charset=utf-8"),
    ] {
        let resp = router
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/export")
                    .header("content-type", "application/json")
                    .body(Body::from(format!(
                        r#"{{"id":"export-hero","format":"{fmt}"}}"#
                    )))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK, "POST /api/export {fmt}");
        let body: serde_json::Value = serde_json::from_slice(
            &axum::body::to_bytes(resp.into_body(), usize::MAX)
                .await
                .unwrap(),
        )
        .unwrap();
        assert_eq!(body["format"], fmt);
        assert_eq!(body["content_type"], expected_mime);
        assert!(body["content"].as_str().is_some_and(|s| !s.is_empty()));
        assert!(body["pcg"]
            .as_str()
            .is_some_and(|s| s.contains("CHARACTERNAME:")));
    }

    // 5. Unknown format returns 400 Bad Request.
    let bad_resp = router
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/export?id=export-hero&format=nonexistent-format")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(bad_resp.status(), StatusCode::BAD_REQUEST);

    let _ = std::fs::remove_dir_all(characters_root);
}

#[tokio::test]
async fn structured_engine_error_and_stale_revision_http_mapping() {
    let characters_root = temp_characters_root("error-mapping");
    let router = app(web_config(characters_root.clone()));

    let (_, _) = post_form_follow(
        &router,
        "/build",
        "op=create&id=err-fighter&name=Err+Fighter&race_id=Human&alignment=NG&class=Fighter&hp=10&STR=14&DEX=12&CON=12&INT=10&WIS=10&CHA=10",
    )
    .await;

    // 1. Magic preview on non-caster returns 422 with structured decision_status + code.
    let magic_resp = router
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/characters/err-fighter/magic")
                .header("content-type", "application/json")
                .body(Body::from(
                    r#"{"cast":{"class_id":"Wizard","spell":"Magic Missile"}}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(magic_resp.status(), StatusCode::UNPROCESSABLE_ENTITY);
    let magic_json: serde_json::Value = serde_json::from_slice(
        &axum::body::to_bytes(magic_resp.into_body(), usize::MAX)
            .await
            .unwrap(),
    )
    .unwrap();
    assert_eq!(magic_json["available"], false);
    assert!(magic_json["decision_status"].is_string());
    assert!(magic_json["status_label"].is_string());
    assert!(magic_json["code"].is_string());

    // 2. Missing character magic preview returns 404 Not Found.
    let missing_resp = router
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/characters/no-such-hero/magic")
                .header("content-type", "application/json")
                .body(Body::from(
                    r#"{"cast":{"class_id":"Wizard","spell":"Magic Missile"}}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(missing_resp.status(), StatusCode::NOT_FOUND);

    // 3. Stale revision on level-up returns 409 Conflict with code = stale_revision.
    let conflict_resp = router
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/characters/err-fighter/level-up")
                .header("content-type", "application/json")
                .body(Body::from(
                    r#"{"pcc":"data/profiles/wotc_official.toml","revision":999,"request":{"class":"Fighter","hp_gained":6}}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(conflict_resp.status(), StatusCode::CONFLICT);
    let conflict_json: serde_json::Value = serde_json::from_slice(
        &axum::body::to_bytes(conflict_resp.into_body(), usize::MAX)
            .await
            .unwrap(),
    )
    .unwrap();
    assert_eq!(conflict_json["code"], "stale_revision");

    let _ = std::fs::remove_dir_all(characters_root);
}
