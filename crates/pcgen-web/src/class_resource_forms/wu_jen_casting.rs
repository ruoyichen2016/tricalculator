//! Wu Jen spellbook, Watchful/Guardian Spirit, taboo, and one-round casting forms.

use super::super::form_spec::{
    FieldBuilder, FieldDef as F, FormCtx, FormSpec, SelectOption, StatusList,
};
use super::super::forms::{
    activation_injuries, activation_injury_inputs, number, value, FormError, FormResult,
};
use super::serde_form::{checkbox, deserialize_form, from_str, opt_from_str, parse_enum, scalar};
use pcgen_core::magic::{ArmorContext, CastRequest, SaveKind};
use pcgen_engine::{class_play::PlayResult, CharacterDraft, Engine};
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};

const ARMOR_WEIGHTS: &[(&str, &str)] = &[
    ("none", "None"),
    ("light", "Light"),
    ("medium", "Medium"),
    ("heavy", "Heavy"),
];
const SHIELD_WEIGHTS: &[(&str, &str)] = &[
    ("none", "None"),
    ("light", "Light"),
    ("heavy", "Heavy"),
    ("tower", "Tower"),
];
const DISTRACTION_KINDS: &[(&str, &str)] = &[
    ("vigorous_motion", "Vigorous motion"),
    ("violent_motion", "Violent motion"),
    ("extraordinary_motion", "Extraordinarily violent motion"),
    ("entangled", "Entangled"),
    (
        "blinding_wind_rain",
        "High wind with blinding rain or sleet",
    ),
    ("wind_driven_debris", "Wind-driven hail, dust or debris"),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub(super) enum WuJenCastingOp {
    OneRoundHailStart,
    OneRoundInjury,
    OneRoundDistraction,
    OneRoundSpellDistraction,
    OneRoundComplete,
    OneRoundEnd,
    HailAreaAllocate,
    WuJenBookAccess,
    WuJenBookCapacity,
    GuardianSpiritQueue,
    GuardianSpiritClear,
    GuardianSpiritPoisonQueue,
    GuardianSpiritSlipperyQueue,
    GuardianSpiritNegativeLevelQueue,
    GuardianSpiritDiseaseQueue,
    WuJenTabooBreach,
    WuJenExtraTabooBreach,
    WatchfulSpiritInitiative,
}

#[derive(Debug, Deserialize)]
pub(super) struct OneRoundHailStartForm {
    pub(super) one_round_track: String,
    pub(super) one_round_armor: pcgen_core::magic::ArmorWeight,
    pub(super) one_round_shield: pcgen_core::magic::ShieldWeight,
    #[serde(deserialize_with = "from_str")]
    pub(super) one_round_armor_failure: u32,
    #[serde(deserialize_with = "from_str")]
    pub(super) one_round_shield_failure: u32,
    #[serde(default, deserialize_with = "opt_from_str")]
    pub(super) one_round_defensive_die: Option<u32>,
    #[serde(default, deserialize_with = "checkbox")]
    pub(super) one_round_initial_resolved: bool,
}

#[derive(Debug, Deserialize)]
pub(super) struct OneRoundCompleteForm {
    pub(super) one_round_casting: String,
    #[serde(default, deserialize_with = "checkbox")]
    pub(super) one_round_other_resolved: bool,
    #[serde(default, deserialize_with = "opt_from_str")]
    pub(super) one_round_failure_die: Option<u32>,
}

#[derive(Debug, Deserialize)]
pub(super) struct WuJenBookCapacityForm {
    pub(super) wu_jen_book: String,
    #[serde(deserialize_with = "from_str")]
    pub(super) book_pages: u32,
    pub(super) wu_jen_book_source: String,
    #[serde(default, deserialize_with = "checkbox")]
    pub(super) actual_book: bool,
}

#[derive(Debug, Deserialize)]
pub(super) struct WatchfulSpiritInitiativeForm {
    pub(super) initiative_event: String,
    pub(super) initiative_source: String,
    #[serde(deserialize_with = "from_str")]
    pub(super) original_die: u32,
    #[serde(deserialize_with = "from_str")]
    pub(super) reroll_die: u32,
    #[serde(default, deserialize_with = "checkbox")]
    pub(super) initiative_immediate: bool,
}

pub(super) fn render_wu_jen(out: &mut String, id: &str, d: &CharacterDraft, engine: &Engine) {
    if d.level_in_class("Wu Jen") == 0 {
        return;
    }
    let mut ui = FormCtx::new(out, id, d.class_play.revision);
    render_wu_jen_spellbooks(&mut ui, d, engine);
    render_watchful_spirit(&mut ui, d, engine);
}

fn render_wu_jen_spellbooks(ui: &mut FormCtx, d: &CharacterDraft, engine: &Engine) {
    let books: BTreeSet<&str> = d
        .spells
        .iter()
        .filter(|spell| {
            spell
                .class_id
                .as_deref()
                .is_some_and(|class| class.eq_ignore_ascii_case("Wu Jen"))
        })
        .filter_map(|spell| spell.book.as_deref())
        .chain(
            d.class_play
                .arcane
                .wu_jen_book_access
                .keys()
                .map(String::as_str),
        )
        .collect();

    ui.section("wu-jen-book-access", "Wu Jen spellbook access", "", |ui| {
        ui.form(
            FormSpec::new("wu_jen_book_access", "Record book availability")
                .select_values("Recorded book", "wu_jen_book", books.iter().copied(), None)
                .defs(&[
                    F::Check(
                        "Book is currently available for preparation",
                        "wu_jen_book_available",
                    ),
                    F::Text("Book access or loss evidence", "wu_jen_book_source"),
                ]),
        );
        ui.p("Unavailable books block new preparations from them. Existing prepared spells remain usable; Read Magic can be prepared from memory.");
    });

    ui.section(
        "wu-jen-book-space",
        "Spellbook space",
        "Ordinary books hold 100 pages. Each spell uses one page per spell level, with one page for a cantrip. Free level spells consume pages but have no writing time or material cost. Record special capacities from their actual source.",
        |ui| {
            for book in &books {
                match engine.wu_jen_book_space(d, book) {
                    Ok((used, capacity)) => {
                        ui.p(format!(
                            "{book}: {used}/{capacity} written, reserved or spoiled pages."
                        ));
                    }
                    Err(error) => ui.p(format!("{book}: {error}")),
                }
            }
            ui.form_defs(
                "wu_jen_book_capacity",
                "Record book capacity",
                &[
                    F::Text("Physical book identity (may be a new empty book)", "wu_jen_book"),
                    F::NumVal("Actual page capacity", "book_pages", "100"),
                    F::Text("Capacity rule/item source", "wu_jen_book_source"),
                    F::Check(
                        "This is the actual physical book and its sourced capacity",
                        "actual_book",
                    ),
                ],
            );
            ui.p("This records space only. It does not create an item, debit money, grant book access or copy a spell.");
        },
    );
}

fn render_watchful_spirit(ui: &mut FormCtx, d: &CharacterDraft, engine: &Engine) {
    ui.section(
        "watchful-spirit",
        "Watchful Spirit",
        "Reroll an initiative check immediately before learning your initiative order. Keep the higher die. One use per day, or two with Guardian Spirit.",
        |ui| {
            if engine.has_guardian_spirit(d) || d.class_play.arcane.guardian_spirit_save.is_some() {
                render_guardian_spirit(ui, d, engine);
            }
            render_wu_jen_taboos(ui, d);
            let used = d
                .class_play
                .scene
                .resources
                .daily
                .get("watchful_spirit_initiative")
                .copied()
                .unwrap_or(0);
            ui.p(format!("Initiative rerolls spent today: {used}."));
            ui.form_defs(
                "watchful_spirit_initiative",
                "Use Watchful Spirit",
                &[
                    F::Text("Unique original initiative event", "initiative_event"),
                    F::Num("Original initiative d20 (1–20)", "original_die"),
                    F::Num("Reroll d20 (1–20)", "reroll_die"),
                    F::Text("Original check and timing evidence", "initiative_source"),
                    F::Check(
                        "This is immediate use after the original check, before initiative order is known",
                        "initiative_immediate",
                    ),
                ],
            );
            if !d.class_play.arcane.watchful_spirit_initiative.is_empty() {
                ui.details("Recorded initiative rerolls", |ui| {
                    StatusList::from_items(
                        d.class_play.arcane.watchful_spirit_initiative.iter().map(
                            |(event, record)| {
                                format!(
                                    "{event}: dice {}/{}, kept {}, modifier {:+}, total {}; encounter second {}. Source: {}",
                                    record.original,
                                    record.reroll,
                                    record.selected,
                                    record.modifier,
                                    record.total,
                                    record.seconds,
                                    record.source
                                )
                            },
                        ),
                    )
                    .render_list(ui.out);
                });
            }
        },
    );
}

fn render_guardian_spirit(ui: &mut FormCtx, d: &CharacterDraft, engine: &Engine) {
    ui.details_intro(
        "Guardian Spirit saving throw",
        "Immediately reroll one saving throw per day. Use the replacement even if worse. This is separate from initiative rerolls.",
        |ui| {
            let used = d
                .class_play
                .scene
                .resources
                .daily
                .get("guardian_spirit_save")
                .copied()
                .unwrap_or(0);
            ui.p(format!("Saving-throw rerolls spent today: {used}/1."));
            if let Some(pending) = &d.class_play.arcane.guardian_spirit_save {
                ui.p(format!(
                    "Pending {:?} save: {}, round {}, encounter second {}, replacement d20 {}.",
                    pending.kind, pending.casting, pending.round, pending.seconds, pending.reroll
                ));
                ui.action("guardian_spirit_clear", "Clear unused save input");
                return;
            }
            if used != 0 || !engine.has_guardian_spirit(d) {
                return;
            }
            let casting_opts = d
                .class_play
                .scene
                .cast_effects
                .iter()
                .filter(|(_, effect)| {
                    !effect.ended
                        && effect
                            .defense
                            .as_ref()
                            .is_some_and(|rule| rule.save != SaveKind::None)
                        && !effect
                            .resolved
                            .contains_key(&format!("{}:self", effect.round))
                })
                .map(|(casting, effect)| {
                    SelectOption::new(
                        casting,
                        format!("{casting} · {} · round {}", effect.spell, effect.round),
                    )
                });
            ui.form(
                FormSpec::new("guardian_spirit_queue", "Queue Guardian Spirit save replacement")
                    .select("Incoming casting", "guardian_casting", casting_opts)
                    .defs(&[
                        F::Num("Replacement save d20 (1–20)", "guardian_die"),
                        F::Check(
                            "Use immediately after the original save roll, before its consequences are committed",
                            "guardian_immediate",
                        ),
                    ]),
            );
            ui.p("Then resolve the incoming spell save with its original d20. The engine applies the queued replacement and spends the use only for an actual save.");

            let poison_opts = d
                .class_play
                .combat
                .tactics
                .poison_exposures
                .iter()
                .enumerate()
                .filter(|(index, exposure)| {
                    exposure.target == "self"
                        && !d
                            .class_play
                            .combat
                            .tactics
                            .poison_progress
                            .get(index)
                            .is_some_and(|p| p.secondary_resolved)
                })
                .map(|(index, exposure)| {
                    SelectOption::new(
                        index.to_string(),
                        format!(
                            "{index}: {} · dose {}",
                            exposure.poison.name, exposure.poison.dose_id
                        ),
                    )
                });
            ui.form(
                FormSpec::new("guardian_spirit_poison_queue", "Queue poison save replacement")
                    .select("Poison exposure on self", "guardian_exposure", poison_opts)
                    .defs(&[
                        F::Check(
                            "Secondary stage (requires resolved initial stage and one minute elapsed)",
                            "guardian_secondary",
                        ),
                        F::Num("Replacement Fortitude d20 (1–20)", "guardian_poison_die"),
                        F::Check(
                            "Use immediately after the original poison save roll, before consequences are committed",
                            "guardian_poison_immediate",
                        ),
                    ]),
            );
            ui.p("Resolve that poison stage with its original save die. The queued replacement changes its actual native save result; it grants no new poison save.");
            render_guardian_spirit_due_queues(ui, d);
        },
    );
}

fn render_guardian_spirit_due_queues(ui: &mut FormCtx, d: &CharacterDraft) {
    let now = d.class_play.scene.encounter.seconds;
    let slippery_opts: Vec<SelectOption> = d
        .class_play
        .martial_stealth
        .slippery_mind
        .iter()
        .filter(|(_, retry)| !retry.resolved && retry.due_seconds == now)
        .map(|(key, retry)| {
            SelectOption::new(
                key,
                format!("{key} · source {} · {:?}", retry.casting, retry.save),
            )
        })
        .collect();
    if !slippery_opts.is_empty() {
        ui.form(
            FormSpec::new(
                "guardian_spirit_slippery_queue",
                "Queue Slippery Mind save replacement",
            )
            .select("Due Slippery Mind retry", "guardian_retry", slippery_opts)
            .defs(&[
                F::Num("Replacement save d20 (1–20)", "guardian_slippery_die"),
                F::Check(
                    "Use immediately after the original retry roll, before consequences are committed",
                    "guardian_slippery_immediate",
                ),
            ]),
        );
        ui.p("Then resolve the selected retry with its original d20. Guardian Spirit changes the roll without granting another retry.");
    }

    let disease_opts: Vec<SelectOption> = d
        .class_play
        .divine
        .necromancy
        .diseases
        .iter()
        .enumerate()
        .filter(|(_, case)| case.target == "self" && case.due <= now)
        .map(|(index, case)| {
            SelectOption::new(
                index.to_string(),
                format!(
                    "{index}: {} · due {} · consecutive successes {}",
                    case.rule.name, case.due, case.successes
                ),
            )
        })
        .collect();
    if !disease_opts.is_empty() {
        ui.form(
            FormSpec::new(
                "guardian_spirit_disease_queue",
                "Queue daily disease save replacement",
            )
            .select("Due daily disease save", "guardian_disease", disease_opts)
            .defs(&[
                F::Num("Replacement Fortitude d20 (1–20)", "guardian_disease_die"),
                F::Check(
                    "Replace only the extra blindness/drain save if actual damage triggers it; leave the primary daily save unchanged",
                    "guardian_disease_extra",
                ),
                F::Check(
                    "Use immediately after the selected original disease save roll, before consequences are committed",
                    "guardian_disease_immediate",
                ),
            ]),
        );
        ui.p("Then resolve the selected disease's daily save with its original d20. This does not grant an extra daily save or replace an initial infection check.");
    }

    let neg_opts: Vec<SelectOption> = d
        .class_play
        .divine
        .necromancy
        .negative_levels
        .iter()
        .enumerate()
        .filter(|(_, level)| level.target == "self" && level.due <= now)
        .map(|(index, level)| {
            SelectOption::new(
                index.to_string(),
                format!(
                    "Negative level {index} · due {} · DC {}",
                    level.due, level.dc
                ),
            )
        })
        .collect();
    if !neg_opts.is_empty() {
        ui.form(
            FormSpec::new(
                "guardian_spirit_negative_level_queue",
                "Queue negative-level save replacement",
            )
            .select(
                "Due negative-level removal save",
                "guardian_negative_level",
                neg_opts,
            )
            .defs(&[
                F::Num("Replacement Fortitude d20 (1–20)", "guardian_negative_die"),
                F::Check(
                    "Use immediately after the original removal save roll, before consequences are committed",
                    "guardian_negative_immediate",
                ),
            ]),
        );
        ui.p("Then resolve that negative level normally with the original d20. This grants no early or additional removal save.");
    }
}

fn render_wu_jen_taboos(ui: &mut FormCtx, d: &CharacterDraft) {
    if !d.extra_wu_jen_spell_secrets.is_empty() {
        let opts = d.extra_wu_jen_spell_secrets.iter().map(|(slot, record)| {
            SelectOption::new(
                slot.to_string(),
                format!("Extra secret {slot}: {}", record.taboo),
            )
        });
        ui.form(
            FormSpec::new(
                "wu_jen_extra_taboo_breach",
                "Record extra-secret taboo violation",
            )
            .select("Violated extra-secret taboo", "extra_taboo_slot", opts)
            .defs(&[
                F::Text("Unique violation event", "taboo_event"),
                F::Text("Violation evidence and adjudication", "taboo_source"),
                F::Check(
                    "The selected extra-secret taboo was actually violated",
                    "taboo_confirmed",
                ),
            ]),
        );
    }
    if !d.wu_jen_taboos.is_empty() {
        let opts = d.wu_jen_taboos.iter().map(|(level, taboo)| {
            SelectOption::new(level.to_string(), format!("Class level {level}: {taboo}"))
        });
        ui.details_form(
            "Wu Jen taboo violations",
            "A confirmed violation prevents further spellcasting for the rest of the day. Daily calendar refresh clears the restriction; existing effects continue.",
            FormSpec::new("wu_jen_taboo_breach", "Record taboo violation")
                .select("Violated acquired taboo", "taboo_level", opts)
                .defs(&[
                    F::Text("Unique violation event", "taboo_event"),
                    F::Text("Violation evidence and adjudication", "taboo_source"),
                    F::Check(
                        "This event actually violated the selected taboo",
                        "taboo_confirmed",
                    ),
                ]),
        );
    }
    if !d.class_play.arcane.wu_jen_taboo_breaches.is_empty() {
        ui.details("Recorded taboo violations", |ui| {
            StatusList::from_items(d.class_play.arcane.wu_jen_taboo_breaches.iter().map(
                |(event, breach)| {
                    let status = breach
                        .cleared_at
                        .map(|seconds| format!("cleared at encounter second {seconds}"))
                        .unwrap_or_else(|| "active: no further spellcasting today".into());
                    format!(
                        "{event}: {}; {status}. Source: {}",
                        breach.taboo, breach.source
                    )
                },
            ))
            .render_list(ui.out);
        });
    }
}

pub(super) fn render_one_round_casting(
    out: &mut String,
    id: &str,
    d: &CharacterDraft,
    engine: &Engine,
) {
    let tracks = engine
        .pack()
        .classes
        .values()
        .filter(|class| d.level_in_class(&class.id) > 0)
        .filter(|class| {
            engine.spell_catalog(d, &class.id).is_ok_and(|spells| {
                spells.iter().any(|spell| {
                    spell.known
                        && !spell.prohibited
                        && spell.spell.eq_ignore_ascii_case("Hail of Stone")
                })
            })
        })
        .collect::<Vec<_>>();
    if tracks.is_empty() && d.class_play.arcane.one_round_castings.is_empty() {
        return;
    }
    let mut ui = FormCtx::new(out, id, d.class_play.revision);
    ui.section("one-round-casting", "One-round casting", "", |ui| {
        if !tracks.is_empty() {
            let track_opts = tracks
                .iter()
                .map(|class| SelectOption::new(&class.id, &class.name));
            ui.form(
                FormSpec::new("one_round_hail_start", "Begin Hail of Stone · full-round action")
                    .select("Hail of Stone casting track", "one_round_track", track_opts)
                    .defs(&[
                        F::Sel("Armor", "one_round_armor", ARMOR_WEIGHTS),
                        F::Sel("Shield", "one_round_shield", SHIELD_WEIGHTS),
                        F::NumVal("Armor spell failure percent", "one_round_armor_failure", "0"),
                        F::NumVal("Shield spell failure percent", "one_round_shield_failure", "0"),
                        F::Check(
                            "Initial threats and distractions are resolved",
                            "one_round_initial_resolved",
                        ),
                        F::Num(
                            "Optional defensive Concentration d20 (1–20)",
                            "one_round_defensive_die",
                        ),
                    ])
                    .custom(|buf| activation_injury_inputs(buf, d, "one_round_initial_injury_")),
            );
            ui.p("The effect completes at your next turn boundary; resolve any frozen arcane spell failure chance then. Starting grants no immediate damage.");
        }
        for (key, casting) in &d.class_play.arcane.one_round_castings {
            render_one_round_entry(ui, d, key, casting);
        }
    });
}

fn render_one_round_entry(
    ui: &mut FormCtx,
    d: &CharacterDraft,
    key: &str,
    casting: &pcgen_core::magic::OneRoundCasting,
) {
    ui.details(format!("{key}: {}", casting.effect.spell), |ui| {
        ui.p(format!(
            "Ready at encounter second {}; completed {}. End reason: {}",
            casting.ready_at,
            casting.completed,
            casting.ended.as_deref().unwrap_or("None")
        ));
        if !casting.distractions.is_empty() {
            StatusList::from_items(casting.distractions.iter().map(|(event, check)| {
                format!(
                    "{event}: {:?}, d20 {}, total {} vs DC {}, passed {}. Source: {}",
                    check.kind, check.die, check.total, check.dc, check.passed, check.source
                )
            }))
            .render_list(ui.out);
        }
        if let Some(area) = d.class_play.arcane.hail_of_stone_areas.get(key) {
            ui.p(format!(
                "Frozen cylinder at ({}, {}), encounter second {}. Creatures: {}. Geometry source: {}",
                area.x,
                area.y,
                area.seconds,
                area.recipients.iter().cloned().collect::<Vec<_>>().join(", "),
                area.geometry_source
            ));
        } else if casting.completed
            && casting.completed_at == Some(d.class_play.scene.encounter.seconds)
            && d.class_play
                .scene
                .cast_effects
                .get(key)
                .is_some_and(|effect| !effect.ended && effect.resolved.is_empty())
        {
            let creatures: Vec<(usize, &str)> = d
                .class_play
                .scene
                .actors
                .iter()
                .enumerate()
                .filter(|(_, (_, actor))| {
                    !actor.dead && actor.body != pcgen_core::class_play::TargetBody::Object
                })
                .map(|(index, (target, _))| (index, target.as_str()))
                .collect();
            ui.form(
                FormSpec::new(
                    "hail_area_allocate",
                    "Freeze instantaneous cylinder recipients",
                )
                .hidden("one_round_casting", key)
                .defs(&[
                    F::NumVal("Cylinder origin grid x", "hail_x", "0"),
                    F::NumVal("Cylinder origin grid y", "hail_y", "0"),
                ])
                .fieldset("All affected creatures in the confirmed cylinder", |g| {
                    g.for_each(creatures, |g, (index, target)| {
                        g.check_value(target, format!("hail_target_{index}"), target, false)
                    })
                })
                .defs(&[
                    F::Text(
                        "Grid footprint and vertical coverage evidence",
                        "hail_geometry_source",
                    ),
                    F::Check(
                        "The selection contains every affected creature in the five-foot-radius, forty-foot-high cylinder",
                        "hail_footprint_confirmed",
                    ),
                    F::Check(
                        "Line of effect to the cylinder origin is established",
                        "hail_origin_path",
                    ),
                ]),
            );
            ui.p("Resolve the frozen creatures through spell defenses in this completion second. Object damage remains a separate pending implementation.");
        }
        if !casting.completed && casting.ended.is_none() {
            render_one_round_pending_controls(ui, d, key, casting);
        }
    });
}

fn render_one_round_pending_controls(
    ui: &mut FormCtx,
    d: &CharacterDraft,
    key: &str,
    casting: &pcgen_core::magic::OneRoundCasting,
) {
    ui.form(
        FormSpec::new("one_round_distraction", "Resolve this casting distraction")
            .hidden("one_round_casting", key)
            .defs(&[
                F::Text("Unique distraction event", "one_round_distraction_event"),
                F::Sel(
                    "Actual distraction",
                    "one_round_distraction_kind",
                    DISTRACTION_KINDS,
                ),
                F::Text("Distraction evidence", "one_round_distraction_source"),
                F::Num("Concentration d20 (1–20)", "one_round_distraction_die"),
            ]),
    );
    ui.p("Resolve each actual distraction separately. A failure ends this casting permanently.");

    for (source_key, source) in d
        .class_play
        .scene
        .cast_effects
        .iter()
        .filter(|(_, source)| source.hit_point_damage == Some(false))
    {
        let times = d.encounter_ledger.spell_defense_times_for(source_key);
        if times.is_empty() {
            continue;
        }
        for (outcome_key, _) in source.resolved.iter().filter(|(event, outcome)| {
            event.ends_with(":self") && outcome.effect == "full" && !outcome.resisted
        }) {
            let Some(round) = outcome_key
                .strip_suffix(":self")
                .and_then(|round| round.parse::<u32>().ok())
            else {
                continue;
            };
            let Some(seconds) = times.get(outcome_key).copied().filter(|seconds| {
                *seconds >= casting.ready_at.saturating_sub(6)
                    && *seconds <= d.class_play.scene.encounter.seconds
            }) else {
                continue;
            };
            if casting
                .distractions
                .contains_key(&format!("spell-distraction:{source_key}:{round}"))
            {
                continue;
            }
            ui.form(
                FormSpec::new(
                    "one_round_spell_distraction",
                    "Resolve this spell distraction",
                )
                .hidden("one_round_casting", key)
                .hidden("one_round_source_casting", source_key)
                .hidden("one_round_source_round", round.to_string())
                .note(format!(
                    "Nondamaging source {source_key}: {}, effect round {round}, resolved at {seconds}, source DC {}.",
                    source.spell, source.save_dc
                ))
                .defs(&[
                    F::Num("Concentration d20 (1–20)", "one_round_spell_distraction_die"),
                    F::Check(
                        "This applied spell actually distracted the caster during the pending casting",
                        "one_round_spell_distraction_confirmed",
                    ),
                ]),
            );
        }
    }

    for (index, injury) in casting
        .injuries
        .iter()
        .enumerate()
        .filter(|(_, injury)| injury.passed.is_none())
    {
        ui.form(
            FormSpec::new("one_round_injury", "Resolve casting injury")
                .hidden("one_round_casting", key)
                .hidden("one_round_injury_index", index.to_string())
                .note(format!(
                    "Injury {index}: damage {}, continuous {}.",
                    injury.damage, injury.continuous
                ))
                .defs(&[F::Num("Concentration d20 (1–20)", "one_round_injury_die")]),
        );
    }

    ui.form(
        FormSpec::new("one_round_complete", "Complete at next turn boundary")
            .hidden("one_round_casting", key)
            .check(
                "All other interruptions and distractions are resolved",
                "one_round_other_resolved",
            )
            .when(casting.arcane_failure_percent > 0, |f| {
                f.paragraph(format!(
                    "Frozen arcane spell failure: {}%.",
                    casting.arcane_failure_percent
                ))
                .number(
                    "Arcane failure d100 (1–100)",
                    "one_round_failure_die",
                    "",
                )
            }),
    );

    ui.form(
        FormSpec::new("one_round_end", "End casting without refund")
            .hidden("one_round_casting", key)
            .text(
                "Interruption or abandonment reason",
                "one_round_end_reason",
                "",
            ),
    );
}

pub(super) fn execute(
    op: WuJenCastingOp,
    engine: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> FormResult<PlayResult> {
    use WuJenCastingOp as Op;
    match op {
        Op::OneRoundHailStart
        | Op::OneRoundInjury
        | Op::OneRoundDistraction
        | Op::OneRoundSpellDistraction
        | Op::OneRoundComplete
        | Op::OneRoundEnd
        | Op::HailAreaAllocate => execute_one_round(op, engine, d, f),
        Op::WuJenBookAccess
        | Op::WuJenBookCapacity
        | Op::GuardianSpiritQueue
        | Op::GuardianSpiritClear
        | Op::GuardianSpiritPoisonQueue
        | Op::GuardianSpiritSlipperyQueue
        | Op::GuardianSpiritNegativeLevelQueue
        | Op::GuardianSpiritDiseaseQueue
        | Op::WuJenTabooBreach
        | Op::WuJenExtraTabooBreach
        | Op::WatchfulSpiritInitiative => execute_wu_jen(op, engine, d, f),
    }
}

fn execute_one_round(
    op: WuJenCastingOp,
    engine: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> FormResult<PlayResult> {
    use WuJenCastingOp as Op;
    match op {
        Op::OneRoundHailStart => {
            let req: OneRoundHailStartForm = deserialize_form(f)?;
            let armor = ArmorContext {
                armor: req.one_round_armor,
                shield: req.one_round_shield,
                armor_failure: req.one_round_armor_failure,
                shield_failure: req.one_round_shield_failure,
            };
            let injuries = activation_injuries(f, "one_round_initial_injury_")?;
            Ok(engine.begin_hail_of_stone_with_injuries(
                d,
                &CastRequest {
                    class_id: req.one_round_track,
                    spell: "Hail of Stone".into(),
                    armor: Some(armor),
                    ..Default::default()
                },
                req.one_round_initial_resolved,
                req.one_round_defensive_die,
                &injuries,
            )?)
        }
        Op::OneRoundInjury => Ok(engine.resolve_one_round_casting_injury(
            d,
            value(f, "one_round_casting")?,
            scalar(f, "one_round_injury_index")?,
            number(f, "one_round_injury_die")?,
        )?),
        Op::OneRoundDistraction => {
            let kind = parse_enum(f, "one_round_distraction_kind", "Invalid distraction kind")?;
            Ok(engine.resolve_one_round_distraction(
                d,
                value(f, "one_round_casting")?,
                value(f, "one_round_distraction_event")?,
                kind,
                value(f, "one_round_distraction_source")?,
                number(f, "one_round_distraction_die")?,
            )?)
        }
        Op::OneRoundSpellDistraction => Ok(engine.resolve_one_round_spell_distraction(
            d,
            value(f, "one_round_casting")?,
            value(f, "one_round_source_casting")?,
            scalar(f, "one_round_source_round")?,
            number(f, "one_round_spell_distraction_die")?,
            f.contains_key("one_round_spell_distraction_confirmed"),
        )?),
        Op::OneRoundComplete => {
            let req: OneRoundCompleteForm = deserialize_form(f)?;
            Ok(engine.complete_one_round_casting_with_failure(
                d,
                &req.one_round_casting,
                req.one_round_other_resolved,
                req.one_round_failure_die,
            )?)
        }
        Op::OneRoundEnd => Ok(engine.end_one_round_casting(
            d,
            value(f, "one_round_casting")?,
            value(f, "one_round_end_reason")?,
        )?),
        Op::HailAreaAllocate => {
            let recipients = f
                .iter()
                .filter(|(name, _)| name.starts_with("hail_target_"))
                .map(|(_, target)| target.clone())
                .collect();
            Ok(engine.allocate_hail_of_stone_area(
                d,
                pcgen_engine::one_round_casting::HailOfStoneAreaSpec {
                    key: value(f, "one_round_casting")?,
                    x: scalar(f, "hail_x")?,
                    y: scalar(f, "hail_y")?,
                    recipients,
                    geometry_source: value(f, "hail_geometry_source")?,
                    complete_footprint_confirmed: f.contains_key("hail_footprint_confirmed"),
                    origin_line_of_effect: f.contains_key("hail_origin_path"),
                },
            )?)
        }
        _ => Err(FormError::invalid_field(
            "Unknown one-round casting operation",
        )),
    }
}

fn execute_wu_jen(
    op: WuJenCastingOp,
    engine: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> FormResult<PlayResult> {
    use WuJenCastingOp as Op;
    match op {
        Op::WuJenBookAccess => Ok(engine.record_wu_jen_book_access(
            d,
            value(f, "wu_jen_book")?,
            f.contains_key("wu_jen_book_available"),
            value(f, "wu_jen_book_source")?,
        )?),
        Op::WuJenBookCapacity => {
            let req: WuJenBookCapacityForm = deserialize_form(f)?;
            Ok(engine.record_wu_jen_book_capacity(
                d,
                &req.wu_jen_book,
                req.book_pages,
                &req.wu_jen_book_source,
                req.actual_book,
            )?)
        }
        Op::GuardianSpiritQueue => Ok(engine.queue_guardian_spirit_spell_save(
            d,
            value(f, "guardian_casting")?,
            number(f, "guardian_die")?,
            f.contains_key("guardian_immediate"),
        )?),
        Op::GuardianSpiritClear => Ok(engine.clear_guardian_spirit_save(d)?),
        Op::GuardianSpiritPoisonQueue => Ok(engine.queue_guardian_spirit_poison_save(
            d,
            scalar(f, "guardian_exposure")?,
            f.contains_key("guardian_secondary"),
            number(f, "guardian_poison_die")?,
            f.contains_key("guardian_poison_immediate"),
        )?),
        Op::GuardianSpiritSlipperyQueue => Ok(engine.queue_guardian_spirit_slippery_save(
            d,
            value(f, "guardian_retry")?,
            number(f, "guardian_slippery_die")?,
            f.contains_key("guardian_slippery_immediate"),
        )?),
        Op::GuardianSpiritNegativeLevelQueue => Ok(engine
            .queue_guardian_spirit_negative_level_save(
                d,
                scalar(f, "guardian_negative_level")?,
                number(f, "guardian_negative_die")?,
                f.contains_key("guardian_negative_immediate"),
            )?),
        Op::GuardianSpiritDiseaseQueue => {
            let index = scalar(f, "guardian_disease")?;
            let die = number(f, "guardian_disease_die")?;
            let immediate = f.contains_key("guardian_disease_immediate");
            if f.contains_key("guardian_disease_extra") {
                Ok(
                    engine
                        .queue_guardian_spirit_disease_secondary_save(d, index, die, immediate)?,
                )
            } else {
                Ok(engine.queue_guardian_spirit_disease_save(d, index, die, immediate)?)
            }
        }
        Op::WuJenTabooBreach => Ok(engine.record_wu_jen_taboo_breach(
            d,
            value(f, "taboo_event")?,
            scalar(f, "taboo_level")?,
            value(f, "taboo_source")?,
            f.contains_key("taboo_confirmed"),
        )?),
        Op::WuJenExtraTabooBreach => Ok(engine.record_extra_wu_jen_taboo_breach(
            d,
            value(f, "taboo_event")?,
            scalar(f, "extra_taboo_slot")?,
            value(f, "taboo_source")?,
            f.contains_key("taboo_confirmed"),
        )?),
        Op::WatchfulSpiritInitiative => {
            let req: WatchfulSpiritInitiativeForm = deserialize_form(f)?;
            Ok(engine.reroll_watchful_spirit_initiative(
                d,
                &req.initiative_event,
                &req.initiative_source,
                req.original_die,
                req.reroll_die,
                req.initiative_immediate,
            )?)
        }
        _ => Err(FormError::invalid_field("Unknown Wu Jen operation")),
    }
}
