//! Ordinary forms for tactical facts and channeling; no browser-side rule arithmetic.
use super::{
    form_spec::{FieldBuilder, FieldDef as F, FormCtx, FormSpec, SelectOption, VISIBILITY_OPTIONS},
    forms::{number, value},
};
use pcgen_core::{
    class_play::{DefenseRequest, TargetPath},
    magic::*,
    tactics::*,
};
use pcgen_engine::{class_play::PlayResult, CharacterDraft, Engine};
use std::collections::BTreeMap;

const MOVEMENT_PROTECTIONS: &[(&str, &str)] = &[
    ("none", "None"),
    ("five_foot_step", "Legal five-foot step"),
    (
        "visible_attacker_withdraw_start",
        "Withdrawal starting square; attacker visible to mover",
    ),
    (
        "successful_tumble",
        "Successful Tumble against this attacker",
    ),
];
const CHANNEL_VISIBILITY: &[(&str, &str)] = &[
    ("unknown", "Unrecorded"),
    ("clear", "Visible clear path"),
    ("transparent", "Visible through transparent barrier"),
    ("blocked", "Not visible"),
];
const FAMILIAR_PATHS: &[(&str, &str)] = &[
    ("clear", "Clear"),
    ("obscured", "Obscured but physically clear"),
    ("blocked", "Blocked"),
];
const OPPORTUNITY_DEFENSES: &[F<'static>] = &[
    F::Check(
        "Opponent has cover relative to this attacker",
        "opportunity_cover",
    ),
    F::Check("Opponent has total concealment", "opportunity_concealment"),
    F::Sel(
        "Movement protection",
        "movement_protection",
        MOVEMENT_PROTECTIONS,
    ),
];

fn opportunity_event(
    f: &BTreeMap<String, String>,
    opponent: &str,
) -> Result<OpportunityEvent, String> {
    Ok(OpportunityEvent {
        id: value(f, "opportunity_id")?.trim().into(),
        opponent: opponent.into(),
        movement: f.contains_key("opportunity_movement"),
        cover: f.contains_key("opportunity_cover"),
        total_concealment: f.contains_key("opportunity_concealment"),
        movement_protection: serde_json::from_value(serde_json::Value::String(
            value(f, "movement_protection")?.into(),
        ))
        .map_err(|_| "Invalid movement protection")?,
    })
}

fn target_options(d: &CharacterDraft, blank: bool) -> Vec<SelectOption> {
    let mut opts = Vec::new();
    if blank {
        opts.push(SelectOption::new("", "No attack"));
    }
    opts.extend(
        d.class_play
            .scene
            .actors
            .keys()
            .filter(|id| id.as_str() != "self")
            .map(SelectOption::same),
    );
    opts
}

