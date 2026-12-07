//! Complete Psionic Ardent: chronological, immutable acquisition choices.
use super::{
    form_spec::{FieldBuilder, FieldDef as F, FormCtx, FormSpec, StatusList, ENERGY_OPTIONS},
    forms::{number, value, FormError, FormResult},
};
use pcgen_core::ardent::{power_acquisition_level, ArdentHistoricalLearning, MANTLE_LEVELS};
use pcgen_engine::{CharacterDraft, Engine};
use std::collections::{BTreeMap, BTreeSet};

const SENSE_CHOICES: &[(&str, &str)] = &[
    ("low_light_vision", "Low-light vision"),
    ("darkvision", "Darkvision 60 feet"),
    (
        "double_low_light_vision",
        "Double existing low-light range (requires both senses)",
    ),
    (
        "extend_darkvision",
        "Extend existing darkvision 30 feet (requires both senses)",
    ),
];
const PHYSICAL_ABILITIES: &[(&str, &str)] = &[
    ("strength", "Strength"),
    ("dexterity", "Dexterity"),
    ("constitution", "Constitution"),
];
const ATTITUDES: &[(&str, &str)] = &[
    ("hostile", "Hostile"),
    ("unfriendly", "Unfriendly"),
    ("indifferent", "Indifferent"),
    ("friendly", "Friendly"),
    ("helpful", "Helpful"),
];
const PRIORITY_DECISIONS: &[(&str, &str)] = &[
    ("keep", "Keep the current primary mantles"),
    ("swap", "Swap one primary and one secondary mantle"),
];

pub(super) fn render(out: &mut String, id: &str, engine: &Engine, d: &CharacterDraft) {
    let class_level = d.level_in_class("Ardent");
    if class_level == 0 && d.ardent_learning.is_empty() {
        return;
    }
    let mut ui = FormCtx::new(out, id, d.class_play.revision);
    if class_level > 0 && d.level_in_class("Divine Mind") == 0 {
        render_mantle_actions(&mut ui, d, class_level);
    }
    render_learning(&mut ui, engine, d, class_level);
}

fn render_mantle_actions(ui: &mut FormCtx, d: &CharacterDraft, class_level: u32) {
    let acquired = |name: &str| {
        d.ardent_mantles
            .values()
            .any(|r| r.mantle == name && r.acquisition_class_level <= class_level)
    };
    if acquired("Time") {
        render_time_mantle(ui, d);
    }
    if acquired("Knowledge") {
        render_knowledge_mantle(ui, d);
    }
    if acquired("Energy") {
        render_energy_mantle(ui, d);
    }
    if acquired("Light and Darkness") {
        render_light_darkness_mantle(ui, d);
    }
    if acquired("Freedom") {
        render_freedom_mantle(ui, d);
    }
    if acquired("Physical Power") {
        ui.details("Physical Power granted ability", |ui| {
            ui.form_defs(
                "physical_power_mantle",
                "Spend focus for one-round +2 ability bonus",
                &[
                    F::Sel("Ability", "physical_ability", PHYSICAL_ABILITIES),
                    F::Text("Actual free-action circumstances", "source"),
                    F::Check(
                        "Actual own-turn free action and psionic focus are available",
                        "actual_action",
                    ),
                ],
            );
            ui.status_items(d.class_play.psionics.physical_power_boosts.iter().map(|fx| {
                format!(
                    "{} +2: {} through {}, before own turn {}; ended {:?}; actual HP contribution {}. {}",
                    fx.ability.key(),
                    fx.started,
                    fx.expires,
                    fx.expires_before_turn,
                    fx.ended,
                    fx.hp_bonus,
                    fx.source
                )
            }));
        });
    }
    if acquired("Communication") {
        ui.details("Communication mantle: rushed Diplomacy", |ui| {
            ui.form_defs(
                "communication_rushed_diplomacy",
                "Spend full-round action on rushed Diplomacy",
                &[
                    F::Text("Unique interaction ID", "event"),
                    F::Text("Registered interlocutor actor ID", "target"),
                    F::Num("Diplomacy d20", "die"),
                    F::Text(
                        "Interlocutor languages, comma-separated",
                        "target_languages",
                    ),
                    F::Text(
                        "Actual conversation and renewed-attempt permission source",
                        "source",
                    ),
                    F::Sel("Initial attitude", "initial", ATTITUDES),
                    F::Check(
                        "Both participants can actually hear this conversation",
                        "audible",
                    ),
                    F::Check(
                        "The real interaction and any repeat-attempt permission are established",
                        "actual_context",
                    ),
                ],
            );
            ui.status_items(d.class_play.scene.rushed_diplomacy.values().map(|r| {
                format!(
                    "{}: Diplomacy {}, {:?} to {:?}. {}",
                    r.event, r.total, r.initial, r.result, r.source
                )
            }));
        });
    }
}

