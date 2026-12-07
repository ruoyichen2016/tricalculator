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

fn collect_rust_files_recursive(dir: &std::path::Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        panic!("failed to read directory {}", dir.display());
    };
    let mut paths: Vec<PathBuf> = entries
        .filter_map(|entry| entry.ok().map(|e| e.path()))
        .collect();
    paths.sort();
    for path in paths {
        if path.is_dir() {
            collect_rust_files_recursive(&path, out);
        } else if path.extension().and_then(|ext| ext.to_str()) == Some("rs") {
            out.push(path);
        }
    }
}

fn skip_string_literal(src: &str, i: &mut usize, out: &mut String, keep: bool) {
    let bytes = src.as_bytes();
    let n = bytes.len();
    out.push(if keep { '"' } else { ' ' });
    *i += 1;
    while *i < n {
        if bytes[*i] == b'\\' && *i + 1 < n {
            out.push(if keep { '\\' } else { ' ' });
            *i += 1;
            let Some(next) = src[*i..].chars().next() else {
                break;
            };
            out.push(if next == '\n' {
                '\n'
            } else if keep {
                next
            } else {
                ' '
            });
            *i += next.len_utf8();
            continue;
        }
        let Some(ch) = src[*i..].chars().next() else {
            break;
        };
        out.push(if ch == '\n' {
            '\n'
        } else if keep {
            ch
        } else {
            ' '
        });
        *i += ch.len_utf8();
        if ch == '"' {
            break;
        }
    }
}

fn try_skip_raw_string(src: &str, i: &mut usize, out: &mut String, keep: bool) -> bool {
    let bytes = src.as_bytes();
    let n = bytes.len();
    let mut j = *i;
    if matches!(bytes[j], b'b' | b'c') && j + 1 < n && bytes[j + 1] == b'r' {
        j += 1;
    }
    if bytes[j] != b'r' {
        return false;
    }
    if *i > 0 && (bytes[*i - 1].is_ascii_alphanumeric() || bytes[*i - 1] == b'_') {
        return false;
    }
    let mut k = j + 1;
    while k < n && bytes[k] == b'#' {
        k += 1;
    }
    if k >= n || bytes[k] != b'"' {
        return false;
    }
    let hashes = k - (j + 1);
    let end_delim = format!("\"{}", "#".repeat(hashes));
    for &b in &bytes[*i..=k] {
        out.push(if keep { b as char } else { ' ' });
    }
    *i = k + 1;
    while *i < n {
        if src[*i..].starts_with(&end_delim) {
            for b in end_delim.bytes() {
                out.push(if keep { b as char } else { ' ' });
            }
            *i += end_delim.len();
            break;
        }
        let Some(ch) = src[*i..].chars().next() else {
            break;
        };
        out.push(if ch == '\n' {
            '\n'
        } else if keep {
            ch
        } else {
            ' '
        });
        *i += ch.len_utf8();
    }
    true
}

