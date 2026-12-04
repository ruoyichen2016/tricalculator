//! Actual ordinary defensive casting; the casting transaction owns costs.
use super::{
    forms::{begin, checked, input, number, value},
    ui::escape,
};
use pcgen_engine::{class_play::PlayResult, CharacterDraft, Engine};
use std::collections::BTreeMap;
pub(super) fn render(out: &mut String, id: &str, d: &CharacterDraft) {
    out.push_str("<details><summary>Ordinary spell: cast defensively</summary><p>Declare before attempting the named spell. The actual casting rolls Concentration against DC 15 + effective spell level, with Combat Casting when eligible. Failure still spends the spell and action. Other actual distractions require separate checks.</p>");
    begin(out, id, d.class_play.revision, "ordinary_defensive_queue");
    input(out, "Actual casting class", "class_id", "", "text");
    input(out, "Exact native spell name or ID", "spell", "", "text");
    input(out, "Concentration d20", "die", "", "number");
    input(
        out,
        "Actual defensive-casting declaration source",
        "source",
        "",
        "text",
    );
    checked(
        out,
        "Declared before the actual casting attempt",
        "before_attempt",
        false,
    );
    out.push_str("<button>Declare defensive casting for this spell</button></form>");
    if let Some(declaration) = &d.class_play.arcane.ordinary_defensive_casting {
        out.push_str(&format!(
            "<p>Pending: {} / {}, second {}. {}</p>",
            escape(&declaration.class_id),
            escape(&declaration.spell),
            declaration.declared,
            escape(&declaration.source)
        ));
        begin(out, id, d.class_play.revision, "ordinary_defensive_clear");
        out.push_str("<button>Clear unused declaration</button></form>");
    }
    for outcome in &d.class_play.arcane.ordinary_defensive_outcomes {
        out.push_str(&format!(
            "<p>{} / {}: {} vs DC {}, passed {}, second {}. {}</p>",
            escape(&outcome.declaration.class_id),
            escape(&outcome.declaration.spell),
            outcome.total,
            outcome.dc,
            outcome.passed,
            outcome.seconds,
            escape(&outcome.declaration.source)
        ));
    }
    out.push_str("<p>The declaration lasts only for its named casting in the current encounter second. One-round casting, stolen spells and class-specific spell-like workflows retain their own defensive options. A declaration does not start a spell or resolve external reactions.</p>");
    begin(out, id, d.class_play.revision, "ordinary_injury_queue");
    input(out, "Actual casting class", "class_id", "", "text");
    input(out, "Exact native spell name or ID", "spell", "", "text");
    input(
        out,
        "Resolved weapon hit ID or native damage:index",
        "hit_id",
        "",
        "text",
    );
    input(out, "Injury Concentration d20", "die", "", "number");
    input(
        out,
        "Actual injury-during-casting evidence",
        "source",
        "",
        "text",
    );
    checked(
        out,
        "This resolved injury actually occurred during the named casting attempt",
        "actual_during_casting",
        false,
    );
    out.push_str("<button>Bind actual injury to this ordinary casting</button></form>");
    for injury in &d.class_play.arcane.ordinary_casting_injuries {
        out.push_str(&format!(
            "<p>Pending injury: {} / {}, event {}, second {}. {}</p>",
            escape(&injury.class_id),
            escape(&injury.spell),
            escape(&injury.hit_id),
            injury.seconds,
            escape(&injury.source)
        ));
    }
    if !d.class_play.arcane.ordinary_casting_injuries.is_empty() {
        begin(out, id, d.class_play.revision, "ordinary_injury_clear");
        out.push_str("<button>Clear unsubmitted injury inputs</button></form>");
    }
    for outcome in &d.class_play.arcane.ordinary_injury_outcomes {
        out.push_str(&format!("<p>{} / {}, injury {}: damage {}, continuous {}, Concentration {} vs DC {}, passed {}. {}</p>",escape(&outcome.injury.class_id),escape(&outcome.injury.spell),escape(&outcome.identity),outcome.damage,outcome.continuous,outcome.total,outcome.dc,outcome.passed,escape(&outcome.injury.source)));
    }
    out.push_str("<p>Only current resolved damage to self is eligible. Injury checks do not gain Combat Casting. Damage and weapon aliases cannot duplicate a check; clearing inputs never removes actual damage. The original spell transaction spends its resources even when Concentration fails.</p>");
    begin(out, id, d.class_play.revision, "ordinary_distraction_queue");
    for (label, key) in [
        ("Actual casting class", "class_id"),
        ("Exact native spell name or ID", "spell"),
        ("Unique actual distraction event", "event"),
        ("Actual distraction circumstances and source", "source"),
    ] {
        input(out, label, key, "", "text");
    }
    out.push_str("<label>Distraction<select name=kind><option value=vigorous_motion>Vigorous motion</option><option value=violent_motion>Violent motion</option><option value=extraordinary_motion>Extraordinarily violent motion</option><option value=blinding_wind_rain>Natural wind with blinding rain/sleet</option><option value=wind_driven_debris>Natural wind with hail/dust/debris</option><option value=entangled>Current native entanglement</option><option value=nondamaging_spell>Actual resolved nondamaging spell, including magical weather</option></select></label>");
    input(out, "Concentration d20", "die", "", "number");
    input(
        out,
        "Source casting ID (nondamaging spell only)",
        "source_casting",
        "",
        "text",
    );
    input(
        out,
        "Source resolution round (nondamaging spell only)",
        "source_round",
        "0",
        "number",
    );
    checked(
        out,
        "This distraction actually occurs during the named casting attempt",
        "actual_during_casting",
        false,
    );
    out.push_str("<button>Bind actual distraction to ordinary casting</button></form>");
    for input in &d.class_play.arcane.ordinary_distractions {
        out.push_str(&format!(
            "<p>Pending {} / {}: {} {:?}, second {}. {}</p>",
            escape(&input.class_id),
            escape(&input.spell),
            escape(&input.event),
            input.kind,
            input.seconds,
            escape(&input.source)
        ));
    }
    if !d.class_play.arcane.ordinary_distractions.is_empty() {
        begin(out, id, d.class_play.revision, "ordinary_distraction_clear");
        out.push_str("<button>Clear unsubmitted distraction inputs</button></form>");
    }
    for outcome in &d.class_play.arcane.ordinary_distraction_outcomes {
        out.push_str(&format!(
            "<p>{}: {:?}, Concentration {} vs DC {}, passed {}. {}</p>",
            escape(&outcome.input.event),
            outcome.input.kind,
            outcome.total,
            outcome.dc,
            outcome.passed,
            escape(&outcome.input.source)
        ));
    }
    out.push_str("<p>Entangled ordinary casting uses fixed DC 15. Other listed checks add spell level to their source-derived base DC. Magical weather uses its actual source spell DC. Environmental checks receive no Combat Casting bonus; current entanglement requires an input before ordinary casting can commit.</p></details>");
}
pub(super) fn execute(
    engine: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> Result<PlayResult, String> {
    match value(f, "op")? {
        "ordinary_defensive_queue" => engine.queue_ordinary_defensive_casting(
            d,
            value(f, "class_id")?,
            value(f, "spell")?,
            number(f, "die")?,
            value(f, "source")?,
            f.contains_key("before_attempt"),
        ),
        "ordinary_defensive_clear" => engine.clear_ordinary_defensive_casting(d),
        "ordinary_injury_queue" => engine.queue_ordinary_casting_injury(
            d,
            value(f, "class_id")?,
            value(f, "spell")?,
            value(f, "hit_id")?,
            number(f, "die")?,
            value(f, "source")?,
            f.contains_key("actual_during_casting"),
        ),
        "ordinary_injury_clear" => engine.clear_ordinary_casting_injuries(d),
        "ordinary_distraction_queue" => {
            let source_spell = f
                .get("source_casting")
                .map(|value| value.trim())
                .filter(|value| !value.is_empty())
                .map(|casting| number(f, "source_round").map(|round| (casting.into(), round)))
                .transpose()?;
            engine.queue_ordinary_distraction(
                d,
                &pcgen_core::ordinary_casting::OrdinaryDistraction {
                    class_id: value(f, "class_id")?.into(),
                    spell: value(f, "spell")?.into(),
                    event: value(f, "event")?.into(),
                    kind: serde_json::from_value(serde_json::Value::String(
                        value(f, "kind")?.into(),
                    ))
                    .map_err(|_| "Invalid ordinary casting distraction")?,
                    die: number(f, "die")?,
                    seconds: d.class_play.scene.encounter.seconds,
                    source: value(f, "source")?.into(),
                    source_spell,
                },
                f.contains_key("actual_during_casting"),
            )
        }
        "ordinary_distraction_clear" => engine.clear_ordinary_distractions(d),
        _ => Err("Unknown ordinary defensive-casting operation".into()),
    }
}
