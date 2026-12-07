//! Native character CRUD, bundle, level-up, history, preview, and magic-preview API handlers.

use super::dto::{
    BundleDeletePayload, CharacterDetail, CharactersQuery, CreateCharacterRequest,
    CreateFromRequest, LevelUpFromRequest, PreviewRequest,
};
use super::options::{map_create_request_classes, resolve_class_id};
use super::{api_error, blocking_api_response, classify_engine_error};
use crate::security::{
    ensure_confined_path, relativize_rule_path, resolve_path, resolve_rule_path,
};
use crate::{cached_engine, draft_from_pcg, load_rule_engine, AppState};
use axum::{
    extract::{Path as AxumPath, Query, State},
    http::StatusCode,
    response::IntoResponse,
    Json,
};
use pcgen_builder::{
    create_draft_with_engine, level_up_draft, preview_level_up, BuilderError, CharacterSummary,
    LevelUpRequest, NativeSaveEnvelope,
};
use pcgen_core::CompiledRulePack;
use pcgen_import::{import_foundry_actor_json, parse_pcg_draft_file, FoundrySystemKind};
use pcgen_output::{render_html, render_json};
use serde::Deserialize;

fn summary_for(envelope: &NativeSaveEnvelope) -> CharacterSummary {
    pcgen_builder::summary(envelope)
}

/// Report how the saved characters group by rules fingerprint.
pub(crate) async fn bundle_groups(State(state): State<AppState>) -> impl IntoResponse {
    let result = tokio::task::spawn_blocking(move || {
        let summaries = pcgen_save_migrate::list_migrating(&state.repository)
            .map_err(|error| (StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))?;
        let mut envelopes = Vec::new();
        for summary in &summaries {
            let envelope = pcgen_save_migrate::load_migrating(&state.repository, &summary.id)
                .map_err(|error| (StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))?;
            envelopes.push(envelope);
        }
        Ok(Json(pcgen_builder::group_by_fingerprint(&envelopes)).into_response())
    })
    .await;
    blocking_api_response(result)
}

/// Download every saved character as a single JSON bundle.
pub(crate) async fn export_bundle(State(state): State<AppState>) -> impl IntoResponse {
    let result = tokio::task::spawn_blocking(move || {
        let summaries = pcgen_save_migrate::list_migrating(&state.repository)
            .map_err(|error| (StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))?;
        let mut characters = Vec::new();
        for summary in &summaries {
            let envelope = pcgen_save_migrate::load_migrating(&state.repository, &summary.id)
                .map_err(|error| (StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))?;
            characters.push(envelope);
        }
        Ok(Json(serde_json::json!({
            "schema": pcgen_builder::SAVE_SCHEMA,
            "application_version": pcgen_builder::APPLICATION_VERSION,
            "characters": characters,
        }))
        .into_response())
    })
    .await;
    blocking_api_response(result)
}

/// Delete several native characters by id.
pub(crate) async fn delete_bundle(
    State(state): State<AppState>,
    Json(payload): Json<BundleDeletePayload>,
) -> impl IntoResponse {
    let lock = state.mutation_lock.clone();
    let _guard = lock.lock().await;
    let result = tokio::task::spawn_blocking(move || {
        let mut deleted = Vec::new();
        let mut missing = Vec::new();
        for id in &payload.ids {
            match state.repository.delete(id) {
                Ok(()) => deleted.push(id.clone()),
                Err(BuilderError::NotFound(_)) => missing.push(id.clone()),
                Err(error) => {
                    return Err((StatusCode::INTERNAL_SERVER_ERROR, error.to_string()));
                }
            }
        }
        Ok(Json(serde_json::json!({
            "deleted": deleted,
            "missing": missing,
        }))
        .into_response())
    })
    .await;
    blocking_api_response(result)
}

