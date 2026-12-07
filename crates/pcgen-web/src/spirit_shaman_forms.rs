//! Native Spirit Shaman daily meditation and retrieved-variant controls.
use super::{
    form_spec::{FieldBuilder, FieldDef as F, FieldGroup, FieldSpec, FormCtx, FormSpec},
    forms::{number, value, FormError, FormResult},
};
use pcgen_core::{
    magic::SpellRule,
    spirit_shaman::{SpiritRetrievalChoice, SpiritSlotExpenditure},
};
use pcgen_engine::{
    class_play::PlayResult,
    spirit_shaman::{
        ChastiseSpiritsRequest, ExorciseSpiritRequest, GhostWarriorTouchRequest,
        RecallSpiritRequest,
    },
    CharacterDraft, Engine,
};
use std::collections::BTreeMap;

const FEATS: &[(&str, SpellRule)] = &[
    ("persistent", SpellRule::Persistent),
    ("extend", SpellRule::Extend),
    ("enlarge", SpellRule::Enlarge),
    ("empower", SpellRule::Empower),
    ("maximize", SpellRule::Maximize),
    ("silent", SpellRule::Silent),
    ("still", SpellRule::Still),
    ("quicken", SpellRule::Quicken),
    ("widen", SpellRule::Widen),
];
const SPIRIT_CATEGORIES: &[(&str, &str)] = &[
    ("", "Use creature type/subtype only"),
    ("astral", "Astral form or astral body"),
    ("folk", "Spirit folk"),
    ("telthor", "Telthor"),
    ("spell", "Spell-created spirit creature"),
];
const AFFLICTION_ORIGINS: &[(&str, &str)] = &[
    ("ordinary", "Ordinary"),
    ("magical", "Magical"),
    ("supernatural", "Supernatural"),
];

pub(super) fn retrieval_choices(
    f: &BTreeMap<String, String>,
) -> FormResult<Vec<SpiritRetrievalChoice>> {
    let mut result = Vec::new();
    for index in 0..30 {
        let key = |suffix: &str| format!("retrieve_{index}_{suffix}");
        let name = f
            .get(&key("spell"))
            .map(String::as_str)
            .unwrap_or("")
            .trim();
        if name.is_empty() {
            continue;
        }
        let heighten_to = f
            .get(&key("heighten"))
            .filter(|v| !v.trim().is_empty())
            .map(|v| {
                v.parse::<u32>()
                    .map_err(|_| FormError::invalid_field("Invalid retrieved Heighten level"))
            })
            .transpose()?;
        let mut metamagic = Vec::new();
        if heighten_to.is_some() {
            metamagic.push(SpellRule::Heighten);
        }
        for (name, rule) in FEATS {
            if f.contains_key(&key(name)) {
                metamagic.push(*rule);
            }
        }
        result.push(SpiritRetrievalChoice {
            spell: name.into(),
            metamagic,
            heighten_to,
        });
    }
    Ok(result)
}

