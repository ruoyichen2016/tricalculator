//! Security and concurrency regression tests for `pcgen-web`:
//! - Strict canonical path confinement in `/api/curated` (`curated()` / `curated_cases()`)
//!   including path traversal, out-of-root absolute paths, and escaped symlinks.
//! - Non-blocking `spawn_blocking` offloading across all HTML GET/POST routes,
//!   `/api/curated`, and `/api/characters/{id}/magic`.

use axum::body::Body;
use axum::http::{Request, StatusCode};
use pcgen_web::{app, WebConfig};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use tower::ServiceExt;

struct TempDirGuard(PathBuf);

impl TempDirGuard {
    fn new(label: &str) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "pcgen-web-async-sec-{label}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create temp dir");
        Self(dir)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn fixtures_root() -> PathBuf {
    workspace_root().join("tests/fixtures")
}

fn copy_mini_campaign(dest_dir: &Path, extra_ability_line: Option<&str>) {
    let src_dir = fixtures_root().join("campaign-mini");
    std::fs::create_dir_all(dest_dir).expect("create campaign dir");
    for entry in std::fs::read_dir(&src_dir).expect("read campaign-mini fixture dir") {
        let entry = entry.expect("dir entry");
        let target = dest_dir.join(entry.file_name());
        std::fs::copy(entry.path(), &target).expect("copy fixture file");
    }
    if let Some(extra) = extra_ability_line {
        let abilities_path = dest_dir.join("mini_abilities.lst");
        let mut contents = std::fs::read_to_string(&abilities_path).expect("read mini_abilities");
        if !contents.ends_with('\n') {
            contents.push('\n');
        }
        contents.push_str(extra);
        contents.push('\n');
        std::fs::write(&abilities_path, contents).expect("write mini_abilities");
    }
}

fn write_cohort_manifest(cohort_root: &Path, json: &serde_json::Value) {
    let manifest_dir = cohort_root.join("tests/fixtures/differential");
    std::fs::create_dir_all(&manifest_dir).expect("create differential dir");
    std::fs::write(
        manifest_dir.join("broad_cohort.json"),
        serde_json::to_string_pretty(json).expect("serialize cohort json"),
    )
    .expect("write broad_cohort.json");
}

async fn response_text(response: axum::response::Response) -> String {
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .expect("read response body");
    String::from_utf8(bytes.to_vec()).expect("utf-8 body")
}