/// Import a bundle of native saves, migrating legacy saves at ingress and
/// overwriting matching ids.
pub(crate) async fn import_bundle(
    State(state): State<AppState>,
    Json(payload): Json<serde_json::Value>,
) -> impl IntoResponse {
    let (envelopes, migration_reports) = match pcgen_save_migrate::migrate_bundle_value(&payload) {
        Ok(result) => result,
        Err(error) => {
            return api_error(StatusCode::BAD_REQUEST, error.to_string());
        }
    };
    let report = pcgen_builder::validate_bundle(&envelopes);
    if !report.is_compatible() {
        return api_error(
            StatusCode::BAD_REQUEST,
            format!(
                "bundle contains unsupported saves: {}",
                report.unsupported.join(", ")
            ),
        );
    }
    let mut warnings = report.warnings();
    for mig in &migration_reports {
        for notice in &mig.notices {
            warnings.push(notice.to_string());
        }
    }
    let lock = state.mutation_lock.clone();
    let _guard = lock.lock().await;
    let result = tokio::task::spawn_blocking(move || {
        let mut imported = Vec::new();
        for envelope in &envelopes {
            if let Err(error) = state.repository.save(envelope) {
                return Err((StatusCode::INTERNAL_SERVER_ERROR, error.to_string()));
            }
            imported.push(summary_for(envelope));
        }
        Ok((
            StatusCode::CREATED,
            Json(serde_json::json!({
                "imported": imported,
                "warnings": warnings,
            })),
        )
            .into_response())
    })
    .await;
    blocking_api_response(result)
}

pub(crate) async fn characters(
    State(state): State<AppState>,
    Query(query): Query<CharactersQuery>,
) -> impl IntoResponse {
    let result = tokio::task::spawn_blocking(move || {
        let list = pcgen_save_migrate::list_migrating(&state.repository)
            .map_err(|error| (StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))?;
        let list = match query.pcc.as_deref() {
            Some(pcc) if !pcc.trim().is_empty() => {
                let pcc_path = resolve_path(&state.config.data_root, pcc);
                let engine = cached_engine(&state, &pcc_path)
                    .map_err(|error| (StatusCode::BAD_REQUEST, error.to_string()))?;
                let fingerprint = engine.pack().header.rules_fingerprint.clone();
                list.into_iter()
                    .filter(|summary| summary.rules_fingerprint == fingerprint)
                    .collect()
            }
            _ => list,
        };
        let needle = query.q.as_deref().map(str::to_lowercase);
        let class = query.class.as_deref().map(str::to_lowercase);
        let list: Vec<_> = list
            .into_iter()
            .filter(|summary| {
                if let Some(needle) = &needle {
                    if !summary.name.to_lowercase().contains(needle)
                        && !summary.id.to_lowercase().contains(needle)
                    {
                        return false;
                    }
                }
                if let Some(class) = &class {
                    if !summary
                        .class_ids
                        .iter()
                        .any(|id| id.to_lowercase() == *class)
                    {
                        return false;
                    }
                }
                if let Some(min) = query.min_level {
                    if summary.total_level < min {
                        return false;
                    }
                }
                if let Some(max) = query.max_level {
                    if summary.total_level > max {
                        return false;
                    }
                }
                true
            })
            .collect();
        Ok((StatusCode::OK, Json(list)).into_response())
    })
    .await;
    blocking_api_response(result)
}

/// Evaluate a native save on a blocking worker thread and build the response
/// returned when opening a character or applying a level-up.
fn evaluate_envelope_blocking(state: &AppState, envelope: NativeSaveEnvelope) -> CharacterDetail {
    let undo_depth = state
        .repository
        .history_depth(&envelope.character.id)
        .unwrap_or(0);
    let redo_depth = state
        .repository
        .redo_depth(&envelope.character.id)
        .unwrap_or(0);
    let (snapshot, html, error) = match envelope.pcc.as_deref() {
        Some(pcc) => {
            let pcc_path = resolve_rule_path(&state.config, pcc);
            match cached_engine(state, &pcc_path) {
                Ok(engine) => {
                    let evaluated = engine.evaluate(&envelope.character);
                    let snapshot = render_json(&evaluated)
                        .ok()
                        .and_then(|text| serde_json::from_str(&text).ok());
                    let html = Some(render_html(&evaluated));
                    (snapshot, html, None)
                }
                Err(error) => (None, None, Some(error.to_string())),
            }
        }
        None => (
            None,
            None,
            Some("native character has no pcc path".to_string()),
        ),
    };
    CharacterDetail {
        envelope,
        snapshot,
        html,
        error,
        undo_depth,
        redo_depth,
    }
}

