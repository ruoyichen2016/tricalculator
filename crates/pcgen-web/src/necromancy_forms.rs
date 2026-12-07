//! Static, typed forms for persistent necromantic state.
use super::{
    form_spec::{
        DetailsSpec, FieldBuilder, FieldDef as F, FieldGroup, FieldSpec, FormCtx, FormSpec,
        SelectOption, ABILITIES,
    },
    forms::{number, value, FormError, FormResult},
};
use pcgen_core::necromancy::*;
use pcgen_engine::{class_play::PlayResult, CharacterDraft, Engine};
use std::collections::BTreeMap;

fn disease_roll_fields(rule: &DiseaseRule) -> Vec<FieldSpec> {
    FieldGroup::new()
        .number("Fortitude d20", "affliction_save", "")
        .when(rule.blindness || rule.drain, |g| {
            g.number(
                "Secondary Fortitude d20 (blindness or permanent drain)",
                "secondary_save",
                "",
            )
        })
        .for_each(rule.damage.keys(), |g, key| {
            g.number(
                format!("{key} disease damage roll (only when required)"),
                format!("damage_{key}"),
                "",
            )
        })
        .fields
}

pub(super) fn touch_inputs(out: &mut String, d: &CharacterDraft) {
    if let Some(armed) = &d.class_play.divine.necromancy.armed_disease {
        DetailsSpec::new("Armed disease touch rolls")
            .open(true)
            .render(out, |out| {
                for field in disease_roll_fields(&armed.rule) {
                    field.render(out);
                }
            });
    }
}

pub(super) fn parse_rolls(f: &BTreeMap<String, String>) -> FormResult<AfflictionRolls> {
    fn optional(f: &BTreeMap<String, String>, k: &str) -> FormResult<Option<u32>> {
        f.get(k)
            .filter(|v| !v.trim().is_empty())
            .map(|v| {
                v.parse()
                    .map_err(|_| FormError::invalid_field(format!("Invalid {k}")))
            })
            .transpose()
    }
    let mut r = AfflictionRolls {
        save: optional(f, "affliction_save")?,
        secondary_save: optional(f, "secondary_save")?,
        ..Default::default()
    };
    for key in ["STR", "DEX", "CON", "INT", "WIS", "CHA"] {
        if let Some(n) = optional(f, &format!("damage_{key}"))? {
            r.damage.insert(key.into(), n);
        }
    }
    Ok(r)
}

pub(super) fn render(out: &mut String, id: &str, d: &CharacterDraft, e: &Engine) {
    let mut ui = FormCtx::new(out, id, d.class_play.revision);
    ui.section(
        "necromancy",
        "Afflictions & undead allegiance",
        "Persistent state survives encounter end. Advance the ability clock before daily checks. Saves and damage rolls commit together.",
        |ui| {
            if d.class_play.divine.necromancy.lich {
                ui.out.push_str("<p><strong>Lich transformation applied.</strong> Undead type; no Constitution; d12 Hit Dice; free phylactery. Undead body immunities are included in the character snapshot.</p>");
            }
            render_actor_afflictions(ui, d);
            render_dread_and_spells(ui, d, e);
            render_cases_and_turning(ui, d, e);
        },
    );
}

