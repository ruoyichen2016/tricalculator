//! Bard performance controls; hearing is an explicit scene fact.
use super::{
    form_spec::{FieldBuilder, FieldDef as F, FormCtx, FormSpec},
    forms::value,
};
use pcgen_engine::{class_play::PlayResult, CharacterDraft, Engine};
use std::collections::BTreeMap;

pub(super) fn render(out: &mut String, id: &str, d: &CharacterDraft) {
    if d.level_in_class("Bard") == 0 {
        return;
    }
    let mut ui = FormCtx::new(out, id, d.class_play.revision);
    render_greatness(&mut ui, d);
    render_concentration(&mut ui, d);
    render_song_of_freedom(&mut ui, d);
    render_heroics(&mut ui, d);
    render_suggestion(&mut ui, d);
    render_fascinate(&mut ui, d);
    render_countersong(&mut ui, d);
    render_competence(&mut ui, d);
    render_courage(&mut ui, d);
}

fn render_greatness(ui: &mut FormCtx, d: &CharacterDraft) {
    ui.details_intro(
        "Inspire Greatness",
        "Choose willing allies who hear the bard within 30 feet. Record two d10 rolls per selected target; leave both blank to exclude a creature.",
        |ui| {
            ui.form(
                FormSpec::new("greatness_start", "Start Inspire Greatness")
                    .for_each(d.class_play.scene.actors.keys(), |f, target| {
                        f.fieldset(target, |g| {
                            g.suffixed(
                                &format!("_{target}"),
                                &[
                                    F::Num("First bonus Hit Die", "greatness_first"),
                                    F::Num("Second bonus Hit Die", "greatness_second"),
                                ],
                            )
                        })
                    })
                    .number("Deaf performer percentile roll, if required", "deaf_roll", ""),
            );
            for perf in &d.class_play.bard.greatness {
                for (target, expiry) in &perf.listeners {
                    ui.p(format!(
                        "{target}: Inspire Greatness expires {}",
                        expiry.map_or("after hearing ends".into(), |n| format!("at encounter second {n}"))
                    ));
                    if expiry.is_none() {
                        ui.action_hidden("greatness_hearing_ended", "Record loss of hearing", &[("target", target)]);
                    }
                }
            }
            if d.class_play.bard.greatness.iter().any(|p| p.performing) {
                ui.action("greatness_stop", "Stop Inspire Greatness");
            }
            for target in d.class_play.scene.actors.keys() {
                let atk = d.class_play.bard.attack_competence_included.get(target).copied().unwrap_or(0);
                let fort = d.class_play.bard.fortitude_competence_included.get(target).copied().unwrap_or(0);
                ui.form(
                    FormSpec::new("greatness_competence", "Record included components")
                        .hidden("target", target)
                        .note(format!("{target}: existing competence components"))
                        .number("Competence already included in attack total", "attack", atk.to_string())
                        .number("Competence already included in Fortitude total", "fortitude", fort.to_string()),
                );
            }
        },
    );
}

fn render_concentration(ui: &mut FormCtx, d: &CharacterDraft) {
    if d.class_play.bard.song_of_freedom.is_none()
        && d.class_play.bard.fascinate.is_none()
        && d.class_play.bard.competence.is_none()
    {
        return;
    }
    ui.details_intro(
        "Performance concentration",
        "To use a chosen Fate aura die, first declare the Performance Concentration roll for self with that exact subject. The actual distraction check spends the chosen daily use whether the performance continues or ends.",
        |ui| {
            if let Some(injury) = d.class_play.bard.performance_injuries.first() {
                ui.p(format!(
                    "Next pending injury: {} damage; continuous: {}. Include any applicable equivalent spell level in the DC. Resolve injuries in order.",
                    injury.damage, injury.continuous
                ));
            }
            ui.form_defs(
                "bard_concentration",
                "Resolve distraction",
                &[
                    F::Text("Distraction and DC basis", "distraction"),
                    F::Num("Concentration d20", "roll"),
                    F::Num("Adjudicated DC, including applicable spell-level adjustment", "difficulty"),
                ],
            );
        },
    );
}

