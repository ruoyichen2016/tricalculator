//! Original power-point payments and the Consumption psychic aura reaction.
use super::forms::{begin, checked, input, number, value};
use super::ui::escape;
use pcgen_engine::{class_play::PlayResult, CharacterDraft, Engine};
use std::collections::BTreeMap;

pub(super) fn render(out: &mut String, id: &str, d: &CharacterDraft) {
    if d.level_in_class("Divine Mind") == 0
        && d.class_play.psionics.power_manifester_resources.is_empty()
    {
        return;
    }
    out.push_str("<details><summary>Original power-point resources and Consumption aura</summary><p>Complete Psionic p.10. A Consumption reaction uses an immediate action and actual psionic focus to steal 1 power point, increasing to 2 at level 7, 3 at level 14 and 4 at level 20. If the theft would prevent the power, the manifestation is prevented and neither the power cost nor stolen points are paid. The reaction still spends its action and focus. A full reserve has no benefit; partial remaining capacity needs a separate ruling.</p>");
    begin(out, id, d.class_play.revision, "power_manifester_register");
    input(
        out,
        "Registered external manifester actor ID",
        "actor",
        "",
        "text",
    );
    for (label, key, default) in [
        ("Actual remaining power points", "available", "0"),
        ("Actual maximum power points", "maximum", "0"),
        ("Actual manifester level", "manifester_level", "1"),
    ] {
        input(out, label, key, default, "number");
    }
    input(
        out,
        "Actual original resource and manifester source",
        "source",
        "",
        "text",
    );
    checked(
        out,
        "This is the actual current external manifester profile",
        "actual_profile",
        false,
    );
    out.push_str("<button>Register original reserve once</button></form>");
    begin(
        out,
        id,
        d.class_play.revision,
        "manifestation_power_register",
    );
    for (label, key) in [
        ("Registered external manifester actor ID", "actor"),
        ("Unique known-power resource ID", "resource"),
        ("Native psionic power name or ID", "power"),
        (
            "Actual known-power access, level and base cost source",
            "source",
        ),
    ] {
        input(out, label, key, "", "text");
    }
    input(out, "Actual power level", "power_level", "1", "number");
    input(
        out,
        "Actual base power-point cost",
        "base_cost",
        "1",
        "number",
    );
    checked(
        out,
        "This original actor actually knows this power at this level and cost",
        "actual_known",
        false,
    );
    out.push_str("<button>Register known power without replenishing points</button></form>");
    for (actor, ledger) in &d.class_play.psionics.power_manifester_resources {
        out.push_str(&format!("<details><summary>Manifester {}</summary><p>Actual remaining PP {}/{}, manifester level {}, recorded at {}. {}</p>",escape(actor),ledger.available,ledger.maximum,ledger.manifester_level,ledger.registered,escape(&ledger.source)));
        for (resource, power) in &ledger.known {
            out.push_str(&format!(
                "<p>{}: {}, level {}, base {} PP. {}</p>",
                escape(resource),
                escape(&power.power),
                power.power_level,
                power.base_cost,
                escape(&power.source)
            ));
        }
        out.push_str("</details>");
    }
    begin(out, id, d.class_play.revision, "paid_power_attempt");
    for (label, key) in [
        ("Unique actual manifestation attempt ID", "attempt"),
        ("Original manifester actor ID", "actor"),
        ("Original known-power resource ID", "resource"),
        (
            "Actual action, chosen cost, augmentation and other interruption source",
            "source",
        ),
    ] {
        input(out, label, key, "", "text");
    }
    input(out, "Actual chosen power-point cost", "cost", "1", "number");
    checked(
        out,
        "The original manifestation attempt is actually committed",
        "actual_context",
        false,
    );
    checked(
        out,
        "Other original manifestation requirements and interruptions succeeded",
        "other_succeeded",
        false,
    );
    checked(
        out,
        "Elect Consumption: spend self's actual focus and immediate action",
        "consume",
        false,
    );
    out.push_str("<p>For an enemy inside Corruption and Madness, first queue the matching Power Concentration input using this exact actor, attempt and resource. Payment and aura resolution are implemented here. Power effects, attacks, target saves, resistance and augmentation effects remain pending.</p><button>Commit original power payment and applicable aura rules</button></form>");
    for (attempt, result) in &d.class_play.psionics.paid_power_attempts {
        out.push_str(&format!(
            "<p>{}: {} uses {}, status {:?}, cost {}, paid {}, reserve {} → {}, second {}. {}</p>",
            escape(attempt),
            escape(&result.actor),
            escape(&result.resource),
            result.status,
            result.cost,
            result.paid,
            result.reserve_before,
            result.reserve_after,
            result.seconds,
            escape(&result.source)
        ));
        if let Some(reaction) = &result.consumption {
            out.push_str(&format!("<p>Consumption: amount {}, stolen {}, gained {}, prevented {}; own reserve {} → {} / {}. Immediate action and focus spent. {}</p>",reaction.amount,reaction.stolen,reaction.gained,reaction.prevented,reaction.own_reserve_before,reaction.own_reserve_after,reaction.own_maximum,escape(&reaction.aura_source)));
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
        "power_manifester_register" => engine.register_power_manifester(
            d,
            value(f, "actor")?,
            number(f, "available")?,
            number(f, "maximum")?,
            number(f, "manifester_level")?,
            value(f, "source")?,
            f.contains_key("actual_profile"),
        ),
        "manifestation_power_register" => engine.register_manifestation_power(
            d,
            value(f, "actor")?,
            value(f, "resource")?,
            value(f, "power")?,
            number(f, "power_level")?,
            number(f, "base_cost")?,
            value(f, "source")?,
            f.contains_key("actual_known"),
        ),
        "paid_power_attempt" => engine.record_paid_power_attempt(
            d,
            value(f, "attempt")?,
            value(f, "actor")?,
            value(f, "resource")?,
            number(f, "cost")?,
            f.contains_key("consume"),
            value(f, "source")?,
            f.contains_key("actual_context"),
            f.contains_key("other_succeeded"),
        ),
        _ => Err("Unknown power payment or Consumption action".into()),
    }
}