fn render_time_mantle(ui: &mut FormCtx, d: &CharacterDraft) {
    ui.details_wrap(
        "Time mantle: delay actual incoming weapon damage",
        "Once per day, spend an immediate action and actual psionic focus. This supported path binds a current direct weapon hit on living self before damage, with no temporary HP or Shield Ally split at impact. Resolve original damage before advancing to its one-round deadline.",
        "Later immunity does not cancel original damage. The fixed damage is not mitigated a second time. Spell/energy packets, temporary HP at original impact and additional body regimes require further support.",
        |ui| {
            ui.form_defs(
                "time_mantle_delay_weapon",
                "Spend focus and immediate action to delay damage",
                &[
                    F::Text("Current direct incoming weapon hit ID on self", "hit"),
                    F::Text("Actual unsuppressed damaging trigger source", "source"),
                    F::Check(
                        "Actual unsuppressed Time mantle and damaging trigger are established",
                        "actual_context",
                    ),
                ],
            );
            for (hit, r) in &d.class_play.psionics.time_mantle_damage {
                ui.p(format!(
                    "{hit}: activated {}, due {}, frozen damage {:?}, settled {:?}. {}",
                    r.activated, r.due, r.damage, r.resolved, r.source
                ));
                ui.status_items(r.mantle_sources.iter().map(|s| {
                    format!("Time mantle source {}: {}", s.class_id, s.acquisition_source)
                }));
                if r.damage.is_some()
                    && r.resolved.is_none()
                    && r.due <= d.class_play.scene.encounter.seconds
                {
                    ui.action_hidden(
                        "time_mantle_damage_resolve",
                        "Apply due original damage once",
                        &[("hit", hit)],
                    );
                }
            }
        },
    );
}

fn render_knowledge_mantle(ui: &mut FormCtx, d: &CharacterDraft) {
    ui.details_intro(
        "Knowledge mantle: actual lore check",
        "Focused Knowledge permits checks as if trained. Spending focus supplies +5 on this one check and removes focused training; the existing native consumer requires actual ranks for a DC above 10 after expenditure. This operation does not grant lore answers or a retry.",
        |ui| {
            ui.form(
                FormSpec::new("divine_mind_knowledge", "Resolve native Knowledge check")
                    .defs(&[
                        F::Hidden("actor", "self"),
                        F::Hidden("actual_ranks", "0"),
                        F::Hidden("modifier", "0"),
                        F::Hidden("included_aura", "0"),
                        F::Text("Stable actual lore-question identity", "question"),
                        F::Text("Native Knowledge subskill", "skill"),
                        F::Num("Actual d20", "die"),
                        F::NumVal("Actual question difficulty", "dc", "10"),
                        F::Text("Question, difficulty and actual circumstances source", "source"),
                        F::Check(
                            "Spend actual Knowledge mantle focus for +5",
                            "spend_knowledge_focus",
                        ),
                        F::Check(
                            "Actual question and check circumstances are established",
                            "actual_context",
                        ),
                    ])
                    .custom(super::fate_granted_forms::knowledge_choice),
            );
            let mut results = StatusList::new();
            for r in d
                .class_play
                .psionics
                .divine_mind_knowledge_checks
                .values()
                .filter(|r| r.actor == "self")
            {
                if r.fate_mantle_bonus > 0 {
                    results.push_item(format!(
                        "Fate granted-ability increase +{} is included in the final total.",
                        r.fate_mantle_bonus
                    ));
                }
                results.push_item(format!(
                    "{}: {}, total {} vs DC {}, passed {}; focus bonus {}. {}",
                    r.question, r.skill, r.total, r.dc, r.passed, r.focus_bonus, r.source
                ));
                for s in &r.mantle_sources {
                    results.push_item(format!(
                        "Knowledge mantle source {}: {}",
                        s.class_id, s.acquisition_source
                    ));
                }
            }
            results.render_paragraphs(ui.out);
        },
    );
}