fn render_song_of_freedom(ui: &mut FormCtx, d: &CharacterDraft) {
    ui.details_intro(
        "Song of Freedom",
        "Choose another creature within 30 feet. Maintain concentration for one minute; interruption spends the performance without releasing the target.",
        |ui| {
            let Some(perf) = &d.class_play.bard.song_of_freedom else {
                ui.form_defs(
                    "freedom_start",
                    "Start Song of Freedom",
                    &[
                        F::Text("Target ID", "target"),
                        F::Num("Deaf performer percentile roll, if required", "deaf_roll"),
                    ],
                );
                return;
            };
            ui.p(format!(
                "Target: {}. Next round boundary: {}. Minute completes at: {}.",
                perf.target, perf.concentration_until, perf.completes_at
            ));
            if d.class_play.scene.encounter.seconds < perf.completes_at {
                ui.action("freedom_maintain", "Maintain concentration at round boundary");
            } else {
                let mut shown = std::collections::BTreeSet::new();
                let effects: Vec<_> = d
                    .class_play
                    .combat
                    .combat_state
                    .effects
                    .values()
                    .filter(|fx| {
                        fx.target == perf.target
                            && fx.expires > d.class_play.scene.encounter.seconds
                            && shown.insert(&fx.casting)
                    })
                    .collect();
                let suggestions = d.class_play.bard.bard_suggestions.iter().filter(|(_, task)| {
                    task.target == perf.target
                        && !task.completed
                        && task.expires > d.class_play.scene.encounter.seconds
                });
                ui.form(
                    FormSpec::new("freedom_release", "Resolve selected effects and finish performance")
                        .note("Roll separately for each selected effect. Leave a roll blank to exclude it. Confirm spell level and dispelling exceptions from the original effect.")
                        .for_each(effects, |f, fx| {
                            f.fieldset(&fx.name, |g| {
                                g.suffixed(
                                    &format!("_{}", fx.casting),
                                    &[
                                        F::Num("Caster-level check d20", "freedom_roll"),
                                        F::Note("Original spell level comes from the recorded casting. Missing source levels require the external effect-check path."),
                                        F::Check("Can be dispelled by Dispel Magic", "freedom_dispellable"),
                                        F::Check("Confirmed curse if not enchantment or transmutation", "freedom_curse"),
                                        F::Check("Effect comes from a cursed magic item", "freedom_item"),
                                    ],
                                )
                            })
                        })
                        .for_each(suggestions, |f, (key, task)| {
                            f.fieldset(format!("Bard Suggestion: {key}"), |g| {
                                g.paragraph(&task.instruction).number(
                                    "Separate caster-level check d20",
                                    format!("freedom_suggestion_{key}"),
                                    "",
                                )
                            })
                        }),
                );
            }
            ui.action("freedom_stop", "End performance");
        },
    );
}

fn render_heroics(ui: &mut FormCtx, d: &CharacterDraft) {
    ui.details_intro(
        "Inspire Heroics",
        "Select willing allies within 30 feet who hear the bard. Benefits require one full round of hearing.",
        |ui| {
            ui.form(
                FormSpec::new("heroics_start", "Start Inspire Heroics")
                    .for_each(d.class_play.scene.actors.keys(), |f, t| f.check(t, format!("listener_{t}")))
                    .number("Deaf performer percentile roll, if required", "deaf_roll", ""),
            );
            if d.class_play.bard.heroics.iter().any(|p| p.performing) {
                ui.action("heroics_stop", "Stop Inspire Heroics");
            }
            for perf in &d.class_play.bard.heroics {
                for (target, listener) in &perf.listeners {
                    ui.p(format!(
                        "{target}: benefits ready at {}; expiration {}",
                        listener.ready_at,
                        listener.expires.map_or("while hearing".into(), |n| n.to_string())
                    ));
                    if listener.expires.is_none() {
                        ui.action_hidden("heroics_hearing_ended", "Record loss of hearing", &[("target", target)]);
                    } else if perf.performing {
                        ui.action_hidden("heroics_hearing_resumed", "Confirm hearing resumed", &[("target", target)]);
                    }
                }
            }
        },
    );
}