fn render_actor_afflictions(ui: &mut FormCtx, d: &CharacterDraft) {
    for target in d.class_play.scene.actors.keys() {
        let a = d.class_play.divine.necromancy.actors.get(target);
        let rebuild = a.is_some_and(|a| a.needs_level_rebuild);
        ui.details(format!("{target}: affliction facts"), |ui| {
            ui.form(
                FormSpec::new(
                    if rebuild {
                        "necro_rebuild"
                    } else {
                        "necro_facts"
                    },
                    "Save affliction facts",
                )
                .hidden("target", target)
                .when(rebuild, |f| {
                    f.error_note(
                        "Unavailable: permanent level loss requires rebuilt class-dependent facts.",
                    )
                })
                .for_each(ABILITIES, |f, key| {
                    let v = a
                        .and_then(|a| a.scores.get(key))
                        .or_else(|| (target == "self").then(|| d.stats.get(key)).flatten())
                        .map(|n| n.to_string())
                        .unwrap_or_default();
                    f.number(format!("Baseline {key}"), key, v)
                })
                .defs(&[
                    F::CheckVal(
                        "Disease immunity",
                        "immune_disease",
                        a.is_some_and(|a| a.immune_disease),
                    ),
                    F::CheckVal(
                        "Energy drain immunity",
                        "immune_drain",
                        a.is_some_and(|a| a.immune_drain),
                    ),
                ])
                .number(
                    "Turn resistance",
                    "turn_resistance",
                    a.map(|a| a.turn_resistance.to_string())
                        .unwrap_or_else(|| "0".into()),
                )
                .when(rebuild, |f| {
                    f.defs(&[
                        F::Num("Post-loss Hit Dice", "hit_dice"),
                        F::Num("Touch AC", "touch_ac"),
                        F::Num("Intelligence", "intelligence"),
                        F::Num("Sense Motive", "sense_motive"),
                        F::Num("Base attack bonus", "bab"),
                        F::Num("Fortitude total", "fort"),
                        F::Num("Reflex total", "reflex"),
                        F::Num("Will total", "will"),
                        F::Num("Spell resistance", "sr"),
                        F::Check("Fear immunity", "fear_immune"),
                    ])
                }),
            );
            if let Some(a) = a {
                ui.status_items(a.damage.iter().map(|(k, n)| {
                    format!(
                        "{target}: {n} {k} damage; {} permanent drain",
                        a.drain.get(k).copied().unwrap_or(0)
                    )
                }));
            }
            ui.form(
                FormSpec::new("necro_recover", "Apply one day of ability recovery")
                    .hidden("target", target)
                    .check("Complete bed rest for this day", "bed_rest"),
            );
        });
    }
}

fn render_dread_and_spells(ui: &mut FormCtx, d: &CharacterDraft, e: &Engine) {
    if let Ok(features) = e.class_feature_values(d) {
        let has = |name: &str| {
            features
                .iter()
                .any(|f| f.class_id == "Dread Necromancer" && f.name == name)
        };
        if has("Scabrous Touch") {
            ui.form(
                FormSpec::new("necro_arm_disease", "Arm Scabrous Touch (swift)").select_values(
                    "Disease",
                    "disease",
                    e.necromancy_diseases().iter().map(|r| r.name.as_str()),
                    None,
                ),
            );
        }
        if has("Enervating Touch") {
            ui.form(
                FormSpec::new("necro_arm_drain", "Arm Enervating Touch (swift)").select_values(
                    "Negative levels",
                    "count",
                    ["1", "2"],
                    None,
                ),
            );
        }
        if has("Lich Transformation") && !d.class_play.divine.necromancy.lich {
            let hd = d.advancement.iter().map(|f| f.lanes.len()).sum::<usize>();
            ui.form(
                FormSpec::new("necro_lich", "Transform into a lich").for_each(0..hd, |f, i| {
                    f.number(
                        format!("Hit Die {}: d12 reroll", i + 1),
                        format!("hp_{i}"),
                        "",
                    )
                }),
            );
        }
    }
    for spell in ["Animate Dead", "Control Undead"] {
        let animate = spell == "Animate Dead";
        for class in d.class_levels() {
            if !e
                .spell_catalog(d, &class.class_id)
                .is_ok_and(|l| l.iter().any(|x| x.spell == spell && x.known))
            {
                continue;
            }
            let subjects = d
                .class_play
                .scene
                .actors
                .iter()
                .enumerate()
                .filter(|(_, (t, a))| {
                    t.as_str() != "self"
                        && !(animate && !a.dead)
                        && !(!animate
                            && (a.dead || a.body != pcgen_core::class_play::TargetBody::Undead))
                });
            ui.details_form(
                format!("{}: cast {spell}", class.class_id),
                "",
                FormSpec::new("necro_spell", "Cast & resolve undead")
                    .hiddens(&[("class", &class.class_id), ("spell", spell)])
                    .when(animate, |f| {
                        f.defs(&[
                            F::Check("Create zombies (otherwise skeletons)", "zombie"),
                            F::Check("Remains are mostly intact and have the required bones / true anatomy", "intact_remains"),
                            F::Check("Corpses are within an active desecrate area", "desecrate"),
                            F::Check("Desecrate includes an altar dedicated to the caster's patron", "desecrate_altar"),
                            F::NumVal("Black onyx provided (gp)", "onyx_gp", "0"),
                        ])
                        .for_each(d.class_play.divine.necromancy.animated.keys(), |f, t| {
                            f.check(format!("Release previous subject {t}"), format!("release_{t}"))
                        })
                    })
                    .for_each(subjects, |f, (i, (t, _))| {
                        f.hidden(format!("subject_{i}"), t)
                            .check(format!("Target {t}"), format!("selected_{i}"))
                            .when(animate, |f| {
                                f.number(format!("{t}: racial HD only (0 for a creature with class HD only)"), format!("racial_{i}"), "")
                                    .number(format!("{t}: new d12 HP roll total"), format!("hp_total_{i}"), "")
                            })
                            .when(!animate, |f| {
                                f.number(format!("{t}: Will d20"), format!("will_{i}"), "")
                                    .number(format!("{t}: caster-level d20 against SR (if any)"), format!("sr_{i}"), "")
                            })
                    }),
            );
        }
    }
    for (target, bond) in d
        .class_play
        .divine
        .necromancy
        .animated
        .iter()
        .chain(&d.class_play.divine.necromancy.spell_bonds)
    {
        ui.p(format!(
            "{target}: {} ({} HD); {}",
            bond.source, bond.hit_dice, bond.orders
        ));
        ui.form(
            FormSpec::new("necro_order", "Issue order")
                .hidden("target", target)
                .text("Spoken order", "order", ""),
        );
    }
}

