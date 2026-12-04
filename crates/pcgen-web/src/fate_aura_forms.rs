//! Complete Psionic p.12: a recipient's one chosen d20 per campaign day.
use super::{
    form_spec::{FieldBuilder, FieldDef as F, FormCtx, FormSpec},
    forms::value,
};
use pcgen_engine::{class_play::PlayResult, CharacterDraft, Engine};
use std::collections::BTreeMap;

const FATE_ROLL_KINDS: &[(&str, &str)] = &[
    ("melee_attack", "Self melee attack"),
    ("melee_confirmation", "Self melee critical confirmation"),
    ("spell_save", "Recipient spell saving throw"),
    ("psionic_focus", "Self Concentration to gain psionic focus"),
    ("bardic_knowledge", "Self Bardic Knowledge"),
    (
        "initiative",
        "Self initiative (subject is the new event ID)",
    ),
    (
        "performance_concentration",
        "Self Concentration to maintain a performance",
    ),
];

pub(super) fn render(out: &mut String, id: &str, d: &CharacterDraft) {
    if d.level_in_class("Divine Mind") == 0 && d.class_play.psionics.fate_aura_uses.is_empty() {
        return;
    }
    let mut ui = FormCtx::new(out, id, d.class_play.revision);
    ui.details_intro(
        "Fate psychic aura: one selected d20 per creature per day",
        "Complete Psionic p.12. The active aura supplies +2 insight, increasing at Divine Mind levels 5, 10 and 15 to a maximum +5. Each recipient chooses one supported actual d20 per campaign day. Resting or reactivating the aura does not renew that creature's use. A stronger competing insight bonus can reduce the applied increase to zero while the chosen use is still spent.",
        |ui| {
            if let Some(day) = d.class_play.psionics.fate_aura_days.last() {
                ui.p(format!(
                    "Current campaign day: {}, recorded at second {}. {}",
                    day.id, day.seconds, day.source
                ));
            }
            ui.form_defs(
                "fate_campaign_day",
                "Record campaign day",
                &[
                    F::Text("Actual current campaign calendar day ID", "day"),
                    F::Text("Calendar boundary evidence", "source"),
                    F::Check(
                        "This is the initial actual calendar day or an actual later day boundary",
                        "actual_new_day",
                    ),
                ],
            );
            ui.form(
                FormSpec::new("fate_aura_queue", "Declare Fate for this roll")
                    .defs(&[
                        F::TextVal("Aura recipient actor ID", "recipient", "self"),
                        F::Sel("Chosen native d20", "roll", FATE_ROLL_KINDS),
                        F::Text(
                            "Subject: melee target actor, casting ID for save, Concentration for focus, Performance Concentration for a song, or lore-check event ID",
                            "subject",
                        ),
                        F::Num(
                            "Insight: included component for a save, or other applicable bonus for Bardic Knowledge; enter 0 if none and leave blank for melee/Concentration",
                            "included_insight",
                        ),
                        F::Text("Actual choice and save-component source", "source"),
                    ])
                    .footer("The declaration applies to the next matching actual roll at this scene time. Attack and confirmation are separate d20s. Saves bind to the current casting event and registered defenses. Other d20 consumers and selected-die combinations with rerolls need further integration."),
            );
            for (recipient, pending) in &d.class_play.psionics.fate_aura_pending {
                ui.p(format!(
                    "Pending {recipient}: {:?} involving {}, day {}, second {}. {}",
                    pending.roll, pending.subject, pending.day, pending.seconds, pending.source
                ));
                ui.form(
                    FormSpec::new("fate_aura_cancel", "Cancel unused Fate choice")
                        .hidden("recipient", recipient)
                        .defs(&[F::Text("Reason for cancelling the unused choice", "source")]),
                );
            }
            ui.status_items(d.class_play.psionics.fate_aura_uses.iter().map(|used| {
                format!(
                    "{}: {} used {:?} on d20 {}, insight +{}, competing +{}, applied +{}, event {} at second {}. {}",
                    used.day,
                    used.recipient,
                    used.roll,
                    used.die,
                    used.bonus,
                    used.included_insight,
                    used.applied,
                    used.event,
                    used.seconds,
                    used.source
                )
            }));
        },
    );
}

pub(super) fn execute(
    engine: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> Result<PlayResult, String> {
    match value(f, "op")? {
        "fate_campaign_day" => engine.record_fate_campaign_day(
            d,
            value(f, "day")?,
            value(f, "source")?,
            f.contains_key("actual_new_day"),
        ),
        "fate_aura_cancel" => {
            engine.cancel_divine_mind_fate(d, value(f, "recipient")?, value(f, "source")?)
        }
        "fate_aura_queue" => {
            let insight = f
                .get("included_insight")
                .filter(|value| !value.trim().is_empty())
                .map(|value| value.parse().map_err(|_| "Invalid included insight bonus"))
                .transpose()?;
            engine.queue_divine_mind_fate(
                d,
                value(f, "recipient")?,
                serde_json::from_value(serde_json::Value::String(value(f, "roll")?.into()))
                    .map_err(|_| "Invalid Fate roll kind")?,
                value(f, "subject")?,
                insight,
                value(f, "source")?,
            )
        }
        _ => Err("Unknown Fate aura action".into()),
    }
}