fn render_suggestion(ui: &mut FormCtx, d: &CharacterDraft) {
    ui.details("Suggestion and Mass Suggestion", |ui| {
        if let Some(p) = &d.class_play.bard.fascinate {
            ui.form(
                FormSpec::new("bard_suggestion", "Make suggestion")
                    .defs(&[
                        F::Area("Suggested activity", "instruction"),
                        F::Check("Reasonable wording; not obviously harmful", "reasonable"),
                        F::Check("Mass Suggestion", "mass"),
                        F::Num("Deafness percentile (only when the bard is deaf)", "suggest_deaf_roll"),
                    ])
                    .for_each(&p.targets, |f, target| {
                        f.paragraph(target).suffixed(
                            &format!("_{target}"),
                            &[
                                F::Num("Will d20 (blank excludes target)", "suggest_will"),
                                F::Num("Caster-level d20 against SR, if needed", "suggest_sr"),
                                F::NumVal("Very reasonable suggestion save penalty (0–2)", "suggest_penalty", "0"),
                                F::Check("Target has actually lowered spell resistance", "suggest_lowered"),
                                F::Check("Understands the language", "suggest_language"),
                            ],
                        )
                    }),
            );
        }
        if !d.class_play.bard.bard_suggestion_sources.is_empty() {
            ui.details("Original Bard Suggestion parameters", |ui| {
                ui.status_items(d.class_play.bard.bard_suggestion_sources.iter().map(|(key, s)| {
                    format!(
                        "{key}: recipient {}, started {}, Bard level {}, native HD {}, baseline CL {}, effective CL {}, DC {}, mass {}, original duration {} seconds, original expiry {}. Hamper source captured: {}.",
                        s.target, s.started, s.bard_level, s.native_hit_dice, s.baseline_caster_level, s.caster_level, s.save_dc, s.mass, s.duration_seconds, s.expires, s.hamper.is_some()
                    )
                }));
            });
        }
        for (key, fx) in d
            .class_play
            .bard
            .bard_suggestions
            .iter()
            .filter(|(_, s)| !s.completed && s.expires > d.class_play.scene.encounter.seconds)
        {
            let suppressed = d.class_play.bard.bard_suggestion_suppressions.get(key).is_some_and(|s| !s.is_empty());
            ui.p(format!("{}: {} (expires at encounter second {})", fx.target, fx.instruction, fx.expires));
            ui.p(format!("Magic suppressed: {suppressed}. Suppressed instructions impose no current magical influence; original expiration continues."));
            if let Some(sources) = d.class_play.bard.bard_suggestion_suppressions.get(key) {
                ui.status_items(sources.iter().map(|s| format!("Suppression source: {s}")));
            }
            ui.form(FormSpec::new("bard_suggestion_suppression", "Record task suppression").hidden("suggestion", key).defs(&[
                F::Text("Actual suppression source identity", "suppression_source"),
                F::CheckVal("Source is present (clear to remove this exact source)", "source_present", true),
            ]));
            ui.form(FormSpec::new("bard_suggestion_dispel", "Resolve targeted dispel on this Suggestion").hidden("suggestion", key).defs(&[
                F::Text("Actual unused Dispel Magic casting", "dispel_casting"),
                F::Num("Dispel-check d20 (not needed for the original caster)", "dispel_die"),
                F::Check("Legal single-effect targeted dispel and line of effect confirmed", "dispel_path"),
            ]));
            ui.action_hidden("bard_suggestion_complete", "Mark suggested task completed", &[("suggestion", key)]);
            if fx.resistance.as_ref().is_some_and(|r| r.lowered_on_delivery && r.resisted.is_none()) {
                ui.form(FormSpec::new("bard_suggestion_restored_sr", "Resolve first restored-SR check").hidden("suggestion", key).defs(&[
                    F::Num("Original caster penetration d20 (if needed)", "penetration"),
                    F::Check("Recipient resistance has returned on its actual next turn", "restored"),
                ]));
            }
        }
    });
}

