//! Dragon Shaman, Draconic Adaptation, and NPC Frightful Presence forms.
use crate::form_spec::{FieldBuilder, FieldDef as F, FieldSpec, FormCtx, FormSpec, SelectOption};
use pcgen_core::dragon_aura::{DraconicAura, VentriloquismProjection};
use pcgen_engine::{CharacterDraft, Engine};

const PRESENCE_CONDITIONS: &[(&str, &str)] = &[
    ("shaken", "Shaken"),
    ("frightened", "Frightened"),
    ("panicked", "Panicked"),
];
const CLIMB_SOURCES: &[(&str, &str)] = &[
    ("draconic_adaptation", "Draconic Adaptation: Spider Climb"),
    ("warlock_spiderwalk", "Warlock Spiderwalk"),
];
const CLIMB_SURFACES: &[(&str, &str)] = &[("wall", "Wall"), ("ceiling", "Ceiling")];
const DRAGON_TOTEMS: &[&str] = &[
    "Black", "Blue", "Brass", "Bronze", "Copper", "Gold", "Green", "Red", "Silver", "White",
];
const DRACONIC_AURAS: &[(DraconicAura, &str, &str)] = &[
    (DraconicAura::EnergyShield, "energy_shield", "Energy Shield"),
    (DraconicAura::Power, "power", "Power"),
    (DraconicAura::Presence, "presence", "Presence"),
    (DraconicAura::Resistance, "resistance", "Resistance"),
    (DraconicAura::Senses, "senses", "Senses"),
    (DraconicAura::Toughness, "toughness", "Toughness"),
    (DraconicAura::Vigor, "vigor", "Vigor"),
];

pub(super) fn render(out: &mut String, id: &str, d: &CharacterDraft, engine: &Engine) {
    let mut ui = FormCtx::new(out, id, d.class_play.revision);
    render_ventriloquism(&mut ui, d);
    render_frightful_presence(&mut ui, d);
    render_feather_fall(&mut ui, d);
    render_adaptation_history_and_suppression(&mut ui, d);
    render_dragon_shaman(&mut ui, d, engine);
}

fn render_ventriloquism(ui: &mut FormCtx, d: &CharacterDraft) {
    if !d
        .choices
        .get("Dragon Shaman.Totem")
        .is_some_and(|totem| totem.eq_ignore_ascii_case("Blue"))
        && d.class_play.draconic.draconic_ventriloquism.is_empty()
    {
        return;
    }
    ui.details_intro(
        "Blue adaptation: Ventriloquism",
        "Relocate only sounds you can normally make vocally. Known-language speech remains required. Disbelieving listeners still hear the sound.",
        |ui| {
            ui.form(
                FormSpec::new(
                    "dragon_voice_activate",
                    "Activate projection (standard; sharing adds swift)",
                )
                .defs(&[
                    F::NumVal("Projected origin X", "voice_x", "0"),
                    F::NumVal("Projected origin Y", "voice_y", "0"),
                    F::Num("Defensive Concentration d20 (optional)", "voice_defensive_die"),
                    F::Check("Line of effect to projected origin", "voice_line_of_effect"),
                    F::Check(
                        "Ordinary activation threats and disruption resolved",
                        "voice_threats_resolved",
                    ),
                ])
                .custom(|buf| {
                    crate::forms::activation_injury_inputs(buf, d, "voice_activation_injury_")
                })
                .custom(|buf| {
                    crate::forms::native_activation_injury_inputs(buf, d, "voice_native_injury_")
                })
                .field(FieldSpec::Textarea {
                    label: "Actual activation environment checks (JSON)".into(),
                    name: "voice_environment".into(),
                    value: "[]".into(),
                    rows: Some(3),
                })
                .paragraph("Use typed actual motion, weather, entanglement or resolved nondamaging-spell distractions. Current entanglement requires its actual check, DC 15 under the documented equivalent-spell casting interpretation. Injury damage is not applied again.")
                .when(d.level_in_class("Dragon Shaman") >= 13, |f| {
                    f.paragraph("Share at activation: also spends one swift action. Original sound-origin point and expiry are retained. Shared ally speech is pending native language records; nonspeech vocal sounds are supported.")
                        .for_each(
                            d.class_play
                                .scene
                                .actors
                                .iter()
                                .filter(|(target, actor)| {
                                    target.as_str() != "self" && actor.allied && actor.living()
                                })
                                .enumerate(),
                            |f, (index, (target, _))| {
                                f.check_value(target, format!("voice_recipient_{index}"), target, false)
                            },
                        )
                }),
            );
            for (key, effect) in
                d.class_play
                    .draconic
                    .draconic_ventriloquism
                    .iter()
                    .filter(|(key, effect)| {
                        effect.expires > d.class_play.scene.encounter.seconds
                            && d.class_play
                                .scene
                                .cast_effects
                                .get(*key)
                                .is_some_and(|cast| !cast.ended)
                    })
            {
                render_ventriloquism_projection(ui, d, key, effect);
            }
        },
    );
}