pub(super) fn render(out: &mut String, id: &str, d: &CharacterDraft) {
    let level = d.level_in_class("Spirit Shaman");
    if level == 0 {
        return;
    }
    let mut ui = FormCtx::new(out, id, d.class_play.revision);
    if level >= 9 || !d.class_play.spirit.spirit_forms.is_empty() {
        render_spirit_form(&mut ui, d);
    }
    if level >= 11 {
        render_recall_spirit(&mut ui, d);
    }
    if level >= 13 {
        ui.details_form(
            "Spirit Shaman Exorcism",
            "A full-round class-level check against 10 + possessor Hit Dice + possessor Charisma modifier. Success bars that same possessor from the same host for 24 hours. Source-specific emergence, body return, placement and lingering source effects remain separate.",
            FormSpec::new("spirit_exorcism", "Resolve full-round exorcism").defs(&[
                F::Text("Unique exorcism attempt", "event"),
                F::Text("Registered possessed host", "host"),
                F::Num("Class-level check d20", "die"),
                F::Text("Access and attempt evidence", "source"),
                F::Check("Source-specific access to the host is resolved", "access"),
                F::Check("Supernatural ability is suppressed", "suppressed"),
            ]),
        );
    }
    if level >= 6 {
        ui.details_form(
            "Ghost Warrior: held weapon",
            "Select the actual melee weapon first. This records current holding evidence; it does not draw or enchant an item permanently. Refresh after disarming, releasing or changing the selected weapon.",
            FormSpec::new("spirit_ghost_warrior_weapon", "Record conditional ghost touch").defs(&[
                F::Check("Selected melee weapon is actually held", "held"),
                F::Check("Supernatural effect is suppressed", "suppressed"),
                F::Text("Current holding/suppression evidence", "source"),
            ]),
        );
        ui.details_form(
            "Ghost Warrior: incoming incorporeal touch",
            "Resolve contact against normal AC, including the armor/shield/natural-armor contributions normally ignored by touch attacks. Supply current complete totals after conditions, senses and other defenses. With an active Blessing of the Spirits, normal AC must match the native defense query including its typed deflection adjustment. This records contact only; source damage, energy drain, spell effects and exceptional defenses remain separate.",
            FormSpec::new("spirit_ghost_warrior_touch", "Resolve contact against normal AC once").defs(&[
                F::Text("Unique incoming attack event", "event"),
                F::Text("Registered incorporeal attacker", "attacker"),
                F::Num("Attack d20", "die"),
                F::Num("Current complete attack bonus", "attack_bonus"),
                F::Num("Current complete normal AC", "normal_ac"),
                F::Text("Attack, defense and contact evidence", "source"),
                F::Check("Ordinary contact circumstances and external attack expenditure are resolved", "ordinary_contact"),
                F::Check("Supernatural ability is suppressed", "suppressed"),
            ]),
        );
    }
    for (key, r) in d
        .class_play
        .spirit
        .follow_guide_retries
        .iter()
        .filter(|(_, r)| !r.resolved)
    {
        ui.details_form(
            "Follow the Guide: delayed enchantment save",
            &format!(
                "Source {}; due at second {}; original DC {}. One retry from this ability, without replaying the spell or spending an action. Resolve the actual due event; source-specific Lucky/Guardian Spirit interactions remain incomplete.",
                r.casting, r.due_seconds, r.dc
            ),
            FormSpec::new("spirit_follow_guide", "Resolve Follow the Guide once").defs(&[
                F::TextVal("Pending retry identity", "retry", key),
                F::Num("Saving throw d20", "die"),
                F::Check("Supernatural ability is suppressed", "suppressed"),
            ]),
        );
    }
    render_daily_spells(&mut ui, d);
    if level >= 2 {
        render_chastise(&mut ui, d);
    }
}