async fn evaluate_envelope(
    state: &AppState,
    envelope: NativeSaveEnvelope,
) -> crate::forms::FormResult<CharacterDetail> {
    let state = state.clone();
    tokio::task::spawn_blocking(move || evaluate_envelope_blocking(&state, envelope))
        .await
        .map_err(|error| {
            crate::forms::FormError::rule_data(format!("blocking task failed: {error}"))
        })
}

pub(crate) async fn character(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
) -> impl IntoResponse {
    let result = tokio::task::spawn_blocking(move || {
        match pcgen_save_migrate::load_migrating(&state.repository, &id) {
            Ok(envelope) => Ok((
                StatusCode::OK,
                Json(evaluate_envelope_blocking(&state, envelope)),
            )
                .into_response()),
            Err(error) if error.is_not_found() => {
                Err((StatusCode::NOT_FOUND, format!("character not found: {id}")))
            }
            Err(error) => Err((StatusCode::INTERNAL_SERVER_ERROR, error.to_string())),
        }
    })
    .await;
    blocking_api_response(result)
}

/// Summarise the derived changes between two evaluated snapshots.
fn snapshot_delta(
    before: &pcgen_engine::CharacterSnapshot,
    after: &pcgen_engine::CharacterSnapshot,
) -> serde_json::Value {
    use serde_json::json;
    if !before.is_available() || !after.is_available() {
        return json!({"validity": {"status": "unavailable", "reasons": ["The before or after snapshot is unavailable; a level-up delta cannot be calculated"]}});
    }

    let stat_delta: serde_json::Value = before
        .stats
        .iter()
        .filter_map(|(key, value)| {
            let next = after.stats.get(key).copied().unwrap_or(*value);
            (next != *value).then(|| (key.clone(), json!(next - value)))
        })
        .collect::<serde_json::Map<_, _>>()
        .into();

    let skill_delta: serde_json::Value = before
        .skills
        .iter()
        .chain(after.skills.iter())
        .map(|(key, _)| key)
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .filter_map(|key| {
            let previous = before.skills.get(key).copied().unwrap_or(0);
            let next = after.skills.get(key).copied().unwrap_or(0);
            (next != previous).then(|| (key.clone(), json!(next - previous)))
        })
        .collect::<serde_json::Map<_, _>>()
        .into();

    json!({
        "total_level": after.total_level as i64 - before.total_level as i64,
        "hit_points": after.hit_points - before.hit_points,
        "base_attack_bonus": after.base_attack_bonus - before.base_attack_bonus,
        "armor_class": after.armor_class - before.armor_class,
        "skill_points": after.skill_points - before.skill_points,
        "feat_slots": after.feat_slots as i64 - before.feat_slots as i64,
        "saves": {
            "fortitude": after.saves.get("Fortitude").copied().unwrap_or(0)
                - before.saves.get("Fortitude").copied().unwrap_or(0),
            "reflex": after.saves.get("Reflex").copied().unwrap_or(0)
                - before.saves.get("Reflex").copied().unwrap_or(0),
            "will": after.saves.get("Will").copied().unwrap_or(0)
                - before.saves.get("Will").copied().unwrap_or(0),
        },
        "stats": stat_delta,
        "skills": skill_delta,
        "added_abilities": after
            .active_abilities
            .iter()
            .filter(|ability| !before.active_abilities.contains(ability))
            .cloned()
            .collect::<Vec<_>>(),
    })
}

/// Resolve class ids coming from the UI (uuid or key) across all lanes.
fn map_level_up_request(pack: &CompiledRulePack, request: &mut LevelUpRequest) {
    request.class_id = resolve_class_id(pack, &request.class_id);
    for lane in &mut request.lanes {
        lane.class_id = resolve_class_id(pack, &lane.class_id);
    }
}

