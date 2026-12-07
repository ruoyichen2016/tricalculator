//! Actual ordinary defensive casting; the casting transaction owns costs.
use super::{
    form_spec::{FieldDef as F, FormCtx},
    forms::{number, value},
};
use pcgen_engine::{class_play::PlayResult, CharacterDraft, Engine};
use std::collections::BTreeMap;

const ORDINARY_DISTRACTIONS: &[(&str, &str)] = &[
    ("vigorous_motion", "Vigorous motion"),
    ("violent_motion", "Violent motion"),
    ("extraordinary_motion", "Extraordinarily violent motion"),
    (
        "blinding_wind_rain",
        "Natural wind with blinding rain/sleet",
    ),
    ("wind_driven_debris", "Natural wind with hail/dust/debris"),
    ("entangled", "Current native entanglement"),
    (
        "nondamaging_spell",
        "Actual resolved nondamaging spell, including magical weather",
    ),
];

pub(super) fn render(out: &mut String, id: &str, d: &CharacterDraft) {
    let mut ui = FormCtx::new(out, id, d.class_play.revision);
    ui.details_wrap(
        "Ordinary spell: cast defensively",
        "Declare before attempting the named spell. The actual casting rolls Concentration against DC 15 + effective spell level, with Combat Casting when eligible. Failure still spends the spell and action. Other actual distractions require separate checks.",
        "Entangled ordinary casting uses fixed DC 15. Other listed checks add spell level to their source-derived base DC. Magical weather uses its actual source spell DC. Environmental checks receive no Combat Casting bonus; current entanglement requires an input before ordinary casting can commit.",
        |ui| {
            render_defensive(ui, d);
            render_injury(ui, d);
            render_distraction(ui, d);
        },
    );
}

fn render_defensive(ui: &mut FormCtx, d: &CharacterDraft) {
    ui.form_defs(
        "ordinary_defensive_queue",
        "Declare defensive casting for this spell",
        &[
            F::Text("Actual casting class", "class_id"),
            F::Text("Exact native spell name or ID", "spell"),
            F::Num("Concentration d20", "die"),
            F::Text("Actual defensive-casting declaration source", "source"),
            F::Check(
                "Declared before the actual casting attempt",
                "before_attempt",
            ),
        ],
    );
    if let Some(declaration) = &d.class_play.arcane.ordinary_defensive_casting {
        ui.p(format!(
            "Pending: {} / {}, second {}. {}",
            declaration.class_id, declaration.spell, declaration.declared, declaration.source
        ));
        ui.action("ordinary_defensive_clear", "Clear unused declaration");
    }
    ui.status_items(
        d.class_play
            .arcane
            .ordinary_defensive_outcomes
            .iter()
            .map(|outcome| {
                format!(
                    "{} / {}: {} vs DC {}, passed {}, second {}. {}",
                    outcome.declaration.class_id,
                    outcome.declaration.spell,
                    outcome.total,
                    outcome.dc,
                    outcome.passed,
                    outcome.seconds,
                    outcome.declaration.source
                )
            }),
    );
    ui.p("The declaration lasts only for its named casting in the current encounter second. One-round casting, stolen spells and class-specific spell-like workflows retain their own defensive options. A declaration does not start a spell or resolve external reactions.");
}

fn render_injury(ui: &mut FormCtx, d: &CharacterDraft) {
    ui.form_defs(
        "ordinary_injury_queue",
        "Bind actual injury to this ordinary casting",
        &[
            F::Text("Actual casting class", "class_id"),
            F::Text("Exact native spell name or ID", "spell"),
            F::Text("Resolved weapon hit ID or native damage:index", "hit_id"),
            F::Num("Injury Concentration d20", "die"),
            F::Text("Actual injury-during-casting evidence", "source"),
            F::Check(
                "This resolved injury actually occurred during the named casting attempt",
                "actual_during_casting",
            ),
        ],
    );
    ui.status_items(
        d.class_play
            .arcane
            .ordinary_casting_injuries
            .iter()
            .map(|injury| {
                format!(
                    "Pending injury: {} / {}, event {}, second {}. {}",
                    injury.class_id, injury.spell, injury.hit_id, injury.seconds, injury.source
                )
            }),
    );
    if !d.class_play.arcane.ordinary_casting_injuries.is_empty() {
        ui.action("ordinary_injury_clear", "Clear unsubmitted injury inputs");
    }
    ui.status_items(
        d.class_play
            .arcane
            .ordinary_injury_outcomes
            .iter()
            .map(|outcome| {
                format!(
                    "{} / {}, injury {}: damage {}, continuous {}, Concentration {} vs DC {}, passed {}. {}",
                    outcome.injury.class_id,
                    outcome.injury.spell,
                    outcome.identity,
                    outcome.damage,
                    outcome.continuous,
                    outcome.total,
                    outcome.dc,
                    outcome.passed,
                    outcome.injury.source
                )
            }),
    );
    ui.p("Only current resolved damage to self is eligible. Injury checks do not gain Combat Casting. Damage and weapon aliases cannot duplicate a check; clearing inputs never removes actual damage. The original spell transaction spends its resources even when Concentration fails.");
}

