//! Generic zero-JS `FormSpec` decision binding forms for character creation,
//! daily rest rebinding (Shaman *Wandering Spirit/Hex*), and encounter-timed choices.
//!
//! Zero JavaScript is emitted; every dynamic attribute and text node is strictly
//! HTML-escaped via [`crate::ui::escape`] and [`crate::form_spec`].

use crate::form_spec::{FieldBuilder, FieldSpec, FormSpec, SelectOption, SubmitSpec};
use crate::ui::escape;
use pcgen_core::mechanisms::{DecisionSlotSpec, RebindCadence};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;

/// Target endpoint and form envelope metadata for rendering generic decision forms.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecisionFormTarget {
    pub action_url: String,
    pub character_id: String,
    pub revision: u64,
    pub op: String,
}

impl DecisionFormTarget {
    pub fn new(
        action_url: impl Into<String>,
        character_id: impl Into<String>,
        revision: u64,
        op: impl Into<String>,
    ) -> Self {
        Self {
            action_url: action_url.into(),
            character_id: character_id.into(),
            revision,
            op: op.into(),
        }
    }
}

fn cadence_css_class(cadence: RebindCadence) -> &'static str {
    match cadence {
        RebindCadence::BuildPermanent => "cadence-build",
        RebindCadence::DailyRest => "cadence-daily",
        RebindCadence::EncounterTimed => "cadence-encounter",
    }
}

fn collect_excluded_values(
    slot: &DecisionSlotSpec,
    all_bindings: &BTreeMap<String, Vec<String>>,
) -> BTreeSet<String> {
    let mut excluded = BTreeSet::new();
    for other_slot_id in &slot.distinct_from {
        if let Some(bound) = all_bindings.get(other_slot_id) {
            for value in bound {
                if !value.is_empty() {
                    excluded.insert(value.clone());
                }
            }
        }
    }
    excluded
}

/// Build a zero-JS [`FormSpec`] for a single [`DecisionSlotSpec`].
pub(crate) fn build_decision_slot_form_spec(
    target: &DecisionFormTarget,
    slot: &DecisionSlotSpec,
    all_bindings: &BTreeMap<String, Vec<String>>,
) -> FormSpec {
    let current = all_bindings
        .get(&slot.slot_id)
        .map(Vec::as_slice)
        .unwrap_or(&[]);
    let excluded = collect_excluded_values(slot, all_bindings);
    let slot_count = slot.count.max(1) as usize;

    let mut form = FormSpec::with_submits(&target.op, vec![SubmitSpec::new("Save binding")])
        .action(&target.action_url)
        .class("decision-slot-form")
        .hidden("slot_id", &slot.slot_id)
        .hidden("cadence", slot.cadence.label());

    if !slot.prompt.is_empty() {
        form = form.note(&slot.prompt);
    }
    if !slot.distinct_from.is_empty() {
        form = form.paragraph(format!(
            "Must remain distinct from: {}",
            slot.distinct_from.join(", ")
        ));
    }

    for idx in 0..slot_count {
        let selected_value = current.get(idx).map(String::as_str);
        let mut options = Vec::new();
        if slot.allow_unbound_no_op {
            options.push(
                SelectOption::new("", "(Unbound — no effect)")
                    .selected(selected_value.is_none_or(str::is_empty)),
            );
        } else {
            options.push(
                SelectOption::new("", "Select an option...")
                    .selected(selected_value.is_none_or(str::is_empty)),
            );
        }

        for item in &slot.options {
            if excluded.contains(&item.value) && selected_value != Some(item.value.as_str()) {
                continue;
            }
            let display_label = if item.summary.is_empty() {
                item.label.clone()
            } else {
                format!("{} — {}", item.label, item.summary)
            };
            options.push(
                SelectOption::new(&item.value, display_label)
                    .selected(selected_value == Some(item.value.as_str())),
            );
        }

        let field_name = if slot_count == 1 {
            format!("decision_{}", slot.slot_id)
        } else {
            format!("decision_{}_{idx}", slot.slot_id)
        };
        let field_label = if slot_count == 1 {
            slot.label.clone()
        } else {
            format!("{} #{}", slot.label, idx + 1)
        };
        form = form.field(FieldSpec::Select {
            label: field_label,
            name: field_name,
            options,
            required: !slot.allow_unbound_no_op,
        });
    }

    form
}