fn render_ventriloquism_projection(
    ui: &mut FormCtx,
    d: &CharacterDraft,
    key: &str,
    effect: &VentriloquismProjection,
) {
    ui.p(format!(
        "Projection {key} at ({},{}); {} seconds remaining.",
        effect.x,
        effect.y,
        effect.expires - d.class_play.scene.encounter.seconds
    ));
    ui.form(
        FormSpec::new("dragon_voice_emit", "Record actual projected vocalization")
            .hidden("projection_id", key)
            .defs(&[
                F::Text("Actual vocal sound or speech", "voice_sound"),
                F::Text(
                    "Known language (blank for nonspeech vocal sound)",
                    "voice_language",
                ),
                F::Check(
                    "Actually vocalized; physically able to produce this ordinary sound",
                    "voice_vocalizable",
                ),
            ])
            .for_each(
                d.class_play.scene.actors.keys().enumerate(),
                |f, (index, listener)| {
                    f.check_value(
                        format!("{listener} actually heard the sound"),
                        format!("voice_listener_{index}"),
                        listener,
                        false,
                    )
                },
            )
            .text(
                "Audibility and hearing adjudication source",
                "voice_hearing_source",
                "",
            ),
    );
    render_ventriloquism_disbelief_forms(ui, key, effect);
    ui.form(
        FormSpec::new(
            "dragon_voice_suppress",
            "Record projection suppression source",
        )
        .hidden("projection_id", key)
        .defs(&[
            F::Text(
                "Suppression source at projected effect",
                "voice_suppression_source",
            ),
            F::CheckVal(
                "Source present (clear to remove this source)",
                "voice_suppression_present",
                true,
            ),
        ]),
    );
    ui.action_hidden(
        "dragon_voice_dismiss",
        "Dismiss projection (standard)",
        &[("projection_id", key)],
    );
    let dispel_opts = d
        .class_play
        .scene
        .cast_effects
        .iter()
        .filter(|(_, cast)| {
            !cast.ended
                && cast.resolved.is_empty()
                && matches!(
                    cast.impact,
                    Some(pcgen_core::combat::TouchImpact::Dispel { .. })
                )
        })
        .map(|(casting, cast)| SelectOption::new(casting, format!("{casting}: {}", cast.spell)));
    ui.form(
        FormSpec::new(
            "dragon_voice_dispel",
            "Resolve existing dispel against projection",
        )
        .hidden("projection_id", key)
        .select(
            "Already cast, unused dispel",
            "voice_dispel_casting",
            dispel_opts,
        )
        .defs(&[
            F::Num(
                "Dispel d20 (unneeded for original caster)",
                "voice_dispel_die",
            ),
            F::Check(
                "Line of effect and point suppression interaction resolved",
                "voice_dispel_path",
            ),
        ]),
    );
}