fn render_spirit_form(ui: &mut FormCtx, d: &CharacterDraft) {
    ui.details_intro(
        "Spirit Form — partial native execution",
        "Standard-action supernatural transformation, one minute; 1/day at level 9, 2/day at 15, 3/day at 20. Base body/type evidence is preserved. Native AC removes ordinary material armor/shields and positive natural armor, retains force Shield, and grants current Charisma deflection (minimum +1, highest typed bonus only). Refresh spirit-ward component records after AC changes. Ghost-touch equipment, optional touch riders, unsupported nonweapon sources, interior cover/perception and automatic materialization remain unfinished. Horizontal solid movement uses a sourced route, exterior adjacency and force-barrier checks.",
        |ui| {
            if d.class_play.spirit.spirit_forms.last().is_some_and(|form| {
                form.inside_solid && (form.ended.is_some() || form.suppressed || form.expires <= d.class_play.scene.encounter.seconds)
            }) {
                ui.form(
                    FormSpec::new("spirit_form_materialize", "Record resolved materialization (no action refresh)")
                        .note("Resolve actual source-specific materialization before further actions. No automatic ejection, distance or damage is inferred from ethereal abilities.")
                        .defs(&[
                            F::Num("Actual resolved open destination x", "x"),
                            F::Num("Actual resolved open destination y", "y"),
                            F::Text("Placement and all resolved consequence evidence", "source"),
                            F::Check("Actual open-space placement and all consequences have been resolved", "resolved"),
                        ]),
                );
            }
            let Some(form) = d.class_play.spirit.spirit_forms.last().filter(|f| {
                f.ended.is_none() && f.expires > d.class_play.scene.encounter.seconds
            }) else {
                ui.form_defs("spirit_form_activate", "Activate partial Spirit Form (standard action and daily use)", &[
                    F::Text("Actual activation evidence", "source"),
                    F::Check("Supernatural activation is suppressed", "suppressed"),
                ]);
                return;
            };
            ui.p(format!("Started {}; expires {}; suppressed {}.", form.started, form.expires, form.suppressed));
            ui.form_defs("spirit_form_suppression", "Record actual Spirit Form suppression state", &[
                F::Text("Actual suppression/restoration source", "source"),
                F::CheckVal("Spirit Form is now suppressed (uncheck only when actual suppression ends)", "suppressed", form.suppressed),
                F::Check("Actual source event has been resolved", "actual_event"),
            ]);
            ui.details("Form suppression history", |ui| {
                ui.status_items(form.suppression_history.iter().map(|ev| {
                    format!("Second {}: suppressed {}; source {}.", ev.seconds, ev.suppressed, ev.source)
                }));
            });
            if !form.released_grapples.is_empty() {
                ui.details("Grapples/pins released by Spirit Form", |ui| {
                    ui.status_items(form.released_grapples.iter().map(|c| {
                        format!("{}; original source {}. This condition is not restored when the form ends.", c.name, c.source)
                    }));
                });
            }
            ui.p(format!("Inside solid terrain: {}. Interior attack/perception and cover rules remain incomplete; emerge before using the native special touch.", form.inside_solid));
            ui.form_defs("spirit_form_move", "Move in Spirit Form (one move action)", &[
                F::Num("Destination x", "x"),
                F::Num("Destination y", "y"),
                F::Num("Actual five-foot-grid path length, feet", "path_feet"),
                F::NumVal("Largest fully crossed solid object's space, feet (0 if none)", "object_space", "0"),
                F::Check("Destination is inside a solid object", "inside"),
                F::Check("The entire route remains adjacent to each object's exterior", "adjacent"),
                F::Check("No force effect blocks any part of the actual path", "force_clear"),
                F::Check("Actual movement opportunities and interruptions resolved", "opportunities"),
                F::Text("Actual route/object-size/barrier evidence", "source"),
            ]);
            ui.form_defs("spirit_form_touch", "Spirit Form melee touch (standard action)", &[
                F::Text("Registered corporeal creature target", "target"),
                F::Num("Melee touch attack d20", "attack_die"),
                F::Num("Critical confirmation d20 if threatened", "confirmation"),
                F::Text("Actual damage d6 results (one, or two on confirmed critical)", "damage_dice"),
                F::NumVal("Actual concealment percent (0–50)", "concealment", "0"),
                F::Num("Concealment percentile if required", "concealment_die"),
                F::Num("Blind-Fight concealment reroll if required", "concealment_retry"),
                F::Text("Target/visibility evidence", "source"),
            ]);
            ui.form(
                FormSpec::new("spirit_form_spell_check", "Record source-bound spell damage percentile once")
                    .note("Freeze one independent corporeal-source spell/SLA HP-damage percentile for the current source round/contact. Force, negative energy, incorporeal source, weakening and non-HP effects need no roll. Save/SR/attack delivery still resolves separately.")
                    .defs(&[
                        F::Text("Actual native source casting ID", "casting"),
                        F::Num("Separate Spirit Form damage-ignore percentile", "die"),
                    ]),
            );
            ui.form_defs("spirit_form_end", "Record actual Spirit Form ending", &[
                F::Text("Actual form-ending source", "source"),
                F::Check("Form actually ends; materialization consequences resolved separately", "actual_end"),
            ]);
        },
    );
}

