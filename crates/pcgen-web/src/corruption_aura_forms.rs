//! Complete Psionic p.12: hostile casting checks and original resources.
use super::forms::{begin, checked, input, number, value};
use super::ui::escape;
use pcgen_engine::{class_play::PlayResult, CharacterDraft, Engine};
use std::collections::BTreeMap;

pub(super) fn render(out: &mut String, id: &str, d: &CharacterDraft) {
    if d.level_in_class("Divine Mind") == 0
        && d.class_play.psionics.corruption_aura_outcomes.is_empty()
    {
        return;
    }
    out.push_str("<details><summary>Corruption and Madness aura: hostile casting</summary><p>Complete Psionic p.12. An enemy inside the active aura makes Concentration against 10 + the emitter's Wisdom modifier + half Divine Mind level. A failed committed spell, power or spell-like activation spends its original resource and cannot produce an effect. Queue the check before committing that exact attempt. Powers use the separate original power-point payment workflow; psi-like ability execution remains pending.</p>");
    begin(out, id, d.class_play.revision, "corruption_aura_queue");
    for (label, key) in [
        ("Unique actual casting attempt ID", "attempt"),
        ("Registered enemy actor ID", "actor"),
        (
            "Original spell-copy, known-spell, SLA or known-power resource ID",
            "resource",
        ),
        (
            "Actual enemy classification and complete Concentration modifier source",
            "source",
        ),
    ] {
        input(out, label, key, "", "text");
    }
    out.push_str("<label>Original resource kind<select name=kind><option value=spell>Spell</option><option value=spell_like>Spell-like ability</option><option value=power>Power</option></select></label>");
    input(out, "Concentration d20", "die", "", "number");
    input(
        out,
        "Complete Concentration modifier",
        "modifier",
        "0",
        "number",
    );
    checked(
        out,
        "These are the actual current casting circumstances and original resource",
        "actual_context",
        false,
    );
    out.push_str("<button>Queue this attempt's Concentration input</button></form>");
    if let Some(check) = &d.class_play.psionics.corruption_aura_check {
        out.push_str(&format!(
            "<p>Pending {}: {} uses {}, {:?}, d20 {} + {}, at second {}. {}</p>",
            escape(&check.attempt),
            escape(&check.actor),
            escape(&check.resource),
            check.kind,
            check.die,
            check.modifier,
            check.seconds,
            escape(&check.source)
        ));
        begin(out, id, d.class_play.revision, "corruption_aura_clear");
        out.push_str("<button>Clear unused check input</button></form>");
    }
    for (attempt, outcome) in &d.class_play.psionics.corruption_aura_outcomes {
        out.push_str(&format!(
            "<p>{}: {} Concentration {} vs DC {}, passed {}, at second {}. {}</p>",
            escape(attempt),
            escape(&outcome.check.actor),
            outcome.total,
            outcome.dc,
            outcome.passed,
            outcome.check.seconds,
            escape(&outcome.check.source)
        ));
    }
    if d.level_in_class("Spellthief") == 0 {
        out.push_str("<details><summary>Original external spell resources and attempts</summary>");
        super::source_resource_forms::spells(out, id, d);
        out.push_str("</details>");
    }
    if d.level_in_class("Spellthief") < 5 {
        out.push_str(
            "<details><summary>Original external spell-like resources and attempts</summary>",
        );
        super::source_resource_forms::sla_registration(out, id, d);
        super::source_resource_forms::sla_attempt(out, id, d);
        out.push_str("</details>");
    }
    out.push_str("<p>Use the existing external spell-effect form after a successful paid spell attempt. Successful paid spell-like attempts can produce supported effects below; target defenses still resolve separately. Touch, ranged-touch and psionic delivery need their own workflows.</p>");
    for (attempt, record) in &d.class_play.psionics.corruption_sla_attempts {
        out.push_str(&format!("<p>Paid SLA {}: {} uses {} ({}), caster level {}, DC {}, aura passed {}, second {}, effect {}.</p>",escape(attempt),escape(&record.actor),escape(&record.resource),escape(&record.spell),record.caster_level,record.save_dc,record.aura_passed,record.seconds,escape(record.casting.as_deref().unwrap_or("none"))));
        if record.aura_passed
            && record.casting.is_none()
            && record.seconds == d.class_play.scene.encounter.seconds
        {
            begin(out, id, d.class_play.revision, "corruption_sla_materialize");
            out.push_str(&format!(
                "<input type=hidden name=attempt value=\"{}\">",
                escape(attempt)
            ));
            checked(
                out,
                "All other original activation requirements succeeded",
                "other_succeeded",
                false,
            );
            out.push_str("<button>Create this paid SLA's effect once</button></form>");
        }
    }
    out.push_str("</details>");
}

pub(super) fn execute(
    engine: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> Result<PlayResult, String> {
    match value(f, "op")? {
        "corruption_aura_queue" => engine.queue_corruption_aura_check(
            d,
            value(f, "attempt")?,
            value(f, "actor")?,
            value(f, "resource")?,
            serde_json::from_value(serde_json::Value::String(value(f, "kind")?.into()))
                .map_err(|_| "Invalid casting kind")?,
            number(f, "die")?,
            value(f, "modifier")?
                .parse()
                .map_err(|_| "Invalid Concentration modifier")?,
            value(f, "source")?,
            f.contains_key("actual_context"),
        ),
        "corruption_aura_clear" => engine.clear_corruption_aura_check(d),
        "corruption_sla_materialize" => engine.materialize_corruption_sla_attempt(
            d,
            value(f, "attempt")?,
            f.contains_key("other_succeeded"),
        ),
        _ => Err("Unknown Corruption and Madness aura action".into()),
    }
}