fn render_fascinate(ui: &mut FormCtx, d: &CharacterDraft) {
    ui.details("Fascinate", |ui| {
        ui.form(
            FormSpec::new("fascinate_start", "Start Fascinate")
                .defs(&[
                    F::TextVal("Perform skill", "perform_skill", "Perform (Sing)"),
                    F::Num("Perform d20", "perform_roll"),
                    F::Check(
                        "Peaceful scene; targets see, hear and attend to the bard",
                        "peaceful",
                    ),
                    F::Num(
                        "Deafness percentile (only when starting while deaf)",
                        "fascinate_deaf_roll",
                    ),
                ])
                .for_each(
                    d.class_play
                        .scene
                        .actors
                        .keys()
                        .filter(|t| t.as_str() != "self"),
                    |f, t| {
                        f.number(
                            format!("{t} Will d20 (blank excludes target)"),
                            format!("will_{t}"),
                            "",
                        )
                        .number(
                            "Caster-level d20 against spell resistance, if required",
                            format!("fascinate_sr_{t}"),
                            "",
                        )
                    },
                ),
        );
        if let Some(p) = &d.class_play.bard.fascinate {
            ui.p(format!("Fascinated: {}", p.targets.join(", ")));
            ui.form_defs(
                "fascinate_maintain",
                "Maintain or end Fascinate",
                &[
                    F::CheckVal("Continue concentrating", "continue", true),
                    F::Check("An obvious threat has appeared", "threat"),
                ],
            );
            ui.form(
                FormSpec::new("fascinate_threat", "Resolve potential threat saves")
                    .defs(&[
                        F::TextVal("Perform skill", "perform_skill", "Perform (Sing)"),
                        F::Num("New Perform d20", "perform_roll"),
                    ])
                    .for_each(&p.targets, |f, t| {
                        f.number(format!("{t} Will d20"), format!("will_{t}"), "")
                    }),
            );
        }
    });
}

fn render_countersong(ui: &mut FormCtx, d: &CharacterDraft) {
    ui.details_intro(
        "Countersong",
        "Confirm which creatures hear the bard within 30 feet. Continue at each six-second round boundary, for at most ten rounds.",
        |ui| {
            ui.form(
                FormSpec::new("countersong_round", "Perform countersong round")
                    .defs(&[
                        F::TextVal("Perform skill", "perform_skill", "Perform (Sing)"),
                        F::Num("Perform d20", "perform_roll"),
                        F::CheckVal("Start a new performance", "start", d.class_play.bard.countersong.is_none()),
                        F::Num("Deafness percentile (only for a new performance while deaf)", "countersong_deaf_roll"),
                    ])
                    .for_each(d.class_play.scene.actors.keys(), |f, t| f.check(t, format!("listener_{t}"))),
            );
            if d.class_play.bard.countersong.is_some() {
                ui.action("countersong_stop", "Stop countersong");
                let mut shown = std::collections::BTreeSet::new();
                for fx in d
                    .class_play
                    .combat
                    .combat_state
                    .effects
                    .values()
                    .filter(|e| e.expires > d.class_play.scene.encounter.seconds)
                {
                    if shown.insert((&fx.casting, &fx.target)) {
                        ui.action_hidden(
                            "countersong_retry",
                            &format!("Retry {} on {}", fx.name, fx.target),
                            &[("casting", &fx.casting), ("target", &fx.target)],
                        );
                    }
                }
            }
        },
    );
}

fn render_competence(ui: &mut FormCtx, d: &CharacterDraft) {
    ui.details("Inspire Competence", |ui| {
        ui.form_defs(
            "competence_start",
            "Start performance",
            &[
                F::Text("Ally ID", "target"),
                F::Text("Skill", "skill"),
                F::Check(
                    "Mutual sight, hearing and suitable task confirmed",
                    "mutual",
                ),
                F::Num(
                    "Deafness percentile (only when the bard is deaf)",
                    "competence_deaf_roll",
                ),
            ],
        );
        if let Some(p) = &d.class_play.bard.competence {
            ui.p(format!(
                "{}: {}; concentration until {}, maximum {}",
                p.target, p.skill, p.concentration_until, p.maximum_until
            ));
            ui.form_defs(
                "competence_maintain",
                "Maintain or stop",
                &[
                    F::CheckVal("Continue concentrating", "continue", true),
                    F::Check("Mutual sight and hearing confirmed", "mutual"),
                ],
            );
            ui.form_defs(
                "competence_check",
                "Calculate inspired skill total",
                &[
                    F::Num("D20", "roll"),
                    F::NumVal(
                        "Ally skill bonus excluding native Cursed Blow",
                        "base_bonus",
                        "0",
                    ),
                    F::NumVal("Competence already included", "included", "0"),
                ],
            );
        }
    });
}

