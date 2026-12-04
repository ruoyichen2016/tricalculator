//! English native XP-paid Favored of the Spirits rite and source events.
use super::forms::{begin, checked, input, number, value};
use pcgen_engine::{class_play::PlayResult, CharacterDraft, Engine};
use std::collections::BTreeMap;
pub(super) fn render(out: &mut String, id: &str, d: &CharacterDraft) {
    if d.level_in_class("Spirit Shaman") < 19 && d.class_play.spirit.favored_spirit_rites.is_empty()
    {
        return;
    }
    out.push_str("<details><summary>Favored of the Spirits — partial native execution</summary><p>Eight-hour self rite and 1,000 actual XP, with the level floor enforced. Native HP/ability-loss triggers discharge an immediate Heal before death consequences. Heal uses current Spirit Shaman class level. Exceptional bodies, mental-source restoration and complete source/timing handling remain incomplete.</p>");
    if let Some(record) = d
        .class_play
        .spirit
        .favored_spirit_rites
        .last()
        .filter(|record| record.rite.ended.is_none() && !record.rite.completed)
    {
        out.push_str(&format!(
            "<p>Rite began {}; ready {}; actual payment event {}.</p>",
            record.rite.started,
            record.rite.ready_at,
            super::ui::escape(&record.xp_event)
        ));
        for (index, _) in record
            .rite
            .injuries
            .iter()
            .enumerate()
            .filter(|(_, injury)| injury.passed.is_none())
        {
            begin(out, id, d.class_play.revision, "favored_spirits_injury");
            input(
                out,
                "Actual pending injury index",
                "index",
                &index.to_string(),
                "number",
            );
            input(out, "Concentration d20", "die", "", "number");
            out.push_str("<button>Resolve actual rite injury</button></form>");
        }
        begin(out, id, d.class_play.revision, "favored_spirits_complete");
        input(out, "Completion evidence", "source", "", "text");
        checked(
            out,
            "Eight actual uninterrupted hours completed",
            "uninterrupted",
            false,
        );
        out.push_str("<button>Complete actual XP-paid rite</button></form>");
        begin(out, id, d.class_play.revision, "favored_spirits_manage");
        input(out, "Actual event", "operation", "interrupt", "hidden");
        input(out, "Interruption evidence", "source", "", "text");
        checked(out, "Actual interruption occurred", "actual_event", false);
        out.push_str("<button>Interrupt rite (no XP refund)</button></form>");
    } else if !d
        .class_play
        .spirit
        .favored_spirit_protections
        .last()
        .is_some_and(|protection| protection.ended.is_none() && protection.trigger.is_none())
    {
        begin(out, id, d.class_play.revision, "favored_spirits_begin");
        input(out, "Actual rite/activation evidence", "source", "", "text");
        input(
            out,
            "Defensive Concentration d20 if used",
            "die",
            "",
            "number",
        );
        checked(
            out,
            "Actual initial activation threats resolved",
            "threats",
            false,
        );
        checked(out, "SLA activation suppressed", "suppressed", false);
        out.push_str("<button>Begin eight-hour rite (1,000 XP)</button></form>");
    }
    if let Some(protection) = d.class_play.spirit.favored_spirit_protections.last() {
        out.push_str(&format!(
            "<p>Protection created {}; suppressed {}; ended {:?}.</p>",
            protection.created,
            protection.suppressed,
            protection.ended.as_ref().map(|(seconds, _)| seconds)
        ));
        if let Some(trigger) = &protection.trigger {
            out.push_str(&format!(
                "<p>Discharged at {}; Heal CL {}; HP {} to {}; zero scores {:?}; source {}.</p>",
                trigger.seconds,
                trigger.caster_level,
                trigger.hp_before,
                trigger.hp_after,
                trigger.zero_scores,
                super::ui::escape(&trigger.source)
            ));
        } else if protection.ended.is_none() {
            begin(out, id, d.class_play.revision, "favored_spirits_manage");
            out.push_str("<label>Actual event<select name=operation><option value=dismiss>Dismiss (standard action)</option><option value=dispel>Already resolved external dispel</option><option value=suppress>Actual suppression</option><option value=restore>Suppression ending</option></select></label>");
            input(out, "Resolved source evidence", "source", "", "text");
            checked(
                out,
                "Actual source event occurs/was resolved",
                "actual_event",
                false,
            );
            out.push_str("<button>Record actual protection event</button></form>");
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
        "favored_spirits_begin" => {
            let die = f
                .get("die")
                .filter(|value| !value.trim().is_empty())
                .map(|value| value.parse().map_err(|_| "Invalid defensive d20"))
                .transpose()?;
            engine.begin_favored_spirits(
                d,
                value(f, "source")?,
                die,
                f.contains_key("threats"),
                f.contains_key("suppressed"),
            )
        }
        "favored_spirits_complete" => {
            engine.complete_favored_spirits(d, value(f, "source")?, f.contains_key("uninterrupted"))
        }
        "favored_spirits_injury" => engine.resolve_favored_spirits_injury(
            d,
            value(f, "index")?
                .parse()
                .map_err(|_| "Invalid injury index")?,
            number(f, "die")?,
        ),
        "favored_spirits_manage" => engine.manage_favored_spirits(
            d,
            value(f, "operation")?,
            value(f, "source")?,
            f.contains_key("actual_event"),
        ),
        _ => Err("Unknown Favored of the Spirits operation".into()),
    }
}
