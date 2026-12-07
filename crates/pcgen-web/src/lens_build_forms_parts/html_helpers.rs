//! Shared zero-JS HTML formatting helpers for `lens_build_forms` submodules.

use crate::ui::escape;
use pcgen_core::coords::SlotPath;
use std::fmt::Write;

/// Render a muted line listing affected `SlotPath`s when non-empty.
pub(super) fn render_slot_paths_line(out: &mut String, label: &str, paths: &[SlotPath]) {
    if paths.is_empty() {
        return;
    }
    let joined: Vec<&str> = paths.iter().map(SlotPath::as_str).collect();
    let _ = write!(
        out,
        "<p class=\"muted\">{}: <code>{}</code></p>",
        label,
        escape(&joined.join(", "))
    );
}

/// Render a unified `SlotTree ⊗ Conflict` notice card for archetypes or alternate racial traits.
pub(super) fn render_slot_conflict_card(
    out: &mut String,
    css_class: &str,
    heading: &str,
    subject: &str,
    stack_expr: &str,
    noun: &str,
    collisions: &[(&SlotPath, &str, &[String])],
) {
    let _ = write!(
        out,
        r#"<div class="notice error {}" role="alert"><strong>{} ({}):</strong> {} <span>{}</span><ul>"#,
        css_class,
        heading,
        escape(subject),
        crate::ui::decision_badge_html(crate::forms::NoticeBadge::Rejected),
        escape(stack_expr),
    );
    for (path, reason, items) in collisions {
        let _ = write!(
            out,
            "<li>Collision at <code>{}</code>: {} — conflicting {}: <strong>{}</strong></li>",
            escape(path.as_str()),
            escape(reason),
            noun,
            escape(&items.join(", ")),
        );
    }
    out.push_str("</ul></div>");
}