fn render_cases_and_turning(ui: &mut FormCtx, d: &CharacterDraft, e: &Engine) {
    if let Some(a) = &d.class_play.divine.necromancy.armed_disease {
        ui.p(format!("Armed: {} (initial DC {})", a.rule.name, a.dc));
    }
    if let Some(a) = &d.class_play.divine.necromancy.armed_drain {
        ui.p(format!(
            "Armed: {} negative levels (24-hour removal DC {})",
            a.count, a.dc
        ));
    }
    for (i, c) in d.class_play.divine.necromancy.diseases.iter().enumerate() {
        ui.article(format!("{}: {}", c.target, c.rule.name), |ui| {
            ui.p(format!(
                "Next check at {} seconds; disease DC {}; consecutive successes {}/2.",
                c.due, c.rule.dc, c.successes
            ));
            ui.form(
                FormSpec::new("necro_disease_day", "Resolve next disease day")
                    .hidden("index", i.to_string())
                    .for_each(disease_roll_fields(&c.rule), FormSpec::field),
            );
            ui.action_hidden(
                "necro_cure",
                "Record external disease cure",
                &[("index", &i.to_string())],
            );
        });
    }
    for (i, n) in d
        .class_play
        .divine
        .necromancy
        .negative_levels
        .iter()
        .enumerate()
    {
        ui.article(format!("{}: negative level", n.target), |ui| {
            ui.p(format!("Individual Fortitude DC {}; due at {} seconds.", n.dc, n.due));
            let abilities = std::iter::once(SelectOption::new("", "Unknown (highest score)"))
                .chain(ABILITIES.into_iter().map(SelectOption::same));
            let feats = std::iter::once(SelectOption::new("", "None / recorded history"))
                .chain(d.abilities.iter().map(|(_, name)| SelectOption::same(name)));
            ui.form(
                FormSpec::new("necro_negative_day", "Resolve this negative level")
                    .hidden("index", i.to_string())
                    .number("Fortitude d20", "roll", "")
                    .when(n.target == "self", |f| {
                        f.paragraph("On a failed save, remove the most recent level. Record ranks and any feat acquired at that level; blank ability uses the RAW highest-score fallback.")
                            .select("Lost ability increase", "lost_ability", abilities)
                            .select("Lost feat", "lost_feat", feats)
                            .for_each(d.skills.iter().enumerate(), |f, (j, (name, _))| {
                                f.hidden(format!("skill_{j}"), name).number(format!("{name}: ranks gained at lost level"), format!("ranks_{j}"), "0")
                            })
                    })
                    .when(n.target != "self", |f| f.number("HP gained at victim's most recent level (on failure)", "lost_hp", "")),
            );
        });
    }
    ui.form_defs(
        "necro_focus",
        "Record current divine-symbol presentation",
        &[
            F::Text("Actual holy/unholy symbol identity", "symbol"),
            F::Text("Current presentation/access source", "source"),
            F::Check(
                "Symbol is actually presented for this current attempt",
                "presented",
            ),
            F::Check(
                "Actual physical presentation or loss of access confirmed",
                "actual_focus",
            ),
        ],
    );
    ui.p("Record presentation at the current encounter time before undead turning, bolstering or dispel turning. Advance time or record lost access when circumstances change.");
    let turning = e.evaluate(d).turning;
    if let Some((op, label)) = turning.as_ref().and_then(|t| match t.mode {
        pcgen_engine::TurningMode::Rebuke => Some(("necro_rebuke", "Rebuke undead")),
        pcgen_engine::TurningMode::Turn => Some(("necro_turn", "Turn undead")),
        _ => None,
    }) {
        ui.form(
            FormSpec::new(op, label)
                .defs(&[F::Num("Turning check d20", "roll"), F::Num("Turning damage d6 #1", "die1"), F::Num("Turning damage d6 #2", "die2")])
                .footer("Present your holy or unholy symbol. Eligible undead within 60 feet are processed nearest first. Turned creatures must flee, or cower if escape is impossible."),
        );
    }
    if turning.is_some_and(|t| t.mode == pcgen_engine::TurningMode::Rebuke) {
        ui.form(
            FormSpec::new("necro_dispel_turning", "Dispel turning (standard action)")
                .defs(&[
                    F::Num("Dispel turning check d20", "roll"),
                    F::Num("Turning damage d6 #1", "die1"),
                    F::Num("Turning damage d6 #2", "die2"),
                ])
                .footer("Only recorded ongoing turning with its original check can be dispelled."),
        );
        let undead = d
            .class_play
            .scene
            .actors
            .iter()
            .filter(|(_, a)| a.body == pcgen_core::class_play::TargetBody::Undead && !a.dead)
            .map(|(t, _)| t);
        ui.form(
            FormSpec::new("necro_bolster", "Bolster undead (standard action)")
                .number("Bolstering check d20", "roll", "")
                .for_each(undead, |f, t| {
                    f.check(format!("Bolster {t}"), format!("bolster_{t}"))
                })
                .check(
                    "The affected recipient allocation has been adjudicated from the source rules",
                    "recipients_adjudicated",
                ),
        );
    }
    ui.form_defs(
        "necro_external_turning",
        "Record externally resolved turning",
        &[
            F::Text("Original turning actor ID", "origin"),
            F::Text("Turned undead ID", "target"),
            F::Num("Original total turning check", "original_check"),
            F::Num("Seconds remaining (1-60)", "remaining"),
            F::Text("Resolved event source", "source"),
        ],
    );
    match e.rebuking_command_capacity(d) {
        Ok((used, cap)) => {
            ui.p(format!("Rebuking command pool: {used}/{cap} effective HD. Existing commands are retained until explicitly relinquished; no automatic release is selected."));
            if used > cap {
                ui.p(format!("Command capacity exceeded by {} HD. Resolve actual relinquishment below before acquiring additional commands.", used - cap));
            }
        }
        Err(error) => ui.p(format!("Command capacity unavailable: {error}")),
    }
    for (target, hd) in &d.class_play.divine.necromancy.commands {
        ui.p(format!("{target}: commanded ({hd} HD)"));
        ui.action_hidden("necro_release", "Relinquish command", &[("target", target)]);
        if let Some(o) = d.class_play.divine.necromancy.mental_orders.get(target) {
            ui.p(format!(
                "Last mental order at second {}: {}",
                o.issued_seconds, o.instruction
            ));
        }
        ui.form(
            FormSpec::new("necro_order", "Issue mental order (standard action)")
                .hidden("target", target)
                .text("Mental instruction", "order", ""),
        );
    }
}

