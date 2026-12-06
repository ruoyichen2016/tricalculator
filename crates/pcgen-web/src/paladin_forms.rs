//! Paladin healing actions.
use super::form_spec::{FieldBuilder, FieldDef as F, FormCtx, FormSpec, SelectOption};
use pcgen_engine::CharacterDraft;

const FALL_REASONS: &[(&str, &str)] = &[
    ("willful_evil", "Willfully committed an evil act"),
    ("gross_code_violation", "Grossly violated the code"),
    ("lost_lawful_good_alignment", "Lost lawful-good alignment"),
];

const DISEASE_ENV_DISTRACTIONS: &[(&str, &str)] = &[
    ("vigorous_motion", "Vigorous motion"),
    ("violent_motion", "Violent motion"),
    ("extraordinary_motion", "Extraordinarily violent motion"),
    ("entangled", "Entangled"),
    ("blinding_wind_rain", "Blinding wind/rain/sleet"),
    ("wind_driven_debris", "Wind-driven hail/dust/debris"),
];

pub(super) fn render(out: &mut String, id: &str, d: &CharacterDraft, e: &pcgen_engine::Engine) {
    let mut ui = FormCtx::new(out, id, d.class_play.revision);
    let level = d.level_in_class("Paladin");
    if level >= 3 {
        render_courage(&mut ui, d);
    }
    if level >= 5 {
        render_mount(&mut ui, d);
    }
    if level > 0 {
        render_standing_and_smite(&mut ui, d, e);
    }
    if level >= 6 {
        render_remove_disease(&mut ui, d, level);
    }
}

fn render_courage(ui: &mut FormCtx, d: &CharacterDraft) {
    ui.details("Aura of Courage suppression", |ui| {
        let mut sources = d.class_play.divine.paladin_courage_suppressions.clone();
        sources.extend(d.class_play.divine.paladin_courage_suppression.iter().cloned());
        for source in sources {
            ui.form(
                FormSpec::new("paladin_courage_suppression", "Remove this suppression source")
                    .note(&source)
                    .hidden("source", &source),
            );
        }
        ui.form(
            FormSpec::new("paladin_courage_suppression", "Add suppression source")
                .defs(&[F::Hidden("suppressed", "1"), F::Text("New suppression source", "source")])
                .footer("Each actual source is recorded separately. Consciousness, class level and Paladin standing are checked independently."),
        );
    });
}

fn render_mount(ui: &mut FormCtx, d: &CharacterDraft) {
    ui.details_wrap(
        "Special mount calling",
        "Use a sourced scene profile with the mount's already resolved derived statistics and HP. Binding reserves that actor outside the scene. Calling restores current maximum HP and costs one daily use and a full round; it does not automatically mount the rider. Called mounts count as magical beasts for type-dependent effects, gain native Improved Evasion and gain native spell resistance at Paladin 15. Their HD/BAB/save progression remains based on the sourced animal profile.",
        "Death records gate replacement and supported attacks. Native HP damage, ability damage, disease, touch-rider/timed energy drain, dying-turn and HP-state deaths capture time/level automatically. Record other uncaptured deaths before advancing time or levels. Remaining death sources, actual ground inventory transfers, calling interruption and complete derived-stat synchronization remain unfinished.",
        |ui| {
            if let Some(mount) = &d.class_play.companions.paladin_mount {
                ui.p(format!(
                    "Mount {}; source {}; called until {:?}; recorded gear {}.",
                    mount.actor_id, mount.source, mount.called_until, mount.gear.join(", ")
                ));
                ui.form_defs(
                    "paladin_mount_death",
                    "Record actual mount death",
                    &[F::Text("Uncaptured current death event/source (native HP deaths are recorded automatically)", "mount_death_source")],
                );
                ui.action("paladin_mount_release", "Release mount when eligible");
                let facts = mount.save_facts.as_ref();
                ui.form(
                    FormSpec::new("paladin_mount_saves", "Record Share Saving Throws provenance")
                        .text("Base-save source", "mount_save_source", facts.map(|f| f.source.as_str()).unwrap_or(""))
                        .for_each(["Fortitude", "Reflex", "Will"].iter().enumerate(), |f, (i, label)| {
                            let own = facts.map(|s| s.own_base[i].to_string()).unwrap_or_default();
                            let inc = facts.map(|s| s.included_base[i].to_string()).unwrap_or_default();
                            f.number(format!("Mount own base {label}"), format!("mount_own_{i}"), own)
                                .number(format!("Base component already included in entered {label} total"), format!("mount_included_{i}"), inc)
                        })
                        .footer("Enter base bonuses only. The master contributes the higher class-derived base; the mount keeps its own ability modifiers and other bonuses."),
                );
                if mount.absent_actor.is_some() {
                    ui.form_defs(
                        "paladin_mount_call",
                        "Call special mount",
                        &[
                            F::NumVal("Arrival X (five-foot grid)", "mount_x", "0"),
                            F::NumVal("Arrival Y (five-foot grid)", "mount_y", "0"),
                            F::Check("The adjacent arrival space is clear", "mount_arrival_clear"),
                        ],
                    );
                } else {
                    ui.action("paladin_mount_dismiss", "Dismiss as a free action");
                }
            } else {
                ui.form_defs(
                    "paladin_mount_bind",
                    "Bind sourced mount in celestial reserve",
                    &[
                        F::Text("Registered mount actor ID", "mount_actor"),
                        F::Text("Source and special-mount selection record", "mount_source"),
                        F::Area("Recorded gear, one item per line", "mount_gear"),
                    ],
                );
            }
            ui.status_items(d.class_play.companions.paladin_mount_deaths.iter().map(|death| {
                format!(
                    "Death {} at second {}, Paladin level {}; dropped gear: {}. Source: {}.",
                    death.actor_id, death.seconds, death.paladin_level, death.dropped_gear.join(", "), death.source
                )
            }));
        },
    );
}

