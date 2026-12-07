//! Minimal local Web API and server-rendered workbench for PCGen-Rust.
//!
//! This crate depends on `pcgen-import` only at the application boundary: it
//! compiles rule profiles / `.pcc` files and evaluates drafts through the public
//! engine API, exactly like the CLI.

use axum::{
    extract::{Query, State},
    routing::{get, post},
    Router,
};
use pcgen_builder::{BuilderError, CharacterRepository, NativeSaveEnvelope};
use pcgen_core::coords::ExtensionPackId;
use pcgen_core::extensions::ExtensionPackManifest;
use pcgen_engine::{CharacterDraft, Engine};
use pcgen_import::books::extension_loader::{mount_extension_pack, LoadedExtensionPack};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};

/// Convert an engine draft back into the `.pcg` compatibility type.
pub use pcgen_import::{draft_from_pcg, pcg_from_draft};

pub use api::apply_overrides;
pub use api::dto::*;

pub(crate) use security::{
    available_rule_profiles, ensure_confined_path, relativize_rule_path, resolve_rule_path,
    DEFAULT_RULE_PROFILE_REL,
};

/// Server configuration.
#[derive(Debug, Clone)]
pub struct WebConfig {
    /// Root directory used to resolve relative `.pcc` / `.pcg` / rule profile paths.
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
pub(crate) struct AppState {
    pub(crate) config: Arc<WebConfig>,
    pub(crate) repository: CharacterRepository,
    pub(crate) mutation_lock: Arc<tokio::sync::Mutex<()>>,
    /// Cache of compiled rule packs keyed by canonical rule-source path.
    pub(crate) pack_cache: Arc<rules::RuleStore>,
    /// Bounded one-time flash store for Post-Redirect-Get (`303 See Other`) notices.
    pub(crate) flash: Arc<flash::FlashStore>,
    /// Opt-in mounted external extension packs (empty by default for pure tabletop operation).
    pub(crate) mounted_extensions: Arc<RwLock<BTreeMap<ExtensionPackId, LoadedExtensionPack>>>,
}

impl AppState {
    pub(crate) fn mounted_extension_manifests(&self) -> Vec<ExtensionPackManifest> {
        let guard = self
            .mounted_extensions
            .read()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        guard.values().map(|ext| ext.manifest.clone()).collect()
    }

    pub(crate) fn mount_extension(&self, ext: LoadedExtensionPack) {
        let mut guard = self
            .mounted_extensions
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        guard.insert(ext.manifest.pack_id.clone(), ext);
    }

    pub(crate) fn unmount_extension(&self, pack_id: &str) -> bool {
        let mut guard = self
            .mounted_extensions
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        guard.remove(&ExtensionPackId::new(pack_id)).is_some()
    }

