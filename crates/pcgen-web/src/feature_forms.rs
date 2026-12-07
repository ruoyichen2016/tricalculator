//! Ordinary forms for executable class abilities; the engine owns all arithmetic.
use super::{
    form_spec::{FieldBuilder, FieldDef as F, FormCtx, FormSpec, StatusList, ABILITIES},
    forms::{number, value, FormError, FormResult},
};
use pcgen_core::{class_play::*, magic::*};
use pcgen_engine::{class_play::PlayResult, CharacterDraft, Engine};
use std::collections::BTreeMap;

const COMMUNE_DISTRACTIONS: &[(&str, &str)] = &[
    ("vigorous", "Vigorous motion"),
    ("violent", "Violent motion"),
    ("rain", "Wind with rain or sleet"),
    ("debris", "Wind with hail, dust or debris"),
    ("grapple", "Grappling or pinned"),
    ("entangled", "Entangled"),
    ("spell", "Noninjury distracting spell"),
];
const FATE_MANTLE_CLASSES: &[(&str, &str)] = &[
    ("", "Do not expend"),
    ("Ardent", "Ardent Fate mantle"),
    ("Divine Mind", "Divine Mind Fate mantle"),
];
const DIRECTIONS: &[(&str, &str)] = &[
    ("east", "East"),
    ("west", "West"),
    ("north", "North"),
    ("south", "South"),
];
const VITALITY_CURES: &[(&str, u32)] = &[
    ("dazed", 5),
    ("fatigued", 5),
    ("sickened", 5),
    ("exhausted", 10),
    ("nauseated", 10),
    ("stunned", 10),
    ("blinded", 20),
    ("deafened", 20),
    ("poisoned", 10),
    ("diseased", 20),
];

pub(super) fn render(out: &mut String, id: &str, d: &CharacterDraft, engine: &Engine) {
    let mut ui = FormCtx::new(out, id, d.class_play.revision);
    ui.section(
        "skills-and-field",
        "Skills, movement & field subsystems",
        "Resolve skill interactions, movement, tracking, companions and ongoing field effects.",
        |ui| {
            super::social_forms::render(ui.out, ui.id, d);
            if d.level_in_class("Bard") > 0 {
                let spent = d
                    .class_play
                    .scene
                    .resources
                    .daily
                    .get("bardic_music")
                    .copied()
                    .unwrap_or(0);
                ui.p(format!(
                    "Bardic music daily uses spent: {spent}/{}.",
                    engine.bardic_music_daily_limit(d)
                ));
            }
            super::bard_forms::render(ui.out, ui.id, d);
            super::monk_forms::render(ui.out, ui.id, d, engine);
            super::druid_forms::render(ui.out, ui.id, d, engine);
            super::tracking_forms::render(ui.out, ui.id, d, engine);
            super::ardent_forms::render(ui.out, ui.id, engine, d);
            super::rogue_forms::render(ui.out, ui.id, d);
            super::paladin_forms::render(ui.out, ui.id, d, engine);
            super::favored_enemy_forms::render(ui.out, ui.id, d);
        },
    );
    super::necromancy_forms::render(ui.out, ui.id, d, engine);
    super::combat_forms::render(ui.out, ui.id, d, engine);
    ui.section(
        "tactical-actions",
        "Tactical actions",
        "Melee attacks, positioning, mounted combat and channeling.",
        |ui| {
            super::tactical_forms::render(ui.out, ui.id, d, engine);
            super::knight_defense_forms::render(ui.out, ui.id, d, engine);
            super::mounted_forms::render(ui.out, ui.id, d);
        },
    );
    ui.section(
        "class-abilities",
        "Resolve class abilities",
        "Actions update encounter HP and saved resources together. Area abilities include every eligible actor in range; enter all required saves before submitting.",
        |ui| {
            if d.level_in_class("Dragon Shaman") >= 14 {
                render_dragon_commune(ui, d);
            }
            if d.level_in_class("Dragon Shaman") >= 19 {
                match engine.dragon_shaman_flight(d) {
                    Ok(flight) => ui.p(format!(
                        "Draconic Wings: {} feet, good maneuverability. Heavy or overloaded load prevents winged flight: {}. Other flight sources, aerial routes and existing-wing replacement are resolved separately.",
                        flight.speed_feet, flight.heavy_load_prevents_flight
                    )),
                    Err(error) => ui.p(format!("Draconic Wings: {error}")),
                }
            }
            if d.level_in_class("Dragon Shaman") >= 6 {
                render_dragon_vitality(ui, d);
            }
            if d.level_in_class("Bard") > 0 {
                render_bardic_knowledge(ui, d);
            }
            render_combat_facts_and_features(ui, d, engine);
            let mut status = StatusList::new();
            for c in &d.class_play.scene.encounter.conditions {
                status.push_labeled(&c.target, format!("{} ({})", c.name, c.source));
            }
            for (target, until) in d.encounter_ledger.encounter_feints() {
                status.push_item(format!("{target}: Surprise Casting until ability clock {until}; remain in melee."));
            }
            status.render_paragraphs(ui.out);
            if let Some(r) = &d.class_play.scene.encounter.rage {
                ui.p(format!("Raging: {} seconds remain.", r.remaining_seconds));
                ui.action("end_rage", "End rage");
            }
            if d.class_play.scene.encounter.fatigued {
                ui.p("Fatigued: STR -2, DEX -2; cannot run or charge.");
            }
            ui.details("Encounter clock & fatigue reset", |ui| {
                ui.form_defs("ability_time", "Advance ability time", &[F::NumVal("Elapsed ability time (seconds)", "seconds", "6")]);
                ui.action("end_ability_encounter", "End encounter & clear encounter fatigue");
            });
        },
    );
}

