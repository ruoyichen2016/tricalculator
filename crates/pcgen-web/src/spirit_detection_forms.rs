//! English controls for native Detect Spirits cone observations.
use super::form_spec::{FieldBuilder, FieldDef as F, FormCtx, FormSpec};
use super::forms::{number, value};
use pcgen_core::spirit_shaman::{SpiritDetection, SpiritEvidenceKind, SpiritObservation};
use pcgen_engine::{
    class_play::PlayResult,
    spirit_detection::{DetectSpiritsStartRequest, ExternalSpiritDispel, SpiritResidualAuraRecord},
    CharacterDraft, Engine,
};
use std::collections::BTreeMap;

const OBSERVATION_CATEGORIES: &[(&str, &str)] = &[
    ("", "Creature type/subtype only"),
    ("astral", "Astral form/body"),
    ("folk", "Spirit folk"),
    ("telthor", "Telthor"),
    ("spell", "Spell-created spirit"),
];

const RESIDUAL_PLANES: &[(&str, &str)] = &[("material", "Material"), ("ethereal", "Ethereal")];

fn add_observation_fields(form: FormSpec, d: &CharacterDraft) -> FormSpec {
    let actors = d
        .class_play
        .scene
        .actors
        .iter()
        .enumerate()
        .filter(|(_, (target, actor))| {
            target.as_str() != "self"
                && !actor.dead
                && actor.body != pcgen_core::class_play::TargetBody::Object
        });
    let residuals = d
        .class_play
        .spirit
        .spirit_residual_auras
        .iter()
        .enumerate()
        .filter(|(_, (_, residual))| residual.expires > d.class_play.scene.encounter.seconds);
    form.paragraph("Include every known spirit in the studied cone. Record actual geometry, barriers and sight; invisibility does not erase its aura, and detecting an aura does not grant vision or remove attack concealment. Additional spirit categories require their actual source.")
        .for_each(actors, |f, (index, (target, _))| {
            let prefix = format!("spirit_observe_{index}_");
            f.details(target, |g| {
                g.prefixed(
                    &prefix,
                    &[
                        F::Check("This actor is within the studied cone", "cone"),
                        F::Check("Actor actually in line of sight", "sight"),
                        F::Check("Blocked by a lead sheet", "lead"),
                        F::NumVal("Stone barrier inches", "stone", "0"),
                        F::NumVal("Metal barrier inches", "metal", "0"),
                        F::NumVal("Wood/dirt barrier inches", "wood", "0"),
                        F::Text("Cone/barrier/sight evidence", "source"),
                        F::Sel(
                            "Additional spirit category",
                            "category",
                            OBSERVATION_CATEGORIES,
                        ),
                        F::Text("Additional category evidence", "extra_source"),
                    ],
                )
            })
        })
        .for_each(residuals, |f, (index, (identity, residual))| {
            let prefix = format!("spirit_residual_observe_{index}_");
            f.details(format!("Dim residual {identity}"), |g| {
                g.paragraph(format!(
                    "Fixed location ({},{}), {:?}; expires at {}.",
                    residual.x, residual.y, residual.plane, residual.expires
                ))
                .prefixed(
                    &prefix,
                    &[
                        F::Check("Residual location is within the studied cone", "cone"),
                        F::Check("Residual location is in line of sight", "sight"),
                        F::Check("Blocked by lead sheet", "lead"),
                        F::NumVal("Stone barrier inches", "stone", "0"),
                        F::NumVal("Metal barrier inches", "metal", "0"),
                        F::NumVal("Wood/dirt barrier inches", "wood", "0"),
                        F::Text("Current cone/barrier/sight evidence", "source"),
                    ],
                )
            })
        })
}

