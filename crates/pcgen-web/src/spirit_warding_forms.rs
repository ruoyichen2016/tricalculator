//! Native outward spirit circle controls; all work/UI text is English.
use super::forms::{begin, checked, input, number, value};
use pcgen_engine::{class_play::PlayResult, CharacterDraft, Engine};
use std::collections::BTreeMap;
pub(super) fn render(out: &mut String, id: &str, d: &CharacterDraft) {
    if d.level_in_class("Spirit Shaman") < 7 && d.class_play.spirit.spirit_wardings.is_empty() {
        return;
    }
    out.push_str("<details><summary>Warding of the Spirits — partial native execution</summary><p>One-minute rite, once daily. Outward ten-foot emanation around the actual touched creature; ten minutes per captured SLA caster level. All creatures in the area receive supported spirit protection. New spirit possession uses the shared source/host/onset boundary. Other mental-control and summoned-entry/contact rules, inward binding, other attack paths and automatic source geometry remain unfinished. Supported native melee/touch/ray attacks apply recipient deflection protection from a sourced AC baseline.</p>");
    if let Some(record) = d
        .class_play
        .spirit
        .spirit_warding_rites
        .last()
        .filter(|record| record.rite.ended.is_none() && !record.rite.completed)
    {
        out.push_str(&format!(
            "<p>Center {}; began {}; ready {}.</p>",
            super::ui::escape(&record.center),
            record.rite.started,
            record.rite.ready_at
        ));
        for (index, _) in record
            .rite
            .injuries
            .iter()
            .enumerate()
            .filter(|(_, injury)| injury.passed.is_none())
        {
            begin(out, id, d.class_play.revision, "spirit_warding_injury");
            input(
                out,
                "Actual pending injury",
                "index",
                &index.to_string(),
                "number",
            );
            input(out, "Concentration d20", "die", "", "number");
            out.push_str("<button>Resolve actual rite injury</button></form>");
        }
        begin(out, id, d.class_play.revision, "spirit_warding_complete");
        input(out, "Completion/contact evidence", "source", "", "text");
        checked(
            out,
            "One actual uninterrupted minute completed",
            "uninterrupted",
            false,
        );
        out.push_str("<button>Complete actual outward ward</button></form>");
        begin(out, id, d.class_play.revision, "spirit_warding_interrupt");
        input(out, "Actual interruption source", "source", "", "text");
        out.push_str("<button>Interrupt rite (no refund)</button></form>");
    } else {
        begin(out, id, d.class_play.revision, "spirit_warding_begin");
        input(
            out,
            "Actual creature center (touch required at completion)",
            "center",
            "self",
            "text",
        );
        input(out, "Rite/activation evidence", "source", "", "text");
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
        out.push_str("<button>Begin one-minute rite (daily use)</button></form>");
    }
    for (index, ward) in d
        .class_play
        .spirit
        .spirit_wardings
        .iter()
        .enumerate()
        .filter(|(_, ward)| {
            ward.ended.is_none() && ward.expires > d.class_play.scene.encounter.seconds
        })
    {
        out.push_str(&format!(
            "<p>Warding {}: center {}; CL {}; expires {}; suppressed {}.</p>",
            index,
            super::ui::escape(&ward.center),
            ward.caster_level,
            ward.expires,
            ward.suppressed
        ));
        begin(out, id, d.class_play.revision, "spirit_warding_path");
        input(out, "Warding index", "index", &index.to_string(), "number");
        input(out, "Actual recipient actor", "target", "", "text");
        out.push_str("<label>Center-to-recipient path<select name=path><option value=clear>Clear</option><option value=obscured>Obscured but line of effect clear</option><option value=blocked>Blocked</option></select></label>");
        input(out, "Actual path evidence", "source", "", "text");
        out.push_str("<button>Bind actual center-to-recipient path</button></form>");
        begin(out, id, d.class_play.revision, "spirit_warding_dispel");
        input(
            out,
            "Actual Warding index",
            "index",
            &index.to_string(),
            "number",
        );
        for (label, key, kind) in [
            ("Unique actual dispel source event", "event", "text"),
            ("External registered dispelling caster", "attacker", "text"),
            ("Actual source caster level", "caster_level", "number"),
            ("Actual dispel d20", "die", "number"),
            (
                "Source casting/expenditure and source-to-center path evidence",
                "source",
                "text",
            ),
        ] {
            input(out, label, key, "", kind);
        }
        out.push_str("<label>Actual source-to-center path<select name=path><option value=clear>Clear</option><option value=obscured>Obscured but line of effect clear</option><option value=blocked>Blocked</option></select></label>");
        checked(
            out,
            "Greater Dispel Magic (+20 cap, otherwise +10)",
            "greater",
            false,
        );
        checked(
            out,
            "Actual external targeted casting succeeded and action/resources were paid",
            "casting_resolved",
            false,
        );
        out.push_str("<button>Resolve targeted circle dispel once</button></form>");
        begin(out, id, d.class_play.revision, "spirit_warding_manage");
        input(out, "Warding index", "index", &index.to_string(), "number");
        out.push_str("<label>Actual event<select name=operation><option value=dismiss>Dismiss (standard action)</option><option value=dispel>Already resolved external dispel</option><option value=suppress>Actual suppression</option><option value=restore>Actual suppression ending</option></select></label>");
        input(out, "Resolved source evidence", "source", "", "text");
        checked(
            out,
            "This event actually occurs/was resolved",
            "actual_event",
            false,
        );
        out.push_str("<button>Record actual ward status event</button></form>");
    }
    begin(out, id, d.class_play.revision, "spirit_circle_ac_baseline");
    input(out, "Actual recipient actor", "target", "", "text");
    input(
        out,
        "Deflection already included in normal/touch AC",
        "included",
        "0",
        "number",
    );
    input(
        out,
        "Actual current AC component evidence",
        "source",
        "",
        "text",
    );
    out.push_str("<button>Bind recipient deflection baseline</button></form>");
    begin(
        out,
        id,
        d.class_play.revision,
        "spirit_circle_save_baseline",
    );
    input(out, "Actual recipient actor", "target", "", "text");
    for (label, key) in [
        ("Included Fortitude resistance", "fort"),
        ("Included Reflex resistance", "reflex"),
        ("Included Will resistance", "will"),
    ] {
        input(out, label, key, "0", "number");
    }
    input(
        out,
        "Current resistance component evidence",
        "source",
        "",
        "text",
    );
    out.push_str("<button>Record actual recipient resistance baseline</button></form></details>");
}
pub(super) fn execute(
    engine: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> Result<PlayResult, String> {
    match value(f, "op")? {
        "spirit_warding_dispel" => engine.dispel_spirit_warding(
            d,
            value(f, "index")?
                .parse()
                .map_err(|_| "Invalid ward index")?,
            value(f, "event")?,
            value(f, "attacker")?,
            number(f, "caster_level")?,
            number(f, "die")?,
            f.contains_key("greater"),
            serde_json::from_value(serde_json::Value::String(value(f, "path")?.into()))
                .map_err(|_| "Invalid source path")?,
            value(f, "source")?,
            f.contains_key("casting_resolved"),
        ),
        "spirit_circle_ac_baseline" => engine.record_spirit_circle_ac_baseline(
            d,
            value(f, "target")?,
            number(f, "included")?,
            value(f, "source")?,
        ),
        "spirit_warding_begin" => {
            let die = f
                .get("die")
                .filter(|value| !value.trim().is_empty())
                .map(|value| value.parse().map_err(|_| "Invalid defensive d20"))
                .transpose()?;
            engine.begin_spirit_warding(
                d,
                value(f, "center")?,
                value(f, "source")?,
                die,
                f.contains_key("threats"),
                f.contains_key("suppressed"),
            )
        }
        "spirit_warding_complete" => {
            engine.complete_spirit_warding(d, value(f, "source")?, f.contains_key("uninterrupted"))
        }
        "spirit_warding_interrupt" => engine.interrupt_spirit_warding(d, value(f, "source")?),
        "spirit_warding_injury" => engine.resolve_spirit_warding_injury(
            d,
            value(f, "index")?
                .parse()
                .map_err(|_| "Invalid injury index")?,
            number(f, "die")?,
        ),
        "spirit_warding_path" => engine.record_spirit_warding_path(
            d,
            value(f, "index")?
                .parse()
                .map_err(|_| "Invalid Warding index")?,
            value(f, "target")?,
            serde_json::from_value(serde_json::Value::String(value(f, "path")?.into()))
                .map_err(|_| "Invalid path")?,
            value(f, "source")?,
        ),
        "spirit_warding_manage" => engine.manage_spirit_warding(
            d,
            value(f, "index")?
                .parse()
                .map_err(|_| "Invalid Warding index")?,
            value(f, "operation")?,
            value(f, "source")?,
            f.contains_key("actual_event"),
        ),
        "spirit_circle_save_baseline" => engine.record_spirit_circle_save_baseline(
            d,
            value(f, "target")?,
            [number(f, "fort")?, number(f, "reflex")?, number(f, "will")?],
            value(f, "source")?,
        ),
        _ => Err("Unknown Warding operation".into()),
    }
}