fn render_distraction(ui: &mut FormCtx, d: &CharacterDraft) {
    ui.form_defs(
        "ordinary_distraction_queue",
        "Bind actual distraction to ordinary casting",
        &[
            F::Text("Actual casting class", "class_id"),
            F::Text("Exact native spell name or ID", "spell"),
            F::Text("Unique actual distraction event", "event"),
            F::Text("Actual distraction circumstances and source", "source"),
            F::Sel("Distraction", "kind", ORDINARY_DISTRACTIONS),
            F::Num("Concentration d20", "die"),
            F::Text(
                "Source casting ID (nondamaging spell only)",
                "source_casting",
            ),
            F::NumVal(
                "Source resolution round (nondamaging spell only)",
                "source_round",
                "0",
            ),
            F::Check(
                "This distraction actually occurs during the named casting attempt",
                "actual_during_casting",
            ),
        ],
    );
    ui.status_items(
        d.class_play
            .arcane
            .ordinary_distractions
            .iter()
            .map(|input| {
                format!(
                    "Pending {} / {}: {} {:?}, second {}. {}",
                    input.class_id,
                    input.spell,
                    input.event,
                    input.kind,
                    input.seconds,
                    input.source
                )
            }),
    );
    if !d.class_play.arcane.ordinary_distractions.is_empty() {
        ui.action(
            "ordinary_distraction_clear",
            "Clear unsubmitted distraction inputs",
        );
    }
    ui.status_items(
        d.class_play
            .arcane
            .ordinary_distraction_outcomes
            .iter()
            .map(|outcome| {
                format!(
                    "{}: {:?}, Concentration {} vs DC {}, passed {}. {}",
                    outcome.input.event,
                    outcome.input.kind,
                    outcome.total,
                    outcome.dc,
                    outcome.passed,
                    outcome.input.source
                )
            }),
    );
}

pub(super) fn execute(
    engine: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> Result<PlayResult, String> {
    match value(f, "op")? {
        "ordinary_defensive_queue" => engine
            .queue_ordinary_defensive_casting(
                d,
                value(f, "class_id")?,
                value(f, "spell")?,
                number(f, "die")?,
                value(f, "source")?,
                f.contains_key("before_attempt"),
            )
            .map_err(Into::into),
        "ordinary_defensive_clear" => engine
            .clear_ordinary_defensive_casting(d)
            .map_err(Into::into),
        "ordinary_injury_queue" => engine
            .queue_ordinary_casting_injury(
                d,
                pcgen_engine::ordinary_casting::OrdinaryCastingInjuryInput {
                    class_id: value(f, "class_id")?,
                    spell: value(f, "spell")?,
                    hit_id: value(f, "hit_id")?,
                    die: number(f, "die")?,
                    source: value(f, "source")?,
                    actual_during_casting: f.contains_key("actual_during_casting"),
                },
            )
            .map_err(Into::into),
        "ordinary_injury_clear" => engine
            .clear_ordinary_casting_injuries(d)
            .map_err(Into::into),
        "ordinary_distraction_queue" => {
            let source_spell = f
                .get("source_casting")
                .map(|value| value.trim())
                .filter(|value| !value.is_empty())
                .map(|casting| number(f, "source_round").map(|round| (casting.into(), round)))
                .transpose()?;
            engine
                .queue_ordinary_distraction(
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
                .map_err(Into::into)
        }
        "ordinary_distraction_clear" => engine.clear_ordinary_distractions(d).map_err(Into::into),
        _ => Err("Unknown ordinary defensive-casting operation".into()),
    }
}