fn render_dragon_commune(ui: &mut FormCtx, d: &CharacterDraft) {
    ui.details_intro(
        "Commune with Dragon Spirit",
        "Ten minutes of uninterrupted casting; seven-day recovery. No material, focus or XP cost. Answers depend on the spirit's knowledge and GM adjudication. Pausing, discussing answers or other activity ends questioning.",
        |ui| {
            ui.action("dragon_commune_begin", "Begin commune");
            let Some(session) = &d.class_play.draconic.dragon_commune else {
                return;
            };
            ui.p(format!(
                "Continuous casting maintained through time {}. Continue at each six-second boundary until the ten-minute casting interval is covered.",
                session.casting_maintained_until
            ));
            if !session.ended && session.casting_maintained_until < session.ready_at {
                ui.action("dragon_commune_maintain", "Maintain one full-round casting action");
            }
            ui.p(format!(
                "Ready at {}; expires at {}; {} / {} questions recorded; ended: {}.",
                session.ready_at, session.expires, session.answers.len(), session.question_limit, session.ended
            ));
            if let Some(reason) = &session.end_reason {
                ui.p(format!("Ending reason: {reason}"));
            }
            if !session.ended {
                ui.form_defs("dragon_commune_end", "End commune", &[
                    F::Text("Interruption, pause, discussion or voluntary ending reason", "end_reason"),
                ]);
            }
            ui.status_items(session.answers.iter().map(|e| format!("{} — {} (source: {})", e.question, e.answer, e.source)));
            ui.status_items(session.distractions.iter().map(|ev| {
                format!("Distraction {}: {} vs DC {}; passed {}.", ev.source, ev.total, ev.difficulty, ev.passed)
            }));
            if !session.ended && d.class_play.scene.encounter.seconds < session.ready_at {
                ui.form_defs("dragon_commune_distraction", "Resolve distraction", &[
                    F::Sel("Casting distraction", "distraction_kind", COMMUNE_DISTRACTIONS),
                    F::Note("Magically caused weather uses the distracting spell's save DC. Record a separate event for each required check."),
                    F::Text("Unique distraction event source", "distraction_source"),
                    F::NumVal("Distracting spell save DC (spell only)", "distraction_dc", "0"),
                    F::Num("Concentration d20", "distraction_die"),
                ]);
            }
            for (index, injury) in session.injuries.iter().enumerate() {
                ui.p(format!("Casting injury {index}: damage {}, continuous {}, result {:?}.", injury.damage, injury.continuous, injury.passed));
                if !session.ended && injury.passed.is_none() {
                    ui.form(
                        FormSpec::new("dragon_commune_injury", "Resolve casting injury")
                            .hidden("injury_index", index.to_string())
                            .number("Concentration d20", "injury_die", ""),
                    );
                }
            }
            ui.form_defs("dragon_commune_answer", "Record answer", &[
                F::Text("Yes/no question", "question"),
                F::Text("Adjudicated answer (at most five words)", "answer"),
                F::Text("Answer source / GM ruling", "answer_source"),
                F::Check("Casting and questioning remained uninterrupted", "uninterrupted"),
            ]);
        },
    );
}