/// Apply one level (and optional creature templates) to a saved character.
pub(crate) async fn level_up_character(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
    Json(body): Json<LevelUpFromRequest>,
) -> impl IntoResponse {
    let (pcc_path, engine) = match load_rule_engine(&state, body.pcc).await {
        Ok(loaded) => loaded,
        Err(error) => return api_error(StatusCode::BAD_REQUEST, error.to_string()),
    };
    if body.preview {
        let result = tokio::task::spawn_blocking(move || {
            let pack = engine.pack();
            let mut request = body.request;
            map_level_up_request(pack, &mut request);
            let envelope = match pcgen_save_migrate::load_migrating(&state.repository, &id) {
                Ok(envelope) => envelope,
                Err(error) if error.is_not_found() => {
                    return Err((StatusCode::NOT_FOUND, format!("character not found: {id}")));
                }
                Err(error) => return Err((StatusCode::INTERNAL_SERVER_ERROR, error.to_string())),
            };
            let preview = preview_level_up(pack, &envelope.character, &request, None)
                .map_err(|error| (StatusCode::BAD_REQUEST, error.to_string()))?;
            let before = engine.evaluate(&envelope.character);
            let evaluated = engine.evaluate(&preview);
            let snapshot: Option<serde_json::Value> = render_json(&evaluated)
                .ok()
                .and_then(|text| serde_json::from_str(text.as_str()).ok());
            Ok((
                StatusCode::OK,
                Json(serde_json::json!({
                    "preview": true,
                    "character": preview,
                    "snapshot": snapshot,
                    "delta": snapshot_delta(&before, &evaluated),
                    "html": render_html(&evaluated),
                })),
            )
                .into_response())
        })
        .await;
        return blocking_api_response(result);
    }
    let envelope = {
        let lock = state.mutation_lock.clone();
        let _guard = lock.lock().await;
        let state_for_save = state.clone();
        let saved = tokio::task::spawn_blocking(move || {
            let pack = engine.pack();
            let mut request = body.request;
            map_level_up_request(pack, &mut request);
            let mut envelope =
                match pcgen_save_migrate::load_migrating(&state_for_save.repository, &id) {
                    Ok(envelope) => envelope,
                    Err(error) if error.is_not_found() => {
                        return Err((StatusCode::NOT_FOUND, format!("character not found: {id}")));
                    }
                    Err(error) => {
                        return Err((StatusCode::INTERNAL_SERVER_ERROR, error.to_string()));
                    }
                };
            if let Some(expected_rev) = body.revision {
                if expected_rev != envelope.character.class_play.revision {
                    return Err((
                        StatusCode::CONFLICT,
                        "stale revision: reload character before applying level-up".to_string(),
                    ));
                }
            }
            if let Err(error) = level_up_draft(pack, &mut envelope.character, &request) {
                return Err((StatusCode::BAD_REQUEST, error.to_string()));
            }
            envelope.character.class_play.revision =
                envelope.character.class_play.revision.saturating_add(1);
            envelope.pcc = Some(relativize_rule_path(&state_for_save.config, &pcc_path));
            envelope.rules_fingerprint = engine.pack().header.rules_fingerprint.clone();
            envelope.data_ref = engine.pack().header.data_ref.clone();
            state_for_save
                .repository
                .save(&envelope)
                .map_err(|error| (StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))?;
            Ok(envelope)
        })
        .await;
        match saved {
            Ok(Ok(envelope)) => envelope,
            Ok(Err((status, message))) => {
                let code = if status == StatusCode::CONFLICT {
                    Some("stale_revision")
                } else {
                    None
                };
                return super::api_error_structured(status, message, None, code);
            }
            Err(error) => {
                return api_error(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    format!("blocking task failed: {error}"),
                );
            }
        }
    };
    match evaluate_envelope(&state, envelope).await {
        Ok(detail) => (StatusCode::OK, Json(detail)).into_response(),
        Err(error) => api_error(StatusCode::INTERNAL_SERVER_ERROR, error.to_string()),
    }
}

