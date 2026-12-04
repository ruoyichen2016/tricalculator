//! English lifecycle and typed-resistance controls for the self spirit blessing.
use super::forms::{begin, checked, input, number, value};
use pcgen_core::spirit_shaman::SpiritEvidenceKind;
use pcgen_engine::{class_play::PlayResult, CharacterDraft, Engine};
use std::collections::BTreeMap;
pub(super) fn render(out: &mut String, id: &str, d: &CharacterDraft) {
    super::spirit_warding_forms::render(out, id, d);
    if d.level_in_class("Spirit Shaman") < 4 && d.class_play.spirit.spirit_blessing.is_none() {
        return;
    }
    out.push_str("<details><summary>Blessing of the Spirits</summary><p>Ten-minute self-only rite. Completed protection lasts until dismissed/dispelled; suppression does not recreate an ended blessing. Native spirit-origin spell/SLA saves use the highest resistance bonus. The shared incoming AC query applies the highest sourced deflection bonus against spirits. Other attack paths, mental-control and summoned-contact protection remain incomplete.</p>");
    if let Some(rite) = d
        .class_play
        .spirit
        .spirit_blessing_rites
        .last()
        .filter(|rite| rite.ended.is_none() && !rite.completed)
    {
        out.push_str(&format!("<p>Rite began at {}; ready at {}. Other actions interrupt the meditative rite. Resolve actual injuries at their event time.</p>",rite.started,rite.ready_at));
        for (index, _injury) in rite
            .injuries
            .iter()
            .enumerate()
            .filter(|(_, injury)| injury.passed.is_none())
        {
            begin(out, id, d.class_play.revision, "spirit_blessing_injury");
            input(
                out,
                "Pending injury index",
                "index",
                &index.to_string(),
                "number",
            );
            input(out, "Concentration d20", "die", "", "number");
            out.push_str("<button>Resolve actual rite injury</button></form>");
        }
        begin(out, id, d.class_play.revision, "spirit_blessing_complete");
        checked(
            out,
            "Ten uninterrupted minutes actually completed",
            "uninterrupted",
            false,
        );
        input(out, "Completion evidence", "source", "", "text");
        out.push_str("<button>Complete self rite</button></form>");
        begin(out, id, d.class_play.revision, "spirit_blessing_interrupt");
        input(out, "Actual interruption evidence", "source", "", "text");
        out.push_str("<button>Interrupt rite</button></form>");
    } else if !d
        .class_play
        .spirit
        .spirit_blessing
        .as_ref()
        .is_some_and(|blessing| blessing.ended.is_none())
    {
        begin(out, id, d.class_play.revision, "spirit_blessing_begin");
        input(out, "Rite/activation evidence", "source", "", "text");
        input(
            out,
            "Defensive Concentration d20, if used",
            "die",
            "",
            "number",
        );
        checked(
            out,
            "Ordinary initial activation threats resolved",
            "threats_resolved",
            false,
        );
        checked(out, "Spell-like ability suppressed", "suppressed", false);
        out.push_str("<button>Begin ten-minute rite (initial full-round action)</button></form>");
    }
    if let Some(blessing) = d
        .class_play
        .spirit
        .spirit_blessing
        .as_ref()
        .filter(|blessing| blessing.ended.is_none())
    {
        out.push_str(&format!(
            "<p>Created at {}; caster level {}; suppressed {}.</p>",
            blessing.created, blessing.caster_level, blessing.suppressed
        ));
        begin(out, id, d.class_play.revision, "spirit_blessing_dispel");
        for (label, key, kind) in [
            ("Unique targeted dispel event", "event", "text"),
            ("External registered caster", "attacker", "text"),
            ("Actual source caster level", "caster_level", "number"),
            ("Dispel d20", "die", "number"),
            (
                "Successful source casting/expenditure evidence",
                "source",
                "text",
            ),
        ] {
            input(out, label, key, "", kind);
        }
        checked(
            out,
            "Source is Greater Dispel Magic (+20 cap, otherwise +10)",
            "greater",
            false,
        );
        checked(
            out,
            "Source casting succeeded and action/resources were actually paid",
            "casting_resolved",
            false,
        );
        out.push_str("<button>Resolve targeted blessing dispel once</button></form>");
        begin(out, id, d.class_play.revision, "spirit_blessing_manage");
        out.push_str("<label>Actual event<select name=\"operation\"><option value=\"dismiss\">Dismiss with a standard action</option><option value=\"dispel\">Record already resolved external dispel</option><option value=\"suppress\">Record actual suppression</option><option value=\"restore\">Record suppression ending</option></select></label>");
        checked(
            out,
            "This event actually occurs/was resolved",
            "actual_event",
            false,
        );
        input(out, "Event evidence", "source", "", "text");
        out.push_str("<button>Apply blessing status event</button></form>");
    }
    if d.class_play.spirit.spirit_blessing.is_some()
        || !d.class_play.spirit.past_spirit_blessings.is_empty()
    {
        out.push_str("<details><summary>Blessing protection history</summary>");
        for blessing in d
            .class_play
            .spirit
            .past_spirit_blessings
            .iter()
            .chain(d.class_play.spirit.spirit_blessing.iter())
        {
            out.push_str(&format!(
                "<p>Blessing created at {}; ended {:?}.</p>",
                blessing.created,
                blessing.ended.as_ref().map(|(seconds, _)| seconds)
            ));
            if let Some(history) = &blessing.status_history {
                for event in history {
                    out.push_str(&format!(
                        "<p>Second {}: protection active {}; source {}.</p>",
                        event.seconds,
                        event.active,
                        super::ui::escape(&event.source)
                    ));
                }
            } else {
                out.push_str("<p>Legacy record: suppression history unavailable. Current state is not proof of historical protection.</p>");
            }
        }
        out.push_str("</details>");
    }
    begin(out, id, d.class_play.revision, "spirit_possession_record");
    out.push_str("<p>Record actual possession onset. An active self blessing or covering outward Warding blocks a new spirit possession, but does not expel a life force already present before protection. Re-registering an existing matching event preserves its original source and onset. Native blessing status history determines protection at onset. Legacy missing history, same-second historical order, past spirit-category changes and historical circle range/path/suppression require separate adjudication.</p>");
    input(out, "Registered host actor", "host", "self", "text");
    input(out, "Registered possessor actor", "possessor", "", "text");
    input(
        out,
        "Actual onset encounter second (blank means now)",
        "began",
        "",
        "number",
    );
    input(out, "Possession and onset evidence", "source", "", "text");
    checked(
        out,
        "This possession actually exists",
        "actual_possession",
        false,
    );
    out.push_str("<button>Record actual possession without granting it</button></form>");
    for (host, possession) in &d.class_play.spirit.spirit_possessions {
        begin(out, id, d.class_play.revision, "spirit_possession_end");
        input(out, "Actual possessed host", "host", host, "text");
        input(
            out,
            "Actual ongoing possessor",
            "possessor",
            &possession.possessor,
            "text",
        );
        input(out, "Actual resolved ending evidence", "source", "", "text");
        checked(
            out,
            "Possession has actually ended by its own resolved source rules",
            "actual_end",
            false,
        );
        out.push_str("<button>Record actual possession ending (no new ban)</button></form>");
    }
    if !d.class_play.spirit.ended_spirit_possessions.is_empty() {
        out.push_str("<details><summary>Ended possession history</summary>");
        for record in &d.class_play.spirit.ended_spirit_possessions {
            out.push_str(&format!("<p>Host {}; possessor {}; onset {}; ended {}; native Exorcism {}; ending source {}.</p>",super::ui::escape(&record.host),super::ui::escape(&record.possession.possessor),record.possession.recorded_at,record.ended,record.exorcism.as_deref().map(super::ui::escape).unwrap_or_else(||"none".into()),super::ui::escape(&record.source)));
        }
        out.push_str("</details>");
    }
    begin(
        out,
        id,
        d.class_play.revision,
        "spirit_blessing_ac_baseline",
    );
    input(
        out,
        "Deflection bonus already included in derived normal/touch AC",
        "included",
        "0",
        "number",
    );
    input(out, "Current AC component evidence", "source", "", "text");
    out.push_str("<button>Bind current AC deflection baseline</button></form>");
    begin(
        out,
        id,
        d.class_play.revision,
        "spirit_blessing_save_baseline",
    );
    out.push_str("<p>Record resistance components already included in actual self save totals. Re-record after those totals/components change. This does not grant a bonus by itself.</p>");
    for (label, key) in [
        ("Included Fortitude resistance", "fort"),
        ("Included Reflex resistance", "reflex"),
        ("Included Will resistance", "will"),
    ] {
        input(out, label, key, "0", "number");
    }
    input(
        out,
        "Current typed-component evidence",
        "source",
        "",
        "text",
    );
    out.push_str("<button>Bind resistance save baseline</button></form>");
    out.push_str("<details><summary>Additional spirit-source categories</summary><p>Record temporary astral/spell-created status before casting; original spirit classification freezes on native spell/SLA records. Creature/body changes invalidate these additional facts.</p>");
    begin(out, id, d.class_play.revision, "spirit_category_evidence");
    input(out, "Registered creature actor", "target", "", "text");
    out.push_str("<label>Actual category<select name=\"category\"><option value=\"astral\">Astral form/body</option><option value=\"folk\">Spirit folk</option><option value=\"telthor\">Telthor</option><option value=\"spell\">Spell-created spirit</option><option value=\"clear\">Clear ended additional category</option></select></label>");
    input(
        out,
        "Actual expiration encounter second (required for temporary status)",
        "expires",
        "",
        "number",
    );
    input(out, "Actual category/source evidence", "source", "", "text");
    out.push_str(
        "<button>Record actual category without granting it</button></form></details></details>",
    );
}
pub(super) fn execute(
    engine: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> Result<PlayResult, String> {
    match value(f, "op")? {
        "spirit_blessing_dispel" => engine.dispel_spirit_blessing(
            d,
            value(f, "event")?,
            value(f, "attacker")?,
            number(f, "caster_level")?,
            number(f, "die")?,
            f.contains_key("greater"),
            value(f, "source")?,
            f.contains_key("casting_resolved"),
        ),
        "spirit_blessing_begin" => {
            let die = f
                .get("die")
                .filter(|v| !v.trim().is_empty())
                .map(|v| v.parse().map_err(|_| "Invalid defensive Concentration d20"))
                .transpose()?;
            engine.begin_spirit_blessing(
                d,
                value(f, "source")?,
                die,
                f.contains_key("threats_resolved"),
                f.contains_key("suppressed"),
            )
        }
        "spirit_blessing_complete" => {
            engine.complete_spirit_blessing(d, f.contains_key("uninterrupted"), value(f, "source")?)
        }
        "spirit_blessing_interrupt" => engine.interrupt_spirit_blessing(d, value(f, "source")?),
        "spirit_blessing_injury" => engine.resolve_spirit_blessing_injury(
            d,
            value(f, "index")?
                .parse()
                .map_err(|_| "Invalid rite injury index")?,
            number(f, "die")?,
        ),
        "spirit_blessing_manage" => engine.manage_spirit_blessing(
            d,
            value(f, "operation")?,
            value(f, "source")?,
            f.contains_key("actual_event"),
        ),
        "spirit_blessing_ac_baseline" => {
            engine.record_spirit_ward_ac_baseline(d, number(f, "included")?, value(f, "source")?)
        }
        "spirit_blessing_save_baseline" => engine.record_spirit_ward_save_baseline(
            d,
            [number(f, "fort")?, number(f, "reflex")?, number(f, "will")?],
            value(f, "source")?,
        ),
        "spirit_category_evidence" => {
            let kind = match value(f, "category")? {
                "astral" => Some(SpiritEvidenceKind::AstralFormOrBody),
                "folk" => Some(SpiritEvidenceKind::SpiritFolk),
                "telthor" => Some(SpiritEvidenceKind::Telthor),
                "spell" => Some(SpiritEvidenceKind::SpellCreatedSpirit),
                "clear" => None,
                _ => return Err("Unknown spirit category".into()),
            };
            let expires = f
                .get("expires")
                .filter(|v| !v.trim().is_empty())
                .map(|v| v.parse::<u64>().map_err(|_| "Invalid category expiry"))
                .transpose()?;
            engine.record_spirit_category(
                d,
                value(f, "target")?,
                kind,
                expires,
                value(f, "source")?,
            )
        }
        _ => Err("Unknown spirit blessing operation".into()),
    }
}
