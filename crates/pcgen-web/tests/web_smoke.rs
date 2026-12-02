//! Web API smoke tests that do not require external PCGen data.

use axum::body::Body;
use axum::http::{Request, StatusCode};
use pcgen_web::{app, WebConfig};
use tower::ServiceExt;

fn fixtures_root() -> std::path::PathBuf {
    std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join("tests/fixtures")
}

fn temp_characters_root(label: &str) -> std::path::PathBuf {
    let path = std::env::temp_dir().join(format!("pcgen-web-smoke-{label}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&path);
    path
}

fn mini_config() -> WebConfig {
    WebConfig {
        data_root: fixtures_root(),
        cohort_root: std::path::PathBuf::from("."),
        characters_root: temp_characters_root("mini"),
        allowed_hosts: Vec::new(),
    }
}

fn character_config(label: &str) -> WebConfig {
    WebConfig {
        data_root: fixtures_root(),
        cohort_root: std::path::PathBuf::from("."),
        characters_root: temp_characters_root(label),
        allowed_hosts: Vec::new(),
    }
}

#[tokio::test]
async fn health_endpoint_responds_ok() {
    let response = app(mini_config())
        .oneshot(
            Request::builder()
                .uri("/api/health")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
}

#[tokio::test]
async fn index_serves_html() {
    let response = app(mini_config())
        .oneshot(Request::builder().uri("/").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    let body = String::from_utf8(bytes.to_vec()).unwrap();
    assert!(body.contains("Rules workbench"));
    assert!(!body.contains("<script"));
}

#[tokio::test]
async fn recalculate_missing_campaign_is_bad_request() {
    let request = Request::builder()
        .method("POST")
        .uri("/api/recalculate")
        .header("content-type", "application/json")
        .body(Body::from(r#"{"pcc":"missing.pcc","pcg":"missing.pcg"}"#))
        .unwrap();
    let response = app(mini_config()).oneshot(request).await.unwrap();
    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn curated_endpoint_lists_cases() {
    let data_root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join("../../raw/pcgen-master");
    let response = app(WebConfig {
        data_root,
        cohort_root: std::path::PathBuf::from("."),
        characters_root: temp_characters_root("curated"),
        allowed_hosts: Vec::new(),
    })
    .oneshot(
        Request::builder()
            .uri("/api/curated")
            .body(Body::empty())
            .unwrap(),
    )
    .await
    .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    let value: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    assert!(value["cases"]
        .as_array()
        .is_some_and(|cases| !cases.is_empty()));
}

#[tokio::test]
async fn recalculate_applies_choice_overrides() {
    let request = Request::builder()
        .method("POST")
        .uri("/api/recalculate")
        .header("content-type", "application/json")
        .body(Body::from(
            r#"{
                "pcc":"campaign-mini/mini.pcc",
                "pcg":"campaign-mini/mini_character.pcg",
                "overrides":{"choices":{"Test Choice":"Climb"}}
            }"#,
        ))
        .unwrap();
    let response = app(mini_config()).oneshot(request).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    let value: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    assert!(value["snapshot"]["choices"].is_object());
}

#[tokio::test]
async fn recalculate_mini_campaign_returns_snapshot() {
    let request = Request::builder()
        .method("POST")
        .uri("/api/recalculate")
        .header("content-type", "application/json")
        .body(Body::from(
            r#"{"pcc":"campaign-mini/mini.pcc","pcg":"campaign-mini/mini_character.pcg"}"#,
        ))
        .unwrap();
    let response = app(mini_config()).oneshot(request).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    let value: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    assert!(value["snapshot"]["total_level"].is_number());
    assert!(value["html"].as_str().unwrap().contains("<!doctype html>"));
}

#[tokio::test]
async fn export_returns_lossless_pcg() {
    let request = Request::builder()
        .method("POST")
        .uri("/api/export")
        .header("content-type", "application/json")
        .body(Body::from(
            r#"{"pcc":"campaign-mini/mini.pcc","pcg":"campaign-mini/mini_character.pcg"}"#,
        ))
        .unwrap();
    let response = app(mini_config()).oneshot(request).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    let value: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    let pcg = value["pcg"].as_str().unwrap();
    assert!(pcg.contains("CHARACTERNAME:"));
    // Round-trip: the exported text parses again.
    let round = pcgen_import::parse_pcg_draft_str(pcg).unwrap();
    assert!(!round.name.is_empty());
}

#[tokio::test]
async fn curated_response_includes_ability_candidates() {
    let data_root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join("../../raw/pcgen-master");
    let response = app(WebConfig {
        data_root,
        cohort_root: std::path::PathBuf::from("."),
        characters_root: temp_characters_root("curated"),
        allowed_hosts: Vec::new(),
    })
    .oneshot(
        Request::builder()
            .uri("/api/curated")
            .body(Body::empty())
            .unwrap(),
    )
    .await
    .unwrap();
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    let value: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    assert!(value["ability_candidates"].is_object());
}

#[tokio::test]
async fn recalculate_reports_unresolved_hints() {
    let request = Request::builder()
        .method("POST")
        .uri("/api/recalculate")
        .header("content-type", "application/json")
        .body(Body::from(
            r#"{"pcc":"campaign-mini/mini.pcc","pcg":"campaign-mini/mini_character.pcg"}"#,
        ))
        .unwrap();
    let response = app(mini_config()).oneshot(request).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    let value: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    assert!(value["unresolved_hints"].is_array());
}

#[tokio::test]
async fn native_character_crud_round_trip() {
    let config = character_config("crud");
    let characters_root = config.characters_root.clone();
    let app = app(config);

    let response = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/characters")
                .header("content-type", "application/json")
                .body(Body::from(
                    r#"{"pcc":"campaign-mini/mini.pcc","pcg":"campaign-mini/mini_character.pcg","id":"mini-hero","name":"Mini Hero"}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::CREATED);

    let response = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/characters")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    let list: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(list.as_array().unwrap().len(), 1);
    assert_eq!(list[0]["id"], "mini-hero");

    let response = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/characters/mini-hero")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    let detail: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(detail["envelope"]["character"]["id"], "mini-hero");
    assert!(detail["snapshot"].is_object());

    let response = app
        .clone()
        .oneshot(
            Request::builder()
                .method("DELETE")
                .uri("/api/characters/mini-hero")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::NO_CONTENT);

    let response = app
        .oneshot(
            Request::builder()
                .uri("/api/characters")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    let list: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(list.as_array().unwrap().len(), 0);

    let _ = std::fs::remove_dir_all(characters_root);
}

#[tokio::test]
async fn pack_options_endpoint_lists_definitions() {
    let response = app(mini_config())
        .oneshot(
            Request::builder()
                .uri("/api/pack-options?pcc=campaign-mini/mini.pcc")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    let value: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    assert!(!value["races"].as_array().unwrap().is_empty());
    assert!(!value["classes"].as_array().unwrap().is_empty());
    assert!(value["variants"].as_array().is_some());
    assert_eq!(value["standard_point_buy_budget"], 25);
}

#[tokio::test]
async fn preview_returns_ability_pool_usage() {
    let body = serde_json::json!({
        "pcc": "campaign-mini/mini.pcc",
        "request": {
            "id": "",
            "name": "Preview Hero",
            "race": "Human",
            "class": "Fighter",
            "level": 1,
            "alignment": "NG",
            "campaign": "campaign-mini/mini.pcc",
            "stats": {},
            "point_buy_budget": null,
            "skills": {},
            "abilities": [],
            "spells": [],
            "equipment": [],
            "deity": null,
            "domains": []
        }
    });
    let response = app(mini_config())
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/preview")
                .header("content-type", "application/json")
                .body(Body::from(body.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    let value: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    assert!(value["ability_pool_usage"].is_object());
    // The preview also reports the derived skill-point budget for validation.
    assert!(value["preview"]["skill_points"].is_number());
}

#[tokio::test]
async fn structured_option_search_endpoints_respond() {
    let app = app(mini_config());
    for uri in [
        "/api/options/spells?pcc=campaign-mini/mini.pcc",
        "/api/options/equipment?pcc=campaign-mini/mini.pcc",
        "/api/options/abilities?pcc=campaign-mini/mini.pcc",
        "/api/options/races?pcc=campaign-mini/mini.pcc",
        "/api/options/templates?pcc=campaign-mini/mini.pcc",
    ] {
        let response = app
            .clone()
            .oneshot(Request::builder().uri(uri).body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK, "endpoint {uri}");
        let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let value: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert!(value["meta"].is_object(), "endpoint {uri} missing meta");
        assert!(value["items"].is_array(), "endpoint {uri} missing items");
        if uri.contains("/abilities?") {
            for item in value["items"].as_array().unwrap() {
                assert!(item["requires"].is_array(), "ability item missing requires");
            }
        }
    }
}

#[tokio::test]
async fn builder_create_accepts_class_and_race_uuids() {
    let config = character_config("uuid-class");
    let characters_root = config.characters_root.clone();
    let app = app(config);

    let options_response = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/pack-options?pcc=campaign-mini/mini.pcc")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let bytes = axum::body::to_bytes(options_response.into_body(), usize::MAX)
        .await
        .unwrap();
    let options: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    let class = options["classes"][0].clone();
    let class_uuid = class["uuid"].as_str().expect("class uuid").to_string();
    let class_name = class["name"].as_str().expect("class name").to_string();

    let race_uuid = options["races"]
        .as_array()
        .unwrap()
        .iter()
        .find(|race| race["name"] == "Human")
        .unwrap()["uuid"]
        .clone();

    let body = serde_json::json!({
        "pcc": "campaign-mini/mini.pcc",
        "request": {
            "id": "",
            "name": "UUID Hero",
            "race": race_uuid,
            "class": class_uuid,
            "level": 1,
            "alignment": "NG",
            "campaign": "campaign-mini/mini.pcc",
            "stats": {},
            "point_buy_budget": null,
            "skills": {},
            "abilities": [],
            "spells": [],
            "equipment": [],
            "deity": null,
            "domains": []
        }
    });
    let response = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/characters/create")
                .header("content-type", "application/json")
                .body(Body::from(body.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    if response.status() != StatusCode::CREATED {
        let status = response.status();
        let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        eprintln!("create response body: {}", String::from_utf8_lossy(&bytes));
        panic!("expected CREATED, got {:?}", status);
    }

    let response = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/characters/uuid-hero")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    let detail: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    let saved_class = project_classes(&detail["envelope"]["character"])[0]["class_id"]
        .as_str()
        .unwrap()
        .to_owned();
    assert!(
        saved_class.eq_ignore_ascii_case(&class_name)
            || class_name.eq_ignore_ascii_case(&saved_class)
    );

    let _ = std::fs::remove_dir_all(characters_root);
}

#[tokio::test]
async fn builder_create_endpoint_round_trip() {
    let config = character_config("builder");
    let characters_root = config.characters_root.clone();
    let app = app(config);
    let body = serde_json::json!({
        "pcc": "campaign-mini/mini.pcc",
        "request": {
            "id": "",
            "name": "Builder Hero",
            "race": "Human",
            "class": "Fighter",
            "level": 1,
            "alignment": "NG",
            "campaign": "campaign-mini/mini.pcc",
            "stats": {"STR": 12, "DEX": 12, "CON": 12, "INT": 10, "WIS": 10, "CHA": 8},
            "point_buy_budget": 25,
            "skills": {},
            "abilities": [],
            "spells": [],
            "equipment": [],
            "deity": null,
            "domains": []
        }
    });
    let response = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/characters/create")
                .header("content-type", "application/json")
                .body(Body::from(body.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::CREATED);

    let response = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/characters/builder-hero")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    let detail: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(detail["envelope"]["character"]["id"], "builder-hero");
    assert!(detail["html"].as_str().is_some());

    let _ = std::fs::remove_dir_all(characters_root);
}

#[tokio::test]
async fn builder_create_advancement_multiclass() {
    let config = character_config("multiclass");
    let characters_root = config.characters_root.clone();
    let app = app(config);
    let body = serde_json::json!({
        "pcc": "campaign-mini/mini.pcc",
        "request": {
            "id": "",
            "name": "Multi Hero",
            "race": "Human",
            "class": "Fighter",
            "level": 2,
            "advancement": [
                {"character_level": 1, "lanes": [{"class": "Fighter"}]},
                {"character_level": 2, "lanes": [{"class": "Wizard"}]}
            ],
            "alignment": "NG",
            "campaign": "campaign-mini/mini.pcc",
            "stats": {"STR": 12, "DEX": 12, "CON": 12, "INT": 10, "WIS": 10, "CHA": 8},
            "point_buy_budget": 25,
            "skills": {},
            "abilities": [],
            "spells": [],
            "equipment": [],
            "deity": null,
            "domains": []
        }
    });
    let response = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/characters/create")
                .header("content-type", "application/json")
                .body(Body::from(body.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::CREATED);

    let response = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/characters/multi-hero")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    let detail: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    assert!(detail["envelope"]["character"]
        .get("class_levels")
        .is_none());
    assert_eq!(
        detail["envelope"]["character"]["advancement"]
            .as_array()
            .map(|v| v.len()),
        Some(2)
    );
    assert_eq!(
        detail["envelope"]["character"]["advancement"][1]["lanes"][0]["class_id"],
        "Wizard"
    );
    assert!(detail["html"].as_str().is_some());

    let _ = std::fs::remove_dir_all(characters_root);
}

#[tokio::test]
async fn builder_create_gestalt_advancement() {
    let config = character_config("gestalt");
    let characters_root = config.characters_root.clone();
    let app = app(config);
    let body = serde_json::json!({
        "pcc": "campaign-mini/mini.pcc",
        "request": {
            "id": "",
            "name": "Gestalt Hero",
            "race": "Human",
            "class": "Fighter",
            "level": 2,
            "advancement": [
                {
                    "character_level": 1,
                    "lanes": [{"class": "Fighter"}, {"class": "Wizard"}]
                },
                {
                    "character_level": 2,
                    "lanes": [{"class": "Fighter"}, {"class": "Wizard"}]
                }
            ],
            "alignment": "NG",
            "campaign": "campaign-mini/mini.pcc",
            "stats": {"STR": 12, "DEX": 12, "CON": 12, "INT": 10, "WIS": 10, "CHA": 8},
            "point_buy_budget": 25,
            "skills": {},
            "abilities": [],
            "spells": [],
            "equipment": [],
            "deity": null,
            "domains": []
        }
    });
    let response = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/characters/create")
                .header("content-type", "application/json")
                .body(Body::from(body.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::CREATED);

    let response = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/characters/gestalt-hero")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    let detail: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(
        detail["envelope"]["character"]["advancement"]
            .as_array()
            .map(|v| v.len()),
        Some(2)
    );
    assert_eq!(
        detail["envelope"]["character"]["advancement"][0]["lanes"]
            .as_array()
            .map(|v| v.len()),
        Some(2)
    );

    let _ = std::fs::remove_dir_all(characters_root);
}

#[tokio::test]
async fn builder_create_wizard_with_spell() {
    let config = character_config("wizard");
    let characters_root = config.characters_root.clone();
    let app = app(config);
    let body = serde_json::json!({
        "pcc": "campaign-mini/mini.pcc",
        "request": {
            "id": "",
            "name": "Wizard Test",
            "race": "Human",
            "class": "Wizard",
            "level": 1,
            "alignment": "NG",
            "campaign": "campaign-mini/mini.pcc",
            "stats": {},
            "point_buy_budget": 25,
            "skills": {},
            "abilities": [],
            "spells": [{"name": "Magic Missile", "level": 0, "times_memorized": 1}],
            "equipment": [],
            "deity": null,
            "domains": []
        }
    });
    let response = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/characters/create")
                .header("content-type", "application/json")
                .body(Body::from(body.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::CREATED);

    let response = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/characters/wizard-test")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    let detail: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(
        detail["envelope"]["character"]["spells"][0]["name"],
        "Magic Missile"
    );
    assert_eq!(detail["envelope"]["character"]["spells"][0]["level"], 1);

    let _ = std::fs::remove_dir_all(characters_root);
}

#[tokio::test]
async fn level_up_character_applies_class_and_reports_errors() {
    let config = character_config("levelup");
    let characters_root = config.characters_root.clone();
    let app = app(config);

    let response = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/characters")
                .header("content-type", "application/json")
                .body(Body::from(
                    r#"{"pcc":"campaign-mini/mini.pcc","pcg":"campaign-mini/mini_character.pcg","id":"mini-hero"}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::CREATED);

    let response = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/characters/mini-hero/level-up")
                .header("content-type", "application/json")
                .body(Body::from(
                    r#"{"pcc":"campaign-mini/mini.pcc","request":{"class":"Fighter","hp_gained":7}}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    let detail: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(
        project_classes(&detail["envelope"]["character"])[0]["level"],
        3
    );
    assert!(detail["snapshot"].is_object());

    // Persisted: reopening the character keeps the new level.
    let response = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/characters/mini-hero")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    let detail: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(
        project_classes(&detail["envelope"]["character"])[0]["level"],
        3
    );

    // Unknown class is a bad request and must not mutate the save.
    let response = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/characters/mini-hero/level-up")
                .header("content-type", "application/json")
                .body(Body::from(
                    r#"{"pcc":"campaign-mini/mini.pcc","request":{"class":"NoSuchClass"}}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::BAD_REQUEST);

    // Missing character is a 404.
    let response = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/characters/ghost/level-up")
                .header("content-type", "application/json")
                .body(Body::from(
                    r#"{"pcc":"campaign-mini/mini.pcc","request":{"class":"Fighter"}}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::NOT_FOUND);

    let _ = std::fs::remove_dir_all(characters_root);
}

#[tokio::test]
async fn level_up_preview_does_not_persist_and_lanes_advance() {
    let config = character_config("levelup-preview");
    let characters_root = config.characters_root.clone();
    let app = app(config);

    let response = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/characters")
                .header("content-type", "application/json")
                .body(Body::from(
                    r#"{"pcc":"campaign-mini/mini.pcc","pcg":"campaign-mini/mini_character.pcg","id":"preview-hero"}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::CREATED);

    // preview:true computes a level-up but must not touch the saved character.
    let response = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/characters/preview-hero/level-up")
                .header("content-type", "application/json")
                .body(Body::from(
                    r#"{"pcc":"campaign-mini/mini.pcc","preview":true,"request":{"class":"Fighter","hp_gained":7}}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    let detail: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(detail["preview"], true);
    assert_eq!(project_classes(&detail["character"])[0]["level"], 3);

    let response = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/characters/preview-hero")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    let detail: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(
        project_classes(&detail["envelope"]["character"])[0]["level"],
        2
    );

    // Applying the same level with an extra lane advances both classes.
    let response = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/characters/preview-hero/level-up")
                .header("content-type", "application/json")
                .body(Body::from(
                    r#"{"pcc":"campaign-mini/mini.pcc","request":{"class":"Fighter","hp_gained":7,"lanes":[{"class":"Wizard","hp_gained":3}]}}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    let detail: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    let projected = project_classes(&detail["envelope"]["character"]);
    let classes = projected.as_array().unwrap();
    assert!(classes.iter().any(|entry| entry["class_id"] == "Wizard"));

    let _ = std::fs::remove_dir_all(characters_root);
}

#[tokio::test]
async fn undo_restores_previous_character_version() {
    let config = character_config("undo");
    let characters_root = config.characters_root.clone();
    let app = app(config);

    let response = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/characters")
                .header("content-type", "application/json")
                .body(Body::from(
                    r#"{"pcc":"campaign-mini/mini.pcc","pcg":"campaign-mini/mini_character.pcg","id":"undo-hero"}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::CREATED);

    // Level up once, then undo and check the level goes back.
    let response = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/characters/undo-hero/level-up")
                .header("content-type", "application/json")
                .body(Body::from(
                    r#"{"pcc":"campaign-mini/mini.pcc","request":{"class":"Fighter","hp_gained":7}}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);

    let response = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/characters/undo-hero/undo")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    let detail: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(
        project_classes(&detail["envelope"]["character"])[0]["level"],
        2
    );

    // Only one revision was saved, so the stack is empty now.
    let response = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/characters/undo-hero/undo")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::NOT_FOUND);

    let _ = std::fs::remove_dir_all(characters_root);
}

#[tokio::test]
async fn redo_reapplies_and_history_reports_depths() {
    let config = character_config("redo");
    let characters_root = config.characters_root.clone();
    let app = app(config);

    let response = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/characters")
                .header("content-type", "application/json")
                .body(Body::from(
                    r#"{"pcc":"campaign-mini/mini.pcc","pcg":"campaign-mini/mini_character.pcg","id":"redo-hero"}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::CREATED);

    let response = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/characters/redo-hero/level-up")
                .header("content-type", "application/json")
                .body(Body::from(
                    r#"{"pcc":"campaign-mini/mini.pcc","request":{"class":"Fighter","hp_gained":7}}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);

    // Undo, then check history reports a redo step.
    let response = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/characters/redo-hero/undo")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);

    let response = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/characters/redo-hero/history")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    let history: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(history["undo_depth"], 0);
    assert_eq!(history["redo_depth"], 1);

    // Redo brings the level back up.
    let response = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/characters/redo-hero/redo")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    let detail: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(
        project_classes(&detail["envelope"]["character"])[0]["level"],
        3
    );
    assert_eq!(detail["redo_depth"], 0);

    let _ = std::fs::remove_dir_all(characters_root);
}

#[tokio::test]
async fn history_lists_revisions_and_restore_jumps_to_one() {
    let config = character_config("history");
    let characters_root = config.characters_root.clone();
    let app = app(config);

    let response = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/characters")
                .header("content-type", "application/json")
                .body(Body::from(
                    r#"{"pcc":"campaign-mini/mini.pcc","pcg":"campaign-mini/mini_character.pcg","id":"hist-hero"}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::CREATED);

    for _ in 0..2 {
        let response = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/characters/hist-hero/level-up")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        r#"{"pcc":"campaign-mini/mini.pcc","request":{"class":"Fighter","hp_gained":7}}"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
    }

    let response = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/characters/hist-hero/history")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    let history: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    let versions = history["versions"].as_array().unwrap();
    assert_eq!(versions.len(), 2);
    assert_eq!(versions[0]["total_level"], 2);
    assert_eq!(versions[1]["total_level"], 3);

    // Jump to the oldest revision (level 2).
    let response = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/characters/hist-hero/history/1/restore")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    let detail: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(
        project_classes(&detail["envelope"]["character"])[0]["level"],
        2
    );

    let _ = std::fs::remove_dir_all(characters_root);
}

#[tokio::test]
async fn bundle_export_import_round_trip() {
    let config = character_config("bundle");
    let characters_root = config.characters_root.clone();
    let app = app(config);

    let response = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/characters")
                .header("content-type", "application/json")
                .body(Body::from(
                    r#"{"pcc":"campaign-mini/mini.pcc","pcg":"campaign-mini/mini_character.pcg","id":"bundled"}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::CREATED);

    let response = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/characters/bundle")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    let bundle: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(bundle["characters"].as_array().unwrap().len(), 1);

    // Re-importing the bundle is idempotent.
    let response = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/characters/bundle")
                .header("content-type", "application/json")
                .body(Body::from(
                    serde_json::json!({ "characters": bundle["characters"] }).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::CREATED);

    let response = app
        .oneshot(
            Request::builder()
                .uri("/api/characters")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    let list: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(list.as_array().unwrap().len(), 1);

    let _ = std::fs::remove_dir_all(characters_root);
}

#[tokio::test]
async fn bundle_import_rejects_newer_schema() {
    let config = character_config("bundle-schema");
    let characters_root = config.characters_root.clone();
    let app = app(config);

    // Create a real character, export it, then bump its schema.
    let response = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/characters")
                .header("content-type", "application/json")
                .body(Body::from(
                    r#"{"pcc":"campaign-mini/mini.pcc","pcg":"campaign-mini/mini_character.pcg","id":"future-hero"}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::CREATED);

    let response = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/characters/bundle")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    let mut bundle: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    bundle["characters"][0]["schema"] = serde_json::json!(999);

    let response = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/characters/bundle")
                .header("content-type", "application/json")
                .body(Body::from(bundle.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::BAD_REQUEST);

    let _ = std::fs::remove_dir_all(characters_root);
}

#[tokio::test]
async fn bundle_delete_removes_selected_ids() {
    let config = character_config("bundle-delete");
    let characters_root = config.characters_root.clone();
    let app = app(config);

    for id in ["keep-me", "drop-me"] {
        let body = serde_json::json!({
            "pcc": "campaign-mini/mini.pcc",
            "pcg": "campaign-mini/mini_character.pcg",
            "id": id,
        });
        let response = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/characters")
                    .header("content-type", "application/json")
                    .body(Body::from(body.to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::CREATED);
    }

    let response = app
        .clone()
        .oneshot(
            Request::builder()
                .method("DELETE")
                .uri("/api/characters/bundle")
                .header("content-type", "application/json")
                .body(Body::from(
                    serde_json::json!({ "ids": ["drop-me", "missing-id"] }).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    let result: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(result["deleted"], serde_json::json!(["drop-me"]));
    assert_eq!(result["missing"], serde_json::json!(["missing-id"]));

    let response = app
        .oneshot(
            Request::builder()
                .uri("/api/characters")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    let list: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(list.as_array().unwrap().len(), 1);
    assert_eq!(list[0]["id"], "keep-me");

    let _ = std::fs::remove_dir_all(characters_root);
}

#[tokio::test]
async fn characters_endpoint_filters_by_pcc_fingerprint() {
    let config = character_config("filter");
    let characters_root = config.characters_root.clone();
    let app = app(config);

    let response = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/characters")
                .header("content-type", "application/json")
                .body(Body::from(
                    r#"{"pcc":"campaign-mini/mini.pcc","pcg":"campaign-mini/mini_character.pcg","id":"match"}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::CREATED);

    // A character saved against a different campaign has a different fingerprint.
    let response = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/characters")
                .header("content-type", "application/json")
                .body(Body::from(
                    r#"{"pcc":"pcc/root.pcc","pcg":"campaign-mini/mini_character.pcg","id":"other"}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::CREATED);

    let response = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/characters?pcc=campaign-mini/mini.pcc")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    let list: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(list.as_array().unwrap().len(), 1);
    assert_eq!(list[0]["id"], "match");

    let response = app
        .oneshot(
            Request::builder()
                .uri("/api/characters")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    let list: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(list.as_array().unwrap().len(), 2);

    let _ = std::fs::remove_dir_all(characters_root);
}

#[tokio::test]
async fn characters_endpoint_supports_search_filters() {
    let config = character_config("search");
    let characters_root = config.characters_root.clone();
    let app = app(config);

    // Both import the same mini .pcg, so they share its level (2).
    for (id, name) in [("fighter-one", "Aria"), ("wizard-two", "Borin")] {
        let body = serde_json::json!({
            "pcc": "campaign-mini/mini.pcc",
            "pcg": "campaign-mini/mini_character.pcg",
            "id": id,
            "name": name,
        });
        let response = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/characters")
                    .header("content-type", "application/json")
                    .body(Body::from(body.to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::CREATED);
    }

    let cases = [
        ("/api/characters?q=aria", vec!["fighter-one"]),
        ("/api/characters?q=BORIN", vec!["wizard-two"]),
        (
            "/api/characters?class=Fighter",
            vec!["fighter-one", "wizard-two"],
        ),
        ("/api/characters?min_level=3", vec![]),
        (
            "/api/characters?max_level=3",
            vec!["fighter-one", "wizard-two"],
        ),
    ];
    for (uri, expected) in cases {
        let response = app
            .clone()
            .oneshot(Request::builder().uri(uri).body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK, "{uri}");
        let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let list: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        let mut ids: Vec<&str> = list
            .as_array()
            .unwrap()
            .iter()
            .map(|item| item["id"].as_str().unwrap())
            .collect();
        ids.sort();
        let mut expected = expected;
        expected.sort();
        assert_eq!(ids, expected, "{uri}");
    }

    let _ = std::fs::remove_dir_all(characters_root);
}

fn project_classes(character: &serde_json::Value) -> serde_json::Value {
    let draft: pcgen_core::CharacterDraft = serde_json::from_value(character.clone()).unwrap();
    serde_json::json!(draft
        .class_levels()
        .iter()
        .map(|entry| serde_json::json!({"class_id": entry.class_id, "level": entry.level}))
        .collect::<Vec<_>>())
}

#[tokio::test]
#[cfg_attr(
    not(pcgen_testdata),
    ignore = "requires ../raw/pcgen-master PCGen data"
)]
async fn html_workbench_routes_render_zero_js_and_support_gui_workflows() {
    let workspace_root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let config = WebConfig {
        data_root: workspace_root.clone(),
        cohort_root: workspace_root,
        characters_root: temp_characters_root("gui-workflows"),
        allowed_hosts: Vec::new(),
    };
    let characters_root = config.characters_root.clone();
    let app = app(config);

    // 1. Create a character directly from /build with initial BuildHistory (303 PRG).
    let create_form = "op=create&id=studio-hero&name=Studio+Hero&race_id=Human&alignment=NG&class=Warmage&hp=6&STR=14&DEX=12&CON=14&INT=14&WIS=10&CHA=10";
    let post_response = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/build")
                .header("content-type", "application/x-www-form-urlencoded")
                .body(Body::from(create_form))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(post_response.status(), StatusCode::SEE_OTHER);
    let location = post_response.headers()["location"]
        .to_str()
        .unwrap()
        .to_string();
    assert!(location.starts_with("/build?id=studio-hero&level=1&flash="));
    let response = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(location.split('#').next().unwrap())
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    let body = String::from_utf8(bytes.to_vec()).unwrap();
    assert!(body.contains("Created character with explicit acquisition history."));
    assert!(body.contains("Studio Hero"));
    assert!(body.contains("id=\"build-skills\""));
    assert!(!body.contains("<script"));

    // 2. Character Overview page renders 6-ability grid and combat strip.
    let response = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/?id=studio-hero")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    let body = String::from_utf8(bytes.to_vec()).unwrap();
    assert!(body.contains("Abilities &amp; combat statistics"));
    assert!(body.contains("Armor Class"));
    assert!(!body.contains("<script"));

    // 3. Encounter desk supports focused sub-view filtering.
    let response = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/class-play?id=studio-hero&view=scene")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    let body = String::from_utf8(bytes.to_vec()).unwrap();
    assert!(body.contains("id=\"scene\""));
    assert!(!body.contains("id=\"resources\""));
    assert!(!body.contains("id=\"air\""));
    assert!(!body.contains("<script"));

    // 4. Rules library supports class filtering and preserves character id.
    let response = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/classes?id=studio-hero&class=Warmage")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    let body = String::from_utf8(bytes.to_vec()).unwrap();
    assert!(body.contains("Warmage"));
    assert!(body.contains("id=studio-hero"));
    assert!(body.contains(r#"<form class="library-filter" method="get" action="/classes">"#));
    assert!(body.contains(r#"<input type="hidden" name="id" value="studio-hero">"#));
    assert!(body.contains(r#"<option value="Warmage" selected>Warmage</option>"#));
    assert!(body.contains(r#"<details class="library-more"><summary>"#));
    assert!(!body.contains(r#"<details class="library-more" open"#));
    // No second wall of class anchors above the compact filter.
    assert!(!body.contains(r#"aria-label="On this page""#));
    assert!(body.contains(r#"<section id="warmage">"#));
    assert!(!body.contains(r#"<section id="fighter">"#));
    let disclosure = body
        .split(r#"<details class="library-more">"#)
        .nth(1)
        .unwrap()
        .split("</details>")
        .next()
        .unwrap();
    assert!(disclosure.contains("Filter by class"));
    assert!(disclosure.contains("/martial?id=studio-hero"));
    assert!(disclosure.contains("/incarnum?id=studio-hero"));
    assert!(disclosure.contains("/joker?id=studio-hero"));
    assert!(!body.contains("<script"));

    // Unknown filters remain visible and cannot masquerade as "All classes".
    let response = app
        .oneshot(
            Request::builder()
                .uri("/classes?id=studio-hero&class=Unknown%3Cclass%3E")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    let body = String::from_utf8(bytes.to_vec()).unwrap();
    assert!(body.contains("No matching class"));
    assert!(body.contains(r#"<option value="Unknown&lt;class&gt;" selected>Unknown class: Unknown&lt;class&gt;</option>"#));
    assert!(body.contains(r#"name="id" value="studio-hero""#));

    let _ = std::fs::remove_dir_all(characters_root);
}

#[tokio::test]
#[cfg_attr(
    not(pcgen_testdata),
    ignore = "requires ../raw/pcgen-master PCGen data"
)]
async fn wave6_classes_and_case_reports_render_from_native_rules() {
    let workspace = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let router = app(WebConfig {
        data_root: workspace.clone(),
        cohort_root: workspace,
        characters_root: temp_characters_root("wave6"),
        allowed_hosts: Vec::new(),
    });
    for (id, feature) in [
        (
            "sublime-fochlucan-lyrist",
            "FochlucanLyristBardicMusicAdvance",
        ),
        ("dragonfire-snowflake-bard", "LyricThaumaturgeSpellSecrets"),
        ("noctumancer-shadow-lord", "ShadowcasterMysteryLevel"),
        ("spell-to-power-erudite", "EruditeUniquePowersPerDay"),
        ("hulking-bloodstorm-hurler", "BladeStormHitAll"),
        (
            "uncanny-legacy-hellfire",
            "20d6 only under the stated DM ruling",
        ),
    ] {
        let response = router
            .clone()
            .oneshot(
                Request::builder()
                    .uri(format!("/cases?case={id}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK, "{id}");
        let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let html = String::from_utf8(bytes.to_vec()).unwrap();
        assert!(
            html.contains("Original acquisition audit"),
            "{id} must produce a report"
        );
        assert!(html.contains(feature), "{id} feature claim");
        assert!(
            html.contains("Boundary:"),
            "{id} adjudication remains visible"
        );
        assert!(!html.contains("<script"));
    }
    for (class, maximum, feature) in [
        ("Shadowcaster", 20, "ShadowcasterMysteryLevel"),
        ("Erudite", 20, "EruditeUniquePowersPerDay"),
        ("Noctumancer", 10, "NoctumancerEldritchVortexActive"),
        ("Master%20of%20Masks", 10, "PersonaMasksKnown"),
        ("Geomancer", 10, "GeomancerDriftStage"),
        ("Lyric%20Thaumaturge", 10, "LyricThaumaturgeSpellSecrets"),
        ("Fochlucan%20Lyrist", 10, "FochlucanUnboundActive"),
        (
            "Legacy%20Champion",
            10,
            "LegacyChampionEffectiveClassAdvance",
        ),
        ("Uncanny%20Trickster", 3, "UncannyTricksterBonusTricks"),
        ("Hulking%20Hurler", 3, "OverburdenedHeaveActive"),
    ] {
        let response = router
            .clone()
            .oneshot(
                Request::builder()
                    .uri(format!("/classes?class={class}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK, "{class}");
        let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let html = String::from_utf8(bytes.to_vec()).unwrap();
        assert!(html.contains(&format!("Max L{maximum}")), "{class} maximum");
        assert!(
            html.contains(&format!("<tr><td>{maximum}</td>")),
            "{class} last row"
        );
        assert!(html.contains(feature), "{class} feature formulas");
        assert!(html.contains("Boundary:"), "{class} coverage limit");
    }
}

#[tokio::test]
#[cfg_attr(
    not(pcgen_testdata),
    ignore = "requires ../raw/pcgen-master PCGen data"
)]
async fn wave7_cases_classes_and_pending_rulings_render() {
    let workspace = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let router = app(WebConfig {
        data_root: workspace.clone(),
        cohort_root: workspace,
        characters_root: temp_characters_root("wave7"),
        allowed_hosts: Vec::new(),
    });
    for (id, feature) in [
        (
            "dweomerkeeper-supernatural-spell",
            "DweomerkeeperSupernaturalSpellUses",
        ),
        ("suel-arcanamach-virtuoso", "VirtuosoPerformanceUses"),
        ("shadow-pouncer-shadowlord", "Strict entry rejected"),
        (
            "supermount-halfling-outrider",
            "BeastmasterEffectiveDruidLevel",
        ),
        ("sand-shaper-dry-lich", "WalkerDryLichApotheosis"),
        ("thrallherd-mind-controller", "ThrallherdSuperiorDominate"),
    ] {
        let response = router
            .clone()
            .oneshot(
                Request::builder()
                    .uri(format!("/cases?case={id}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let html = String::from_utf8(bytes.to_vec()).unwrap();
        assert!(html.contains("Original acquisition audit"), "{id}");
        assert!(html.contains(feature), "{id}");
        assert!(html.contains("Boundary:"), "{id}");
        if id == "suel-arcanamach-virtuoso" {
            assert!(html.contains("Needs Ruling"));
            assert!(html.contains("cross-class cap is 9 ranks"));
            assert!(html.contains("has not been granted"));
        }
        if id == "shadow-pouncer-shadowlord" {
            assert!(html.contains("Needs Ruling"));
            assert!(html.contains("actual BAB 3"));
            assert!(html.contains("has not been granted"));
        }
        assert!(!html.contains("<script"));
    }
    for (class, max, feature) in [
        ("Dweomerkeeper", 10, "DweomerkeeperSupernaturalSpellUses"),
        (
            "Suel%20Arcanamach",
            10,
            "SuelArcanamachDispellingStrikeUses",
        ),
        ("Virtuoso", 10, "VirtuosoRevealSecrets"),
        ("Master%20Thrower", 5, "MasterThrowerWeakSpotTouchAttack"),
        ("Telflammar%20Shadowlord", 6, "ShadowlordDeathAttackDice"),
        ("Crinti%20Shadow%20Marauder", 5, "CrintiSuddenStrikeDice"),
        (
            "Halfling%20Outrider",
            10,
            "HalflingOutriderFullMountedAttack",
        ),
        ("Sand%20Shaper", 10, "SandShaperDesertSlumber"),
        ("Walker%20in%20the%20Waste", 10, "WalkerDryLichApotheosis"),
        ("Thrallherd", 10, "ThrallherdSuperiorDominate"),
        ("Beastmaster", 10, "BeastmasterEffectiveDruidLevel"),
        (
            "Wild%20Plains%20Outrider",
            3,
            "WildPlainsOutriderMountedFullAttack",
        ),
        ("Whisperknife", 10, "WhisperknifeRangedFlank"),
        ("Seeker%20of%20the%20Song", 10, "SeekerOfTheSongMusicUses"),
    ] {
        let response = router
            .clone()
            .oneshot(
                Request::builder()
                    .uri(format!("/classes?class={class}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let html = String::from_utf8(bytes.to_vec()).unwrap();
        assert!(html.contains(&format!("Max L{max}")), "{class}");
        assert!(html.contains(&format!("<tr><td>{max}</td>")), "{class}");
        assert!(html.contains(feature), "{class}");
    }
}

#[tokio::test]
#[cfg_attr(
    not(pcgen_testdata),
    ignore = "requires ../raw/pcgen-master PCGen data"
)]
async fn wave8_cases_and_full_class_tables_render() {
    let workspace = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let router = app(WebConfig {
        data_root: workspace.clone(),
        cohort_root: workspace,
        characters_root: temp_characters_root("wave8"),
        allowed_hosts: Vec::new(),
    });
    for (id, feature) in [
        (
            "arcane-hierophant-theurge",
            "ArcaneHierophantCompanionFamiliarLevel",
        ),
        ("frost-mage-cryomancer", "FrostMageNaturalArmorBonus"),
        ("wild-fatespinner-savant", "WildMageRandomDeflectorUses"),
        (
            "revenant-tempest-whirlwind",
            "ExoticWeaponMasterStuntsKnown",
        ),
        (
            "anarchic-constructor-savant",
            "AnarchicInitiateWildSurgeBonus",
        ),
        (
            "warmind-sweeping-slayer",
            "WarMindChainOfPersonalSuperiorityBonus",
        ),
    ] {
        let response = router
            .clone()
            .oneshot(
                Request::builder()
                    .uri(format!("/cases?case={id}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let html = String::from_utf8(bytes.to_vec()).unwrap();
        assert!(html.contains("Original acquisition audit"), "{id}");
        assert!(html.contains(feature) && html.contains("Boundary:"), "{id}");
        assert!(!html.contains("<script"));
    }
    for (class, max, feature) in [
        (
            "Arcane%20Hierophant",
            10,
            "ArcaneHierophantCompanionFamiliarLevel",
        ),
        ("Frost%20Mage", 10, "FrostMageNaturalArmorBonus"),
        ("Fatespinner", 5, "FatespinnerSpinPool"),
        ("Wild%20Mage", 10, "WildMageMagicPenalty"),
        ("Revenant%20Blade", 5, "RevenantBladeAncestralGuidanceFeats"),
        (
            "Exotic%20Weapon%20Master",
            3,
            "ExoticWeaponMasterStuntsKnown",
        ),
        ("Tempest", 5, "TempestDefenseACBonus"),
        ("Anarchic%20Initiate", 10, "AnarchicInitiateWildSurgeBonus"),
        (
            "Constructor",
            10,
            "ConstructorAdvancedConstructionMenuBChoices",
        ),
        ("War%20Mind", 10, "WarMindChainOfPersonalSuperiorityBonus"),
    ] {
        let response = router
            .clone()
            .oneshot(
                Request::builder()
                    .uri(format!("/classes?class={class}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let html = String::from_utf8(bytes.to_vec()).unwrap();
        assert!(
            html.contains(&format!("Max L{max}")) && html.contains(&format!("<tr><td>{max}</td>")),
            "{class}"
        );
        assert!(
            html.contains(feature) && html.contains("Boundary:"),
            "{class}"
        );
    }
}

#[tokio::test]
#[cfg_attr(
    not(pcgen_testdata),
    ignore = "requires ../raw/pcgen-master PCGen data"
)]
async fn wave9_cases_and_full_class_tables_render() {
    let workspace = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let router = app(WebConfig {
        data_root: workspace.clone(),
        cohort_root: workspace,
        characters_root: temp_characters_root("wave9"),
        allowed_hosts: Vec::new(),
    });
    for (id, feature) in [
        (
            "enlightened-fist-carmendine",
            "EnlightenedFistMonkProgressionLevel",
        ),
        (
            "tashalatora-zuoken-monk",
            "FistOfZuokenMonkProgressionLevel",
        ),
        (
            "runescarred-natures-warrior",
            "NaturesWarriorWildShapeAdvance",
        ),
        ("bone-knight-templar", "PiousTemplarMettleActive"),
        (
            "geometer-elemental-savant",
            "ElementalSavantResistanceAmount",
        ),
        (
            "invisible-scarlet-corsair",
            "InvisibleBladeDaggerSneakAttackDice",
        ),
    ] {
        let response = router
            .clone()
            .oneshot(
                Request::builder()
                    .uri(format!("/cases?case={id}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let html = String::from_utf8(bytes.to_vec()).unwrap();
        assert!(html.contains("Original acquisition audit"), "{id}");
        assert!(html.contains(feature) && html.contains("Boundary:"), "{id}");
        assert!(!html.contains("<script"));
    }
    for (class, max, feature) in [
        (
            "Enlightened%20Fist",
            10,
            "EnlightenedFistMonkProgressionLevel",
        ),
        ("Fist%20of%20Zuoken", 10, "FistOfZuokenMonkProgressionLevel"),
        (
            "Runescarred%20Berserker",
            10,
            "RunescarredBerserkerMaxRunescars",
        ),
        ("Nature%27s%20Warrior", 5, "NaturesWarriorWildShapeAdvance"),
        ("Bone%20Knight", 10, "BoneKnightBonecraftArmorReduction"),
        ("Pious%20Templar", 10, "PiousTemplarMettleActive"),
        ("Elemental%20Savant", 10, "ElementalSavantResistanceAmount"),
        ("Geometer", 5, "GeometerSpellglyphSinglePage"),
        (
            "Invisible%20Blade",
            5,
            "InvisibleBladeDaggerSneakAttackDice",
        ),
        ("Scarlet%20Corsair", 10, "ScarletCorsairSneakAttackDice"),
    ] {
        let response = router
            .clone()
            .oneshot(
                Request::builder()
                    .uri(format!("/classes?class={class}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let html = String::from_utf8(bytes.to_vec()).unwrap();
        assert!(
            html.contains(&format!("Max L{max}")) && html.contains(&format!("<tr><td>{max}</td>")),
            "{class}"
        );
        assert!(
            html.contains(feature) && html.contains("Boundary:"),
            "{class}"
        );
    }
}

#[tokio::test]
#[cfg_attr(
    not(pcgen_testdata),
    ignore = "requires ../raw/pcgen-master PCGen data"
)]
async fn wave10_cases_and_full_class_tables_render() {
    let workspace = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let router = app(WebConfig {
        data_root: workspace.clone(),
        cohort_root: workspace,
        characters_root: temp_characters_root("wave10"),
        allowed_hosts: Vec::new(),
    });
    for (id, feature) in [
        ("shadow-adept-wyrm-wizard", "ShadowAdeptDefenseFeatCount"),
        ("stormlord-hammer-moradin", "StormlordEnhancedJavelinsBonus"),
        ("frostrager-totem-rager", "FrostragerOneTwoPunchExtraAttack"),
        ("cragtop-bow-initiate", "OrderOfTheBowRangedPrecisionDice"),
        (
            "nightsong-exemplar-infiltrator",
            "NightsongEnforcerSneakAttackDice",
        ),
        ("midnight-wyrm-savant", "WyrmWizardSpellResearchCount"),
    ] {
        let response = router
            .clone()
            .oneshot(
                Request::builder()
                    .uri(format!("/cases?case={id}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let html = String::from_utf8(bytes.to_vec()).unwrap();
        assert!(html.contains("Original acquisition audit"), "{id}");
        assert!(html.contains(feature) && html.contains("Boundary:"), "{id}");
        assert!(!html.contains("<script"));
    }
    for (class, max, feature) in [
        ("Shadow%20Adept", 10, "ShadowAdeptDefenseFeatCount"),
        ("Wyrm%20Wizard", 10, "WyrmWizardSpellResearchCount"),
        ("Stormlord", 10, "StormlordEnhancedJavelinsBonus"),
        (
            "Hammer%20of%20Moradin",
            10,
            "HammerOfMoradinHammerReturnActive",
        ),
        ("Frostrager", 5, "FrostragerOneTwoPunchExtraAttack"),
        ("Totem%20Rager", 10, "TotemRagerCobaltRageBonusEssentia"),
        (
            "Order%20of%20the%20Bow%20Initiate",
            10,
            "OrderOfTheBowRangedPrecisionDice",
        ),
        (
            "Cragtop%20Archer",
            5,
            "CragtopArcherMountainSightPenaltyDivisor",
        ),
        (
            "Nightsong%20Enforcer",
            10,
            "NightsongEnforcerSneakAttackDice",
        ),
        ("Exemplar", 10, "ExemplarSkillArtistryCount"),
    ] {
        let response = router
            .clone()
            .oneshot(
                Request::builder()
                    .uri(format!("/classes?class={class}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let html = String::from_utf8(bytes.to_vec()).unwrap();
        assert!(
            html.contains(&format!("Max L{max}")) && html.contains(&format!("<tr><td>{max}</td>")),
            "{class}"
        );
        assert!(
            html.contains(feature) && html.contains("Boundary:"),
            "{class}"
        );
    }
}

#[tokio::test]
#[cfg_attr(
    not(pcgen_testdata),
    ignore = "requires ../raw/pcgen-master PCGen data"
)]
async fn wave11_cases_and_full_class_tables_render() {
    let workspace = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let router = app(WebConfig {
        data_root: workspace.clone(),
        cohort_root: workspace,
        characters_root: temp_characters_root("wave11"),
        allowed_hosts: Vec::new(),
    });
    for (id, feature) in [
        (
            "sapphire-forgemaster-hierarch",
            "SapphireHierarchSmiteChaosUses",
        ),
        (
            "soulcaster-blood-magus",
            "SoulcasterArcaneInvestmentBonusDC",
        ),
        (
            "sacred-fist-tattooed-monk",
            "SacredFistMonkProgressionLevel",
        ),
        (
            "knight-phantom-cavalier",
            "KnightPhantomPhantomSteedAspectTier",
        ),
        ("hospitaler-cavalier-champion", "HospitalerBonusFeats"),
        (
            "blood-magus-skin-acolyte",
            "BloodMagusBloodComponentCasterLevelBonus",
        ),
    ] {
        let response = router
            .clone()
            .oneshot(
                Request::builder()
                    .uri(format!("/cases?case={id}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let html = String::from_utf8(bytes.to_vec()).unwrap();
        assert!(html.contains("Original acquisition audit"), "{id}");
        assert!(html.contains(feature) && html.contains("Boundary:"), "{id}");
        assert!(!html.contains("<script"));
    }
    for (class, max, feature) in [
        (
            "Ironsoul%20Forgemaster",
            10,
            "IronsoulForgemasterSecretsOfTheForgeBonus",
        ),
        ("Sapphire%20Hierarch", 10, "SapphireHierarchSmiteChaosUses"),
        ("Soulcaster", 10, "SoulcasterArcaneInvestmentBonusDC"),
        ("Sacred%20Fist", 10, "SacredFistMonkProgressionLevel"),
        ("Tattooed%20Monk", 10, "TattooedMonkProgressionLevel"),
        (
            "Knight%20Phantom",
            10,
            "KnightPhantomPhantomSteedAspectTier",
        ),
        ("Hospitaler", 10, "HospitalerBonusFeats"),
        ("Cavalier", 10, "CavalierDeadlyChargeUses"),
        (
            "Blood%20Magus",
            10,
            "BloodMagusBloodComponentCasterLevelBonus",
        ),
        (
            "Acolyte%20of%20the%20Skin",
            10,
            "AcolyteOfTheSkinNaturalArmorBonus",
        ),
    ] {
        let response = router
            .clone()
            .oneshot(
                Request::builder()
                    .uri(format!("/classes?class={class}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let html = String::from_utf8(bytes.to_vec()).unwrap();
        assert!(
            html.contains(&format!("Max L{max}")) && html.contains(&format!("<tr><td>{max}</td>")),
            "{class}"
        );
        assert!(
            html.contains(feature) && html.contains("Boundary:"),
            "{class}"
        );
    }
}

#[tokio::test]
#[cfg_attr(
    not(pcgen_testdata),
    ignore = "requires ../raw/pcgen-master PCGen data"
)]
async fn wave12_cases_and_full_class_tables_render() {
    let workspace = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let router = app(WebConfig {
        data_root: workspace.clone(),
        cohort_root: workspace,
        characters_root: temp_characters_root("wave12"),
        allowed_hosts: Vec::new(),
    });
    for (id, feature) in [
        (
            "green-star-silver-pyromancer",
            "GreenStarAdeptSavvyCasterLevelBonus",
        ),
        (
            "stormcaster-wavekeeper-tempest",
            "StormcasterThunderclapStunActive",
        ),
        (
            "dread-pirate-legendary-captain",
            "DreadPirateSeamanshipBonus",
        ),
        ("bloodhound-dark-hunter", "BloodhoundMaxMarksCount"),
        (
            "brimstone-fiendbinder-truenamer",
            "TruenamerEvolvingMindKnown",
        ),
        (
            "fiendbinder-brimstone-overlord",
            "TruenamerEvolvingMindKnown",
        ),
    ] {
        let response = router
            .clone()
            .oneshot(
                Request::builder()
                    .uri(format!("/cases?case={id}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let html = String::from_utf8(bytes.to_vec()).unwrap();
        assert!(html.contains("Original acquisition audit"), "{id}");
        assert!(html.contains(feature) && html.contains("Boundary:"), "{id}");
        assert!(!html.contains("<script"));
    }
    for (class, max, feature) in [
        (
            "Green%20Star%20Adept",
            10,
            "GreenStarAdeptSavvyCasterLevelBonus",
        ),
        (
            "Silver%20Pyromancer",
            5,
            "SilverPyromancerSacredFlameCasterLevelBonus",
        ),
        ("Stormcaster", 10, "StormcasterThunderclapStunActive"),
        ("Wavekeeper", 10, "WavekeeperChosenWatersBonus"),
        ("Dread%20Pirate", 10, "DreadPirateSeamanshipBonus"),
        (
            "Legendary%20Captain",
            10,
            "LegendaryCaptainLeadershipScoreBonus",
        ),
        ("Bloodhound", 10, "BloodhoundMaxMarksCount"),
        ("Dark%20Hunter", 5, "DarkHunterStonecraftBonus"),
        (
            "Brimstone%20Speaker",
            10,
            "BrimstoneSpeakerDelightOfBrimstoneFireDice",
        ),
        ("Fiendbinder", 10, "FiendbinderBindFiendMaxCR"),
    ] {
        let response = router
            .clone()
            .oneshot(
                Request::builder()
                    .uri(format!("/classes?class={class}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let html = String::from_utf8(bytes.to_vec()).unwrap();
        assert!(
            html.contains(&format!("Max L{max}")) && html.contains(&format!("<tr><td>{max}</td>")),
            "{class}"
        );
        assert!(
            html.contains(feature) && html.contains("Boundary:"),
            "{class}"
        );
    }
}

#[tokio::test]
#[cfg_attr(
    not(pcgen_testdata),
    ignore = "requires ../raw/pcgen-master PCGen data"
)]
async fn wave13_cases_and_full_class_tables_render() {
    let workspace = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let router = app(WebConfig {
        data_root: workspace.clone(),
        cohort_root: workspace,
        characters_root: temp_characters_root("wave13"),
        allowed_hosts: Vec::new(),
    });
    for (id, feature) in [
        (
            "shining-blade-exorcist",
            "ExorcistSilverFlameWeaponOfGoodTier",
        ),
        (
            "windwalker-darkwood-stalker",
            "WindwalkerAirAndColdResistance",
        ),
        (
            "alchemist-savant-exorcist",
            "AlchemistSavantEfficientAlchemyFactor",
        ),
        (
            "flayerspawn-ectopic-adept",
            "FlayerspawnPsychicIllithidBonusFeats",
        ),
        ("quori-mindhunter-ectopic", "QuoriMindhunterQuoriDreadBonus"),
        ("mindspy-master-inquisitive", "MasterInquisitiveBonusFeats"),
    ] {
        let response = router
            .clone()
            .oneshot(
                Request::builder()
                    .uri(format!("/cases?case={id}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let html = String::from_utf8(bytes.to_vec()).unwrap();
        assert!(html.contains("Original acquisition audit"), "{id}");
        assert!(html.contains(feature) && html.contains("Boundary:"), "{id}");
        assert!(!html.contains("<script"));
    }
    for (class, max, feature) in [
        (
            "Shining%20Blade%20of%20Heironeous",
            10,
            "ShiningBladeShockBladeDailyUses",
        ),
        ("Windwalker", 10, "WindwalkerAirAndColdResistance"),
        (
            "Exorcist%20of%20the%20Silver%20Flame",
            10,
            "ExorcistSilverFlameWeaponOfGoodTier",
        ),
        (
            "Alchemist%20Savant",
            5,
            "AlchemistSavantEfficientAlchemyFactor",
        ),
        (
            "Flayerspawn%20Psychic",
            10,
            "FlayerspawnPsychicIllithidBonusFeats",
        ),
        ("Ectopic%20Adept", 5, "EctopicAdeptResilientCreationHPBonus"),
        ("Quori%20Mindhunter", 5, "QuoriMindhunterQuoriDreadBonus"),
        ("Darkwood%20Stalker", 10, "DarkwoodStalkerAncientFoeBonus"),
        ("Mindspy", 5, "MindspyCombatTelepathyBonus"),
        ("Master%20Inquisitive", 5, "MasterInquisitiveBonusFeats"),
    ] {
        let response = router
            .clone()
            .oneshot(
                Request::builder()
                    .uri(format!("/classes?class={class}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let html = String::from_utf8(bytes.to_vec()).unwrap();
        assert!(
            html.contains(&format!("Max L{max}")) && html.contains(&format!("<tr><td>{max}</td>")),
            "{class}"
        );
        assert!(
            html.contains(feature) && html.contains("Boundary:"),
            "{class}"
        );
    }
}

#[tokio::test]
#[cfg_attr(
    not(pcgen_testdata),
    ignore = "requires ../raw/pcgen-master PCGen data"
)]
async fn ui_scale_assets_and_layout_hygiene_contracts() {
    let workspace = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let characters_root = temp_characters_root("ui-hygiene");
    let router = app(WebConfig {
        data_root: workspace.clone(),
        cohort_root: workspace,
        characters_root: characters_root.clone(),
        allowed_hosts: Vec::new(),
    });

    // 1. Static CSS & favicon assets are served with caching headers; HTML links external stylesheet.
    for (uri, content_type) in [
        ("/assets/workbench.css", "text/css; charset=utf-8"),
        ("/favicon.svg", "image/svg+xml; charset=utf-8"),
        ("/favicon.ico", "image/svg+xml; charset=utf-8"),
    ] {
        let resp = router
            .clone()
            .oneshot(Request::builder().uri(uri).body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK, "{uri}");
        assert_eq!(resp.headers()["content-type"], content_type);
        assert_eq!(resp.headers()["cache-control"], "public, max-age=86400");
    }

    let home = router
        .clone()
        .oneshot(Request::builder().uri("/").body(Body::empty()).unwrap())
        .await
        .unwrap();
    let home_html = String::from_utf8(
        axum::body::to_bytes(home.into_body(), usize::MAX)
            .await
            .unwrap()
            .to_vec(),
    )
    .unwrap();
    assert!(home_html.contains(r#"<link rel="stylesheet" href="/assets/workbench.css">"#));
    assert!(!home_html.contains("<style>"));
    assert!(!home_html.contains("/classes?id=\""));

    // 2. /classes default renders lightweight directory (< 120 KB), while single class omits empty columns.
    let classes_dir = router
        .clone()
        .oneshot(
            Request::builder()
                .uri("/classes")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let classes_dir_bytes = axum::body::to_bytes(classes_dir.into_body(), usize::MAX)
        .await
        .unwrap();
    assert!(
        classes_dir_bytes.len() < 120_000,
        "default /classes directory should be lightweight, got {} bytes",
        classes_dir_bytes.len()
    );
    let classes_dir_html = String::from_utf8(classes_dir_bytes.to_vec()).unwrap();
    assert!(classes_dir_html.contains("Base classes (50)"));
    assert!(classes_dir_html.contains("Prestige classes (150)"));

    let wiz_resp = router
        .clone()
        .oneshot(
            Request::builder()
                .uri("/classes?class=Wizard")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let wiz_html = String::from_utf8(
        axum::body::to_bytes(wiz_resp.into_body(), usize::MAX)
            .await
            .unwrap()
            .to_vec(),
    )
    .unwrap();
    assert!(!wiz_html.contains("<th>Martial progression</th>"));
    assert!(!wiz_html.contains("<th>Incarnum progression</th>"));

    let warblade_resp = router
        .clone()
        .oneshot(
            Request::builder()
                .uri("/classes?class=Warblade")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let warblade_html = String::from_utf8(
        axum::body::to_bytes(warblade_resp.into_body(), usize::MAX)
            .await
            .unwrap()
            .to_vec(),
    )
    .unwrap();
    assert!(warblade_html.contains("<th>Martial progression</th>"));

    // 3. /cases puts selected case report above collapsed directory & formats maps cleanly.
    let case_resp = router
        .clone()
        .oneshot(
            Request::builder()
                .uri("/cases?case=mindspy-master-inquisitive")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let case_html = String::from_utf8(
        axum::body::to_bytes(case_resp.into_body(), usize::MAX)
            .await
            .unwrap()
            .to_vec(),
    )
    .unwrap();
    let report_pos = case_html.find("id=\"case-report\"").unwrap();
    let dir_pos = case_html.find("id=\"case-directory\"").unwrap();
    assert!(
        report_pos < dir_pos,
        "selected case report must precede directory"
    );
    assert!(!case_html.contains("effective casting {"));

    // 4. /build defaults to Fighter (Base Class) and badges clean build as Satisfied;
    //    /class-play has zero dead section-nav anchors.
    let build_empty = router
        .clone()
        .oneshot(
            Request::builder()
                .uri("/build")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let build_empty_html = String::from_utf8(
        axum::body::to_bytes(build_empty.into_body(), usize::MAX)
            .await
            .unwrap()
            .to_vec(),
    )
    .unwrap();
    assert!(build_empty_html.contains(r#"<option value="Fighter" selected>Fighter</option>"#));

    let create_form = "op=create&id=clean-fighter&name=Clean+Fighter&race_id=Human&alignment=NG&class=Fighter&hp=10&STR=16&DEX=14&CON=14&INT=12&WIS=10&CHA=10";
    let post_created = router
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/build")
                .header("content-type", "application/x-www-form-urlencoded")
                .body(Body::from(create_form))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(post_created.status(), StatusCode::SEE_OTHER);
    let created_loc = post_created.headers()["location"]
        .to_str()
        .unwrap()
        .to_string();
    let created = router
        .clone()
        .oneshot(
            Request::builder()
                .uri(created_loc.split('#').next().unwrap())
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(created.status(), StatusCode::OK);
    let created_html = String::from_utf8(
        axum::body::to_bytes(created.into_body(), usize::MAX)
            .await
            .unwrap()
            .to_vec(),
    )
    .unwrap();
    assert!(created_html.contains(r#"<span class="decision Satisfied">Satisfied</span>"#));

    let play_resp = router
        .clone()
        .oneshot(
            Request::builder()
                .uri("/class-play?id=clean-fighter")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let play_html = String::from_utf8(
        axum::body::to_bytes(play_resp.into_body(), usize::MAX)
            .await
            .unwrap()
            .to_vec(),
    )
    .unwrap();
    assert!(play_html.contains("id=\"skills-and-field\""));
    assert!(play_html.contains("id=\"tactical-actions\""));
    assert!(
        !play_html.contains("id=\"air\""),
        "Fighter should not render Air domain card in default view"
    );
    assert!(!play_html.contains("<script"));

    let _ = std::fs::remove_dir_all(characters_root);
}

#[tokio::test]
#[cfg_attr(
    not(pcgen_testdata),
    ignore = "requires ../raw/pcgen-master PCGen data"
)]
async fn prg_post_redirect_get_contracts_across_all_html_forms() {
    let workspace = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let characters_root = temp_characters_root("prg-contracts");
    let router = app(WebConfig {
        data_root: workspace.clone(),
        cohort_root: workspace.clone(),
        characters_root: characters_root.clone(),
        allowed_hosts: Vec::new(),
    });

    async fn post_and_follow(
        router: &axum::Router,
        uri: &str,
        form_body: &str,
    ) -> (String, String) {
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
            "POST {uri} must respond with 303 See Other"
        );
        let loc = resp.headers()["location"].to_str().unwrap().to_string();
        let get_uri = loc.split('#').next().unwrap();
        let get_resp = router
            .clone()
            .oneshot(Request::builder().uri(get_uri).body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(get_resp.status(), StatusCode::OK, "GET {get_uri}");
        let html = String::from_utf8(
            axum::body::to_bytes(get_resp.into_body(), usize::MAX)
                .await
                .unwrap()
                .to_vec(),
        )
        .unwrap();
        assert!(!html.contains("<script"), "{get_uri} must remain zero-JS");
        (loc, html)
    }

    // 1. /build validation error redirects to /build, preserves typed inputs once, and clears flash on reload.
    let (bad_loc, bad_html) = post_and_follow(
        &router,
        "/build",
        "op=create&id=bad-hp&name=Preserved+Name&race_id=Human&alignment=NG&class=Fighter&hp=99&STR=16&DEX=12&CON=14&INT=10&WIS=10&CHA=10",
    )
    .await;
    assert!(bad_loc.starts_with("/build?flash="));
    assert!(bad_html.contains("Not saved: HP roll is outside the hit die"));
    assert!(bad_html.contains("Preserved Name"));

    let reload_resp = router
        .clone()
        .oneshot(
            Request::builder()
                .uri(&bad_loc)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let reload_html = String::from_utf8(
        axum::body::to_bytes(reload_resp.into_body(), usize::MAX)
            .await
            .unwrap()
            .to_vec(),
    )
    .unwrap();
    assert!(
        !reload_html.contains("Not saved:"),
        "reloading a consumed flash URL must not replay stale error banners"
    );

    // 2. /build create + spell acquisition + /spellcasting preview PRG preserves CastPlan.
    let (_, _) = post_and_follow(
        &router,
        "/build",
        "op=create&id=prg-mage&name=PRG+Mage&race_id=Human&alignment=NG&class=Warmage&hp=6&STR=10&DEX=14&CON=14&INT=16&WIS=10&CHA=16",
    )
    .await;
    let (acq_loc, acq_html) = post_and_follow(
        &router,
        "/build",
        "id=prg-mage&revision=1&level=1&op=feat&name=Power+Attack",
    )
    .await;
    assert!(acq_loc.starts_with("/build?id=prg-mage&level=1&flash="));
    assert!(acq_html.contains("Saved acquisition inputs."));

    let (sc_loc, sc_html) = post_and_follow(
        &router,
        "/spellcasting",
        "id=prg-mage&track=Warmage&spell=Magic+Missile&revision=2&op=preview",
    )
    .await;
    assert!(
        sc_loc.starts_with("/spellcasting?id=prg-mage&track=Warmage&spell=Magic%20Missile&flash=")
    );
    assert!(sc_html.contains("Preview only. No resources spent."));
    assert!(sc_html.contains("id=\"result\""));

    // 3. /class-play commit PRG preserves view parameter and records transition once.
    let (play_loc, play_html) = post_and_follow(
        &router,
        "/class-play",
        "id=prg-mage&view=scene&revision=999&op=air_manage&operation=new_day&rounds=1",
    )
    .await;
    assert!(play_loc.starts_with("/class-play?id=prg-mage&view=scene&flash="));
    assert!(play_html.contains("Not recorded: Stale or already submitted form."));

    // 4. /editor save + validation error PRG restores submitted fields, and valid submission saves.
    let pcc = std::path::absolute(workspace.join("data/rules/rainbow-warweaver.rules.json"))
        .unwrap()
        .to_string_lossy()
        .into_owned();
    let encoded_pcc = pcc.replace('/', "%2F");
    let (ed_err_loc, ed_err_html) = post_and_follow(
        &router,
        "/editor",
        &format!("id=flat-mage&name=Flat+Mage&race_id=Human&alignment=NG&pcc={encoded_pcc}&revision=0&STR=0&DEX=12&CON=12&INT=16&WIS=10&CHA=10"),
    )
    .await;
    assert!(ed_err_loc.starts_with("/editor?id=flat-mage&flash="));
    assert!(ed_err_html.contains("Not saved: STR must be positive"));
    assert!(ed_err_html.contains("Flat Mage"));

    let (ed_loc, ed_html) = post_and_follow(
        &router,
        "/editor",
        &format!("id=flat-mage&name=Flat+Mage&race_id=Human&alignment=NG&pcc={encoded_pcc}&revision=0&STR=10&DEX=12&CON=12&INT=16&WIS=10&CHA=10&feat_count=0&new_feat=&skill_count=0&new_skill=&choice_count=0&new_choice_key=&spell_count=0&new_spell=&equipment_count=0&new_equipment=&condition_count=0&new_condition=&air_level="),
    )
    .await;
    assert!(ed_loc.starts_with("/editor?id=flat-mage&flash="));
    assert!(ed_html.contains("Saved"));

    // 5. /workbench/cast PRG lands back on canonical GET /workbench instead of POST-only /workbench/cast.
    let (wb_loc, wb_html) = post_and_follow(
        &router,
        "/workbench/cast",
        "id=prg-mage&class_id=Warmage&spell=Magic+Missile&turning_spent=0&stored=0&spent_level=1&slots_spent=0&heighten_to=&entry_class=",
    )
    .await;
    assert!(wb_loc.starts_with("/workbench?id=prg-mage&flash="));
    assert!(wb_html.contains("id=\"result\""));

    // 6. Read-only stress replays (/martial, /incarnum, /joker) redirect 303 to bookmarkable GET URLs.
    for (uri, form, expected) in [
        (
            "/martial",
            "id=prg-mage&resistance=5&distance=40",
            "Shadow pounce",
        ),
        (
            "/incarnum",
            "id=prg-mage&bind=Blink+Shirt&action=full&distance=20&spent=0",
            "Incarnum stress replay",
        ),
        (
            "/joker",
            "id=prg-mage&class_level=4&spell_level=6&allies=4&chosen=1&spell_hp=0&spell_duration=0",
            "temporary HP",
        ),
    ] {
        let (loc, html) = post_and_follow(&router, uri, form).await;
        assert!(
            loc.starts_with(&format!("{uri}?")),
            "{uri} redirect location `{loc}`"
        );
        assert!(
            loc.contains("submitted=1"),
            "{uri} redirect must carry submitted=1"
        );
        assert!(
            html.contains(expected),
            "{uri} redirected page missing `{expected}`"
        );
    }

    let _ = std::fs::remove_dir_all(characters_root);
}

#[tokio::test]
async fn toml_raw_profiles_governance_variants_and_character_build_work() {
    let workspace = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let characters_root = temp_characters_root("toml-raw");
    let router = app(WebConfig {
        data_root: workspace.clone(),
        cohort_root: workspace,
        characters_root: characters_root.clone(),
        allowed_hosts: Vec::new(),
    });

    // 1. WotC Official TOML profile renders source governance, RAW classes, 3.0e variants, and isolates 3rd-party.
    let resp = router
        .clone()
        .oneshot(
            Request::builder()
                .uri("/classes?profile=wotc_official")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let html = String::from_utf8(
        axum::body::to_bytes(resp.into_body(), usize::MAX)
            .await
            .unwrap()
            .to_vec(),
    )
    .unwrap();
    assert!(html.contains("WotC Official 3.5e/3.0e + Dragon Magazine (RAW)"));
    assert!(html.contains("Ruby Knight Vindicator"));
    assert!(html.contains("Ranger (3.0e)"));
    assert!(
        !html.contains(">Psychic<"),
        "3rd-party Psychic must be isolated out of wotc_official"
    );
    assert!(!html.contains("<script"));

    // 2. Cleric class detail in wotc_official displays anchor-based Cloistered Cleric ACF; Ranger shows 3.0e printing.
    let cleric_resp = router
        .clone()
        .oneshot(
            Request::builder()
                .uri("/classes?profile=wotc_official&class=Cleric")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let cleric_html = String::from_utf8(
        axum::body::to_bytes(cleric_resp.into_body(), usize::MAX)
            .await
            .unwrap()
            .to_vec(),
    )
    .unwrap();
    assert!(cleric_html.contains("Cloistered Cleric"));
    assert!(cleric_html.contains("Errata 2006-02"));

    // 3. Bahamut Inclusive TOML profile opts in Licensed, 3rd-Party OGL, and Homebrew classes with tier badges.
    let inc_resp = router
        .clone()
        .oneshot(
            Request::builder()
                .uri("/classes?profile=bahamut_inclusive")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let inc_html = String::from_utf8(
        axum::body::to_bytes(inc_resp.into_body(), usize::MAX)
            .await
            .unwrap()
            .to_vec(),
    )
    .unwrap();
    assert!(inc_html.contains("Psychic"));
    assert!(inc_html.contains("Monster Hunter"));
    assert!(inc_html.contains("Champion (Rich Burlew)"));
    assert!(inc_html.contains("[3rd-Party]"));
    assert!(!inc_html.contains("<script"));

    // 4. Creating and advancing a character directly on the TOML RAW profile via /build works end-to-end.
    let post_resp = router
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/build")
                .header("content-type", "application/x-www-form-urlencoded")
                .body(Body::from(
                    "op=create&pcc=data%2Fprofiles%2Fwotc_official.toml&id=raw-vindicator&name=Raw+Vindicator&race_id=Human&alignment=LN&class=Cleric&hp=8&STR=14&DEX=10&CON=14&INT=12&WIS=16&CHA=14",
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(post_resp.status(), StatusCode::SEE_OTHER);
    let loc = post_resp.headers()["location"]
        .to_str()
        .unwrap()
        .to_string();
    let follow_resp = router
        .clone()
        .oneshot(
            Request::builder()
                .uri(loc.split('#').next().unwrap())
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(follow_resp.status(), StatusCode::OK);
    let built_html = String::from_utf8(
        axum::body::to_bytes(follow_resp.into_body(), usize::MAX)
            .await
            .unwrap()
            .to_vec(),
    )
    .unwrap();
    assert!(built_html.contains("Raw Vindicator"));
    assert!(built_html.contains("Cleric"));
    assert!(built_html.contains("Satisfied"));

    let _ = std::fs::remove_dir_all(characters_root);
}

#[tokio::test]
async fn build_create_rejects_non_playable_pc_and_surfaces_validation_diagnostics() {
    let data_root = temp_characters_root("non-playable-data");
    let books_dir = data_root.join("books");
    std::fs::create_dir_all(books_dir.join("test_core")).unwrap();
    std::fs::write(
        data_root.join("profile.toml"),
        r#"
format = "gladius.profile"
id = "test_non_playable"
title = "Test NonPlayable"
include_tiers = ["wotc_core"]
books_dir = "books"
"#,
    )
    .unwrap();
    std::fs::write(
        books_dir.join("test_core/book.toml"),
        r#"
format = "gladius.book"
id = "test_core"
title = "Test Core"
publisher = "Wizards of the Coast"
edition = "3.5e"
tier = "wotc_core"

[[races]]
id = "Human"
name = "Human"
size = "M"
speed_feet = 30
creature_type = "Humanoid"
playable = true
level_adjustment = 0

[[races]]
id = "Ogre"
name = "Ogre"
size = "L"
speed_feet = 40
creature_type = "Giant"
playability = "non_playable"
racial_hd = 4
racial_hit_die = 8

[[races]]
id = "Lizardfolk"
name = "Lizardfolk"
size = "M"
speed_feet = 30
creature_type = "Humanoid"
playability = "cohort_only"
level_adjustment = 1
racial_hd = 2
racial_hit_die = 8

[[classes]]
id = "Fighter"
name = "Fighter"
hit_die = 10
max_level = 20
attack = "full"
fortitude = "good"
reflex = "poor"
will = "poor"
skill_points = 2
"#,
    )
    .unwrap();

    let characters_root = temp_characters_root("non-playable-chars");
    let router = app(WebConfig {
        data_root: data_root.clone(),
        cohort_root: data_root.clone(),
        characters_root: characters_root.clone(),
        allowed_hosts: Vec::new(),
    });

    // 1. POST /build (op=create) rejects NonPlayable race for PC without saving.
    let resp = router
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/build")
                .header("content-type", "application/x-www-form-urlencoded")
                .body(Body::from(
                    "op=create&pcc=profile.toml&id=ogre-pc&name=Ogre+PC&race_id=Ogre&alignment=CN&character_type=PC&class=Fighter&hp=10&STR=16&DEX=10&CON=14&INT=8&WIS=10&CHA=8",
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::SEE_OTHER);
    let loc = resp.headers()["location"].to_str().unwrap().to_string();
    assert!(
        loc.starts_with("/build?flash="),
        "unexpected redirect: {loc}"
    );
    let follow = router
        .clone()
        .oneshot(Request::builder().uri(&loc).body(Body::empty()).unwrap())
        .await
        .unwrap();
    let html = String::from_utf8(
        axum::body::to_bytes(follow.into_body(), usize::MAX)
            .await
            .unwrap()
            .to_vec(),
    )
    .unwrap();
    assert!(html.contains("Not saved:"), "{html}");
    assert!(html.contains("non-playable"), "{html}");
    assert!(!html.contains("<script"));

    let check_missing = router
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/characters/ogre-pc")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(check_missing.status(), StatusCode::NOT_FOUND);

    // 2. POST /build (op=create) also rejects CohortOnly race for PC.
    let cohort_resp = router
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/build")
                .header("content-type", "application/x-www-form-urlencoded")
                .body(Body::from(
                    "op=create&pcc=profile.toml&id=liz-pc&name=Liz+PC&race_id=Lizardfolk&alignment=TN&character_type=PC&class=Fighter&hp=10&STR=14&DEX=12&CON=14&INT=10&WIS=10&CHA=10",
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(cohort_resp.status(), StatusCode::SEE_OTHER);
    let cohort_loc = cohort_resp.headers()["location"]
        .to_str()
        .unwrap()
        .to_string();
    let cohort_follow = router
        .clone()
        .oneshot(
            Request::builder()
                .uri(&cohort_loc)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let cohort_html = String::from_utf8(
        axum::body::to_bytes(cohort_follow.into_body(), usize::MAX)
            .await
            .unwrap()
            .to_vec(),
    )
    .unwrap();
    assert!(cohort_html.contains("Not saved:") && cohort_html.contains("cohort-only"));

    // 3. POST /build (op=create) allows NonPlayable race for NPC.
    let npc_resp = router
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/build")
                .header("content-type", "application/x-www-form-urlencoded")
                .body(Body::from(
                    "op=create&pcc=profile.toml&id=ogre-npc&name=Ogre+NPC&race_id=Ogre&alignment=CE&character_type=NPC&class=Fighter&hp=10&STR=18&DEX=10&CON=14&INT=8&WIS=10&CHA=8",
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(npc_resp.status(), StatusCode::SEE_OTHER);
    assert!(npc_resp.headers()["location"]
        .to_str()
        .unwrap()
        .starts_with("/build?id=ogre-npc&level=1&flash="));

    // 4. If a saved PC has a NonPlayable race, GET /build?id=... surfaces engine.validate() diagnostics.
    let ed_resp = router
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/editor")
                .header("content-type", "application/x-www-form-urlencoded")
                .body(Body::from(
                    "id=saved-ogre-pc&name=Saved+Ogre+PC&race_id=Ogre&alignment=CN&pcc=profile.toml&revision=0&STR=16&DEX=10&CON=14&INT=8&WIS=10&CHA=8&feat_count=0&new_feat=&skill_count=0&new_skill=&choice_count=0&new_choice_key=&spell_count=0&new_spell=&equipment_count=0&new_equipment=&condition_count=0&new_condition=&air_level=",
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(ed_resp.status(), StatusCode::SEE_OTHER);

    let build_get = router
        .oneshot(
            Request::builder()
                .uri("/build?id=saved-ogre-pc")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(build_get.status(), StatusCode::OK);
    let build_html = String::from_utf8(
        axum::body::to_bytes(build_get.into_body(), usize::MAX)
            .await
            .unwrap()
            .to_vec(),
    )
    .unwrap();
    assert!(
        build_html.contains("Validation diagnostics"),
        "{build_html}"
    );
    assert!(build_html.contains("non-playable"), "{build_html}");
    assert!(!build_html.contains("<script"));

    let _ = std::fs::remove_dir_all(data_root);
    let _ = std::fs::remove_dir_all(characters_root);
}

#[tokio::test]
async fn web_security_blocks_path_traversal_and_cross_origin_requests() {
    let config = character_config("security-guards");
    let characters_root = config.characters_root.clone();
    let router = app(config);

    // 1. Absolute path / traversal outside data_root and cohort_root is rejected.
    let traversal = router
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/recalculate")
                .header("content-type", "application/json")
                .body(Body::from(
                    r#"{"pcc":"/etc/passwd","pcg":"campaign-mini/mini_character.pcg"}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(traversal.status(), StatusCode::BAD_REQUEST);
    let body = String::from_utf8(
        axum::body::to_bytes(traversal.into_body(), usize::MAX)
            .await
            .unwrap()
            .to_vec(),
    )
    .unwrap();
    assert!(
        !body.contains("/etc/passwd"),
        "must not echo host path: {body}"
    );

    // 2. Non-loopback Host header (DNS rebinding) is rejected with 403.
    let dns_rebind = router
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/health")
                .header("host", "evil.example:8787")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(dns_rebind.status(), StatusCode::FORBIDDEN);

    // 3. Cross-origin POST form submission is rejected with 403.
    let cross_origin = router
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/build")
                .header("host", "127.0.0.1:8787")
                .header("origin", "https://evil.example")
                .header("content-type", "application/x-www-form-urlencoded")
                .body(Body::from("op=create&id=evil"))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(cross_origin.status(), StatusCode::FORBIDDEN);

    // 4. Cross-site Sec-Fetch-Site is rejected with 403.
    let cross_site = router
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/build")
                .header("host", "127.0.0.1:8787")
                .header("sec-fetch-site", "cross-site")
                .header("content-type", "application/x-www-form-urlencoded")
                .body(Body::from("op=create&id=evil"))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(cross_site.status(), StatusCode::FORBIDDEN);

    // 5. Same-origin loopback POST is allowed.
    let same_origin = router
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/recalculate")
                .header("host", "127.0.0.1:8787")
                .header("origin", "http://127.0.0.1:8787")
                .header("sec-fetch-site", "same-origin")
                .header("content-type", "application/json")
                .body(Body::from(
                    r#"{"pcc":"campaign-mini/mini.pcc","pcg":"campaign-mini/mini_character.pcg"}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(same_origin.status(), StatusCode::OK);

    let _ = std::fs::remove_dir_all(characters_root);
}

#[tokio::test]
async fn allowed_hosts_open_non_loopback_access_without_disabling_csrf() {
    let mut config = character_config("allowed-hosts");
    config.allowed_hosts = vec!["172.20.10.5".to_string()];
    let characters_root = config.characters_root.clone();
    let router = app(config);

    // An allowed WSL/LAN address can load pages.
    let page = router
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/health")
                .header("host", "172.20.10.5:8787")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(page.status(), StatusCode::OK);

    // A same-origin POST from that address is accepted.
    let post = router
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/recalculate")
                .header("host", "172.20.10.5:8787")
                .header("origin", "http://172.20.10.5:8787")
                .header("content-type", "application/json")
                .body(Body::from(
                    r#"{"pcc":"campaign-mini/mini.pcc","pcg":"campaign-mini/mini_character.pcg"}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(post.status(), StatusCode::OK);

    // Other hosts and cross-origin posts are still rejected.
    let other = router
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/health")
                .header("host", "evil.example")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(other.status(), StatusCode::FORBIDDEN);
    let cross = router
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/recalculate")
                .header("host", "172.20.10.5:8787")
                .header("origin", "http://evil.example")
                .header("content-type", "application/json")
                .body(Body::from("{}"))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(cross.status(), StatusCode::FORBIDDEN);

    let _ = std::fs::remove_dir_all(characters_root);
}