fn render_recall_spirit(ui: &mut FormCtx, d: &CharacterDraft) {
    ui.details_intro(
        "Poison and disease origin evidence",
        "Recall Spirit cures ordinary poison and disease, preserving magical/supernatural afflictions. Unknown legacy origins require actual source evidence. Classifying an origin does not cure the case or reverse its existing damage. Completed poison stages may still have temporary effects, so their source records remain available for classification.",
        |ui| {
            for (index, c) in d.class_play.divine.necromancy.diseases.iter().enumerate() {
                ui.p(format!("Disease {index} on {}: {}; current origin {:?}.", c.target, c.rule.name, c.origin));
                origin_form(ui, false, index);
            }
            for (index, ex) in d.class_play.combat.tactics.poison_exposures.iter().enumerate() {
                ui.p(format!("Poison exposure {index} on {}: {}; current origin {:?}.", ex.target, ex.poison.name, ex.origin));
                origin_form(ui, true, index);
            }
        },
    );
    ui.details_intro(
        "Recall Spirit",
        "Use within one actual round of death, once weekly, by touch. A successful activation restores -1 HP, stable and unconscious, without level/Constitution/spell loss. Ordinary poison/disease is cured after source classification; magical/supernatural afflictions remain. Damaged zero ability scores recover only to one, preserving drain. Nonwaived SR uses its own caster-level check. Special creature recovery remains incomplete.",
        |ui| {
            ui.form_defs("spirit_external_death", "Record external death without revival", &[
                F::Text("Deceased registered actor", "target"),
                F::Num("Actual death encounter second", "death_seconds"),
                F::Text("Death-time and cause evidence", "source"),
                F::Check("This is the actual death event", "actual_death"),
            ]);
            ui.form(
                FormSpec::new("spirit_recall", "Activate Recall Spirit (standard action and weekly use)")
                    .defs(&[
                        F::Text("Deceased registered target", "target"),
                        F::Check("Soul is actually free and willing to return", "soul_willing"),
                        F::Check("Intact body and death cause meet Raise Dead eligibility; no old age, death effect or former undead", "eligible"),
                        F::Check("Harmless spell resistance is actually waived", "sr_waived"),
                        F::Num("Caster-level SR d20 (if resistance is not waived)", "sr_die"),
                        F::Check("Ordinary spell-like activation threats and interruptions are resolved", "threats_resolved"),
                        F::Check("Spell-like ability is suppressed", "suppressed"),
                        F::Num("Defensive Concentration d20, if used", "defensive_die"),
                    ])
                    .for_each(recall_injury_fields(d), FormSpec::field)
                    .text("Soul, body, death-cause and activation evidence", "source", ""),
            );
        },
    );
}

fn render_daily_spells(ui: &mut FormCtx, d: &CharacterDraft) {
    ui.details_wrap(
        "Spirit Shaman daily spells",
        "Meditate quietly for one actual hour at the chosen daily time. Advance time separately, complete meditation, commit the entire retrieved selection, then apply recovery at the same completion time. Actions, casting, damage and recorded incapacity interrupt unfinished meditation. Other class resources are preserved.",
        "Wisdom controls spell access and bonus slots; Charisma controls save DC. Cast only an exact retrieved variant. Timed negative-level recovery, dynamic metamagic payments and exceptional source rules remain incomplete.",
        |ui| {
            let record = d.class_play.spirit.spirit_meditation.as_ref();
            let session = record.and_then(|r| r.sessions.last());
            if let Some(s) = session {
                ui.p(format!(
                    "Meditation started at {}; completed: {:?}; interrupted: {}; retrieval committed: {}; recovery applied: {}.",
                    s.started, s.completed, s.interrupted.is_some(), s.retrieval_committed, s.recovery_applied
                ));
            }
            if session.is_some_and(|s| s.completed.is_none() && s.interrupted.is_none()) {
                ui.form_defs("spirit_meditation_complete", "Complete timed meditation without restoring slots yet", &[
                    F::Check("One uninterrupted hour of quiet meditation actually completed", "uninterrupted"),
                    F::Text("Completion evidence", "source"),
                ]);
                ui.form_defs("spirit_meditation_interrupt", "Record interruption", &[F::Text("Interruption evidence", "source")]);
            } else {
                let sched = record
                    .map(|r| r.scheduled_second)
                    .unwrap_or((d.class_play.scene.encounter.seconds % 86400) as u32);
                ui.form(
                    FormSpec::new("spirit_meditation_begin", "Begin one-hour meditation")
                        .number("Chosen daily time, seconds after encounter-clock midnight", "scheduled_second", sched.to_string())
                        .defs(&[
                            F::Check("This is the first opportunity after missing the chosen time", "earliest"),
                            F::Text("Quiet meditation and timing evidence", "source"),
                        ]),
                );
            }
            if session.is_some_and(|s| s.completed.is_some() && !s.retrieval_committed) {
                ui.form(
                    FormSpec::new("spirit_retrieval_commit", "Commit whole daily retrieval")
                        .note("One row per retrieved variant; unused rows stay blank. A base spell and its modified version use separate retrieval capacity. One retrieved identity permits repeated casts using daily slots. Commit once; no later edits to this daily selection. Only held, supported feats are accepted.")
                        .for_each(0..30, |f, i| {
                            let prefix = format!("retrieve_{i}_");
                            f.details(format!("Retrieved variant {}", i + 1), |g| {
                                g.prefixed(&prefix, &[F::Text("Spell name", "spell"), F::Num("Heighten effective level, if used", "heighten")])
                                    .for_each(FEATS, |g, (name, _)| g.check(*name, format!("{prefix}{name}")))
                            })
                        }),
                );
            }
            if session.is_some_and(|s| s.retrieval_committed && !s.recovery_applied) {
                ui.form_defs("spirit_recovery", "Recover Spirit Shaman slots once", &[
                    F::Check("Pre-tracking history for the preceding eight hours is complete, including no casts if empty", "history_complete"),
                    F::AreaRows("Actual casts before native tracking began: one event per line, encounter second, paid slot level, slots spent", "prior_casts", 5),
                    F::Note("Do not repeat native events or history supplied at an earlier recovery. Active timed negative-level recovery is not supported yet."),
                    F::Text("Recovery and complete-history evidence", "source"),
                ]);
            }
        },
    );
}

