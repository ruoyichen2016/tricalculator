//! Native outward spirit circle controls; all work/UI text is English.
use super::form_spec::{FieldBuilder, FieldDef as F, FormCtx, FormSpec};
use super::forms::{number, value, FormError, FormResult};
use pcgen_engine::{
    class_play::PlayResult, spirit_warding::ExternalSpiritDispel, CharacterDraft, Engine,
};
use std::collections::BTreeMap;

const WARDING_PATHS: &[(&str, &str)] = &[
    ("clear", "Clear"),
    ("obscured", "Obscured but line of effect clear"),
    ("blocked", "Blocked"),
];

const WARDING_OPERATIONS: &[(&str, &str)] = &[
    ("dismiss", "Dismiss (standard action)"),
    ("dispel", "Already resolved external dispel"),
    ("suppress", "Actual suppression"),
    ("restore", "Actual suppression ending"),
];

pub(super) fn render(out: &mut String, id: &str, d: &CharacterDraft) {
    if d.level_in_class("Spirit Shaman") < 7 && d.class_play.spirit.spirit_wardings.is_empty() {
        return;
    }
    let mut ui = FormCtx::new(out, id, d.class_play.revision);
    ui.details_intro(
        "Warding of the Spirits — partial native execution",
        "One-minute rite, once daily. Outward ten-foot emanation around the actual touched creature; ten minutes per captured SLA caster level. All creatures in the area receive supported spirit protection. New spirit possession uses the shared source/host/onset boundary. Other mental-control and summoned-entry/contact rules, inward binding, other attack paths and automatic source geometry remain unfinished. Supported native melee/touch/ray attacks apply recipient deflection protection from a sourced AC baseline.",
        |ui| {
            render_rite_controls(ui, d);
            render_active_wardings(ui, d);
            render_circle_baselines(ui);
        },
    );
}

fn render_rite_controls(ui: &mut FormCtx, d: &CharacterDraft) {
    if let Some(record) = d
        .class_play
        .spirit
        .spirit_warding_rites
        .last()
        .filter(|record| record.rite.ended.is_none() && !record.rite.completed)
    {
        ui.p(format!(
            "Center {}; began {}; ready {}.",
            record.center, record.rite.started, record.rite.ready_at
        ));
        for (index, _) in record
            .rite
            .injuries
            .iter()
            .enumerate()
            .filter(|(_, injury)| injury.passed.is_none())
        {
            ui.form(
                FormSpec::new("spirit_warding_injury", "Resolve actual rite injury")
                    .number("Actual pending injury", "index", index.to_string())
                    .number("Concentration d20", "die", ""),
            );
        }
        ui.form_defs(
            "spirit_warding_complete",
            "Complete actual outward ward",
            &[
                F::Text("Completion/contact evidence", "source"),
                F::Check("One actual uninterrupted minute completed", "uninterrupted"),
            ],
        );
        ui.form_defs(
            "spirit_warding_interrupt",
            "Interrupt rite (no refund)",
            &[F::Text("Actual interruption source", "source")],
        );
    } else {
        ui.form_defs(
            "spirit_warding_begin",
            "Begin one-minute rite (daily use)",
            &[
                F::TextVal(
                    "Actual creature center (touch required at completion)",
                    "center",
                    "self",
                ),
                F::Text("Rite/activation evidence", "source"),
                F::Num("Defensive Concentration d20 if used", "die"),
                F::Check("Actual initial activation threats resolved", "threats"),
                F::Check("SLA activation suppressed", "suppressed"),
            ],
        );
    }
}

fn render_active_wardings(ui: &mut FormCtx, d: &CharacterDraft) {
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
        let idx = index.to_string();
        ui.p(format!(
            "Warding {index}: center {}; CL {}; expires {}; suppressed {}.",
            ward.center, ward.caster_level, ward.expires, ward.suppressed
        ));
        ui.form(
            FormSpec::new(
                "spirit_warding_path",
                "Bind actual center-to-recipient path",
            )
            .number("Warding index", "index", &idx)
            .defs(&[
                F::Text("Actual recipient actor", "target"),
                F::Sel("Center-to-recipient path", "path", WARDING_PATHS),
                F::Text("Actual path evidence", "source"),
            ]),
        );
        ui.form(
            FormSpec::new(
                "spirit_warding_dispel",
                "Resolve targeted circle dispel once",
            )
            .number("Actual Warding index", "index", &idx)
            .defs(&[
                F::Text("Unique actual dispel source event", "event"),
                F::Text("External registered dispelling caster", "attacker"),
                F::Num("Actual source caster level", "caster_level"),
                F::Num("Actual dispel d20", "die"),
                F::Text(
                    "Source casting/expenditure and source-to-center path evidence",
                    "source",
                ),
                F::Sel("Actual source-to-center path", "path", WARDING_PATHS),
                F::Check("Greater Dispel Magic (+20 cap, otherwise +10)", "greater"),
                F::Check(
                    "Actual external targeted casting succeeded and action/resources were paid",
                    "casting_resolved",
                ),
            ]),
        );
        ui.form(
            FormSpec::new("spirit_warding_manage", "Record actual ward status event")
                .number("Warding index", "index", idx)
                .defs(&[
                    F::Sel("Actual event", "operation", WARDING_OPERATIONS),
                    F::Text("Resolved source evidence", "source"),
                    F::Check("This event actually occurs/was resolved", "actual_event"),
                ]),
        );
    }
}

