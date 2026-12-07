//! English lifecycle and typed-resistance controls for the self spirit blessing.
use super::form_spec::{FieldBuilder, FieldDef as F, FormCtx, FormSpec};
use super::forms::{number, value, FormError, FormResult};
use pcgen_core::spirit_shaman::SpiritEvidenceKind;
use pcgen_engine::{
    class_play::PlayResult, spirit_shaman::ExternalSpiritDispel, CharacterDraft, Engine,
};
use std::collections::BTreeMap;

const BLESSING_OPERATIONS: &[(&str, &str)] = &[
    ("dismiss", "Dismiss with a standard action"),
    ("dispel", "Record already resolved external dispel"),
    ("suppress", "Record actual suppression"),
    ("restore", "Record suppression ending"),
];

const SPIRIT_CATEGORIES: &[(&str, &str)] = &[
    ("astral", "Astral form/body"),
    ("folk", "Spirit folk"),
    ("telthor", "Telthor"),
    ("spell", "Spell-created spirit"),
    ("clear", "Clear ended additional category"),
];

pub(super) fn render(out: &mut String, id: &str, d: &CharacterDraft) {
    super::spirit_warding_forms::render(out, id, d);
    if d.level_in_class("Spirit Shaman") < 4 && d.class_play.spirit.spirit_blessing.is_none() {
        return;
    }
    let mut ui = FormCtx::new(out, id, d.class_play.revision);
    ui.details_intro(
        "Blessing of the Spirits",
        "Ten-minute self-only rite. Completed protection lasts until dismissed/dispelled; suppression does not recreate an ended blessing. Native spirit-origin spell/SLA saves use the highest resistance bonus. The shared incoming AC query applies the highest sourced deflection bonus against spirits. Other attack paths, mental-control and summoned-contact protection remain incomplete.",
        |ui| {
            render_blessing_lifecycle(ui, d);
            render_possessions(ui, d);
            render_baselines_and_categories(ui);
        },
    );
}

fn render_blessing_lifecycle(ui: &mut FormCtx, d: &CharacterDraft) {
    if let Some(rite) = d
        .class_play
        .spirit
        .spirit_blessing_rites
        .last()
        .filter(|rite| rite.ended.is_none() && !rite.completed)
    {
        ui.p(format!(
            "Rite began at {}; ready at {}. Other actions interrupt the meditative rite. Resolve actual injuries at their event time.",
            rite.started, rite.ready_at
        ));
        for (index, _) in rite
            .injuries
            .iter()
            .enumerate()
            .filter(|(_, injury)| injury.passed.is_none())
        {
            ui.form(
                FormSpec::new("spirit_blessing_injury", "Resolve actual rite injury")
                    .number("Pending injury index", "index", index.to_string())
                    .number("Concentration d20", "die", ""),
            );
        }
        ui.form_defs(
            "spirit_blessing_complete",
            "Complete self rite",
            &[
                F::Check(
                    "Ten uninterrupted minutes actually completed",
                    "uninterrupted",
                ),
                F::Text("Completion evidence", "source"),
            ],
        );
        ui.form_defs(
            "spirit_blessing_interrupt",
            "Interrupt rite",
            &[F::Text("Actual interruption evidence", "source")],
        );
    } else if !d
        .class_play
        .spirit
        .spirit_blessing
        .as_ref()
        .is_some_and(|blessing| blessing.ended.is_none())
    {
        ui.form_defs(
            "spirit_blessing_begin",
            "Begin ten-minute rite (initial full-round action)",
            &[
                F::Text("Rite/activation evidence", "source"),
                F::Num("Defensive Concentration d20, if used", "die"),
                F::Check(
                    "Ordinary initial activation threats resolved",
                    "threats_resolved",
                ),
                F::Check("Spell-like ability suppressed", "suppressed"),
            ],
        );
    }
    if let Some(blessing) = d
        .class_play
        .spirit
        .spirit_blessing
        .as_ref()
        .filter(|blessing| blessing.ended.is_none())
    {
        ui.p(format!(
            "Created at {}; caster level {}; suppressed {}.",
            blessing.created, blessing.caster_level, blessing.suppressed
        ));
        ui.form_defs(
            "spirit_blessing_dispel",
            "Resolve targeted blessing dispel once",
            &[
                F::Text("Unique targeted dispel event", "event"),
                F::Text("External registered caster", "attacker"),
                F::Num("Actual source caster level", "caster_level"),
                F::Num("Dispel d20", "die"),
                F::Text("Successful source casting/expenditure evidence", "source"),
                F::Check(
                    "Source is Greater Dispel Magic (+20 cap, otherwise +10)",
                    "greater",
                ),
                F::Check(
                    "Source casting succeeded and action/resources were actually paid",
                    "casting_resolved",
                ),
            ],
        );
        ui.form_defs(
            "spirit_blessing_manage",
            "Apply blessing status event",
            &[
                F::Sel("Actual event", "operation", BLESSING_OPERATIONS),
                F::Check("This event actually occurs/was resolved", "actual_event"),
                F::Text("Event evidence", "source"),
            ],
        );
    }
    if d.class_play.spirit.spirit_blessing.is_some()
        || !d.class_play.spirit.past_spirit_blessings.is_empty()
    {
        ui.details("Blessing protection history", |ui| {
            for blessing in d
                .class_play
                .spirit
                .past_spirit_blessings
                .iter()
                .chain(d.class_play.spirit.spirit_blessing.iter())
            {
                ui.p(format!(
                    "Blessing created at {}; ended {:?}.",
                    blessing.created,
                    blessing.ended.as_ref().map(|(seconds, _)| seconds)
                ));
                if let Some(history) = &blessing.status_history {
                    ui.status_items(history.iter().map(|event| {
                        format!(
                            "Second {}: protection active {}; source {}.",
                            event.seconds, event.active, event.source
                        )
                    }));
                } else {
                    ui.p("Legacy record: suppression history unavailable. Current state is not proof of historical protection.");
                }
            }
        });
    }
}