fn render_dragon_vitality(ui: &mut FormCtx, d: &CharacterDraft) {
    ui.details_form(
        "Touch of Vitality: combined healing and condition removal",
        "One standard action spends healing points and cure costs from the same daily pool. Condition and ability damage removal require level 11. Each actual ability damage point restored costs 5 points, or 10 for a living construct. Living constructs receive half the allocated HP healing, rounded down. Permanent drain cannot be restored. Poison removal closes existing exposure stages; disease removal preserves recorded special cure restrictions. Prior damage and drain need separate recovery. Each current negative level removed costs 20 points; permanent experience-level loss cannot be restored. Removal uses stored energy-drain records before timed levels.",
        FormSpec::new("dragon_vitality", "Apply Touch of Vitality")
            .select_values("Target", "target", d.class_play.scene.actors.keys(), None)
            .number("Pool points allocated to HP healing", "healing", "0")
            .when(d.level_in_class("Dragon Shaman") >= 11, |f| {
                f.defs(&[
                    F::NumVal("Current negative levels to remove", "remove_negative_levels", "0"),
                    F::Note("For explicit source selection, select records below; their count replaces the count field. Select records belonging to the chosen recipient only."),
                ])
                .for_each(d.class_play.divine.necromancy.negative_levels.iter().enumerate(), |f, (i, l)| {
                    f.check(format!("Energy drain {i}: {} (save due {})", l.target, l.due), format!("vitality_drain_{i}"))
                })
                .for_each(
                    d.class_play
                        .divine
                        .necromancy
                        .timed_negative_levels
                        .iter()
                        .enumerate()
                        .filter(|(_, l)| l.expires > d.class_play.scene.encounter.seconds),
                    |f, (i, l)| f.check(format!("Timed level {i}: {} / {} (expires {})", l.target, l.source, l.expires), format!("vitality_timed_{i}")),
                )
                .for_each(ABILITIES, |f, a| f.number(format!("{a} damage points to restore"), format!("restore_{a}"), "0"))
                .for_each(VITALITY_CURES, |f, &(c, cost)| f.check(format!("Remove {c} ({cost} points)"), format!("cure_{c}")))
                .paragraph("Remove poisoned also ends temporary conditions linked to actual poison exposures, including poison-induced unconsciousness after both saves are resolved. It preserves existing instantaneous damage and independent unconsciousness. This cure grants no protection against future poison exposures.")
            }),
    );
}