/// Re-apply the most recently undone revision of a character.
pub(crate) async fn redo_character(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
) -> impl IntoResponse {
    let result = {
        let lock = state.mutation_lock.clone();
        let _guard = lock.lock().await;
        let repo = state.repository.clone();
        let id_clone = id.clone();
        tokio::task::spawn_blocking(move || repo.redo(&id_clone)).await
    };
    match result {
        Ok(Ok(envelope)) => match evaluate_envelope(&state, envelope).await {
            Ok(detail) => (StatusCode::OK, Json(detail)).into_response(),
            Err(error) => api_error(StatusCode::INTERNAL_SERVER_ERROR, error.to_string()),
        },
        Ok(Err(BuilderError::NotFound(_))) => api_error(
            StatusCode::NOT_FOUND,
            format!("nothing to redo for character: {id}"),
        ),
        Ok(Err(error)) => api_error(StatusCode::INTERNAL_SERVER_ERROR, error.to_string()),
        Err(error) => api_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("blocking task failed: {error}"),
        ),
    }
}

/// Report how many undo/redo steps a character has available.
pub(crate) async fn character_history(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
) -> impl IntoResponse {
    let result = tokio::task::spawn_blocking(move || {
        match pcgen_save_migrate::load_migrating(&state.repository, &id) {
            Ok(_) => {}
            Err(error) if error.is_not_found() => {
                return Err((StatusCode::NOT_FOUND, format!("character not found: {id}")));
            }
            Err(error) => return Err((StatusCode::INTERNAL_SERVER_ERROR, error.to_string())),
        }
        let undo_depth = state
            .repository
            .history_depth(&id)
            .map_err(|error| (StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))?;
        let redo_depth = state
            .repository
            .redo_depth(&id)
            .map_err(|error| (StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))?;
        let versions = state
            .repository
            .history(&id)
            .map_err(|error| (StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))?;
        Ok(Json(serde_json::json!({
            "id": id,
            "undo_depth": undo_depth,
            "redo_depth": redo_depth,
            "versions": versions,
        }))
        .into_response())
    })
    .await;
    blocking_api_response(result)
}

/// Restore a specific revision of a character (1-based, oldest first).
pub(crate) async fn restore_character_version(
    State(state): State<AppState>,
    AxumPath((id, index)): AxumPath<(String, usize)>,
) -> impl IntoResponse {
    let result = {
        let lock = state.mutation_lock.clone();
        let _guard = lock.lock().await;
        let repo = state.repository.clone();
        let id_clone = id.clone();
        tokio::task::spawn_blocking(move || repo.restore_version(&id_clone, index)).await
    };
    match result {
        Ok(Ok(envelope)) => match evaluate_envelope(&state, envelope).await {
            Ok(detail) => (StatusCode::OK, Json(detail)).into_response(),
            Err(error) => api_error(StatusCode::INTERNAL_SERVER_ERROR, error.to_string()),
        },
        Ok(Err(BuilderError::NotFound(_))) => api_error(
            StatusCode::NOT_FOUND,
            format!("no revision {index} for character: {id}"),
        ),
        Ok(Err(error)) => api_error(StatusCode::INTERNAL_SERVER_ERROR, error.to_string()),
        Err(error) => api_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("blocking task failed: {error}"),
        ),
    }
}

/// Restore the version of a character saved before its most recent write.
pub(crate) async fn undo_character(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
) -> impl IntoResponse {
    let result = {
        let lock = state.mutation_lock.clone();
        let _guard = lock.lock().await;
        let repo = state.repository.clone();
        let id_clone = id.clone();
        tokio::task::spawn_blocking(move || repo.undo(&id_clone)).await
    };
    match result {
        Ok(Ok(envelope)) => match evaluate_envelope(&state, envelope).await {
            Ok(detail) => (StatusCode::OK, Json(detail)).into_response(),
            Err(error) => api_error(StatusCode::INTERNAL_SERVER_ERROR, error.to_string()),
        },
        Ok(Err(BuilderError::NotFound(_))) => api_error(
            StatusCode::NOT_FOUND,
            format!("no previous version for character: {id}"),
        ),
        Ok(Err(error)) => api_error(StatusCode::INTERNAL_SERVER_ERROR, error.to_string()),
        Err(error) => api_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("blocking task failed: {error}"),
        ),
    }
}