fn render_energy_mantle(ui: &mut FormCtx, d: &CharacterDraft) {
    ui.details_intro(
        "Energy mantle: temporary resistance",
        "Spend a standard action and actual psionic focus for resistance 5, increasing to 10 at Ardent 10. Duration is 3 + current Wisdom modifier rounds. Resistance does not require regaining focus and does not add to another resistance of the same type.",
        |ui| {
            ui.form_defs(
                "energy_mantle_resistance",
                "Activate sourced Ardent energy resistance",
                &[
                    F::Hidden("energy_class", "Ardent"),
                    F::Sel("Energy type", "energy_type", ENERGY_OPTIONS),
                    F::Text("Actual activation circumstances and source", "source"),
                    F::Check(
                        "Actual standard action and native focus are available",
                        "actual_action",
                    ),
                ],
            );
            let mut effects = StatusList::new();
            for fx in &d.class_play.psionics.energy_mantle_resistance {
                effects.push_item(format!(
                    "{:?} resistance {}, {} through {}. {}",
                    fx.energy, fx.amount, fx.started, fx.expires, fx.source
                ));
                if let Some(s) = &fx.acquisition {
                    effects.push_item(format!(
                        "Source {} {}, Wisdom {}, mantle acquisition: {}",
                        s.class_id, s.class_level, s.wisdom, s.mantle_source
                    ));
                }
            }
            effects.render_paragraphs(ui.out);
        },
    );
}

fn render_light_darkness_mantle(ui: &mut FormCtx, d: &CharacterDraft) {
    ui.details("Light and Darkness mantle: fixed sense choice", |ui| {
        if let Some(r) = &d.class_play.psionics.ardent_sense {
            ui.p(format!(
                "Choice {:?}; acquisition baseline low-light multiplier {}, darkvision {} feet; mantle slot {}, Ardent {}, character level {}. Mantle: {}. Choice: {}",
                r.sense.choice,
                r.sense.low_light_multiplier,
                r.sense.darkvision_feet,
                r.mantle_slot,
                r.acquisition_class_level,
                r.sense.character_level,
                r.mantle_source,
                r.sense.source
            ));
        } else {
            ui.form(
                FormSpec::new("ardent_sense", "Record Ardent sense choice")
                    .defs(&[
                        F::Sel("Acquisition choice", "sense_choice", SENSE_CHOICES),
                        F::Text("Actual live acquisition choice and source", "source"),
                    ])
                    .footer("Choose once when actually acquiring the mantle. Historical choices and repeated grants from another class require their own acquisition history."),
            );
        }
        ui.form(
            FormSpec::new(
                "divine_mind_sense_visibility",
                "Resolve actual mantle vision observation",
            )
            .defs(&[
                F::Text("Observed registered target", "target"),
                F::Text("Registered radial light source (blank for none)", "light_source"),
                F::NumVal("Ordinary bright radius, feet", "bright", "0"),
                F::NumVal("Ordinary shadowy outer radius, feet", "shadowy", "0"),
                F::Text(
                    "Actual lighting, source path and visibility circumstances",
                    "source",
                ),
                F::Check("Target is invisible", "invisible"),
                F::Check(
                    "Target is otherwise visible; hiding and obstructions are resolved",
                    "otherwise_visible",
                ),
            ])
            .footer("Ordinary radial illumination only. Magical darkness and special light effects require their own rules. This observation does not set attack concealment."),
        );
    });
}