fn render_bardic_knowledge(ui: &mut FormCtx, d: &CharacterDraft) {
    ui.details_intro(
        "Bardic knowledge",
        "Roll a d20; taking 10 or 20 is unavailable. The GM sets the difficulty and supplies the lore. Success does not identify a magic item's powers.",
        |ui| {
            ui.form(
                FormSpec::new("bardic_knowledge", "Resolve actual knowledge check")
                    .defs(&[
                        F::Text("Unique actual lore-check event ID", "event"),
                        F::Text("Actual lore question", "question"),
                        F::Text("GM difficulty and applicable insight source", "source"),
                        F::Num("D20 roll", "die"),
                        F::NumVal("Difficulty (usual values: 10, 20, 25, 30)", "difficulty", "20"),
                        F::NumVal("Other applicable insight bonus (does not stack with Obscure Lore)", "insight", "0"),
                        F::Sel("Optional Fate granted ability (daily use and actual focus)", "fate_mantle_class", FATE_MANTLE_CLASSES),
                        F::Note("Choose granted Fate before this actual roll and include the choice in the source. Requires the actual current campaign day. This is separate from declaring the Fate aura below."),
                    ])
                    .footer("For a selected Fate aura die, first declare Bardic Knowledge using this exact event ID and the same other insight bonus. Obscure Lore is derived separately; insight bonuses do not stack."),
            );
            let mut events = StatusList::new();
            for (event, check) in &d.class_play.bard.bardic_knowledge_events {
                if check.fate_mantle_increase > 0 {
                    events.push_item(format!("Event {event}: Fate granted-ability increase +{}; final total below includes it.", check.fate_mantle_increase));
                }
                events.push_item(format!(
                    "{event}: {} — total {} vs DC {}, passed {}, competing insight +{}, Fate increase +{}, second {}. {}",
                    check.question, check.total, check.difficulty, check.passed, check.competing_insight, check.fate_increase, check.seconds, check.source
                ));
            }
            events.render_paragraphs(ui.out);
        },
    );
}

fn render_combat_facts_and_features(ui: &mut FormCtx, d: &CharacterDraft, engine: &Engine) {
    for target in d.class_play.scene.actors.keys() {
        let c = d.class_play.scene.encounter.combat.get(target);
        ui.details_form(
            format!("{target} · combat facts"),
            "",
            FormSpec::new("combat_facts", "Save combat facts")
                .hidden("target", target)
                .checked(
                    "Immune to fear / mind-affecting fear",
                    "fear_immune",
                    c.is_some_and(|c| c.fear_immune),
                )
                .for_each(
                    [
                        ("Touch AC", "touch_ac", c.map(|c| i64::from(c.touch_ac))),
                        ("Hit Dice", "hit_dice", c.map(|c| i64::from(c.hit_dice))),
                        (
                            "Intelligence (0 for mindless)",
                            "intelligence",
                            c.map(|c| i64::from(c.intelligence)),
                        ),
                        (
                            "Sense Motive total",
                            "sense_motive",
                            c.map(|c| i64::from(c.sense_motive)),
                        ),
                        (
                            "Base attack bonus",
                            "base_attack_bonus",
                            c.map(|c| i64::from(c.base_attack_bonus)),
                        ),
                    ],
                    |f, (l, k, n)| f.number(l, k, n.map(|n| n.to_string()).unwrap_or_default()),
                ),
        );
    }
    let features = match engine.class_feature_values(d) {
        Ok(features) => features,
        Err(error) => {
            ui.err(error.to_string());
            return;
        }
    };
    for feat in features {
        let Some(rule) = feat.resolution else {
            continue;
        };
        if rule == FeatureResolution::QuickCast {
            continue;
        }
        let intro = match &feat.classification {
            Some(c) => format!("{}. Classification source: {}", c.kind.label(), c.source),
            None => "Ability classification has not yet been transcribed; effect similarity does not establish a category.".into(),
        };
        match build_feature_form(d, &feat.class_id, &feat.name, rule) {
            Ok(form) => ui.details_form(format!("{} · {}", feat.class_id, feat.name), &intro, form),
            Err(error) => ui.err(error.to_string()),
        }
    }
}

