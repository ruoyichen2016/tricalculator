use super::{
    form_spec::{
        FieldBuilder, FieldDef as F, FormCtx, FormSpec, SelectOption, StatusList,
        VISIBILITY_OPTIONS,
    },
    forms::{number, value, FormError, FormResult},
};
use pcgen_core::{class_play::*, magic::Energy};
use pcgen_engine::{class_play::PlayResult, CharacterDraft, Engine};
use std::collections::BTreeMap;

const ENV_SITUATIONS: &[(&str, &str)] = &[
    ("swimming_nonlethal", "Swim to resist nonlethal damage"),
    ("continue_running", "Continue running"),
    (
        "forced_march_nonlethal",
        "Forced march: avoid nonlethal damage",
    ),
    ("hold_breath", "Hold breath"),
    (
        "starvation_or_thirst_nonlethal",
        "Starvation or thirst: avoid nonlethal damage",
    ),
    (
        "heat_or_cold_nonlethal",
        "Heat or cold: avoid nonlethal damage",
    ),
    ("suffocation_damage", "Resist suffocation damage"),
];
const ENDURANCE_OPTIONS: &[(&str, &str)] = &[
    ("not_present", "No Endurance feat"),
    (
        "already_included",
        "Bonus already included in recorded save",
    ),
    ("add_feat_bonus", "Add Endurance feat bonus"),
];
const EVASION_OPTIONS: &[(&str, &str)] = &[
    ("none", "None"),
    ("evasion", "Evasion"),
    ("improved", "Improved evasion"),
];

pub(super) fn render(out: &mut String, id: &str, d: &CharacterDraft) {
    let mut ui = FormCtx::new(out, id, d.class_play.revision);
    ui.section(
        "defenses",
        "Damage & defenses",
        "Resolve targets of recorded spells, then review their HP. Enter target defenses and protections before resolving damage. Advance ongoing effects individually.",
        |ui| {
            if d.class_play.scene.actors.is_empty() {
                ui.empty("Add a scene actor to set up defenses and HP.");
            }
            for target in d.class_play.scene.actors.keys() {
                actor_defenses(ui, d, target);
            }
            let mut health = StatusList::new();
            for (target, hp) in &d.class_play.scene.health {
                let status = if d.class_play.scene.actors.get(target).is_some_and(|a| a.dead) {
                    "dead / destroyed"
                } else if hp.current < 0 {
                    if hp.stable { "stable" } else { "dying" }
                } else if hp.current == 0 {
                    "disabled"
                } else {
                    "alive"
                };
                health.push_labeled(
                    target,
                    format!("HP {} / {}; temporary {}; {status}", hp.current, hp.maximum, hp.temporary),
                );
            }
            health.render_paragraphs(ui.out);
            if d.class_play.scene.actors.contains_key("self") {
                render_self_environment(ui, d);
            }
            ui.details_form(
                "Resolve a dying creature’s turn",
                "",
                FormSpec::new("dying_turn", "Resolve dying turn")
                    .select_values("Target", "target", d.class_play.scene.actors.keys(), None)
                    .number("Dying turn: stabilization d100 (1-10 succeeds)", "percentile", ""),
            );
            for (key, c) in &d.class_play.scene.concentration_checks {
                ui.p(&c.fact);
                if c.success.is_none()
                    && d.class_play
                        .arcane
                        .spells
                        .get(&c.spell)
                        .is_some_and(|s| s.ended.is_none() && s.controller == SpellController::Incantatrix)
                {
                    ui.form(
                        FormSpec::new("damage_concentration", "Resolve concentration")
                            .hidden("check", key)
                            .number("Concentration d20", "roll", ""),
                    );
                }
            }
            for (key, c) in d.class_play.scene.cast_effects.iter().rev() {
                render_cast_effect(ui, d, key, c);
            }
        },
    );
}