fn render_freedom_mantle(ui: &mut FormCtx, d: &CharacterDraft) {
    ui.details_intro(
        "Freedom mantle: opposed grapple checks",
        "Choose the actual grapple or Escape Artist check below. The source is the acquired Ardent Freedom mantle. Complete external modifiers and physical circumstances remain sourced scene facts. The general Escape Artist escape form resolves escaping the entire grapple.",
        |ui| {
            for escape_artist in [false, true] {
                ui.form(
                    FormSpec::new("physical_power_check", "Resolve this actual check")
                        .defs(&[
                            F::Hidden("actor", "self"),
                            F::Hidden("freedom_class", "Ardent"),
                            F::Hidden("resist_or_escape", "on"),
                            F::Hidden("included_aura", "0"),
                            F::Hidden("included_earth", "0"),
                            F::Hidden("strength", "10"),
                            F::Hidden("opposing_strength", "10"),
                            F::Hidden("spend_freedom_focus", "on"),
                            F::Hidden(
                                if escape_artist {
                                    "escape_artist"
                                } else {
                                    "grapple"
                                },
                                "on",
                            ),
                            F::Note(if escape_artist {
                                "Escape Artist against the opponent's grapple check."
                            } else {
                                "Grapple check resisting or escaping a grapple."
                            }),
                            F::Text("Unique actual check event", "event"),
                            F::Text("Registered opponent actor ID", "opponent"),
                            F::Num("Actual d20", "die"),
                            F::Num("Opponent d20", "opposed_die"),
                            F::NumVal(
                                "Complete own modifier (ignored for native pin escape)",
                                "modifier",
                                "0",
                            ),
                            F::NumVal("Complete opponent grapple modifier", "opposing_modifier", "0"),
                            F::NumVal(
                                "Freedom aura already included, if supplied by an external emitter",
                                "included_freedom",
                                "0",
                            ),
                            F::Text(
                                "Actual check, modifiers and physical circumstances source",
                                "source",
                            ),
                            F::Note("This Freedom use spends actual psionic focus for the Ardent manifester-level bonus on an executed success or failure."),
                        ])
                        .when(escape_artist, |f| {
                            f.check(
                                "Execute native pin escape: spend a standard action; success leaves self grappling",
                                "execute_pin_escape",
                            )
                        })
                        .check(
                            "Actual check prerequisites and circumstances are resolved",
                            "actual_context",
                        ),
                );
            }
            ui.status_items(
                d.class_play
                    .psionics
                    .physical_power_checks
                    .iter()
                    .filter_map(|(ev, r)| {
                        let s = r.freedom_source.as_ref()?;
                        Some(format!(
                            "{ev}: {} ML {}, total {} vs {}, passed {}. Acquisition: {}. Check: {}",
                            s.class_id,
                            s.manifester_level,
                            r.total,
                            r.opposed,
                            r.passed,
                            s.acquisition_source,
                            r.request.source
                        ))
                    }),
            );
        },
    );
}