fn render_ventriloquism_disbelief_forms(
    ui: &mut FormCtx,
    key: &str,
    effect: &VentriloquismProjection,
) {
    let disbelief_listeners = effect.heard.iter().filter(|listener| {
        listener.as_str() != "self"
            && effect.disbelief.get(*listener) != Some(&true)
            && (!effect.disbelief.contains_key(*listener)
                || effect.warnings.contains_key(*listener)
                    && !effect.warning_saves.contains(*listener))
    });
    ui.form(
        FormSpec::new("dragon_voice_disbelief", "Resolve listener disbelief")
            .hidden("projection_id", key)
            .select_values(
                "Actual listener",
                "voice_observer",
                disbelief_listeners,
                None,
            )
            .defs(&[
                F::NumVal("Will d20", "voice_save", "10"),
                F::Check(
                    "Qualifying interaction with the illusion confirmed",
                    "voice_interacted",
                ),
                F::Check(
                    "Use recorded communicated warning (+4, once)",
                    "voice_use_warning",
                ),
            ]),
    );
    let proof_opts = std::iter::once(SelectOption::new("self", "Creator (own casting)")).chain(
        effect
            .heard
            .iter()
            .filter(|listener| listener.as_str() != "self")
            .map(SelectOption::same),
    );
    ui.form(
        FormSpec::new(
            "dragon_voice_proof",
            "Record recognition from proof (no save)",
        )
        .hidden("projection_id", key)
        .select(
            "Observer faced with proof",
            "voice_proof_listener",
            proof_opts,
        )
        .defs(&[
            F::Text("Actual proof and adjudication source", "voice_proof_source"),
            F::Check(
                "Actual proof established, beyond suspicion or another person's claim",
                "voice_proof_confirmed",
            ),
        ]),
    );
    let disbelievers = effect
        .disbelief
        .iter()
        .filter_map(|(listener, recognized)| recognized.then_some(listener));
    let warned = effect.heard.iter().filter(|listener| {
        listener.as_str() != "self"
            && effect.disbelief.get(*listener) != Some(&true)
            && !effect.warnings.contains_key(*listener)
    });
    ui.form(
        FormSpec::new("dragon_voice_warning", "Record communicated warning")
            .hidden("projection_id", key)
            .select_values(
                "Recorded disbeliever",
                "voice_warning_from",
                disbelievers,
                None,
            )
            .select_values("Warned listener", "voice_warning_listener", warned, None)
            .defs(&[
                F::Text(
                    "Actual communication and adjudication source",
                    "voice_warning_source",
                ),
                F::Check(
                    "Disbelief successfully communicated to this listener",
                    "voice_warning_communicated",
                ),
            ]),
    );
}

fn render_frightful_presence(ui: &mut FormCtx, d: &CharacterDraft) {
    if d.class_play.scene.actors.len() < 2 {
        return;
    }
    ui.details_form(
        "NPC Frightful Presence",
        "Record an actual Frightful Presence trigger. Source creature type determines Draconic Resolve eligibility. This does not resolve ordinary fear spells. Use the NPC ability's actual radius, DC and failed-save effect.",
        FormSpec::new(
            "external_frightful_presence",
            "Resolve recipient's Frightful Presence defense",
        )
        .select_values(
            "Origin creature",
            "presence_origin",
            d.class_play.scene.actors.keys(),
            None,
        )
        .select_values(
            "Recipient",
            "presence_target",
            d.class_play.scene.actors.keys(),
            None,
        )
        .defs(&[
            F::Text("Unique trigger event identity", "presence_event"),
            F::Text("Ability and eligibility source", "presence_source"),
            F::NumVal("Actual radius in feet", "presence_radius", "30"),
            F::NumVal("Will save DC", "presence_dc", "10"),
            F::Num("Will d20 (unneeded when immune)", "presence_save"),
            F::NumVal("Rolled duration in rounds", "presence_rounds", "1"),
            F::Sel(
                "Source's failed-save condition",
                "presence_condition",
                PRESENCE_CONDITIONS,
            ),
            F::Check(
                "Actual NPC trigger, awareness, Hit Dice eligibility and source-specific parameters confirmed",
                "presence_confirmed",
            ),
        ]),
    );
}

