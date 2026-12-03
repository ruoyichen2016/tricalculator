//! Minimal local Web API for PCGen-Rust.
//!
//! This crate intentionally only depends on the compatibility layer
//! (`pcgen-import`) at the application boundary: it compiles a `.pcc` and
//! evaluates a `.pcg` through the public engine API, exactly like the CLI.

use axum::{
    extract::{Path as AxumPath, Query, State},
    http::StatusCode,
    response::IntoResponse,
    routing::{get, post},
    Json, Router,
};
use pcgen_builder::{
    create_draft, level_up_draft, preview_level_up, starting_gold_for_class, BuilderError,
    CharacterRepository, CharacterSummary, CreateRequest, LevelUpRequest, NativeSaveEnvelope,
};
use pcgen_engine::{CharacterDraft, Engine};
use pcgen_import::parse_pcg_draft_file;
use pcgen_output::{render_html, render_json};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Server configuration.
#[derive(Debug, Clone)]
pub struct WebConfig {
    /// Root directory used to resolve relative `.pcc` / `.pcg` paths.
    pub data_root: PathBuf,
    /// Root directory holding `tests/fixtures/differential/broad_cohort.json`.
    /// Defaults to the workspace root so the curated list works while
    /// `data_root` points at the read-only PCGen snapshot.
    pub cohort_root: PathBuf,
    /// Directory holding native character saves.
    pub characters_root: PathBuf,
    /// Extra host names / IPs (besides loopback) accepted in `Host`, `Origin`
    /// and `Referer` headers, e.g. a WSL or LAN address.  `*` accepts any host.
    /// The server has no authentication: only list hosts on trusted networks.
    pub allowed_hosts: Vec<String>,
}

impl Default for WebConfig {
    fn default() -> Self {
        Self {
            data_root: PathBuf::from("."),
            cohort_root: PathBuf::from("."),
            characters_root: PathBuf::from("characters"),
            allowed_hosts: Vec::new(),
        }
    }
}

#[derive(Clone)]
struct AppState {
    config: Arc<WebConfig>,
    repository: CharacterRepository,
    mutation_lock: Arc<tokio::sync::Mutex<()>>,
    /// Cache of compiled rule packs keyed by absolute `.pcc` path.
    pack_cache: Arc<rules::RuleStore>,
    /// Bounded one-time flash store for Post-Redirect-Get (`303 See Other`) notices.
    flash: Arc<flash::FlashStore>,
}

#[derive(Debug, Deserialize)]
pub struct RecalculateRequest {
    pub pcc: String,
    pub pcg: String,
    /// Optional draft overrides applied after `.pcg` parsing.
    #[serde(default)]
    pub overrides: DraftOverrides,
}