pub(crate) async fn delete_character(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
) -> impl IntoResponse {
    let lock = state.mutation_lock.clone();
    let _guard = lock.lock().await;
    let result = tokio::task::spawn_blocking(move || match state.repository.delete(&id) {
        Ok(()) => Ok(StatusCode::NO_CONTENT.into_response()),
        Err(BuilderError::NotFound(_)) => {
            Err((StatusCode::NOT_FOUND, format!("character not found: {id}")))
        }
        Err(error) => Err((StatusCode::INTERNAL_SERVER_ERROR, error.to_string())),
    })
    .await;
    blocking_api_response(result)
}

pub(crate) async fn create_character(
    State(state): State<AppState>,
    Json(request): Json<CreateCharacterRequest>,
) -> impl IntoResponse {
    let state_for_build = state.clone();
    let prepared = tokio::task::spawn_blocking(move || {
        let pcc_path = resolve_rule_path(&state_for_build.config, &request.pcc);
        let pcg_path = ensure_confined_path(
            &state_for_build.config,
            resolve_path(&state_for_build.config.data_root, &request.pcg),
        )
        .map_err(|error| (StatusCode::BAD_REQUEST, error.to_string()))?;
        let engine = cached_engine(&state_for_build, &pcc_path)
            .map_err(|error| (StatusCode::BAD_REQUEST, error.to_string()))?;
        let mut draft = parse_pcg_draft_file(&pcg_path)
            .map(draft_from_pcg)
            .map_err(|error| (StatusCode::BAD_REQUEST, error.to_string()))?;
        if let Some(id) = request.id {
            draft.id = id;
        }
        if draft.id.trim().is_empty() {
            draft.id = pcg_path
                .file_stem()
                .and_then(|stem| stem.to_str())
                .unwrap_or("character")
                .to_string();
        }
        if let Some(name) = request.name {
            draft.name = name;
        }
        let pcc_relative = relativize_rule_path(&state_for_build.config, &pcc_path);
        let envelope = NativeSaveEnvelope::new(
            draft,
            engine.pack().header.rules_fingerprint.clone(),
            engine.pack().header.data_ref.clone(),
        )
        .with_pcc(Some(pcc_relative));
        let summary = summary_for(&envelope);
        Ok((envelope, summary))
    })
    .await;
    let (envelope, summary) = match prepared {
        Ok(Ok(pair)) => pair,
        Ok(Err((status, message))) => return api_error(status, message),
        Err(error) => {
            return api_error(
                StatusCode::INTERNAL_SERVER_ERROR,
                format!("blocking task failed: {error}"),
            );
        }
    };
    let lock = state.mutation_lock.clone();
    let _guard = lock.lock().await;
    let saved = tokio::task::spawn_blocking(move || {
        state
            .repository
            .save(&envelope)
            .map_err(|error| (StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))?;
        Ok((StatusCode::CREATED, Json(summary)).into_response())
    })
    .await;
    blocking_api_response(saved)
}

pub(crate) async fn preview_character(
    State(state): State<AppState>,
    Json(body): Json<PreviewRequest>,
) -> impl IntoResponse {
    let result = tokio::task::spawn_blocking(move || {
        let pcc_path = resolve_path(&state.config.data_root, &body.pcc);
        let engine = cached_engine(&state, &pcc_path)
            .map_err(|error| (StatusCode::BAD_REQUEST, error.to_string()))?;
        let mut request = body.request;
        map_create_request_classes(engine.pack(), &mut request);
        let draft = create_draft_with_engine(&engine, &request)
            .map_err(|error| (StatusCode::BAD_REQUEST, error.to_string()))?;
        let snapshot = engine.evaluate(&draft);
        let values = serde_json::to_value(&snapshot)
            .map_err(|error| (StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))?;
        let ecl = engine.effective_character_level(&draft);
        Ok(Json(serde_json::json!({
            "rule_gaps": values["rule_gaps"],
            "validity": values["validity"],
            "ability_pool_usage": values["ability_pool_usage"],
            "preview": {
                "total_level": snapshot.total_level,
                "ecl": snapshot.available(ecl),
                "rule_gaps": values["rule_gaps"],
                "validity": values["validity"],
                "stats": values["stats"],
                "skill_points": values["skill_points"],
                "feat_slots": values["feat_slots"],
                "hit_points": values["hit_points"],
                "base_attack_bonus": values["base_attack_bonus"],
                "active_abilities": values["active_abilities"],
                "templates": draft.templates,
            },
            "diagnostics": snapshot.diagnostics,
        }))
        .into_response())
    })
    .await;
    blocking_api_response(result)
}