pub(super) fn render(out: &mut String, id: &str, d: &CharacterDraft, e: &Engine) {
    let mut ui = FormCtx::new(out, id, d.class_play.revision);
    ui.details_form(
        "Ordinary melee attack",
        "Uses the saved weapon setup and target defenses. A declared smite for this target is consumed by this attack.",
        FormSpec::new("melee_weapon_attack", "Resolve melee attack")
            .select("Target", "target", target_options(d, false))
            .defs(&[
                F::Check("This is an actual provoked opportunity attack", "opportunity"),
                F::Text("Provoking event ID (opportunity only)", "opportunity_id"),
                F::Check("Provocation is movement out of threatened squares", "opportunity_movement"),
            ])
            .defs(OPPORTUNITY_DEFENSES)
            .defs(&[
                F::Num("Attack d20", "attack_roll"),
                F::Num("Weapon dice total", "weapon_roll"),
                F::Num("Critical confirmation d20 (if threatened)", "confirm_roll"),
                F::Num("Full critical dice total (if confirmed)", "critical_roll"),
                F::Num("Massive damage Fortitude d20 (if required)", "massive_roll"),
            ])
            .details("Optional full-round land charge", |g| {
                g.defs(&[
                    F::Check("Resolve this attack as a charge", "charge"),
                    F::Num("Charge destination grid X", "charge_x"),
                    F::Num("Charge destination grid Y", "charge_y"),
                    F::Check("A full round is available and no five-foot step was taken", "charge_full_round"),
                    F::Check("Line of sight to this opponent existed at the start of this turn", "charge_initial_sight"),
                    F::Check("The route goes directly toward the opponent", "charge_straight"),
                    F::Check("Destination is the closest space from which this weapon can attack", "charge_closest"),
                    F::Check("That closest destination is unoccupied and clear", "charge_destination_clear"),
                    F::Check("No other obstruction prevents the charge", "charge_no_other_obstruction"),
                    F::Check("All required traversal checks and their consequences were resolved successfully", "charge_traversal_resolved"),
                    F::Check("Movement opportunities/readied attacks were resolved or absent", "charge_opportunities_resolved"),
                    F::Check("Difficult terrain requires Acrobatic Charge", "charge_difficult_terrain"),
                    F::Check("Blocking allies require Acrobatic Charge", "charge_allies_blocking"),
                ])
            }),
    );
    if d.class_play.combat.tactics.channel.is_none()
        && !d
            .class_levels()
            .iter()
            .any(|c| ["Knight", "Duskblade"].contains(&c.class_id.as_str()))
    {
        return;
    }
    for target in d.class_play.scene.actors.keys() {
        let f = d.class_play.combat.tactics.actors.get(target);
        ui.details_form(
            format!("{target}: tactical facts"),
            "",
            FormSpec::new("tactical_facts", "Save tactical facts")
                .hidden("target", target)
                .number(
                    "Normal Armor Class",
                    "ac",
                    f.map(|f| f.armor_class.to_string()).unwrap_or_default(),
                )
                .number(
                    "Challenge rating",
                    "cr",
                    f.map(|f| f.challenge_rating.to_string())
                        .unwrap_or_default(),
                )
                .defs(&[
                    F::CheckVal("Has a language", "language", f.is_some_and(|f| f.language)),
                    F::CheckVal("Can hear the knight", "hears", f.is_some_and(|f| f.hears)),
                    F::CheckVal("Has fled the encounter", "fled", f.is_some_and(|f| f.fled)),
                ]),
        );
    }
    if d.class_levels().iter().any(|c| c.class_id == "Knight") {
        if let Some(c) = &d.class_play.combat.tactics.fighting {
            ui.p(format!(
                "Fighting Challenge against {}: +{} morale to attacks and damage; +{} morale to Will; expires at {} seconds.",
                c.target, c.bonus, c.bonus, c.expires
            ));
        }
        ui.status_items(
            d.class_play
                .combat
                .tactics
                .mettle
                .iter()
                .map(|(t, until)| format!("{t}: Test of Mettle until {until} seconds.")),
        );
        ui.form(
            FormSpec::new("tactical_attack_event", "Record challenge attack event")
                .select_values("Attacker", "attacker", d.class_play.scene.actors.keys(), None)
                .select_values("Attacked actor", "target", d.class_play.scene.actors.keys(), None)
                .footer("Record even a missed attack. When the knight has fallen to 0 HP or less, record the attack after updating HP to apply the challenge defeat rules."),
        );
    }
    render_held_touch(&mut ui, d);
    if e.class_feature_values(d).is_ok_and(|fs| {
        fs.iter()
            .any(|f| f.class_id == "Duskblade" && f.name == "Arcane Channeling")
    }) {
        render_arcane_channel(&mut ui, d, e);
    }
}