fn render_courage(ui: &mut FormCtx, d: &CharacterDraft) {
    ui.details_intro(
        "Inspire Courage",
        "Starting spends one daily bardic music use. Select allies who can hear the performance. Update listeners when hearing changes; benefits normally linger for five rounds after hearing stops, or one minute with Lingering Song.",
        |ui| {
            ui.form(
                FormSpec::new("courage_start", "Start Inspire Courage")
                    .for_each(d.class_play.scene.actors.keys(), |f, t| f.check(t, format!("listener_{t}")))
                    .number("Percentile roll if performer is deaf", "deaf_roll", ""),
            );
            if let Some(p) = &d.class_play.bard.courage {
                ui.p(format!("Morale bonus +{}; performing: {}", p.bonus, p.performing));
                if p.performing {
                    ui.action("courage_stop", "Stop performance");
                }
                for target in d.class_play.scene.actors.keys() {
                    ui.form(
                        FormSpec::new("courage_listener", "Update hearing")
                            .hidden("target", target)
                            .note(target)
                            .checked("Currently hears the bard", "hearing", p.listeners.get(target).is_some_and(|e| e.is_none())),
                    );
                }
            }
            ui.p("Record positive morale bonuses already included in each listener's saved defense totals, excluding this Inspire Courage effect.");
            for target in d.class_play.scene.actors.keys() {
                ui.form(
                    FormSpec::new("save_morale_included", "Record included morale")
                        .hidden("target", target)
                        .note(target)
                        .for_each(["Fortitude", "Reflex", "Will"], |f, kind| {
                            let amt = d.class_play.bard.save_morale_included.get(target).and_then(|m| m.get(kind)).copied().unwrap_or(0);
                            f.number(kind, kind, amt.to_string())
                        }),
                );
            }
        },
    );
}

