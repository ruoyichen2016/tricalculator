//! English native XP-paid Favored of the Spirits rite and source events.
use super::{
    form_spec::{FieldBuilder, FieldDef as F, FormCtx, FormSpec},
    forms::{number, value, FormError, FormResult},
};
use pcgen_engine::{class_play::PlayResult, CharacterDraft, Engine};
use std::collections::BTreeMap;

const PROTECTION_OPERATIONS: &[(&str, &str)] = &[
    ("dismiss", "Dismiss (standard action)"),
    ("dispel", "Already resolved external dispel"),
    ("suppress", "Actual suppression"),
    ("restore", "Suppression ending"),
];

pub(super) fn render(out: &mut String, id: &str, d: &CharacterDraft) {
    if d.level_in_class("Spirit Shaman") < 19 && d.class_play.spirit.favored_spirit_rites.is_empty()
    {
        return;
    }
    let mut ui = FormCtx::new(out, id, d.class_play.revision);
    ui.details_intro(
        "Favored of the Spirits — partial native execution",
        "Eight-hour self rite and 1,000 actual XP, with the level floor enforced. Native HP/ability-loss triggers discharge an immediate Heal before death consequences. Heal uses current Spirit Shaman class level. Exceptional bodies, mental-source restoration and complete source/timing handling remain incomplete.",
        |ui| {
            if let Some(record) = d
                .class_play
                .spirit
                .favored_spirit_rites
                .last()
                .filter(|record| record.rite.ended.is_none() && !record.rite.completed)
            {
                ui.p(format!(
                    "Rite began {}; ready {}; actual payment event {}.",
                    record.rite.started, record.rite.ready_at, record.xp_event
                ));
                for (index, _) in record
                    .rite
                    .injuries
                    .iter()
                    .enumerate()
                    .filter(|(_, injury)| injury.passed.is_none())
                {
                    ui.form(
                        FormSpec::new("favored_spirits_injury", "Resolve actual rite injury")
                            .number("Actual pending injury index", "index", index.to_string())
                            .defs(&[F::Num("Concentration d20", "die")]),
                    );
                }
                ui.form_defs(
                    "favored_spirits_complete",
                    "Complete actual XP-paid rite",
                    &[
                        F::Text("Completion evidence", "source"),
                        F::Check(
                            "Eight actual uninterrupted hours completed",
                            "uninterrupted",
                        ),
                    ],
                );
                ui.form(
                    FormSpec::new("favored_spirits_manage", "Interrupt rite (no XP refund)")
                        .hidden("operation", "interrupt")
                        .defs(&[
                            F::Text("Interruption evidence", "source"),
                            F::Check("Actual interruption occurred", "actual_event"),
                        ]),
                );
            } else if !d
                .class_play
                .spirit
                .favored_spirit_protections
                .last()
                .is_some_and(|protection| {
                    protection.ended.is_none() && protection.trigger.is_none()
                })
            {
                ui.form_defs(
                    "favored_spirits_begin",
                    "Begin eight-hour rite (1,000 XP)",
                    &[
                        F::Text("Actual rite/activation evidence", "source"),
                        F::Num("Defensive Concentration d20 if used", "die"),
                        F::Check("Actual initial activation threats resolved", "threats"),
                        F::Check("SLA activation suppressed", "suppressed"),
                    ],
                );
            }
            if let Some(protection) = d.class_play.spirit.favored_spirit_protections.last() {
                ui.p(format!(
                    "Protection created {}; suppressed {}; ended {:?}.",
                    protection.created,
                    protection.suppressed,
                    protection.ended.as_ref().map(|(seconds, _)| seconds)
                ));
                if let Some(trigger) = &protection.trigger {
                    ui.p(format!(
                        "Discharged at {}; Heal CL {}; HP {} to {}; zero scores {:?}; source {}.",
                        trigger.seconds,
                        trigger.caster_level,
                        trigger.hp_before,
                        trigger.hp_after,
                        trigger.zero_scores,
                        trigger.source
                    ));
                } else if protection.ended.is_none() {
                    ui.form_defs(
                        "favored_spirits_manage",
                        "Record actual protection event",
                        &[
                            F::Sel("Actual event", "operation", PROTECTION_OPERATIONS),
                            F::Text("Resolved source evidence", "source"),
                            F::Check("Actual source event occurs/was resolved", "actual_event"),
                        ],
                    );
                }
            }
        },
    );
}

pub(super) fn execute(
    engine: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> FormResult<PlayResult> {
    match value(f, "op")? {
        "favored_spirits_begin" => {
            let die = f
                .get("die")
                .filter(|value| !value.trim().is_empty())
                .map(|value| {
                    value
                        .parse()
                        .map_err(|_| FormError::invalid_field("Invalid defensive d20"))
                })
                .transpose()?;
            Ok(engine.begin_favored_spirits(
                d,
                value(f, "source")?,
                die,
                f.contains_key("threats"),
                f.contains_key("suppressed"),
            )?)
        }
        "favored_spirits_complete" => Ok(engine.complete_favored_spirits(
            d,
            value(f, "source")?,
            f.contains_key("uninterrupted"),
        )?),
        "favored_spirits_injury" => Ok(engine.resolve_favored_spirits_injury(
            d,
            value(f, "index")?
                .parse()
                .map_err(|_| FormError::invalid_field("Invalid injury index"))?,
            number(f, "die")?,
        )?),
        "favored_spirits_manage" => Ok(engine.manage_favored_spirits(
            d,
            value(f, "operation")?,
            value(f, "source")?,
            f.contains_key("actual_event"),
        )?),
        _ => Err(FormError::invalid_field(
            "Unknown Favored of the Spirits operation",
        )),
    }
}