fn render_arcane_channel(ui: &mut FormCtx, d: &CharacterDraft, e: &Engine) {
    let touch_spells: Vec<String> = e
        .spell_catalog(d, "Duskblade")
        .map(|spells| {
            spells
                .into_iter()
                .filter(|s| {
                    s.known
                        && e.pack()
                            .spells
                            .values()
                            .any(|p| p.name == s.spell && p.profile.range == SpellRange::Touch)
                })
                .map(|s| s.spell)
                .collect()
        })
        .unwrap_or_default();
    let mut actions = Vec::new();
    if d.class_play
        .combat
        .tactics
        .channel
        .as_ref()
        .is_some_and(|c| c.mode != ChargeMode::Touch)
    {
        actions.push(SelectOption::new("resume", "Continue saved weapon delivery").selected(true));
        actions.push(SelectOption::new(
            "opportunity",
            "Resolve a provoked opportunity attack",
        ));
    }
    actions.push(SelectOption::new("standard", "Cast new standard channel"));
    if e.class_feature_values(d).is_ok_and(|fs| {
        fs.iter()
            .any(|f| f.name == "Arcane Channeling" && f.values.get("full_attack") == Some(&1))
    }) {
        actions.push(SelectOption::new("full", "Cast new full-attack channel"));
    }
    let attacks = (e.evaluate(d).base_attack_bonus.saturating_sub(1) / 5 + 1).clamp(1, 4);
    let optional_targets = target_options(d, true);
    ui.form(
        FormSpec::new("tactical_channel", "Channel spell & resolve melee")
            .select_values("Known touch spell", "spell", &touch_spells, None)
            .defs(&[
                F::Text("Provoking event ID (opportunity only)", "opportunity_id"),
                F::Check("Provocation is movement out of threatened squares", "opportunity_movement"),
            ])
            .defs(OPPORTUNITY_DEFENSES)
            .select("Channel action", "channel_action", actions)
            .when_some(d.class_play.combat.tactics.channel.as_ref(), |f, c| {
                f.paragraph(format!(
                    "Charge {} · {:?}; iterative attacks {}/{}; sequence {}; touched targets {}. Continuing uses the saved spell and next attack index; selecting a new cast replaces it.",
                    c.casting, c.mode, c.attacks_used, c.attack_limit,
                    if c.attacks_closed { "closed" } else { "open" },
                    c.targets.iter().cloned().collect::<Vec<_>>().join(", ")
                ))
            })
            .defs(&[
                F::Check("Finish the remaining iterative attacks after this submission", "finish_attacks"),
                F::Note("Standard channeling delivers one touch, including Chill Touch (official FAQ p.17). Full channeling affects each distinct hit target once and expires at round end. The saved RAW weapon supplies dice, type, material, enhancement and critical profile. Enter dice totals only; Strength, weapon bonuses and DR are calculated. Spell riders resolve separately even when DR absorbs all weapon damage."),
            ])
            .for_each(0..attacks, |f, i| {
                let sfx = format!("_{i}");
                f.details(format!("Melee attack {}", i + 1), |g| {
                    g.select("Target", format!("target_{i}"), optional_targets.clone())
                        .suffixed(&sfx, &[
                            F::Num("Attack d20", "roll"),
                            F::Num("Weapon dice total (before modifiers and DR)", "weapon_damage"),
                            F::Num("Critical confirmation d20 (on a threat)", "confirmation"),
                            F::Num("Full critical weapon dice total (if confirmed)", "critical_damage"),
                            F::Num("Spell effect die (idiocy/paralysis/fear as applicable)", "effect"),
                            F::Num("Dimension Hop destination X (visible square)", "destination_x"),
                            F::Num("Dimension Hop destination Y (visible square)", "destination_y"),
                            F::Sel("Destination visibility", "destination_path", CHANNEL_VISIBILITY),
                        ])
                        .for_each(d.class_play.combat.combat_state.effects.values(), |g, fx| {
                            g.number(format!("Dispelling Touch: {} on {} (CL {}) d20", fx.name, fx.target, fx.caster_level), format!("dispel_{i}_{}", fx.casting), "")
                        })
                        .custom(|buf| super::forms::invocation_dispel_inputs(buf, d, &format!("dispel_{i}_")))
                        .suffixed(&sfx, &[
                            F::Num("Spell damage roll", "spell_damage"),
                            F::Num("Spell save d20 (if required)", "save"),
                            F::Num("Caster-level d20 against SR (if required)", "sr"),
                            F::Num("Massive-damage Fortitude d20 (if required)", "massive"),
                        ])
                })
            }),
    );
}