fn strip_comments_and_cfg_test_items(src: &str) -> String {
    let bytes = src.as_bytes();
    let n = bytes.len();
    let mut out = String::with_capacity(n);
    let mut i = 0;
    let mut block_comment = 0usize;
    let mut skip_state = 0u8;
    let mut skip_braces = 0usize;
    let mut skip_brackets = 0usize;

    while i < n {
        let ch = bytes[i] as char;
        let keep = skip_state == 0;
        if block_comment > 0 {
            if ch == '/' && i + 1 < n && bytes[i + 1] == b'*' {
                block_comment += 1;
                out.push_str("  ");
                i += 2;
            } else if ch == '*' && i + 1 < n && bytes[i + 1] == b'/' {
                block_comment -= 1;
                out.push_str("  ");
                i += 2;
            } else {
                out.push(if ch == '\n' { '\n' } else { ' ' });
                i += 1;
            }
            continue;
        }
        if ch == '/' && i + 1 < n && bytes[i + 1] == b'/' {
            while i < n && bytes[i] != b'\n' {
                out.push(' ');
                i += 1;
            }
            continue;
        }
        if ch == '/' && i + 1 < n && bytes[i + 1] == b'*' {
            block_comment = 1;
            out.push_str("  ");
            i += 2;
            continue;
        }
        if matches!(ch, 'r' | 'b' | 'c') && try_skip_raw_string(src, &mut i, &mut out, keep) {
            continue;
        }
        if ch == '"' {
            skip_string_literal(src, &mut i, &mut out, keep);
            continue;
        }
        if ch == '\'' {
            if i + 1 < n && bytes[i + 1] == b'\\' {
                out.push(if keep { '\'' } else { ' ' });
                out.push(if keep { '\\' } else { ' ' });
                i += 2;
                while i < n && bytes[i] != b'\'' && bytes[i] != b'\n' {
                    out.push(if keep { bytes[i] as char } else { ' ' });
                    i += 1;
                }
                if i < n && bytes[i] == b'\'' {
                    out.push(if keep { '\'' } else { ' ' });
                    i += 1;
                }
                continue;
            } else if i + 2 < n && bytes[i + 2] == b'\'' && bytes[i + 1] != b'\n' {
                for &b in &bytes[i..i + 3] {
                    out.push(if keep { b as char } else { ' ' });
                }
                i += 3;
                continue;
            }
        }
        if skip_state == 0 && src[i..].starts_with("#[cfg(test)]") {
            skip_state = 1;
            out.push_str("            ");
            i += "#[cfg(test)]".len();
            continue;
        }
        if skip_state == 1 {
            if ch == '[' {
                skip_brackets += 1;
            } else if ch == ']' && skip_brackets > 0 {
                skip_brackets -= 1;
            } else if skip_brackets == 0 && ch == ';' {
                skip_state = 0;
            } else if skip_brackets == 0 && ch == '{' {
                skip_state = 2;
                skip_braces = 1;
            }
            out.push(if ch == '\n' { '\n' } else { ' ' });
            i += 1;
            continue;
        }
        if skip_state == 2 {
            if ch == '{' {
                skip_braces += 1;
            } else if ch == '}' {
                skip_braces = skip_braces.saturating_sub(1);
                if skip_braces == 0 {
                    skip_state = 0;
                }
            }
            out.push(if ch == '\n' { '\n' } else { ' ' });
            i += 1;
            continue;
        }
        let Some(full_ch) = src[i..].chars().next() else {
            break;
        };
        out.push(full_ch);
        i += full_ch.len_utf8();
    }
    out
}

fn find_result_string_occurrences(src: &str) -> Vec<(usize, String)> {
    let mut hits = Vec::new();
    let bytes = src.as_bytes();
    let mut pos = 0;
    while let Some(rel) = src[pos..].find("Result<") {
        let start = pos + rel;
        let prev_ident =
            start > 0 && (bytes[start - 1].is_ascii_alphanumeric() || bytes[start - 1] == b'_');
        if prev_ident {
            pos = start + "Result<".len();
            continue;
        }
        let inner_start = start + "Result<".len();
        let mut i = inner_start;
        let mut depth = 1usize;
        while i < bytes.len() && depth > 0 {
            match bytes[i] {
                b'<' => depth += 1,
                b'>' => depth -= 1,
                _ => {}
            }
            i += 1;
        }
        if depth == 0 {
            let inner = &src[inner_start..i - 1];
            let mut comma_split: Option<(&str, &str)> = None;
            let mut nested = 0usize;
            for (idx, ch) in inner.char_indices() {
                match ch {
                    '<' | '(' | '[' => nested += 1,
                    '>' | ')' | ']' => nested = nested.saturating_sub(1),
                    ',' if nested == 0 => {
                        comma_split = Some((&inner[..idx], &inner[idx + 1..]));
                        break;
                    }
                    _ => {}
                }
            }
            if let Some((_, err_ty)) = comma_split {
                if err_ty.trim() == "String" {
                    let line = src[..start].bytes().filter(|&b| b == b'\n').count() + 1;
                    let sig = src[start..i].replace('\n', " ");
                    hits.push((line, sig));
                }
            }
        }
        pos = inner_start;
    }
    hits
}