fn render_chastise(ui: &mut FormCtx, d: &CharacterDraft) {
    let candidates = d
        .class_play
        .scene
        .actors
        .iter()
        .enumerate()
        .filter(|(_, (_, a))| !a.dead && a.body != pcgen_core::class_play::TargetBody::Object);
    ui.details_form(
        "Chastise Spirits",
        "One standard action and daily use. All eligible registered spirits within 30 feet, on the same plane and with line of effect are affected, including allies. Will halves damage. At level 16, exchange three damage dice per round of weakening; a successful save prevents weakening. Timed SR and supported DR loss are implemented; full incorporeal interaction/movement changes remain incomplete.",
        FormSpec::new("spirit_chastise", "Resolve area pulse and spend one use")
            .defs(&[
                F::Text("Individual damage d6 results, separated by commas", "damage_dice"),
                F::NumVal("Weakening rounds (level 16+, forgo three damage dice per round)", "weaken_rounds", "0"),
                F::Check("Supernatural ability is suppressed", "suppressed"),
            ])
            .for_each(candidates, |f, (i, (target, _))| {
                f.details(format!("Spirit candidate: {target}"), |g| {
                    g.prefixed(&format!("spirit_{i}_"), &[
                        F::Num("Will d20 (required only for an affected spirit)", "will"),
                        F::Num("Massive-damage Fortitude d20, if required", "massive"),
                        F::Sel("Additional spirit category", "category", SPIRIT_CATEGORIES),
                        F::Text("Evidence for the additional category", "source"),
                    ])
                })
            }),
    );
}