fn build_feature_form(
    d: &CharacterDraft,
    class_id: &str,
    feature_name: &str,
    rule: FeatureResolution,
) -> FormResult<FormSpec> {
    let actors = d.class_play.scene.actors.keys();
    let base = FormSpec::new("resolve_feature", "Resolve & apply ability")
        .hiddens(&[("class", class_id), ("feature", feature_name)]);
    let form = match rule {
        FeatureResolution::KnightChallenge { mode } => base
            .when(mode == pcgen_core::tactics::ChallengeMode::Daunting, |f| {
                f.defs(&[
                    F::Note("The book leaves this challenge's duration unspecified. Enter your table's ruling."),
                    F::Num("Duration (rounds)", "duration_rounds"),
                    F::Text("Ruling reason", "duration_reason"),
                ])
            })
            .when(mode == pcgen_core::tactics::ChallengeMode::Fighting, |f| {
                f.select_values("Target", "target", actors.clone(), None)
            })
            .when(mode != pcgen_core::tactics::ChallengeMode::Fighting, |f| {
                f.for_each(actors.clone().enumerate(), |f, (i, t)| {
                    f.hidden(format!("target_{i}"), t).number(format!("{t}: Will d20 (if eligible)"), format!("save_{i}"), "")
                })
            }),
        FeatureResolution::BreathWeapon => base
            .defs(&[
                F::Sel("Direction", "target", DIRECTIONS),
                F::Num("Shared breath damage roll", "damage_roll"),
                F::Num("Recharge d4", "opposed_roll"),
            ])
            .for_each(actors.clone().enumerate(), |f, (i, t)| {
                f.hidden(format!("target_{i}"), t)
                    .number(format!("{t}: Reflex d20 (if in area)"), format!("save_{i}"), "")
                    .number(format!("{t}: massive-damage Fortitude d20 (if needed)"), format!("massive_{i}"), "")
            }),
        FeatureResolution::QuickCast => {
            return Err(FormError::rejected(
                "QuickCast features are resolved through spellcasting forms",
            ));
        }
        FeatureResolution::Vitality { touch, radius_feet, dice_sides, points, self_only, .. } => base
            .when(radius_feet.is_none() && self_only, |f| f.hidden("target", "self"))
            .when(radius_feet.is_none() && !self_only, |f| f.select_values("Target", "target", actors.clone(), None))
            .when(touch, |f| {
                f.custom(|buf| super::necromancy_forms::touch_inputs(buf, d))
                    .number("Melee touch attack d20 (only for damaging touches)", "roll", "")
            })
            .when(dice_sides.is_some(), |f| f.number("Damage roll (one total for an area)", "damage_roll", ""))
            .when(points, |f| f.number("Points to spend", "amount", "1"))
            .when(radius_feet.is_some(), |f| f.paragraph("Living targets make the listed save; undead are healed by negative energy."))
            .for_each(actors.clone().enumerate(), |f, (i, t)| {
                f.hidden(format!("target_{i}"), t)
                    .number(format!("{t}: save d20 (if required)"), format!("save_{i}"), "")
                    .number(format!("{t}: massive damage Fortitude d20 (if required)"), format!("massive_{i}"), "")
            }),
        FeatureResolution::FearAura { .. } => base.for_each(actors.clone().enumerate(), |f, (i, t)| {
            f.hidden(format!("target_{i}"), t).number(format!("{t}: Will save d20"), format!("save_{i}"), "")
        }),
        FeatureResolution::SurpriseFeint => base
            .select_values("Target", "target", actors.clone(), None)
            .defs(&[
                F::Text("Feint action: standard, move or swift (blank uses fastest granted)", "feint_action"),
                F::Num("Your Bluff d20", "roll"),
                F::Num("Opponent Sense Motive d20", "opposed_roll"),
            ]),
        FeatureResolution::Rage => base.defs(&[
            F::Note("Start during your own action. Actual HP increases with Constitution and is removed when rage ends. One rage per encounter; spellcasting and spell-trigger items are blocked while raging."),
            F::Check("It is currently my own action in initiative", "during_own_action"),
        ]),
    };
    Ok(form)
}