fn render_learning(ui: &mut FormCtx, engine: &Engine, d: &CharacterDraft, class_level: u32) {
    let open = d.ardent_learning.last_key_value().map(|(level, _)| *level);
    let next_level = open.map_or(1, |level| level + 1);
    let primary = engine
        .ardent_primary_mantles(d)
        .ok()
        .map(|v| v.into_iter().collect::<BTreeSet<_>>());
    let counts = d
        .ardent_powers
        .values()
        .fold(BTreeMap::<String, u32>::new(), |mut c, p| {
            *c.entry(p.mantle.clone()).or_default() += 1;
            c
        });
    ui.details_wrap(
        "Ardent learning and mantle choices",
        "Record each acquired Ardent level in order. Choose its mantles before its powers, and record any level 8 or 15 priority decision before advancing. Recorded choices and learning contexts cannot be overwritten.",
        "These operations record learning and mantle priorities. Knowing a power does not by itself implement its manifestation or effects. Historical learning uses baseline Ardent manifester levels; other learning modifiers require further support.",
        |ui| {
            if let Some(level) = open {
                ui.p(format!("Open learning level: Ardent {level}. Current character: Ardent {class_level}, total level {}.", d.total_level()));
            }
            if next_level <= class_level && next_level <= 20 {
                ui.form(
                    FormSpec::new("ardent_learning_level", "Record this learning level once")
                        .number("Next acquired Ardent class level", "level", next_level.to_string())
                        .defs(&[
                            F::CheckVal("This is an earlier learning level with historical evidence", "historical", next_level < class_level),
                            F::Num("Total character level at that earlier acquisition", "historical_character_level"),
                            F::Num("Actual Wisdom at that earlier acquisition", "historical_wisdom"),
                            F::Text("Historical level and Wisdom evidence (required for earlier levels)", "historical_source"),
                            F::Text("Actual level acquisition source", "source"),
                        ])
                        .footer("For the current Ardent level, leave historical mode unchecked; current character level and Wisdom are derived. Earlier levels require their actual historical values."),
                );
            }
            let mantle_slot = d.ardent_mantles.len() as u32 + 1;
            if let Some(acq) = MANTLE_LEVELS.get(mantle_slot.saturating_sub(1) as usize).copied().filter(|l| Some(*l) == open) {
                let avail = engine.ardent_mantle_options().into_iter().filter(|m| !d.ardent_mantles.values().any(|r| r.mantle == *m));
                ui.form(
                    FormSpec::new("ardent_mantle_select", "Select this mantle once")
                        .number("Next mantle slot", "slot", mantle_slot.to_string())
                        .select_values("New mantle", "mantle", avail, None)
                        .text("Actual mantle choice source", "source", "")
                        .footer(format!("This mantle is acquired at Ardent {acq}. The first two mantle slots are primary; later slots begin as secondary.")),
                );
            }
            let power_slot = d.ardent_powers.len() as u32 + 1;
            if let Some(acq) = power_acquisition_level(power_slot).filter(|l| Some(*l) == open) {
                let mantles = d.ardent_mantles.values().filter(|r| r.acquisition_class_level <= acq).map(|r| r.mantle.as_str());
                ui.form(
                    FormSpec::new("ardent_power_select", "Learn this power once")
                        .number("Next known-power slot", "slot", power_slot.to_string())
                        .select_values("Acquired source mantle", "mantle", mantles, None)
                        .defs(&[
                            F::Text("Power name from that mantle's printed list", "power"),
                            F::Text("Actual learned-power choice source", "source"),
                        ])
                        .footer("The learning level's Wisdom and manifester level determine eligibility. The first two powers must cost 1 PP. Primary and secondary counts, duplicate powers, mandatory catch-up and any printed exhaustion exception are enforced when selecting."),
                );
            }
            if let Some(level) = open.filter(|l| [8, 15].contains(l) && !d.ardent_priority.contains_key(l)) {
                ui.form(
                    FormSpec::new("ardent_priority_decide", "Record this priority decision once")
                        .number("Ardent priority-decision level", "level", level.to_string())
                        .defs(&[F::Sel("Decision", "decision", PRIORITY_DECISIONS)])
                        .when_some(primary.as_ref(), |f, primary| {
                            let secondary = d.ardent_mantles.values().filter(|r| !primary.contains(&r.mantle)).map(|r| r.mantle.as_str());
                            f.select_values("Primary mantle to demote (swap only)", "demote", primary.iter().map(String::as_str), None)
                                .select_values("Secondary mantle to promote (swap only)", "promote", secondary, None)
                        })
                        .text("Actual priority decision source", "source", "")
                        .footer("Complete this level's mantle acquisition first. A promoted mantle that trails another mantle creates a mandatory next-level learning obligation until its known-power count exceeds every other mantle. Keeping priorities is also a recorded decision."),
                );
            }
            ui.details("Recorded acquisition history", |ui| {
                let mut h = StatusList::new();
                for (level, r) in &d.ardent_learning {
                    h.push_item(format!("Ardent {level}: character level {}, Wisdom {}, baseline ML {}, historical {}. {}", r.character_level, r.wisdom, r.manifester_level, r.historical, r.source));
                }
                for (slot, r) in &d.ardent_mantles {
                    let priority = match &primary {
                        Some(p) if p.contains(&r.mantle) => "primary",
                        Some(_) => "secondary",
                        None => "initial primary selection incomplete",
                    };
                    h.push_item(format!("Mantle slot {slot}: {} ({priority}), {} known powers; acquired at Ardent {}, character level {}. {}", r.mantle, counts.get(&r.mantle).copied().unwrap_or(0), r.acquisition_class_level, r.character_level, r.source));
                }
                for (slot, p) in &d.ardent_powers {
                    h.push_item(format!("Power slot {slot}: {} from {}, level {}, minimum {} PP; acquired at Ardent {}, character level {}; exhaustion exception {}. {}", p.power_name, p.mantle, p.power_level, p.minimum_power_points, p.acquisition_class_level, p.character_level, p.exhausted_choice, p.source));
                }
                for (level, dec) in &d.ardent_priority {
                    let desc = match (&dec.demoted, &dec.promoted) {
                        (Some(old), Some(new)) => format!("Demoted {old}; promoted {new}"),
                        _ => "Kept the existing primary mantles".into(),
                    };
                    let catch_up = if dec.catch_up_required {
                        match dec.catch_up_completed {
                            Some(l) => format!("Mandatory learning completed at Ardent {l}"),
                            None => "Mandatory next-level learning remains incomplete".into(),
                        }
                    } else {
                        "No mandatory catch-up was required".into()
                    };
                    h.push_item(format!("Ardent {level} priority: {desc}. {catch_up}. {}", dec.source));
                }
                h.render_paragraphs(ui.out);
            });
        },
    );
}