pub(crate) async fn create_character_from_request(
    State(state): State<AppState>,
    Json(body): Json<CreateFromRequest>,
) -> impl IntoResponse {
    let state_for_build = state.clone();
    let prepared = tokio::task::spawn_blocking(move || {
        let pcc_path = resolve_rule_path(&state_for_build.config, &body.pcc);
        let engine = cached_engine(&state_for_build, &pcc_path)
            .map_err(|error| (StatusCode::BAD_REQUEST, error.to_string()))?;
        let mut request = body.request;
        map_create_request_classes(engine.pack(), &mut request);
        let draft = create_draft_with_engine(&engine, &request)
            .map_err(|error| (StatusCode::BAD_REQUEST, error.to_string()))?;
        let pcc_relative = relativize_rule_path(&state_for_build.config, &pcc_path);
        let envelope = NativeSaveEnvelope::new(
            draft,
            engine.pack().header.rules_fingerprint.clone(),
            engine.pack().header.data_ref.clone(),
        )
        .with_pcc(Some(pcc_relative));
        let summary = summary_for(&envelope);
        Ok((envelope, summary))
    })
    .await;
    let (envelope, summary) = match prepared {
        Ok(Ok(pair)) => pair,
        Ok(Err((status, message))) => return api_error(status, message),
        Err(error) => {
            return api_error(
                StatusCode::INTERNAL_SERVER_ERROR,
                format!("blocking task failed: {error}"),
            );
        }
    };
    let lock = state.mutation_lock.clone();
    let _guard = lock.lock().await;
    let saved = tokio::task::spawn_blocking(move || {
        state
            .repository
            .save(&envelope)
            .map_err(|error| (StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))?;
        Ok((StatusCode::CREATED, Json(summary)).into_response())
    })
    .await;
    blocking_api_response(saved)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct MagicPreviewRequest {
    cast: pcgen_core::magic::CastRequest,
    #[serde(default)]
    entry_class: Option<String>,
}

enum MagicPreviewError {
    NotFound(String),
    Engine(pcgen_engine::EngineError),
    Other(StatusCode, String),
}

pub(crate) async fn magic_preview(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
    Json(request): Json<MagicPreviewRequest>,
) -> impl IntoResponse {
    let joined =
        tokio::task::spawn_blocking(move || -> Result<serde_json::Value, MagicPreviewError> {
            let envelope =
                pcgen_save_migrate::load_migrating(&state.repository, &id).map_err(|e| {
                    if e.is_not_found() {
                        MagicPreviewError::NotFound(format!("character not found: {id}"))
                    } else {
                        MagicPreviewError::Other(StatusCode::BAD_REQUEST, e.to_string())
                    }
                })?;
            let pcc = envelope.pcc.as_deref().ok_or_else(|| {
                MagicPreviewError::Other(
                    StatusCode::UNPROCESSABLE_ENTITY,
                    "Character has no rule database".into(),
                )
            })?;
            let engine =
                cached_engine(&state, &resolve_rule_path(&state.config, pcc)).map_err(|e| {
                    MagicPreviewError::Other(StatusCode::UNPROCESSABLE_ENTITY, e.to_string())
                })?;
            if let Some(target) = request.entry_class {
                let report = engine
                    .class_entry(&envelope.character, &target, Some(&request.cast))
                    .map_err(MagicPreviewError::Engine)?;
                serde_json::to_value(report).map_err(|e| {
                    MagicPreviewError::Other(StatusCode::INTERNAL_SERVER_ERROR, e.to_string())
                })
            } else {
                let preview = engine
                    .cast_preview(&envelope.character, &request.cast)
                    .map_err(MagicPreviewError::Engine)?;
                serde_json::to_value(preview).map_err(|e| {
                    MagicPreviewError::Other(StatusCode::INTERNAL_SERVER_ERROR, e.to_string())
                })
            }
        })
        .await;
    match joined {
        Ok(Ok(result)) => (
            StatusCode::OK,
            Json(serde_json::json!({"available": true, "result": result})),
        )
            .into_response(),
        Ok(Err(MagicPreviewError::NotFound(error))) => (
            StatusCode::NOT_FOUND,
            Json(serde_json::json!({"available": false, "error": error, "code": "not_found"})),
        )
            .into_response(),
        Ok(Err(MagicPreviewError::Engine(error))) => {
            let (classified_status, decision_status, code) = classify_engine_error(&error);
            let http_status = if classified_status == StatusCode::BAD_REQUEST {
                StatusCode::UNPROCESSABLE_ENTITY
            } else {
                classified_status
            };
            (
                http_status,
                Json(serde_json::json!({
                    "available": false,
                    "error": error.to_string(),
                    "decision_status": decision_status,
                    "status_label": error.decision_status().label(),
                    "code": code,
                })),
            )
                .into_response()
        }
        Ok(Err(MagicPreviewError::Other(status, error))) => (
            status,
            Json(serde_json::json!({"available": false, "error": error})),
        )
            .into_response(),
        Err(error) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({"available": false, "error": format!("blocking task failed: {error}")})),
        )
            .into_response(),
    }
}