fn render_possessions(ui: &mut FormCtx, d: &CharacterDraft) {
    ui.form(
        FormSpec::new(
            "spirit_possession_record",
            "Record actual possession without granting it",
        )
        .note("Record actual possession onset. An active self blessing or covering outward Warding blocks a new spirit possession, but does not expel a life force already present before protection. Re-registering an existing matching event preserves its original source and onset. Native blessing status history determines protection at onset. Legacy missing history, same-second historical order, past spirit-category changes and historical circle range/path/suppression require separate adjudication.")
        .defs(&[
            F::TextVal("Registered host actor", "host", "self"),
            F::Text("Registered possessor actor", "possessor"),
            F::Num("Actual onset encounter second (blank means now)", "began"),
            F::Text("Possession and onset evidence", "source"),
            F::Check("This possession actually exists", "actual_possession"),
        ]),
    );
    for (host, possession) in &d.class_play.spirit.spirit_possessions {
        ui.form(
            FormSpec::new(
                "spirit_possession_end",
                "Record actual possession ending (no new ban)",
            )
            .text("Actual possessed host", "host", host)
            .text(
                "Actual ongoing possessor",
                "possessor",
                &possession.possessor,
            )
            .defs(&[
                F::Text("Actual resolved ending evidence", "source"),
                F::Check(
                    "Possession has actually ended by its own resolved source rules",
                    "actual_end",
                ),
            ]),
        );
    }
    if !d.class_play.spirit.ended_spirit_possessions.is_empty() {
        ui.details("Ended possession history", |ui| {
            ui.status_items(
                d.class_play
                    .spirit
                    .ended_spirit_possessions
                    .iter()
                    .map(|record| {
                        format!(
                            "Host {}; possessor {}; onset {}; ended {}; native Exorcism {}; ending source {}.",
                            record.host,
                            record.possession.possessor,
                            record.possession.recorded_at,
                            record.ended,
                            record.exorcism.as_deref().unwrap_or("none"),
                            record.source
                        )
                    }),
            );
        });
    }
}

