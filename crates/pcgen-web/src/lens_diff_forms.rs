//! Zero-JS `FormSpec` UI and HTTP route for live cross-lens comparison (`/lens-diff`).
//!
//! Evaluates a saved character across multiple [`RuleLens`] projections (`3.5e`,
//! `PF1 Core`, `PF1 Unchained`, optional `3.0e`, and any mounted custom lenses)
//! without mutating the character save, rendering a side-by-side comparison matrix
//! with highlighted delta cells and unified `DecisionStatus` badges.

use crate::form_spec::{FieldBuilder, FormSpec, SectionSpec, SelectOption};
use crate::forms::{FormError, FormResult, NoticeBadge};
use crate::ui::{self, escape, url, Page};
use crate::{character_context, AppState};
use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::response::{Html, IntoResponse, Response};
use pcgen_core::coords::LensId;
use pcgen_core::rule_lens::RuleLens;
use pcgen_core::CompiledRulePack;
use pcgen_tex::lens_diff::{
    compare_draft_across_lenses, lens_display_label, LensDiffReport, LensDiffRow,
};
use std::fmt::Write;

const CORE_LENS_CHOICES: &[(&str, &str)] = &[
    ("dnd35", "D&D 3.5e"),
    ("pf1_core", "PF1 Core"),
    ("pf1_unchained", "PF1 Unchained"),
    ("dnd30", "D&D 3.0e"),
];

const DEFAULT_SELECTED_LENSES: &[&str] = &["dnd35", "pf1_core", "pf1_unchained"];

struct LensDiffParams {
    id: String,
    requested_lenses: Vec<String>,
    only_changes: bool,
}

impl LensDiffParams {
    fn from_pairs(pairs: &[(String, String)]) -> Self {
        let mut id = String::new();
        let mut submitted = false;
        let mut requested_lenses = Vec::new();
        let mut only_changes = false;

        for (key, value) in pairs {
            match key.as_str() {
                "id" => id = value.trim().to_string(),
                "submitted" => submitted = !value.trim().is_empty() && value.trim() != "0",
                "lens" => {
                    let trimmed = value.trim();
                    if !trimmed.is_empty() && !requested_lenses.iter().any(|x| x == trimmed) {
                        requested_lenses.push(trimmed.to_string());
                    }
                }
                "lenses" => {
                    for part in value.split(',') {
                        let trimmed = part.trim();
                        if !trimmed.is_empty() && !requested_lenses.iter().any(|x| x == trimmed) {
                            requested_lenses.push(trimmed.to_string());
                        }
                    }
                }
                "only_changes" => {
                    let lower = value.trim().to_ascii_lowercase();
                    only_changes = matches!(lower.as_str(), "1" | "true" | "on" | "yes");
                }
                _ => {}
            }
        }

        if !submitted && requested_lenses.is_empty() {
            requested_lenses = DEFAULT_SELECTED_LENSES
                .iter()
                .map(|s| (*s).to_string())
                .collect();
        }

        Self {
            id,
            requested_lenses,
            only_changes,
        }
    }
}

/// `GET /lens-diff`: Zero-JS side-by-side RuleLens comparison view.
pub(crate) async fn page(
    State(state): State<AppState>,
    Query(pairs): Query<Vec<(String, String)>>,
) -> Response {
    let params = LensDiffParams::from_pairs(&pairs);
    let err_id = params.id.clone();
    let task_state = state.clone();
    let result = tokio::task::spawn_blocking(move || render_lens_diff_page(&task_state, &params))
        .await
        .map_err(|err| FormError::rule_data(format!("blocking task failed: {err}")));

    match result {
        Ok(Ok(html)) => Html(html).into_response(),
        Ok(Err(err)) => {
            let status = match err {
                FormError::NotFound(_) => StatusCode::NOT_FOUND,
                FormError::InvalidField(_) => StatusCode::BAD_REQUEST,
                _ => StatusCode::INTERNAL_SERVER_ERROR,
            };
            let html = ui::error_page(Page::LensDiff, &err_id, "Lens Diff", &err.to_string());
            (status, Html(html)).into_response()
        }
        Err(err) => {
            let html = ui::error_page(Page::LensDiff, &err_id, "Lens Diff", &err.to_string());
            (StatusCode::INTERNAL_SERVER_ERROR, Html(html)).into_response()
        }
    }
}

