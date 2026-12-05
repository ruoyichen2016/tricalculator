//! Server-rendered LuaLaTeX `.tex` and sandboxed `.pdf` character sheet export routes.
//!
//! - `GET /characters/{id}/export/tex?theme=neo-arcane|ink-saver`
//! - `GET /characters/{id}/export/pdf?theme=neo-arcane|ink-saver`
//!
//! Honors `SnapshotDomain` suppression parity (including fail-closed missing-extension
//! quarantine) and offloads rendering and LuaLaTeX synthesis onto `spawn_blocking`.

use crate::api::api_error;
use crate::security::resolve_rule_path;
use crate::{cached_engine, AppState};
use axum::extract::{Path as AxumPath, Query, State};
use axum::http::{header, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use pcgen_builder::{evaluate_extension_quarantine, BuilderError, DomainQuarantineStatus};
use pcgen_core::rule_lens::RuleLens;
use pcgen_engine::CharacterSnapshot;
use pcgen_tex::{
    compile_sheet_pdf_with_extras, render_sheet_with_extras, CompileConfig, SheetExtras,
    SheetTheme, TexExportConfig,
};
use serde::Deserialize;

#[derive(Debug, Default, Deserialize)]
pub(crate) struct TexExportQuery {
    #[serde(default)]
    pub theme: Option<String>,
    #[serde(default)]
    pub chronicle: Option<bool>,
}

fn parse_theme(raw: Option<&str>) -> Result<SheetTheme, (StatusCode, String)> {
    match raw.map(str::trim).filter(|s| !s.is_empty()) {
        None => Ok(SheetTheme::NeoArcane),
        Some(value) if value.eq_ignore_ascii_case("neo-arcane") => Ok(SheetTheme::NeoArcane),
        Some(value) if value.eq_ignore_ascii_case("ink-saver") => Ok(SheetTheme::InkSaver),
        Some(other) => Err((
            StatusCode::BAD_REQUEST,
            format!("unsupported theme `{other}` (expected `neo-arcane` or `ink-saver`)"),
        )),
    }
}

fn safe_filename_stem(id: &str) -> String {
    let clean: String = id
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
        .collect();
    if clean.is_empty() {
        "character".to_string()
    } else {
        clean
    }
}

struct PreparedTexInput {
    snapshot: CharacterSnapshot,
    lens: RuleLens,
    extras: SheetExtras,
    config: TexExportConfig,
}

fn prepare_tex_input(
    state: &AppState,
    id: &str,
    query: &TexExportQuery,
) -> Result<PreparedTexInput, (StatusCode, String)> {
    let theme = parse_theme(query.theme.as_deref())?;
    let include_chronicle = query.chronicle.unwrap_or(true);

    let envelope = state.repository.load(id).map_err(|err| match err {
        BuilderError::NotFound(_) => (StatusCode::NOT_FOUND, format!("character not found: {id}")),
        other => (StatusCode::BAD_REQUEST, other.to_string()),
    })?;

    let pcc_raw = envelope
        .pcc
        .as_deref()
        .unwrap_or(crate::DEFAULT_RULE_PROFILE_REL);
    let pcc_path = resolve_rule_path(&state.config, pcc_raw);
    let engine = cached_engine(state, &pcc_path).map_err(|e| (StatusCode::BAD_REQUEST, e))?;

    let mut snapshot = engine.evaluate(&envelope.character);
    let mounted = state.mounted_extension_manifests();
    let (_, _, domain_status) = evaluate_extension_quarantine(&envelope, &mounted);
    for (domain, status) in domain_status {
        if let DomainQuarantineStatus::Suppressed { reasons } = status {
            for reason in reasons {
                snapshot.record_diagnostic(domain, reason);
            }
        }
    }

    let lens = engine.effective_rule_lens(&envelope.character);
    let extras = SheetExtras {
        weapons: snapshot.multi_modal_weapons.clone(),
        skill_cut: engine.effective_cut_spec(&envelope.character).cloned(),
        build_history: envelope.character.build_history.clone(),
        ..SheetExtras::default()
    };

    Ok(PreparedTexInput {
        snapshot,
        lens,
        extras,
        config: TexExportConfig {
            theme,
            include_chronicle,
        },
    })
}

/// `GET /characters/{id}/export/tex?theme=neo-arcane|ink-saver`
pub(crate) async fn export_tex(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
    Query(query): Query<TexExportQuery>,
) -> Response {
    let stem = safe_filename_stem(&id);
    let joined = tokio::task::spawn_blocking(move || {
        let prepared = prepare_tex_input(&state, &id, &query)?;
        let doc = render_sheet_with_extras(
            &prepared.snapshot,
            &prepared.lens,
            &prepared.config,
            &prepared.extras,
        )
        .map_err(|err| (StatusCode::UNPROCESSABLE_ENTITY, err.to_string()))?;
        Ok::<_, (StatusCode, String)>((doc.theme, doc.source))
    })
    .await;

    match joined {
        Ok(Ok((theme, source))) => {
            let mut resp = (StatusCode::OK, source).into_response();
            let headers = resp.headers_mut();
            headers.insert(
                header::CONTENT_TYPE,
                HeaderValue::from_static("application/x-tex; charset=utf-8"),
            );
            if let Ok(disp) = HeaderValue::from_str(&format!("attachment; filename=\"{stem}.tex\""))
            {
                headers.insert(header::CONTENT_DISPOSITION, disp);
            }
            if let Ok(theme_hdr) = HeaderValue::from_str(theme.as_str()) {
                headers.insert("x-gladius-theme", theme_hdr);
            }
            resp
        }
        Ok(Err((status, msg))) => api_error(status, msg),
        Err(err) => api_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("blocking task failed: {err}"),
        ),
    }
}

/// `GET /characters/{id}/export/pdf?theme=neo-arcane|ink-saver`
pub(crate) async fn export_pdf(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
    Query(query): Query<TexExportQuery>,
) -> Response {
    let stem = safe_filename_stem(&id);
    let joined = tokio::task::spawn_blocking(move || {
        let prepared = prepare_tex_input(&state, &id, &query)?;
        let compiled = compile_sheet_pdf_with_extras(
            &prepared.snapshot,
            &prepared.lens,
            &prepared.config,
            &prepared.extras,
            &CompileConfig::default(),
        )
        .map_err(|err| (StatusCode::UNPROCESSABLE_ENTITY, err.to_string()))?;
        Ok::<_, (StatusCode, String)>(compiled)
    })
    .await;

    match joined {
        Ok(Ok(compiled)) => {
            let mut resp = (StatusCode::OK, compiled.bytes).into_response();
            let headers = resp.headers_mut();
            headers.insert(
                header::CONTENT_TYPE,
                HeaderValue::from_static("application/pdf"),
            );
            if let Ok(disp) = HeaderValue::from_str(&format!("attachment; filename=\"{stem}.pdf\""))
            {
                headers.insert(header::CONTENT_DISPOSITION, disp);
            }
            if let Ok(theme_hdr) = HeaderValue::from_str(compiled.theme.as_str()) {
                headers.insert("x-gladius-theme", theme_hdr);
            }
            if let Ok(hash_hdr) = HeaderValue::from_str(&compiled.sha256_hex) {
                headers.insert("x-gladius-pdf-sha256", hash_hdr);
            }
            resp
        }
        Ok(Err((status, msg))) => api_error(status, msg),
        Err(err) => api_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("blocking task failed: {err}"),
        ),
    }
}