fn render_baselines_and_categories(ui: &mut FormCtx) {
    ui.form_defs(
        "spirit_blessing_ac_baseline",
        "Bind current AC deflection baseline",
        &[
            F::NumVal(
                "Deflection bonus already included in derived normal/touch AC",
                "included",
                "0",
            ),
            F::Text("Current AC component evidence", "source"),
        ],
    );
    ui.form(
        FormSpec::new("spirit_blessing_save_baseline", "Bind resistance save baseline")
            .note("Record resistance components already included in actual self save totals. Re-record after those totals/components change. This does not grant a bonus by itself.")
            .defs(&[
                F::NumVal("Included Fortitude resistance", "fort", "0"),
                F::NumVal("Included Reflex resistance", "reflex", "0"),
                F::NumVal("Included Will resistance", "will", "0"),
                F::Text("Current typed-component evidence", "source"),
            ]),
    );
    ui.details_form(
        "Additional spirit-source categories",
        "Record temporary astral/spell-created status before casting; original spirit classification freezes on native spell/SLA records. Creature/body changes invalidate these additional facts.",
        FormSpec::new(
            "spirit_category_evidence",
            "Record actual category without granting it",
        )
        .defs(&[
            F::Text("Registered creature actor", "target"),
            F::Sel("Actual category", "category", SPIRIT_CATEGORIES),
            F::Num(
                "Actual expiration encounter second (required for temporary status)",
                "expires",
            ),
            F::Text("Actual category/source evidence", "source"),
        ]),
    );
}
pub(super) fn execute(
    engine: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> FormResult<PlayResult> {
    match value(f, "op")? {
        "spirit_blessing_dispel" => Ok(engine.dispel_spirit_blessing(
            d,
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
        "spirit_blessing_begin" => {
            let die = f
                .get("die")
                .filter(|v| !v.trim().is_empty())
                .map(|v| {
                    v.parse().map_err(|_| {
                        FormError::invalid_field("Invalid defensive Concentration d20")
                    })
                })
                .transpose()?;
            Ok(engine.begin_spirit_blessing(
                d,
                value(f, "source")?,
                die,
                f.contains_key("threats_resolved"),
                f.contains_key("suppressed"),
            )?)
        }
        "spirit_blessing_complete" => Ok(engine.complete_spirit_blessing(
            d,
            f.contains_key("uninterrupted"),
            value(f, "source")?,
        )?),
        "spirit_blessing_interrupt" => {
            Ok(engine.interrupt_spirit_blessing(d, value(f, "source")?)?)
        }
        "spirit_blessing_injury" => Ok(engine.resolve_spirit_blessing_injury(
            d,
            value(f, "index")?
                .parse()
                .map_err(|_| FormError::invalid_field("Invalid rite injury index"))?,
            number(f, "die")?,
        )?),
        "spirit_blessing_manage" => Ok(engine.manage_spirit_blessing(
            d,
            value(f, "operation")?,
            value(f, "source")?,
            f.contains_key("actual_event"),
        )?),
        "spirit_blessing_ac_baseline" => Ok(engine.record_spirit_ward_ac_baseline(
            d,
            number(f, "included")?,
            value(f, "source")?,
        )?),
        "spirit_blessing_save_baseline" => Ok(engine.record_spirit_ward_save_baseline(
            d,
            [number(f, "fort")?, number(f, "reflex")?, number(f, "will")?],
            value(f, "source")?,
        )?),
        "spirit_category_evidence" => {
            let kind = match value(f, "category")? {
                "astral" => Some(SpiritEvidenceKind::AstralFormOrBody),
                "folk" => Some(SpiritEvidenceKind::SpiritFolk),
                "telthor" => Some(SpiritEvidenceKind::Telthor),
                "spell" => Some(SpiritEvidenceKind::SpellCreatedSpirit),
                "clear" => None,
                _ => return Err(FormError::invalid_field("Unknown spirit category")),
            };
            let expires = f
                .get("expires")
                .filter(|v| !v.trim().is_empty())
                .map(|v| {
                    v.parse::<u64>()
                        .map_err(|_| FormError::invalid_field("Invalid category expiry"))
                })
                .transpose()?;
            Ok(engine.record_spirit_category(
                d,
                value(f, "target")?,
                kind,
                expires,
                value(f, "source")?,
            )?)
        }
        _ => Err(FormError::invalid_field(
            "Unknown spirit blessing operation",
        )),
    }
}