fn render_feather_fall(ui: &mut FormCtx, d: &CharacterDraft) {
    if d.level_in_class("Dragon Shaman") >= 3
        && d.choices
            .get("Dragon Shaman.Totem")
            .is_some_and(|totem| totem.eq_ignore_ascii_case("Silver"))
    {
        ui.details_form(
            "Silver adaptation: Feather Fall",
            "Self only, at will. Uses the actual immediate-action ledger; flat-footed activation is unavailable. Advance descent time separately at 60 feet per round, then resolve the landing in the fall form. Sharing is pending.",
            FormSpec::new("draconic_feather_fall", "Activate Feather Fall (immediate)")
                .defs(&[
                    F::Check(
                        "Actually free-falling (not flying, attacking or charging)",
                        "fall_free_fall",
                    ),
                    F::Check(
                        "Gear and carried objects are within maximum load",
                        "fall_load",
                    ),
                    F::Check(
                        "Actual SLA provocation has been resolved",
                        "fall_threats_resolved",
                    ),
                    F::Num("Defensive Concentration d20 (optional)", "fall_defensive_die"),
                ])
                .custom(|buf| {
                    crate::forms::activation_injury_inputs(buf, d, "fall_activation_injury_")
                })
                .custom(|buf| {
                    crate::forms::native_activation_injury_inputs(buf, d, "fall_native_injury_")
                })
                .field(FieldSpec::Textarea {
                    label: "Actual activation environment checks (JSON)".into(),
                    name: "fall_environment".into(),
                    value: "[]".into(),
                    rows: Some(3),
                }),
        );
    }
    if d.level_in_class("Dragon Shaman") >= 3
        || !d.class_play.draconic.draconic_feather_descents.is_empty()
    {
        ui.details_intro(
            "Feather Fall descent and landing",
            "Begin at the actual successful activation time using its casting identity and remaining height. Explicit advancement settles elapsed descent and the encounter clock together. Landings coinciding with expiry require an external ordering ruling.",
            |ui| {
                ui.status_items(
                    d.class_play
                        .draconic
                        .draconic_feather_descents
                        .iter()
                        .map(|descent| {
                            format!(
                                "Source {}: started {}, settled {}, original height {} feet, remaining {} feet; {}.",
                                descent.casting,
                                descent.started,
                                descent.settled_at,
                                descent.height_feet,
                                descent.remaining_feet,
                                descent.ended.as_deref().unwrap_or("Active descent")
                            )
                        }),
                );
                ui.form_defs(
                    "feather_descent_begin",
                    "Begin actual descent",
                    &[
                        F::Text("Actual self Feather Fall casting", "descent_casting"),
                        F::NumVal("Remaining height at activation (feet)", "descent_height", "60"),
                    ],
                );
                ui.form_defs(
                    "feather_descent_advance",
                    "Advance descent and settle landing/expiry",
                    &[F::NumVal("Actual elapsed seconds", "descent_seconds", "6")],
                );
                ui.form_defs(
                    "feather_descent_interrupt",
                    "Record interruption; retain remaining height",
                    &[F::Text(
                        "Actual interruption or movement-change source",
                        "descent_source",
                    )],
                );
            },
        );
    }
}