pub(super) fn execute(
    engine: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> FormResult<CharacterDraft> {
    match value(f, "op")? {
        "ardent_learning_level" => {
            let historical = if f.contains_key("historical") {
                Some(ArdentHistoricalLearning {
                    character_level: number(f, "historical_character_level")?,
                    wisdom: value(f, "historical_wisdom")?.parse::<i32>().map_err(|_| {
                        FormError::invalid_field("Historical Wisdom must be an integer")
                    })?,
                    source: value(f, "historical_source")?.into(),
                })
            } else {
                None
            };
            Ok(engine.record_ardent_learning_level(
                d,
                number(f, "level")?,
                historical.as_ref(),
                value(f, "source")?,
            )?)
        }
        "ardent_mantle_select" => Ok(engine.select_ardent_mantle(
            d,
            number(f, "slot")?,
            value(f, "mantle")?,
            value(f, "source")?,
        )?),
        "ardent_power_select" => Ok(engine.select_ardent_power(
            d,
            number(f, "slot")?,
            value(f, "mantle")?,
            value(f, "power")?,
            value(f, "source")?,
        )?),
        "ardent_priority_decide" => {
            let (demote, promote) = match value(f, "decision")? {
                "keep" => (None, None),
                "swap" => (Some(value(f, "demote")?), Some(value(f, "promote")?)),
                _ => {
                    return Err(FormError::invalid_field(
                        "Choose to keep the current priorities or swap one primary and secondary mantle",
                    ))
                }
            };
            Ok(engine.decide_ardent_priority(
                d,
                number(f, "level")?,
                demote,
                promote,
                value(f, "source")?,
            )?)
        }
        _ => Err(FormError::invalid_field(
            "Unknown Ardent acquisition operation",
        )),
    }
}