#[tokio::test]
async fn curated_confines_paths_and_rejects_traversal_and_escaped_symlinks() {
    let sandbox = TempDirGuard::new("curated-confinement");
    let data_root = sandbox.path().join("data_root");
    let cohort_root = sandbox.path().join("cohort_root");
    let outside_root = sandbox.path().join("outside_root");
    let characters_root = sandbox.path().join("characters");
    std::fs::create_dir_all(&data_root).unwrap();
    std::fs::create_dir_all(&cohort_root).unwrap();
    std::fs::create_dir_all(&outside_root).unwrap();

    // Valid campaign strictly inside data_root.
    copy_mini_campaign(
        &data_root.join("campaign-mini"),
        Some("In Root Repeatable\tCATEGORY:Feat\tTYPE:General\tMULT:YES\tSTACK:YES"),
    );

    // Out-of-root campaign that must NEVER be exposed or compiled.
    copy_mini_campaign(
        &outside_root.join("secret-campaign"),
        Some("Secret Outside Repeatable\tCATEGORY:Feat\tTYPE:General\tMULT:YES\tSTACK:YES"),
    );

    let abs_in_root_pcc = data_root
        .join("campaign-mini/mini.pcc")
        .canonicalize()
        .unwrap();
    let abs_in_root_pcg = data_root
        .join("campaign-mini/mini_character.pcg")
        .canonicalize()
        .unwrap();
    let abs_outside_pcc = outside_root
        .join("secret-campaign/mini.pcc")
        .canonicalize()
        .unwrap();
    let abs_outside_pcg = outside_root
        .join("secret-campaign/mini_character.pcg")
        .canonicalize()
        .unwrap();

    #[cfg(unix)]
    {
        use std::os::unix::fs::symlink;
        symlink(&abs_outside_pcc, data_root.join("escaped_pcc.pcc")).unwrap();
        symlink(&abs_outside_pcg, data_root.join("escaped_pcg.pcg")).unwrap();
        symlink(
            outside_root.join("secret-campaign"),
            data_root.join("escaped_dir"),
        )
        .unwrap();
        symlink(&abs_in_root_pcc, data_root.join("internal_alias.pcc")).unwrap();
    }

    let mut cases_map = serde_json::Map::new();
    cases_map.insert(
        "01_valid_relative".into(),
        serde_json::json!({
            "pcc": "campaign-mini/mini.pcc",
            "pcg": "campaign-mini/mini_character.pcg"
        }),
    );
    cases_map.insert(
        "02_valid_abs_in_root".into(),
        serde_json::json!({
            "pcc": abs_in_root_pcc.to_string_lossy(),
            "pcg": abs_in_root_pcg.to_string_lossy()
        }),
    );
    cases_map.insert(
        "04_traversal_dotdot".into(),
        serde_json::json!({
            "pcc": "../outside_root/secret-campaign/mini.pcc",
            "pcg": "campaign-mini/mini_character.pcg"
        }),
    );
    cases_map.insert(
        "05_absolute_outside".into(),
        serde_json::json!({
            "pcc": abs_outside_pcc.to_string_lossy(),
            "pcg": abs_outside_pcg.to_string_lossy()
        }),
    );
    cases_map.insert(
        "09_directory_not_file".into(),
        serde_json::json!({
            "pcc": "campaign-mini",
            "pcg": "campaign-mini/mini_character.pcg"
        }),
    );
    #[cfg(unix)]
    {
        cases_map.insert(
            "03_valid_internal_symlink".into(),
            serde_json::json!({
                "pcc": "internal_alias.pcc",
                "pcg": "campaign-mini/mini_character.pcg"
            }),
        );
        cases_map.insert(
            "06_escaped_pcc_symlink".into(),
            serde_json::json!({
                "pcc": "escaped_pcc.pcc",
                "pcg": "campaign-mini/mini_character.pcg"
            }),
        );
        cases_map.insert(
            "07_escaped_pcg_symlink".into(),
            serde_json::json!({
                "pcc": "campaign-mini/mini.pcc",
                "pcg": "escaped_pcg.pcg"
            }),
        );
        cases_map.insert(
            "08_escaped_dir_symlink".into(),
            serde_json::json!({
                "pcc": "escaped_dir/mini.pcc",
                "pcg": "escaped_dir/mini_character.pcg"
            }),
        );
    }

    write_cohort_manifest(&cohort_root, &serde_json::json!({ "cases": cases_map }));

    let router = app(WebConfig {
        data_root: data_root.clone(),
        cohort_root: cohort_root.clone(),
        characters_root,
        allowed_hosts: Vec::new(),
    });

    let response = router
        .oneshot(
            Request::builder()
                .uri("/api/curated")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let body = response_text(response).await;
    let outside_str = outside_root.to_string_lossy();
    let data_root_str = data_root.to_string_lossy();
    assert!(
        !body.contains(outside_str.as_ref()),
        "response must never leak out-of-root host path: {body}"
    );
    assert!(
        !body.contains(data_root_str.as_ref()),
        "response must relativize in-root absolute paths instead of leaking host paths: {body}"
    );
    assert!(
        !body.contains("secret_outside_repeatable"),
        "out-of-root campaign must never be compiled: {body}"
    );

    let json: serde_json::Value = serde_json::from_str(&body).unwrap();
    let cases = json["cases"].as_array().expect("cases array");
    let labels: Vec<&str> = cases
        .iter()
        .map(|entry| entry["label"].as_str().unwrap())
        .collect();
    #[cfg(unix)]
    assert_eq!(
        labels,
        vec![
            "01_valid_relative",
            "02_valid_abs_in_root",
            "03_valid_internal_symlink"
        ],
        "only strictly confined cases should be returned"
    );
    #[cfg(not(unix))]
    assert_eq!(
        labels,
        vec!["01_valid_relative", "02_valid_abs_in_root"],
        "only strictly confined cases should be returned"
    );

    for entry in cases {
        assert_eq!(entry["pcc"], "campaign-mini/mini.pcc");
        assert_eq!(entry["pcg"], "campaign-mini/mini_character.pcg");
    }

    let repeatable = json["repeatable_abilities"]
        .as_array()
        .expect("repeatable_abilities array");
    assert!(
        repeatable
            .iter()
            .any(|v| v.as_str() == Some("in_root_repeatable")),
        "valid confined campaign should still populate repeatable_abilities via RuleStore: {body}"
    );
}

#[cfg(unix)]
#[tokio::test]
async fn curated_rejects_escaped_cohort_manifest_symlink() {
    use std::os::unix::fs::symlink;

    let sandbox = TempDirGuard::new("curated-manifest-symlink");
    let data_root = sandbox.path().join("data_root");
    let cohort_root = sandbox.path().join("cohort_root");
    let outside_root = sandbox.path().join("outside_root");
    let characters_root = sandbox.path().join("characters");
    std::fs::create_dir_all(&data_root).unwrap();
    std::fs::create_dir_all(&outside_root).unwrap();
    copy_mini_campaign(&data_root.join("campaign-mini"), None);

    let evil_manifest = outside_root.join("evil_cohort.json");
    std::fs::write(
        &evil_manifest,
        serde_json::json!({
            "cases": {
                "leaked_outside_cohort": {
                    "pcc": "campaign-mini/mini.pcc",
                    "pcg": "campaign-mini/mini_character.pcg"
                }
            }
        })
        .to_string(),
    )
    .unwrap();

    let manifest_dir = cohort_root.join("tests/fixtures/differential");
    std::fs::create_dir_all(&manifest_dir).unwrap();
    symlink(&evil_manifest, manifest_dir.join("broad_cohort.json")).unwrap();

    let router = app(WebConfig {
        data_root,
        cohort_root,
        characters_root,
        allowed_hosts: Vec::new(),
    });
    let response = router
        .oneshot(
            Request::builder()
                .uri("/api/curated")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let body = response_text(response).await;
    assert!(
        !body.contains("leaked_outside_cohort"),
        "escaped broad_cohort.json symlink must never be read: {body}"
    );
    let json: serde_json::Value = serde_json::from_str(&body).unwrap();
    let labels: Vec<&str> = json["cases"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| entry["label"].as_str().unwrap())
        .collect();
    assert_eq!(labels, vec!["35e Bard", "3e FigFae"]);
}

#[cfg(unix)]
#[tokio::test]
async fn curated_only_malicious_entries_never_compiles_or_leaks_outside_files() {
    use std::os::unix::fs::symlink;

    let sandbox = TempDirGuard::new("curated-only-malicious");
    let data_root = sandbox.path().join("data_root");
    let cohort_root = sandbox.path().join("cohort_root");
    let outside_root = sandbox.path().join("outside_root");
    let characters_root = sandbox.path().join("characters");
    std::fs::create_dir_all(&data_root).unwrap();
    std::fs::create_dir_all(&cohort_root).unwrap();
    std::fs::create_dir_all(&outside_root).unwrap();

    copy_mini_campaign(
        &outside_root.join("secret-campaign"),
        Some("Secret Outside Repeatable\tCATEGORY:Feat\tTYPE:General\tMULT:YES\tSTACK:YES"),
    );
    let outside_pcc = outside_root
        .join("secret-campaign/mini.pcc")
        .canonicalize()
        .unwrap();
    let outside_pcg = outside_root
        .join("secret-campaign/mini_character.pcg")
        .canonicalize()
        .unwrap();
    symlink(&outside_pcc, data_root.join("escape.pcc")).unwrap();
    symlink(&outside_pcg, data_root.join("escape.pcg")).unwrap();

    write_cohort_manifest(
        &cohort_root,
        &serde_json::json!({
            "cases": {
                "00_escaped_symlink": {
                    "pcc": "escape.pcc",
                    "pcg": "escape.pcg"
                },
                "01_abs_outside": {
                    "pcc": outside_pcc.to_string_lossy(),
                    "pcg": outside_pcg.to_string_lossy()
                }
            }
        }),
    );

    let router = app(WebConfig {
        data_root,
        cohort_root,
        characters_root,
        allowed_hosts: Vec::new(),
    });
    let response = router
        .oneshot(
            Request::builder()
                .uri("/api/curated")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let body = response_text(response).await;
    assert!(!body.contains("00_escaped_symlink"), "{body}");
    assert!(!body.contains("01_abs_outside"), "{body}");
    assert!(
        !body.contains(outside_root.to_string_lossy().as_ref()),
        "{body}"
    );
    assert!(!body.contains("secret_outside_repeatable"), "{body}");

    let json: serde_json::Value = serde_json::from_str(&body).unwrap();
    assert!(json["repeatable_abilities"].as_array().unwrap().is_empty());
    assert!(json["ability_candidates"].as_object().unwrap().is_empty());
}

#[tokio::test]
async fn curated_nested_roots_block_parent_dir_traversal() {
    let sandbox = TempDirGuard::new("curated-nested-dotdot");
    let cohort_root = sandbox.path().to_path_buf();
    let data_root = cohort_root.join("sub_data");
    let characters_root = sandbox.path().join("characters");
    std::fs::create_dir_all(&data_root).unwrap();

    // Place a valid campaign inside `cohort_root` (parent of `data_root`) and inside `data_root`.
    copy_mini_campaign(&cohort_root.join("parent_campaign"), None);
    copy_mini_campaign(&data_root.join("local_campaign"), None);

    write_cohort_manifest(
        &cohort_root,
        &serde_json::json!({
            "cases": {
                "01_traversal_into_parent_root": {
                    "pcc": "../parent_campaign/mini.pcc",
                    "pcg": "../parent_campaign/mini_character.pcg"
                },
                "02_clean_local": {
                    "pcc": "local_campaign/mini.pcc",
                    "pcg": "local_campaign/mini_character.pcg"
                }
            }
        }),
    );

    let router = app(WebConfig {
        data_root,
        cohort_root,
        characters_root,
        allowed_hosts: Vec::new(),
    });
    let response = router
        .oneshot(
            Request::builder()
                .uri("/api/curated")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let body = response_text(response).await;
    let json: serde_json::Value = serde_json::from_str(&body).unwrap();
    let labels: Vec<&str> = json["cases"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| entry["label"].as_str().unwrap())
        .collect();
    assert_eq!(
        labels,
        vec!["02_clean_local"],
        "parent-dir (`..`) traversal must be rejected even between nested roots: {body}"
    );
}

/// Exercise every HTML GET route (both empty and with a loaded character),
/// HTML POST workflows, `/api/curated`, and `/api/characters/{id}/magic` on a
/// single-threaded Tokio runtime (`current_thread`) alongside a concurrent
/// async heartbeat task to verify blocking compilation/I/O runs on `spawn_blocking`
/// without starving the async executor.
#[tokio::test(flavor = "current_thread")]
async fn async_html_get_and_post_routes_run_cleanly_on_current_thread_runtime() {
    let sandbox = TempDirGuard::new("async-html-routes");
    let characters_root = sandbox.path().join("characters");
    let router = app(WebConfig {
        data_root: fixtures_root(),
        cohort_root: workspace_root(),
        characters_root,
        allowed_hosts: Vec::new(),
    });

    // 1. Create a character via POST /build (exercises offloaded build_forms::save).
    let create_resp = router
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/build")
                .header("content-type", "application/x-www-form-urlencoded")
                .body(Body::from(
                    "op=create&level=1&revision=0&pcc=wotc_official&id=async-mage&name=Async+Mage&race_id=Human&alignment=NG&character_type=PC&class=Wizard&hp=4&STR=10&DEX=14&CON=12&INT=18&WIS=12&CHA=10",
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(create_resp.status(), StatusCode::SEE_OTHER);
    let create_location = create_resp
        .headers()
        .get("location")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    assert!(
        create_location.starts_with("/build?id=async-mage&level=1&flash="),
        "unexpected create redirect: {create_location}"
    );

    // 2. Also create a flat character via POST /editor (exercises offloaded editor::save).
    let editor_resp = router
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/editor")
                .header("content-type", "application/x-www-form-urlencoded")
                .body(Body::from(
                    "id=async-flat&name=Async+Flat&race_id=Human&alignment=NG&pcc=wotc_official&revision=0&STR=14&DEX=12&CON=12&INT=10&WIS=10&CHA=10&feat_count=0&new_feat=&skill_count=0&new_skill=&choice_count=0&new_choice_key=&spell_count=0&new_spell=&equipment_count=0&new_equipment=&condition_count=0&new_condition=&air_level=",
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(editor_resp.status(), StatusCode::SEE_OTHER);

    // 3. Spawn a heartbeat task on the single-threaded runtime while concurrently
    //    exercising EVERY HTML GET route, /api/curated, and /api/characters/{id}/magic.
    let ticks = Arc::new(AtomicUsize::new(0));
    let ticks_bg = ticks.clone();
    let heartbeat = tokio::spawn(async move {
        loop {
            ticks_bg.fetch_add(1, Ordering::Relaxed);
            tokio::task::yield_now().await;
            tokio::time::sleep(std::time::Duration::from_millis(1)).await;
        }
    });

    let html_routes = [
        "/",
        "/?id=async-mage",
        "/workbench",
        "/workbench?id=async-mage",
        "/editor",
        "/editor?id=async-flat",
        "/build",
        "/build?id=async-mage",
        "/spellcasting",
        "/spellcasting?id=async-mage",
        "/cases",
        "/cases?case=joker",
        "/classes",
        "/classes?id=async-mage",
        "/classes?class=Fighter",
        "/martial",
        "/incarnum",
        "/joker",
        "/class-play",
        "/class-play?id=async-mage",
    ];

    let mut handles = Vec::new();
    for uri in html_routes {
        let r = router.clone();
        handles.push(tokio::spawn(async move {
            let response = r
                .oneshot(Request::builder().uri(uri).body(Body::empty()).unwrap())
                .await
                .unwrap();
            let status = response.status();
            let body = response_text(response).await;
            (uri, status, body)
        }));
    }

    let curated_router = router.clone();
    let curated_handle = tokio::spawn(async move {
        let response = curated_router
            .oneshot(
                Request::builder()
                    .uri("/api/curated")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        (response.status(), response_text(response).await)
    });

    let magic_router = router.clone();
    let magic_handle = tokio::spawn(async move {
        let response = magic_router
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/characters/async-mage/magic")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        r#"{"cast":{"class_id":"Wizard","spell":"Magic Missile"}}"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        (response.status(), response_text(response).await)
    });

    for handle in handles {
        let (uri, status, body) = handle.await.unwrap();
        assert_eq!(
            status,
            StatusCode::OK,
            "route {uri} failed with body: {body}"
        );
        assert!(
            body.contains("<!doctype html>"),
            "route {uri} did not render full HTML document"
        );
        assert!(
            !body.contains("<script"),
            "route {uri} must remain zero-JS HTML"
        );
    }

    let (curated_status, curated_body) = curated_handle.await.unwrap();
    assert_eq!(curated_status, StatusCode::OK, "{curated_body}");
    let curated_json: serde_json::Value = serde_json::from_str(&curated_body).unwrap();
    assert!(curated_json["cases"].is_array());

    let (magic_status, magic_body) = magic_handle.await.unwrap();
    assert!(
        magic_status == StatusCode::OK || magic_status == StatusCode::UNPROCESSABLE_ENTITY,
        "unexpected magic_preview status {magic_status}: {magic_body}"
    );
    let magic_json: serde_json::Value = serde_json::from_str(&magic_body).unwrap();
    assert!(magic_json["available"].is_boolean());

    heartbeat.abort();
    assert!(
        ticks.load(Ordering::Relaxed) > 0,
        "async heartbeat must make progress while blocking routes run on spawn_blocking"
    );

    // 4. Exercise POST /spellcasting and POST /class-play offloaded paths cleanly.
    let spell_resp = router
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/spellcasting")
                .header("content-type", "application/x-www-form-urlencoded")
                .body(Body::from(
                    "id=async-mage&track=Wizard&spell=Magic+Missile&revision=1&op=preview",
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(spell_resp.status(), StatusCode::SEE_OTHER);

    let play_resp = router
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/class-play")
                .header("content-type", "application/x-www-form-urlencoded")
                .body(Body::from(
                    "id=async-mage&revision=1&op=scene_actor&actor_id=goblin-1&name=Goblin",
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(play_resp.status(), StatusCode::SEE_OTHER);
}