fn render_adaptation_history_and_suppression(ui: &mut FormCtx, d: &CharacterDraft) {
    if !d
        .class_play
        .draconic
        .draconic_adaptation_activations
        .is_empty()
    {
        ui.details("Draconic Adaptation activation history", |ui| {
            for attempt in &d.class_play.draconic.draconic_adaptation_activations {
                ui.p(format!(
                    "{:?}, second {}: passed {}; class level {}, caster level {}, save DC {}; standard action spent {}, swift action spent {}.",
                    attempt.adaptation,
                    attempt.seconds,
                    attempt.passed,
                    attempt.class_level,
                    attempt.caster_level,
                    attempt.save_dc,
                    attempt.standard_action_spent,
                    attempt.swift_action_spent
                ));
                ui.p(format!(
                    "Immediate action spent: {}.",
                    attempt.immediate_action_spent
                ));
                ui.status_items(attempt.facts.iter().cloned());
                ui.status_items(
                    attempt
                        .castings
                        .iter()
                        .map(|casting| format!("Created casting: {casting}")),
                );
            }
        });
    }
    if d.level_in_class("Dragon Shaman") >= 3
        || !d.class_play.draconic.draconic_adaptation_effects.is_empty()
    {
        ui.details_intro(
            "Adaptation magic: recipient suppression",
            "Record the actual source affecting one recipient. Removing one source preserves others. Suppression does not pause duration or restore a dispelled effect.",
            |ui| {
                ui.status_items(
                    d.class_play
                        .draconic
                        .draconic_adaptation_suppression_sources
                        .iter()
                        .map(|(target, sources)| {
                            format!(
                                "{target}: {}",
                                sources.iter().cloned().collect::<Vec<_>>().join(", ")
                            )
                        }),
                );
                ui.form(
                    FormSpec::new(
                        "draconic_adaptation_suppression_source",
                        "Record recipient suppression source",
                    )
                    .select_values(
                        "Recipient",
                        "suppression_target",
                        d.class_play.scene.actors.keys(),
                        None,
                    )
                    .defs(&[
                        F::Text("Suppression source identity", "suppression_source"),
                        F::CheckVal(
                            "This source is present (clear to remove this exact source)",
                            "source_present",
                            true,
                        ),
                    ]),
                );
            },
        );
    }
    if d.level_in_class("Dragon Shaman") >= 3 || d.level_in_class("Warlock") > 0 {
        ui.details_form(
            "Spider Climb surface traversal",
            "Traverse a wall or ceiling with an active source and both hands free. This spends one move action and records distance; update scene position and height separately. Running is unavailable.",
            FormSpec::new("spider_climb_traverse", "Traverse surface (move)").defs(&[
                F::Sel("Source", "climb_source", CLIMB_SOURCES),
                F::Sel("Surface", "climb_surface", CLIMB_SURFACES),
                F::NumVal("Traversed feet", "climb_distance", "20"),
                F::Check("Both hands free throughout traversal", "both_hands_free"),
                F::Check(
                    "Movement interruptions and opportunity attacks already resolved",
                    "movement_interruptions_resolved",
                ),
            ]),
        );
    }
}

fn render_dragon_shaman(ui: &mut FormCtx, d: &CharacterDraft, engine: &Engine) {
    if d.level_in_class("Dragon Shaman") == 0 {
        return;
    }
    render_totem_ritual(ui, d, engine);
    render_spell_like_adaptation(ui, d);
    render_extraordinary_adaptation_share(ui, d);
    render_dragon_skill_focus(ui, d, engine);
    render_draconic_aura(ui, d);
}

fn render_totem_ritual(ui: &mut FormCtx, d: &CharacterDraft, engine: &Engine) {
    ui.details_intro(
        "Change totem dragon: week-long ritual",
        "A higher-level shaman of the new totem must willingly expend all daily Touch of Vitality on this character for seven successive days. Mentor qualifications and completed expenditures are recorded from external events; this does not spend this character's healing pool.",
        |ui| {
            if let Some(ritual) = d
                .dragon_totem_rituals
                .last()
                .filter(|ritual| !ritual.completed && ritual.ended.is_none())
            {
                ui.p(format!(
                    "{} to {}; mentor {}, Dragon Shaman {}; {}/7 daily expenditures recorded; {} elapsed days.",
                    ritual.old_totem,
                    ritual.new_totem,
                    ritual.mentor,
                    ritual.mentor_level,
                    ritual.days.len(),
                    d.class_play
                        .scene
                        .encounter
                        .seconds
                        .saturating_sub(ritual.started)
                        / 86400
                ));
                ui.form_defs(
                    "dragon_totem_day",
                    "Record this ritual day's expenditure",
                    &[
                        F::Check(
                            "Mentor completed expenditure of all daily Touch of Vitality on this character",
                            "all_vitality_expended",
                        ),
                        F::Text(
                            "Unique completed expenditure event identity",
                            "expenditure_source",
                        ),
                    ],
                );
                let slots = engine
                    .dragon_shaman_skill_focus_levels()
                    .iter()
                    .copied()
                    .filter(|&slot| d.level_in_class("Dragon Shaman") >= slot);
                ui.form(
                    FormSpec::new(
                        "dragon_totem_complete",
                        "Complete full week and apply new totem",
                    )
                    .for_each(slots, |f, slot| {
                        f.text(
                            format!("New Skill Focus skill for level {slot} reward"),
                            format!("focus_{slot}"),
                            "",
                        )
                    }),
                );
                ui.form_defs(
                    "dragon_totem_end",
                    "End ritual, retaining paid expenditure history",
                    &[F::Text("Reason to end this ritual", "end_reason")],
                );
            } else {
                ui.form(
                    FormSpec::new("dragon_totem_begin", "Begin totem ritual")
                        .select_values("New totem", "new_totem", DRAGON_TOTEMS, None)
                        .defs(&[
                            F::Text("Registered mentor actor ID", "mentor"),
                            F::Num("Mentor's Dragon Shaman level", "mentor_level"),
                            F::Text("Mentor's actual totem", "mentor_totem"),
                            F::Text("Mentor qualification source", "mentor_source"),
                        ]),
                );
            }
        },
    );
}

