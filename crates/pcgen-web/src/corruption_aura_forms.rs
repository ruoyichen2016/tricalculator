//! Complete Psionic p.12: hostile casting checks and original resources.
use super::{
    form_spec::{FieldBuilder, FieldDef as F, FormCtx, FormSpec},
    forms::{number, value},
};
use pcgen_engine::{class_play::PlayResult, CharacterDraft, Engine};
use std::collections::BTreeMap;

const CASTING_KINDS: &[(&str, &str)] = &[
    ("spell", "Spell"),
    ("spell_like", "Spell-like ability"),
    ("power", "Power"),
];

pub(super) fn render(out: &mut String, id: &str, d: &CharacterDraft) {
    if d.level_in_class("Divine Mind") == 0
        && d.class_play.psionics.corruption_aura_outcomes.is_empty()
    {
        return;
    }
    let mut ui = FormCtx::new(out, id, d.class_play.revision);
    ui.details_intro(
        "Corruption and Madness aura: hostile casting",
        "Complete Psionic p.12. An enemy inside the active aura makes Concentration against 10 + the emitter's Wisdom modifier + half Divine Mind level. A failed committed spell, power or spell-like activation spends its original resource and cannot produce an effect. Queue the check before committing that exact attempt. Powers use the separate original power-point payment workflow; psi-like ability execution remains pending.",
        |ui| {
            ui.form_defs(
                "corruption_aura_queue",
                "Queue this attempt's Concentration input",
                &[
                    F::Text("Unique actual casting attempt ID", "attempt"),
                    F::Text("Registered enemy actor ID", "actor"),
                    F::Text(
                        "Original spell-copy, known-spell, SLA or known-power resource ID",
                        "resource",
                    ),
                    F::Text(
                        "Actual enemy classification and complete Concentration modifier source",
                        "source",
                    ),
                    F::Sel("Original resource kind", "kind", CASTING_KINDS),
                    F::Num("Concentration d20", "die"),
                    F::NumVal("Complete Concentration modifier", "modifier", "0"),
                    F::Check(
                        "These are the actual current casting circumstances and original resource",
                        "actual_context",
                    ),
                ],
            );
            if let Some(check) = &d.class_play.psionics.corruption_aura_check {
                ui.p(format!(
                    "Pending {}: {} uses {}, {:?}, d20 {} + {}, at second {}. {}",
                    check.attempt,
                    check.actor,
                    check.resource,
                    check.kind,
                    check.die,
                    check.modifier,
                    check.seconds,
                    check.source
                ));
                ui.action("corruption_aura_clear", "Clear unused check input");
            }
            ui.status_items(
                d.class_play
                    .psionics
                    .corruption_aura_outcomes
                    .iter()
                    .map(|(attempt, outcome)| {
                        format!(
                            "{attempt}: {} Concentration {} vs DC {}, passed {}, at second {}. {}",
                            outcome.check.actor,
                            outcome.total,
                            outcome.dc,
                            outcome.passed,
                            outcome.check.seconds,
                            outcome.check.source
                        )
                    }),
            );
            if d.level_in_class("Spellthief") == 0 {
                ui.details("Original external spell resources and attempts", |ui| {
                    super::source_resource_forms::spells(ui.out, ui.id, d);
                });
            }
            if d.level_in_class("Spellthief") < 5 {
                ui.details("Original external spell-like resources and attempts", |ui| {
                    super::source_resource_forms::sla_registration(ui.out, ui.id, d);
                    super::source_resource_forms::sla_attempt(ui.out, ui.id, d);
                });
            }
            ui.p("Use the existing external spell-effect form after a successful paid spell attempt. Successful paid spell-like attempts can produce supported effects below; target defenses still resolve separately. Touch, ranged-touch and psionic delivery need their own workflows.");
            for (attempt, record) in &d.class_play.psionics.corruption_sla_attempts {
                ui.p(format!(
                    "Paid SLA {attempt}: {} uses {} ({}), caster level {}, DC {}, aura passed {}, second {}, effect {}.",
                    record.actor,
                    record.resource,
                    record.spell,
                    record.caster_level,
                    record.save_dc,
                    record.aura_passed,
                    record.seconds,
                    record.casting.as_deref().unwrap_or("none")
                ));
                if record.aura_passed
                    && record.casting.is_none()
                    && record.seconds == d.class_play.scene.encounter.seconds
                {
                    ui.form(
                        FormSpec::new(
                            "corruption_sla_materialize",
                            "Create this paid SLA's effect once",
                        )
                        .hidden("attempt", attempt)
                        .defs(&[F::Check(
                            "All other original activation requirements succeeded",
                            "other_succeeded",
                        )]),
                    );
                }
            }
        },
    );
}

pub(super) fn execute(
    engine: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> Result<PlayResult, String> {
    match value(f, "op")? {
        "corruption_aura_queue" => engine.queue_corruption_aura_check(
            d,
            pcgen_engine::corruption_aura::CorruptionAuraCheckRequest {
                attempt: value(f, "attempt")?,
                actor: value(f, "actor")?,
                resource: value(f, "resource")?,
                kind: serde_json::from_value(serde_json::Value::String(value(f, "kind")?.into()))
                    .map_err(|_| "Invalid casting kind")?,
                die: number(f, "die")?,
                modifier: value(f, "modifier")?
                    .parse()
                    .map_err(|_| "Invalid Concentration modifier")?,
                source: value(f, "source")?,
                actual_context: f.contains_key("actual_context"),
            },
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