fn render_circle_baselines(ui: &mut FormCtx) {
    ui.form_defs(
        "spirit_circle_ac_baseline",
        "Bind recipient deflection baseline",
        &[
            F::Text("Actual recipient actor", "target"),
            F::NumVal(
                "Deflection already included in normal/touch AC",
                "included",
                "0",
            ),
            F::Text("Actual current AC component evidence", "source"),
        ],
    );
    ui.form_defs(
        "spirit_circle_save_baseline",
        "Record actual recipient resistance baseline",
        &[
            F::Text("Actual recipient actor", "target"),
            F::NumVal("Included Fortitude resistance", "fort", "0"),
            F::NumVal("Included Reflex resistance", "reflex", "0"),
            F::NumVal("Included Will resistance", "will", "0"),
            F::Text("Current resistance component evidence", "source"),
        ],
    );
}
pub(super) fn execute(
    engine: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> FormResult<PlayResult> {
    match value(f, "op")? {
        "spirit_warding_dispel" => Ok(engine.dispel_spirit_warding(
            d,
            value(f, "index")?
                .parse()
                .map_err(|_| FormError::invalid_field("Invalid ward index"))?,
            serde_json::from_value(serde_json::Value::String(value(f, "path")?.into()))
                .map_err(|_| FormError::invalid_field("Invalid source path"))?,
            ExternalSpiritDispel {
                event: value(f, "event")?,
                attacker: value(f, "attacker")?,
                caster_level: number(f, "caster_level")?,
                die: number(f, "die")?,
                greater: f.contains_key("greater"),
                source: value(f, "source")?,
                casting_resolved: f.contains_key("casting_resolved"),
            },
        )?),
        "spirit_circle_ac_baseline" => Ok(engine.record_spirit_circle_ac_baseline(
            d,
            value(f, "target")?,
            number(f, "included")?,
            value(f, "source")?,
        )?),
        "spirit_warding_begin" => {
            let die = f
                .get("die")
                .filter(|value| !value.trim().is_empty())
                .map(|value| {
                    value
                        .parse()
                        .map_err(|_| FormError::invalid_field("Invalid defensive d20"))
                })
                .transpose()?;
            Ok(engine.begin_spirit_warding(
                d,
                value(f, "center")?,
                value(f, "source")?,
                die,
                f.contains_key("threats"),
                f.contains_key("suppressed"),
            )?)
        }
        "spirit_warding_complete" => Ok(engine.complete_spirit_warding(
            d,
            value(f, "source")?,
            f.contains_key("uninterrupted"),
        )?),
        "spirit_warding_interrupt" => Ok(engine.interrupt_spirit_warding(d, value(f, "source")?)?),
        "spirit_warding_injury" => Ok(engine.resolve_spirit_warding_injury(
            d,
            value(f, "index")?
                .parse()
                .map_err(|_| FormError::invalid_field("Invalid injury index"))?,
            number(f, "die")?,
        )?),
        "spirit_warding_path" => Ok(engine.record_spirit_warding_path(
            d,
            value(f, "index")?
                .parse()
                .map_err(|_| FormError::invalid_field("Invalid Warding index"))?,
            value(f, "target")?,
            serde_json::from_value(serde_json::Value::String(value(f, "path")?.into()))
                .map_err(|_| FormError::invalid_field("Invalid path"))?,
            value(f, "source")?,
        )?),
        "spirit_warding_manage" => Ok(engine.manage_spirit_warding(
            d,
            value(f, "index")?
                .parse()
                .map_err(|_| FormError::invalid_field("Invalid Warding index"))?,
            value(f, "operation")?,
            value(f, "source")?,
            f.contains_key("actual_event"),
        )?),
        "spirit_circle_save_baseline" => Ok(engine.record_spirit_circle_save_baseline(
            d,
            value(f, "target")?,
            [number(f, "fort")?, number(f, "reflex")?, number(f, "will")?],
            value(f, "source")?,
        )?),
        _ => Err(FormError::invalid_field("Unknown Warding operation")),
    }
}