fn render_self_environment(ui: &mut FormCtx, d: &CharacterDraft) {
    let exposure_targets = std::iter::once(SelectOption::new("self", "Self")).chain(
        d.class_play
            .scene
            .actors
            .keys()
            .filter(|t| t.as_str() != "self")
            .map(SelectOption::same),
    );
    ui.details_form(
        "Environmental endurance check",
        "Resolve a listed environmental check using current character bonuses. The hazard determines the difficulty and consequences; this form does not apply damage or advance time.",
        FormSpec::new("environmental_check", "Resolve environmental check")
            .defs(&[
                F::Sel("Situation", "situation", ENV_SITUATIONS),
                F::Num("D20 roll", "die"),
                F::Num("Ambient temperature F (optional, ordinary heat/cold only)", "ambient_temperature_f"),
                F::Check("Actual underwater breath-holding exposure (Hold breath only)", "submerged_breath"),
            ])
            .select("Temperature or underwater exposure recipient", "exposure_target", exposure_targets)
            .defs(&[
                F::Sel("Other recipient's Endurance (if unprotected)", "external_endurance", ENDURANCE_OPTIONS),
                F::Text("Actual exposure/check source and external Endurance evidence, when relevant", "exposure_source"),
                F::Num("Difficulty", "difficulty"),
            ]),
    );
    ui.details_form(
        "Sleep in current armor",
        "After completing sleep in the currently equipped armor, apply its fatigue consequence. Rest recovery and elapsed time are separate.",
        FormSpec::new("sleep_armor", "Apply armor sleep consequence"),
    );
    ui.details_form(
        "Recover from armor-sleep fatigue",
        "Record a completed continuous period of complete rest. This only treats fatigue or exhaustion caused by sleeping in armor; other recovery and elapsed time are separate.",
        FormSpec::new("rest_armor_fatigue", "Apply completed rest")
            .number("Complete rest (seconds)", "rest_seconds", "28800"),
    );
    ui.details_form(
        "Accidental fall onto hard ground",
        "For your character only. Enter the actual fall distance and individual d6 results after Slow Fall. Deliberate jumps, water, soft surfaces and Jump/Tumble checks need separate adjudication.",
        FormSpec::new("hard_ground_fall", "Resolve fall").defs(&[
            F::Num("Distance fallen (feet)", "fall_feet"),
            F::Check("A wall is within arm’s reach throughout the descent", "fall_wall"),
            F::Text("Individual damage d6 rolls, separated by spaces (empty if no dice)", "fall_dice"),
            F::Num("Massive damage Fortitude d20 (only if damage is at least 50)", "fall_massive"),
        ]),
    );
}