fn render_lens_diff_page(state: &AppState, params: &LensDiffParams) -> FormResult<String> {
    let summaries = state.repository.list()?;
    let target_id = if !params.id.trim().is_empty() {
        params.id.trim().to_string()
    } else if let Some(first) = summaries.first() {
        first.id.clone()
    } else {
        return Ok(render_empty_characters_page());
    };

    let (envelope, engine) = character_context::load(state, &target_id)?;
    let pack = engine.pack();
    let draft = &envelope.character;
    let available_lenses = collect_available_lens_options(pack);

    let mut notice_msg: Option<(String, bool, NoticeBadge)> = None;
    let effective_ids: Vec<String> = if params.requested_lenses.is_empty() {
        notice_msg = Some((
            "Select at least one RuleLens to compare; showing default 3.5e / PF1 Core / PF1 Unchained."
                .to_string(),
            true,
            NoticeBadge::InvalidInput,
        ));
        DEFAULT_SELECTED_LENSES
            .iter()
            .map(|s| (*s).to_string())
            .collect()
    } else {
        params.requested_lenses.clone()
    };

    let mut resolved_lenses = Vec::new();
    let mut unknown_ids = Vec::new();
    for id in &effective_ids {
        if let Some(lens) = resolve_lens_by_id(pack, id) {
            if !resolved_lenses.iter().any(|l: &RuleLens| l.id == lens.id) {
                resolved_lenses.push(lens);
            }
        } else {
            unknown_ids.push(id.clone());
        }
    }
    if !unknown_ids.is_empty() {
        notice_msg = Some((
            format!(
                "Ignored unknown RuleLens id(s): {}.",
                unknown_ids.join(", ")
            ),
            true,
            NoticeBadge::InvalidInput,
        ));
    }
    if resolved_lenses.is_empty() {
        resolved_lenses = vec![
            RuleLens::dnd35(),
            RuleLens::pf1_core(),
            RuleLens::pf1_unchained(),
        ];
    }

    let report = compare_draft_across_lenses(pack, draft, &resolved_lenses)?;

    let mut out = ui::start(
        Page::LensDiff,
        &target_id,
        &format!("Lens Diff · {}", draft.name),
        "Live side-by-side evaluation of the same character across D&D 3.5e, PF1 Core, PF1 Unchained, and mounted lenses without mutating the save.",
        &[
            ("selector", "Lenses & Filter"),
            ("summary", "Overview"),
            ("matrix", "Core Matrix"),
            ("skills", "Projected Skills"),
        ],
    );

    if let Some((text, is_err, badge)) = notice_msg {
        ui::notice_with_badge(&mut out, &text, is_err, badge);
    }

    render_selector_section(
        &mut out,
        &summaries,
        &target_id,
        &available_lenses,
        &resolved_lenses,
        params.only_changes,
    );
    render_summary_section(&mut out, &target_id, &report, params.only_changes);
    render_matrix_section(
        &mut out,
        "matrix",
        "Core Mechanics Comparison",
        &report,
        &report.rows,
        params.only_changes,
    );
    render_matrix_section(
        &mut out,
        "skills",
        "FacetMask Projected Skills",
        &report,
        &report.skill_rows,
        params.only_changes,
    );

    ui::finish(
        &mut out,
        "Read-only cross-lens projection · Zero character save mutations",
    );
    Ok(out)
}

fn render_empty_characters_page() -> String {
    let mut out = ui::start(
        Page::LensDiff,
        "",
        "Lens Diff",
        "Compare one character side by side across multiple RuleLenses.",
        &[],
    );
    ui::notice_with_badge(
        &mut out,
        "No saved characters found. Create a character first to compare across rule lenses.",
        false,
        NoticeBadge::MissingEvidence,
    );
    let _ = write!(
        out,
        r#"<p class="context-links"><a href="/build">Open Build Studio</a> · <a href="/">Character Directory</a></p>"#
    );
    ui::finish(&mut out, "Gladius Lens Diff");
    out
}

fn collect_available_lens_options(pack: &CompiledRulePack) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = CORE_LENS_CHOICES
        .iter()
        .map(|&(id, label)| (id.to_string(), label.to_string()))
        .collect();
    for (id, lens) in &pack.rule_lenses {
        let key = id.as_str();
        if !out.iter().any(|(existing, _)| existing == key) {
            out.push((key.to_string(), lens_display_label(lens)));
        }
    }
    out
}

fn resolve_lens_by_id(pack: &CompiledRulePack, raw_id: &str) -> Option<RuleLens> {
    let id = LensId::new(raw_id);
    if let Some(found) = pack.rule_lenses.get(&id) {
        return Some(found.clone());
    }
    match raw_id.to_ascii_lowercase().as_str() {
        "dnd30" => Some(RuleLens::dnd30()),
        "dnd35" => Some(RuleLens::dnd35()),
        "pf1_core" => Some(RuleLens::pf1_core()),
        "pf1_unchained" => Some(RuleLens::pf1_unchained()),
        _ => None,
    }
}

fn render_selector_section(
    out: &mut String,
    summaries: &[pcgen_builder::CharacterSummary],
    target_id: &str,
    available_lenses: &[(String, String)],
    selected_lenses: &[RuleLens],
    only_changes: bool,
) {
    let char_options: Vec<SelectOption> = summaries
        .iter()
        .map(|s| {
            SelectOption::new(&s.id, format!("{} ({})", s.name, s.id)).selected(s.id == target_id)
        })
        .collect();

    SectionSpec::new("selector", "Select Character & RuleLenses").render(out, |out| {
        let mut form = FormSpec::plain_get("/lens-diff", "Compare lenses")
            .class("lens-diff-controls")
            .hidden("submitted", "1");

        if !char_options.is_empty() {
            form = form.select("Character", "id", char_options);
        } else {
            form = form.hidden("id", target_id);
        }

        form = form.fieldset("RuleLenses to compare", |mut group| {
            for (lens_id, label) in available_lenses {
                let checked = selected_lenses
                    .iter()
                    .any(|lens| lens.id.as_str() == lens_id);
                group = group.check_value(label.clone(), "lens", lens_id.clone(), checked);
            }
            group
        });

        form = form.checked("Only show differences", "only_changes", only_changes);
        form.render_plain(out);
    });
}