#[test]
fn web_src_has_zero_production_result_string_and_enforces_zero_js_and_form_spec() {
    let src_root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    collect_rust_files_recursive(&src_root, &mut files);
    assert!(
        !files.is_empty(),
        "expected Rust source files under pcgen-web/src"
    );

    let mut result_string_hits = Vec::new();
    let mut raw_form_hits = Vec::new();
    let mut script_hits = Vec::new();
    let mut page_error_hits = Vec::new();

    for file in files {
        if file.file_name().and_then(|n| n.to_str()) == Some("tests.rs") {
            continue;
        }
        let Ok(raw) = std::fs::read_to_string(&file) else {
            panic!("failed to read {}", file.display());
        };
        let prod = strip_comments_and_cfg_test_items(&raw);
        let rel = file
            .strip_prefix(&src_root)
            .map(|p| p.display().to_string())
            .unwrap_or_else(|_| file.display().to_string());

        for (line, sig) in find_result_string_occurrences(&prod) {
            result_string_hits.push(format!("{rel}:{line}: {sig}"));
        }
        if rel != "form_spec.rs" && prod.contains("<form") {
            raw_form_hits.push(rel.clone());
        }
        if prod.contains("<script") {
            script_hits.push(rel.clone());
        }
        if prod.contains("fn page_error(") {
            page_error_hits.push(rel);
        }
    }

    assert!(
        result_string_hits.is_empty(),
        "production Result<_, String> must be strictly 0 across pcgen-web/src/**, found:\n{}",
        result_string_hits.join("\n")
    );
    assert!(
        raw_form_hits.is_empty(),
        "raw <form tags outside form_spec.rs: {raw_form_hits:?}"
    );
    assert!(
        script_hits.is_empty(),
        "<script tags in production pcgen-web/src: {script_hits:?}"
    );
    assert!(
        page_error_hits.is_empty(),
        "unbadged page_error helper still present in: {page_error_hits:?}"
    );
}