pub(super) fn execute(
    e: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> FormResult<PlayResult> {
    match value(f, "op")? {
        "necro_order" => Ok(e.order_undead(d, value(f, "target")?, value(f, "order")?)?),
        "necro_spell" => {
            let mut r = UndeadSpellRequest {
                cast: pcgen_core::magic::CastRequest {
                    class_id: value(f, "class")?.into(),
                    spell: value(f, "spell")?.into(),
                    ..Default::default()
                },
                zombie: f.contains_key("zombie"),
                intact_remains: f.contains_key("intact_remains"),
                desecrated_altar: f.contains_key("desecrate"),
                desecrate_altar: f.contains_key("desecrate_altar"),
                onyx_gp: f
                    .get("onyx_gp")
                    .filter(|v| !v.is_empty())
                    .map(|v| {
                        v.parse()
                            .map_err(|_| FormError::invalid_field("Invalid onyx value"))
                    })
                    .transpose()?
                    .unwrap_or(0),
                ..Default::default()
            };
            for (key, target) in f.iter().filter(|(k, _)| k.starts_with("subject_")) {
                let i = &key[8..];
                if !f.contains_key(&format!("selected_{i}")) {
                    continue;
                }
                r.targets.push(target.clone());
                for (prefix, map) in [
                    ("racial", &mut r.racial_hit_dice),
                    ("hp_total", &mut r.hp_totals),
                    ("will", &mut r.saves),
                    ("sr", &mut r.penetration),
                ] {
                    if let Some(v) = f.get(&format!("{prefix}_{i}")).filter(|v| !v.is_empty()) {
                        map.insert(
                            target.clone(),
                            v.parse().map_err(|_| {
                                FormError::invalid_field(format!("Invalid {prefix} roll"))
                            })?,
                        );
                    }
                }
            }
            r.release = f
                .keys()
                .filter_map(|k| k.strip_prefix("release_").map(str::to_string))
                .collect();
            Ok(e.resolve_undead_spell(d, &r)?)
        }
        "necro_rebuild" => {
            let signed = |k: &str| -> FormResult<i32> {
                value(f, k)?
                    .parse()
                    .map_err(|_| FormError::invalid_field(format!("Invalid {k}")))
            };
            let mut scores = BTreeMap::new();
            for k in ["STR", "DEX", "CON", "INT", "WIS", "CHA"] {
                scores.insert(k.into(), signed(k)?);
            }
            Ok(e.rebuild_drained_actor(
                d,
                value(f, "target")?,
                scores,
                pcgen_core::class_play::CombatFacts {
                    hit_dice: number(f, "hit_dice")?,
                    touch_ac: signed("touch_ac")?,
                    intelligence: number(f, "intelligence")?,
                    sense_motive: signed("sense_motive")?,
                    base_attack_bonus: signed("bab")?,
                    fear_immune: f.contains_key("fear_immune"),
                },
                pcgen_core::class_play::SpellDefenses {
                    fortitude: signed("fort")?,
                    reflex: signed("reflex")?,
                    will: signed("will")?,
                    spell_resistance: number(f, "sr")?,
                },
            )?)
        }
        "necro_facts" => {
            let mut a = AfflictedActor {
                immune_disease: f.contains_key("immune_disease"),
                immune_drain: f.contains_key("immune_drain"),
                turn_resistance: number(f, "turn_resistance")?,
                ..Default::default()
            };
            for k in ["STR", "DEX", "CON", "INT", "WIS", "CHA"] {
                a.scores.insert(
                    k.into(),
                    f.get(k)
                        .filter(|v| !v.is_empty())
                        .map(|v| {
                            v.parse()
                                .map_err(|_| FormError::invalid_field("Invalid ability score"))
                        })
                        .transpose()?
                        .unwrap_or(0),
                );
            }
            Ok(e.save_affliction_actor(d, value(f, "target")?, a)?)
        }
        "necro_arm_disease" => Ok(e.arm_necromantic_touch(d, Some(value(f, "disease")?), 1)?),
        "necro_arm_drain" => Ok(e.arm_necromantic_touch(d, None, number(f, "count")?)?),
        "necro_disease_day" => {
            Ok(e.resolve_disease_day(d, number(f, "index")? as usize, &parse_rolls(f)?)?)
        }
        "necro_cure" => Ok(e.cure_disease(d, number(f, "index")? as usize)?),
        "necro_recover" => {
            Ok(e.recover_ability_damage(d, value(f, "target")?, f.contains_key("bed_rest"))?)
        }
        "necro_bolster" => Ok(e.bolster_undead(
            d,
            number(f, "roll")?,
            &f.keys()
                .filter_map(|key| key.strip_prefix("bolster_").map(str::to_owned))
                .collect::<Vec<_>>(),
            f.contains_key("recipients_adjudicated"),
        )?),
        "necro_focus" => Ok(e.record_turning_focus(
            d,
            value(f, "symbol")?,
            f.contains_key("presented"),
            value(f, "source")?,
            f.contains_key("actual_focus"),
        )?),
        "necro_external_turning" => Ok(e.record_external_undead_turning(
            d,
            value(f, "origin")?,
            value(f, "target")?,
            value(f, "original_check")?
                .parse()
                .map_err(|_| FormError::invalid_field("Invalid original turning check"))?,
            number(f, "remaining")?,
            value(f, "source")?,
        )?),
        "necro_dispel_turning" => Ok(e.dispel_undead_turning(
            d,
            number(f, "roll")?,
            [number(f, "die1")?, number(f, "die2")?],
        )?),
        "necro_turn" => Ok(e.turn_undead(
            d,
            number(f, "roll")?,
            [number(f, "die1")?, number(f, "die2")?],
        )?),
        "necro_rebuke" => Ok(e.rebuke_undead(
            d,
            number(f, "roll")?,
            [number(f, "die1")?, number(f, "die2")?],
            &f.keys()
                .filter_map(|k| k.strip_prefix("undead_").map(str::to_string))
                .collect::<Vec<_>>(),
        )?),
        "necro_release" => Ok(e.release_rebuked_undead(d, value(f, "target")?)?),
        _ => Err(FormError::invalid_field("Unknown necromancy action")),
    }
}

pub(super) fn character_change(
    e: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> FormResult<(CharacterDraft, Vec<String>)> {
    if value(f, "op")? == "necro_lich" {
        let rolls = (0..d.advancement.iter().map(|f| f.lanes.len()).sum::<usize>())
            .map(|i| number(f, &format!("hp_{i}")))
            .collect::<FormResult<Vec<_>>>()?;
        return Ok(e.transform_dread_lich(d, &rolls)?);
    }
    let mut ranks = BTreeMap::new();
    for (k, name) in f.iter().filter(|(k, _)| k.starts_with("skill_")) {
        let n = value(f, &format!("ranks_{}", &k[6..]))?
            .parse()
            .map_err(|_| FormError::invalid_field("Invalid removed ranks"))?;
        ranks.insert(name.clone(), n);
    }
    let nonempty = |k: &str| f.get(k).filter(|v| !v.is_empty()).map(String::as_str);
    let hp = nonempty("lost_hp")
        .map(|v| {
            v.parse()
                .map_err(|_| FormError::invalid_field("Invalid lost HP"))
        })
        .transpose()?;
    Ok(e.resolve_negative_level(
        d,
        pcgen_engine::necromancy::NegativeLevelResolution {
            index: number(f, "index")? as usize,
            roll: number(f, "roll")?,
            removed_ranks: &ranks,
            lost_ability: nonempty("lost_ability"),
            lost_feat: nonempty("lost_feat"),
            external_hp_loss: hp,
        },
    )?)
}