fn render_spell_like_adaptation(ui: &mut FormCtx, d: &CharacterDraft) {
    if d.level_in_class("Dragon Shaman") < 3
        || !d.choices.get("Dragon Shaman.Totem").is_some_and(|totem| {
            totem.eq_ignore_ascii_case("Brass") || totem.eq_ignore_ascii_case("Copper")
        })
    {
        return;
    }
    ui.details_intro(
        "Self spell-like Draconic Adaptation",
        "Brass: Endure Elements. Copper: Spider Climb. At will, self only, standard action. Spell-like ability: no components, spell slots or armor spell failure.",
        |ui| {
            ui.form(
                FormSpec::new(
                    "draconic_adaptation_activate",
                    "Activate adaptation (standard)",
                )
                .defs(&[
                    F::Num("Defensive Concentration d20 (optional)", "defensive_die"),
                    F::Check(
                        "Ordinary activation threats and provocation resolved externally",
                        "threats_resolved",
                    ),
                ])
                .custom(|buf| {
                    crate::forms::activation_injury_inputs(buf, d, "adaptation_activation_injury_")
                })
                .custom(|buf| {
                    crate::forms::native_activation_injury_inputs(
                        buf,
                        d,
                        "adaptation_native_injury_",
                    )
                })
                .defs(&[
                    F::AreaVal(
                        "Actual environmental Concentration inputs (JSON array)",
                        "adaptation_environment",
                        "[]",
                    ),
                    F::Note("Each entry records kind, die, source and actual_during_activation. A nondamaging_spell entry additionally identifies its actual source casting and round in spell. Current entanglement requires one entangled entry at fixed DC 15 under equivalent-spell casting treatment. Other distractions retain their separate shared DC rules; no missing distraction is silently waived."),
                ])
                .when(d.level_in_class("Dragon Shaman") >= 13, |f| {
                    f.fieldset(
                        "Optional sharing at activation (also spends a swift action)",
                        |g| {
                            g.for_each(
                                d.class_play
                                    .scene
                                    .actors
                                    .iter()
                                    .enumerate()
                                    .filter(|(_, (target, actor))| {
                                        target.as_str() != "self" && actor.allied && !actor.dead
                                    }),
                                |g, (index, (target, _))| {
                                    g.check_value(
                                        target,
                                        format!("adaptation_spell_recipient_{index}"),
                                        target,
                                        false,
                                    )
                                },
                            )
                        },
                    )
                }),
            );
            if d.class_play
                .draconic
                .draconic_adaptation_effects
                .values()
                .any(|effect| effect.shared_from.is_some() && !effect.sharing_rescinded)
            {
                ui.action(
                    "draconic_adaptation_rescind",
                    "Rescind adaptation sharing (free)",
                );
            }
            ui.form_defs(
                "draconic_adaptation_suppress",
                "Record magic suppression state",
                &[F::CheckVal(
                    "Additional self-only magic suppression",
                    "suppressed",
                    d.class_play.draconic.draconic_adaptation_magic_suppressed,
                )],
            );
        },
    );
}