fn optional<T: std::str::FromStr>(
    f: &BTreeMap<String, String>,
    k: &str,
) -> Result<Option<T>, String> {
    f.get(k)
        .filter(|s| !s.is_empty())
        .map(|s| s.parse().map_err(|_| format!("Invalid {k}")))
        .transpose()
}

pub(super) fn execute(
    e: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> Result<PlayResult, String> {
    match value(f, "op")? {
        "tactical_facts" => e.save_tactical_facts(
            d,
            value(f, "target")?,
            TacticalFacts {
                armor_class: value(f, "ac")?.parse().map_err(|_| "Invalid AC")?,
                challenge_rating: value(f, "cr")?.parse().map_err(|_| "Invalid CR")?,
                language: f.contains_key("language"),
                hears: f.contains_key("hears"),
                fled: f.contains_key("fled"),
            },
        ),
        "tactical_attack_event" => {
            e.record_challenge_attack(d, value(f, "attacker")?, value(f, "target")?)
        }
        "tactical_touch" => {
            let request = TouchRequest {
                roll: optional(f, "touch_attack")?,
                confirmation: optional(f, "touch_confirmation")?,
                defense: DefenseRequest {
                    absorb: None,
                    trap: false,
                    target: value(f, "target")?.into(),
                    damage_roll: optional(f, "touch_damage")?,
                    effect_roll: optional(f, "touch_effect")?,
                    save_roll: optional(f, "touch_save")?,
                    sr_roll: optional(f, "touch_sr")?,
                    massive_roll: optional(f, "touch_massive")?,
                    waive_save: f.contains_key("waive"),
                    sr_lowered: f.contains_key("lowered"),
                    destination: match (optional(f, "touch_x")?, optional(f, "touch_y")?) {
                        (Some(x), Some(y)) => Some((x, y)),
                        (None, None) => None,
                        _ => return Err("Both destination coordinates are required".into()),
                    },
                    destination_path: match f.get("touch_path").map(String::as_str) {
                        Some("clear") => Some(TargetPath::Clear),
                        Some("transparent") => Some(TargetPath::TransparentSolid),
                        _ => None,
                    },
                    dispel_rolls: f
                        .iter()
                        .filter_map(|(k, v)| {
                            k.strip_prefix("touch_dispel_")
                                .filter(|_| !v.is_empty())
                                .map(|id| (id.to_owned(), v))
                        })
                        .map(|(id, v)| {
                            v.parse()
                                .map(|n| (id, n))
                                .map_err(|_| "Invalid dispel roll")
                        })
                        .collect::<Result<_, _>>()?,
                },
            };
            if d.class_play.companions.familiar_touch_designation.is_some() {
                let path = serde_json::from_value(serde_json::Value::String(
                    value(f, "familiar_delivery_path")?.into(),
                ))
                .map_err(|_| "Invalid familiar delivery path")?;
                if d.class_play
                    .scene
                    .actors
                    .get(&request.defense.target)
                    .is_some_and(|actor| !actor.willing())
                {
                    let attack = pcgen_core::hexblade::FamiliarTouchAttack {
                        incorporeal_die: optional(f, "familiar_incorporeal_percentile")?,
                        die: request
                            .roll
                            .ok_or("Familiar unwilling touch requires its attack d20")?,
                        confirmation: request.confirmation,
                        use_finesse: f.contains_key("familiar_use_finesse"),
                        shield_check_penalty: number(f, "familiar_shield_penalty")?,
                        other_attack_bonus: value(f, "familiar_other_attack")?
                            .parse()
                            .map_err(|_| "Invalid familiar other attack bonus")?,
                        other_touch_ac: value(f, "familiar_other_ac")?
                            .parse()
                            .map_err(|_| "Invalid familiar other touch AC")?,
                        miss_chance: number(f, "familiar_miss_chance")?,
                        percentile: optional(f, "familiar_miss_percentile")?,
                        ordinary_context: f.contains_key("familiar_ordinary_context"),
                        source: value(f, "familiar_attack_source")?.into(),
                    };
                    e.deliver_familiar_attack_touch(
                        d,
                        &request.defense,
                        value(f, "familiar_action_event")?,
                        value(f, "familiar_action_source")?,
                        f.contains_key("familiar_standard_spent"),
                        path,
                        &attack,
                    )
                } else {
                    e.deliver_familiar_willing_touch(
                        d,
                        &request.defense,
                        value(f, "familiar_action_event")?,
                        value(f, "familiar_action_source")?,
                        f.contains_key("familiar_standard_spent"),
                        path,
                    )
                }
            } else {
                e.deliver_held_touch_with_finesse(
                    d,
                    &request,
                    f.contains_key("touch_use_finesse"),
                    optional(f, "touch_shield_penalty")?.unwrap_or(0),
                    f.get("touch_finesse_source")
                        .map(String::as_str)
                        .unwrap_or(""),
                )
            }
        }
        "tactical_object_contact" => e.record_charge_object_contact(d),
        "tactical_channel" => {
            let action = f.get("channel_action").ok_or("Choose a channel action")?;
            let mut r = ChannelRequest {
                opportunity_event: if action == "opportunity" {
                    Some(opportunity_event(f, value(f, "target_0")?)?)
                } else {
                    None
                },
                finish_attacks: f.contains_key("finish_attacks"),
                opportunity: action == "opportunity",
                cast: CastRequest {
                    class_id: "Duskblade".into(),
                    spell: value(f, "spell")?.into(),
                    ..Default::default()
                },
                full_attack: action == "full",
                resume: action == "resume" || action == "opportunity",
                ..Default::default()
            };
            for i in 0..4 {
                let Some(target) = f.get(&format!("target_{i}")).filter(|v| !v.is_empty()) else {
                    continue;
                };
                r.strikes.push(MeleeStrike {
                    target: target.clone(),
                    roll: number(f, &format!("roll_{i}"))?,
                    weapon_dice_roll: value(f, &format!("weapon_damage_{i}"))?
                        .parse()
                        .map_err(|_| "Invalid weapon dice")?,
                    confirmation_roll: optional(f, &format!("confirmation_{i}"))?,
                    critical_dice_roll: optional(f, &format!("critical_damage_{i}"))?,
                    spell: DefenseRequest {
                        absorb: None,
                        trap: false,
                        destination_path: match f
                            .get(&format!("destination_path_{i}"))
                            .map(String::as_str)
                        {
                            Some("clear") => Some(TargetPath::Clear),
                            Some("transparent") => Some(TargetPath::TransparentSolid),
                            _ => None,
                        },
                        effect_roll: optional(f, &format!("effect_{i}"))?,
                        dispel_rolls: f
                            .iter()
                            .filter_map(|(k, v)| {
                                k.strip_prefix(&format!("dispel_{i}_"))
                                    .filter(|_| !v.is_empty())
                                    .map(|id| (id.to_owned(), v))
                            })
                            .map(|(id, v)| {
                                v.parse()
                                    .map(|n| (id, n))
                                    .map_err(|_| "Invalid dispel roll")
                            })
                            .collect::<Result<_, _>>()?,
                        destination: match (
                            optional(f, &format!("destination_x_{i}"))?,
                            optional(f, &format!("destination_y_{i}"))?,
                        ) {
                            (Some(x), Some(y)) => Some((x, y)),
                            (None, None) => None,
                            _ => return Err("Both destination coordinates are required".into()),
                        },
                        target: target.clone(),
                        massive_roll: optional(f, &format!("massive_{i}"))?,
                        sr_roll: optional(f, &format!("sr_{i}"))?,
                        save_roll: optional(f, &format!("save_{i}"))?,
                        damage_roll: optional(f, &format!("spell_damage_{i}"))?,
                        waive_save: false,
                        sr_lowered: false,
                    },
                });
            }
            e.arcane_channel(d, &r)
        }
        _ => Err("Unknown tactical action".into()),
    }
}

fn render_held_touch(ui: &mut FormCtx, d: &CharacterDraft) {
    let Some(c) = d
        .class_play
        .combat
        .tactics
        .channel
        .as_ref()
        .filter(|c| c.mode != ChargeMode::FullChannel)
    else {
        return;
    };
    let Some(cast) = d.class_play.scene.cast_effects.get(&c.casting) else {
        return;
    };
    let familiar = d.class_play.companions.familiar_touch_designation.as_ref();
    ui.form(
        FormSpec::new("tactical_touch", "Deliver held touch")
            .heading(format!("Held touch: {}", cast.spell))
            .note(format!(
                "{} touches remaining · CL {} · no additional spell slot. A miss keeps the charge; contact spends a touch even if saved or resisted. Casting another spell dissipates it.",
                c.remaining, cast.caster_level
            ))
            .when_some(familiar, |f, des| {
                f.paragraph(format!(
                    "Designated toucher: {}. Willing contact uses no attack roll; an unwilling target uses the familiar's own touch terms. Original caster parameters are retained.",
                    des.familiar
                ))
                .defs(&[
                    F::Text("Unique actual familiar standard-action event ID", "familiar_action_event"),
                    F::Text("External action evidence", "familiar_action_source"),
                    F::Check("The familiar's actual standard action was spent externally", "familiar_standard_spent"),
                    F::Sel("Actual familiar-to-recipient physical path", "familiar_delivery_path", FAMILIAR_PATHS),
                ])
                .details("Familiar unwilling touch circumstances", |g| {
                    g.defs(&[
                        F::Check("Ordinary corporeal attack; special senses, invisibility, fortification and other exceptional defenses require no unresolved transition", "familiar_ordinary_context"),
                        F::Check("Choose the familiar's sourced Weapon Finesse", "familiar_use_finesse"),
                        F::NumVal("Finesse shield armor check penalty", "familiar_shield_penalty", "0"),
                        F::NumVal("Other familiar attack modifier (exclude native ability/size/fear/sickness/curse/prone/negative levels)", "familiar_other_attack", "0"),
                        F::NumVal("Other touch AC adjustment (exclude native ability/stun/helpless/blind/prone/Heroics)", "familiar_other_ac", "0"),
                        F::NumVal("Effective concealment/other non-incorporeal miss chance (0–50)", "familiar_miss_chance", "0"),
                        F::Num("Miss-chance percentile if otherwise hit", "familiar_miss_percentile"),
                        F::Num("Separate incorporeal damage-ignore percentile (only if needed after contact)", "familiar_incorporeal_percentile"),
                        F::Text("Source of actual attack and defense circumstances", "familiar_attack_source"),
                        F::Note("Use the touch attack/confirmation fields below. Misses retain the charge. No master attack feats or natural weapon damage are copied. A corporeal familiar with its own unused Force aura grant can contact an incorporeal target without the separate 50% damage-ignore check. Without Force, supply an independent incorporeal percentile for HP-damage contact when required; it does not reuse the concealment roll. Incorporeal familiar sources and exceptional senses/defenses remain separate work."),
                    ])
                })
            })
            .select("Target", "target", target_options(d, false))
            .when(familiar.is_none(), |f| {
                f.defs(&[
                    F::Check("Use own Weapon Finesse: Dexterity instead of Strength for this spell touch", "touch_use_finesse"),
                    F::NumVal("Actual shield armor-check penalty magnitude (zero if none)", "touch_shield_penalty", "0"),
                    F::Text("Source of actual shield penalty and finesse circumstances", "touch_finesse_source"),
                ])
            })
            .defs(&[
                F::Num("Melee touch attack d20 (unwilling target)", "touch_attack"),
                F::Num("Touch critical confirmation d20 (natural 20, damage spell)", "touch_confirmation"),
                F::Num("Spell damage dice total (include confirmed critical dice)", "touch_damage"),
                F::Num("Saving throw d20", "touch_save"),
                F::Num("Caster SR check d20", "touch_sr"),
                F::Num("Effect d4 / d6", "touch_effect"),
                F::Num("Massive damage Fortitude d20", "touch_massive"),
                F::Check("Recipient voluntarily waives save", "waive"),
                F::Check("Recipient already lowered SR", "lowered"),
            ])
            .details("Teleport or dispel inputs", |g| {
                g.defs(&[
                    F::Num("Destination X", "touch_x"),
                    F::Num("Destination Y", "touch_y"),
                    F::Sel("Destination visibility", "touch_path", VISIBILITY_OPTIONS),
                ])
                .for_each(d.class_play.combat.combat_state.effects.values(), |g, fx| {
                    g.number(format!("Dispel {} on {} d20", fx.name, fx.target), format!("touch_dispel_{}", fx.casting), "")
                })
                .custom(|buf| super::forms::invocation_dispel_inputs(buf, d, "touch_dispel_"))
            }),
    );
    ui.form(
        FormSpec::new("tactical_object_contact", "Record incidental object contact")
            .note("Record an actual incidental touch of an object, including an ineligible object. This is not a free spell dismissal."),
    );
}

pub(super) fn melee(
    e: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> Result<PlayResult, String> {
    fn optional<T: std::str::FromStr>(
        f: &BTreeMap<String, String>,
        key: &str,
    ) -> Result<Option<T>, String> {
        f.get(key)
            .filter(|s| !s.is_empty())
            .map(|s| s.parse().map_err(|_| format!("Invalid {key}")))
            .transpose()
    }
    let strike = MeleeStrike {
        target: value(f, "target")?.into(),
        roll: number(f, "attack_roll")?,
        weapon_dice_roll: value(f, "weapon_roll")?
            .parse()
            .map_err(|_| "Invalid weapon dice")?,
        confirmation_roll: optional(f, "confirm_roll")?,
        critical_dice_roll: optional(f, "critical_roll")?,
        spell: DefenseRequest {
            massive_roll: optional(f, "massive_roll")?,
            ..Default::default()
        },
    };
    if f.contains_key("charge") {
        if f.contains_key("opportunity") {
            return Err("A full-round charge is not an opportunity attack".into());
        }
        e.native_charge_attack(
            d,
            &NativeChargeRequest {
                x: value(f, "charge_x")?
                    .parse()
                    .map_err(|_| "Invalid charge X")?,
                y: value(f, "charge_y")?
                    .parse()
                    .map_err(|_| "Invalid charge Y")?,
                full_round_available: f.contains_key("charge_full_round"),
                initial_line_of_sight: f.contains_key("charge_initial_sight"),
                straight_route: f.contains_key("charge_straight"),
                closest_attack_space: f.contains_key("charge_closest"),
                destination_clear: f.contains_key("charge_destination_clear"),
                difficult_terrain: f.contains_key("charge_difficult_terrain"),
                allies_blocking: f.contains_key("charge_allies_blocking"),
                no_other_obstruction: f.contains_key("charge_no_other_obstruction"),
                traversal_checks_resolved: f.contains_key("charge_traversal_resolved"),
                opportunities_resolved: f.contains_key("charge_opportunities_resolved"),
                strike,
            },
        )
    } else if f.contains_key("opportunity") {
        e.melee_opportunity_attack(d, &strike, &opportunity_event(f, &strike.target)?)
    } else {
        e.melee_weapon_attack(d, &strike)
    }
}