fn render_cast_effect(ui: &mut FormCtx, d: &CharacterDraft, key: &str, c: &CastEffect) {
    ui.details(format!("{key} · {} · CL {} / DC {}", c.spell, c.caster_level, c.save_dc), |ui| {
        ui.p(format!(
            "Round {} / {} · {}",
            (c.round + 1).min(c.rounds),
            c.rounds,
            if c.ended { "ended" } else { "active" }
        ));
        if c.rounds > 1 && !c.ended {
            if c.recurring_damage {
                ui.p("Recurring damage can advance only after six actual encounter seconds from the current round's first resolution. An attached recurring ray uses the original target and requires no new attack for later damage; initial-hit critical damage and attack-only riders are not repeated. Current energy immunity/resistance is applied to each tick; zero damage alone does not neutralize the effect.");
                let prefix = format!("{}:", c.round);
                let due = d
                    .encounter_ledger
                    .spell_defense_times_for(key)
                    .into_iter()
                    .filter(|(e, _)| e.starts_with(&prefix))
                    .map(|(_, s)| s)
                    .min()
                    .and_then(|s| s.checked_add(6));
                if let Some(due) = due {
                    ui.p(format!("Next damage round due at encounter second {due}; current second {}.", d.class_play.scene.encounter.seconds));
                } else {
                    ui.p("The current damage round needs a timestamped resolution before advancement.");
                }
            }
            ui.form(
                FormSpec::new("advance_effect", "Advance one effect round / end")
                    .hidden("casting", key)
                    .check("End now (neutralized or removed)", "end"),
            );
        }
        let mut resolved = StatusList::new();
        for (target, r) in &c.resolved {
            resolved.push_labeled(target, r.facts.join(" · "));
        }
        resolved.render_paragraphs(ui.out);
        if c.spell.eq_ignore_ascii_case("Magic Missile") && !c.ended {
            if let Some(allocation) = d.class_play.combat.tactics.magic_missile_allocations.get(key) {
                for target in allocation.targets.iter().collect::<std::collections::BTreeSet<_>>() {
                    let bounds = allocation.targets.iter().zip(&c.damage_packets).filter(|(id, _)| *id == target).try_fold(
                        (0i64, 0i64),
                        |(lo, hi), (_, p)| Some((lo.checked_add(p.0)?, hi.checked_add(p.1)?)),
                    );
                    ui.p(format!(
                        "Allocated missiles to {target}: combined damage {}; Shield blocks: {}. Resolve this target once.",
                        bounds.map(|(lo, hi)| format!("{lo}–{hi}")).unwrap_or_else(|| "unavailable".into()),
                        allocation.shielded_targets.contains(target)
                    ));
                }
            } else {
                ui.p(format!(
                    "Allocate all {} missiles in Tactical actions before resolving defenses or rolling damage. The first missile receives any Warmage Edge bonus.",
                    c.damage_packets.len()
                ));
            }
        }
        if c.requires_touch {
            ui.p("Delivery is controlled by the held charge in Tactical actions. History cannot deliver another touch.");
        } else if !c.ended {
            let Some(rule) = &c.defense else {
                ui.p("Unavailable: this spell needs a structured saving throw / SR rule.");
                return;
            };
            ui.p(format!(
                "{:?} / {:?}; SR {}; penetration bonus {:+}; damage range {}",
                rule.save,
                rule.on_save,
                if rule.spell_resistance { "applies" } else { "does not apply" },
                c.penetration_bonus,
                c.damage_bounds.map(|(a, b)| format!("{a}–{b}")).unwrap_or_else(|| "unavailable".into())
            ));
            let bound = c.recurring_damage && c.round > 0 && c.bound_target.is_some();
            let can_absorb = d.level_in_class("Spellthief") >= 7
                && !d.spellthief_substitutions.contains(&pcgen_core::spelltheft::SpellthiefSubstitution::Spelleater);
            ui.form(
                FormSpec::new("resolve_defenses", "Resolve this event and apply HP")
                    .hidden("casting", key)
                    .when(bound, |f| {
                        let t = c.bound_target.as_deref().unwrap_or("");
                        f.hidden("target", t).paragraph(format!(
                            "Attached damage recipient: {t}. The original caster spends no new action or spell slot for this tick."
                        ))
                    })
                    .when(!bound, |f| f.select_values("Target", "target", d.class_play.scene.actors.keys(), None))
                    .defs(&[
                        F::Num("Caster SR check d20 (when needed)", "sr_roll"),
                        F::Num("Target saving throw d20 (when needed)", "save_roll"),
                        F::Num("Damage roll before defenses (required unless prevented)", "damage"),
                        F::Num("Massive damage Fortitude d20 (50+ damage, DC 15)", "massive"),
                        F::Num("Effect die (d4 or d6, when needed)", "effect"),
                        F::Num("Dimension Hop destination X", "destination_x"),
                        F::Num("Dimension Hop destination Y", "destination_y"),
                        F::Sel("Destination visibility", "destination_path", VISIBILITY_OPTIONS),
                    ])
                    .for_each(d.class_play.combat.combat_state.effects.values(), |f, fx| {
                        f.number(format!("Dispel {} on {} (CL {}) d20", fx.name, fx.target, fx.caster_level), format!("dispel_{}", fx.casting), "")
                    })
                    .custom(|buf| super::forms::invocation_dispel_inputs(buf, d, "dispel_"))
                    .defs(&[
                        F::Check("Effect comes from a trap", "trap"),
                        F::Check("Target voluntarily waives saving throw", "waive"),
                    ])
                    .when(can_absorb, |f| {
                        f.defs(&[
                            F::Check("Attempt Absorb Spell if this save succeeds", "absorb"),
                            F::Check("Source is a targeted spell, not an area or effect spell", "absorb_targeted"),
                            F::Check("Original source is arcane (otherwise divine)", "absorb_arcane"),
                            F::Num("Actual source spell level", "absorb_level"),
                            F::Num("Absorb Spell class-level-check d20", "absorb_die"),
                            F::Area("Stored spell IDs to lose for capacity, one per line", "absorb_discard"),
                        ])
                    })
                    .check("External target lowered SR using its standard action; self requires the native lowering record", "lowered"),
            );
        }
    });
}

