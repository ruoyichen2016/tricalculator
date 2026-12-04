//! Local HTTP security middleware (Host / Origin / CSRF) and confined path resolution.

use crate::api::api_error;
use crate::{AppState, WebConfig};
use axum::extract::State;
use axum::http::StatusCode;
use std::path::{Path, PathBuf};

pub(crate) const DEFAULT_RULE_PROFILE_REL: &str = "data/profiles/wotc_official.toml";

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
pub(crate) async fn local_csrf_and_host_guard(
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
pub(crate) fn confine_curated_path(config: &WebConfig, raw: &str) -> Option<(PathBuf, String)> {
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

pub(crate) fn resolve_path(root: &Path, value: &str) -> PathBuf {
    let path = Path::new(value);
    if path.is_absolute() {
        path.to_path_buf()
    } else {
        root.join(path)
    }
}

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