fn render_summary_section(
    out: &mut String,
    target_id: &str,
    report: &LensDiffReport,
    only_changes: bool,
) {
    let badge = if report.changed_count > 0 {
        NoticeBadge::Preview
    } else {
        NoticeBadge::Applied
    };
    let delta_text = if report.changed_count == 1 {
        "1 difference detected".to_string()
    } else {
        format!("{} differences detected", report.changed_count)
    };
    let filter_label = if only_changes {
        "Filter: differences only"
    } else {
        "Filter: all metrics"
    };
    let encoded_id = url(target_id);

    SectionSpec::new("summary", "Comparison Overview").render(out, |out| {
        let _ = write!(
            out,
            r#"<div class="lens-diff-summary"><div class="lens-diff-badges">{}<span class="lens-diff-badge {}">{}</span><span class="badge">{}</span></div><p class="context-links"><a href="/?id={}">Character Sheet</a> · <a href="/build?id={}">Build &amp; Lenses</a> · <a href="/characters/{}/export/pdf">Export PDF</a></p></div>"#,
            ui::decision_badge_html(badge),
            if report.changed_count > 0 {
                "is-changed"
            } else {
                "is-same"
            },
            escape(&delta_text),
            escape(filter_label),
            encoded_id,
            encoded_id,
            encoded_id,
        );

        out.push_str(r#"<div class="lens-diff-kpis">"#);
        for col in &report.columns {
            let maneuver = match col.cmd {
                Some(cmd) => format!("CMB {:+} / CMD {cmd}", col.cmb_or_grapple),
                None => format!("Grapple {:+}", col.cmb_or_grapple),
            };
            let _ = write!(
                out,
                r#"<article class="lens-diff-kpi"><h3>{} <code>{}</code></h3><p><strong>HP {}</strong> · BAB {:+} · AC {} · Feats {}</p><p class="muted">Saves F{:+}/R{:+}/W{:+} · {} · Cut: {} ({})</p></article>"#,
                escape(&col.label),
                escape(&col.lens_id),
                col.hp,
                col.bab,
                col.ac,
                col.feat_slot_count,
                col.fort,
                col.ref_save,
                col.will,
                escape(&maneuver),
                escape(&col.skill_cut_id),
                col.projected_skill_count,
            );
        }
        out.push_str("</div>");
    });
}

fn render_matrix_section(
    out: &mut String,
    section_id: &str,
    title: &str,
    report: &LensDiffReport,
    rows: &[LensDiffRow],
    only_changes: bool,
) {
    let visible: Vec<&LensDiffRow> = rows
        .iter()
        .filter(|row| !only_changes || row.changed)
        .collect();

    SectionSpec::new(section_id, title).render(out, |out| {
        if visible.is_empty() {
            out.push_str(
                r#"<p class="empty-state">No differences in this section across the selected RuleLenses.</p>"#,
            );
            return;
        }
        out.push_str(r#"<div class="lens-diff-scroll"><table class="lens-diff-table"><thead><tr><th scope="col">Category</th><th scope="col">Metric</th><th scope="col">Delta</th>"#);
        for col in &report.columns {
            let _ = write!(
                out,
                r#"<th scope="col">{}<br><small>{}</small></th>"#,
                escape(&col.label),
                escape(&col.lens_id)
            );
        }
        out.push_str("</tr></thead><tbody>");

        for row in visible {
            let row_class = if row.changed {
                "lens-diff-row is-changed"
            } else {
                "lens-diff-row"
            };
            let status_html = if row.changed {
                r#"<span class="decision NeedsRuling lens-diff-pill">Δ Changed</span>"#
            } else {
                r#"<span class="decision Satisfied lens-diff-pill">Match</span>"#
            };
            let _ = write!(
                out,
                r#"<tr class="{row_class}"><td>{}</td><th scope="row">{}</th><td>{status_html}</td>"#,
                escape(&row.category),
                escape(&row.metric),
            );
            let baseline = row.values.first().map(String::as_str);
            for (idx, value) in row.values.iter().enumerate() {
                let cell_class = if row.changed && idx > 0 && Some(value.as_str()) != baseline {
                    "lens-diff-cell is-delta"
                } else if row.changed {
                    "lens-diff-cell is-baseline-diff"
                } else {
                    "lens-diff-cell"
                };
                let _ = write!(out, r#"<td class="{cell_class}">{}</td>"#, escape(value));
            }
            out.push_str("</tr>");
        }
        out.push_str("</tbody></table></div>");
    });
}