fn render_extraordinary_adaptation_share(ui: &mut FormCtx, d: &CharacterDraft) {
    if d.level_in_class("Dragon Shaman") < 13 {
        return;
    }
    ui.details_intro(
        "Share extraordinary Draconic Adaptation",
        "Select allies within 30 feet. Sharing uses a swift action. Spell-like adaptation sharing must instead be selected when activating that ability.",
        |ui| {
            ui.form(
                FormSpec::new(
                    "draconic_adaptation_share",
                    "Share extraordinary adaptation (swift)",
                )
                .for_each(
                    d.class_play
                        .scene
                        .actors
                        .iter()
                        .enumerate()
                        .filter(|(_, (target, actor))| {
                            target.as_str() != "self" && actor.allied && !actor.dead
                        }),
                    |f, (index, (target, _))| {
                        f.check_value(
                            target,
                            format!("adaptation_recipient_{index}"),
                            target,
                            false,
                        )
                    },
                ),
            );
            if let Some(shared) = &d.class_play.draconic.shared_draconic_adaptation {
                ui.p(format!(
                    "Shared {:?} with {}.",
                    shared.adaptation,
                    shared
                        .recipients
                        .iter()
                        .cloned()
                        .collect::<Vec<_>>()
                        .join(", ")
                ));
                ui.action("draconic_adaptation_rescind", "Rescind sharing (free)");
            }
        },
    );
}

fn render_dragon_skill_focus(ui: &mut FormCtx, d: &CharacterDraft, engine: &Engine) {
    ui.details("Dragon Shaman Skill Focus", |ui| {
        for &slot in engine.dragon_shaman_skill_focus_levels() {
            if d.level_in_class("Dragon Shaman") < slot {
                continue;
            }
            if let Some(skill) = d.dragon_skill_focus.get(&slot) {
                ui.p(format!("Level {slot}: Skill Focus ({skill})."));
            } else {
                ui.form(
                    FormSpec::new("dragon_skill_focus_select", "Select Skill Focus")
                        .hidden("slot", slot.to_string())
                        .note(format!("Level {slot} reward."))
                        .defs(&[
                            F::Text("Skill name or catalog ID", "skill"),
                            F::Check(
                                "Choice made at this class reward's acquisition",
                                "at_acquisition",
                            ),
                        ]),
                );
            }
        }
    });
}

fn render_draconic_aura(ui: &mut FormCtx, d: &CharacterDraft) {
    ui.details_intro(
        "Draconic Aura",
        "One active aura. Activation or switching uses a swift action; dismissal uses a free action. Recipients must be self or allies within 30 feet and line of effect. Power, Presence and Senses affect native self totals; Resistance and Toughness affect encounter mitigation. Vigor can be resolved at self's actual turn start. Energy Shield contacts are resolved under recorded incoming weapon hits; other recipients' Vigor turns remain pending.",
        |ui| {
            let unlearned = DRACONIC_AURAS
                .iter()
                .filter(|(aura, _, _)| !d.draconic_auras.contains(aura))
                .map(|(_, key, label)| SelectOption::new(*key, *label));
            ui.form(
                FormSpec::new("draconic_aura_learn", "Learn aura")
                    .select("New known aura", "aura", unlearned)
                    .check("Choice made when acquiring known-aura capacity", "at_acquisition"),
            );
            let known = DRACONIC_AURAS
                .iter()
                .filter(|(aura, _, _)| d.draconic_auras.contains(aura))
                .map(|(_, key, label)| SelectOption::new(*key, *label));
            ui.form(
                FormSpec::new("draconic_aura_activate", "Activate or switch aura (swift)")
                    .select("Known aura", "aura", known),
            );
            if let Some(aura) = d.class_play.draconic.draconic_aura {
                ui.p(format!("Selected aura: {aura:?}."));
                ui.action("draconic_aura_dismiss", "Dismiss aura (free)");
                if aura == DraconicAura::Vigor {
                    ui.form_defs(
                        "draconic_vigor_turn",
                        "Resolve Vigor at own-turn start",
                        &[F::NumVal(
                            "Eligible missing HP (exclude starvation, thirst and suffocation)",
                            "eligible_hit_point_loss",
                            "0",
                        )],
                    );
                }
            }
        },
    );
}