/// Draft fields the Web UI may override after `.pcg` parsing.
#[derive(Debug, Default, Clone, Deserialize)]
pub struct DraftOverrides {
    #[serde(default)]
    pub choices: std::collections::BTreeMap<String, String>,
    #[serde(default)]
    pub abilities: Vec<(String, String)>,
    #[serde(default)]
    pub active_states: Vec<String>,
    #[serde(default)]
    pub class_subclasses: std::collections::BTreeMap<String, String>,
    #[serde(default)]
    pub deity: Option<String>,
    #[serde(default)]
    pub domains: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct CuratedCase {
    pub label: String,
    pub pcc: String,
    pub pcg: String,
}

#[derive(Debug, Serialize)]
pub struct CuratedResponse {
    pub cases: Vec<CuratedCase>,
    /// Ability ids flagged `MULT` / `STACK`, offered by the pool editor.
    pub repeatable_abilities: Vec<String>,
    /// Subclass choices captured from the campaign, keyed by class id.
    pub class_choices: std::collections::BTreeMap<String, String>,
    /// Ability-category membership and pool metadata, for the pool editor.
    pub ability_candidates: std::collections::BTreeMap<String, AbilityCandidates>,
}

#[derive(Debug, Serialize)]
pub struct AbilityCandidates {
    pub pool: Option<String>,
    pub category: Option<String>,
    pub members: Vec<String>,
    pub repeatable: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct UnresolvedChoiceHint {
    pub spec: String,
    pub kind: String,
    pub options: Vec<String>,
    pub hint: String,
}

#[derive(Debug, Serialize)]
pub struct RecalculateResponse {
    pub snapshot: serde_json::Value,
    pub choices: serde_json::Value,
    pub unresolved_choices: Vec<String>,
    pub unresolved_hints: Vec<UnresolvedChoiceHint>,
    pub ability_pool_usage: serde_json::Value,
    pub diagnostics: Vec<String>,
    pub html: String,
}

#[derive(Debug, Serialize)]
pub struct ApiError {
    pub error: String,
}

#[derive(Debug, Deserialize)]
pub struct CreateCharacterRequest {
    pub pcc: String,
    pub pcg: String,
    #[serde(default)]
    pub id: Option<String>,
    #[serde(default)]
    pub name: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct CharacterDetail {
    pub envelope: NativeSaveEnvelope,
    pub snapshot: Option<serde_json::Value>,
    pub html: Option<String>,
    pub error: Option<String>,
    /// Number of saved revisions available to undo.
    pub undo_depth: usize,
    /// Number of undone revisions available to redo.
    pub redo_depth: usize,
}

#[derive(Debug, Serialize)]
pub struct NamedOption {
    pub id: String,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cost_gp: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub starting_gold: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub class_levels: Option<std::collections::BTreeMap<String, u32>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub serves_as: Option<String>,
    /// Stable UI-facing identifier; internal PCGen key stays in `id`.
    pub uuid: String,
    #[serde(default)]
    pub is_prestige: bool,
    #[serde(default)]
    pub skill_points_per_level: u32,
    #[serde(default)]
    pub skill_multiplier: u32,
    #[serde(default)]
    pub type_tags: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct VariantOption {
    pub id: String,
    pub name: String,
    pub applies_to: Option<String>,
    pub kind: String,
    /// For substitution-level variants, the class level this variant targets.
    pub level: Option<u32>,
    pub replaces: Vec<String>,
    pub grants: Vec<String>,
    /// True when the variant's `replaces` intersects the class's known features.
    pub matches_features: bool,
}

#[derive(Debug, Serialize)]
pub struct PageMeta {
    pub page: u32,
    pub page_size: u32,
    pub total: usize,
    pub total_pages: u32,
}

#[derive(Debug, Clone, Serialize)]
pub struct SpellOption {
    pub id: String,
    pub name: String,
    pub school: String,
    pub class_levels: std::collections::BTreeMap<String, u32>,
    pub domains: Vec<String>,
    pub is_psionic: bool,
}

#[derive(Debug, Serialize)]
pub struct SpellOptionsResponse {
    pub items: Vec<SpellOption>,
    pub meta: PageMeta,
}

#[derive(Debug, Clone, Serialize)]
pub struct EquipmentOption {
    pub id: String,
    pub name: String,
    pub type_tags: Vec<String>,
    pub slot: String,
    pub base_item: Option<String>,
    pub cost_gp: f64,
}

#[derive(Debug, Serialize)]
pub struct EquipmentOptionsResponse {
    pub items: Vec<EquipmentOption>,
    pub meta: PageMeta,
}

#[derive(Debug, Clone, Serialize)]
pub struct AbilityOptionDetail {
    pub id: String,
    pub name: String,
    pub category: Option<String>,
    pub type_tags: Vec<String>,
    /// Prerequisite ability/feat names extracted from `requirements`.
    pub requires: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct AbilityOptionsResponse {
    pub items: Vec<AbilityOptionDetail>,
    pub meta: PageMeta,
}

#[derive(Debug, Deserialize)]
pub struct SpellOptionsQuery {
    pub pcc: String,
    #[serde(default)]
    pub class: Option<String>,
    #[serde(default)]
    pub level: Option<u32>,
    #[serde(default)]
    pub domain: Option<String>,
    #[serde(default)]
    pub school: Option<String>,
    #[serde(default)]
    pub search: Option<String>,
    /// The character's `prohibited_spells`, as JSON.
    ///
    /// Passed whole rather than flattened to name lists because
    /// `ALIGNMENT.Chaotic.Evil` is a conjunction — a spell needs both
    /// descriptors — which a set of excluded names cannot express.
    #[serde(default)]
    pub prohibited: Option<String>,
    #[serde(default)]
    pub page: Option<u32>,
    #[serde(default)]
    pub page_size: Option<u32>,
}

#[derive(Debug, Deserialize)]
pub struct EquipmentOptionsQuery {
    pub pcc: String,
    #[serde(default)]
    pub type_tag: Option<String>,
    #[serde(default)]
    pub slot: Option<String>,
    #[serde(default)]
    pub base_item: Option<String>,
    #[serde(default)]
    pub search: Option<String>,
    #[serde(default)]
    pub page: Option<u32>,
    #[serde(default)]
    pub page_size: Option<u32>,
}

#[derive(Debug, Deserialize)]
pub struct TemplateOptionsQuery {
    pub pcc: String,
    #[serde(default)]
    pub search: Option<String>,
    #[serde(default)]
    pub page: Option<u32>,
    #[serde(default)]
    pub page_size: Option<u32>,
}

#[derive(Debug, Clone, Serialize)]
pub struct TemplateOptionDetail {
    pub uuid: String,
    pub id: String,
    pub name: String,
    pub type_tags: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct TemplateOptionsResponse {
    pub items: Vec<TemplateOptionDetail>,
    pub meta: PageMeta,
}

#[derive(Debug, Deserialize)]
pub struct RaceOptionsQuery {
    pub pcc: String,
    #[serde(default)]
    pub category: Option<String>,
    #[serde(default)]
    pub search: Option<String>,
    #[serde(default)]
    pub page: Option<u32>,
    #[serde(default)]
    pub page_size: Option<u32>,
}

#[derive(Debug, Clone, Serialize)]
pub struct RaceOptionDetail {
    pub uuid: String,
    pub id: String,
    pub name: String,
    pub display_name: String,
    pub serves_as: Option<String>,
    pub type_tags: Vec<String>,
    pub size: String,
    pub speed: std::collections::BTreeMap<String, u32>,
    pub ability_adjustments: std::collections::BTreeMap<String, i32>,
    pub favored_class: Option<String>,
    pub playability: pcgen_core::RacePlayability,
    pub level_adjustment: Option<i32>,
    pub racial_hd: u32,
}

#[derive(Debug, Serialize)]
pub struct RaceOptionsResponse {
    pub categories: Vec<String>,
    pub items: Vec<RaceOptionDetail>,
    pub meta: PageMeta,
}

#[derive(Debug, Deserialize)]
pub struct AbilityOptionsQuery {
    pub pcc: String,
    #[serde(default)]
    pub category: Option<String>,
    #[serde(default)]
    pub type_tag: Option<String>,
    #[serde(default)]
    pub search: Option<String>,
    #[serde(default)]
    pub page: Option<u32>,
    #[serde(default)]
    pub page_size: Option<u32>,
}

#[derive(Debug, Serialize)]
pub struct PackOptions {
    pub races: Vec<NamedOption>,
    pub classes: Vec<NamedOption>,
    pub skills: Vec<NamedOption>,
    pub ability_categories: Vec<NamedOption>,
    pub variants: Vec<VariantOption>,
    pub deities: Vec<NamedOption>,
    pub domains: Vec<NamedOption>,
    pub alignments: Vec<NamedOption>,
    pub standard_point_buy_budget: u32,
}

#[derive(Debug, Deserialize)]
pub struct PackOptionsQuery {
    pub pcc: String,
}

#[derive(Debug, Deserialize)]
pub struct CreateFromRequest {
    pub pcc: String,
    pub request: CreateRequest,
}

#[derive(Debug, Deserialize)]
pub struct LevelUpFromRequest {
    pub pcc: String,
    pub request: LevelUpRequest,
    /// When true, compute the level-up and return the result without saving.
    #[serde(default)]
    pub preview: bool,
    /// Optional optimistic-concurrency revision guard.
    #[serde(default)]
    pub revision: Option<u64>,
}

#[derive(Debug, Deserialize)]
pub struct PreviewRequest {
    pub pcc: String,
    pub request: CreateRequest,
}

#[derive(Debug, Deserialize)]
pub struct ExportRequest {
    pub pcc: String,
    pub pcg: String,
    #[serde(default)]
    pub overrides: DraftOverrides,
}

#[derive(Debug, Serialize)]
pub struct ExportResponse {
    /// Lossless `.pcg` text produced from the draft after overrides.
    pub pcg: String,
    /// Unresolved choices still present after evaluation.
    pub unresolved_choices: Vec<String>,
    pub unresolved_hints: Vec<UnresolvedChoiceHint>,
    /// Ability pool usage, so the UI can highlight remaining budget.
    pub ability_pool_usage: serde_json::Value,
    /// Diagnostics produced by the evaluation.
    pub diagnostics: Vec<String>,
}

const FAVICON_SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"><rect width="64" height="64" rx="16" fill="#364f70"/><text x="32" y="45" text-anchor="middle" font-family="Georgia,serif" font-weight="700" font-size="38" fill="#ffffff">G</text></svg>"##;

/// Build the axum router for the Web API.
pub fn app(config: WebConfig) -> Router {
    build_router(config, false)
}

/// Build the axum router and spawn background compilation for default rule packs.
pub fn app_with_warmup(config: WebConfig) -> Router {
    build_router(config, true)
}

fn build_router(config: WebConfig, warmup: bool) -> Router {
    let repository = CharacterRepository::new(config.characters_root.clone());
    let pack_cache = Arc::new(rules::RuleStore::default());
    if warmup {
        for candidate in [
            config.cohort_root.join(DEFAULT_RULE_PROFILE_REL),
            config
                .data_root
                .join("data/35e/wizards_of_the_coast/rsrd/basics/_rsrd_basics.pcc"),
            config.data_root.join("data/_all_35e3e.pcc"),
        ] {
            let store = pack_cache.clone();
            tokio::task::spawn_blocking(move || {
                if candidate.exists() {
                    let _ = store.load(&candidate);
                }
            });
        }
    }
    let state = AppState {
        config: Arc::new(config),
        repository,
        mutation_lock: Arc::new(tokio::sync::Mutex::new(())),
        pack_cache,
        flash: Arc::new(flash::FlashStore::default()),
    };
    Router::new()
        .route(
            "/assets/workbench.css",
            get(|| async {
                (
                    [
                        ("content-type", "text/css; charset=utf-8"),
                        ("cache-control", "public, max-age=86400"),
                    ],
                    include_str!("ui/workbench.css"),
                )
            }),
        )
        .route(
            "/favicon.svg",
            get(|| async {
                (
                    [
                        ("content-type", "image/svg+xml; charset=utf-8"),
                        ("cache-control", "public, max-age=86400"),
                    ],
                    FAVICON_SVG,
                )
            }),
        )
        .route(
            "/favicon.ico",
            get(|| async {
                (
                    [
                        ("content-type", "image/svg+xml; charset=utf-8"),
                        ("cache-control", "public, max-age=86400"),
                    ],
                    FAVICON_SVG,
                )
            }),
        )
        .route(
            "/assets/InterVariable.woff2",
            get(|| async {
                (
                    [
                        ("content-type", "font/woff2"),
                        ("cache-control", "public, max-age=86400"),
                    ],
                    include_bytes!("ui/fonts/InterVariable.woff2").as_slice(),
                )
            }),
        )
        .route("/", get(character_page::page))
        .route("/workbench", get(workbench::page))
        .route("/editor", get(editor::page).post(editor::save))
        .route("/build", get(build_forms::page).post(build_forms::save))
        .route(
            "/spellcasting",
            get(spellcasting_forms::page).post(spellcasting_forms::action),
        )
        .route("/cases", get(cases_forms::page))
        .route("/classes", get(library::page))
        .route(
            "/martial",
            get(martial_forms::page).post(martial_forms::replay),
        )
        .route(
            "/incarnum",
            get(incarnum_forms::page).post(incarnum_forms::replay),
        )
        .route("/joker", get(joker_forms::page).post(joker_forms::replay))
        .route(
            "/class-play",
            get(class_play::page).post(class_play::commit),
        )
        .route("/workbench/cast", post(workbench::cast))
        .route("/workbench/action", post(workbench::action))
        .route("/workbench/quiescent", post(workbench::quiescent))
        .route("/workbench/school", post(workbench::school))
        .route("/workbench/metamagic", post(workbench::metamagic))
        .route("/api/health", get(health))
        .route("/api/curated", get(curated))
        .route("/api/recalculate", post(recalculate))
        .route("/api/export", post(export))
        .route("/api/pack-options", get(pack_options))
        .route("/api/options/spells", get(spell_search_options))
        .route("/api/options/equipment", get(equipment_search_options))
        .route("/api/options/abilities", get(ability_search_options))
        .route("/api/options/races", get(race_search_options))
        .route("/api/options/templates", get(template_search_options))
        .route("/api/preview", post(preview_character))
        .route("/api/characters", get(characters).post(create_character))
        .route(
            "/api/characters/bundle",
            get(export_bundle).post(import_bundle).delete(delete_bundle),
        )
        .route("/api/characters/bundle/groups", get(bundle_groups))
        .route(
            "/api/characters/create",
            post(create_character_from_request),
        )
        .route(
            "/api/characters/{id}",
            get(character).delete(delete_character),
        )
        .route("/api/characters/{id}/magic", post(magic_preview))
        .route("/api/characters/{id}/level-up", post(level_up_character))
        .route("/api/characters/{id}/undo", post(undo_character))
        .route("/api/characters/{id}/redo", post(redo_character))
        .route("/api/characters/{id}/history", get(character_history))
        .route(
            "/api/characters/{id}/history/{index}/restore",
            post(restore_character_version),
        )
        .layer(axum::middleware::from_fn_with_state(
            state.clone(),
            local_csrf_and_host_guard,
        ))
        .with_state(state)
}

/// Extract the host part of a `Host` header / URL authority (`host`, `host:port`,
/// `[v6]`, `[v6]:port`).  Returns `None` for malformed values.
fn host_part(host_port: &str) -> Option<&str> {
    let trimmed = host_port.trim();
    if trimmed.is_empty() {
        return None;
    }
    if let Some(rest) = trimmed.strip_prefix('[') {
        return match rest.split_once(']') {
            Some((bracketed, suffix)) if suffix.is_empty() || suffix.starts_with(':') => {
                Some(bracketed)
            }
            _ => None,
        };
    }
    let host = trimmed.split(':').next().unwrap_or("");
    (!host.is_empty()).then_some(host)
}

fn is_loopback_host(host_port: &str) -> bool {
    host_part(host_port).is_some_and(|host| {
        host.eq_ignore_ascii_case("localhost") || host == "127.0.0.1" || host == "::1"
    })
}

/// Loopback is always allowed; other hosts only when listed in
/// [`WebConfig::allowed_hosts`] (`*` allows any host name).
fn is_allowed_host(config: &WebConfig, host_port: &str) -> bool {
    if is_loopback_host(host_port) {
        return true;
    }
    let Some(host) = host_part(host_port) else {
        return false;
    };
    config.allowed_hosts.iter().any(|allowed| {
        let allowed = allowed.trim();
        allowed == "*"
            || host_part(allowed).is_some_and(|candidate| candidate.eq_ignore_ascii_case(host))
    })
}

fn origin_host_port(url: &str) -> Option<&str> {
    let rest = url
        .strip_prefix("http://")
        .or_else(|| url.strip_prefix("https://"))?;
    let authority = rest.split('/').next()?;
    if authority.is_empty() || authority.contains('@') {
        return None;
    }
    Some(authority)
}

/// Reject DNS-rebinding (unknown `Host`) and cross-site state-changing requests.
///
/// The server has no authentication, so the browser's same-origin signals are
/// the only CSRF defence: a POST must come from the page's own origin, and that
/// origin must be a host the operator allowed.
async fn local_csrf_and_host_guard(
    State(state): State<AppState>,
    request: axum::extract::Request,
    next: axum::middleware::Next,
) -> axum::response::Response {
    let config = &state.config;
    let headers = request.headers();
    let host_header = headers
        .get(axum::http::header::HOST)
        .and_then(|v| v.to_str().ok());
    if let Some(host) = host_header {
        if !is_allowed_host(config, host) {
            return api_error(
                StatusCode::FORBIDDEN,
                "rejected request for a Host that is not loopback or in --allow-host",
            );
        }
    }
    if matches!(
        *request.method(),
        axum::http::Method::POST
            | axum::http::Method::PUT
            | axum::http::Method::PATCH
            | axum::http::Method::DELETE
    ) {
        if let Some(sec_fetch_site) = headers
            .get("sec-fetch-site")
            .and_then(|v| v.to_str().ok())
            .map(str::trim)
        {
            if !sec_fetch_site.eq_ignore_ascii_case("same-origin")
                && !sec_fetch_site.eq_ignore_ascii_case("none")
            {
                return api_error(
                    StatusCode::FORBIDDEN,
                    "cross-site state-changing request rejected",
                );
            }
        }
        let source = headers
            .get(axum::http::header::ORIGIN)
            .or_else(|| headers.get(axum::http::header::REFERER))
            .and_then(|v| v.to_str().ok())
            .map(str::trim);
        if let Some(source) = source {
            let Some(authority) = origin_host_port(source) else {
                return api_error(
                    StatusCode::FORBIDDEN,
                    "invalid Origin/Referer header rejected",
                );
            };
            if !is_allowed_host(config, authority) {
                return api_error(StatusCode::FORBIDDEN, "cross-origin request rejected");
            }
            if let Some(host) = host_header {
                if !authority.eq_ignore_ascii_case(host.trim()) {
                    return api_error(
                        StatusCode::FORBIDDEN,
                        "mismatched Origin/Referer and Host rejected",
                    );
                }
            }
        }
    }
    next.run(request).await
}

pub(crate) fn ensure_confined_path(
    config: &WebConfig,
    candidate: PathBuf,
) -> Result<PathBuf, String> {
    let canonical = std::fs::canonicalize(&candidate)
        .map_err(|_| "requested rule or data file was not found".to_string())?;
    let mut allowed = Vec::new();
    for root in [&config.data_root, &config.cohort_root] {
        if let Ok(canon_root) = std::fs::canonicalize(root) {
            if !allowed.contains(&canon_root) {
                allowed.push(canon_root);
            }
        }
    }
    if allowed.iter().any(|root| canonical.starts_with(root)) {
        Ok(canonical)
    } else {
        Err("requested path is outside allowed data and cohort roots".to_string())
    }
}

fn cached_engine(state: &AppState, pcc_path: &Path) -> Result<Arc<Engine>, String> {
    let confined = ensure_confined_path(&state.config, pcc_path.to_path_buf())?;
    state.pack_cache.load(&confined)
}

pub(crate) async fn load_rule_engine(
    state: &AppState,
    raw: String,
) -> Result<(PathBuf, Arc<Engine>), String> {
    let state = state.clone();
    tokio::task::spawn_blocking(move || {
        let resolved = resolve_rule_path(&state.config, &raw);
        let engine = cached_engine(&state, &resolved)?;
        Ok((resolved, engine))
    })
    .await
    .map_err(|error| format!("blocking task failed: {error}"))?
}

fn blocking_api_response(
    result: Result<Result<axum::response::Response, (StatusCode, String)>, tokio::task::JoinError>,
) -> axum::response::Response {
    match result {
        Ok(Ok(response)) => response,
        Ok(Err((status, message))) => api_error(status, message),
        Err(error) => api_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("blocking task failed: {error}"),
        ),
    }
}

async fn health() -> Json<serde_json::Value> {
    Json(serde_json::json!({"status": "ok"}))
}

fn api_error(status: StatusCode, message: impl Into<String>) -> axum::response::Response {
    (
        status,
        Json(ApiError {
            error: message.into(),
        }),
    )
        .into_response()
}

/// Report how the saved characters group by rules fingerprint.
async fn bundle_groups(State(state): State<AppState>) -> impl IntoResponse {
    let result = tokio::task::spawn_blocking(move || {
        let summaries = state
            .repository
            .list()
            .map_err(|error| (StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))?;
        let mut envelopes = Vec::new();
        for summary in &summaries {
            let envelope = state
                .repository
                .load(&summary.id)
                .map_err(|error| (StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))?;
            envelopes.push(envelope);
        }
        Ok(Json(pcgen_builder::group_by_fingerprint(&envelopes)).into_response())
    })
    .await;
    blocking_api_response(result)
}

/// Download every saved character as a single JSON bundle.
async fn export_bundle(State(state): State<AppState>) -> impl IntoResponse {
    let result = tokio::task::spawn_blocking(move || {
        let summaries = state
            .repository
            .list()
            .map_err(|error| (StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))?;
        let mut characters = Vec::new();
        for summary in &summaries {
            let envelope = state
                .repository
                .load(&summary.id)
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

#[derive(Debug, Deserialize)]
pub struct BundleDeletePayload {
    pub ids: Vec<String>,
}

/// Delete several native characters by id.
async fn delete_bundle(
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

#[derive(Debug, Deserialize)]
pub struct BundlePayload {
    pub characters: Vec<NativeSaveEnvelope>,
}

/// Import a bundle of native saves, overwriting matching ids.
async fn import_bundle(
    State(state): State<AppState>,
    Json(payload): Json<BundlePayload>,
) -> impl IntoResponse {
    let report = pcgen_builder::validate_bundle(&payload.characters);
    if !report.is_compatible() {
        return api_error(
            StatusCode::BAD_REQUEST,
            format!(
                "bundle contains unsupported saves: {}",
                report.unsupported.join(", ")
            ),
        );
    }
    let warnings = report.warnings();
    let lock = state.mutation_lock.clone();
    let _guard = lock.lock().await;
    let result = tokio::task::spawn_blocking(move || {
        let mut imported = Vec::new();
        for envelope in &payload.characters {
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

#[derive(Debug, Deserialize)]
pub struct CharactersQuery {
    /// When set, only characters matching this campaign's rules fingerprint
    /// are listed.
    #[serde(default)]
    pub pcc: Option<String>,
    /// Case-insensitive substring match on the character name or id.
    #[serde(default)]
    pub q: Option<String>,
    /// Only characters with this class (case-insensitive, id).
    #[serde(default)]
    pub class: Option<String>,
    /// Inclusive total-level bounds.
    #[serde(default)]
    pub min_level: Option<u32>,
    #[serde(default)]
    pub max_level: Option<u32>,
}

async fn characters(
    State(state): State<AppState>,
    Query(query): Query<CharactersQuery>,
) -> impl IntoResponse {
    let result = tokio::task::spawn_blocking(move || {
        let list = state
            .repository
            .list()
            .map_err(|error| (StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))?;
        let list = match query.pcc.as_deref() {
            Some(pcc) if !pcc.trim().is_empty() => {
                let pcc_path = resolve_path(&state.config.data_root, pcc);
                let engine = cached_engine(&state, &pcc_path)
                    .map_err(|error| (StatusCode::BAD_REQUEST, error))?;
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
                Err(error) => (None, None, Some(error)),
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
) -> Result<CharacterDetail, String> {
    let state = state.clone();
    tokio::task::spawn_blocking(move || evaluate_envelope_blocking(&state, envelope))
        .await
        .map_err(|error| format!("blocking task failed: {error}"))
}

async fn character(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
) -> impl IntoResponse {
    let result = tokio::task::spawn_blocking(move || match state.repository.load(&id) {
        Ok(envelope) => Ok((
            StatusCode::OK,
            Json(evaluate_envelope_blocking(&state, envelope)),
        )
            .into_response()),
        Err(BuilderError::NotFound(_)) => {
            Err((StatusCode::NOT_FOUND, format!("character not found: {id}")))
        }
        Err(error) => Err((StatusCode::INTERNAL_SERVER_ERROR, error.to_string())),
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

/// Apply one level (and optional creature templates) to a saved character.
async fn level_up_character(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
    Json(body): Json<LevelUpFromRequest>,
) -> impl IntoResponse {
    let (pcc_path, engine) = match load_rule_engine(&state, body.pcc).await {
        Ok(loaded) => loaded,
        Err(error) => return api_error(StatusCode::BAD_REQUEST, error),
    };
    if body.preview {
        let result = tokio::task::spawn_blocking(move || {
            let pack = engine.pack();
            let mut request = body.request;
            map_level_up_request(pack, &mut request);
            let envelope = match state.repository.load(&id) {
                Ok(envelope) => envelope,
                Err(BuilderError::NotFound(_)) => {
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
            let mut envelope = match state_for_save.repository.load(&id) {
                Ok(envelope) => envelope,
                Err(BuilderError::NotFound(_)) => {
                    return Err((StatusCode::NOT_FOUND, format!("character not found: {id}")));
                }
                Err(error) => return Err((StatusCode::INTERNAL_SERVER_ERROR, error.to_string())),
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
            Ok(Err((status, message))) => return api_error(status, message),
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
        Err(error) => api_error(StatusCode::INTERNAL_SERVER_ERROR, error),
    }
}

/// Re-apply the most recently undone revision of a character.
async fn redo_character(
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
            Err(error) => api_error(StatusCode::INTERNAL_SERVER_ERROR, error),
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
async fn character_history(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
) -> impl IntoResponse {
    let result = tokio::task::spawn_blocking(move || {
        match state.repository.load(&id) {
            Ok(_) => {}
            Err(BuilderError::NotFound(_)) => {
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
async fn restore_character_version(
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
            Err(error) => api_error(StatusCode::INTERNAL_SERVER_ERROR, error),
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
async fn undo_character(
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
            Err(error) => api_error(StatusCode::INTERNAL_SERVER_ERROR, error),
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

/// Resolve class ids coming from the UI (uuid or key) across all lanes.
fn map_level_up_request(pack: &pcgen_ir::CompiledRulePack, request: &mut LevelUpRequest) {
    request.class_id = resolve_class_id(pack, &request.class_id);
    for lane in &mut request.lanes {
        lane.class_id = resolve_class_id(pack, &lane.class_id);
    }
}

async fn delete_character(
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

async fn create_character(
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
        .map_err(|error| (StatusCode::BAD_REQUEST, error))?;
        let engine = cached_engine(&state_for_build, &pcc_path)
            .map_err(|error| (StatusCode::BAD_REQUEST, error))?;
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

/// Curated catalogue assembled from the checked-in cohort or built-in defaults.
struct CuratedCatalog {
    cases: Vec<CuratedCase>,
    repeatable_abilities: Vec<String>,
    class_choices: std::collections::BTreeMap<String, String>,
    ability_candidates: std::collections::BTreeMap<String, AbilityCandidates>,
}

/// Curated case list.  When the data root contains the PCGen test suite the
/// standard cohort is offered; otherwise a small built-in list is used.
async fn curated(State(state): State<AppState>) -> impl IntoResponse {
    match tokio::task::spawn_blocking(move || curated_cases(&state)).await {
        Ok(catalog) => (
            StatusCode::OK,
            Json(CuratedResponse {
                cases: catalog.cases,
                repeatable_abilities: catalog.repeatable_abilities,
                class_choices: catalog.class_choices,
                ability_candidates: catalog.ability_candidates,
            }),
        )
            .into_response(),
        Err(error) => api_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("blocking task failed: {error}"),
        ),
    }
}

fn has_parent_dir(path: &Path) -> bool {
    path.components()
        .any(|component| matches!(component, std::path::Component::ParentDir))
}

fn relativize_confined_path(config: &WebConfig, canonical: &Path) -> Option<String> {
    for root in [&config.data_root, &config.cohort_root] {
        if let Ok(canon_root) = std::fs::canonicalize(root) {
            if let Ok(relative) = canonical.strip_prefix(&canon_root) {
                let rel = relative.to_string_lossy().replace('\\', "/");
                if !rel.is_empty() {
                    return Some(rel);
                }
            }
        }
    }
    None
}

/// Resolve and strictly confine a curated catalog path to `data_root` or `cohort_root`.
///
/// Rejects path traversal (`..`), symlinks or absolute paths escaping both roots,
/// non-file paths, and anything that cannot be expressed relative to a canonical root.
fn confine_curated_path(config: &WebConfig, raw: &str) -> Option<(PathBuf, String)> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let path = Path::new(trimmed);
    if has_parent_dir(path) {
        return None;
    }
    let candidate = if path.is_absolute() {
        path.to_path_buf()
    } else {
        let in_data = config.data_root.join(path);
        if std::fs::symlink_metadata(&in_data).is_ok() {
            in_data
        } else {
            config.cohort_root.join(path)
        }
    };
    let canonical = ensure_confined_path(config, candidate).ok()?;
    if !canonical.is_file() {
        return None;
    }
    let relative = relativize_confined_path(config, &canonical)?;
    Some((canonical, relative))
}

fn curated_cases(state: &AppState) -> CuratedCatalog {
    let cohort_candidate = state
        .config
        .cohort_root
        .join("tests")
        .join("fixtures")
        .join("differential")
        .join("broad_cohort.json");
    if let Ok(cohort) = ensure_confined_path(&state.config, cohort_candidate) {
        if cohort.is_file() {
            if let Ok(text) = std::fs::read_to_string(&cohort) {
                if let Ok(value) = serde_json::from_str::<serde_json::Value>(&text) {
                    let mut cases: Vec<(CuratedCase, PathBuf)> = Vec::new();
                    if let Some(map) = value.get("cases").and_then(|cases| cases.as_object()) {
                        for (label, case) in map {
                            let pcc = case.get("pcc").and_then(|value| value.as_str());
                            let pcg = case.get("pcg").and_then(|value| value.as_str());
                            if let (Some(pcc), Some(pcg)) = (pcc, pcg) {
                                if let (Some((pcc_canon, pcc_rel)), Some((_, pcg_rel))) = (
                                    confine_curated_path(&state.config, pcc),
                                    confine_curated_path(&state.config, pcg),
                                ) {
                                    cases.push((
                                        CuratedCase {
                                            label: label.clone(),
                                            pcc: pcc_rel,
                                            pcg: pcg_rel,
                                        },
                                        pcc_canon,
                                    ));
                                }
                            }
                        }
                    }
                    cases.sort_by(|left, right| left.0.label.cmp(&right.0.label));
                    if let Some((_, first_pcc)) = cases.first() {
                        let (repeatable, candidates) = campaign_candidates(state, first_pcc);
                        return CuratedCatalog {
                            cases: cases.into_iter().map(|(case, _)| case).collect(),
                            repeatable_abilities: repeatable,
                            class_choices: std::collections::BTreeMap::new(),
                            ability_candidates: candidates,
                        };
                    }
                }
            }
        }
    }
    CuratedCatalog {
        cases: vec![
            CuratedCase {
                label: "35e Bard".to_string(),
                pcc: "data/35e/wizards_of_the_coast/rsrd/basics/_rsrd_basics.pcc".to_string(),
                pcg: "code/testsuite/PCGfiles/35e_Bard.pcg".to_string(),
            },
            CuratedCase {
                label: "3e FigFae".to_string(),
                pcc: "data/3e/wizards_of_the_coast/srd/basics/srdbasic.pcc".to_string(),
                pcg: "code/testsuite/PCGfiles/3e_FigFae.pcg".to_string(),
            },
        ],
        repeatable_abilities: Vec::new(),
        class_choices: std::collections::BTreeMap::new(),
        ability_candidates: std::collections::BTreeMap::new(),
    }
}

/// Best-effort ability-category candidates for the first curated campaign.
fn campaign_candidates(
    state: &AppState,
    first_pcc: &Path,
) -> (
    Vec<String>,
    std::collections::BTreeMap<String, AbilityCandidates>,
) {
    let mut candidates = std::collections::BTreeMap::new();
    let Ok(engine) = cached_engine(state, first_pcc) else {
        return (Vec::new(), candidates);
    };
    let pack = engine.pack();
    let mut repeatable_set = std::collections::BTreeSet::new();
    for (id, ability) in &pack.abilities {
        if ability.stack == Some(true) || ability.multi == Some(true) {
            repeatable_set.insert(id.clone());
        }
    }
    let mut repeatable: Vec<String> = repeatable_set.iter().cloned().collect();
    repeatable.sort();
    for (id, category) in &pack.ability_categories {
        let members: Vec<String> = if category.ability_list.is_empty() {
            pack.abilities
                .values()
                .filter(|ability| {
                    ability.category.as_deref().is_some_and(|ability_category| {
                        category.category.as_deref().is_some_and(|pool_category| {
                            ability_category.eq_ignore_ascii_case(pool_category)
                        })
                    })
                })
                .map(|ability| ability.name.clone())
                .collect()
        } else {
            category.ability_list.clone()
        };
        let mut members = members;
        members.sort();
        members.dedup();
        members.truncate(60);
        let repeatable_members: Vec<String> = members
            .iter()
            .filter(|name| {
                let key = name.trim().to_ascii_lowercase().replace(' ', "_");
                repeatable_set.contains(&key)
            })
            .cloned()
            .collect();
        candidates.insert(
            id.clone(),
            AbilityCandidates {
                pool: category.pool.clone(),
                category: category.category.clone(),
                members,
                repeatable: repeatable_members,
            },
        );
    }
    (repeatable, candidates)
}

fn relativize(root: &Path, path: &str) -> String {
    let path = Path::new(path);
    if let Ok(relative) = path.strip_prefix(root) {
        return relative.to_string_lossy().replace('\\', "/");
    }
    if let (Ok(canon_root), Ok(canon_path)) =
        (std::fs::canonicalize(root), std::fs::canonicalize(path))
    {
        if let Ok(relative) = canon_path.strip_prefix(&canon_root) {
            return relative.to_string_lossy().replace('\\', "/");
        }
    }
    path.to_string_lossy().to_string()
}

pub(crate) fn relativize_rule_path(config: &WebConfig, path: &Path) -> String {
    let raw = path.to_string_lossy();
    let from_data = relativize(&config.data_root, &raw);
    if from_data != raw {
        return from_data;
    }
    relativize(&config.cohort_root, &raw)
}

async fn recalculate(
    State(state): State<AppState>,
    Json(request): Json<RecalculateRequest>,
) -> impl IntoResponse {
    let res = tokio::task::spawn_blocking(move || run_recalculate(&state, &request)).await;
    match res {
        Ok(Ok(response)) => (StatusCode::OK, Json(response)).into_response(),
        Ok(Err(error)) => api_error(StatusCode::BAD_REQUEST, error.to_string()),
        Err(error) => api_error(StatusCode::INTERNAL_SERVER_ERROR, error.to_string()),
    }
}

async fn export(
    State(state): State<AppState>,
    Json(request): Json<ExportRequest>,
) -> impl IntoResponse {
    let res = tokio::task::spawn_blocking(move || run_export(&state, &request)).await;
    match res {
        Ok(Ok(response)) => (StatusCode::OK, Json(response)).into_response(),
        Ok(Err(error)) => api_error(StatusCode::BAD_REQUEST, error.to_string()),
        Err(error) => api_error(StatusCode::INTERNAL_SERVER_ERROR, error.to_string()),
    }
}

fn run_export(state: &AppState, request: &ExportRequest) -> anyhow::Result<ExportResponse> {
    let pcc = resolve_rule_path(&state.config, &request.pcc);
    let pcg = ensure_confined_path(
        &state.config,
        resolve_path(&state.config.data_root, &request.pcg),
    )
    .map_err(anyhow::Error::msg)?;
    let engine = cached_engine(state, &pcc).map_err(anyhow::Error::msg)?;
    let mut draft = draft_from_pcg(parse_pcg_draft_file(&pcg)?);
    apply_overrides(&mut draft, &request.overrides);
    let snapshot = engine.evaluate(&draft);
    let exported = pcg_from_draft(&draft);
    let unresolved_choices = snapshot.unresolved_choices.clone();
    let hints = unresolved_hints(&draft, &unresolved_choices, engine.pack());
    Ok(ExportResponse {
        pcg: pcgen_import::write_pcg_draft_string(&exported)?,
        unresolved_choices,
        unresolved_hints: hints,
        ability_pool_usage: serde_json::to_value(snapshot.available(&snapshot.ability_pool_usage))?,
        diagnostics: snapshot.diagnostics.clone(),
    })
}

/// Convert an engine draft back into the `.pcg` compatibility type.
pub use pcgen_import::{draft_from_pcg, pcg_from_draft};

fn run_recalculate(
    state: &AppState,
    request: &RecalculateRequest,
) -> anyhow::Result<RecalculateResponse> {
    let pcc = resolve_rule_path(&state.config, &request.pcc);
    let pcg = ensure_confined_path(
        &state.config,
        resolve_path(&state.config.data_root, &request.pcg),
    )
    .map_err(anyhow::Error::msg)?;
    let engine = cached_engine(state, &pcc).map_err(anyhow::Error::msg)?;
    let mut draft = draft_from_pcg(parse_pcg_draft_file(&pcg)?);
    apply_overrides(&mut draft, &request.overrides);
    let snapshot = engine.evaluate(&draft);
    let snapshot_json: serde_json::Value = serde_json::from_str(&render_json(&snapshot)?)?;
    let choices = serde_json::to_value(&snapshot.choices)?;
    let ability_pool_usage =
        serde_json::to_value(snapshot.available(&snapshot.ability_pool_usage))?;
    let unresolved_choices = snapshot.unresolved_choices.clone();
    let hints = unresolved_hints(&draft, &unresolved_choices, engine.pack());
    Ok(RecalculateResponse {
        snapshot: snapshot_json,
        choices,
        unresolved_choices,
        unresolved_hints: hints,
        ability_pool_usage,
        diagnostics: snapshot.diagnostics.clone(),
        html: render_html(&snapshot),
    })
}

/// Explain each unresolved choice with its kind, candidates and a hint.
fn unresolved_hints(
    draft: &CharacterDraft,
    unresolved: &[String],
    pack: &pcgen_import::CompiledRulePack,
) -> Vec<UnresolvedChoiceHint> {
    unresolved
        .iter()
        .map(|spec| {
            let kind = spec
                .split('|')
                .next()
                .unwrap_or(spec)
                .trim()
                .to_ascii_uppercase();
            let options: Vec<String> = match kind.as_str() {
                "SKILL" => draft
                    .skills
                    .keys()
                    .cloned()
                    .collect::<Vec<_>>()
                    .into_iter()
                    .chain(pack.skills.values().map(|skill| skill.name.clone()))
                    .collect(),
                "CLASS" => pack
                    .classes
                    .values()
                    .map(|class| class.name.clone())
                    .collect(),
                "SCHOOL" => pack
                    .spells
                    .values()
                    .map(|spell| spell.school.clone())
                    .filter(|school| !school.is_empty())
                    .collect(),
                "DOMAIN" => pack
                    .domains
                    .values()
                    .map(|domain| domain.name.clone())
                    .collect(),
                "SPELLS" | "SPELL" => pack
                    .spells
                    .values()
                    .map(|spell| spell.name.clone())
                    .collect(),
                "ABILITY" | "FEAT" => pack
                    .abilities
                    .values()
                    .map(|ability| ability.name.clone())
                    .collect(),
                _ => Vec::new(),
            };
            let mut options = options;
            options.sort();
            options.dedup();
            let hint = if options.is_empty() {
                format!("provide draft.choices[\"{spec}\"]; no built-in candidate list for {kind}")
            } else {
                format!(
                    "provide draft.choices[\"{spec}\"]; {} candidate(s) available",
                    options.len()
                )
            };
            UnresolvedChoiceHint {
                spec: spec.clone(),
                kind,
                options: options.into_iter().take(200).collect(),
                hint,
            }
        })
        .collect()
}

fn named_options<T>(
    values: impl Iterator<Item = T>,
    id: impl Fn(&T) -> String,
    name: impl Fn(&T) -> String,
) -> Vec<NamedOption> {
    let mut options: Vec<NamedOption> = values
        .map(|value| NamedOption {
            id: id(&value),
            name: name(&value),
            cost_gp: None,
            starting_gold: None,
            class_levels: None,
            serves_as: None,
            uuid: stable_id("option", &id(&value)),
            is_prestige: false,
            skill_points_per_level: 0,
            skill_multiplier: 1,
            type_tags: Vec::new(),
        })
        .collect();
    options.sort_by(|left, right| left.name.cmp(&right.name));
    options
}

fn race_options(pack: &pcgen_ir::CompiledRulePack) -> Vec<NamedOption> {
    let mut options: Vec<NamedOption> = pack
        .races
        .values()
        .map(|race| NamedOption {
            id: race.id.clone(),
            name: race.display_name.clone(),
            cost_gp: None,
            starting_gold: None,
            class_levels: None,
            serves_as: race.serves_as.clone(),
            uuid: stable_id("race", &race.id),
            is_prestige: false,
            skill_points_per_level: 0,
            skill_multiplier: 1,
            type_tags: race.type_tags.clone(),
        })
        .collect();
    options.sort_by(|left, right| left.name.cmp(&right.name));
    options
}

fn class_options(pack: &pcgen_ir::CompiledRulePack) -> Vec<NamedOption> {
    let mut options: Vec<NamedOption> = pack
        .classes
        .values()
        .map(|class| NamedOption {
            id: class.id.clone(),
            name: class.name.clone(),
            cost_gp: None,
            starting_gold: Some(starting_gold_for_class(&class.name)),
            class_levels: None,
            serves_as: class.serves_as.clone(),
            uuid: stable_id("class", &class.id),
            is_prestige: class.is_prestige,
            skill_points_per_level: class.skill_points_per_level,
            skill_multiplier: class.skill_multiplier.unwrap_or(4),
            type_tags: class.type_tags.clone(),
        })
        .collect();
    options.sort_by(|left, right| left.name.cmp(&right.name));
    options
}

fn summary_for(envelope: &NativeSaveEnvelope) -> CharacterSummary {
    pcgen_builder::summary(envelope)
}

fn stable_id(kind: &str, value: &str) -> String {
    let mut h1: u64 = 0xcbf29ce484222325;
    let mut h2: u64 = 0x9e3779b97f4a7c15;
    let input = format!("{kind}:{value}");
    for byte in input.bytes() {
        h1 ^= u64::from(byte);
        h1 = h1.wrapping_mul(0x100000001b3);
    }
    for byte in input.bytes().rev() {
        h2 ^= u64::from(byte);
        h2 = h2.wrapping_mul(0x100000001b3);
    }
    format!(
        "{:08x}-{:04x}-4{:03x}-8{:03x}-{:012x}",
        (h1 >> 32) as u32,
        ((h1 >> 16) & 0xffff) as u16,
        (h1 & 0xfff) as u16,
        ((h2 >> 48) & 0xfff) as u16,
        h2 & 0xffff_ffff_ffff
    )
}

/// True when `variant`'s `REPLACES` targets actually resolve against the
/// class's own feature lines.
///
/// This shares [`pcgen_core::ReplaceTarget`] with the engine: the UI must not
/// decide visibility with different matching rules than the one that applies
/// the variant, or it will hide variants the engine would happily apply (and
/// vice versa).
fn variant_matches_class_features(
    variant: &pcgen_core::VariantDefinition,
    features: &[String],
) -> bool {
    if variant.replaces.is_empty() {
        return true;
    }
    variant.replace_targets().iter().any(|target| {
        features
            .iter()
            .any(|line| target.matches_feature_line(line))
    })
}

fn class_feature_lines(pack: &pcgen_ir::CompiledRulePack, class_id: &str) -> Vec<String> {
    // The grants live on the class and nowhere else; the progression used to
    // carry a copy, so this used to return each feature twice.
    pack.classes
        .get(class_id)
        .map(|class| {
            class
                .level_abilities
                .values()
                .flatten()
                .map(|grant| grant.render())
                .collect()
        })
        .unwrap_or_default()
}

async fn pack_options(
    State(state): State<AppState>,
    Query(query): Query<PackOptionsQuery>,
) -> impl IntoResponse {
    let result = tokio::task::spawn_blocking(move || {
        let pcc_path = resolve_path(&state.config.data_root, &query.pcc);
        let engine =
            cached_engine(&state, &pcc_path).map_err(|error| (StatusCode::BAD_REQUEST, error))?;
        let pack = engine.pack();
        let options = PackOptions {
            races: race_options(pack),
            classes: class_options(pack),
            skills: named_options(
                pack.skills.values(),
                |item| item.id.clone(),
                |item| item.name.clone(),
            ),
            ability_categories: named_options(
                pack.ability_categories.values(),
                |item| item.id.clone(),
                |item| item.name.clone(),
            ),
            variants: {
                let mut class_features_cache: std::collections::HashMap<String, Vec<String>> =
                    std::collections::HashMap::new();
                pack.variants
                    .values()
                    .map(|variant| {
                        let kind = variant.kind.as_deref().unwrap_or(
                            if variant.id.contains(" ~ level ") {
                                "substitution"
                            } else {
                                "archetype"
                            },
                        );
                        let class_features: Vec<String> = variant
                            .applies_to
                            .as_deref()
                            .map(|class_id| {
                                class_features_cache
                                    .entry(class_id.to_ascii_lowercase())
                                    .or_insert_with(|| class_feature_lines(pack, class_id))
                                    .clone()
                            })
                            .unwrap_or_default();
                        let matches_features =
                            variant_matches_class_features(variant, &class_features);
                        VariantOption {
                            id: variant.id.clone(),
                            name: variant.name.clone(),
                            applies_to: variant.applies_to.clone(),
                            kind: kind.to_string(),
                            level: variant
                                .id
                                .rsplit_once(" ~ level ")
                                .and_then(|(_, level)| level.trim().parse().ok()),
                            replaces: variant.replaces.clone(),
                            grants: variant.grants.clone(),
                            matches_features,
                        }
                    })
                    .collect()
            },
            deities: named_options(
                pack.deities.values(),
                |item| item.id.clone(),
                |item| item.name.clone(),
            ),
            domains: named_options(
                pack.domains.values(),
                |item| item.id.clone(),
                |item| item.name.clone(),
            ),
            alignments: named_options(
                pack.alignments.values(),
                |item| item.id.clone(),
                |item| item.name.clone(),
            ),
            standard_point_buy_budget: pcgen_builder::point_buy::STANDARD_BUDGET,
        };
        Ok(Json(options).into_response())
    })
    .await;
    blocking_api_response(result)
}

fn equip_slot_name(slot: pcgen_core::equipment::EquipSlot) -> &'static str {
    match slot {
        pcgen_core::equipment::EquipSlot::Head => "head",
        pcgen_core::equipment::EquipSlot::Body => "body",
        pcgen_core::equipment::EquipSlot::Arms => "arms",
        pcgen_core::equipment::EquipSlot::Hands => "hands",
        pcgen_core::equipment::EquipSlot::Feet => "feet",
        pcgen_core::equipment::EquipSlot::Waist => "waist",
        pcgen_core::equipment::EquipSlot::Neck => "neck",
        pcgen_core::equipment::EquipSlot::Wrist => "wrist",
        pcgen_core::equipment::EquipSlot::Weapon => "weapon",
        pcgen_core::equipment::EquipSlot::OffHand => "offhand",
        pcgen_core::equipment::EquipSlot::Shield => "shield",
        pcgen_core::equipment::EquipSlot::Special => "special",
        pcgen_core::equipment::EquipSlot::None => "none",
    }
}

async fn spell_search_options(
    State(state): State<AppState>,
    Query(query): Query<SpellOptionsQuery>,
) -> impl IntoResponse {
    let result = tokio::task::spawn_blocking(move || {
        let pcc_path = resolve_path(&state.config.data_root, &query.pcc);
        let engine =
            cached_engine(&state, &pcc_path).map_err(|error| (StatusCode::BAD_REQUEST, error))?;
        let pack = engine.pack();
        let page = query.page.unwrap_or(1).max(1);
        let page_size = query.page_size.unwrap_or(50).clamp(1, 200);
        let search = query.search.as_deref().map(str::to_lowercase);
        let prohibited: Vec<pcgen_core::ProhibitedSpell> = query
            .prohibited
            .as_deref()
            .and_then(|raw| serde_json::from_str(raw).ok())
            .unwrap_or_default();

        let mut items: Vec<SpellOption> = pack
            .spells
            .values()
            .filter(|spell| {
                // A Wizard must forbid two schools and a Cleric of an evil deity
                // does not cast Good spells; until this filter existed both were
                // offered anyway.
                if prohibited.iter().any(|entry| entry.covers(spell)) {
                    return false;
                }
                if let Some(class) = &query.class {
                    if !spell
                        .class_levels
                        .keys()
                        .any(|candidate| candidate.eq_ignore_ascii_case(class))
                    {
                        return false;
                    }
                }
                if let Some(level) = query.level {
                    let level_match = spell.class_levels.values().any(|value| *value == level)
                        || spell.level == level;
                    if !level_match {
                        return false;
                    }
                }
                if let Some(domain) = &query.domain {
                    if !spell
                        .domains
                        .iter()
                        .any(|candidate| candidate.eq_ignore_ascii_case(domain))
                    {
                        return false;
                    }
                }
                if let Some(school) = &query.school {
                    if !spell.school.eq_ignore_ascii_case(school) {
                        return false;
                    }
                }
                if let Some(search) = &search {
                    if !spell.name.to_lowercase().contains(search)
                        && !spell.id.to_lowercase().contains(search)
                    {
                        return false;
                    }
                }
                true
            })
            .map(|spell| SpellOption {
                id: spell.id.clone(),
                name: spell.name.clone(),
                school: spell.school.clone(),
                class_levels: spell.class_levels.clone(),
                domains: spell.domains.clone(),
                is_psionic: spell.is_psionic,
            })
            .collect();
        items.sort_by(|left, right| left.name.cmp(&right.name));
        let total = items.len();
        let start = ((page - 1) as usize * page_size as usize).min(total);
        let end = (start + page_size as usize).min(total);
        Ok(Json(SpellOptionsResponse {
            meta: PageMeta {
                page,
                page_size,
                total,
                total_pages: total.div_ceil(page_size as usize) as u32,
            },
            items: items[start..end].to_vec(),
        })
        .into_response())
    })
    .await;
    blocking_api_response(result)
}

async fn equipment_search_options(
    State(state): State<AppState>,
    Query(query): Query<EquipmentOptionsQuery>,
) -> impl IntoResponse {
    let result = tokio::task::spawn_blocking(move || {
        let pcc_path = resolve_path(&state.config.data_root, &query.pcc);
        let engine =
            cached_engine(&state, &pcc_path).map_err(|error| (StatusCode::BAD_REQUEST, error))?;
        let pack = engine.pack();
        let page = query.page.unwrap_or(1).max(1);
        let page_size = query.page_size.unwrap_or(50).clamp(1, 200);
        let search = query.search.as_deref().map(str::to_lowercase);

        let mut items: Vec<EquipmentOption> = pack
            .equipment
            .values()
            .filter(|item| {
                if let Some(type_tag) = &query.type_tag {
                    if !item
                        .type_tags
                        .iter()
                        .any(|candidate| candidate.eq_ignore_ascii_case(type_tag))
                    {
                        return false;
                    }
                }
                if let Some(slot) = &query.slot {
                    if !equip_slot_name(item.slot).eq_ignore_ascii_case(slot) {
                        return false;
                    }
                }
                if let Some(base_item) = &query.base_item {
                    if !item
                        .base_item
                        .as_deref()
                        .is_some_and(|candidate| candidate.eq_ignore_ascii_case(base_item))
                    {
                        return false;
                    }
                }
                if let Some(search) = &search {
                    if !item.name.to_lowercase().contains(search)
                        && !item.id.to_lowercase().contains(search)
                    {
                        return false;
                    }
                }
                true
            })
            .map(|item| EquipmentOption {
                id: item.id.clone(),
                name: item.name.clone(),
                type_tags: item.type_tags.clone(),
                slot: equip_slot_name(item.slot).to_string(),
                base_item: item.base_item.clone(),
                cost_gp: item.cost_gp,
            })
            .collect();
        items.sort_by(|left, right| left.name.cmp(&right.name));
        let total = items.len();
        let start = ((page - 1) as usize * page_size as usize).min(total);
        let end = (start + page_size as usize).min(total);
        Ok(Json(EquipmentOptionsResponse {
            meta: PageMeta {
                page,
                page_size,
                total,
                total_pages: total.div_ceil(page_size as usize) as u32,
            },
            items: items[start..end].to_vec(),
        })
        .into_response())
    })
    .await;
    blocking_api_response(result)
}

fn collect_has_entity_keys(predicate: &pcgen_core::Predicate, out: &mut Vec<String>) {
    use pcgen_core::Predicate;
    match predicate {
        Predicate::HasEntity { entity } => out.push(entity.key.clone()),
        Predicate::All(items) | Predicate::Any(items) | Predicate::AtLeast { items, .. } => {
            for item in items {
                collect_has_entity_keys(item, out);
            }
        }
        Predicate::Not(item) => collect_has_entity_keys(item, out),
        _ => {}
    }
}

fn ability_requires(
    pack: &pcgen_ir::CompiledRulePack,
    ability: &pcgen_core::domain::AbilityDefinition,
) -> Vec<String> {
    let entity = pack.entities.iter().find(|entity| {
        entity.id.key.eq_ignore_ascii_case(&ability.id)
            || entity.name.eq_ignore_ascii_case(&ability.name)
    });
    let Some(entity) = entity else {
        return Vec::new();
    };
    let mut keys = Vec::new();
    for requirement in &entity.requirements {
        collect_has_entity_keys(requirement, &mut keys);
    }
    keys.sort();
    keys.dedup();
    keys.into_iter()
        .filter(|key| {
            pack.abilities.contains_key(key)
                || pack
                    .abilities
                    .values()
                    .any(|candidate| candidate.name.eq_ignore_ascii_case(key))
        })
        .collect()
}

async fn race_search_options(
    State(state): State<AppState>,
    Query(query): Query<RaceOptionsQuery>,
) -> impl IntoResponse {
    let result = tokio::task::spawn_blocking(move || {
        let pcc_path = resolve_path(&state.config.data_root, &query.pcc);
        let engine =
            cached_engine(&state, &pcc_path).map_err(|error| (StatusCode::BAD_REQUEST, error))?;
        let pack = engine.pack();
        let page = query.page.unwrap_or(1).max(1);
        let page_size = query.page_size.unwrap_or(50).clamp(1, 200);
        let search = query.search.as_deref().map(str::to_lowercase);
        let mut categories: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
        for race in pack.races.values() {
            for tag in &race.type_tags {
                categories.insert(tag.clone());
            }
        }
        let mut items: Vec<RaceOptionDetail> = pack
            .races
            .values()
            .filter(|race| {
                if let Some(category) = &query.category {
                    if !race
                        .type_tags
                        .iter()
                        .any(|tag| tag.eq_ignore_ascii_case(category))
                    {
                        return false;
                    }
                }
                if let Some(search) = &search {
                    if !race.name.to_lowercase().contains(search)
                        && !race.display_name.to_lowercase().contains(search)
                        && !race.id.to_lowercase().contains(search)
                    {
                        return false;
                    }
                }
                true
            })
            .map(|race| RaceOptionDetail {
                uuid: stable_id("race", &race.id),
                id: race.id.clone(),
                name: race.name.clone(),
                display_name: race.display_name.clone(),
                serves_as: race.serves_as.clone(),
                type_tags: race.type_tags.clone(),
                size: race.size.clone(),
                speed: race.movement.clone(),
                ability_adjustments: race.ability_adjustments.clone(),
                favored_class: race.favored_class.clone(),
                playability: race.playability,
                level_adjustment: race.level_adjustment,
                racial_hd: race.racial_hd,
            })
            .collect();
        items.sort_by(|left, right| left.display_name.cmp(&right.display_name));
        let total = items.len();
        let start = ((page - 1) as usize * page_size as usize).min(total);
        let end = (start + page_size as usize).min(total);
        Ok(Json(RaceOptionsResponse {
            categories: categories.into_iter().collect(),
            meta: PageMeta {
                page,
                page_size,
                total,
                total_pages: total.div_ceil(page_size as usize) as u32,
            },
            items: items[start..end].to_vec(),
        })
        .into_response())
    })
    .await;
    blocking_api_response(result)
}

async fn template_search_options(
    State(state): State<AppState>,
    Query(query): Query<TemplateOptionsQuery>,
) -> impl IntoResponse {
    let result = tokio::task::spawn_blocking(move || {
        let pcc_path = resolve_path(&state.config.data_root, &query.pcc);
        let engine =
            cached_engine(&state, &pcc_path).map_err(|error| (StatusCode::BAD_REQUEST, error))?;
        let pack = engine.pack();
        let page = query.page.unwrap_or(1).max(1);
        let page_size = query.page_size.unwrap_or(50).clamp(1, 200);
        let search = query.search.as_deref().map(str::to_lowercase);
        let mut items: Vec<TemplateOptionDetail> = pack
            .templates
            .values()
            .filter(|template| {
                if let Some(search) = &search {
                    if !template.name.to_lowercase().contains(search)
                        && !template.id.to_lowercase().contains(search)
                    {
                        return false;
                    }
                }
                true
            })
            .map(|template| TemplateOptionDetail {
                uuid: stable_id("template", &template.id),
                id: template.id.clone(),
                name: template.name.clone(),
                type_tags: template.type_tags.clone(),
            })
            .collect();
        items.sort_by(|left, right| left.name.cmp(&right.name));
        let total = items.len();
        let start = ((page - 1) as usize * page_size as usize).min(total);
        let end = (start + page_size as usize).min(total);
        Ok(Json(TemplateOptionsResponse {
            meta: PageMeta {
                page,
                page_size,
                total,
                total_pages: total.div_ceil(page_size as usize) as u32,
            },
            items: items[start..end].to_vec(),
        })
        .into_response())
    })
    .await;
    blocking_api_response(result)
}

async fn ability_search_options(
    State(state): State<AppState>,
    Query(query): Query<AbilityOptionsQuery>,
) -> impl IntoResponse {
    let result = tokio::task::spawn_blocking(move || {
        let pcc_path = resolve_path(&state.config.data_root, &query.pcc);
        let engine =
            cached_engine(&state, &pcc_path).map_err(|error| (StatusCode::BAD_REQUEST, error))?;
        let pack = engine.pack();
        let page = query.page.unwrap_or(1).max(1);
        let page_size = query.page_size.unwrap_or(50).clamp(1, 200);
        let search = query.search.as_deref().map(str::to_lowercase);

        let mut items: Vec<AbilityOptionDetail> = pack
            .abilities
            .values()
            .filter(|ability| {
                if let Some(category) = &query.category {
                    if !ability
                        .category
                        .as_deref()
                        .is_some_and(|candidate| candidate.eq_ignore_ascii_case(category))
                    {
                        return false;
                    }
                }
                if let Some(type_tag) = &query.type_tag {
                    if !ability
                        .type_tags
                        .iter()
                        .any(|candidate| candidate.eq_ignore_ascii_case(type_tag))
                    {
                        return false;
                    }
                }
                if let Some(search) = &search {
                    if !ability.name.to_lowercase().contains(search)
                        && !ability.id.to_lowercase().contains(search)
                    {
                        return false;
                    }
                }
                true
            })
            .map(|ability| AbilityOptionDetail {
                id: ability.id.clone(),
                name: ability.name.clone(),
                category: ability.category.clone(),
                type_tags: ability.type_tags.clone(),
                requires: ability_requires(pack, ability),
            })
            .collect();
        items.sort_by(|left, right| left.name.cmp(&right.name));
        let total = items.len();
        let start = ((page - 1) as usize * page_size as usize).min(total);
        let end = (start + page_size as usize).min(total);
        Ok(Json(AbilityOptionsResponse {
            meta: PageMeta {
                page,
                page_size,
                total,
                total_pages: total.div_ceil(page_size as usize) as u32,
            },
            items: items[start..end].to_vec(),
        })
        .into_response())
    })
    .await;
    blocking_api_response(result)
}

fn resolve_class_id(pack: &pcgen_ir::CompiledRulePack, value: &str) -> String {
    if pack.classes.contains_key(value) {
        return value.to_string();
    }
    // UI sends deterministic UUIDs; convert back to the internal PCGen key.
    let uuid = value;
    pack.classes
        .iter()
        .find(|(_, class)| stable_id("class", &class.id) == uuid)
        .map(|(id, _)| id.clone())
        .unwrap_or_else(|| value.to_string())
}

fn resolve_race_id(pack: &pcgen_ir::CompiledRulePack, value: &str) -> String {
    if pack.races.contains_key(value) {
        return value.to_string();
    }
    let uuid = value;
    pack.races
        .iter()
        .find(|(_, race)| stable_id("race", &race.id) == uuid)
        .map(|(id, _)| id.clone())
        .unwrap_or_else(|| value.to_string())
}

fn map_create_request_classes(pack: &pcgen_ir::CompiledRulePack, request: &mut CreateRequest) {
    request.class_id = resolve_class_id(pack, &request.class_id);
    request.race = resolve_race_id(pack, &request.race);
    for frame in &mut request.advancement {
        for lane in &mut frame.lanes {
            lane.class = resolve_class_id(pack, &lane.class);
        }
    }
}

async fn preview_character(
    State(state): State<AppState>,
    Json(body): Json<PreviewRequest>,
) -> impl IntoResponse {
    let result = tokio::task::spawn_blocking(move || {
        let pcc_path = resolve_path(&state.config.data_root, &body.pcc);
        let engine =
            cached_engine(&state, &pcc_path).map_err(|error| (StatusCode::BAD_REQUEST, error))?;
        let pack = engine.pack();
        let mut request = body.request;
        map_create_request_classes(pack, &mut request);
        let draft = create_draft(pack, &request)
            .map_err(|error| (StatusCode::BAD_REQUEST, error.to_string()))?;
        let snapshot = engine.evaluate(&draft);
        let values = serde_json::to_value(&snapshot).expect("snapshot serialization");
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

async fn create_character_from_request(
    State(state): State<AppState>,
    Json(body): Json<CreateFromRequest>,
) -> impl IntoResponse {
    let state_for_build = state.clone();
    let prepared = tokio::task::spawn_blocking(move || {
        let pcc_path = resolve_rule_path(&state_for_build.config, &body.pcc);
        let engine = cached_engine(&state_for_build, &pcc_path)
            .map_err(|error| (StatusCode::BAD_REQUEST, error))?;
        let pack = engine.pack();
        let mut request = body.request;
        map_create_request_classes(pack, &mut request);
        let draft = create_draft(pack, &request)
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

fn resolve_path(root: &Path, value: &str) -> PathBuf {
    let path = Path::new(value);
    if path.is_absolute() {
        path.to_path_buf()
    } else {
        root.join(path)
    }
}

pub(crate) const DEFAULT_RULE_PROFILE_REL: &str = "data/profiles/wotc_official.toml";

pub(crate) fn resolve_rule_path(config: &WebConfig, value: &str) -> PathBuf {
    let trimmed = value.trim();
    if let Some(profile_rel) = match trimmed {
        "wotc_official" | "rainbow-warweaver" | "data/rules/rainbow-warweaver.rules.json" => {
            Some(DEFAULT_RULE_PROFILE_REL)
        }
        "wotc_canonical_35e" => Some("data/profiles/wotc_canonical_35e.toml"),
        "bahamut_inclusive" => Some("data/profiles/bahamut_inclusive.toml"),
        _ => None,
    } {
        let candidate = config.cohort_root.join(profile_rel);
        if candidate.exists() {
            return candidate;
        }
        return config.data_root.join(profile_rel);
    }

    let path = Path::new(trimmed);
    if path.is_absolute() {
        if !path.exists() && trimmed.ends_with(".rules.json") {
            let fallback = config.cohort_root.join(DEFAULT_RULE_PROFILE_REL);
            if fallback.exists() {
                return fallback;
            }
        }
        return path.to_path_buf();
    }
    let in_data = config.data_root.join(path);
    if in_data.exists() {
        return in_data;
    }
    let in_cohort = config.cohort_root.join(path);
    if in_cohort.exists() {
        return in_cohort;
    }
    if trimmed.ends_with(".rules.json") {
        let fallback = config.cohort_root.join(DEFAULT_RULE_PROFILE_REL);
        if fallback.exists() {
            return fallback;
        }
    }
    in_data
}

pub(crate) fn available_rule_profiles(config: &WebConfig) -> Vec<(String, String, String)> {
    let mut out = Vec::new();
    for (slug, rel, label) in [
        (
            "wotc_official",
            DEFAULT_RULE_PROFILE_REL,
            "WotC Official 3.5e/3.0e + Dragon Magazine (RAW TOML)",
        ),
        (
            "wotc_canonical_35e",
            "data/profiles/wotc_canonical_35e.toml",
            "WotC 3.5e Strict Canonical (Errata Only, TOML)",
        ),
        (
            "bahamut_inclusive",
            "data/profiles/bahamut_inclusive.toml",
            "Bahamut All-Inclusive (Official + 3rd-Party + Homebrew, TOML)",
        ),
    ] {
        if config.cohort_root.join(rel).exists() || config.data_root.join(rel).exists() {
            out.push((slug.to_string(), rel.to_string(), label.to_string()));
        }
    }
    if out.is_empty() {
        out.push((
            "wotc_official".to_string(),
            DEFAULT_RULE_PROFILE_REL.to_string(),
            "WotC Official 3.5e/3.0e + Dragon Magazine (RAW TOML)".to_string(),
        ));
    }
    out
}

/// Apply Web UI overrides on top of a parsed `.pcg` draft.
pub fn apply_overrides(draft: &mut CharacterDraft, overrides: &DraftOverrides) {
    for (key, value) in &overrides.choices {
        draft.choices.insert(key.clone(), value.clone());
    }
    for (category, key) in &overrides.abilities {
        if !draft
            .abilities
            .iter()
            .any(|(existing_category, existing_key)| {
                existing_category.eq_ignore_ascii_case(category)
                    && existing_key.eq_ignore_ascii_case(key)
            })
        {
            draft.abilities.push((category.clone(), key.clone()));
        }
    }
    for state in &overrides.active_states {
        if !draft
            .active_states
            .iter()
            .any(|existing| existing.eq_ignore_ascii_case(state))
        {
            draft.active_states.push(state.clone());
        }
    }
    for (class_id, subclass) in &overrides.class_subclasses {
        draft
            .class_subclasses
            .insert(class_id.clone(), subclass.clone());
    }
    if let Some(deity) = &overrides.deity {
        if !deity.trim().is_empty() {
            draft.deity = Some(deity.clone());
        }
    }
    for domain in &overrides.domains {
        if !draft
            .domains
            .iter()
            .any(|existing| existing.eq_ignore_ascii_case(domain))
        {
            draft.domains.push(domain.clone());
        }
    }
}

#[cfg(test)]
mod variant_visibility_tests {
    use super::*;
    use pcgen_core::VariantDefinition;

    fn fighter_features() -> Vec<String> {
        vec![
            "Fighter Class Feature|AUTOMATIC|Fighter ~ Weapon and Armor Proficiency|!PREABILITY:1,CATEGORY=ACF,TYPE.FighterProficiencies".to_string(),
            "Fighter Class Feature|AUTOMATIC|Fighter ~ Bonus Feats|!PREABILITY:1,CATEGORY=ACF,TYPE.FighterBonusFeat,TYPE.FighterBonusFeats".to_string(),
        ]
    }

    #[test]
    fn type_addressed_variant_is_visible() {
        let variant = VariantDefinition {
            id: "Weapon Master".to_string(),
            name: "Weapon Master".to_string(),
            applies_to: Some("Fighter".to_string()),
            replaces: vec!["TYPE=FighterBonusFeat".to_string()],
            ..VariantDefinition::default()
        };
        assert!(
            variant_matches_class_features(&variant, &fighter_features()),
            "a variant whose REPLACES resolves must stay selectable in the UI"
        );
    }

    #[test]
    fn unresolvable_variant_is_hidden() {
        // A target the class does not have must not be offered.
        let variant = VariantDefinition {
            id: "Bogus".to_string(),
            name: "Bogus".to_string(),
            applies_to: Some("Fighter".to_string()),
            replaces: vec!["TYPE=NoSuchAnchor".to_string()],
            ..VariantDefinition::default()
        };
        assert!(!variant_matches_class_features(
            &variant,
            &fighter_features()
        ));
    }

    #[test]
    fn variant_without_replaces_is_always_visible() {
        let variant = VariantDefinition {
            id: "Pure Addition".to_string(),
            name: "Pure Addition".to_string(),
            applies_to: Some("Fighter".to_string()),
            ..VariantDefinition::default()
        };
        assert!(variant_matches_class_features(&variant, &[]));
    }

    #[test]
    fn plain_name_target_is_visible_against_the_progression_line() {
        // Regression: the old substring matcher hid Cleric/Wizard variants.
        let variant = VariantDefinition {
            id: "Cloistered Cleric".to_string(),
            name: "Cloistered Cleric".to_string(),
            applies_to: Some("Cleric".to_string()),
            replaces: vec!["Cleric ~ Weapon and Armor Proficiency".to_string()],
            ..VariantDefinition::default()
        };
        let cleric = vec![
            "Cleric Class Feature|AUTOMATIC|Cleric ~ Weapon and Armor Proficiency".to_string(),
            "Cleric Class Feature|AUTOMATIC|Cleric ~ Aura".to_string(),
        ];
        assert!(variant_matches_class_features(&variant, &cleric));
    }
}

mod flash;
mod rules;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MagicPreviewRequest {
    cast: pcgen_core::magic::CastRequest,
    #[serde(default)]
    entry_class: Option<String>,
}
async fn magic_preview(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
    Json(request): Json<MagicPreviewRequest>,
) -> impl IntoResponse {
    let joined = tokio::task::spawn_blocking(move || -> Result<serde_json::Value, String> {
        let envelope = state.repository.load(&id).map_err(|e| e.to_string())?;
        let pcc = envelope
            .pcc
            .as_deref()
            .ok_or("Character has no rule database")?;
        let engine = cached_engine(&state, &resolve_rule_path(&state.config, pcc))?;
        if let Some(target) = request.entry_class {
            serde_json::to_value(engine.class_entry(
                &envelope.character,
                &target,
                Some(&request.cast),
            )?)
            .map_err(|e| e.to_string())
        } else {
            serde_json::to_value(engine.cast_preview(&envelope.character, &request.cast)?)
                .map_err(|e| e.to_string())
        }
    })
    .await;
    match joined {
        Ok(Ok(result)) => (
            StatusCode::OK,
            Json(serde_json::json!({"available":true,"result":result})),
        )
            .into_response(),
        Ok(Err(error)) => (
            StatusCode::UNPROCESSABLE_ENTITY,
            Json(serde_json::json!({"available":false,"error":error})),
        )
            .into_response(),
        Err(error) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({"available":false,"error":format!("blocking task failed: {error}")})),
        )
            .into_response(),
    }
}

mod workbench;

mod editor;

mod editor_fields;

mod class_play;

mod class_resource_forms;
mod feature_forms;
mod hexblade_forms;
mod paladin_detection_forms;
mod samurai_forms;
mod social_forms;
mod spirit_blessing_forms;
mod spirit_detection_forms;
mod spirit_shaman_forms;

mod scene_forms;

mod defense_forms;
mod item_forms;

mod character_context;
mod forms;
mod ui;

mod library;

mod necromancy_forms;

mod knight_defense_forms;
mod mounted_forms;
mod tactical_forms;

mod combat_forms;

mod incarnum_forms;
mod joker_forms;
mod martial_forms;

mod build_forms;

mod cases_forms;
mod spellcasting_forms;

mod character_page;

mod ardent_forms;
mod consumption_aura_forms;
mod consumption_mantle_forms;
mod corruption_aura_forms;
mod fate_aura_forms;
mod fate_granted_forms;
mod hinder_forms;
mod loyal_death_forms;
mod magic_mantle_forms;
mod native_powers_forms;
mod ordinary_casting_forms;
mod pain_mantle_forms;
mod painful_strike_forms;
mod repose_forms;
mod sensory_ambush_forms;
mod shuriken_forms;
mod source_resource_forms;
mod sunder_forms;
mod tracking_forms;
mod weaken_heart_forms;

mod favored_enemy_forms;

mod paladin_forms;

mod rogue_forms;

mod bard_forms;
mod druid_forms;
mod monk_forms;

mod spirit_warding_forms;

mod experience_forms;
mod spellbook_learning_forms;

mod favored_spirits_forms;