fn parse_signed(f: &BTreeMap<String, String>, k: &str) -> FormResult<i32> {
    value(f, k)?
        .parse::<i32>()
        .map_err(|_| FormError::invalid_field(format!("Enter a numeric {k}")))
}

fn parse_optional_roll(f: &BTreeMap<String, String>, k: &str) -> FormResult<Option<u32>> {
    let s = value(f, k)?;
    if s.is_empty() {
        Ok(None)
    } else {
        Ok(Some(s.parse().map_err(|_| {
            FormError::invalid_field(format!("Invalid {k}"))
        })?))
    }
}

fn execute_environmental_check(
    e: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> FormResult<PlayResult> {
    let situation =
        serde_json::from_value(serde_json::Value::String(value(f, "situation")?.into()))
            .map_err(|_| FormError::invalid_field("Unknown environmental situation"))?;
    if f.contains_key("submerged_breath") {
        if situation != pcgen_core::environment::EnduranceSituation::HoldBreath
            || f.get("ambient_temperature_f")
                .is_some_and(|value| !value.trim().is_empty())
        {
            return Err(FormError::invalid_field("Underwater breath holding uses the Hold breath Constitution check, separately from temperature exposure or suffocation-damage saves"));
        }
        let endurance = f
            .get("external_endurance")
            .map(|value| {
                serde_json::from_value(serde_json::Value::String(value.clone()))
                    .map_err(|_| FormError::invalid_field("Invalid external Endurance treatment"))
            })
            .transpose()?;
        return Ok(e.resolve_submerged_breath_check(
            d,
            f.get("exposure_target")
                .map(String::as_str)
                .unwrap_or("self"),
            parse_optional_roll(f, "die")?,
            parse_optional_roll(f, "difficulty")?,
            endurance,
            f.get("exposure_source").map(String::as_str).unwrap_or(""),
        )?);
    }
    if let Some(temperature) = f
        .get("ambient_temperature_f")
        .filter(|value| !value.trim().is_empty())
    {
        if situation != pcgen_core::environment::EnduranceSituation::HeatOrColdNonlethal {
            return Err(FormError::invalid_field("Ambient temperature applies only to ordinary heat/cold exposure, not another environmental check"));
        }
        let target = f
            .get("exposure_target")
            .map(String::as_str)
            .unwrap_or("self");
        let endurance = f
            .get("external_endurance")
            .filter(|value| !value.is_empty())
            .map(|value| {
                serde_json::from_value(serde_json::Value::String(value.clone()))
                    .map_err(|_| FormError::invalid_field("Invalid external Endurance treatment"))
            })
            .transpose()?;
        return Ok(e.resolve_ambient_temperature_exposure_on(
            d,
            pcgen_engine::environment::AmbientTemperatureExposure {
                target,
                temperature_fahrenheit: temperature.parse().map_err(|_| {
                    FormError::invalid_field("Invalid ambient Fahrenheit temperature")
                })?,
                die: parse_optional_roll(f, "die")?,
                difficulty: parse_optional_roll(f, "difficulty")?,
                endurance,
                source: f.get("exposure_source").map(String::as_str).unwrap_or(""),
            },
        )?);
    }
    Ok(e.resolve_actual_environmental_check(
        d,
        &pcgen_core::environment::EnvironmentalCheckRequest {
            situation,
            die: number(f, "die")?,
            difficulty: number(f, "difficulty")?,
        },
        value(f, "exposure_source")?,
    )?)
}

fn execute_save_health(
    e: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> FormResult<PlayResult> {
    let mut p = Protections::default();
    for (key, energy) in energies() {
        p.resistance.insert(energy, number(f, key)?);
        if f.contains_key(&format!("immune_{key}")) {
            p.immunity.push(energy);
        }
    }
    p.evasion = match value(f, "evade")? {
        "none" => Evasion::None,
        "evasion" => Evasion::Evasion,
        "improved" => Evasion::Improved,
        _ => return Err(FormError::invalid_field("Invalid evasion")),
    };
    p.armor_blocks_evasion = f.contains_key("armor_blocks");
    p.helpless = f.contains_key("helpless");
    p.bound_or_squeezing = f.contains_key("bound");
    p.spell_immunity = f.contains_key("spell_immunity");
    Ok(e.save_encounter_health(
        d,
        value(f, "target")?,
        HitPoints {
            maximum: i64::from(parse_signed(f, "maximum")?),
            current: i64::from(parse_signed(f, "current")?),
            temporary: i64::from(parse_signed(f, "temporary")?),
            stable: f.contains_key("stable"),
        },
        p,
    )?)
}

fn execute_resolve_spell_defenses(
    e: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> FormResult<PlayResult> {
    let damage = value(f, "damage")?;
    Ok(e.resolve_spell_defenses(
        d,
        value(f, "casting")?,
        &DefenseRequest {
            absorb: if f.contains_key("absorb") {
                Some(pcgen_core::spelltheft::AbsorbSpellRequest {
                    spell_level: parse_optional_roll(f, "absorb_level")?.ok_or_else(|| {
                        FormError::invalid_field("Actual absorbed spell level required")
                    })?,
                    targeted_not_area: f.contains_key("absorb_targeted"),
                    arcane: f.contains_key("absorb_arcane"),
                    die: parse_optional_roll(f, "absorb_die")?
                        .ok_or_else(|| FormError::invalid_field("Absorption d20 required"))?,
                    discard: f
                        .get("absorb_discard")
                        .map(String::as_str)
                        .unwrap_or("")
                        .lines()
                        .map(str::trim)
                        .filter(|id| !id.is_empty())
                        .map(str::to_owned)
                        .collect(),
                })
            } else {
                None
            },
            trap: f.contains_key("trap"),
            effect_roll: parse_optional_roll(f, "effect")?,
            dispel_rolls: f
                .iter()
                .filter_map(|(k, v)| {
                    k.strip_prefix("dispel_")
                        .filter(|_| !v.is_empty())
                        .map(|id| (id.to_owned(), v))
                })
                .map(|(id, v)| {
                    v.parse()
                        .map(|n| (id, n))
                        .map_err(|_| FormError::invalid_field("Invalid dispel roll"))
                })
                .collect::<FormResult<_>>()?,
            destination: if value(f, "destination_x")?.is_empty()
                && value(f, "destination_y")?.is_empty()
            {
                None
            } else {
                Some((
                    parse_signed(f, "destination_x")?,
                    parse_signed(f, "destination_y")?,
                ))
            },
            destination_path: match f.get("destination_path").map(String::as_str) {
                Some("clear") => Some(TargetPath::Clear),
                Some("transparent") => Some(TargetPath::TransparentSolid),
                _ => None,
            },
            target: value(f, "target")?.into(),
            massive_roll: parse_optional_roll(f, "massive")?,
            sr_roll: parse_optional_roll(f, "sr_roll")?,
            save_roll: parse_optional_roll(f, "save_roll")?,
            waive_save: f.contains_key("waive"),
            sr_lowered: f.contains_key("lowered"),
            damage_roll: if damage.is_empty() {
                None
            } else {
                Some(
                    damage
                        .parse()
                        .map_err(|_| FormError::invalid_field("Invalid damage"))?,
                )
            },
        },
    )?)
}

pub(super) fn execute(
    e: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> FormResult<PlayResult> {
    match value(f, "op")? {
        "environmental_check" => execute_environmental_check(e, d, f),
        "rest_armor_fatigue" => Ok(e.recover_armor_sleep_fatigue(d, number(f, "rest_seconds")?)?),
        "sleep_armor" => Ok(e.resolve_sleep_in_current_armor(d)?),
        "hard_ground_fall" => {
            let dice = value(f, "fall_dice")?
                .split_whitespace()
                .map(|s| {
                    s.parse::<u32>()
                        .map_err(|_| FormError::invalid_field("Each fall die must be a number"))
                })
                .collect::<FormResult<Vec<_>>>()?;
            Ok(e.resolve_accidental_hard_surface_fall(
                d,
                number(f, "fall_feet")?,
                f.contains_key("fall_wall"),
                &dice,
                parse_optional_roll(f, "fall_massive")?,
            )?)
        }
        "damage_concentration" => {
            Ok(e.resolve_damage_concentration(d, value(f, "check")?, number(f, "roll")?)?)
        }
        "dying_turn" => Ok(e.dying_turn(d, value(f, "target")?, number(f, "percentile")?)?),
        "advance_effect" => {
            Ok(e.advance_damage_effect(d, value(f, "casting")?, f.contains_key("end"))?)
        }
        "save_health" => execute_save_health(e, d, f),
        "save_defenses" => Ok(e.save_spell_defenses(
            d,
            value(f, "target")?,
            SpellDefenses {
                fortitude: parse_signed(f, "fortitude")?,
                reflex: parse_signed(f, "reflex")?,
                will: parse_signed(f, "will")?,
                spell_resistance: number(f, "sr")?,
            },
        )?),
        _ => execute_resolve_spell_defenses(e, d, f),
    }
}

fn energies() -> [(&'static str, Energy); 5] {
    [
        ("acid", Energy::Acid),
        ("cold", Energy::Cold),
        ("electricity", Energy::Electricity),
        ("fire", Energy::Fire),
        ("sonic", Energy::Sonic),
    ]
}

fn actor_defenses(ui: &mut FormCtx, d: &CharacterDraft, target: &str) {
    ui.details(format!("{target} · HP & defenses"), |ui| {
        let def = d.class_play.scene.defenses.get(target);
        ui.form(
            FormSpec::new("save_defenses", "Save target defenses")
                .hidden("target", target)
                .heading("Saving throws & spell resistance")
                .for_each(
                    [
                        ("Fortitude total", "fortitude", def.map(|d| i64::from(d.fortitude))),
                        ("Reflex total", "reflex", def.map(|d| i64::from(d.reflex))),
                        ("Will total", "will", def.map(|d| i64::from(d.will))),
                        ("Spell resistance (0 = none)", "sr", def.map(|d| i64::from(d.spell_resistance))),
                    ],
                    |f, (l, k, v)| f.number(l, k, v.map(|n| n.to_string()).unwrap_or_default()),
                ),
        );
        let hp = d.class_play.scene.health.get(target);
        let p = d.class_play.scene.protections.get(target);
        let evade = match p.map(|p| p.evasion).unwrap_or(Evasion::None) {
            Evasion::None => "none",
            Evasion::Evasion => "evasion",
            Evasion::Improved => "improved",
        };
        ui.form(
            FormSpec::new("save_health", "Record encounter HP and protections")
                .hidden("target", target)
                .heading("HP & protections")
                .note("Saved values are filled in below. For energy resistance, use the highest applicable value. A blank HP field means it has not been recorded.")
                .for_each(
                    [
                        ("Maximum HP", "maximum", hp.map(|h| h.maximum)),
                        ("Current HP", "current", hp.map(|h| h.current)),
                        ("Temporary HP", "temporary", hp.map(|h| h.temporary)),
                    ],
                    |f, (l, k, v)| f.number(l, k, v.map(|n| n.to_string()).unwrap_or_default()),
                )
                .checked("Stable at negative HP", "stable", hp.is_some_and(|h| h.stable))
                .for_each(energies(), |f, (key, energy)| {
                    let n = p.and_then(|p| p.resistance.get(&energy)).copied().unwrap_or(0);
                    f.number(format!("{key} resistance (0 = none)"), key, n.to_string()).checked(
                        format!("Immune to {key}"),
                        format!("immune_{key}"),
                        p.is_some_and(|p| p.immunity.contains(&energy)),
                    )
                })
                .defs(&[
                    F::SelAt("Evasion", "evade", EVASION_OPTIONS, Some(evade)),
                    F::CheckVal("Worn armor blocks this evasion ability", "armor_blocks", p.is_some_and(|p| p.armor_blocks_evasion)),
                    F::CheckVal("Helpless", "helpless", p.is_some_and(|p| p.helpless)),
                    F::CheckVal("Bound or squeezing", "bound", p.is_some_and(|p| p.bound_or_squeezing)),
                    F::CheckVal("Spell immunity (SR-based)", "spell_immunity", p.is_some_and(|p| p.spell_immunity)),
                ]),
        );
    });
}