fn render_standing_and_smite(ui: &mut FormCtx, d: &CharacterDraft, e: &pcgen_engine::Engine) {
    ui.details_wrap(
        "Paladin standing and atonement",
        "Record GM-adjudicated willful evil, gross code violations or loss of lawful-good alignment. A recorded fall persists until appropriate atonement is completed; changing alignment back alone is insufficient.",
        "Recording atonement does not refresh spent uses or cast a spell. Passive imported abilities, spellcasting and mount consequences still require further integration.",
        |ui| {
            if let Some(fall) = &d.class_play.divine.paladin_fall {
                ui.p(format!("Unresolved fall: {:?}; {}.", fall.reason, fall.source_note));
                ui.form_defs(
                    "paladin_atonement",
                    "Record completed atonement",
                    &[
                        F::Text("Completed ritual and source/adjudication record", "note"),
                        F::Check("Appropriate atonement has been resolved by the GM", "completed"),
                    ],
                );
            } else {
                ui.form_defs(
                    "paladin_fall",
                    "Record Paladin fall",
                    &[
                        F::Sel("Reason", "reason", FALL_REASONS),
                        F::Text("Event and source/adjudication record", "note"),
                    ],
                );
            }
        },
    );
    ui.details_intro(
        "Smite Evil",
        "Declare before the melee attack. A miss or a non-evil target still spends one daily use when the attack is resolved.",
        |ui| {
            for target in d.class_play.scene.actors.keys().filter(|id| id.as_str() != "self") {
                let is_evil = d.class_play.scene.actor_evil.get(target).copied().unwrap_or(false);
                ui.form(
                    FormSpec::new("paladin_smite", "Declare smite")
                        .hidden("target", target)
                        .note(target)
                        .checked("Target is evil (GM fact)", "evil", is_evil),
                );
            }
        },
    );
    if d.class_play.divine.pending_smite_target.is_some() && e.devoted_inquisitor_available(d) {
        ui.status_items(d.class_play.martial_stealth.devoted_inquisitor_dazes.iter().map(|fx| {
            format!(
                "Devoted Inquisitor daze on {}: Will {} + {} vs DC {}, ends before own turn {}, ended {:?}; source {}.",
                fx.target, fx.die, fx.save_bonus, fx.dc, fx.ends_on_turn, fx.ended, fx.source
            )
        }));
        ui.form_defs(
            "devoted_inquisitor_save",
            "Record smiting Sneak Attack rider save",
            &[F::Num(
                "Devoted Inquisitor target Will d20 (requires the feat)",
                "roll",
            )],
        );
    }
}

