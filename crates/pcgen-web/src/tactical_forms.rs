//! Ordinary forms for tactical facts and channeling; no browser-side rule arithmetic.
use super::{
    forms::{begin, checked, input, number, value},
    ui::escape,
};
use pcgen_core::{
    class_play::{DefenseRequest, TargetPath},
    magic::*,
    tactics::*,
};
use pcgen_engine::{class_play::PlayResult, CharacterDraft, Engine};
use std::{collections::BTreeMap, fmt::Write};
fn opportunity_defenses(out: &mut String) {
    checked(
        out,
        "Opponent has cover relative to this attacker",
        "opportunity_cover",
        false,
    );
    checked(
        out,
        "Opponent has total concealment",
        "opportunity_concealment",
        false,
    );
    out.push_str("<label>Movement protection<select name=movement_protection><option value=none>None</option><option value=five_foot_step>Legal five-foot step</option><option value=visible_attacker_withdraw_start>Withdrawal starting square; attacker visible to mover</option><option value=successful_tumble>Successful Tumble against this attacker</option></select></label>");
}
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
fn target_select(out: &mut String, d: &CharacterDraft, name: &str, blank: bool) {
    let _ = write!(out, "<label>Target<select name={name}>");
    if blank {
        out.push_str("<option value=''>No attack</option>");
    }
    for id in d
        .class_play
        .scene
        .actors
        .keys()
        .filter(|id| id.as_str() != "self")
    {
        let _ = write!(out, "<option>{}</option>", escape(id));
    }
    out.push_str("</select></label>");
}
pub(super) fn render(out: &mut String, id: &str, d: &CharacterDraft, e: &Engine) {
    out.push_str("<details><summary>Ordinary melee attack</summary><p>Uses the saved weapon setup and target defenses. A declared smite for this target is consumed by this attack.</p>");
    begin(out, id, d.class_play.revision, "melee_weapon_attack");
    target_select(out, d, "target", false);
    out.push_str("<label><input type=checkbox name=opportunity>This is an actual provoked opportunity attack</label>");
    input(
        out,
        "Provoking event ID (opportunity only)",
        "opportunity_id",
        "",
        "text",
    );
    out.push_str("<label><input type=checkbox name=opportunity_movement>Provocation is movement out of threatened squares</label>");
    opportunity_defenses(out);
    for (label, name) in [
        ("Attack d20", "attack_roll"),
        ("Weapon dice total", "weapon_roll"),
        ("Critical confirmation d20 (if threatened)", "confirm_roll"),
        ("Full critical dice total (if confirmed)", "critical_roll"),
        ("Massive damage Fortitude d20 (if required)", "massive_roll"),
    ] {
        input(out, label, name, "", "number");
    }
    out.push_str("<details><summary>Optional full-round land charge</summary>");
    checked(out, "Resolve this attack as a charge", "charge", false);
    input(out, "Charge destination grid X", "charge_x", "", "number");
    input(out, "Charge destination grid Y", "charge_y", "", "number");
    for (label, key) in [
        (
            "A full round is available and no five-foot step was taken",
            "charge_full_round",
        ),
        (
            "Line of sight to this opponent existed at the start of this turn",
            "charge_initial_sight",
        ),
        (
            "The route goes directly toward the opponent",
            "charge_straight",
        ),
        (
            "Destination is the closest space from which this weapon can attack",
            "charge_closest",
        ),
        (
            "That closest destination is unoccupied and clear",
            "charge_destination_clear",
        ),
        (
            "No other obstruction prevents the charge",
            "charge_no_other_obstruction",
        ),
        (
            "All required traversal checks and their consequences were resolved successfully",
            "charge_traversal_resolved",
        ),
        (
            "Movement opportunities/readied attacks were resolved or absent",
            "charge_opportunities_resolved",
        ),
    ] {
        checked(out, label, key, false);
    }
    checked(
        out,
        "Difficult terrain requires Acrobatic Charge",
        "charge_difficult_terrain",
        false,
    );
    checked(
        out,
        "Blocking allies require Acrobatic Charge",
        "charge_allies_blocking",
        false,
    );
    out.push_str("</details><button>Resolve melee attack</button></form></details>");

    if d.class_play.combat.tactics.channel.is_none()
        && !d
            .class_levels()
            .iter()
            .any(|c| ["Knight", "Duskblade"].contains(&c.class_id.as_str()))
    {
        return;
    }
    for target in d.class_play.scene.actors.keys() {
        let _ = write!(
            out,
            "<details><summary>{}: tactical facts</summary>",
            escape(target)
        );
        begin(out, id, d.class_play.revision, "tactical_facts");
        let _ = write!(
            out,
            "<input type=hidden name=target value=\"{}\">",
            escape(target)
        );
        let f = d.class_play.combat.tactics.actors.get(target);
        input(
            out,
            "Normal Armor Class",
            "ac",
            &f.map(|f| f.armor_class.to_string()).unwrap_or_default(),
            "number",
        );
        input(
            out,
            "Challenge rating",
            "cr",
            &f.map(|f| f.challenge_rating.to_string())
                .unwrap_or_default(),
            "number",
        );
        checked(
            out,
            "Has a language",
            "language",
            f.is_some_and(|f| f.language),
        );
        checked(
            out,
            "Can hear the knight",
            "hears",
            f.is_some_and(|f| f.hears),
        );
        checked(
            out,
            "Has fled the encounter",
            "fled",
            f.is_some_and(|f| f.fled),
        );
        out.push_str("<button>Save tactical facts</button></form></details>");
    }
    if d.class_levels().iter().any(|c| c.class_id == "Knight") {
        if let Some(c) = &d.class_play.combat.tactics.fighting {
            let _=write!(out,"<p>Fighting Challenge against {}: +{} morale to attacks and damage; +{} morale to Will; expires at {} seconds.</p>",escape(&c.target),c.bonus,c.bonus,c.expires);
        }
        for (target, until) in &d.class_play.combat.tactics.mettle {
            let _ = write!(
                out,
                "<p>{}: Test of Mettle until {until} seconds.</p>",
                escape(target)
            );
        }
        begin(out, id, d.class_play.revision, "tactical_attack_event");
        out.push_str("<label>Attacker<select name=attacker>");
        for id in d.class_play.scene.actors.keys() {
            let _ = write!(out, "<option>{}</option>", escape(id));
        }
        out.push_str("</select></label><label>Attacked actor<select name=target>");
        for id in d.class_play.scene.actors.keys() {
            let _ = write!(out, "<option>{}</option>", escape(id));
        }
        out.push_str("</select></label><p>Record even a missed attack. When the knight has fallen to 0 HP or less, record the attack after updating HP to apply the challenge defeat rules.</p><button>Record challenge attack event</button></form>");
    }
    render_held_touch(out, id, d);
    if e.class_feature_values(d).is_ok_and(|fs| {
        fs.iter()
            .any(|f| f.class_id == "Duskblade" && f.name == "Arcane Channeling")
    }) {
        begin(out, id, d.class_play.revision, "tactical_channel");
        out.push_str("<label>Known touch spell<select name=spell>");
        if let Ok(spells) = e.spell_catalog(d, "Duskblade") {
            for s in spells.into_iter().filter(|s| s.known) {
                if e.pack()
                    .spells
                    .values()
                    .any(|p| p.name == s.spell && p.profile.range == SpellRange::Touch)
                {
                    let _ = write!(out, "<option>{}</option>", escape(&s.spell));
                }
            }
        }
        out.push_str("</select></label>");
        input(
            out,
            "Provoking event ID (opportunity only)",
            "opportunity_id",
            "",
            "text",
        );
        out.push_str("<label><input type=checkbox name=opportunity_movement>Provocation is movement out of threatened squares</label>");
        opportunity_defenses(out);
        out.push_str("<label>Channel action<select name=channel_action>");
        if d.class_play
            .combat
            .tactics
            .channel
            .as_ref()
            .is_some_and(|c| c.mode != ChargeMode::Touch)
        {
            out.push_str("<option value=resume selected>Continue saved weapon delivery</option><option value=opportunity>Resolve a provoked opportunity attack</option>");
        }
        out.push_str("<option value=standard>Cast new standard channel</option>");
        if e.class_feature_values(d).is_ok_and(|fs| {
            fs.iter()
                .any(|f| f.name == "Arcane Channeling" && f.values.get("full_attack") == Some(&1))
        }) {
            out.push_str("<option value=full>Cast new full-attack channel</option>");
        }
        out.push_str("</select></label>");
        if let Some(c) = &d.class_play.combat.tactics.channel {
            let _=write!(out,"<p>Charge {} · {:?}; iterative attacks {}/{}; sequence {}; touched targets {}. Continuing uses the saved spell and next attack index; selecting a new cast replaces it.</p>",escape(&c.casting),c.mode,c.attacks_used,c.attack_limit,if c.attacks_closed{"closed"}else{"open"},escape(&c.targets.iter().cloned().collect::<Vec<_>>().join(", ")));
        }
        checked(
            out,
            "Finish the remaining iterative attacks after this submission",
            "finish_attacks",
            false,
        );
        out.push_str("<p>Standard channeling delivers one touch, including Chill Touch (official FAQ p.17). Full channeling affects each distinct hit target once and expires at round end. The saved RAW weapon supplies dice, type, material, enhancement and critical profile. Enter dice totals only; Strength, weapon bonuses and DR are calculated. Spell riders resolve separately even when DR absorbs all weapon damage.</p>");
        let attack_count = e.evaluate(d).base_attack_bonus.saturating_sub(1) / 5 + 1;
        for i in 0..attack_count.clamp(1, 4) {
            let _ = write!(out, "<details><summary>Melee attack {}</summary>", i + 1);
            target_select(out, d, &format!("target_{i}"), true);
            input(out, "Attack d20", &format!("roll_{i}"), "", "number");
            input(
                out,
                "Weapon dice total (before modifiers and DR)",
                &format!("weapon_damage_{i}"),
                "",
                "number",
            );
            input(
                out,
                "Critical confirmation d20 (on a threat)",
                &format!("confirmation_{i}"),
                "",
                "number",
            );
            input(
                out,
                "Full critical weapon dice total (if confirmed)",
                &format!("critical_damage_{i}"),
                "",
                "number",
            );
            input(
                out,
                "Spell effect die (idiocy/paralysis/fear as applicable)",
                &format!("effect_{i}"),
                "",
                "number",
            );
            input(
                out,
                "Dimension Hop destination X (visible square)",
                &format!("destination_x_{i}"),
                "",
                "number",
            );
            input(
                out,
                "Dimension Hop destination Y (visible square)",
                &format!("destination_y_{i}"),
                "",
                "number",
            );
            out.push_str(&format!("<label>Destination visibility<select name=destination_path_{i}><option value=unknown>Unrecorded</option><option value=clear>Visible clear path</option><option value=transparent>Visible through transparent barrier</option><option value=blocked>Not visible</option></select></label>"));
            for effect in d.class_play.combat.combat_state.effects.values() {
                input(
                    out,
                    &format!(
                        "Dispelling Touch: {} on {} (CL {}) d20",
                        effect.name, effect.target, effect.caster_level
                    ),
                    &format!("dispel_{i}_{}", effect.casting),
                    "",
                    "number",
                );
            }
            super::forms::invocation_dispel_inputs(out, d, &format!("dispel_{i}_"));
            input(
                out,
                "Spell damage roll",
                &format!("spell_damage_{i}"),
                "",
                "number",
            );
            input(
                out,
                "Spell save d20 (if required)",
                &format!("save_{i}"),
                "",
                "number",
            );
            input(
                out,
                "Caster-level d20 against SR (if required)",
                &format!("sr_{i}"),
                "",
                "number",
            );
            input(
                out,
                "Massive-damage Fortitude d20 (if required)",
                &format!("massive_{i}"),
                "",
                "number",
            );
            out.push_str("</details>");
        }
        out.push_str("<button>Channel spell &amp; resolve melee</button></form>");
    }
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

fn render_held_touch(out: &mut String, id: &str, d: &CharacterDraft) {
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
    let _=write!(out,"<h3>Held touch: {}</h3><p>{} touches remaining · CL {} · no additional spell slot. A miss keeps the charge; contact spends a touch even if saved or resisted. Casting another spell dissipates it.</p>",escape(&cast.spell),c.remaining,cast.caster_level);
    begin(out, id, d.class_play.revision, "tactical_touch");
    if let Some(designation) = &d.class_play.companions.familiar_touch_designation {
        out.push_str(&format!("<p>Designated toucher: {}. Willing contact uses no attack roll; an unwilling target uses the familiar's own touch terms. Original caster parameters are retained.</p>",escape(&designation.familiar)));
        input(
            out,
            "Unique actual familiar standard-action event ID",
            "familiar_action_event",
            "",
            "text",
        );
        input(
            out,
            "External action evidence",
            "familiar_action_source",
            "",
            "text",
        );
        checked(
            out,
            "The familiar's actual standard action was spent externally",
            "familiar_standard_spent",
            false,
        );
        out.push_str("<label>Actual familiar-to-recipient physical path<select name=familiar_delivery_path><option value=clear>Clear</option><option value=obscured>Obscured but physically clear</option><option value=blocked>Blocked</option></select></label>");
        out.push_str("<details><summary>Familiar unwilling touch circumstances</summary>");
        checked(out,"Ordinary corporeal attack; special senses, invisibility, fortification and other exceptional defenses require no unresolved transition","familiar_ordinary_context",false);
        checked(
            out,
            "Choose the familiar's sourced Weapon Finesse",
            "familiar_use_finesse",
            false,
        );
        for (label,key) in [("Finesse shield armor check penalty","familiar_shield_penalty"),("Other familiar attack modifier (exclude native ability/size/fear/sickness/curse/prone/negative levels)","familiar_other_attack"),("Other touch AC adjustment (exclude native ability/stun/helpless/blind/prone/Heroics)","familiar_other_ac"),("Effective concealment/other non-incorporeal miss chance (0–50)","familiar_miss_chance")] {input(out,label,key,"0","number");}
        input(
            out,
            "Miss-chance percentile if otherwise hit",
            "familiar_miss_percentile",
            "",
            "number",
        );
        input(
            out,
            "Separate incorporeal damage-ignore percentile (only if needed after contact)",
            "familiar_incorporeal_percentile",
            "",
            "number",
        );
        input(
            out,
            "Source of actual attack and defense circumstances",
            "familiar_attack_source",
            "",
            "text",
        );
        out.push_str("<p>Use the touch attack/confirmation fields below. Misses retain the charge. No master attack feats or natural weapon damage are copied. A corporeal familiar with its own unused Force aura grant can contact an incorporeal target without the separate 50% damage-ignore check. Without Force, supply an independent incorporeal percentile for HP-damage contact when required; it does not reuse the concealment roll. Incorporeal familiar sources and exceptional senses/defenses remain separate work.</p></details>");
    }
    target_select(out, d, "target", false);
    if d.class_play.companions.familiar_touch_designation.is_none() {
        checked(
            out,
            "Use own Weapon Finesse: Dexterity instead of Strength for this spell touch",
            "touch_use_finesse",
            false,
        );
        input(
            out,
            "Actual shield armor-check penalty magnitude (zero if none)",
            "touch_shield_penalty",
            "0",
            "number",
        );
        input(
            out,
            "Source of actual shield penalty and finesse circumstances",
            "touch_finesse_source",
            "",
            "text",
        );
    }
    for (label, key) in [
        ("Melee touch attack d20 (unwilling target)", "touch_attack"),
        (
            "Touch critical confirmation d20 (natural 20, damage spell)",
            "touch_confirmation",
        ),
        (
            "Spell damage dice total (include confirmed critical dice)",
            "touch_damage",
        ),
        ("Saving throw d20", "touch_save"),
        ("Caster SR check d20", "touch_sr"),
        ("Effect d4 / d6", "touch_effect"),
        ("Massive damage Fortitude d20", "touch_massive"),
    ] {
        input(out, label, key, "", "number");
    }
    checked(out, "Recipient voluntarily waives save", "waive", false);
    checked(out, "Recipient already lowered SR", "lowered", false);
    out.push_str("<details><summary>Teleport or dispel inputs</summary>");
    input(out, "Destination X", "touch_x", "", "number");
    input(out, "Destination Y", "touch_y", "", "number");
    out.push_str("<label>Destination visibility<select name=touch_path><option value=unknown>Unrecorded</option><option value=clear>Visible clear path</option><option value=transparent>Visible through transparent barrier</option></select></label>");
    for effect in d.class_play.combat.combat_state.effects.values() {
        input(
            out,
            &format!("Dispel {} on {} d20", effect.name, effect.target),
            &format!("touch_dispel_{}", effect.casting),
            "",
            "number",
        );
    }
    super::forms::invocation_dispel_inputs(out, d, "touch_dispel_");
    out.push_str("</details><button>Deliver held touch</button></form>");
    begin(out, id, d.class_play.revision, "tactical_object_contact");
    out.push_str("<p>Record an actual incidental touch of an object, including an ineligible object. This is not a free spell dismissal.</p><button>Record incidental object contact</button></form>");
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