#[tokio::test]
async fn unified_decision_status_badges_render_across_html_routes_and_error_categories() {
    let characters_root = temp_characters_root("unified-badges");
    let router = app(web_config(characters_root.clone()));

    // 1. Applied badge on character creation (POST /build -> 303 -> GET /build).
    let (_, created_html) = post_form_follow(
        &router,
        "/build",
        "op=create&id=badge-mage&name=Badge+Mage&race_id=Human&alignment=NG&class=Warmage&hp=6&STR=10&DEX=12&CON=12&INT=16&WIS=10&CHA=14",
    )
    .await;
    assert!(created_html.contains(r#"data-status="Satisfied""#));
    assert!(created_html.contains(r#"data-outcome="applied""#));
    assert!(created_html.contains(r#"<span class="decision Satisfied">Applied</span>"#));

    let (_, _) = post_form_follow(
        &router,
        "/build",
        "op=create&id=badge-fighter&name=Badge+Fighter&race_id=Human&alignment=NG&class=Fighter&hp=10&STR=16&DEX=12&CON=14&INT=10&WIS=10&CHA=10",
    )
    .await;

    // 2. Preview badge on /workbench/cast preview resolution.
    let (_, preview_html) = post_form_follow(
        &router,
        "/workbench/cast",
        "id=badge-mage&class_id=Warmage&spell=Magic+Missile&turning_spent=0&stored=0&spent_level=1&slots_spent=0&heighten_to=&entry_class=",
    )
    .await;
    assert!(preview_html.contains(r#"<span class="decision Satisfied">Preview</span>"#));

    // 3. InvalidInput badge on malformed /workbench/cast field and missing /class-play op.
    let (_, bad_num_html) = post_form_follow(
        &router,
        "/workbench/cast",
        "id=badge-mage&class_id=Warmage&spell=Magic+Missile&turning_spent=bogus&stored=0&spent_level=1&slots_spent=0&heighten_to=&entry_class=",
    )
    .await;
    assert!(bad_num_html.contains(r#"data-status="Failed""#));
    assert!(bad_num_html.contains(r#"data-outcome="invalid_input""#));
    assert!(bad_num_html.contains(r#"<span class="decision Failed">Invalid input</span>"#));

    let (_, missing_op_html) =
        post_form_follow(&router, "/class-play", "id=badge-mage&revision=1").await;
    assert!(missing_op_html.contains(r#"data-outcome="invalid_input""#));
    assert!(missing_op_html.contains(r#"<span class="decision Failed">Invalid input</span>"#));

    // 4. NotFound badge on missing character across /, /workbench, and /editor.
    for uri in [
        "/?id=no-such-badge-hero",
        "/workbench?id=no-such-badge-hero",
        "/editor?id=no-such-badge-hero",
    ] {
        let (status, html) = get_text(&router, uri).await;
        assert_eq!(status, StatusCode::OK, "GET {uri}");
        assert!(
            html.contains(r#"data-outcome="not_found""#),
            "{uri}: {html}"
        );
        assert!(
            html.contains(r#"<span class="decision Failed">Not found</span>"#),
            "{uri}: {html}"
        );
        assert!(!html.contains("<script"));
    }

    // 5. Conflict badge on stale revision across /class-play and /build.
    let (_, stale_cp_html) = post_form_follow(
        &router,
        "/class-play",
        "id=badge-mage&revision=999&op=ordinary_defensive_clear",
    )
    .await;
    assert!(stale_cp_html.contains(r#"data-outcome="conflict""#));
    assert!(stale_cp_html.contains(r#"<span class="decision Failed">Conflict</span>"#));

    let (_, stale_build_html) = post_form_follow(
        &router,
        "/build",
        "id=badge-mage&level=1&revision=999&op=feat&name=Toughness",
    )
    .await;
    assert!(stale_build_html.contains(r#"data-outcome="conflict""#));
    assert!(stale_build_html.contains(r#"<span class="decision Failed">Conflict</span>"#));

    // 6. Rejected / RuleFailure badge on /spellcasting (non-caster Fighter) and /joker.
    let (_, rejected_html) = post_form_follow(
        &router,
        "/spellcasting",
        "id=badge-fighter&track=Wizard&spell=Magic+Missile&revision=1&op=preview",
    )
    .await;
    assert!(rejected_html.contains(r#"data-status="Failed""#));
    assert!(rejected_html.contains(r#"data-outcome="rejected""#));
    assert!(rejected_html.contains(r#"<span class="decision Failed">Rejected</span>"#));

    // 7. NeedsRuling badge on /joker (equal temporary HP with different durations).
    let (joker_status, joker_html) = get_text(
        &router,
        "/joker?submitted=1&class_level=4&spell_level=6&allies=4&chosen=1&spell_hp=18&spell_duration=10",
    )
    .await;
    assert_eq!(joker_status, StatusCode::OK);
    assert!(joker_html.contains(r#"data-status="NeedsRuling""#));
    assert!(joker_html.contains(r#"data-outcome="needs_ruling""#));
    assert!(joker_html.contains(r#"<span class="decision NeedsRuling">Needs ruling</span>"#));
    assert!(!joker_html.contains("<script"));

    // 8. MissingEvidence badge on /class-play (unregistered interrupting hit for ordinary casting).
    let (_, missing_ev_html) = post_form_follow(
        &router,
        "/class-play",
        "id=badge-mage&revision=1&op=ordinary_injury_queue&class_id=Warmage&spell=Magic+Missile&hit_id=missing-hit&die=10&source=combat&actual_during_casting=on",
    )
    .await;
    assert!(missing_ev_html.contains(r#"data-status="MissingEvidence""#));
    assert!(missing_ev_html.contains(r#"data-outcome="missing_evidence""#));
    assert!(missing_ev_html
        .contains(r#"<span class="decision MissingEvidence">Missing evidence</span>"#));

    // 9. NotImplemented badge on /workbench/cast (entry class without native entry model).
    let (_, not_impl_html) = post_form_follow(
        &router,
        "/workbench/cast",
        "id=badge-mage&class_id=Warmage&spell=Magic+Missile&turning_spent=0&stored=0&spent_level=1&slots_spent=0&heighten_to=&entry_class=UnmodeledPrestige",
    )
    .await;
    assert!(not_impl_html.contains(r#"data-status="NotImplemented""#));
    assert!(not_impl_html.contains(r#"data-outcome="not_implemented""#));
    assert!(
        not_impl_html.contains(r#"<span class="decision NotImplemented">Not implemented</span>"#)
    );

    let _ = std::fs::remove_dir_all(characters_root);
}

fn live_encounter_draft(
    id: &str,
    class_name: &str,
    level: u32,
    alignment: &str,
    foe_id: &str,
) -> CharacterDraft {
    use pcgen_core::actions::ReactiveActions;
    use pcgen_core::class_play::{HitPoints, SceneActor, SpellDefenses, TargetBody, TargetPath};
    let mut draft = CharacterDraft {
        id: id.into(),
        name: format!("Live {class_name}"),
        race_id: "Human".into(),
        alignment: alignment.into(),
        stats: BTreeMap::from([
            ("STR".into(), 16),
            ("DEX".into(), 14),
            ("CON".into(), 14),
            ("INT".into(), 12),
            ("WIS".into(), 14),
            ("CHA".into(), 16),
        ]),
        advancement: (1..=level)
            .map(|lvl| AdvancementFrame::single(lvl, class_name, lvl, 8, 0))
            .collect(),
        ..Default::default()
    };
    let actor = |allied: bool, x: i32| SceneActor {
        body: TargetBody::Living,
        creature_type: "Humanoid".into(),
        dead: false,
        allied,
        willing: allied,
        unconscious: false,
        x,
        y: 0,
        space: 5,
        touch_reach_feet: 5,
        path: TargetPath::Clear,
    };
    draft
        .class_play
        .scene
        .actors
        .insert("self".into(), actor(true, 0));
    draft
        .class_play
        .scene
        .actors
        .insert(foe_id.into(), actor(false, 1));
    for name in ["self", foe_id] {
        draft.class_play.scene.health.insert(
            name.into(),
            HitPoints {
                current: 60,
                maximum: 60,
                temporary: 0,
                stable: true,
            },
        );
        draft.class_play.scene.defenses.insert(
            name.into(),
            SpellDefenses {
                fortitude: 8,
                reflex: 8,
                will: 20,
                spell_resistance: 0,
            },
        );
    }
    draft.class_play.combat.tactics.reactive_actions = Some(ReactiveActions {
        turn: 1,
        own_turn_open: true,
        swift_used: false,
        blocked_through_turn: None,
        turn_ids: Default::default(),
    });
    draft
}

fn save_live_draft(repo: &CharacterRepository, draft: CharacterDraft) {
    let env = NativeSaveEnvelope::new(draft, "test-fp", Some("test-ref".to_string()))
        .with_pcc(Some("data/profiles/wotc_official.toml".into()));
    if let Err(err) = repo.save(&env) {
        panic!("failed saving test draft: {err}");
    }
}

fn load_live_draft(repo: &CharacterRepository, id: &str) -> CharacterDraft {
    match repo.load(id) {
        Ok(env) => env.character,
        Err(err) => panic!("failed reloading `{id}`: {err}"),
    }
}

fn assert_disk_class_play_lacks_keys(
    characters_root: &std::path::Path,
    id: &str,
    top_keys: &[&str],
    encounter_keys: &[&str],
    resource_keys: &[&str],
) {
    let raw = match std::fs::read_to_string(characters_root.join(format!("{id}.json"))) {
        Ok(s) => s,
        Err(err) => panic!("failed reading disk JSON for `{id}`: {err}"),
    };
    let val: serde_json::Value = match serde_json::from_str(&raw) {
        Ok(v) => v,
        Err(err) => panic!("failed parsing disk JSON for `{id}`: {err}"),
    };
    let Some(cp) = val
        .pointer("/character/class_play")
        .and_then(serde_json::Value::as_object)
    else {
        panic!("disk save for `{id}` missing /character/class_play object");
    };
    for key in top_keys {
        assert!(
            !cp.contains_key(*key),
            "`{id}` disk class_play must not persist retired key `{key}`"
        );
    }
    if let Some(enc) = cp.get("encounter").and_then(serde_json::Value::as_object) {
        for key in encounter_keys {
            assert!(
                !enc.contains_key(*key),
                "`{id}` disk class_play.encounter must not persist retired key `{key}`"
            );
        }
    }
    if let Some(res) = cp.get("resources").and_then(serde_json::Value::as_object) {
        for key in resource_keys {
            assert!(
                !res.contains_key(*key),
                "`{id}` disk class_play.resources must not persist retired key `{key}`"
            );
        }
    }
}

#[tokio::test]
async fn live_class_play_divine_and_arcane_ledger_surfaces_on_play_cards_and_tex() {
    let characters_root = temp_characters_root("live-divine-arcane-ledger");
    let repo = CharacterRepository::new(characters_root.clone());

    save_live_draft(
        &repo,
        live_encounter_draft("live-paladin", "Paladin", 4, "LG", "balor"),
    );
    save_live_draft(
        &repo,
        live_encounter_draft("live-druid", "Druid", 5, "NG", "orc"),
    );
    save_live_draft(
        &repo,
        live_encounter_draft("live-hexblade", "Hexblade", 12, "LN", "bandit"),
    );

    let router = app(web_config(characters_root.clone()));

    // 1. Divine — Paladin Smite Evil mutates Table 4 mark in EncounterLedger and surfaces in /tex.
    let (_, pal_html) = post_form_follow(
        &router,
        "/class-play",
        "id=live-paladin&revision=0&op=paladin_smite&target=balor&evil=on",
    )
    .await;
    assert!(
        pal_html.contains("Recorded."),
        "paladin smite failed: {pal_html}"
    );
    let paladin = load_live_draft(&repo, "live-paladin");
    assert_eq!(
        paladin.encounter_ledger.pending_smite_target(),
        Some("balor")
    );
    assert_disk_class_play_lacks_keys(
        &characters_root,
        "live-paladin",
        &["pending_smite_target"],
        &[],
        &[],
    );
    let (pc_st, pc_html) = get_text(&router, "/play-cards?id=live-paladin").await;
    assert_eq!(pc_st, StatusCode::OK);
    assert!(!pc_html.contains("<script"));
    let (tex_st, pal_tex) = get_text(&router, "/characters/live-paladin/export/tex").await;
    assert_eq!(tex_st, StatusCode::OK);
    assert!(
        pal_tex.contains("Paladin Smite") && pal_tex.contains("attack.melee +3"),
        "expected Paladin Smite mark with +3 attack delta in /tex"
    );

    // 2. Divine — Druid prohibited metal equipment sets Table 8 mask & Table 7 24h lockout.
    let (_, druid_on_html) = post_form_follow(
        &router,
        "/class-play",
        "id=live-druid&revision=0&op=druid_equipment_violation&prohibited_worn=on",
    )
    .await;
    assert!(
        druid_on_html.contains("Recorded."),
        "druid violation on failed: {druid_on_html}"
    );
    let druid_worn = load_live_draft(&repo, "live-druid");
    assert!(druid_worn
        .encounter_ledger
        .is_druid_prohibited_equipment_worn());
    let (_, druid_off_html) = post_form_follow(
        &router,
        "/class-play",
        "id=live-druid&revision=1&op=druid_equipment_violation",
    )
    .await;
    assert!(
        druid_off_html.contains("Recorded."),
        "druid violation off failed: {druid_off_html}"
    );
    let druid_locked = load_live_draft(&repo, "live-druid");
    assert!(!druid_locked
        .encounter_ledger
        .is_druid_prohibited_equipment_worn());
    assert!(druid_locked
        .encounter_ledger
        .druid_equipment_lockout_until()
        .is_some());
    assert_disk_class_play_lacks_keys(
        &characters_root,
        "live-druid",
        &[
            "druid_prohibited_equipment_worn",
            "druid_equipment_lockout_until",
        ],
        &[],
        &[],
    );

    // 3. Arcane — Hexblade's Curse + Aura of Unluck persist Table 2/3/7 ledger entries -> /class-play & /tex.
    let (_, curse_html) = post_form_follow(
        &router,
        "/class-play",
        "id=live-hexblade&revision=0&op=hexblade_curse&target=bandit&will_die=20&visible=on",
    )
    .await;
    assert!(
        curse_html.contains("Recorded."),
        "hexblade curse failed: {curse_html}"
    );
    let (_, unluck_html) = post_form_follow(
        &router,
        "/class-play",
        "id=live-hexblade&revision=1&op=hexblade_unluck",
    )
    .await;
    assert!(
        unluck_html.contains("Recorded."),
        "hexblade unluck failed: {unluck_html}"
    );
    assert!(unluck_html.contains("Curse already attempted in the current recorded round: true"));
    assert!(unluck_html.contains("bandit: immune to this Hexblade"));
    assert!(unluck_html.contains("Aura of Unluck expires at"));

    let hexblade = load_live_draft(&repo, "live-hexblade");
    assert_eq!(hexblade.encounter_ledger.hexblade_curse_turn(), Some(1));
    assert!(hexblade
        .encounter_ledger
        .hexblade_curse_save_immunity_until("bandit")
        .is_some());
    assert!(hexblade.encounter_ledger.hexblade_unluck_until().is_some());
    assert!(!hexblade.encounter_ledger.sustained_clocks.is_empty());
    assert_disk_class_play_lacks_keys(
        &characters_root,
        "live-hexblade",
        &[
            "hexblade_curse_turn",
            "hexblade_curse_save_immunity",
            "hexblade_unluck_until",
        ],
        &[],
        &[],
    );
    let (hex_pc_st, hex_pc_html) = get_text(&router, "/play-cards?id=live-hexblade").await;
    assert_eq!(hex_pc_st, StatusCode::OK);
    assert!(hex_pc_html.contains("Encounter Mechanisms"));
    assert!(!hex_pc_html.contains("<script"));
    let (hex_tex_st, hex_tex) = get_text(&router, "/characters/live-hexblade/export/tex").await;
    assert_eq!(hex_tex_st, StatusCode::OK);
    assert!(
        hex_tex.contains("Aura of Unluck"),
        "expected Aura of Unluck clock in /tex"
    );

    let _ = std::fs::remove_dir_all(characters_root);
}

#[tokio::test]
async fn live_class_play_martial_and_combat_ledger_surfaces_on_play_cards_and_tex() {
    let characters_root = temp_characters_root("live-martial-combat-ledger");
    let repo = CharacterRepository::new(characters_root.clone());

    save_live_draft(
        &repo,
        live_encounter_draft("live-samurai", "Samurai", 4, "LG", "oni"),
    );
    save_live_draft(
        &repo,
        live_encounter_draft("live-monk", "Monk", 15, "LG", "ogre"),
    );
    let mut barb = live_encounter_draft("live-barbarian", "Barbarian", 4, "CG", "troll");
    barb.abilities.push(("FEAT".into(), "Power Attack".into()));
    save_live_draft(&repo, barb);

    let router = app(web_config(characters_root.clone()));

    // 1. Martial — Samurai Kiai Smite writes Table 2 pool + Table 4 mark + Table 7 turn stamp.
    let (_, sam_html) = post_form_follow(
        &router,
        "/class-play",
        "id=live-samurai&revision=0&op=samurai_kiai",
    )
    .await;
    assert!(
        sam_html.contains("Recorded."),
        "samurai kiai failed: {sam_html}"
    );
    let samurai = load_live_draft(&repo, "live-samurai");
    assert_eq!(samurai.encounter_ledger.samurai_kiai_turn(), Some(1));
    assert_eq!(samurai.encounter_ledger.samurai_kiai_bonus(), Some(3));
    assert_disk_class_play_lacks_keys(
        &characters_root,
        "live-samurai",
        &["samurai_kiai_turn", "samurai_kiai_bonus"],
        &[],
        &[],
    );
    let (sam_tex_st, sam_tex) = get_text(&router, "/characters/live-samurai/export/tex").await;
    assert_eq!(sam_tex_st, StatusCode::OK);
    assert!(
        sam_tex.contains("Combat:samurai") && sam_tex.contains(r#"kiai\_smite +3"#),
        "expected Samurai Kiai Smite mark in /tex"
    );

    // 2. Martial — Monk Quivering Palm declaration writes Table 2 weekly pool + Table 4 pending mark.
    let (_, monk_html) = post_form_follow(
        &router,
        "/class-play",
        "id=live-monk&revision=0&op=palm_declare&target=ogre",
    )
    .await;
    assert!(
        monk_html.contains("Recorded."),
        "monk palm_declare failed: {monk_html}"
    );
    assert!(monk_html.contains("ogre"));
    let monk = load_live_draft(&repo, "live-monk");
    assert_eq!(monk.encounter_ledger.pending_quivering_palm(), Some("ogre"));
    assert_eq!(
        monk.encounter_ledger
            .weekly_resource_spent("monk_quivering_palm"),
        1
    );
    assert_disk_class_play_lacks_keys(
        &characters_root,
        "live-monk",
        &["pending_quivering_palm", "quivering_palms"],
        &[],
        &["weekly"],
    );
    let (monk_tex_st, monk_tex) = get_text(&router, "/characters/live-monk/export/tex").await;
    assert_eq!(monk_tex_st, StatusCode::OK);
    assert!(
        monk_tex.contains("Martial:quivering") && monk_tex.contains("Active mark on ogre"),
        "expected Monk Quivering Palm pool & mark in /tex"
    );

    // 3. Combat — Barbarian Rage + end_rage + Power Attack write Table 2/7 EncounterLedger entries.
    let (_, rage_html) = post_form_follow(
        &router,
        "/class-play",
        "id=live-barbarian&revision=0&op=resolve_feature&class=Barbarian&feature=Rage&during_own_action=on",
    )
    .await;
    assert!(
        rage_html.contains("Recorded."),
        "barbarian rage failed: {rage_html}"
    );
    let (_, end_rage_html) = post_form_follow(
        &router,
        "/class-play",
        "id=live-barbarian&revision=1&op=end_rage",
    )
    .await;
    assert!(
        end_rage_html.contains("Recorded."),
        "barbarian end_rage failed: {end_rage_html}"
    );
    let (_, pa_html) = post_form_follow(
        &router,
        "/class-play",
        "id=live-barbarian&revision=2&op=combat_power_attack&penalty=2&source=Table&before_attacks=on",
    )
    .await;
    assert!(
        pa_html.contains("Recorded."),
        "power attack failed: {pa_html}"
    );

    let barbarian = load_live_draft(&repo, "live-barbarian");
    assert!(barbarian.encounter_ledger.encounter_rage_used());
    assert_eq!(
        barbarian
            .encounter_ledger
            .power_attack_round()
            .map(|r| r.penalty),
        Some(2)
    );
    assert_disk_class_play_lacks_keys(
        &characters_root,
        "live-barbarian",
        &["power_attack_round"],
        &["rage_used"],
        &[],
    );
    let (barb_pc_st, barb_pc_html) = get_text(&router, "/play-cards?id=live-barbarian").await;
    assert_eq!(barb_pc_st, StatusCode::OK);
    assert!(barb_pc_html.contains("Encounter Mechanisms"));
    assert!(!barb_pc_html.contains("<script"));
    let (barb_tex_st, barb_tex) = get_text(&router, "/characters/live-barbarian/export/tex").await;
    assert_eq!(barb_tex_st, StatusCode::OK);
    assert!(
        barb_tex.contains("Encounter:rage Used"),
        "expected Encounter:rage Used pool in /tex"
    );

    let _ = std::fs::remove_dir_all(characters_root);
}

#[tokio::test]
async fn stat_dag_provenance_renders_zero_js_expandable_details_on_character_sheet() {
    let characters_root = temp_characters_root("stat-provenance");
    let repo = CharacterRepository::new(characters_root.clone());

    let draft = CharacterDraft {
        id: "prov-web-hero".into(),
        name: "Sera Ironwall".into(),
        race_id: "Human".into(),
        alignment: "LG".into(),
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
        equipment: vec!["Chainmail".into()],
        abilities: vec![("FEAT".into(), "Improved Initiative".into())],
        ..CharacterDraft::default()
    };
    let envelope = NativeSaveEnvelope::new(draft, "test-rules", None)
        .with_pcc(Some("data/profiles/wotc_official.toml".into()));
    if let Err(err) = repo.save(&envelope) {
        panic!("failed to save draft: {err}");
    }

    let router = app(web_config(characters_root.clone()));
    let (status, html) = get_text(&router, "/?id=prov-web-hero").await;
    assert_eq!(status, StatusCode::OK);
    assert!(
        !html.contains("<script"),
        "character sheet with StatDAG provenance must remain zero-JS"
    );
    let details_count = html
        .matches("<details class=\"provenance-details\">")
        .count();
    assert_eq!(
        details_count, 4,
        "expected 4 expandable StatDAG provenance strips (AC, Saves, Initiative, Maneuvers), found {details_count}"
    );
    assert!(html.contains("10 Base"), "expected AC Base provenance term");
    assert!(
        html.contains("Fortitude "),
        "expected Fortitude provenance formula"
    );
    assert!(
        html.contains("Initiative "),
        "expected Initiative provenance formula"
    );
    assert!(
        html.contains("Improved Initiative"),
        "expected Improved Initiative source in provenance"
    );
    assert!(html.contains("BAB "), "expected BAB provenance formula");

    let _ = std::fs::remove_dir_all(characters_root);
}