fn execute_spirit_form(
    engine: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
    op: &str,
) -> FormResult<PlayResult> {
    match op {
        "spirit_form_suppression" => Ok(engine.record_spirit_form_suppression(
            d,
            f.contains_key("suppressed"),
            value(f, "source")?,
            f.contains_key("actual_event"),
        )?),
        "spirit_form_move" => Ok(engine.move_spirit_form(
            d,
            &pcgen_core::spirit_shaman::SpiritFormMove {
                x: value(f, "x")?
                    .parse()
                    .map_err(|_| FormError::invalid_field("Invalid destination x"))?,
                y: value(f, "y")?
                    .parse()
                    .map_err(|_| FormError::invalid_field("Invalid destination y"))?,
                path_feet: number(f, "path_feet")?,
                largest_crossed_object_space: number(f, "object_space")?,
                destination_inside: f.contains_key("inside"),
                adjacent_to_exterior: f.contains_key("adjacent"),
                force_path_clear: f.contains_key("force_clear"),
                opportunities_resolved: f.contains_key("opportunities"),
                source: value(f, "source")?.into(),
            },
        )?),
        "spirit_form_materialize" => Ok(engine.resolve_spirit_form_materialization(
            d,
            value(f, "x")?
                .parse()
                .map_err(|_| FormError::invalid_field("Invalid materialization x"))?,
            value(f, "y")?
                .parse()
                .map_err(|_| FormError::invalid_field("Invalid materialization y"))?,
            value(f, "source")?,
            f.contains_key("resolved"),
        )?),
        "spirit_form_spell_check" => Ok(engine.record_spirit_form_spell_check(
            d,
            value(f, "casting")?,
            number(f, "die")?,
        )?),
        "spirit_form_touch" => {
            let optional = |key: &str| -> FormResult<Option<u32>> {
                f.get(key)
                    .filter(|v| !v.trim().is_empty())
                    .map(|v| {
                        v.parse()
                            .map_err(|_| FormError::invalid_field(format!("Invalid {key} die")))
                    })
                    .transpose()
            };
            let dice = value(f, "damage_dice")?
                .split(|c: char| c == ',' || c.is_whitespace())
                .filter(|v| !v.is_empty())
                .map(|v| {
                    v.parse::<u32>()
                        .map_err(|_| FormError::invalid_field("Invalid spirit-touch damage d6"))
                })
                .collect::<FormResult<Vec<_>>>()?;
            Ok(engine.spirit_form_touch(
                d,
                &pcgen_core::spirit_shaman::SpiritFormTouch {
                    target: value(f, "target")?.into(),
                    attack_die: number(f, "attack_die")?,
                    confirmation: optional("confirmation")?,
                    damage_dice: dice,
                    concealment: number(f, "concealment")?,
                    concealment_die: optional("concealment_die")?,
                    concealment_retry: optional("concealment_retry")?,
                    source: value(f, "source")?.into(),
                },
            )?)
        }
        "spirit_form_activate" => Ok(engine.activate_spirit_form(
            d,
            value(f, "source")?,
            f.contains_key("suppressed"),
        )?),
        "spirit_form_end" => {
            Ok(engine.end_spirit_form(d, value(f, "source")?, f.contains_key("actual_end"))?)
        }
        _ => Err(FormError::invalid_field("Unknown Spirit Shaman operation")),
    }
}

