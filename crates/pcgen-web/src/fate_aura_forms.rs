//! Complete Psionic p.12: a recipient's one chosen d20 per campaign day.
use super::forms::{begin, checked, input, value};
use super::ui::escape;
use pcgen_engine::{class_play::PlayResult, CharacterDraft, Engine};
use std::collections::BTreeMap;

pub(super) fn render(out: &mut String, id: &str, d: &CharacterDraft) {
    if d.level_in_class("Divine Mind") == 0 && d.class_play.psionics.fate_aura_uses.is_empty() {
        return;
    }
    out.push_str("<details><summary>Fate psychic aura: one selected d20 per creature per day</summary><p>Complete Psionic p.12. The active aura supplies +2 insight, increasing at Divine Mind levels 5, 10 and 15 to a maximum +5. Each recipient chooses one supported actual d20 per campaign day. Resting or reactivating the aura does not renew that creature's use. A stronger competing insight bonus can reduce the applied increase to zero while the chosen use is still spent.</p>");
    if let Some(day) = d.class_play.psionics.fate_aura_days.last() {
        out.push_str(&format!(
            "<p>Current campaign day: {}, recorded at second {}. {}</p>",
            escape(&day.id),
            day.seconds,
            escape(&day.source)
        ));
    }
    begin(out, id, d.class_play.revision, "fate_campaign_day");
    input(
        out,
        "Actual current campaign calendar day ID",
        "day",
        "",
        "text",
    );
    input(out, "Calendar boundary evidence", "source", "", "text");
    checked(
        out,
        "This is the initial actual calendar day or an actual later day boundary",
        "actual_new_day",
        false,
    );
    out.push_str("<button>Record campaign day</button></form>");
    begin(out, id, d.class_play.revision, "fate_aura_queue");
    input(out, "Aura recipient actor ID", "recipient", "self", "text");
    out.push_str("<label>Chosen native d20<select name=roll><option value=melee_attack>Self melee attack</option><option value=melee_confirmation>Self melee critical confirmation</option><option value=spell_save>Recipient spell saving throw</option><option value=psionic_focus>Self Concentration to gain psionic focus</option><option value=bardic_knowledge>Self Bardic Knowledge</option><option value=initiative>Self initiative (subject is the new event ID)</option><option value=performance_concentration>Self Concentration to maintain a performance</option></select></label>");
    input(out,"Subject: melee target actor, casting ID for save, Concentration for focus, Performance Concentration for a song, or lore-check event ID","subject","","text");
    input(out,"Insight: included component for a save, or other applicable bonus for Bardic Knowledge; enter 0 if none and leave blank for melee/Concentration","included_insight","","number");
    input(
        out,
        "Actual choice and save-component source",
        "source",
        "",
        "text",
    );
    out.push_str("<p>The declaration applies to the next matching actual roll at this scene time. Attack and confirmation are separate d20s. Saves bind to the current casting event and registered defenses. Other d20 consumers and selected-die combinations with rerolls need further integration.</p><button>Declare Fate for this roll</button></form>");
    for (recipient, pending) in &d.class_play.psionics.fate_aura_pending {
        out.push_str(&format!(
            "<p>Pending {}: {:?} involving {}, day {}, second {}. {}</p>",
            escape(recipient),
            pending.roll,
            escape(&pending.subject),
            escape(&pending.day),
            pending.seconds,
            escape(&pending.source)
        ));
        begin(out, id, d.class_play.revision, "fate_aura_cancel");
        out.push_str(&format!(
            "<input type=hidden name=recipient value=\"{}\">",
            escape(recipient)
        ));
        input(
            out,
            "Reason for cancelling the unused choice",
            "source",
            "",
            "text",
        );
        out.push_str("<button>Cancel unused Fate choice</button></form>");
    }
    for used in &d.class_play.psionics.fate_aura_uses {
        out.push_str(&format!("<p>{}: {} used {:?} on d20 {}, insight +{}, competing +{}, applied +{}, event {} at second {}. {}</p>",escape(&used.day),escape(&used.recipient),used.roll,used.die,used.bonus,used.included_insight,used.applied,escape(&used.event),used.seconds,escape(&used.source)));
    }
    out.push_str("</details>");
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