    pub(crate) fn engine_with_mounted_extensions(
        &self,
        base: Arc<Engine>,
    ) -> forms::FormResult<Arc<Engine>> {
        let mounted: Vec<LoadedExtensionPack> = {
            let guard = self
                .mounted_extensions
                .read()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            if guard.is_empty() {
                return Ok(base);
            }
            guard.values().cloned().collect()
        };
        let mut pack = base.pack().clone();
        for ext in &mounted {
            mount_extension_pack(&mut pack, ext)
                .map_err(|err| forms::FormError::rule_data(err.to_string()))?;
        }
        Ok(Arc::new(Engine::new(pack)))
    }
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

fn spawn_warmup_tasks(config: &WebConfig, pack_cache: &Arc<rules::RuleStore>) {
    let mut candidates = vec![
        config.data_root.join(DEFAULT_RULE_PROFILE_REL),
        config.cohort_root.join(DEFAULT_RULE_PROFILE_REL),
        config
            .data_root
            .join("data/35e/wizards_of_the_coast/rsrd/basics/_rsrd_basics.pcc"),
        config.data_root.join("data/_all_35e3e.pcc"),
    ];
    let mut seen = Vec::new();
    candidates.retain(|path| {
        let key = std::fs::canonicalize(path).unwrap_or_else(|_| path.clone());
        if seen.contains(&key) {
            false
        } else {
            seen.push(key);
            true
        }
    });
    for candidate in candidates {
        let store = pack_cache.clone();
        tokio::task::spawn_blocking(move || {
            if candidate.exists() {
                let _ = store.load(&candidate);
            }
        });
    }
}

fn asset_routes() -> Router<AppState> {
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
}

fn html_routes() -> Router<AppState> {
    Router::new()
        .route("/", get(character_page::page))
        .route("/undo", post(character_page::undo_form))
        .route("/redo", post(character_page::redo_form))
        .route(
            "/history/restore",
            post(character_page::restore_history_form),
        )
        .route("/workbench", get(workbench::page))
        .route("/editor", get(editor::page).post(editor::save))
        .route("/build", get(build_forms::page).post(build_forms::save))
        .route("/lens-diff", get(lens_diff_forms::page))
        .route(
            "/decisions",
            get(lens_build_forms::decisions_page).post(lens_build_forms::decisions_post),
        )
        .route(
            "/play-cards",
            get(lens_build_forms::play_cards_page).post(lens_build_forms::play_cards_post),
        )
        .route("/characters/{id}/export/tex", get(tex_export::export_tex))
        .route("/characters/{id}/export/pdf", get(tex_export::export_pdf))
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
}

fn api_routes() -> Router<AppState> {
    Router::new()
        .route("/api/health", get(api::health))
        .route("/api/curated", get(api::curated::curated))
        .route("/api/recalculate", post(api::curated::recalculate))
        .route(
            "/api/export",
            get(api::curated::export_download).post(api::curated::export),
        )
        .route("/api/pack-options", get(api::options::pack_options))
        .route(
            "/api/options/spells",
            get(api::options::spell_search_options),
        )
        .route(
            "/api/options/equipment",
            get(api::options::equipment_search_options),
        )
        .route(
            "/api/options/abilities",
            get(api::options::ability_search_options),
        )
        .route("/api/options/races", get(api::options::race_search_options))
        .route(
            "/api/options/templates",
            get(api::options::template_search_options),
        )
        .route("/api/preview", post(api::characters::preview_character))
        .route(
            "/api/characters",
            get(api::characters::characters).post(api::characters::create_character),
        )
        .route(
            "/api/characters/bundle",
            get(api::characters::export_bundle)
                .post(api::characters::import_bundle)
                .delete(api::characters::delete_bundle),
        )
        .route(
            "/api/characters/bundle/groups",
            get(api::characters::bundle_groups),
        )
        .route(
            "/api/characters/create",
            post(api::characters::create_character_from_request),
        )
        .route(
            "/api/characters/import-foundry",
            post(api::characters::import_foundry),
        )
        .route(
            "/api/characters/{id}",
            get(api::characters::character).delete(api::characters::delete_character),
        )
        .route(
            "/api/characters/{id}/magic",
            post(api::characters::magic_preview),
        )
        .route(
            "/api/characters/{id}/level-up",
            post(api::characters::level_up_character),
        )
        .route(
            "/api/characters/{id}/undo",
            post(api::characters::undo_character),
        )
        .route(
            "/api/characters/{id}/redo",
            post(api::characters::redo_character),
        )
        .route(
            "/api/characters/{id}/history",
            get(api::characters::character_history),
        )
        .route(
            "/api/characters/{id}/history/{index}/restore",
            post(api::characters::restore_character_version),
        )
}

fn build_router(config: WebConfig, warmup: bool) -> Router {
    let repository = CharacterRepository::new(config.characters_root.clone());
    let pack_cache = Arc::new(rules::RuleStore::default());
    if warmup {
        spawn_warmup_tasks(&config, &pack_cache);
    }
    let state = AppState {
        config: Arc::new(config),
        repository,
        mutation_lock: Arc::new(tokio::sync::Mutex::new(())),
        pack_cache,
        flash: Arc::new(flash::FlashStore::default()),
        mounted_extensions: Arc::new(RwLock::new(BTreeMap::new())),
    };
    asset_routes()
        .merge(html_routes())
        .merge(api_routes())
        .layer(axum::middleware::from_fn_with_state(
            state.clone(),
            security::local_csrf_and_host_guard,
        ))
        .with_state(state)
}

/// Persist an updated character envelope with build projection refreshed and a
/// revision recorded on the `.history/` undo stack.
pub(crate) fn save_with_history(
    repository: &CharacterRepository,
    envelope: &NativeSaveEnvelope,
) -> forms::FormResult<()> {
    let mut projected = envelope.clone();
    projected.character.refresh_build_projection()?;
    repository.save(&projected).map_err(forms::FormError::from)
}

pub(crate) fn cached_engine(state: &AppState, pcc_path: &Path) -> forms::FormResult<Arc<Engine>> {
    let confined = ensure_confined_path(&state.config, pcc_path.to_path_buf())?;
    let base = state.pack_cache.load(&confined)?;
    state.engine_with_mounted_extensions(base)
}

pub(crate) async fn load_rule_engine(
    state: &AppState,
    raw: String,
) -> forms::FormResult<(PathBuf, Arc<Engine>)> {
    let state = state.clone();
    tokio::task::spawn_blocking(move || {
        let resolved = resolve_rule_path(&state.config, &raw);
        let engine = cached_engine(&state, &resolved)?;
        Ok((resolved, engine))
    })
    .await
    .map_err(|error| forms::FormError::rule_data(format!("blocking task failed: {error}")))?
}

mod api;
mod ardent_forms;
mod bard_forms;
mod build_forms;
mod cases_forms;
mod character_context;
mod character_page;
mod class_play;
mod class_resource_forms;
mod combat_forms;
pub mod decision_forms;
mod defense_forms;
mod detection_cone_forms;
mod druid_forms;
mod editor;
mod editor_fields;
mod experience_forms;
mod fate_granted_forms;
mod favored_enemy_forms;
mod favored_spirits_forms;
mod feature_forms;
mod flash;
mod form_spec;
mod forms;
mod hexblade_forms;
mod hinder_forms;
mod incarnum_forms;
mod item_forms;
mod joker_forms;
mod knight_defense_forms;
mod lens_build_forms;
mod lens_diff_forms;
mod library;
mod loyal_death_forms;
mod martial_forms;
mod monk_forms;
mod mounted_forms;
mod native_powers_forms;
mod necromancy_forms;
mod non_vancian_forms;
mod ordinary_casting_forms;
mod painful_strike_forms;
mod paladin_detection_forms;
mod paladin_forms;
pub mod play_card_forms;
mod repose_forms;
mod rogue_forms;
mod rules;
mod samurai_forms;
mod scene_forms;
mod security;
mod sensory_ambush_forms;
mod shuriken_forms;
mod social_forms;
mod source_resource_forms;
mod spellbook_learning_forms;
mod spellcasting_forms;
mod spirit_blessing_forms;
mod spirit_detection_forms;
mod spirit_shaman_forms;
mod spirit_warding_forms;
mod sunder_forms;
mod tactical_forms;
mod tex_export;
mod tracking_forms;
mod ui;
mod weaken_heart_forms;
mod workbench;