pub(crate) fn default_foundry_profile_rel(
    system: FoundrySystemKind,
    active_lens: Option<&str>,
) -> &'static str {
    if active_lens.is_some_and(|l| l.eq_ignore_ascii_case("pf1_unchained")) {
        return "data/profiles/pf1_unchained.toml";
    }
    match system {
        FoundrySystemKind::Pf1 => "data/profiles/pf1_core.toml",
        FoundrySystemKind::D35E => crate::DEFAULT_RULE_PROFILE_REL,
    }
}

/// Import a FoundryVTT D35E or PF1 character Actor JSON body into a persisted
/// `SAVE_SCHEMA = 3` character envelope.
pub(crate) async fn import_foundry(
    State(state): State<AppState>,
    body: axum::body::Bytes,
) -> impl IntoResponse {
    let state_for_build = state.clone();
    let prepared = tokio::task::spawn_blocking(move || {
        let report = import_foundry_actor_json(&body)
            .map_err(|error| (StatusCode::BAD_REQUEST, error.to_string()))?;
        let profile_rel = default_foundry_profile_rel(
            report.detected_system,
            report.draft.active_lens_id.as_ref().map(|l| l.as_str()),
        );
        let pcc_path = resolve_rule_path(&state_for_build.config, profile_rel);
        let engine = cached_engine(&state_for_build, &pcc_path)
            .map_err(|error| (StatusCode::BAD_REQUEST, error.to_string()))?;
        let pcc_relative = relativize_rule_path(&state_for_build.config, &pcc_path);
        let envelope = NativeSaveEnvelope::new(
            report.draft,
            engine.pack().header.rules_fingerprint.clone(),
            engine.pack().header.data_ref.clone(),
        )
        .with_pcc(Some(pcc_relative))
        .with_computed_extensions(&state_for_build.mounted_extension_manifests());
        Ok((envelope, report.detected_system, report.warnings))
    })
    .await;

    let (envelope, detected_system, warnings) = match prepared {
        Ok(Ok(tuple)) => tuple,
        Ok(Err((status, message))) => return api_error(status, message),
        Err(error) => {
            return api_error(
                StatusCode::INTERNAL_SERVER_ERROR,
                format!("blocking task failed: {error}"),
            );
        }
    };

    let lock = state.mutation_lock.clone();
    let _guard = lock.lock().await;
    let saved = tokio::task::spawn_blocking(move || {
        state
            .repository
            .save(&envelope)
            .map_err(|error| (StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))?;
        let summary = summary_for(&envelope);
        Ok((
            StatusCode::CREATED,
            Json(serde_json::json!({
                "envelope": envelope,
                "summary": summary,
                "detected_system": detected_system.as_str(),
                "warnings": warnings,
            })),
        )
            .into_response())
    })
    .await;
    blocking_api_response(saved)
}