fn observations(
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> Result<Vec<SpiritObservation>, String> {
    let mut result = Vec::new();
    for (index, (target, actor)) in d.class_play.scene.actors.iter().enumerate() {
        if target == "self"
            || actor.dead
            || actor.body == pcgen_core::class_play::TargetBody::Object
        {
            continue;
        }
        let key = |suffix: &str| format!("spirit_observe_{index}_{suffix}");
        if !f.contains_key(&key("cone")) {
            continue;
        }
        let kind = match f.get(&key("category")).map(String::as_str).unwrap_or("") {
            "" => None,
            "astral" => Some(SpiritEvidenceKind::AstralFormOrBody),
            "folk" => Some(SpiritEvidenceKind::SpiritFolk),
            "telthor" => Some(SpiritEvidenceKind::Telthor),
            "spell" => Some(SpiritEvidenceKind::SpellCreatedSpirit),
            _ => return Err("Unknown additional spirit category".into()),
        };
        let additional = kind
            .map(|kind| value(f, &key("extra_source")).map(|source| (kind, source.into())))
            .transpose()?;
        result.push(SpiritObservation {
            target: target.clone(),
            source: value(f, &key("source"))?.into(),
            within_cone: true,
            in_line_of_sight: f.contains_key(&key("sight")),
            stone_inches: number(f, &key("stone"))?,
            metal_inches: number(f, &key("metal"))?,
            wood_or_dirt_inches: number(f, &key("wood"))?,
            lead_sheet: f.contains_key(&key("lead")),
            additional,
        });
    }
    for (index, (identity, residual)) in
        d.class_play.spirit.spirit_residual_auras.iter().enumerate()
    {
        if residual.expires <= d.class_play.scene.encounter.seconds {
            continue;
        }
        let key = |suffix: &str| format!("spirit_residual_observe_{index}_{suffix}");
        if !f.contains_key(&key("cone")) {
            continue;
        }
        result.push(SpiritObservation {
            target: identity.clone(),
            source: value(f, &key("source"))?.into(),
            within_cone: true,
            in_line_of_sight: f.contains_key(&key("sight")),
            stone_inches: number(f, &key("stone"))?,
            metal_inches: number(f, &key("metal"))?,
            wood_or_dirt_inches: number(f, &key("wood"))?,
            lead_sheet: f.contains_key(&key("lead")),
            additional: None,
        });
    }
    Ok(result)
}

pub(super) fn render(out: &mut String, id: &str, d: &CharacterDraft) {
    if d.level_in_class("Spirit Shaman") < 3 && d.class_play.spirit.spirit_detection.is_none() {
        return;
    }
    let mut ui = FormCtx::new(out, id, d.class_play.revision);
    render_guide_magic(&mut ui, d);
    render_detect_spirits(&mut ui, d);
}

fn render_guide_magic(ui: &mut FormCtx, d: &CharacterDraft) {
    let level = d.level_in_class("Spirit Shaman");
    if level >= 10 {
        for (kind, guided) in [
            (
                "detect_magic",
                d.class_play
                    .combat
                    .tactics
                    .spellthief_detect_magic
                    .as_ref()
                    .map(|session| session.guide_source.is_some()),
            ),
            (
                "detect_evil",
                d.class_play
                    .combat
                    .tactics
                    .paladin_evil_detection
                    .as_ref()
                    .map(|session| session.guide_source.is_some()),
            ),
        ] {
            if let Some(guided) = guided {
                ui.p(format!(
                    "Guide Magic / {kind}: guide maintains concentration {guided}. Original duration and staged study remain."
                ));
                if guided {
                    ui.form(
                        FormSpec::new(
                            "spirit_guide_class_resume",
                            "Return own detection concentration (standard action)",
                        )
                        .hidden("detection", kind)
                        .defs(&[
                            F::Text("Actual handover/assignment evidence", "source"),
                            F::Num(
                                "Shaman grapple/pin maintenance d20 if applicable",
                                "grapple_die",
                            ),
                            F::TextVal(
                                "Actual handover environmental checks (JSON array)",
                                "handover_environment",
                                "[]",
                            ),
                        ]),
                    );
                } else {
                    ui.form(
                        FormSpec::new(
                            "spirit_guide_class_assign",
                            "Assign guide to this detection (free action)",
                        )
                        .hidden("detection", kind)
                        .defs(&[
                            F::Text("Actual handover/assignment evidence", "source"),
                            F::Check("Guide Magic is suppressed", "suppressed"),
                        ]),
                    );
                }
            }
        }
    }
    if level >= 10 || !d.class_play.spirit.guide_magic_suppressions.is_empty() {
        ui.details_intro(
            "Guide Magic source suppression",
            "The supernatural ability can be suppressed; the internal guide is not a targetable creature. A lost concentration effect ends and does not return when suppression ends. Record each independent source separately.",
            |ui| {
                ui.form_defs(
                    "spirit_guide_suppression",
                    "Record Guide Magic source event",
                    &[
                        F::Text("Unique actual suppression-instance identity", "event"),
                        F::Text("Actual supernatural-source event evidence", "source"),
                        F::CheckVal(
                            "This source begins suppressing Guide Magic (uncheck only to end this exact instance)",
                            "suppressed",
                            true,
                        ),
                        F::Check("Actual source event has been resolved", "actual_event"),
                    ],
                );
                ui.status_items(
                    d.class_play
                        .spirit
                        .guide_magic_suppressions
                        .iter()
                        .map(|record| {
                            format!(
                                "Source {}; began {}; ended {:?}; interrupted spirit detections {}; interrupted Augment Familiar spells {}; interrupted Magic/Evil detections {}/{}; evidence {}.",
                                record.event,
                                record.started,
                                record.ended.as_ref().map(|(seconds, _)| seconds),
                                record.interrupted_detections.len(),
                                record.interrupted_augments.len(),
                                record.interrupted_magic.len(),
                                record.interrupted_evil.len(),
                                record.source
                            )
                        }),
                );
            },
        );
    }
}

fn render_detect_spirits(ui: &mut FormCtx, d: &CharacterDraft) {
    ui.p("Detect Spirits uses registered actual self Hit Dice as its default SLA caster level, adjusted for negative levels and Hamper Magic. Class spellcasting CL and level adjustment do not replace HD.");
    ui.details_intro(
        "Detect Spirits",
        "At-will spell-like 60-foot cone, concentration up to one minute per caster level. First round: presence; second: count/strongest; third: strength/location or direction without sight. A good observer may be stunned by an overwhelming active spirit. Dim residual auras never cause that stun. Complete cone discovery and Guide Magic remain incomplete.",
        |ui| {
            ui.details_form(
                "Record a destroyed spirit's lingering aura",
                "",
                FormSpec::new("spirit_detect_residual", "Record one immutable residual").defs(&[
                    F::Text("Unique residual identity (not an actor ID)", "aura_id"),
                    F::Num(
                        "Original strength: 1 faint, 2 moderate, 3 strong, 4 overwhelming",
                        "power",
                    ),
                    F::Num("Actual destruction encounter second", "ended_at"),
                    F::Num("Fixed source location x", "x"),
                    F::Num("Fixed source location y", "y"),
                    F::Num("One frozen duration d6", "die"),
                    F::Text(
                        "Destroyed spirit and original power/location evidence",
                        "source",
                    ),
                    F::Sel("Source plane", "plane", RESIDUAL_PLANES),
                    F::Check(
                        "The spirit was actually destroyed here; this is not ordinary travel",
                        "destroyed",
                    ),
                ]),
            );
            if let Some(session) = &d.class_play.spirit.spirit_detection {
                render_active_detection(ui, d, session);
            } else {
                ui.form(add_observation_fields(
                    FormSpec::new(
                        "spirit_detect_start",
                        "Activate and report first round (standard action)",
                    )
                    .defs(&[
                        F::Text("Studied cone-area identity", "area"),
                        F::Num("Defensive Concentration d20, if used", "defensive_die"),
                        F::TextVal(
                            "Actual activation injuries (JSON array)",
                            "activation_injuries",
                            "[]",
                        ),
                        F::TextVal(
                            "Actual environmental checks (JSON array)",
                            "activation_environment",
                            "[]",
                        ),
                        F::Check(
                            "Ordinary activation threats and interruptions resolved",
                            "threats_resolved",
                        ),
                        F::Check("Spell-like power suppressed", "suppressed"),
                    ]),
                    d,
                ));
            }
        },
    );
}

fn render_active_detection(ui: &mut FormCtx, d: &CharacterDraft, session: &SpiritDetection) {
    ui.details_form(
        "External targeted dispel",
        "Ordinary or Greater Dispel Magic aimed at this SLA. Confirm its source casting succeeded and paid its action/resources. This does not dispel the supernatural Guide Magic ability.",
        FormSpec::new("spirit_detect_dispel", "Resolve dispel check once").defs(&[
            F::Text("Unique source dispel event", "event"),
            F::Text("External registered caster", "attacker"),
            F::Num("Actual external caster level", "caster_level"),
            F::Num("Dispel check d20", "die"),
            F::Text("Source casting and expenditure evidence", "source"),
            F::Check(
                "Source is Greater Dispel Magic (+20 cap, otherwise +10)",
                "greater",
            ),
            F::Check(
                "Actual targeted dispel casting succeeded and resources were paid",
                "casting_resolved",
            ),
        ]),
    );
    if session.guide_source.is_some() {
        ui.p("Guide Magic maintains this SLA: no shaman standard action or injury/grapple check. Observe each new cone study round separately.");
        ui.form_defs(
            "spirit_guide_resume",
            "Resume own concentration (standard action, no aura report)",
            &[
                F::Text("Actual handover evidence", "source"),
                F::Num(
                    "Shaman grapple/pin maintenance Concentration d20, if applicable",
                    "grapple_die",
                ),
                F::TextVal(
                    "Actual handover environmental checks (JSON array)",
                    "handover_environment",
                    "[]",
                ),
            ],
        );
    } else if d.level_in_class("Spirit Shaman") >= 10 {
        ui.form_defs(
            "spirit_guide_detect",
            "Assign spirit guide (free action)",
            &[
                F::Text("Guide Magic assignment evidence", "source"),
                F::Check("Guide Magic is suppressed", "suppressed"),
            ],
        );
    }
    ui.p(format!(
        "Study round {}; next round at {}; maximum expiry {}.",
        session.rounds, session.next_study, session.expires
    ));
    for (index, injury) in session
        .injuries
        .iter()
        .enumerate()
        .filter(|(_, injury)| injury.passed.is_none())
    {
        ui.form(
            FormSpec::new("spirit_detect_injury", "Resolve injury concentration")
                .number("Pending actual injury index", "index", index.to_string())
                .number("Concentration d20", "die", "")
                .footer(format!(
                    "Damage {}, continuous {}. Existing damage is not applied again.",
                    injury.damage, injury.continuous
                )),
        );
    }
    let study_submit = if session.guide_source.is_some() {
        "Report next guide-maintained observation round"
    } else {
        "Study next concentration round (standard action)"
    };
    ui.form(add_observation_fields(
        FormSpec::new("spirit_detect_study", study_submit)
            .when(session.guide_source.is_none(), |f| {
                f.text(
                    "Actual maintenance environmental checks (JSON array)",
                    "maintenance_environment",
                    "[]",
                )
            })
            .text(
                "Current cone-area identity (change when studying a different area)",
                "area",
                &session.area,
            )
            .number(
                "Grappled/pinned maintenance Concentration d20, if applicable",
                "grapple_die",
                "",
            )
            .check("Spell-like power suppressed", "suppressed"),
        d,
    ));
    ui.action("spirit_detect_end", "End Detect Spirits");
}
pub(super) fn execute(
    engine: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> Result<PlayResult, String> {
    let optional = |key: &str| -> Result<Option<u32>, String> {
        f.get(key)
            .filter(|v| !v.trim().is_empty())
            .map(|v| v.parse().map_err(|_| format!("Invalid {key} d20")))
            .transpose()
    };
    match value(f, "op")? {
        "spirit_guide_class_assign" => engine.guide_class_detection(
            d,
            value(f, "detection")?,
            value(f, "source")?,
            f.contains_key("suppressed"),
        ),
        "spirit_guide_class_resume" => {
            let environment: Vec<pcgen_core::spelltheft::SpellLikeEnvironmentCheck> =
                serde_json::from_str(
                    f.get("handover_environment")
                        .map(String::as_str)
                        .unwrap_or("[]"),
                )
                .map_err(|error| format!("Invalid handover environment: {error}"))?;
            engine.resume_class_detection_with_environment(
                d,
                value(f, "detection")?,
                value(f, "source")?,
                optional("grapple_die")?,
                &environment,
            )
        }
        "spirit_guide_suppression" => engine.record_guide_magic_suppression(
            d,
            value(f, "event")?,
            f.contains_key("suppressed"),
            value(f, "source")?,
            f.contains_key("actual_event"),
        ),
        "spirit_detect_dispel" => engine.dispel_detect_spirits_with_kind(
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
        ),
        "spirit_guide_resume" => {
            let die = f
                .get("grapple_die")
                .filter(|v| !v.trim().is_empty())
                .map(|v| v.parse().map_err(|_| "Invalid grapple maintenance die"))
                .transpose()?;
            let environment: Vec<pcgen_core::spelltheft::SpellLikeEnvironmentCheck> =
                serde_json::from_str(
                    f.get("handover_environment")
                        .map(String::as_str)
                        .unwrap_or("[]"),
                )
                .map_err(|error| format!("Invalid handover environment: {error}"))?;
            engine.resume_detect_spirits_with_environment(d, value(f, "source")?, die, &environment)
        }
        "spirit_guide_detect" => {
            engine.guide_detect_spirits(d, value(f, "source")?, f.contains_key("suppressed"))
        }
        "spirit_detect_residual" => engine.record_spirit_residual_aura(
            d,
            SpiritResidualAuraRecord {
                id: value(f, "aura_id")?,
                original_power: number(f, "power")?,
                ended_at: value(f, "ended_at")?
                    .parse()
                    .map_err(|_| "Invalid spirit destruction time")?,
                x: value(f, "x")?.parse().map_err(|_| "Invalid residual x")?,
                y: value(f, "y")?.parse().map_err(|_| "Invalid residual y")?,
                plane: serde_json::from_value(serde_json::Value::String(value(f, "plane")?.into()))
                    .map_err(|_| "Invalid residual plane")?,
                die: number(f, "die")?,
                destroyed_spirit_confirmed: f.contains_key("destroyed"),
                source: value(f, "source")?,
            },
        ),
        "spirit_detect_start" => {
            let injuries: Vec<pcgen_core::spelltheft::SpellLikeActivationInjury> =
                serde_json::from_str(
                    f.get("activation_injuries")
                        .map(String::as_str)
                        .unwrap_or("[]"),
                )
                .map_err(|error| format!("Invalid activation injuries: {error}"))?;
            let environment: Vec<pcgen_core::spelltheft::SpellLikeEnvironmentCheck> =
                serde_json::from_str(
                    f.get("activation_environment")
                        .map(String::as_str)
                        .unwrap_or("[]"),
                )
                .map_err(|error| format!("Invalid activation environment: {error}"))?;
            let obs = observations(d, f)?;
            engine.start_detect_spirits_with_context(
                d,
                DetectSpiritsStartRequest {
                    area: value(f, "area")?,
                    observations: &obs,
                    suppressed: f.contains_key("suppressed"),
                    defensive_die: optional("defensive_die")?,
                    threats_resolved: f.contains_key("threats_resolved"),
                    injuries: &injuries,
                    environment: &environment,
                },
            )
        }
        "spirit_detect_study" => {
            let environment: Vec<pcgen_core::spelltheft::SpellLikeEnvironmentCheck> =
                serde_json::from_str(
                    f.get("maintenance_environment")
                        .map(String::as_str)
                        .unwrap_or("[]"),
                )
                .map_err(|error| format!("Invalid maintenance environment: {error}"))?;
            engine.study_detect_spirits_with_context(
                d,
                value(f, "area")?,
                &observations(d, f)?,
                f.contains_key("suppressed"),
                optional("grapple_die")?,
                &environment,
            )
        }
        "spirit_detect_injury" => engine.resolve_detect_spirits_injury(
            d,
            value(f, "index")?
                .parse()
                .map_err(|_| "Invalid detection injury index")?,
            number(f, "die")?,
        ),
        "spirit_detect_end" => engine.end_detect_spirits(d),
        _ => Err("Unknown Detect Spirits operation".into()),
    }
}
