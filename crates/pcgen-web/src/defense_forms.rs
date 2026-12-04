use super::{
    forms::{begin, check, checked, input, number, value},
    ui::escape,
};
use pcgen_core::{class_play::*, magic::Energy};
use pcgen_engine::{class_play::PlayResult, CharacterDraft, Engine};
use std::{collections::BTreeMap, fmt::Write};
fn actors(out: &mut String, d: &CharacterDraft) {
    out.push_str("<label>Target<select name=\"target\">");
    for id in d.class_play.scene.actors.keys() {
        let _ = write!(out, "<option>{}</option>", escape(id));
    }
    out.push_str("</select></label>");
}
pub(super) fn render(out: &mut String, id: &str, d: &CharacterDraft) {
    out.push_str("<section id=\"defenses\"><h2>Damage & defenses</h2><p>Resolve targets of recorded spells, then review their HP. Enter target defenses and protections before resolving damage. Advance ongoing effects individually.</p>");
    if d.class_play.scene.actors.is_empty() {
        out.push_str("<p class=\"empty-state\">Add a scene actor to set up defenses and HP.</p>");
    }
    for target in d.class_play.scene.actors.keys() {
        actor_defenses(out, id, d, target);
    }
    for (target, hp) in &d.class_play.scene.health {
        let _ = write!(
            out,
            "<p><strong>{}</strong>: HP {} / {}; temporary {}; {}</p>",
            escape(target),
            hp.current,
            hp.maximum,
            hp.temporary,
            if d.class_play
                .scene
                .actors
                .get(target)
                .is_some_and(|a| a.dead)
            {
                "dead / destroyed"
            } else if hp.current < 0 {
                if hp.stable {
                    "stable"
                } else {
                    "dying"
                }
            } else if hp.current == 0 {
                "disabled"
            } else {
                "alive"
            }
        );
    }
    if d.class_play.scene.actors.contains_key("self") {
        out.push_str("<details><summary>Environmental endurance check</summary><p>Resolve a listed environmental check using current character bonuses. The hazard determines the difficulty and consequences; this form does not apply damage or advance time.</p>");
        begin(out, id, d.class_play.revision, "environmental_check");
        out.push_str("<label>Situation<select name=situation>");
        for (key, label) in [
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
        ] {
            let _ = write!(out, "<option value={key}>{label}</option>");
        }
        out.push_str("</select></label>");
        input(out, "D20 roll", "die", "", "number");
        input(
            out,
            "Ambient temperature F (optional, ordinary heat/cold only)",
            "ambient_temperature_f",
            "",
            "number",
        );
        checked(
            out,
            "Actual underwater breath-holding exposure (Hold breath only)",
            "submerged_breath",
            false,
        );
        out.push_str("<label>Temperature or underwater exposure recipient<select name=exposure_target><option value=self>Self</option>");
        for target in d
            .class_play
            .scene
            .actors
            .keys()
            .filter(|target| target.as_str() != "self")
        {
            let escaped = escape(target);
            out.push_str(&format!("<option value=\"{escaped}\">{escaped}</option>"));
        }
        out.push_str("</select></label><label>Other recipient's Endurance (if unprotected)<select name=external_endurance><option value=not_present>No Endurance feat</option><option value=already_included>Bonus already included in recorded save</option><option value=add_feat_bonus>Add Endurance feat bonus</option></select></label>");
        input(
            out,
            "Actual exposure/check source and external Endurance evidence, when relevant",
            "exposure_source",
            "",
            "text",
        );
        input(out, "Difficulty", "difficulty", "", "number");
        out.push_str("<button>Resolve environmental check</button></form></details>");
        out.push_str("<details><summary>Sleep in current armor</summary><p>After completing sleep in the currently equipped armor, apply its fatigue consequence. Rest recovery and elapsed time are separate.</p>");
        begin(out, id, d.class_play.revision, "sleep_armor");
        out.push_str("<button>Apply armor sleep consequence</button></form></details>");
        out.push_str("<details><summary>Recover from armor-sleep fatigue</summary><p>Record a completed continuous period of complete rest. This only treats fatigue or exhaustion caused by sleeping in armor; other recovery and elapsed time are separate.</p>");
        begin(out, id, d.class_play.revision, "rest_armor_fatigue");
        input(
            out,
            "Complete rest (seconds)",
            "rest_seconds",
            "28800",
            "number",
        );
        out.push_str("<button>Apply completed rest</button></form></details>");
        out.push_str("<details><summary>Accidental fall onto hard ground</summary><p>For your character only. Enter the actual fall distance and individual d6 results after Slow Fall. Deliberate jumps, water, soft surfaces and Jump/Tumble checks need separate adjudication.</p>");
        begin(out, id, d.class_play.revision, "hard_ground_fall");
        input(out, "Distance fallen (feet)", "fall_feet", "", "number");
        check(
            out,
            "A wall is within arm’s reach throughout the descent",
            "fall_wall",
        );
        input(
            out,
            "Individual damage d6 rolls, separated by spaces (empty if no dice)",
            "fall_dice",
            "",
            "text",
        );
        input(
            out,
            "Massive damage Fortitude d20 (only if damage is at least 50)",
            "fall_massive",
            "",
            "number",
        );
        out.push_str("<button>Resolve fall</button></form></details>");
    }
    out.push_str("<details><summary>Resolve a dying creature’s turn</summary>");
    begin(out, id, d.class_play.revision, "dying_turn");
    actors(out, d);
    input(
        out,
        "Dying turn: stabilization d100 (1-10 succeeds)",
        "percentile",
        "",
        "number",
    );
    out.push_str("<button>Resolve dying turn</button></form></details>");
    for (key, c) in &d.class_play.scene.concentration_checks {
        let _ = write!(out, "<p>{}</p>", escape(&c.fact));
        if c.success.is_none()
            && d.class_play
                .arcane
                .spells
                .get(&c.spell)
                .is_some_and(|s| s.ended.is_none() && s.controller == SpellController::Incantatrix)
        {
            begin(out, id, d.class_play.revision, "damage_concentration");
            let _ = write!(
                out,
                "<input type=hidden name=check value=\"{}\">",
                escape(key)
            );
            input(out, "Concentration d20", "roll", "", "number");
            out.push_str("<button>Resolve concentration</button></form>");
        }
    }
    for (key, c) in d.class_play.scene.cast_effects.iter().rev() {
        let _ = write!(
            out,
            "<details><summary>{} · {} · CL {} / DC {}</summary>",
            escape(key),
            escape(&c.spell),
            c.caster_level,
            c.save_dc
        );
        let _ = write!(
            out,
            "<p>Round {} / {} · {}</p>",
            (c.round + 1).min(c.rounds),
            c.rounds,
            if c.ended { "ended" } else { "active" }
        );
        if c.rounds > 1 && !c.ended {
            if c.recurring_damage {
                out.push_str("<p>Recurring damage can advance only after six actual encounter seconds from the current round's first resolution. An attached recurring ray uses the original target and requires no new attack for later damage; initial-hit critical damage and attack-only riders are not repeated. Current energy immunity/resistance is applied to each tick; zero damage alone does not neutralize the effect.</p>");
                let prefix = format!("{}:", c.round);
                let due = d
                    .class_play
                    .scene
                    .spell_defense_times
                    .get(key)
                    .and_then(|times| {
                        times
                            .iter()
                            .filter(|(event, _)| event.starts_with(&prefix))
                            .map(|(_, seconds)| *seconds)
                            .min()
                    })
                    .and_then(|seconds| seconds.checked_add(6));
                if let Some(due) = due {
                    let _=write!(out,"<p>Next damage round due at encounter second {due}; current second {}.</p>",d.class_play.scene.encounter.seconds);
                } else {
                    out.push_str("<p>The current damage round needs a timestamped resolution before advancement.</p>");
                }
            }
            begin(out, id, d.class_play.revision, "advance_effect");
            let _ = write!(
                out,
                "<input type=hidden name=casting value=\"{}\">",
                escape(key)
            );
            check(out, "End now (neutralized or removed)", "end");
            out.push_str("<button>Advance one effect round / end</button></form>");
        }
        for (target, r) in &c.resolved {
            let _ = write!(
                out,
                "<p><strong>{}</strong>: {}</p>",
                escape(target),
                escape(&r.facts.join(" · "))
            );
        }
        if c.spell.eq_ignore_ascii_case("Magic Missile") && !c.ended {
            if let Some(allocation) = d
                .class_play
                .combat
                .tactics
                .magic_missile_allocations
                .get(key)
            {
                for target in allocation
                    .targets
                    .iter()
                    .collect::<std::collections::BTreeSet<_>>()
                {
                    let bounds = allocation
                        .targets
                        .iter()
                        .zip(&c.damage_packets)
                        .filter(|(id, _)| *id == target)
                        .try_fold((0i64, 0i64), |(low, high), (_, packet)| {
                            Some((low.checked_add(packet.0)?, high.checked_add(packet.1)?))
                        });
                    let _=write!(out,"<p>Allocated missiles to {}: combined damage {}; Shield blocks: {}. Resolve this target once.</p>",escape(target),bounds.map(|(low,high)|format!("{low}–{high}")).unwrap_or_else(||"unavailable".into()),allocation.shielded_targets.contains(target));
                }
            } else {
                let _=write!(out,"<p>Allocate all {} missiles in Tactical actions before resolving defenses or rolling damage. The first missile receives any Warmage Edge bonus.</p>",c.damage_packets.len());
            }
        }
        if c.requires_touch {
            out.push_str("<p>Delivery is controlled by the held charge in Tactical actions. History cannot deliver another touch.</p>");
        } else if !c.ended {
            if let Some(rule) = &c.defense {
                let _ = write!(
                    out,
                    "<p>{:?} / {:?}; SR {}; penetration bonus {:+}; damage range {}</p>",
                    rule.save,
                    rule.on_save,
                    if rule.spell_resistance {
                        "applies"
                    } else {
                        "does not apply"
                    },
                    c.penetration_bonus,
                    c.damage_bounds
                        .map(|(a, b)| format!("{a}–{b}"))
                        .unwrap_or("unavailable".into())
                );
                begin(out, id, d.class_play.revision, "resolve_defenses");
                let _ = write!(
                    out,
                    "<input type=\"hidden\" name=\"casting\" value=\"{}\">",
                    escape(key)
                );
                if c.recurring_damage && c.round > 0 && c.bound_target.is_some() {
                    let target = c.bound_target.as_deref().unwrap_or("");
                    let _=write!(out,"<input type=hidden name=target value=\"{}\"><p>Attached damage recipient: {}. The original caster spends no new action or spell slot for this tick.</p>",escape(target),escape(target));
                } else {
                    actors(out, d);
                }
                input(
                    out,
                    "Caster SR check d20 (when needed)",
                    "sr_roll",
                    "",
                    "number",
                );
                input(
                    out,
                    "Target saving throw d20 (when needed)",
                    "save_roll",
                    "",
                    "number",
                );
                input(
                    out,
                    "Damage roll before defenses (required unless prevented)",
                    "damage",
                    "",
                    "number",
                );
                input(
                    out,
                    "Massive damage Fortitude d20 (50+ damage, DC 15)",
                    "massive",
                    "",
                    "number",
                );
                input(
                    out,
                    "Effect die (d4 or d6, when needed)",
                    "effect",
                    "",
                    "number",
                );
                input(
                    out,
                    "Dimension Hop destination X",
                    "destination_x",
                    "",
                    "number",
                );
                input(
                    out,
                    "Dimension Hop destination Y",
                    "destination_y",
                    "",
                    "number",
                );
                out.push_str("<label>Destination visibility<select name=destination_path><option value=unknown>Unrecorded</option><option value=clear>Visible clear path</option><option value=transparent>Visible through transparent barrier</option></select></label>");
                for effect in d.class_play.combat.combat_state.effects.values() {
                    input(
                        out,
                        &format!(
                            "Dispel {} on {} (CL {}) d20",
                            effect.name, effect.target, effect.caster_level
                        ),
                        &format!("dispel_{}", effect.casting),
                        "",
                        "number",
                    );
                }
                super::forms::invocation_dispel_inputs(out, d, "dispel_");
                check(out, "Effect comes from a trap", "trap");
                check(out, "Target voluntarily waives saving throw", "waive");
                if d.level_in_class("Spellthief") >= 7
                    && !d
                        .spellthief_substitutions
                        .contains(&pcgen_core::spelltheft::SpellthiefSubstitution::Spelleater)
                {
                    check(out, "Attempt Absorb Spell if this save succeeds", "absorb");
                    check(
                        out,
                        "Source is a targeted spell, not an area or effect spell",
                        "absorb_targeted",
                    );
                    check(
                        out,
                        "Original source is arcane (otherwise divine)",
                        "absorb_arcane",
                    );
                    input(
                        out,
                        "Actual source spell level",
                        "absorb_level",
                        "",
                        "number",
                    );
                    input(
                        out,
                        "Absorb Spell class-level-check d20",
                        "absorb_die",
                        "",
                        "number",
                    );
                    out.push_str("<label>Stored spell IDs to lose for capacity, one per line<textarea name=absorb_discard></textarea></label>");
                }
                check(
                    out,
                    "External target lowered SR using its standard action; self requires the native lowering record",
                    "lowered",
                );
                out.push_str("<button>Resolve this event and apply HP</button></form>");
            } else {
                out.push_str(
                    "<p>Unavailable: this spell needs a structured saving throw / SR rule.</p>",
                );
            }
        }
        out.push_str("</details>");
    }
    out.push_str("</section>");
}
pub(super) fn execute(
    e: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> Result<PlayResult, String> {
    let signed = |k: &str| {
        value(f, k)?
            .parse::<i32>()
            .map_err(|_| format!("Enter a numeric {k}"))
    };
    let roll = |k: &str| -> Result<Option<u32>, String> {
        let s = value(f, k)?;
        if s.is_empty() {
            Ok(None)
        } else {
            Ok(Some(s.parse().map_err(|_| format!("Invalid {k}"))?))
        }
    };
    if value(f, "op")? == "environmental_check" {
        let situation =
            serde_json::from_value(serde_json::Value::String(value(f, "situation")?.into()))
                .map_err(|_| "Unknown environmental situation")?;
        if f.contains_key("submerged_breath") {
            if situation != pcgen_core::environment::EnduranceSituation::HoldBreath
                || f.get("ambient_temperature_f")
                    .is_some_and(|value| !value.trim().is_empty())
            {
                return Err("Underwater breath holding uses the Hold breath Constitution check, separately from temperature exposure or suffocation-damage saves".into());
            }
            let endurance = f
                .get("external_endurance")
                .map(|value| {
                    serde_json::from_value(serde_json::Value::String(value.clone()))
                        .map_err(|_| "Invalid external Endurance treatment")
                })
                .transpose()?;
            return e.resolve_submerged_breath_check(
                d,
                f.get("exposure_target")
                    .map(String::as_str)
                    .unwrap_or("self"),
                roll("die")?,
                roll("difficulty")?,
                endurance,
                f.get("exposure_source").map(String::as_str).unwrap_or(""),
            );
        }
        if let Some(temperature) = f
            .get("ambient_temperature_f")
            .filter(|value| !value.trim().is_empty())
        {
            if situation != pcgen_core::environment::EnduranceSituation::HeatOrColdNonlethal {
                return Err("Ambient temperature applies only to ordinary heat/cold exposure, not another environmental check".into());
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
                        .map_err(|_| "Invalid external Endurance treatment")
                })
                .transpose()?;
            return e.resolve_ambient_temperature_exposure_on(
                d,
                target,
                temperature
                    .parse()
                    .map_err(|_| "Invalid ambient Fahrenheit temperature")?,
                roll("die")?,
                roll("difficulty")?,
                endurance,
                f.get("exposure_source").map(String::as_str).unwrap_or(""),
            );
        }
        return e.resolve_actual_environmental_check(
            d,
            &pcgen_core::environment::EnvironmentalCheckRequest {
                situation,
                die: number(f, "die")?,
                difficulty: number(f, "difficulty")?,
            },
            value(f, "exposure_source")?,
        );
    }
    if value(f, "op")? == "rest_armor_fatigue" {
        return e.recover_armor_sleep_fatigue(d, number(f, "rest_seconds")?);
    }
    if value(f, "op")? == "sleep_armor" {
        return e.resolve_sleep_in_current_armor(d);
    }
    if value(f, "op")? == "hard_ground_fall" {
        let dice = value(f, "fall_dice")?
            .split_whitespace()
            .map(|s| {
                s.parse::<u32>()
                    .map_err(|_| "Each fall die must be a number")
            })
            .collect::<Result<Vec<_>, _>>()?;
        return e.resolve_accidental_hard_surface_fall(
            d,
            number(f, "fall_feet")?,
            f.contains_key("fall_wall"),
            &dice,
            roll("fall_massive")?,
        );
    }
    if value(f, "op")? == "damage_concentration" {
        return e.resolve_damage_concentration(d, value(f, "check")?, number(f, "roll")?);
    }
    if value(f, "op")? == "dying_turn" {
        return e.dying_turn(d, value(f, "target")?, number(f, "percentile")?);
    }
    if value(f, "op")? == "advance_effect" {
        return e.advance_damage_effect(d, value(f, "casting")?, f.contains_key("end"));
    }
    if value(f, "op")? == "save_health" {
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
            _ => return Err("Invalid evasion".into()),
        };
        p.armor_blocks_evasion = f.contains_key("armor_blocks");
        p.helpless = f.contains_key("helpless");
        p.bound_or_squeezing = f.contains_key("bound");
        p.spell_immunity = f.contains_key("spell_immunity");
        return e.save_encounter_health(
            d,
            value(f, "target")?,
            HitPoints {
                maximum: i64::from(signed("maximum")?),
                current: i64::from(signed("current")?),
                temporary: i64::from(signed("temporary")?),
                stable: f.contains_key("stable"),
            },
            p,
        );
    }
    if value(f, "op")? == "save_defenses" {
        e.save_spell_defenses(
            d,
            value(f, "target")?,
            SpellDefenses {
                fortitude: signed("fortitude")?,
                reflex: signed("reflex")?,
                will: signed("will")?,
                spell_resistance: number(f, "sr")?,
            },
        )
    } else {
        let damage = value(f, "damage")?;
        e.resolve_spell_defenses(
            d,
            value(f, "casting")?,
            &DefenseRequest {
                absorb: if f.contains_key("absorb") {
                    Some(pcgen_core::spelltheft::AbsorbSpellRequest {
                        spell_level: roll("absorb_level")?
                            .ok_or("Actual absorbed spell level required")?,
                        targeted_not_area: f.contains_key("absorb_targeted"),
                        arcane: f.contains_key("absorb_arcane"),
                        die: roll("absorb_die")?.ok_or("Absorption d20 required")?,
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
                effect_roll: roll("effect")?,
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
                            .map_err(|_| "Invalid dispel roll")
                    })
                    .collect::<Result<_, _>>()?,
                destination: if value(f, "destination_x")?.is_empty()
                    && value(f, "destination_y")?.is_empty()
                {
                    None
                } else {
                    Some((signed("destination_x")?, signed("destination_y")?))
                },
                destination_path: match f.get("destination_path").map(String::as_str) {
                    Some("clear") => Some(TargetPath::Clear),
                    Some("transparent") => Some(TargetPath::TransparentSolid),
                    _ => None,
                },
                target: value(f, "target")?.into(),
                massive_roll: roll("massive")?,
                sr_roll: roll("sr_roll")?,
                save_roll: roll("save_roll")?,
                waive_save: f.contains_key("waive"),
                sr_lowered: f.contains_key("lowered"),
                damage_roll: if damage.is_empty() {
                    None
                } else {
                    Some(damage.parse().map_err(|_| "Invalid damage")?)
                },
            },
        )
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

fn actor_defenses(out: &mut String, id: &str, d: &CharacterDraft, target: &str) {
    let _ = write!(
        out,
        r#"<details><summary>{} · HP &amp; defenses</summary>"#,
        escape(target)
    );
    let def = d.class_play.scene.defenses.get(target);
    begin(out, id, d.class_play.revision, "save_defenses");
    let _ = write!(
        out,
        r#"<input type="hidden" name="target" value="{}"><h3>Saving throws &amp; spell resistance</h3>"#,
        escape(target)
    );
    for (label, key, v) in [
        (
            "Fortitude total",
            "fortitude",
            def.map(|d| i64::from(d.fortitude)),
        ),
        ("Reflex total", "reflex", def.map(|d| i64::from(d.reflex))),
        ("Will total", "will", def.map(|d| i64::from(d.will))),
        (
            "Spell resistance (0 = none)",
            "sr",
            def.map(|d| i64::from(d.spell_resistance)),
        ),
    ] {
        input(
            out,
            label,
            key,
            &v.map(|n| n.to_string()).unwrap_or_default(),
            "number",
        );
    }
    out.push_str("<button>Save target defenses</button></form>");
    begin(out, id, d.class_play.revision, "save_health");
    let _ = write!(
        out,
        r#"<input type="hidden" name="target" value="{}"><h3>HP &amp; protections</h3><p>Saved values are filled in below. For energy resistance, use the highest applicable value. A blank HP field means it has not been recorded.</p>"#,
        escape(target)
    );
    let hp = d.class_play.scene.health.get(target);
    for (label, key, v) in [
        ("Maximum HP", "maximum", hp.map(|h| h.maximum)),
        ("Current HP", "current", hp.map(|h| h.current)),
        ("Temporary HP", "temporary", hp.map(|h| h.temporary)),
    ] {
        input(
            out,
            label,
            key,
            &v.map(|n| n.to_string()).unwrap_or_default(),
            "number",
        );
    }
    checked(
        out,
        "Stable at negative HP",
        "stable",
        hp.is_some_and(|h| h.stable),
    );
    let p = d.class_play.scene.protections.get(target);
    for (key, energy) in energies() {
        let n = p
            .and_then(|p| p.resistance.get(&energy))
            .copied()
            .unwrap_or(0);
        input(
            out,
            &format!("{key} resistance (0 = none)"),
            key,
            &n.to_string(),
            "number",
        );
        checked(
            out,
            &format!("Immune to {key}"),
            &format!("immune_{key}"),
            p.is_some_and(|p| p.immunity.contains(&energy)),
        );
    }
    out.push_str(r#"<label>Evasion<select name="evade">"#);
    for (key, label, e) in [
        ("none", "None", Evasion::None),
        ("evasion", "Evasion", Evasion::Evasion),
        ("improved", "Improved evasion", Evasion::Improved),
    ] {
        let _ = write!(
            out,
            r#"<option value="{}" {}>{}</option>"#,
            key,
            if p.map(|p| p.evasion).unwrap_or(Evasion::None) == e {
                "selected"
            } else {
                ""
            },
            label
        );
    }
    out.push_str("</select></label>");
    checked(
        out,
        "Worn armor blocks this evasion ability",
        "armor_blocks",
        p.is_some_and(|p| p.armor_blocks_evasion),
    );
    checked(out, "Helpless", "helpless", p.is_some_and(|p| p.helpless));
    checked(
        out,
        "Bound or squeezing",
        "bound",
        p.is_some_and(|p| p.bound_or_squeezing),
    );
    checked(
        out,
        "Spell immunity (SR-based)",
        "spell_immunity",
        p.is_some_and(|p| p.spell_immunity),
    );
    out.push_str("<button>Record encounter HP and protections</button></form></details>");
}