fn optional<T: std::str::FromStr>(
    f: &BTreeMap<String, String>,
    key: &str,
) -> FormResult<Option<T>> {
    f.get(key)
        .filter(|v| !v.trim().is_empty())
        .map(|v| {
            v.parse()
                .map_err(|_| FormError::invalid_field(format!("Invalid {key}")))
        })
        .transpose()
}

fn execute_dragon_vitality(
    e: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> FormResult<PlayResult> {
    let conditions = [
        "dazed",
        "fatigued",
        "sickened",
        "exhausted",
        "nauseated",
        "stunned",
        "blinded",
        "deafened",
        "poisoned",
        "diseased",
    ]
    .into_iter()
    .filter(|name| f.contains_key(&format!("cure_{name}")))
    .map(str::to_owned)
    .collect::<Vec<_>>();
    let mut recovery = BTreeMap::new();
    for ability in ["STR", "DEX", "CON", "INT", "WIS", "CHA"] {
        let key = format!("restore_{ability}");
        if f.contains_key(&key) {
            let amount = number(f, &key)?;
            if amount > 0 {
                recovery.insert(ability.into(), amount);
            }
        }
    }
    let levels = if f.contains_key("remove_negative_levels") {
        number(f, "remove_negative_levels")?
    } else {
        0
    };
    let indices = |prefix: &str| -> FormResult<Vec<usize>> {
        f.keys()
            .filter_map(|key| key.strip_prefix(prefix))
            .map(|index| {
                index
                    .parse()
                    .map_err(|_| FormError::invalid_field("Invalid negative-level record index"))
            })
            .collect()
    };
    let drain = indices("vitality_drain_")?;
    let timed = indices("vitality_timed_")?;
    if drain.is_empty() && timed.is_empty() {
        Ok(e.touch_dragon_vitality_cures(
            d,
            value(f, "target")?,
            number(f, "healing")?,
            &conditions,
            &recovery,
            levels,
        )?)
    } else {
        let count = u32::try_from(drain.len() + timed.len())
            .map_err(|_| FormError::invalid_field("Too many selected negative levels"))?;
        Ok(e.touch_dragon_vitality_selected(
            d,
            pcgen_engine::dragon_vitality::TouchDragonVitalityRequest {
                target: value(f, "target")?,
                healing: number(f, "healing")?,
                conditions: &conditions,
                ability_recovery: &recovery,
                negative_levels: count,
                selection: Some((&drain, &timed)),
            },
        )?)
    }
}

fn execute_resolve_feature(
    e: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> FormResult<PlayResult> {
    let mut r = FeatureRequest {
        during_own_action: f.contains_key("during_own_action"),
        duration_ruling: optional(f, "duration_rounds")?.map(|rounds| FeatureDurationRuling {
            rounds,
            reason: f.get("duration_reason").cloned().unwrap_or_default(),
        }),
        affliction: super::necromancy_forms::parse_rolls(f)?,
        class_id: value(f, "class")?.into(),
        feature: value(f, "feature")?.into(),
        target: f.get("target").cloned().unwrap_or_default(),
        roll: optional(f, "roll")?,
        opposed_roll: optional(f, "opposed_roll")?,
        damage_roll: optional(f, "damage_roll")?,
        amount: optional(f, "amount")?.unwrap_or(0),
        ..Default::default()
    };
    for (k, target) in f.iter().filter(|(k, _)| k.starts_with("target_")) {
        let i = &k[7..];
        if let Some(n) = optional(f, &format!("save_{i}"))? {
            r.saves.insert(target.clone(), n);
        }
        if let Some(n) = optional(f, &format!("massive_{i}"))? {
            r.massive_rolls.insert(target.clone(), n);
        }
    }
    Ok(e.resolve_class_feature_with_feint_action(
        d,
        &r,
        f.get("feint_action")
            .filter(|value| !value.trim().is_empty())
            .map(|value| value.trim()),
    )?)
}

pub(super) fn execute(
    e: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> FormResult<PlayResult> {
    match value(f, "op")? {
        "bardic_knowledge" => {
            let request = pcgen_engine::bard::BardicKnowledgeRequest {
                die: number(f, "die")?,
                difficulty: number(f, "difficulty")?,
            };
            let check = pcgen_engine::bard::BardicKnowledgeCheck {
                event: value(f, "event")?,
                question: value(f, "question")?,
                request: &request,
                other_insight: f
                    .get("insight")
                    .filter(|value| !value.is_empty())
                    .map(|value| {
                        value
                            .parse::<i32>()
                            .map_err(|_| FormError::invalid_field("Invalid insight bonus"))
                    })
                    .transpose()?
                    .unwrap_or(0),
                source: value(f, "source")?,
                fate_class: f
                    .get("fate_mantle_class")
                    .map(|value| value.trim())
                    .filter(|value| !value.is_empty()),
            };
            Ok(e.resolve_bardic_knowledge_with_fate_mantle(d, &check)?)
        }
        "combat_facts" => Ok(e.save_combat_facts(
            d,
            value(f, "target")?,
            CombatFacts {
                fear_immune: f.contains_key("fear_immune"),
                touch_ac: value(f, "touch_ac")?
                    .parse()
                    .map_err(|_| FormError::invalid_field("Invalid touch AC"))?,
                hit_dice: number(f, "hit_dice")?,
                intelligence: number(f, "intelligence")?,
                sense_motive: value(f, "sense_motive")?
                    .parse()
                    .map_err(|_| FormError::invalid_field("Invalid Sense Motive"))?,
                base_attack_bonus: value(f, "base_attack_bonus")?
                    .parse()
                    .map_err(|_| FormError::invalid_field("Invalid BAB"))?,
            },
        )?),
        "dragon_commune_begin" => Ok(e.begin_dragon_commune(d)?),
        "dragon_commune_distraction" => {
            use pcgen_core::class_play::DragonCommuneDistractionKind as Kind;
            let kind = match value(f, "distraction_kind")? {
                "vigorous" => Kind::VigorousMotion,
                "violent" => Kind::ViolentMotion,
                "rain" => Kind::WindRain,
                "debris" => Kind::WindDebris,
                "grapple" => Kind::Grappling,
                "entangled" => Kind::Entangled,
                "spell" => Kind::DistractingSpell {
                    save_dc: number(f, "distraction_dc")?,
                },
                _ => return Err(FormError::invalid_field("Unknown commune distraction kind")),
            };
            Ok(e.check_dragon_commune_distraction(
                d,
                kind,
                value(f, "distraction_source")?,
                number(f, "distraction_die")?,
            )?)
        }
        "dragon_commune_maintain" => Ok(e.maintain_dragon_commune_casting(d)?),
        "dragon_commune_injury" => Ok(e.resolve_dragon_commune_injury(
            d,
            usize::try_from(number(f, "injury_index")?)
                .map_err(|_| FormError::invalid_field("Invalid injury index"))?,
            number(f, "injury_die")?,
        )?),
        "dragon_commune_end" => Ok(e.end_dragon_commune(d, value(f, "end_reason")?)?),
        "dragon_commune_answer" => Ok(e.answer_dragon_commune(
            d,
            value(f, "question")?,
            value(f, "answer")?,
            value(f, "answer_source")?,
            f.contains_key("uninterrupted"),
        )?),
        "dragon_vitality" => execute_dragon_vitality(e, d, f),
        "resolve_feature" => execute_resolve_feature(e, d, f),
        "end_rage" => Ok(e.end_rage(d)?),
        "ability_time" => Ok(e.advance_ability_time(d, number(f, "seconds")?)?),
        "end_ability_encounter" => Ok(e.end_ability_encounter(d)?),
        _ => Err(FormError::invalid_field("Unknown class ability operation")),
    }
}
