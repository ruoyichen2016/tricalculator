//! Original power-point payments and the Consumption psychic aura reaction.
use super::{
    form_spec::{FieldBuilder, FieldDef as F, FormCtx, FormSpec, StatusList},
    forms::{number, value},
};
use pcgen_engine::{class_play::PlayResult, CharacterDraft, Engine};
use std::collections::BTreeMap;

pub(super) fn render(out: &mut String, id: &str, d: &CharacterDraft) {
    if d.level_in_class("Divine Mind") == 0
        && d.class_play.psionics.power_manifester_resources.is_empty()
    {
        return;
    }
    let mut ui = FormCtx::new(out, id, d.class_play.revision);
    ui.details_intro(
        "Original power-point resources and Consumption aura",
        "Complete Psionic p.10. A Consumption reaction uses an immediate action and actual psionic focus to steal 1 power point, increasing to 2 at level 7, 3 at level 14 and 4 at level 20. If the theft would prevent the power, the manifestation is prevented and neither the power cost nor stolen points are paid. The reaction still spends its action and focus. A full reserve has no benefit; partial remaining capacity needs a separate ruling.",
        |ui| {
            ui.form_defs(
                "power_manifester_register",
                "Register original reserve once",
                &[
                    F::Text("Registered external manifester actor ID", "actor"),
                    F::NumVal("Actual remaining power points", "available", "0"),
                    F::NumVal("Actual maximum power points", "maximum", "0"),
                    F::NumVal("Actual manifester level", "manifester_level", "1"),
                    F::Text("Actual original resource and manifester source", "source"),
                    F::Check(
                        "This is the actual current external manifester profile",
                        "actual_profile",
                    ),
                ],
            );
            ui.form_defs(
                "manifestation_power_register",
                "Register known power without replenishing points",
                &[
                    F::Text("Registered external manifester actor ID", "actor"),
                    F::Text("Unique known-power resource ID", "resource"),
                    F::Text("Native psionic power name or ID", "power"),
                    F::Text(
                        "Actual known-power access, level and base cost source",
                        "source",
                    ),
                    F::NumVal("Actual power level", "power_level", "1"),
                    F::NumVal("Actual base power-point cost", "base_cost", "1"),
                    F::Check(
                        "This original actor actually knows this power at this level and cost",
                        "actual_known",
                    ),
                ],
            );
            for (actor, ledger) in &d.class_play.psionics.power_manifester_resources {
                ui.details_intro(
                    format!("Manifester {actor}"),
                    format!(
                        "Actual remaining PP {}/{}, manifester level {}, recorded at {}. {}",
                        ledger.available,
                        ledger.maximum,
                        ledger.manifester_level,
                        ledger.registered,
                        ledger.source
                    ),
                    |ui| {
                        ui.status_items(ledger.known.iter().map(|(resource, power)| {
                            format!(
                                "{resource}: {}, level {}, base {} PP. {}",
                                power.power, power.power_level, power.base_cost, power.source
                            )
                        }));
                    },
                );
            }
            ui.form(
                FormSpec::new(
                    "paid_power_attempt",
                    "Commit original power payment and applicable aura rules",
                )
                .defs(&[
                    F::Text("Unique actual manifestation attempt ID", "attempt"),
                    F::Text("Original manifester actor ID", "actor"),
                    F::Text("Original known-power resource ID", "resource"),
                    F::Text(
                        "Actual action, chosen cost, augmentation and other interruption source",
                        "source",
                    ),
                    F::NumVal("Actual chosen power-point cost", "cost", "1"),
                    F::Check(
                        "The original manifestation attempt is actually committed",
                        "actual_context",
                    ),
                    F::Check(
                        "Other original manifestation requirements and interruptions succeeded",
                        "other_succeeded",
                    ),
                    F::Check(
                        "Elect Consumption: spend self's actual focus and immediate action",
                        "consume",
                    ),
                ])
                .footer("For an enemy inside Corruption and Madness, first queue the matching Power Concentration input using this exact actor, attempt and resource. Payment and aura resolution are implemented here. Power effects, attacks, target saves, resistance and augmentation effects remain pending."),
            );
            let mut attempts = StatusList::new();
            for (attempt, result) in &d.class_play.psionics.paid_power_attempts {
                attempts.push_item(format!(
                    "{attempt}: {} uses {}, status {:?}, cost {}, paid {}, reserve {} → {}, second {}. {}",
                    result.actor,
                    result.resource,
                    result.status,
                    result.cost,
                    result.paid,
                    result.reserve_before,
                    result.reserve_after,
                    result.seconds,
                    result.source
                ));
                if let Some(reaction) = &result.consumption {
                    attempts.push_item(format!(
                        "Consumption: amount {}, stolen {}, gained {}, prevented {}; own reserve {} → {} / {}. Immediate action and focus spent. {}",
                        reaction.amount,
                        reaction.stolen,
                        reaction.gained,
                        reaction.prevented,
                        reaction.own_reserve_before,
                        reaction.own_reserve_after,
                        reaction.own_maximum,
                        reaction.aura_source
                    ));
                }
            }
            attempts.render_paragraphs(ui.out);
        },
    );
}

pub(super) fn execute(
    engine: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> Result<PlayResult, String> {
    match value(f, "op")? {
        "power_manifester_register" => engine.register_power_manifester(
            d,
            pcgen_engine::consumption_aura::PowerManifesterRequest {
                actor: value(f, "actor")?,
                available: number(f, "available")?,
                maximum: number(f, "maximum")?,
                manifester_level: number(f, "manifester_level")?,
                source: value(f, "source")?,
                actual_profile: f.contains_key("actual_profile"),
            },
        ),
        "manifestation_power_register" => engine.register_manifestation_power(
            d,
            pcgen_engine::consumption_aura::ManifestationPowerRequest {
                actor: value(f, "actor")?,
                resource: value(f, "resource")?,
                power: value(f, "power")?,
                power_level: number(f, "power_level")?,
                base_cost: number(f, "base_cost")?,
                source: value(f, "source")?,
                actual_known: f.contains_key("actual_known"),
            },
        ),
        "paid_power_attempt" => engine.record_paid_power_attempt(
            d,
            pcgen_engine::consumption_aura::PaidPowerAttemptRequest {
                attempt: value(f, "attempt")?,
                actor: value(f, "actor")?,
                resource: value(f, "resource")?,
                cost: number(f, "cost")?,
                consume: f.contains_key("consume"),
                source: value(f, "source")?,
                actual_context: f.contains_key("actual_context"),
                other_manifestation_succeeded: f.contains_key("other_succeeded"),
            },
        ),
        _ => Err("Unknown power payment or Consumption action".into()),
    }
}