fn execute_spirit_chastise(
    engine: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> FormResult<PlayResult> {
    use pcgen_engine::spirit_shaman::SpiritEvidenceKind;
    let dice = value(f, "damage_dice")?
        .split(',')
        .filter(|die| !die.trim().is_empty())
        .map(|die| {
            die.trim()
                .parse::<u32>()
                .map_err(|_| FormError::invalid_field("Invalid individual Chastise Spirits d6"))
        })
        .collect::<FormResult<Vec<_>>>()?;
    let mut will = BTreeMap::new();
    let mut massive = BTreeMap::new();
    let mut additional = BTreeMap::new();
    for (index, (target, actor)) in d.class_play.scene.actors.iter().enumerate() {
        if actor.dead || actor.body == pcgen_core::class_play::TargetBody::Object {
            continue;
        }
        let key = |suffix: &str| format!("spirit_{index}_{suffix}");
        let optional = |suffix: &str| -> FormResult<Option<u32>> {
            f.get(&key(suffix))
                .filter(|v| !v.trim().is_empty())
                .map(|v| {
                    v.parse().map_err(|_| {
                        FormError::invalid_field(format!("Invalid {suffix} d20 for {target}"))
                    })
                })
                .transpose()
        };
        if let Some(die) = optional("will")? {
            will.insert(target.clone(), die);
        }
        if let Some(die) = optional("massive")? {
            massive.insert(target.clone(), die);
        }
        let category = f.get(&key("category")).map(String::as_str).unwrap_or("");
        let kind = match category {
            "" => None,
            "astral" => Some(SpiritEvidenceKind::AstralFormOrBody),
            "folk" => Some(SpiritEvidenceKind::SpiritFolk),
            "telthor" => Some(SpiritEvidenceKind::Telthor),
            "spell" => Some(SpiritEvidenceKind::SpellCreatedSpirit),
            _ => {
                return Err(FormError::invalid_field(
                    "Unknown additional spirit category",
                ))
            }
        };
        if let Some(kind) = kind {
            additional.insert(target.clone(), (kind, value(f, &key("source"))?.into()));
        }
    }
    Ok(engine.chastise_spirits_with_weakening(
        d,
        ChastiseSpiritsRequest {
            damage_dice: &dice,
            will_dice: &will,
            additional: &additional,
            massive_dice: &massive,
            suppressed: f.contains_key("suppressed"),
            weaken_rounds: number(f, "weaken_rounds")?,
        },
    )?)
}

fn execute_spirit_recall(
    engine: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> FormResult<PlayResult> {
    let die = f
        .get("defensive_die")
        .filter(|die| !die.trim().is_empty())
        .map(|die| {
            die.parse::<u32>()
                .map_err(|_| FormError::invalid_field("Invalid defensive Concentration d20"))
        })
        .transpose()?;
    let sr_die = f
        .get("sr_die")
        .filter(|die| !die.trim().is_empty())
        .map(|die| {
            die.parse::<u32>()
                .map_err(|_| FormError::invalid_field("Invalid Recall Spirit caster-level d20"))
        })
        .transpose()?;
    let injuries = super::forms::activation_injuries(f, "recall_")?;
    Ok(engine.recall_spirit_with_activation(
        d,
        RecallSpiritRequest {
            target: value(f, "target")?,
            soul_free_willing: f.contains_key("soul_willing"),
            body_and_cause_eligible: f.contains_key("eligible"),
            suppressed: f.contains_key("suppressed"),
            defensive_die: die,
            threats_resolved: f.contains_key("threats_resolved"),
            sr_waived: f.contains_key("sr_waived"),
            source: value(f, "source")?,
        },
        sr_die,
        &injuries,
    )?)
}

pub(super) fn execute(
    engine: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> FormResult<PlayResult> {
    let op = value(f, "op")?;
    match op {
        "spirit_form_suppression"
        | "spirit_form_move"
        | "spirit_form_materialize"
        | "spirit_form_spell_check"
        | "spirit_form_touch"
        | "spirit_form_activate"
        | "spirit_form_end" => execute_spirit_form(engine, d, f, op),
        "spirit_affliction_origin" => Ok(engine.record_affliction_origin(
            d,
            f.contains_key("poison"),
            value(f, "index")?
                .parse()
                .map_err(|_| FormError::invalid_field("Invalid affliction index"))?,
            serde_json::from_value(serde_json::Value::String(value(f, "origin")?.into()))
                .map_err(|_| FormError::invalid_field("Invalid affliction origin"))?,
            value(f, "source")?,
        )?),
        "spirit_recall" => execute_spirit_recall(engine, d, f),
        "spirit_external_death" => Ok(engine.record_external_death(
            d,
            value(f, "target")?,
            value(f, "death_seconds")?
                .parse()
                .map_err(|_| FormError::invalid_field("Invalid death encounter second"))?,
            value(f, "source")?,
            f.contains_key("actual_death"),
        )?),
        "spirit_possession_end" => Ok(engine.end_spirit_possession(
            d,
            value(f, "host")?,
            value(f, "possessor")?,
            value(f, "source")?,
            f.contains_key("actual_end"),
        )?),
        "spirit_possession_record" => {
            let began = f
                .get("began")
                .filter(|v| !v.trim().is_empty())
                .map(|v| {
                    v.parse::<u64>()
                        .map_err(|_| FormError::invalid_field("Invalid actual possession onset"))
                })
                .transpose()?
                .unwrap_or(d.class_play.scene.encounter.seconds);
            Ok(engine.record_spirit_possession_at(
                d,
                value(f, "host")?,
                value(f, "possessor")?,
                began,
                value(f, "source")?,
                f.contains_key("actual_possession"),
            )?)
        }
        "spirit_exorcism" => Ok(engine.exorcise_spirit(
            d,
            ExorciseSpiritRequest {
                event: value(f, "event")?,
                host: value(f, "host")?,
                die: number(f, "die")?,
                suppressed: f.contains_key("suppressed"),
                access_confirmed: f.contains_key("access"),
                source: value(f, "source")?,
            },
        )?),
        "spirit_ghost_warrior_weapon" => Ok(engine.record_ghost_warrior_weapon(
            d,
            f.contains_key("held"),
            f.contains_key("suppressed"),
            value(f, "source")?,
        )?),
        "spirit_ghost_warrior_touch" => Ok(engine.resolve_ghost_warrior_touch(
            d,
            GhostWarriorTouchRequest {
                event: value(f, "event")?,
                attacker: value(f, "attacker")?,
                die: number(f, "die")?,
                attack_bonus: value(f, "attack_bonus")?
                    .parse()
                    .map_err(|_| FormError::invalid_field("Invalid current attack bonus"))?,
                normal_ac: value(f, "normal_ac")?
                    .parse()
                    .map_err(|_| FormError::invalid_field("Invalid current normal AC"))?,
                ordinary_contact_confirmed: f.contains_key("ordinary_contact"),
                suppressed: f.contains_key("suppressed"),
                source: value(f, "source")?,
            },
        )?),
        "spirit_follow_guide" => Ok(engine.retry_follow_guide(
            d,
            value(f, "retry")?,
            number(f, "die")?,
            f.contains_key("suppressed"),
        )?),
        "spirit_chastise" => execute_spirit_chastise(engine, d, f),
        "spirit_meditation_begin" => Ok(engine.begin_spirit_meditation(
            d,
            number(f, "scheduled_second")?,
            f.contains_key("earliest"),
            value(f, "source")?,
        )?),
        "spirit_meditation_complete" => Ok(engine.complete_spirit_meditation(
            d,
            f.contains_key("uninterrupted"),
            value(f, "source")?,
        )?),
        "spirit_meditation_interrupt" => {
            Ok(engine.interrupt_spirit_meditation(d, value(f, "source")?)?)
        }
        "spirit_recovery" => {
            let mut prior = Vec::new();
            for line in value(f, "prior_casts")?
                .lines()
                .filter(|line| !line.trim().is_empty())
            {
                let fields = line.split(',').map(str::trim).collect::<Vec<_>>();
                if fields.len() != 3 {
                    return Err(FormError::invalid_field(
                        "Each prior cast needs encounter second, paid slot level, slots spent",
                    ));
                }
                prior.push(SpiritSlotExpenditure {
                    seconds: fields[0]
                        .parse()
                        .map_err(|_| FormError::invalid_field("Invalid prior cast time"))?,
                    level: fields[1]
                        .parse()
                        .map_err(|_| FormError::invalid_field("Invalid prior slot level"))?,
                    count: fields[2]
                        .parse()
                        .map_err(|_| FormError::invalid_field("Invalid prior slot count"))?,
                });
            }
            Ok(engine.recover_spirit_spells(
                d,
                &prior,
                f.contains_key("history_complete"),
                value(f, "source")?,
            )?)
        }
        _ => Err(FormError::invalid_field("Unknown Spirit Shaman operation")),
    }
}

fn origin_form(ui: &mut FormCtx, poison: bool, index: usize) {
    ui.form(
        FormSpec::new("spirit_affliction_origin", "Record this affliction origin")
            .when(poison, |f| f.hidden("poison", "1"))
            .hidden("index", index.to_string())
            .defs(&[
                F::Sel("Actual origin", "origin", AFFLICTION_ORIGINS),
                F::Text("Origin source evidence", "source"),
            ]),
    );
}

fn recall_injury_fields(d: &CharacterDraft) -> Vec<FieldSpec> {
    let mut group = FieldGroup::new();
    let mut ordinal = 0usize;
    let seconds = d.class_play.scene.encounter.seconds;
    for (index, ev) in d.class_play.combat.native_damage_events.iter().enumerate() {
        if ev.target != "self" || ev.seconds != seconds || ev.damage <= 0 {
            continue;
        }
        group = group
            .check_value(
                format!("Native damage {index} actually interrupted this activation: {} damage, continuous {}; source {}", ev.damage, ev.continuous, ev.source),
                format!("recall_use_{ordinal}"),
                format!("damage:{index}"),
                false,
            )
            .number("This injury's Concentration d20", format!("recall_die_{ordinal}"), "");
        ordinal += 1;
    }
    for (hit_id, hit) in &d.class_play.combat.tactics.incoming_weapon_hits {
        if hit.target != "self"
            || hit.cancelled
            || hit.resolved_at != Some(seconds)
            || !hit.resolved_damage.is_some_and(|damage| damage > 0)
            || d.class_play
                .combat
                .native_damage_events
                .iter()
                .any(|ev| ev.target == "self" && ev.source_hit.as_deref() == Some(hit_id.as_str()))
        {
            continue;
        }
        group = group
            .check_value(
                format!("Legacy hit {hit_id} actually interrupted this activation"),
                format!("recall_use_{ordinal}"),
                hit_id,
                false,
            )
            .number(
                "This injury's Concentration d20",
                format!("recall_die_{ordinal}"),
                "",
            );
        ordinal += 1;
    }
    group.fields
}