fn render_remove_disease(ui: &mut FormCtx, d: &CharacterDraft, level: u32) {
    ui.details_intro(
        "Paladin: Remove Disease",
        "One willing creature touched; recorded diseases are cured unless their source has an unresolved cure restriction. Magical origin alone does not prevent removal. Existing ability damage and drain remain. A successful recorded cure clears the generic diseased marker only when no disease cases remain. Parasites, source-less condition flags, unregistered spell-caused distractions and source-specific save rerolls remain unsupported here. Use the weekly resource reset only after a new week begins.",
        |ui| {
            let spent = d.class_play.scene.resources.weekly.get("paladin_remove_disease").copied().unwrap_or(0);
            for (index, case) in d.class_play.divine.necromancy.diseases.iter().enumerate() {
                ui.form(
                    FormSpec::new("disease_cure_minimum", "Record disease cure prerequisite")
                        .hidden("disease_index", index.to_string())
                        .note(format!("{}: {}", case.target, case.rule.name))
                        .when_some(case.remove_disease_minimum.as_ref(), |f, m| {
                            f.paragraph(format!("Remove Disease minimum CL {}: {}", m.caster_level, m.source))
                        })
                        .defs(&[
                            F::Num("Actual minimum caster level for Remove Disease", "minimum_caster_level"),
                            F::Text("Disease rule source", "source"),
                            F::Check("The source requires this caster level; other prerequisites remain separately restricted", "actual_rule"),
                        ]),
                );
            }
            ui.p(format!("Weekly uses: {spent}/{}", level / 3 - 1));
            let injury_options = disease_injury_options(d);
            for target in d.class_play.scene.actors.keys() {
                ui.form(
                    FormSpec::new("paladin_remove_disease", "Remove disease")
                        .hidden("target", target)
                        .note(target)
                        .defs(&[
                            F::Check("Recipient has lowered spell resistance", "resistance_lowered"),
                            F::Num("Caster-level d20 if the recipient retains spell resistance", "paladin_disease_sr_die"),
                            F::Check("Recipient voluntarily forgoes the harmless Fortitude save", "paladin_disease_save_waived"),
                            F::Num("Recipient Fortitude d20 if the save is not waived", "paladin_disease_fortitude_die"),
                            F::Note("Retained spell resistance uses actual SLA caster level and eligible Spell Penetration feats. A failed check spends the action and weekly use without a cure. No SR check is needed against your own ability."),
                            F::Num("Optional defensive Concentration d20 (DC 18)", "paladin_disease_defensive_die"),
                            F::Check("Ordinary activation threats resolved (required unless activating defensively)", "paladin_disease_threats_resolved"),
                            F::Check("This spell-like ability is currently suppressed", "paladin_disease_suppressed"),
                        ])
                        .details("Actual environmental distractions", |g| {
                            g.paragraph("Select each distraction actually affecting this activation, supply its source and roll. A current entangled condition requires its check. Spell-caused weather and nondamaging spells use the source-spell fields below.")
                                .for_each(DISEASE_ENV_DISTRACTIONS, |g, &(key, label)| {
                                    g.check(format!("{label} actually occurs during activation"), format!("disease_env_{key}"))
                                        .prefixed(&format!("disease_env_{key}_"), &[
                                            F::Num("Concentration d20", "die"),
                                            F::Text("Actual distraction source", "source"),
                                        ])
                                })
                        })
                        .paragraph("For each actual injury during activation, choose the resolved damage event and enter a Concentration d20. DC is 13 + damage, or 13 + half continuous damage. A failed defensive, injury or queued grapple check spends the standard action and weekly use without curing disease. Record actual physical environmental distractions above; source-spell distractions use the fields below.")
                        .details("Source-spell distractions", |g| {
                            g.paragraph("Use a current resolved nondamaging spell on self. Its frozen save DC plus three determines Concentration DC. Resisted or negated results do not qualify. Confirm it actually distracted this activation.")
                                .for_each(0..2, |g, index| {
                                    g.prefixed(&format!("disease_spell_{index}_"), &[
                                        F::Check("This source spell actually distracted activation", "actual"),
                                        F::Text("Actual source casting ID", "casting"),
                                        F::Num("Source resolution round", "round"),
                                        F::Num("Concentration d20", "die"),
                                        F::Text("Distraction source evidence", "source"),
                                    ])
                                })
                        })
                        .for_each(0..4, |f, slot| {
                            f.select(format!("Activation injury {}", slot + 1), format!("disease_injury_{slot}_id"), injury_options.clone())
                                .number("Injury Concentration d20", format!("disease_injury_{slot}_die"), "")
                        }),
                );
            }
        },
    );
}

fn disease_injury_options(d: &CharacterDraft) -> Vec<SelectOption> {
    let seconds = d.class_play.scene.encounter.seconds;
    let mut options = vec![SelectOption::new("", "None")];
    for (index, event) in d
        .class_play
        .combat
        .native_damage_events
        .iter()
        .enumerate()
        .filter(|(_, event)| event.target == "self" && event.seconds == seconds && event.damage > 0)
    {
        options.push(SelectOption::new(
            format!("damage:{index}"),
            format!(
                "Damage event {index}: {} HP; continuous {}",
                event.damage, event.continuous
            ),
        ));
    }
    for (hit_id, _) in d
        .class_play
        .combat
        .tactics
        .incoming_weapon_hits
        .iter()
        .filter(|(_, hit)| {
            hit.target == "self"
                && !hit.cancelled
                && hit.resolved_at == Some(seconds)
                && hit.resolved_damage.is_some_and(|damage| damage > 0)
        })
    {
        options.push(SelectOption::new(
            hit_id,
            format!("Resolved weapon hit {hit_id}"),
        ));
    }
    options
}

pub(super) fn smite(
    e: &pcgen_engine::Engine,
    d: &CharacterDraft,
    f: &std::collections::BTreeMap<String, String>,
) -> super::forms::FormResult<pcgen_engine::class_play::PlayResult> {
    let target = super::forms::value(f, "target")?;
    let mut updated = d.clone();
    updated
        .class_play
        .scene
        .actor_evil
        .insert(target.into(), f.contains_key("evil"));
    Ok(e.declare_smite_evil(&updated, target)?)
}
