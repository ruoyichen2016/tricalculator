//! Shared page shell, ARIA landmarks, domain validity banners, history bar, and pagination primitives.
//! No rule calculations live here.

use super::form_spec::{DetailsSpec, FieldBuilder, FormSpec, SelectOption, SubmitSpec};
use super::forms::{FormError, NoticeBadge};
use axum::{
    http::StatusCode,
    response::{Html, IntoResponse, Response},
};
use pcgen_builder::CharacterVersion;
use pcgen_engine::snapshot::{DomainValidity, SnapshotDomain};
use pcgen_engine::CharacterSnapshot;
use std::fmt::Write;

pub(super) fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

pub(super) fn url(s: &str) -> String {
    s.bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
                (b as char).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect()
}

pub(super) fn id_query(id: &str) -> String {
    if id.is_empty() {
        String::new()
    } else {
        format!("?id={}", url(id))
    }
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Page {
    Workbench,
    Studio,
    LensDiff,
    Encounter,
    Library,
    Spellcasting,
    Cases,
    Secondary,
}

pub(super) fn start(
    page: Page,
    id: &str,
    title: &str,
    subtitle: &str,
    anchors: &[(&str, &str)],
) -> String {
    let id_suffix = id_query(id);
    let mut out = format!(
        r##"<!doctype html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>{} · Gladius</title><link rel="icon" type="image/svg+xml" href="/favicon.svg"><link rel="stylesheet" href="/assets/workbench.css"></head><body><a class="skip-link" href="#main-content">Skip to main content</a><header class="site-header"><a class="brand" href="/{}"><span class="brand-mark" aria-hidden="true">G</span> GLADIUS <small>Rules workbench</small></a><nav class="primary-nav" aria-label="Main navigation">"##,
        escape(title),
        id_suffix
    );
    for (kind, path, label) in [
        (Page::Workbench, "/", "Character"),
        (Page::Studio, "/build", "Build"),
        (Page::LensDiff, "/lens-diff", "Lens Diff"),
        (Page::Spellcasting, "/spellcasting", "Spellcasting"),
        (Page::Encounter, "/class-play", "Encounter"),
        (Page::Library, "/classes", "Rules"),
        (Page::Cases, "/cases", "Cases"),
    ] {
        let _ = write!(
            out,
            r#"<a href="{}{}" {}>{}</a>"#,
            path,
            id_suffix,
            if kind == page {
                r#"aria-current="page""#
            } else {
                ""
            },
            label
        );
    }
    let mode = match page {
        Page::Workbench => "PREVIEW & EXPLORE",
        Page::Studio => "BUILD & REFINE",
        Page::LensDiff => "COMPARE & AUDIT",
        Page::Encounter => "PLAY & RESOLVE",
        Page::Library => "READ & UNDERSTAND",
        Page::Spellcasting => "SELECT & CAST",
        Page::Cases => "CLAIMS & EVIDENCE",
        Page::Secondary => "SPECIALIZED STUDIO",
    };
    let _ = write!(
        out,
        r#"</nav></header><div class="page-wrap"><div class="page-heading"><div><p class="eyebrow">{}</p><h1>{}</h1><p class="lede">{}</p></div><span class="edition">D&amp;D <strong>3.5</strong><span>RAW rules</span></span></div>"#,
        escape(mode),
        escape(title),
        escape(subtitle)
    );
    if !anchors.is_empty() {
        out.push_str(r#"<nav class="section-nav" aria-label="On this page">"#);
        for (anchor, label) in anchors {
            let _ = write!(
                out,
                r##"<a href="#{}">{}</a>"##,
                escape(anchor),
                escape(label)
            );
        }
        out.push_str("</nav>");
    }
    out.push_str(r#"<main id="main-content" tabindex="-1">"#);
    out
}

pub(super) fn finish(out: &mut String, note: &str) {
    let _ = write!(
        out,
        r#"</main><footer><span>GLADIUS <span class="muted">/ Experimental rules studio</span></span><span>{}</span></footer></div></body></html>"#,
        escape(note)
    );
}

/// Render a single unified `DecisionStatus` badge pill HTML snippet.
pub(super) fn decision_badge_html(badge: NoticeBadge) -> String {
    format!(
        r#"<span class="decision {}">{}</span>"#,
        badge.css_class(),
        badge.label()
    )
}

pub(super) fn notice(out: &mut String, text: &str, error: bool) {
    notice_with_status(out, text, error, None);
}

pub(super) fn notice_with_status(
    out: &mut String,
    text: &str,
    error: bool,
    status: Option<pcgen_core::build::DecisionStatus>,
) {
    if text.is_empty() {
        return;
    }
    let badge = match status {
        Some(status) => NoticeBadge::from_decision_status(status, text),
        None => NoticeBadge::from_notice(text, error),
    };
    notice_with_badge(out, text, error, badge);
}

pub(super) fn notice_with_badge(out: &mut String, text: &str, error: bool, badge: NoticeBadge) {
    if text.is_empty() {
        return;
    }
    let heading = if error {
        "Action needs attention"
    } else if badge == NoticeBadge::Preview || text.starts_with("Preview only") {
        "Preview ready"
    } else {
        "Update recorded"
    };
    let _ = write!(
        out,
        r#"<section id="feedback" class="notice {}" role="{}" aria-live="polite" data-status="{}" data-outcome="{}"><strong>{}</strong> {}<p>{}</p></section>"#,
        if error { "error" } else { "result" },
        if error { "alert" } else { "status" },
        badge.css_class(),
        badge.category(),
        heading,
        decision_badge_html(badge),
        escape(text)
    );
}

pub(super) fn notice_form_error(out: &mut String, err: &FormError) {
    notice_with_badge(out, &err.to_string(), true, err.notice_badge());
}

pub(super) fn notice_flash(out: &mut String, flash: &super::flash::FlashEntry) {
    if flash.message.is_empty() {
        return;
    }
    let badge = flash
        .notice_badge
        .unwrap_or_else(|| match flash.decision_status {
            Some(status) => NoticeBadge::from_decision_status(status, &flash.message),
            None => NoticeBadge::from_notice(&flash.message, flash.is_error),
        });
    notice_with_badge(out, &flash.message, flash.is_error, badge);
}

pub(super) fn metric(out: &mut String, label: &str, value: &str, href: &str) {
    let _ = write!(
        out,
        r#"<a class="metric" href="{}"><span>{}</span><strong>{}</strong><span class="metric-link">View details →</span></a>"#,
        escape(href),
        escape(label),
        escape(value)
    );
}

pub(super) fn domain_label(domain: SnapshotDomain) -> &'static str {
    match domain {
        SnapshotDomain::CoreStats => "Core stats",
        SnapshotDomain::Combat => "Combat",
        SnapshotDomain::Skills => "Skills",
        SnapshotDomain::Spellcasting => "Spellcasting",
        SnapshotDomain::Psionics => "Psionics",
        SnapshotDomain::Companions => "Companions",
        SnapshotDomain::NonVancian => "Non-Vancian",
        SnapshotDomain::General => "General",
    }
}

pub(super) fn domain_warning_banner(
    out: &mut String,
    domain: SnapshotDomain,
    validity: &DomainValidity,
) {
    let DomainValidity::Unavailable { reasons } = validity else {
        return;
    };
    let _ = write!(
        out,
        r#"<div class="notice warning domain-alert" role="status" aria-live="polite" data-domain="{}"><strong>{} unavailable</strong>"#,
        domain.as_str(),
        domain_label(domain)
    );
    if !reasons.is_empty() {
        out.push_str("<ul>");
        for reason in reasons {
            let _ = write!(out, "<li>{}</li>", escape(reason));
        }
        out.push_str("</ul>");
    }
    out.push_str("</div>");
}

/// Render a scoped warning strip when `CoreStats` (or another domain) is healthy
/// while one or more isolated snapshot domains report diagnostics.
pub(super) fn partial_domain_summary(out: &mut String, snapshot: &CharacterSnapshot) {
    if snapshot.is_available() || !snapshot.any_domain_available() {
        return;
    }
    let degraded: Vec<_> = SnapshotDomain::ALL
        .iter()
        .copied()
        .filter_map(|domain| match snapshot.domain_validity(domain) {
            DomainValidity::Unavailable { reasons } => Some((domain, reasons)),
            DomainValidity::Available => None,
        })
        .collect();
    if degraded.is_empty() {
        return;
    }
    out.push_str(
        r#"<div class="notice warning domain-alert" role="status" aria-live="polite"><strong>Partial snapshot availability</strong><p>Healthy domains remain active below; scoped diagnostics affected:</p><ul>"#,
    );
    for (domain, reasons) in degraded {
        let _ = write!(
            out,
            "<li><strong>{}</strong>: {}</li>",
            domain_label(domain),
            escape(&reasons.join("; "))
        );
    }
    out.push_str("</ul></div>");
}

fn format_version_summary(version: &CharacterVersion) -> String {
    let s = &version.summary;
    if s.is_empty() {
        return "State snapshot".to_string();
    }
    let mut parts = Vec::new();
    if s.level_delta != 0 {
        parts.push(format!("level delta {:+}", s.level_delta));
    }
    if !s.classes_added.is_empty() {
        parts.push(format!("+classes: {}", s.classes_added.join(", ")));
    }
    if !s.classes_removed.is_empty() {
        parts.push(format!("-classes: {}", s.classes_removed.join(", ")));
    }
    if !s.abilities_added.is_empty() {
        parts.push(format!("+abilities: {}", s.abilities_added.len()));
    }
    if !s.abilities_removed.is_empty() {
        parts.push(format!("-abilities: {}", s.abilities_removed.len()));
    }
    if parts.is_empty() {
        "Draft update".to_string()
    } else {
        parts.join(" · ")
    }
}

/// Compact zero-JS Undo / Redo + History revision restore panel.
pub(super) fn history_bar(
    out: &mut String,
    state: &super::AppState,
    id: &str,
    return_to: &str,
    extra_hidden: &[(&str, &str)],
) {
    if id.is_empty() {
        return;
    }
    let undo_depth = state.repository.history_depth(id).unwrap_or(0);
    let redo_depth = state.repository.redo_depth(id).unwrap_or(0);
    let versions = state.repository.history(id).unwrap_or_default();

    out.push_str(r#"<section class="history-bar" aria-label="Character revision history">"#);
    FormSpec::plain(
        "/undo",
        vec![SubmitSpec::new(format!("Undo ({undo_depth})"))
            .class("btn-secondary")
            .disabled(undo_depth == 0)],
    )
    .class("history-inline-form")
    .hidden("id", id)
    .hidden("return_to", return_to)
    .hiddens(extra_hidden)
    .render_plain(out);

    FormSpec::plain(
        "/redo",
        vec![SubmitSpec::new(format!("Redo ({redo_depth})"))
            .class("btn-secondary")
            .disabled(redo_depth == 0)],
    )
    .class("history-inline-form")
    .hidden("id", id)
    .hidden("return_to", return_to)
    .hiddens(extra_hidden)
    .render_plain(out);

    let summary = format!("History ({} saved revisions)", versions.len());
    DetailsSpec::new(summary)
        .class("history-panel")
        .render(out, |out| {
            if versions.is_empty() {
                out.push_str(r#"<p class="muted">No prior revisions recorded yet. Edits saved from Build, Editor, Spellcasting, or Encounter are tracked here.</p>"#);
            } else {
                out.push_str(r#"<ol class="history-list">"#);
                for (pos, version) in versions.iter().enumerate() {
                    let restore_index = pos + 1;
                    let summary_text = format_version_summary(version);
                    let _ = write!(
                        out,
                        r#"<li class="history-row"><span><span class="badge">{} #{}</span> <strong>{}</strong> · Level {} · <span class="muted">{}</span></span>"#,
                        escape(&version.stack),
                        version.index,
                        escape(&version.name),
                        version.total_level,
                        escape(&summary_text),
                    );
                    FormSpec::plain(
                        "/history/restore",
                        vec![SubmitSpec::new("Restore").class("btn-secondary")],
                    )
                    .class("history-inline-form")
                    .hidden("id", id)
                    .hidden("index", restore_index.to_string())
                    .hidden("return_to", return_to)
                    .hiddens(extra_hidden)
                    .render_plain(out);
                    out.push_str("</li>");
                }
                out.push_str("</ol>");
            }
        });
    out.push_str("</section>");
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct PageWindow {
    pub page: usize,
    pub per_page: usize,
    pub total: usize,
    pub total_pages: usize,
    pub start: usize,
    pub end: usize,
}

pub(super) fn paginate(
    total: usize,
    requested_page: Option<usize>,
    requested_per_page: Option<usize>,
    default_per_page: usize,
) -> PageWindow {
    let per_page = requested_per_page.unwrap_or(default_per_page).clamp(1, 200);
    let total_pages = if total == 0 {
        1
    } else {
        total.div_ceil(per_page)
    };
    let page = requested_page.unwrap_or(1).clamp(1, total_pages);
    let start = (page - 1).saturating_mul(per_page).min(total);
    let end = start.saturating_add(per_page).min(total);
    PageWindow {
        page,
        per_page,
        total,
        total_pages,
        start,
        end,
    }
}

fn page_href(
    base_path: &str,
    fragment: &str,
    params: &[(&str, &str)],
    page: usize,
    per_page: usize,
) -> String {
    let mut parts = Vec::new();
    for &(k, v) in params {
        if !v.is_empty() {
            parts.push(format!("{}={}", url(k), url(v)));
        }
    }
    parts.push(format!("page={page}"));
    parts.push(format!("per_page={per_page}"));
    let suffix = if fragment.is_empty() {
        String::new()
    } else {
        format!("#{fragment}")
    };
    format!("{base_path}?{}{suffix}", parts.join("&amp;"))
}

pub(super) fn pagination_nav(
    out: &mut String,
    aria_label: &str,
    base_path: &str,
    fragment: &str,
    params: &[(&str, &str)],
    window: &PageWindow,
) {
    if window.total == 0 {
        return;
    }
    let showing_start = window.start + 1;
    let _ = write!(
        out,
        r#"<nav class="pagination" aria-label="{}"><span class="muted">Showing {}–{} of {} (page {} of {})</span><div class="pagination-links">"#,
        escape(aria_label),
        showing_start,
        window.end,
        window.total,
        window.page,
        window.total_pages,
    );
    if window.page > 1 {
        let prev = page_href(
            base_path,
            fragment,
            params,
            window.page - 1,
            window.per_page,
        );
        let _ = write!(out, r#"<a href="{prev}" rel="prev">← Previous</a>"#);
    }
    let _ = write!(
        out,
        r#"<span aria-current="page">Page {} / {}</span>"#,
        window.page, window.total_pages
    );
    if window.page < window.total_pages {
        let next = page_href(
            base_path,
            fragment,
            params,
            window.page + 1,
            window.per_page,
        );
        let _ = write!(out, r#"<a href="{next}" rel="next">Next →</a>"#);
    }
    out.push_str("</div></nav>");
}

pub(super) fn character_bar(
    out: &mut String,
    state: &super::AppState,
    action_path: &str,
    current_id: &str,
    hidden_fields: &[(&str, &str)],
    links: &[(&str, &str)],
) {
    out.push_str(r#"<section class="character-picker">"#);
    let mut options = vec![SelectOption::new("", "Choose a character")];
    if let Ok(items) = state.repository.list() {
        for item in items {
            let classes = if item.class_ids.is_empty() {
                String::new()
            } else {
                format!(" ({})", item.class_ids.join("/"))
            };
            let label = format!("{} · level {}{}", item.name, item.total_level, classes);
            options.push(SelectOption::new(&item.id, label).selected(item.id == current_id));
        }
    }
    let mut form = FormSpec::plain_get(action_path, "Open character");
    for &(k, v) in hidden_fields {
        if !v.is_empty() {
            form = form.hidden(k, v);
        }
    }
    form.select("Character", "id", options).render_plain(out);
    if !links.is_empty() {
        out.push_str(r#"<div class="context-links">"#);
        for (i, (href, label)) in links.iter().enumerate() {
            if i > 0 {
                out.push_str(r#"<span class="muted">·</span>"#);
            }
            let _ = write!(out, r#"<a href="{}">{}</a>"#, escape(href), escape(label));
        }
        out.push_str("</div>");
    }
    out.push_str("</section>");
}

/// Render a zero-JS expandable `<details>` `StatDAG` provenance breakdown for one or
/// more derived metrics (showing active components and suppressed same-type overrides).
pub(super) fn render_stat_provenance_details(
    out: &mut String,
    summary_label: &str,
    entries: &[&pcgen_engine::snapshot::StatProvenance],
) {
    if entries.is_empty() {
        return;
    }
    let _ = write!(
        out,
        r#"<details class="provenance-details"><summary>{}</summary><div class="provenance-body">"#,
        escape(summary_label)
    );
    for prov in entries {
        let _ = write!(
            out,
            r#"<div class="provenance-metric"><p class="provenance-formula"><code>{}</code></p><ul class="provenance-terms">"#,
            escape(&prov.format_formula())
        );
        for term in &prov.terms {
            let class = if term.suppressed {
                "provenance-term is-suppressed"
            } else {
                "provenance-term"
            };
            let val_str = if term.bonus_type == "Base" && term.value >= 10 {
                term.value.to_string()
            } else {
                format!("{:+}", term.value)
            };
            let status_note = if term.suppressed { " (suppressed)" } else { "" };
            let _ = write!(
                out,
                r#"<li class="{class}"><span class="prov-val">{}</span> <span class="prov-type">{}</span> <span class="prov-src muted">{}{}</span></li>"#,
                escape(&val_str),
                escape(&term.bonus_type),
                escape(&term.source),
                status_note
            );
        }
        out.push_str("</ul></div>");
    }
    out.push_str("</div></details>");
}

pub(super) fn error_page(page: Page, id: &str, title: &str, error: &str) -> String {
    let mut out = start(page, id, title, "Unable to complete request.", &[]);
    notice(&mut out, error, true);
    finish(&mut out, "Request interrupted");
    out
}

pub(super) async fn render_blocking<F>(
    page: Page,
    id: String,
    title: &'static str,
    f: F,
) -> Response
where
    F: FnOnce() -> String + Send + 'static,
{
    match tokio::task::spawn_blocking(f).await {
        Ok(html) => Html(html).into_response(),
        Err(error) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Html(error_page(
                page,
                &id,
                title,
                &format!("Blocking render task failed: {error}"),
            )),
        )
            .into_response(),
    }
}