/// Render a single [`DecisionSlotSpec`] card as pure, XSS-escaped zero-JS semantic HTML.
pub fn render_decision_slot_card(
    out: &mut String,
    target: &DecisionFormTarget,
    slot: &DecisionSlotSpec,
    all_bindings: &BTreeMap<String, Vec<String>>,
) {
    let immutability_badge = if slot.cadence == RebindCadence::BuildPermanent {
        r#"<span class="badge cadence-immutable">Immutable on Daily Rest</span>"#
    } else {
        ""
    };
    let _ = write!(
        out,
        r#"<article class="decision-slot-card {}" data-slot-id="{}"><header><h3>{}</h3><span class="badge">{}</span>{}</header>"#,
        cadence_css_class(slot.cadence),
        escape(&slot.slot_id),
        escape(&slot.label),
        escape(slot.cadence.label()),
        immutability_badge,
    );
    let spec = build_decision_slot_form_spec(target, slot, all_bindings);
    spec.render(out, &target.character_id, target.revision);
    out.push_str("</article>");
}

/// Render a dedicated zero-JS Daily Rest rebind & daily reset panel (e.g. Shaman
/// *Wandering Spirit* and *Wandering Hex*) while visibly preserving `BuildPermanent`
/// immutability.
pub fn render_daily_rest_rebind_panel(
    out: &mut String,
    target: &DecisionFormTarget,
    daily_slots: &[DecisionSlotSpec],
    all_bindings: &BTreeMap<String, Vec<String>>,
    permanent_slot_ids: &[String],
) {
    out.push_str(
        r#"<section id="daily-rest-rebind" class="decision-panel daily-rest-panel"><h2>Daily Rest Rebind (Wandering Spirit &amp; Wandering Hex)</h2>"#,
    );
    if !permanent_slot_ids.is_empty() {
        let escaped_list: Vec<String> = permanent_slot_ids
            .iter()
            .map(|id| format!("<code>{}</code>", escape(id)))
            .collect();
        let _ = write!(
            out,
            r#"<p class="muted permanent-guard"><strong>BuildPermanent (immutable on Daily Rest):</strong> {}</p>"#,
            escaped_list.join(", "),
        );
    }

    let rebind_target = DecisionFormTarget::new(
        &target.action_url,
        &target.character_id,
        target.revision,
        "daily_rebind",
    );
    if daily_slots.is_empty() {
        out.push_str(r#"<p class="empty-state">No DailyRest slots active on this character.</p>"#);
    } else {
        for slot in daily_slots {
            if slot.cadence != RebindCadence::DailyRest {
                continue;
            }
            let _ = write!(
                out,
                r#"<article class="decision-slot-card cadence-daily" data-slot-id="{}"><header><h3>{}</h3><span class="badge">{}</span></header>"#,
                escape(&slot.slot_id),
                escape(&slot.label),
                escape(slot.cadence.label()),
            );
            let mut spec = build_decision_slot_form_spec(&rebind_target, slot, all_bindings);
            spec.submits = vec![SubmitSpec::new(format!(
                "Rebind {} at Daily Rest",
                slot.label
            ))];
            spec.render(out, &target.character_id, target.revision);
            out.push_str("</article>");
        }
    }

    FormSpec::new("daily_reset", "Perform Daily Rest Reset")
        .action(&target.action_url)
        .class("daily-reset-form")
        .note("Clears DailyRest slots and daily encounter locks; BuildPermanent slots remain untouched.")
        .render(out, &target.character_id, target.revision);
    out.push_str("</section>");
}

/// Render a complete section of generic [`DecisionSlotSpec`] binding cards.
pub fn render_decision_panel(
    out: &mut String,
    section_id: &str,
    heading: &str,
    target: &DecisionFormTarget,
    slots: &[DecisionSlotSpec],
    all_bindings: &BTreeMap<String, Vec<String>>,
) {
    let _ = write!(
        out,
        r#"<section id="{}" class="decision-panel"><h2>{}</h2>"#,
        escape(section_id),
        escape(heading),
    );
    if slots.is_empty() {
        out.push_str(r#"<p class="empty-state">No configurable decision slots.</p>"#);
    } else {
        for slot in slots {
            render_decision_slot_card(out, target, slot, all_bindings);
        }
    }
    out.push_str("</section>");
}

#[cfg(test)]
mod tests {
    use super::*;
    use pcgen_core::mechanisms::ChoiceItem;

    #[test]
    fn renders_daily_rest_distinct_from_and_allow_unbound_no_op_without_js() {
        let mut slot = DecisionSlotSpec::new(
            "wandering_spirit",
            "Wandering Spirit",
            RebindCadence::DailyRest,
            1,
        );
        slot.prompt = "Rebind after daily meditation.".to_string();
        slot.distinct_from.push("primary_spirit".to_string());
        slot.allow_unbound_no_op = true;
        slot.options = vec![
            ChoiceItem::new("life", "Life").with_summary("Channel Positive Energy"),
            ChoiceItem::new("lore", "Lore").with_summary("Arcane Enlightenment"),
            ChoiceItem::new("battle", "Battle").with_summary("Battle Master"),
        ];

        let bindings = BTreeMap::from([
            ("primary_spirit".to_string(), vec!["life".to_string()]),
            ("wandering_spirit".to_string(), vec!["lore".to_string()]),
        ]);
        let target = DecisionFormTarget::new("/build", "shaman_1", 3, "bind_decision");

        let mut html = String::new();
        render_decision_panel(
            &mut html,
            "decisions",
            "Class Decisions",
            &target,
            &[slot],
            &bindings,
        );

        assert!(html.contains("Wandering Spirit"));
        assert!(html.contains("Daily rest"));
        assert!(html.contains("(Unbound — no effect)"));
        assert!(html.contains(r#"value="lore" selected"#));
        // "life" is excluded via distinct_from primary_spirit!
        assert!(!html.contains(r#"value="life""#));
        assert!(!html.contains("<script"));
        assert!(!html.contains("javascript:"));
        assert!(!html.contains("onclick="));
        assert!(!html.contains("onchange="));
    }

    #[test]
    fn escapes_xss_payloads_in_decision_slots_and_options() {
        let payload = r#""><script>alert(1)</script><img src=x onerror="alert(2)">"#;
        let mut slot = DecisionSlotSpec::new(payload, payload, RebindCadence::BuildPermanent, 2);
        slot.prompt = payload.to_string();
        slot.options.push(ChoiceItem::new(payload, payload));

        let target = DecisionFormTarget::new(payload, payload, 1, payload);
        let mut html = String::new();
        render_decision_slot_card(&mut html, &target, &slot, &BTreeMap::new());

        assert!(!html.contains("<script>"));
        assert!(!html.contains("<img "));
        assert!(html.contains("&lt;script&gt;alert(1)&lt;/script&gt;"));
        assert!(html.contains("&quot;"));
    }

    #[test]
    fn renders_daily_rest_rebind_panel_with_permanent_immutability_zero_js() {
        let mut spirit = DecisionSlotSpec::new(
            "wandering_spirit",
            "Wandering Spirit",
            RebindCadence::DailyRest,
            1,
        );
        spirit.distinct_from.push("primary_spirit".to_string());
        spirit.allow_unbound_no_op = true;
        spirit.options = vec![
            ChoiceItem::new("life", "Life"),
            ChoiceItem::new("battle", "Battle"),
            ChoiceItem::new("lore", "Lore"),
        ];
        let bindings = BTreeMap::from([
            ("primary_spirit".to_string(), vec!["life".to_string()]),
            ("wandering_spirit".to_string(), vec!["lore".to_string()]),
        ]);
        let target = DecisionFormTarget::new("/decisions", "shaman_2", 4, "bind_decision");
        let mut html = String::new();
        render_daily_rest_rebind_panel(
            &mut html,
            &target,
            &[spirit],
            &bindings,
            &["primary_spirit".to_string()],
        );
        assert!(html.contains("BuildPermanent (immutable on Daily Rest)"));
        assert!(html.contains("primary_spirit"));
        assert!(html.contains(r#"value="daily_rebind""#));
        assert!(html.contains(r#"value="daily_reset""#));
        assert!(html.contains(r#"value="battle""#));
        assert!(!html.contains(r#"value="life""#));
        assert!(!html.contains("<script"));
        assert!(!html.contains("onclick="));
    }
}