pub(super) fn execute(
    e: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> Result<PlayResult, String> {
    match value(f, "op")? {
        "greatness_start" => {
            let mut targets = BTreeMap::new();
            for target in d.class_play.scene.actors.keys() {
                let first = f
                    .get(&format!("greatness_first_{target}"))
                    .filter(|s| !s.trim().is_empty());
                let second = f
                    .get(&format!("greatness_second_{target}"))
                    .filter(|s| !s.trim().is_empty());
                if first.is_none() && second.is_none() {
                    continue;
                }
                targets.insert(
                    target.clone(),
                    [
                        first
                            .ok_or("Supply both bonus Hit Dice")?
                            .parse::<u32>()
                            .map_err(|_| "Invalid first d10")?,
                        second
                            .ok_or("Supply both bonus Hit Dice")?
                            .parse::<u32>()
                            .map_err(|_| "Invalid second d10")?,
                    ],
                );
            }
            let roll = f
                .get("deaf_roll")
                .filter(|s| !s.is_empty())
                .map(|s| s.parse::<u32>().map_err(|_| "Invalid percentile roll"))
                .transpose()?;
            e.start_inspire_greatness(d, &targets, roll)
        }
        "greatness_stop" => e.stop_inspire_greatness(d),
        "greatness_hearing_ended" => e.stop_hearing_greatness(d, value(f, "target")?),
        "greatness_competence" => e.record_included_competence(
            d,
            value(f, "target")?,
            value(f, "attack")?
                .parse()
                .map_err(|_| "Invalid attack component")?,
            value(f, "fortitude")?
                .parse()
                .map_err(|_| "Invalid Fortitude component")?,
        ),
        "bard_concentration" => e.bard_concentration_check(
            d,
            value(f, "roll")?
                .parse()
                .map_err(|_| "Invalid Concentration die")?,
            value(f, "difficulty")?
                .parse()
                .map_err(|_| "Invalid Concentration DC")?,
            value(f, "distraction")?,
        ),
        "freedom_start" => {
            let roll = f
                .get("deaf_roll")
                .filter(|s| !s.is_empty())
                .map(|s| s.parse::<u32>().map_err(|_| "Invalid percentile roll"))
                .transpose()?;
            e.start_song_of_freedom(d, value(f, "target")?, roll)
        }
        "freedom_maintain" => e.maintain_song_of_freedom(d, true),
        "freedom_stop" => e.maintain_song_of_freedom(d, false),
        "freedom_release" => {
            let performance = d
                .class_play
                .bard
                .song_of_freedom
                .as_ref()
                .ok_or("No Song of Freedom performance")?;
            let mut requests = BTreeMap::new();
            for effect in d
                .class_play
                .combat
                .combat_state
                .effects
                .values()
                .filter(|effect| {
                    effect.target == performance.target
                        && effect.expires > d.class_play.scene.encounter.seconds
                })
            {
                let key = &effect.casting;
                let Some(roll) = f
                    .get(&format!("freedom_roll_{key}"))
                    .filter(|s| !s.trim().is_empty())
                else {
                    continue;
                };
                requests.insert(
                    key.clone(),
                    pcgen_core::bard::FreedomReleaseCheck {
                        effect_name: effect.name.clone(),
                        enchantment_transmutation_or_curse: f
                            .contains_key(&format!("freedom_curse_{key}")),
                        caster_level: 0,
                        spell_level: 0, // Native adapter replaces this with original captured level.
                        dispellable: f.contains_key(&format!("freedom_dispellable_{key}")),
                        cursed_item: f.contains_key(&format!("freedom_item_{key}")),
                        roll: roll.parse().map_err(|_| "Invalid caster-level check die")?,
                    },
                );
            }
            let suggestions = f
                .iter()
                .filter_map(|(key, value)| {
                    key.strip_prefix("freedom_suggestion_")
                        .filter(|_| !value.trim().is_empty())
                        .map(|key| (key, value))
                })
                .map(|(key, value)| {
                    Ok((
                        key.to_owned(),
                        value
                            .parse::<u32>()
                            .map_err(|_| "Invalid Suggestion release d20")?,
                    ))
                })
                .collect::<Result<BTreeMap<_, _>, String>>()?;
            e.release_song_of_freedom_effects_with_suggestions(d, &requests, &suggestions)
        }
        "heroics_start" => {
            let targets = d
                .class_play
                .scene
                .actors
                .keys()
                .filter(|id| f.contains_key(&format!("listener_{id}")))
                .cloned()
                .collect::<Vec<_>>();
            let roll = f
                .get("deaf_roll")
                .filter(|s| !s.is_empty())
                .map(|s| s.parse::<u32>().map_err(|_| "Invalid percentile roll"))
                .transpose()?;
            e.start_inspire_heroics(d, &targets, roll)
        }
        "heroics_stop" => e.stop_inspire_heroics(d),
        "heroics_hearing_ended" => e.stop_hearing_heroics(d, value(f, "target")?),
        "heroics_hearing_resumed" => e.resume_hearing_heroics(d, value(f, "target")?),
        "save_morale_included" => {
            let target = value(f, "target")?;
            if !d.class_play.scene.actors.contains_key(target) {
                return Err("Unknown target".into());
            }
            let mut amounts = BTreeMap::new();
            for kind in ["Fortitude", "Reflex", "Will"] {
                let amount = value(f, kind)?
                    .parse::<i32>()
                    .map_err(|_| "Invalid morale bonus")?;
                if !(0..=100).contains(&amount) {
                    return Err("Morale component must be between 0 and 100".into());
                }
                amounts.insert(kind.into(), amount);
            }
            let mut state = d.class_play.clone();
            state
                .bard
                .save_morale_included
                .insert(target.into(), amounts);
            state.revision = state.revision.checked_add(1).ok_or("Revision overflow")?;
            Ok(PlayResult {
                state,
                success: true,
                facts: vec![
                    "Included morale save components recorded; defense totals are unchanged."
                        .into(),
                ],
            })
        }
        "bard_suggestion_complete" => e.complete_bard_suggestion(d, value(f, "suggestion")?),
        "bard_suggestion_dispel" => {
            let die = f
                .get("dispel_die")
                .filter(|value| !value.trim().is_empty())
                .map(|value| value.parse().map_err(|_| "Invalid dispel-check d20"))
                .transpose()?;
            e.dispel_bard_suggestion(
                d,
                value(f, "suggestion")?,
                value(f, "dispel_casting")?,
                die,
                f.contains_key("dispel_path"),
            )
        }
        "bard_suggestion_suppression" => e.record_bard_suggestion_suppression(
            d,
            value(f, "suggestion")?,
            value(f, "suppression_source")?,
            f.contains_key("source_present"),
        ),
        "bard_suggestion_restored_sr" => e.resolve_suggestion_restored_sr(
            d,
            value(f, "suggestion")?,
            f.get("penetration")
                .filter(|value| !value.is_empty())
                .map(|value| value.parse().map_err(|_| "Invalid penetration die"))
                .transpose()?,
            f.contains_key("restored"),
        ),
        "bard_suggestion" => {
            let mut targets = BTreeMap::new();
            for (key, roll) in f {
                let Some(target) = key
                    .strip_prefix("suggest_will_")
                    .filter(|_| !roll.is_empty())
                else {
                    continue;
                };
                let penetration_roll = f
                    .get(&format!("suggest_sr_{target}"))
                    .filter(|s| !s.is_empty())
                    .map(|s| s.parse::<u32>().map_err(|_| "Invalid penetration roll"))
                    .transpose()?;
                targets.insert(
                    target.into(),
                    pcgen_core::bard::SuggestionTarget {
                        will_roll: roll.parse().map_err(|_| "Invalid Will roll")?,
                        penetration_roll,
                        understands_language: f.contains_key(&format!("suggest_language_{target}")),
                        reasonable_save_penalty: super::forms::number(
                            f,
                            &format!("suggest_penalty_{target}"),
                        )?,
                    },
                );
            }
            let lowered = targets
                .keys()
                .filter(|target| f.contains_key(&format!("suggest_lowered_{target}")))
                .cloned()
                .collect();
            let deaf_roll = f
                .get("suggest_deaf_roll")
                .filter(|value| !value.trim().is_empty())
                .map(|value| {
                    value
                        .parse()
                        .map_err(|_| "Invalid Suggestion deafness percentile")
                })
                .transpose()?;
            e.bard_suggestion_with_context(
                d,
                &pcgen_core::bard::BardSuggestionRequest {
                    instruction: value(f, "instruction")?.into(),
                    reasonable_and_not_obviously_harmful: f.contains_key("reasonable"),
                    mass: f.contains_key("mass"),
                    targets,
                },
                &lowered,
                deaf_roll,
            )
        }
        "fascinate_start" => {
            let rolls = f
                .iter()
                .filter_map(|(k, v)| {
                    k.strip_prefix("will_")
                        .filter(|_| !v.is_empty())
                        .map(|id| (id, v))
                })
                .map(|(id, v)| {
                    Ok((
                        id.to_owned(),
                        v.parse::<u32>().map_err(|_| "Invalid Will roll")?,
                    ))
                })
                .collect::<Result<BTreeMap<_, _>, String>>()?;
            let penetration_rolls = f
                .iter()
                .filter_map(|(k, v)| {
                    k.strip_prefix("fascinate_sr_")
                        .filter(|_| !v.is_empty())
                        .map(|id| (id, v))
                })
                .map(|(id, v)| {
                    Ok((
                        id.to_owned(),
                        v.parse::<u32>().map_err(|_| "Invalid penetration roll")?,
                    ))
                })
                .collect::<Result<BTreeMap<_, _>, String>>()?;
            let deaf_roll = f
                .get("fascinate_deaf_roll")
                .filter(|value| !value.trim().is_empty())
                .map(|value| {
                    value
                        .parse()
                        .map_err(|_| "Invalid Fascinate deafness percentile")
                })
                .transpose()?;
            e.start_fascinate_with_deafness(
                d,
                &pcgen_core::bard::FascinateRequest {
                    perform_skill: value(f, "perform_skill")?.into(),
                    perform_roll: super::forms::number(f, "perform_roll")?,
                    will_rolls: rolls,
                    penetration_rolls,
                    peaceful_and_mutually_visible: f.contains_key("peaceful"),
                },
                deaf_roll,
            )
        }
        "fascinate_threat" => {
            let rolls = f
                .iter()
                .filter_map(|(k, v)| {
                    k.strip_prefix("will_")
                        .filter(|_| !v.is_empty())
                        .map(|id| (id, v))
                })
                .map(|(id, v)| {
                    Ok((
                        id.to_owned(),
                        v.parse::<u32>().map_err(|_| "Invalid Will roll")?,
                    ))
                })
                .collect::<Result<BTreeMap<_, _>, String>>()?;
            e.fascinate_potential_threat(
                d,
                value(f, "perform_skill")?,
                super::forms::number(f, "perform_roll")?,
                &rolls,
            )
        }
        "fascinate_maintain" => {
            e.maintain_fascinate(d, f.contains_key("continue"), f.contains_key("threat"))
        }
        "countersong_stop" => e.stop_countersong(d),
        "countersong_retry" => {
            e.countersong_retry_effect(d, value(f, "target")?, value(f, "casting")?)
        }
        "countersong_round" => {
            let listeners = f
                .keys()
                .filter_map(|k| k.strip_prefix("listener_").map(str::to_owned))
                .collect::<Vec<_>>();
            let deaf_roll = f
                .get("countersong_deaf_roll")
                .filter(|value| !value.trim().is_empty())
                .map(|value| {
                    value
                        .parse()
                        .map_err(|_| "Invalid Countersong deafness percentile")
                })
                .transpose()?;
            e.countersong_round_with_deafness(
                d,
                value(f, "perform_skill")?,
                super::forms::number(f, "perform_roll")?,
                &listeners,
                f.contains_key("start"),
                deaf_roll,
            )
        }
        "competence_start" => {
            let deaf_roll = f
                .get("competence_deaf_roll")
                .filter(|value| !value.trim().is_empty())
                .map(|value| {
                    value
                        .parse()
                        .map_err(|_| "Invalid Inspire Competence deafness percentile")
                })
                .transpose()?;
            e.start_inspire_competence_with_deafness(
                d,
                value(f, "target")?,
                value(f, "skill")?,
                f.contains_key("mutual"),
                deaf_roll,
            )
        }
        "competence_maintain" => {
            e.maintain_inspire_competence(d, f.contains_key("continue"), f.contains_key("mutual"))
        }
        "competence_check" => {
            let p = d
                .class_play
                .bard
                .competence
                .as_ref()
                .ok_or("No competence performance")?;
            let total = e.inspired_ally_skill_total(
                d,
                &p.target,
                &p.skill,
                super::forms::number(f, "roll")?,
                value(f, "base_bonus")?
                    .parse()
                    .map_err(|_| "Invalid skill bonus")?,
                super::forms::number(f, "included")?,
            )?;
            let mut state = d.class_play.clone();
            state.revision = state.revision.checked_add(1).ok_or("Revision overflow")?;
            Ok(PlayResult {
                state,
                success: true,
                facts: vec![format!("Inspired ally skill total: {total}")],
            })
        }
        "courage_start" => {
            let listeners = f
                .keys()
                .filter_map(|k| k.strip_prefix("listener_").map(str::to_owned))
                .collect::<Vec<_>>();
            let roll = f
                .get("deaf_roll")
                .filter(|s| !s.is_empty())
                .map(|s| s.parse().map_err(|_| "Invalid percentile roll"))
                .transpose()?;
            e.start_inspire_courage(d, &listeners, roll)
        }
        "courage_stop" => e.stop_inspire_courage(d),
        "courage_listener" => {
            e.update_courage_listener(d, value(f, "target")?, f.contains_key("hearing"))
        }
        _ => Err("Unknown performance action".into()),
    }
}
