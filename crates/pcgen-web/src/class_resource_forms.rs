//! Ordinary HTML forms for single-class resources and tapestry lifecycle.
use super::forms::{begin, check, checked, input, number, value};
use super::ui::escape;
use pcgen_core::magic::*;
use pcgen_engine::{class_play::PlayResult, CharacterDraft, Engine};
use std::{collections::BTreeMap, fmt::Write};
fn scalar<T: std::str::FromStr>(f: &BTreeMap<String, String>, key: &str) -> Result<T, String> {
    value(f, key)?.parse().map_err(|_| format!("Invalid {key}"))
}
fn spelleater_consumption(
    f: &BTreeMap<String, String>,
) -> Result<Option<pcgen_core::spelltheft::SpelleaterConsumption>, String> {
    use pcgen_core::spelltheft::SpelleaterConsumption;
    Ok(
        match f.get("consume_mode").map(String::as_str).unwrap_or("store") {
            "store" => None,
            "healing" => Some(SpelleaterConsumption::Healing),
            "neutralize_poison" => Some(SpelleaterConsumption::NeutralizePoison),
            "remove_disease" => Some(SpelleaterConsumption::RemoveDisease),
            "restoration" => Some(SpelleaterConsumption::Restoration {
                drained_ability: f
                    .get("consume_drained_ability")
                    .map(|value| value.trim())
                    .filter(|value| !value.is_empty())
                    .map(str::to_owned),
                other_components_resolved: f.contains_key("consume_other_components_resolved"),
            }),
            _ => return Err("Invalid stolen-energy disposition".into()),
        },
    )
}
fn magic_aura_facts(
    f: &BTreeMap<String, String>,
) -> Result<Vec<pcgen_core::tactics::DetectMagicAura>, String> {
    let mut auras = vec![];
    for index in 0..8 {
        let key = |suffix: &str| format!("a{index}_{suffix}");
        let id = f.get(&key("id")).map(String::as_str).unwrap_or("").trim();
        if id.is_empty() {
            continue;
        }
        let optional = |suffix: &str| -> Result<Option<u32>, String> {
            f.get(&key(suffix))
                .filter(|value| !value.trim().is_empty())
                .map(|value| value.parse().map_err(|_| format!("Invalid aura {suffix}")))
                .transpose()
        };
        auras.push(pcgen_core::tactics::DetectMagicAura {
            id: id.into(),
            source: value(f, &key("source"))?.into(),
            school: value(f, &key("school"))?.into(),
            spell_level: optional("spell_level")?,
            item_caster_level: optional("item_level")?,
            distance_feet: number(f, &key("distance"))?,
            within_cone: f.contains_key(&key("cone")),
            stone_inches: number(f, &key("stone"))?,
            metal_inches: number(f, &key("metal"))?,
            lead_sheet: f.contains_key(&key("lead")),
            wood_or_dirt_inches: number(f, &key("wood"))?,
            in_line_of_sight: f.contains_key(&key("sight")),
            spellcraft_die: optional("die")?,
        });
    }
    Ok(auras)
}
fn select(out: &mut String, label: &str, name: &str, options: &[(&str, &str)]) {
    let _ = write!(out, "<label>{label}<select name=\"{name}\">");
    for (value, text) in options {
        let _ = write!(
            out,
            "<option value=\"{}\">{}</option>",
            escape(value),
            escape(text)
        );
    }
    out.push_str("</select></label>");
}
fn targets(
    out: &mut String,
    prefix: &str,
    d: &CharacterDraft,
    selected: &[String],
    choice: Option<&str>,
) {
    out.push_str("<fieldset><legend>Recipients</legend>");
    for (i, (id, _)) in d.class_play.actors.iter().enumerate() {
        if prefix == "members_" && id == "self" {
            continue;
        }
        if prefix != "members_"
            && id != "self"
            && !d
                .class_play
                .resources
                .tapestry
                .as_ref()
                .is_some_and(|t| t.members.contains(id))
        {
            continue;
        }
        let _=write!(out,"<label class=\"check\"><input type=\"checkbox\" name=\"{prefix}target_{i}\" value=\"{}\" {}>{}</label>",escape(id),if selected.contains(id){"checked"}else{""},escape(id));
    }
    out.push_str("</fieldset>");
    if prefix != "members_" {
        let _ = write!(
            out,
            "<label>Shared spell choice<select name=\"{prefix}choice\">"
        );
        for option in [
            "",
            "warm",
            "chill",
            "acid",
            "cold",
            "electricity",
            "fire",
            "sonic",
        ] {
            let _ = write!(
                out,
                "<option value=\"{option}\" {}>{}</option>",
                if choice.unwrap_or("") == option {
                    "selected"
                } else {
                    ""
                },
                if option.is_empty() {
                    "No choice required"
                } else {
                    option
                }
            );
        }
        out.push_str("</select></label>");
    }
}
fn parse_targets(f: &BTreeMap<String, String>, prefix: &str) -> Result<TapestryTargets, String> {
    let recipients = f
        .iter()
        .filter(|(k, _)| k.starts_with(&format!("{prefix}target_")))
        .map(|(_, v)| v.clone())
        .collect();
    let choice = f
        .get(&format!("{prefix}choice"))
        .filter(|s| !s.trim().is_empty())
        .cloned();
    Ok(TapestryTargets { recipients, choice })
}
fn roll(f: &BTreeMap<String, String>) -> Result<Option<u32>, String> {
    let s = value(f, "roll")?;
    if s.is_empty() {
        Ok(None)
    } else {
        Ok(Some(number(f, "roll")?))
    }
}
pub(super) fn render(out: &mut String, id: &str, d: &CharacterDraft, engine: &Engine, view: &str) {
    let show_all = view.is_empty() || view == "all";
    let show_scene = show_all || view == "scene";
    let show_casting = show_all || view == "casting";
    let show_defenses = show_all || view == "defenses";
    let rev = d.class_play.revision;
    if show_scene {
        super::scene_forms::render(out, id, d);
        super::feature_forms::render(out, id, d, engine);
        if d.level_in_class("Wu Jen") > 0 {
            out.push_str("<section><h2>Wu Jen spellbook access</h2>");
            begin(out, id, rev, "wu_jen_book_access");
            out.push_str("<label>Recorded book<select name=\"wu_jen_book\">");
            let books = d
                .spells
                .iter()
                .filter(|spell| {
                    spell
                        .class_id
                        .as_deref()
                        .is_some_and(|class| class.eq_ignore_ascii_case("Wu Jen"))
                })
                .filter_map(|spell| spell.book.as_deref())
                .chain(d.class_play.wu_jen_book_access.keys().map(String::as_str))
                .collect::<std::collections::BTreeSet<_>>();
            for book in &books {
                let _ = write!(
                    out,
                    "<option value=\"{}\">{}</option>",
                    escape(book),
                    escape(book)
                );
            }
            out.push_str("</select></label>");
            check(
                out,
                "Book is currently available for preparation",
                "wu_jen_book_available",
            );
            input(
                out,
                "Book access or loss evidence",
                "wu_jen_book_source",
                "",
                "text",
            );
            out.push_str("<button>Record book availability</button></form><p>Unavailable books block new preparations from them. Existing prepared spells remain usable; Read Magic can be prepared from memory.</p></section>");
            out.push_str("<section><h2>Spellbook space</h2><p>Ordinary books hold 100 pages. Each spell uses one page per spell level, with one page for a cantrip. Free level spells consume pages but have no writing time or material cost. Record special capacities from their actual source.</p>");
            for book in &books {
                match engine.wu_jen_book_space(d, book) {
                    Ok((used, capacity)) => {
                        let _ = write!(
                            out,
                            "<p>{}: {used}/{capacity} written, reserved or spoiled pages.</p>",
                            escape(book)
                        );
                    }
                    Err(error) => {
                        let _ = write!(out, "<p>{}: {}</p>", escape(book), escape(&error));
                    }
                }
            }
            begin(out, id, rev, "wu_jen_book_capacity");
            input(
                out,
                "Physical book identity (may be a new empty book)",
                "wu_jen_book",
                "",
                "text",
            );
            input(out, "Actual page capacity", "book_pages", "100", "number");
            input(
                out,
                "Capacity rule/item source",
                "wu_jen_book_source",
                "",
                "text",
            );
            check(
                out,
                "This is the actual physical book and its sourced capacity",
                "actual_book",
            );
            out.push_str("<button>Record book capacity</button></form><p>This records space only. It does not create an item, debit money, grant book access or copy a spell.</p></section>");
            out.push_str("<section><h2>Watchful Spirit</h2><p>Reroll an initiative check immediately before learning your initiative order. Keep the higher die. One use per day, or two with Guardian Spirit.</p>");
            if engine.has_guardian_spirit(d) || d.class_play.guardian_spirit_save.is_some() {
                out.push_str("<details><summary>Guardian Spirit saving throw</summary><p>Immediately reroll one saving throw per day. Use the replacement even if worse. This is separate from initiative rerolls.</p>");
                let used = d
                    .class_play
                    .resources
                    .daily
                    .get("guardian_spirit_save")
                    .copied()
                    .unwrap_or(0);
                let _ = write!(out, "<p>Saving-throw rerolls spent today: {used}/1.</p>");
                if let Some(pending) = &d.class_play.guardian_spirit_save {
                    let _=write!(out,"<p>Pending {:?} save: {}, round {}, encounter second {}, replacement d20 {}.</p>",pending.kind,escape(&pending.casting),pending.round,pending.seconds,pending.reroll);
                    begin(out, id, rev, "guardian_spirit_clear");
                    out.push_str("<button>Clear unused save input</button></form>");
                } else if used == 0 && engine.has_guardian_spirit(d) {
                    begin(out, id, rev, "guardian_spirit_queue");
                    out.push_str("<label>Incoming casting<select name=\"guardian_casting\">");
                    for (casting, effect) in
                        d.class_play.cast_effects.iter().filter(|(_, effect)| {
                            !effect.ended
                                && effect
                                    .defense
                                    .as_ref()
                                    .is_some_and(|rule| rule.save != SaveKind::None)
                                && !effect
                                    .resolved
                                    .contains_key(&format!("{}:self", effect.round))
                        })
                    {
                        let _ = write!(
                            out,
                            "<option value=\"{}\">{} · {} · round {}</option>",
                            escape(casting),
                            escape(casting),
                            escape(&effect.spell),
                            effect.round
                        );
                    }
                    out.push_str("</select></label>");
                    input(
                        out,
                        "Replacement save d20 (1–20)",
                        "guardian_die",
                        "",
                        "number",
                    );
                    check(out,"Use immediately after the original save roll, before its consequences are committed","guardian_immediate");
                    out.push_str("<button>Queue Guardian Spirit save replacement</button></form><p>Then resolve the incoming spell save with its original d20. The engine applies the queued replacement and spends the use only for an actual save.</p>");
                    begin(out, id, rev, "guardian_spirit_poison_queue");
                    out.push_str(
                        "<label>Poison exposure on self<select name=\"guardian_exposure\">",
                    );
                    for (index, exposure) in d
                        .class_play
                        .tactics
                        .poison_exposures
                        .iter()
                        .enumerate()
                        .filter(|(_, exposure)| exposure.target == "self")
                    {
                        let progress = d
                            .class_play
                            .tactics
                            .poison_progress
                            .get(&index)
                            .cloned()
                            .unwrap_or_default();
                        if !progress.secondary_resolved {
                            let _ = write!(
                                out,
                                "<option value=\"{index}\">{index}: {} · dose {}</option>",
                                escape(&exposure.poison.name),
                                escape(&exposure.poison.dose_id)
                            );
                        }
                    }
                    out.push_str("</select></label>");
                    check(
                        out,
                        "Secondary stage (requires resolved initial stage and one minute elapsed)",
                        "guardian_secondary",
                    );
                    input(
                        out,
                        "Replacement Fortitude d20 (1–20)",
                        "guardian_poison_die",
                        "",
                        "number",
                    );
                    check(out,"Use immediately after the original poison save roll, before consequences are committed","guardian_poison_immediate");
                    out.push_str("<button>Queue poison save replacement</button></form><p>Resolve that poison stage with its original save die. The queued replacement changes its actual native save result; it grants no new poison save.</p>");
                    if d.class_play.slippery_mind.values().any(|retry| {
                        !retry.resolved && retry.due_seconds == d.class_play.encounter.seconds
                    }) {
                        begin(out, id, rev, "guardian_spirit_slippery_queue");
                        out.push_str(
                            "<label>Due Slippery Mind retry<select name=\"guardian_retry\">",
                        );
                        for (key, retry) in
                            d.class_play.slippery_mind.iter().filter(|(_, retry)| {
                                !retry.resolved
                                    && retry.due_seconds == d.class_play.encounter.seconds
                            })
                        {
                            let _ = write!(
                                out,
                                "<option value=\"{}\">{} · source {} · {:?}</option>",
                                escape(key),
                                escape(key),
                                escape(&retry.casting),
                                retry.save
                            );
                        }
                        out.push_str("</select></label>");
                        input(
                            out,
                            "Replacement save d20 (1–20)",
                            "guardian_slippery_die",
                            "",
                            "number",
                        );
                        check(out,"Use immediately after the original retry roll, before consequences are committed","guardian_slippery_immediate");
                        out.push_str("<button>Queue Slippery Mind save replacement</button></form><p>Then resolve the selected retry with its original d20. Guardian Spirit changes the roll without granting another retry.</p>");
                    }
                    if d.class_play.necromancy.diseases.iter().any(|case| {
                        case.target == "self" && case.due <= d.class_play.encounter.seconds
                    }) {
                        begin(out, id, rev, "guardian_spirit_disease_queue");
                        out.push_str(
                            "<label>Due daily disease save<select name=\"guardian_disease\">",
                        );
                        for (index, case) in
                            d.class_play.necromancy.diseases.iter().enumerate().filter(
                                |(_, case)| {
                                    case.target == "self"
                                        && case.due <= d.class_play.encounter.seconds
                                },
                            )
                        {
                            let _=write!(out,"<option value=\"{index}\">{index}: {} · due {} · consecutive successes {}</option>",escape(&case.rule.name),case.due,case.successes);
                        }
                        out.push_str("</select></label>");
                        input(
                            out,
                            "Replacement Fortitude d20 (1–20)",
                            "guardian_disease_die",
                            "",
                            "number",
                        );
                        check(out,"Replace only the extra blindness/drain save if actual damage triggers it; leave the primary daily save unchanged","guardian_disease_extra");
                        check(out,"Use immediately after the selected original disease save roll, before consequences are committed","guardian_disease_immediate");
                        out.push_str("<button>Queue daily disease save replacement</button></form><p>Then resolve the selected disease's daily save with its original d20. This does not grant an extra daily save or replace an initial infection check.</p>");
                    }
                    if d.class_play.necromancy.negative_levels.iter().any(|level| {
                        level.target == "self" && level.due <= d.class_play.encounter.seconds
                    }) {
                        begin(out, id, rev, "guardian_spirit_negative_level_queue");
                        out.push_str("<label>Due negative-level removal save<select name=\"guardian_negative_level\">");
                        for (index, level) in d
                            .class_play
                            .necromancy
                            .negative_levels
                            .iter()
                            .enumerate()
                            .filter(|(_, level)| {
                                level.target == "self"
                                    && level.due <= d.class_play.encounter.seconds
                            })
                        {
                            let _=write!(out,"<option value=\"{index}\">Negative level {index} · due {} · DC {}</option>",level.due,level.dc);
                        }
                        out.push_str("</select></label>");
                        input(
                            out,
                            "Replacement Fortitude d20 (1–20)",
                            "guardian_negative_die",
                            "",
                            "number",
                        );
                        check(out,"Use immediately after the original removal save roll, before consequences are committed","guardian_negative_immediate");
                        out.push_str("<button>Queue negative-level save replacement</button></form><p>Then resolve that negative level normally with the original d20. This grants no early or additional removal save.</p>");
                    }
                }
                out.push_str("</details>");
            }
            if !d.extra_wu_jen_spell_secrets.is_empty() {
                begin(out, id, rev, "wu_jen_extra_taboo_breach");
                out.push_str(
                    "<label>Violated extra-secret taboo<select name=\"extra_taboo_slot\">",
                );
                for (slot, record) in &d.extra_wu_jen_spell_secrets {
                    let _ = write!(
                        out,
                        "<option value=\"{slot}\">Extra secret {slot}: {}</option>",
                        escape(&record.taboo)
                    );
                }
                out.push_str("</select></label>");
                input(out, "Unique violation event", "taboo_event", "", "text");
                input(
                    out,
                    "Violation evidence and adjudication",
                    "taboo_source",
                    "",
                    "text",
                );
                check(
                    out,
                    "The selected extra-secret taboo was actually violated",
                    "taboo_confirmed",
                );
                out.push_str("<button>Record extra-secret taboo violation</button></form>");
            }
            if !d.wu_jen_taboos.is_empty() {
                out.push_str("<details><summary>Wu Jen taboo violations</summary><p>A confirmed violation prevents further spellcasting for the rest of the day. Daily calendar refresh clears the restriction; existing effects continue.</p>");
                begin(out, id, rev, "wu_jen_taboo_breach");
                out.push_str("<label>Violated acquired taboo<select name=\"taboo_level\">");
                for (level, taboo) in &d.wu_jen_taboos {
                    let _ = write!(
                        out,
                        "<option value=\"{level}\">Class level {level}: {}</option>",
                        escape(taboo)
                    );
                }
                out.push_str("</select></label>");
                input(out, "Unique violation event", "taboo_event", "", "text");
                input(
                    out,
                    "Violation evidence and adjudication",
                    "taboo_source",
                    "",
                    "text",
                );
                check(
                    out,
                    "This event actually violated the selected taboo",
                    "taboo_confirmed",
                );
                out.push_str("<button>Record taboo violation</button></form></details>");
            }
            if !d.class_play.wu_jen_taboo_breaches.is_empty() {
                out.push_str("<details><summary>Recorded taboo violations</summary><ul>");
                for (event, breach) in &d.class_play.wu_jen_taboo_breaches {
                    let status = breach
                        .cleared_at
                        .map(|seconds| format!("cleared at encounter second {seconds}"))
                        .unwrap_or_else(|| "active: no further spellcasting today".into());
                    let _ = write!(
                        out,
                        "<li>{}: {}; {}. Source: {}</li>",
                        escape(event),
                        escape(&breach.taboo),
                        escape(&status),
                        escape(&breach.source)
                    );
                }
                out.push_str("</ul></details>");
            }
            let used = d
                .class_play
                .resources
                .daily
                .get("watchful_spirit_initiative")
                .copied()
                .unwrap_or(0);
            let _ = write!(out, "<p>Initiative rerolls spent today: {used}.</p>");
            begin(out, id, rev, "watchful_spirit_initiative");
            input(
                out,
                "Unique original initiative event",
                "initiative_event",
                "",
                "text",
            );
            input(
                out,
                "Original initiative d20 (1–20)",
                "original_die",
                "",
                "number",
            );
            input(out, "Reroll d20 (1–20)", "reroll_die", "", "number");
            input(
                out,
                "Original check and timing evidence",
                "initiative_source",
                "",
                "text",
            );
            check(
                out,
                "This is immediate use after the original check, before initiative order is known",
                "initiative_immediate",
            );
            out.push_str("<button>Use Watchful Spirit</button></form>");
            if !d.class_play.watchful_spirit_initiative.is_empty() {
                out.push_str("<details><summary>Recorded initiative rerolls</summary><ul>");
                for (event, record) in &d.class_play.watchful_spirit_initiative {
                    let _=write!(out,"<li>{}: dice {}/{}, kept {}, modifier {:+}, total {}; encounter second {}. Source: {}</li>",escape(event),record.original,record.reroll,record.selected,record.modifier,record.total,record.seconds,escape(&record.source));
                }
                out.push_str("</ul></details>");
            }
            out.push_str("</section>");
        }
    }
    if show_casting {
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
        if !tracks.is_empty() || !d.class_play.one_round_castings.is_empty() {
            out.push_str("<section><h2>One-round casting</h2>");
            if !tracks.is_empty() {
                begin(out, id, rev, "one_round_hail_start");
                out.push_str("<label>Hail of Stone casting track<select name=\"one_round_track\">");
                for class in tracks {
                    let _ = write!(
                        out,
                        "<option value=\"{}\">{}</option>",
                        escape(&class.id),
                        escape(&class.name)
                    );
                }
                out.push_str("</select></label>");
                select(
                    out,
                    "Armor",
                    "one_round_armor",
                    &[
                        ("none", "None"),
                        ("light", "Light"),
                        ("medium", "Medium"),
                        ("heavy", "Heavy"),
                    ],
                );
                select(
                    out,
                    "Shield",
                    "one_round_shield",
                    &[
                        ("none", "None"),
                        ("light", "Light"),
                        ("heavy", "Heavy"),
                        ("tower", "Tower"),
                    ],
                );
                input(
                    out,
                    "Armor spell failure percent",
                    "one_round_armor_failure",
                    "0",
                    "number",
                );
                input(
                    out,
                    "Shield spell failure percent",
                    "one_round_shield_failure",
                    "0",
                    "number",
                );
                check(
                    out,
                    "Initial threats and distractions are resolved",
                    "one_round_initial_resolved",
                );
                input(
                    out,
                    "Optional defensive Concentration d20 (1–20)",
                    "one_round_defensive_die",
                    "",
                    "number",
                );
                super::forms::activation_injury_inputs(out, d, "one_round_initial_injury_");
                out.push_str("<button>Begin Hail of Stone · full-round action</button></form><p>The effect completes at your next turn boundary; resolve any frozen arcane spell failure chance then. Starting grants no immediate damage.</p>");
            }
            for (key, casting) in &d.class_play.one_round_castings {
                let _=write!(out,"<details><summary>{}: {}</summary><p>Ready at encounter second {}; completed {}. End reason: {}</p>",escape(key),escape(&casting.effect.spell),casting.ready_at,casting.completed,escape(casting.ended.as_deref().unwrap_or("None")));
                if !casting.distractions.is_empty() {
                    out.push_str("<ul>");
                    for (event, check) in &casting.distractions {
                        let _ = write!(
                            out,
                            "<li>{}: {:?}, d20 {}, total {} vs DC {}, passed {}. Source: {}</li>",
                            escape(event),
                            check.kind,
                            check.die,
                            check.total,
                            check.dc,
                            check.passed,
                            escape(&check.source)
                        );
                    }
                    out.push_str("</ul>");
                }
                if let Some(area) = d.class_play.hail_of_stone_areas.get(key) {
                    let _=write!(out,"<p>Frozen cylinder at ({}, {}), encounter second {}. Creatures: {}. Geometry source: {}</p>",area.x,area.y,area.seconds,escape(&area.recipients.iter().cloned().collect::<Vec<_>>().join(", ")),escape(&area.geometry_source));
                } else if casting.completed
                    && casting.completed_at == Some(d.class_play.encounter.seconds)
                    && d.class_play
                        .cast_effects
                        .get(key)
                        .is_some_and(|effect| !effect.ended && effect.resolved.is_empty())
                {
                    begin(out, id, rev, "hail_area_allocate");
                    input(out, "Casting", "one_round_casting", key, "hidden");
                    input(out, "Cylinder origin grid x", "hail_x", "0", "number");
                    input(out, "Cylinder origin grid y", "hail_y", "0", "number");
                    out.push_str("<fieldset><legend>All affected creatures in the confirmed cylinder</legend>");
                    for (index, (target, _actor)) in
                        d.class_play
                            .actors
                            .iter()
                            .enumerate()
                            .filter(|(_, (_, actor))| {
                                !actor.dead
                                    && actor.body != pcgen_core::class_play::TargetBody::Object
                            })
                    {
                        let _=write!(out,"<label class=\"check\"><input type=\"checkbox\" name=\"hail_target_{index}\" value=\"{}\">{}</label>",escape(target),escape(target));
                    }
                    out.push_str("</fieldset>");
                    input(
                        out,
                        "Grid footprint and vertical coverage evidence",
                        "hail_geometry_source",
                        "",
                        "text",
                    );
                    check(out,"The selection contains every affected creature in the five-foot-radius, forty-foot-high cylinder","hail_footprint_confirmed");
                    check(
                        out,
                        "Line of effect to the cylinder origin is established",
                        "hail_origin_path",
                    );
                    out.push_str("<button>Freeze instantaneous cylinder recipients</button></form><p>Resolve the frozen creatures through spell defenses in this completion second. Object damage remains a separate pending implementation.</p>");
                }
                if !casting.completed && casting.ended.is_none() {
                    begin(out, id, rev, "one_round_distraction");
                    input(out, "Casting", "one_round_casting", key, "hidden");
                    input(
                        out,
                        "Unique distraction event",
                        "one_round_distraction_event",
                        "",
                        "text",
                    );
                    select(
                        out,
                        "Actual distraction",
                        "one_round_distraction_kind",
                        &[
                            ("vigorous_motion", "Vigorous motion"),
                            ("violent_motion", "Violent motion"),
                            ("extraordinary_motion", "Extraordinarily violent motion"),
                            ("entangled", "Entangled"),
                            (
                                "blinding_wind_rain",
                                "High wind with blinding rain or sleet",
                            ),
                            ("wind_driven_debris", "Wind-driven hail, dust or debris"),
                        ],
                    );
                    input(
                        out,
                        "Distraction evidence",
                        "one_round_distraction_source",
                        "",
                        "text",
                    );
                    input(
                        out,
                        "Concentration d20 (1–20)",
                        "one_round_distraction_die",
                        "",
                        "number",
                    );
                    out.push_str("<button>Resolve this casting distraction</button></form><p>Resolve each actual distraction separately. A failure ends this casting permanently.</p>");
                    for (source_key, source) in d
                        .class_play
                        .cast_effects
                        .iter()
                        .filter(|(_, source)| source.hit_point_damage == Some(false))
                    {
                        let Some(times) = d.class_play.spell_defense_times.get(source_key) else {
                            continue;
                        };
                        for (outcome_key, _outcome) in
                            source.resolved.iter().filter(|(event, outcome)| {
                                event.ends_with(":self")
                                    && outcome.effect == "full"
                                    && !outcome.resisted
                            })
                        {
                            let Some(round) = outcome_key
                                .strip_suffix(":self")
                                .and_then(|round| round.parse::<u32>().ok())
                            else {
                                continue;
                            };
                            let Some(seconds) = times.get(outcome_key).copied().filter(|seconds| {
                                *seconds >= casting.ready_at.saturating_sub(6)
                                    && *seconds <= d.class_play.encounter.seconds
                            }) else {
                                continue;
                            };
                            if casting
                                .distractions
                                .contains_key(&format!("spell-distraction:{source_key}:{round}"))
                            {
                                continue;
                            }
                            begin(out, id, rev, "one_round_spell_distraction");
                            input(out, "Pending casting", "one_round_casting", key, "hidden");
                            input(
                                out,
                                "Distracting spell event",
                                "one_round_source_casting",
                                source_key,
                                "hidden",
                            );
                            input(
                                out,
                                "Source effect round",
                                "one_round_source_round",
                                &round.to_string(),
                                "hidden",
                            );
                            let _=write!(out,"<p>Nondamaging source {}: {}, effect round {round}, resolved at {seconds}, source DC {}.</p>",escape(source_key),escape(&source.spell),source.save_dc);
                            input(
                                out,
                                "Concentration d20 (1–20)",
                                "one_round_spell_distraction_die",
                                "",
                                "number",
                            );
                            check(out,"This applied spell actually distracted the caster during the pending casting","one_round_spell_distraction_confirmed");
                            out.push_str("<button>Resolve this spell distraction</button></form>");
                        }
                    }
                    for (index, injury) in casting
                        .injuries
                        .iter()
                        .enumerate()
                        .filter(|(_, injury)| injury.passed.is_none())
                    {
                        begin(out, id, rev, "one_round_injury");
                        input(out, "Casting", "one_round_casting", key, "hidden");
                        input(
                            out,
                            "Injury index",
                            "one_round_injury_index",
                            &index.to_string(),
                            "hidden",
                        );
                        let _ = write!(
                            out,
                            "<p>Injury {index}: damage {}, continuous {}.</p>",
                            injury.damage, injury.continuous
                        );
                        input(
                            out,
                            "Concentration d20 (1–20)",
                            "one_round_injury_die",
                            "",
                            "number",
                        );
                        out.push_str("<button>Resolve casting injury</button></form>");
                    }
                    begin(out, id, rev, "one_round_complete");
                    input(out, "Casting", "one_round_casting", key, "hidden");
                    check(
                        out,
                        "All other interruptions and distractions are resolved",
                        "one_round_other_resolved",
                    );
                    if casting.arcane_failure_percent > 0 {
                        let _ = write!(
                            out,
                            "<p>Frozen arcane spell failure: {}%.</p>",
                            casting.arcane_failure_percent
                        );
                        input(
                            out,
                            "Arcane failure d100 (1–100)",
                            "one_round_failure_die",
                            "",
                            "number",
                        );
                    }
                    out.push_str("<button>Complete at next turn boundary</button></form>");
                    begin(out, id, rev, "one_round_end");
                    input(out, "Casting", "one_round_casting", key, "hidden");
                    input(
                        out,
                        "Interruption or abandonment reason",
                        "one_round_end_reason",
                        "",
                        "text",
                    );
                    out.push_str("<button>End casting without refund</button></form>");
                }
                out.push_str("</details>");
            }
            out.push_str("</section>");
        }
        out.push_str("<section id=\"resources\"><h2>Class resources</h2><p>Saved expenditure. Daily refresh does not restore weekly abilities or end ongoing effects.</p>");
        let proficiencies = engine.class_proficiencies(d);
        if !proficiencies.is_empty() {
            out.push_str("<details><summary>Class-granted proficiencies</summary><ul>");
            for g in proficiencies {
                let _ = write!(
                    out,
                    "<li>Weapon groups: {} · Armor: {:?} · Shields: {:?}</li>",
                    escape(&g.weapon_groups.join(", ")),
                    g.armor,
                    g.shields
                );
            }
            out.push_str("</ul></details>");
        }
        match engine.class_resources(d) {
            Ok(resources) => {
                out.push_str("<div class=\"table-scroll\"><table><thead><tr><th>Ability</th><th>Period</th><th>Allowance</th><th>Spent</th><th>Remaining</th></tr></thead><tbody>");
                if resources.is_empty() {
                    out.push_str("<tr><td colspan=\"5\" class=\"muted\">No limited-use class abilities at this level.</td></tr>");
                }
                for r in &resources {
                    let _ = write!(
                        out,
                        "<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>",
                        escape(&r.key),
                        escape(&r.period),
                        r.allowance,
                        r.spent,
                        r.remaining
                    );
                }
                out.push_str("</tbody></table></div>");
                for r in resources
                    .iter()
                    .filter(|r| r.key == "Dispel Evil" || r.key == "Holy Aura")
                {
                    begin(out, id, rev, "ability");
                    let _=write!(out,"<input type=\"hidden\" name=\"ability\" value=\"sacred_spell\"><input type=\"hidden\" name=\"spell\" value=\"{}\"><button>Use {}</button></form>",escape(&r.key),escape(&r.key));
                }
                if resources.iter().any(|r| r.key == "Grow Wings") {
                    begin(out, id, rev, "ability");
                    out.push_str("<input type=\"hidden\" name=\"ability\" value=\"wings\"><h3>Grow Wings</h3><p>Record a completed flight interval; growing and dismissing each take a standard action.</p>");
                    input(out, "Flight duration (seconds)", "seconds", "60", "number");
                    check(out, "Wearing armor or restrictive clothing", "restricted");
                    check(out, "Grappling when growing wings", "grappling");
                    out.push_str("<button>Record flight time</button></form>");
                }
            }
            Err(e) => {
                let _ = write!(out, "<p class=\"error\">{}</p>", escape(&e));
            }
        }
        match engine.class_feature_values(d) {
            Ok(features) => {
                for f in features {
                    let _ = write!(
                        out,
                        "<details><summary>{} · {}</summary><dl>",
                        escape(&f.class_id),
                        escape(&f.name)
                    );
                    if let Some(classification) = &f.classification {
                        let _=write!(out,"<dt>Ability classification</dt><dd>{}</dd><dt>Classification source</dt><dd>{}</dd>",classification.kind.label(),escape(&classification.source));
                    } else {
                        out.push_str("<dt>Ability classification</dt><dd>Not yet transcribed</dd>");
                    }
                    for (key, n) in f.values {
                        let _ = write!(
                            out,
                            "<dt>{}</dt><dd>{n}</dd>",
                            escape(&key.replace('_', " "))
                        );
                    }
                    out.push_str("</dl>");
                    out.push_str("</details>");
                }
            }
            Err(e) => {
                let _ = write!(out, "<p class=\"error\">{}</p>", escape(&e));
            }
        }
        begin(out, id, rev, "refresh");
        select(
            out,
            "Refresh period",
            "period",
            &[
                ("day", "New daily ability period"),
                ("week", "New weekly ability period"),
                (
                    "spells",
                    "Spells recovered after required rest / preparation",
                ),
            ],
        );
        out.push_str("<button>Refresh resources</button></form>");
        begin(out, id, rev, "advance_class");
        input(
            out,
            "Seconds elapsed for tapestry and exorcism protection",
            "seconds",
            "60",
            "number",
        );
        out.push_str("<button>Advance durations</button></form></section>");
        let castable_tracks: Vec<String> = d
            .advancement
            .iter()
            .flat_map(|f| f.lanes.iter().map(|l| l.class_id.clone()))
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .filter(|track| engine.spell_catalog(d, track).is_ok())
            .collect();
        let has_cast_history = !d.class_play.native_illumination.is_empty()
            || !d.class_play.resources.slots_spent.is_empty()
            || !d.class_play.resources.sudden_spent.is_empty()
            || d.class_play.resources.instant_spent > 0;
        if !castable_tracks.is_empty() || has_cast_history || !show_all {
            out.push_str("<section id=\"cast\"><h2>Cast & record</h2><p>Spell slots, Sudden feats and Instant Metamagic are spent from saved resources. Workbench previews do not spend resources.</p>");
            if castable_tracks.is_empty() {
                out.push_str(
                    "<p class=\"muted\">No spellcasting tracks are active on this character.</p>",
                );
            }
            for track in castable_tracks {
                let Ok(catalog) = engine.spell_catalog(d, &track) else {
                    continue;
                };
                begin(out, id, rev, "cast_record");
                out.push_str("<details><summary>Light and darkness on an object</summary><label>Use<select name=illumination_mode><option value=''>Ordinary spell delivery</option><option value=establish>Establish illumination on an object</option><option value=dispel>Dispel one opposing illumination effect</option></select></label>");
                input(
                    out,
                    "Illumination object actor ID (establish mode)",
                    "illumination_anchor",
                    "",
                    "text",
                );
                input(
                    out,
                    "Opposing illumination casting ID (dispel mode)",
                    "opposing_illumination",
                    "",
                    "text",
                );
                input(
                    out,
                    "Actual object contact and illumination circumstances",
                    "illumination_source",
                    "",
                    "text",
                );
                out.push_str("<p>Supports Light, Daylight, Darkness and Deeper Darkness. The source object must be accessible within touch reach. A dispel attempt spends the casting even if the opposing spell is too powerful. Choose ordinary delivery for familiar or companion sharing.</p></details>");
                checked(
                    out,
                    "Completed non-touch spell targets/includes a perceived foe (ends Walk Unseen)",
                    "invisibility_attack",
                    false,
                );
                if track.eq_ignore_ascii_case("Cleric")
                    && !d.class_play.cleric_preparation_kinds.is_empty()
                {
                    out.push_str("<label>Prepared slot origin<select name=cleric_prepared_origin><option value=''>Ordinary casting (uses recorded ordinary origin when available)</option><option value=ordinary>Recorded ordinary slot</option><option value=domain>Recorded domain slot</option></select></label>");
                    input(
                        out,
                        "Actual prepared-slot spending source",
                        "cleric_prepared_source",
                        "",
                        "text",
                    );
                }

                if track.eq_ignore_ascii_case("Cleric") {
                    out.push_str("<details><summary>Cleric spontaneous conversion payment</summary><p>Choose the resulting cure/inflict spell, or the selected domain spell if Spontaneous Domain Casting replaced that ability. Supply a prepared ordinary-slot spell of the same or higher level below; record preparation origins first. Leave blank for normal prepared casting. The selected domain's level is used even if this spell has another ordinary Cleric level. Ordinary metamagic requires a sufficiently high sacrifice and spontaneous casting time; sharing and alternate payment/delivery combinations remain unsupported.</p>");
                    input(
                        out,
                        "Ordinary prepared spell to surrender",
                        "domain_sacrifice",
                        "",
                        "text",
                    );
                    input(
                        out,
                        "Actual conversion and payment source",
                        "domain_conversion_source",
                        "",
                        "text",
                    );
                    out.push_str("<label>Sudden conversion timing ruling<select name=domain_sudden_timing><option value=''>No Sudden application</option><option value=no_delay>No additional spontaneous delay</option><option value=delay>Apply spontaneous delay</option></select></label>");
                    input(
                        out,
                        "Source of Sudden conversion-time ruling",
                        "domain_sudden_source",
                        "",
                        "text",
                    );
                    out.push_str("</details>");
                }

                if d.class_play.ordinary_familiar_health.keys().any(|target| {
                    d.class_play
                        .tactics
                        .encounter_familiars
                        .get(target)
                        .is_some_and(|(master, _)| master == "self")
                }) {
                    input(
                        out,
                        "Designate familiar as toucher at casting (optional actor ID)",
                        "familiar_toucher",
                        "",
                        "text",
                    );
                    check(
                        out,
                        "Master and familiar are actually in contact at the time of casting",
                        "familiar_touch_contact",
                    );
                    out.push_str("<p>Familiar touch delivery uses the held-touch form with actual external standard-action evidence. Ordinary corporeal unwilling targets use the familiar attack fields; exceptional defenses remain incomplete. Do not combine designation with Share Spells modes. Another master spell dissipates the assigned charge.</p>");
                    out.push_str("<label>Ordinary familiar spell delivery<select name=familiar_spell><option value=''>Ordinary casting</option><option value=share_self>Cast on self and share within five feet</option><option value=personal_instead>Cast Personal spell on familiar by touch instead</option></select></label><p>Share Self can include distinct animal companion and mount recipients in the same casting. Personal Instead selects one recipient.</p>");
                }
                if d.animal_companion.is_some() && !d.class_play.animal_companion_retired {
                    out.push_str("<label>Animal companion spell delivery<select name=companion_spell><option value=''>Ordinary casting</option><option value=share_self>Cast on self and share within five feet</option><option value=personal_instead>Cast Personal spell on companion by touch instead</option></select></label>");
                }
                if d.class_play.paladin_mount.is_some() {
                    out.push_str("<label>Special mount spell delivery<select name=mount_spell><option value=''>Ordinary casting</option><option value=share_self>Cast on self and share with called mount within five feet</option><option value=personal_instead>Cast Personal spell on called mount by touch instead</option></select></label>");
                    if d.animal_companion.is_some() && !d.class_play.animal_companion_retired {
                        out.push_str("<p>Select Share Self for both recipients to pay for one casting and share independently with each. Personal Instead selects one recipient.</p>");
                    }
                }
                let _=write!(out,"<h3>{}</h3><input type=\"hidden\" name=\"track\" value=\"{}\"><label>Spell<select name=\"spell\">",escape(&track),escape(&track));
                for s in catalog.iter().filter(|s| s.known && !s.prohibited) {
                    let _ = write!(
                        out,
                        "<option value=\"{}\">{} · level {}</option>",
                        escape(&s.spell),
                        escape(&s.spell),
                        s.level
                    );
                }
                if track.eq_ignore_ascii_case("Cleric") {
                    for record in d
                        .class_play
                        .cleric_preparation_kinds
                        .values()
                        .filter(|record| {
                            record.domain > 0
                                && !catalog.iter().any(|spell| {
                                    spell.known
                                        && !spell.prohibited
                                        && spell.spell.eq_ignore_ascii_case(&record.spell)
                                })
                        })
                    {
                        let _=write!(out,"<option value=\"{}\">{} · domain preparation level {} · choose recorded domain slot</option>",escape(&record.spell),escape(&record.spell),record.level);
                    }
                }
                out.push_str("</select></label><label>Target for Surprise Casting<select name=cast_target><option value=\"\">No specific target</option>");
                for target in d.class_play.actors.keys() {
                    let _ = write!(out, "<option>{}</option>", escape(target));
                }
                out.push_str(
            "</select></label><details><summary>Metamagic payment</summary><div class=\"grid\">",
        );
                for rule in [
                    "empower", "enlarge", "extend", "maximize", "silent", "still", "widen",
                    "quicken",
                ] {
                    let _ = write!(out, "<fieldset><legend>{rule}</legend>");
                    check(out, "Apply feat", &format!("apply_{rule}"));
                    check(out, "Use Sudden feat", &format!("sudden_{rule}"));
                    out.push_str("</fieldset>");
                }
                select(
                    out,
                    "Instant Metamagic (if acquired)",
                    "instant",
                    &[
                        ("", "None"),
                        ("empower", "Empower"),
                        ("enlarge", "Enlarge"),
                        ("extend", "Extend"),
                        ("maximize", "Maximize"),
                        ("silent", "Silent"),
                        ("still", "Still"),
                        ("widen", "Widen"),
                        ("quicken", "Quicken"),
                    ],
                );
                out.push_str("</div></details>");
                if engine.class_feature_values(d).is_ok_and(|fs| {
                    fs.iter().any(|f| {
                        f.class_id.eq_ignore_ascii_case("Duskblade")
                            && f.resolution == Some(FeatureResolution::QuickCast)
                    })
                }) {
                    check(out, "Use Quick Cast (swift action)", "quick_cast");
                }
                if engine
                    .class_magic_entity(&track)
                    .and_then(|e| e.metadata.class_magic.as_ref())
                    .is_some_and(|m| m.cloaked_casting)
                {
                    check(
                        out,
                        "Affected foe is denied its Dexterity bonus (Cloaked Casting)",
                        "target_denied_dex",
                    );
                    input(
                        out,
                        "Additional qualifying affected foes: actor=source; actor=source",
                        "cloaked_target_sources",
                        "",
                        "text",
                    );
                }
                out.push_str("<button>Cast &amp; spend resources</button></form>");
            }
            if !d.class_play.native_illumination.is_empty() {
                out.push_str(
                    "<details><summary>Illumination sources and dispel outcomes</summary>",
                );
                for record in d.class_play.native_illumination.values() {
                    let active =
                        record.ended.is_none() && record.expires > d.class_play.encounter.seconds;
                    let _ = write!(
                        out,
                        "<p>{}: object {}, active {}, seconds {} through {}. {}</p>",
                        escape(&record.casting),
                        escape(&record.anchor),
                        active,
                        record.started,
                        record.expires,
                        escape(&record.source)
                    );
                    if let Some((seconds, reason)) = &record.ended {
                        let _ = write!(out, "<p>Ended at {}: {}</p>", seconds, escape(reason));
                    }
                    if active {
                        begin(out, id, rev, "dismiss_native_illumination");
                        input(
                            out,
                            "Illumination casting to dismiss",
                            "casting",
                            &record.casting,
                            "text",
                        );
                        input(out, "Actual dismissal circumstances", "source", "", "text");
                        out.push_str(
                            "<button>Dismiss illumination · standard action</button></form>",
                        );
                    }
                }
                for record in d.class_play.light_dispels.values() {
                    let _=write!(out,"<p>{} against {}: spell level {} + aura {} versus {}; dispelled {}. {}</p>",escape(&record.counter_casting),escape(&record.target_casting),record.effective_level,record.aura_bonus,record.target_level,record.dispelled,escape(&record.source));
                }
                out.push_str("</details>");
            }
            out.push_str("<details><summary>Saved spell expenditure</summary><ul>");
            for (track, slots) in &d.class_play.resources.slots_spent {
                for (level, spent) in slots {
                    let _ = write!(
                        out,
                        "<li>{}: level {} · {} slots spent</li>",
                        escape(track),
                        level,
                        spent
                    );
                }
            }
            for (feat, spent) in &d.class_play.resources.sudden_spent {
                let _ = write!(
                    out,
                    "<li>Sudden {}: {} uses spent today</li>",
                    escape(feat),
                    spent
                );
            }
            let _ = write!(
                out,
                "<li>Instant Metamagic: {} uses spent today</li></ul></details></section>",
                d.class_play.resources.instant_spent
            );
        }
        if d.level_in_class("Sacred Exorcist") > 0 {
            out.push_str("<section><h2>Sacred Exorcist</h2>");
            begin(out, id, rev, "ability");
            out.push_str("<input type=\"hidden\" name=\"ability\" value=\"exorcism\"><h3>Exorcism</h3><div class=\"grid\">");
            for (label, name, val, kind) in [
                ("Victim ID", "victim", "", "text"),
                ("Possessor ID", "possessor", "", "text"),
                ("Your d20", "roll", "10", "number"),
                ("Possessor Hit Dice", "hd", "1", "number"),
                ("Possessor Charisma score", "cha", "10", "number"),
            ] {
                input(out, label, name, val, kind);
            }
            out.push_str("</div><button>Resolve full-round exorcism</button></form><h3>Protected victims</h3><ul>");
            for (victim, possessors) in &d.class_play.resources.exorcised {
                for (possessor, time) in possessors {
                    let _ = write!(
                        out,
                        "<li>{} protected from {} for {} seconds</li>",
                        escape(victim),
                        escape(possessor),
                        time
                    );
                }
            }
            out.push_str("</ul>");
            begin(out, id, rev, "ability");
            out.push_str("<input type=\"hidden\" name=\"ability\" value=\"defense\"><h3>Situational modifiers</h3>");
            select(
                out,
                "Target kind",
                "target_kind",
                &[
                    ("other", "Other"),
                    ("undead", "Undead"),
                    ("evil_outsider", "Evil outsider"),
                ],
            );
            check(
                out,
                "Consecrated Presence suppressed by Desecrate",
                "desecrated",
            );
            out.push_str("<button>Resolve modifiers</button></form></section>");
        }
        if d.level_in_class("Incantatrix") >= 2 {
            out.push_str("<section><h2>Incantatrix metamagic</h2><p>Each legal attempt spends one use, even on failure. The two abilities have independent daily pools.</p>");
            begin(out, id, rev, "metamagic_use");
            select(
                out,
                "Ability",
                "mode",
                &[
                    ("cooperative", "Cooperative Metamagic"),
                    ("effect", "Metamagic Effect"),
                ],
            );
            input(out, "Spell name", "spell", "", "text");
            input(
                out,
                "Original caster's spell list",
                "spell_list",
                "Wizard",
                "text",
            );
            select(
                out,
                "Apply metamagic",
                "apply",
                &[
                    ("extend", "Extend"),
                    ("empower", "Empower"),
                    ("maximize", "Maximize"),
                    ("enlarge", "Enlarge"),
                    ("widen", "Widen"),
                    ("persistent", "Persistent"),
                ],
            );
            out.push_str("<fieldset><legend>Already applied metamagic</legend>");
            for rule in [
                "extend",
                "empower",
                "maximize",
                "enlarge",
                "widen",
                "persistent",
                "silent",
                "still",
                "quicken",
            ] {
                check(out, rule, &format!("existing_{rule}"));
            }
            out.push_str("</fieldset>");
            input(
                out,
                "Spellcraft d20 (blank = take 10)",
                "roll",
                "",
                "number",
            );
            for (label, key) in [
                ("Threatened", "threatened"),
                ("Distracted", "distracted"),
                ("Adjacent to caster or effect", "adjacent"),
                ("Within the existing effect", "within"),
                ("Willing allied caster", "willing"),
                ("Action readied for ally's casting", "readied"),
                ("Spell effect already ongoing", "ongoing"),
            ] {
                check(out, label, key);
            }
            out.push_str("<button>Resolve &amp; spend an attempt</button></form></section>");
        }
        super::item_forms::render(out, id, d, engine);
    }
    if show_defenses {
        super::defense_forms::render(out, id, d);
    }
    if show_casting && d.level_in_class("War Weaver") > 0 {
        out.push_str("<section><h2>Eldritch Tapestry</h2>");
        begin(out, id, rev, "ability");
        out.push_str("<input type=\"hidden\" name=\"ability\" value=\"tapestry\"><p>A successful new weave replaces the old tapestry and its dormant spells. Failure leaves the existing tapestry intact.</p>");
        input(
            out,
            "Arcane casting track",
            "track",
            d.class_play
                .resources
                .tapestry
                .as_ref()
                .map(|t| t.casting_track.as_str())
                .unwrap_or("Warmage"),
            "text",
        );
        targets(out, "members_", d, &[], None);
        input(
            out,
            "Craft (Weaving) d20 (blank = take 10)",
            "roll",
            "",
            "number",
        );
        for (label, key) in [("Threatened", "threatened"), ("Distracted", "distracted")] {
            check(out, label, key);
        }
        out.push_str("<button>Weave tapestry · 10 minutes</button></form>");
        if let Some(t) = &d.class_play.resources.tapestry {
            let _ = write!(
                out,
                "<p>{} allies connected; {} seconds remain; {} dormant spells.</p>",
                t.members.len(),
                t.remaining_seconds,
                t.stored.len()
            );
            if d.level_in_class("War Weaver") >= 2 {
                begin(out, id, rev, "store_weaving");
                input(out, "Spell to store", "spell", "", "text");
                out.push_str("<label><input type=\"checkbox\" name=\"spellguard_touch\">Spellguard defensive personal arcane spell</label>");
                targets(out, "", d, &t.members, None);
                out.push_str("<p>Recipient range is checked at release. Components and XP are paid now for the selected recipients.</p><button>Cast into quiescent weaving</button></form>");
            }
            if !t.stored.is_empty() {
                begin(out, id, rev, "release_weaving");
                for (i, s) in t.stored.iter().enumerate() {
                    let _=write!(out,"<fieldset><legend>{}: {}</legend><p>CL {}; DC {}; range {:?}, {} feet; duration {}</p>",i+1,escape(&s.spell),s.caster_level,s.save_dc,s.range,s.range_feet.map(|n|n.to_string()).unwrap_or_else(||"unavailable".into()),escape(s.duration.as_deref().unwrap_or("Unavailable")));
                    targets(
                        out,
                        &format!("s{i}_"),
                        d,
                        &s.targets.recipients,
                        s.targets.choice.as_deref(),
                    );
                    out.push_str("</fieldset>");
                }
                out.push_str("<button>Release ALL stored spells · move action</button></form>");
            }
        }
        out.push_str("</section>");
    }
}
pub(super) fn execute(
    engine: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> Result<PlayResult, String> {
    match value(f, "op")? {
        "dismiss_native_illumination" => {
            engine.dismiss_native_illumination(d, value(f, "casting")?, value(f, "source")?)
        }
        "communication_rushed_diplomacy" => engine.rushed_communication_diplomacy(
            d,
            &pcgen_core::social::RushedDiplomacyRequest {
                event: value(f, "event")?.into(),
                target: value(f, "target")?.into(),
                die: number(f, "die")?,
                initial: serde_json::from_value(serde_json::Value::String(
                    value(f, "initial")?.into(),
                ))
                .map_err(|_| "Invalid initial attitude")?,
                target_languages: value(f, "target_languages")?
                    .split(',')
                    .map(|language| language.trim().into())
                    .collect(),
                audible: f.contains_key("audible"),
                actual_context: f.contains_key("actual_context"),
                source: value(f, "source")?.into(),
            },
        ),
        "physical_power_mantle" => engine.activate_physical_power_mantle(
            d,
            serde_json::from_value(serde_json::Value::String(
                value(f, "physical_ability")?.into(),
            ))
            .map_err(|_| "Invalid physical ability")?,
            value(f, "source")?,
            f.contains_key("actual_action"),
        ),
        "divine_mind_sense" => engine.select_divine_mind_sense(
            d,
            serde_json::from_value(serde_json::Value::String(value(f, "sense_choice")?.into()))
                .map_err(|_| "Invalid mantle sense choice")?,
            value(f, "source")?,
        ),
        "ardent_sense" => engine.select_ardent_sense(
            d,
            serde_json::from_value(serde_json::Value::String(value(f, "sense_choice")?.into()))
                .map_err(|_| "Invalid mantle sense choice")?,
            value(f, "source")?,
        ),
        "divine_mind_sense_visibility" => engine.divine_mind_sense_visibility(
            d,
            value(f, "target")?,
            f.get("light_source")
                .map(|value| value.trim())
                .filter(|value| !value.is_empty()),
            number(f, "bright")?,
            number(f, "shadowy")?,
            false,
            f.contains_key("invisible"),
            f.contains_key("otherwise_visible"),
            value(f, "source")?,
        ),
        "energy_mantle_resistance" => engine.activate_energy_mantle_resistance_from_class(
            d,
            serde_json::from_value(serde_json::Value::String(value(f, "energy_type")?.into()))
                .map_err(|_| "Invalid energy type")?,
            value(f, "source")?,
            f.contains_key("actual_action"),
            f.get("energy_class")
                .map(|value| value.trim())
                .filter(|value| !value.is_empty()),
        ),
        "divine_mind_force" => engine.activate_divine_mind_force(
            d,
            value(f, "source")?,
            f.contains_key("actual_action"),
        ),
        "hinder_land_profile" | "hinder_queue" | "hinder_clear" | "hinder_land_move" => {
            super::hinder_forms::execute(engine, d, f)
        }
        "dazzling_strike_queue"
        | "dazzling_strike_clear"
        | "ring_the_ear_queue"
        | "ring_the_ear_clear" => super::sensory_ambush_forms::execute(engine, d, f),
        "native_power_manifest" | "native_power_suppression" | "native_power_dismiss" => {
            super::native_powers_forms::execute(engine, d, f)
        }
        "painful_strike_target"
        | "painful_strike_queue"
        | "painful_strike_clear"
        | "lacerate_hands"
        | "lacerate_queue"
        | "lacerate_clear"
        | "lacerate_pickup"
        | "burning_link_record"
        | "burning_link_end"
        | "burning_link_queue"
        | "burning_link_clear" => super::painful_strike_forms::execute(engine, d, f),
        "weaken_heart_queue" | "weaken_heart_clear" | "weaken_heart_check" => {
            super::weaken_heart_forms::execute(engine, d, f)
        }
        "shuriken_stock"
        | "shuriken_attack"
        | "shuriken_external_throw"
        | "shuriken_recover"
        | "flurry_of_throws" => super::shuriken_forms::execute(engine, d, f),
        "attack_ward_record" | "attack_ward_end" => super::shuriken_forms::execute(engine, d, f),
        "five_foot_step" => super::shuriken_forms::execute(engine, d, f),
        "ordinary_defensive_queue"
        | "ordinary_defensive_clear"
        | "ordinary_injury_queue"
        | "ordinary_injury_clear"
        | "ordinary_distraction_queue"
        | "ordinary_distraction_clear" => super::ordinary_casting_forms::execute(engine, d, f),
        "repose_declare" | "repose_clear" => super::repose_forms::execute(engine, d, f),
        "consumption_wound_reaction" => super::consumption_mantle_forms::execute(engine, d, f),
        "pain_mantle_activate" => super::pain_mantle_forms::execute(engine, d, f),
        "loyal_death_declare"
        | "loyal_death_spell"
        | "loyal_death_redirect"
        | "loyal_death_order"
        | "loyal_death_clear"
        | "loyal_death_settle" => super::loyal_death_forms::execute(engine, d, f),
        "fate_mantle_check"
        | "fate_mantle_melee_queue"
        | "fate_mantle_melee_clear"
        | "fate_concentration_queue"
        | "fate_concentration_clear"
        | "fate_mental_check" => super::fate_granted_forms::execute(engine, d, f),
        "sunder_register" | "sunder_defending_weapon" | "sunder_attack" => {
            super::sunder_forms::execute(engine, d, f)
        }
        "fate_campaign_day" | "fate_aura_queue" | "fate_aura_cancel" => {
            super::fate_aura_forms::execute(engine, d, f)
        }
        "power_manifester_register" | "manifestation_power_register" | "paid_power_attempt" => {
            super::consumption_aura_forms::execute(engine, d, f)
        }
        "corruption_aura_queue" | "corruption_aura_clear" | "corruption_sla_materialize" => {
            super::corruption_aura_forms::execute(engine, d, f)
        }
        "divine_mind_aura_healing" => engine.resolve_divine_mind_aura_healing(
            d,
            value(f, "target")?,
            serde_json::from_value(serde_json::Value::String(value(f, "healing_aura")?.into()))
                .map_err(|_| "Invalid healing aura")?,
            scalar(f, "started")?,
            value(f, "source")?,
            f.contains_key("actual_continuous"),
        ),
        "divine_mind_energy" => engine.select_divine_mind_aura_energy(
            d,
            serde_json::from_value(serde_json::Value::String(value(f, "energy_type")?.into()))
                .map_err(|_| "Invalid energy type")?,
            value(f, "source")?,
            f.contains_key("actual_activation"),
        ),
        "time_mantle_delay_weapon" => engine.delay_time_mantle_weapon_damage(
            d,
            value(f, "hit")?,
            value(f, "source")?,
            f.contains_key("actual_context"),
        ),
        "time_mantle_damage_resolve" => {
            engine.resolve_time_mantle_delayed_damage(d, value(f, "hit")?)
        }
        "loyal_death_time" => engine.declare_loyal_death_time(
            d,
            value(f, "hit")?,
            value(f, "source")?,
            f.contains_key("body_intact"),
        ),
        "time_knight_reconcile" => engine.reconcile_time_knight_resources(
            d,
            value(f, "hit")?,
            serde_json::from_value(serde_json::Value::String(value(f, "choice")?.into()))
                .map_err(|_| "Invalid impact/settlement context choice")?,
            value(f, "source")?,
            f.contains_key("actual_ruling"),
        ),
        "psionic_reserve_record" => engine.record_actual_psionic_reserve(
            d,
            number(f, "available")?,
            value(f, "source")?,
            f.contains_key("actual_reserve"),
        ),
        "psionic_focus_gain" => engine.gain_psionic_focus_with_fate(
            d,
            number(f, "die")?,
            value(f, "source")?,
            f.contains_key("actual_context"),
            f.get("mantle_element")
                .filter(|value| !value.trim().is_empty())
                .map(|value| {
                    serde_json::from_value(serde_json::Value::String(value.clone()))
                        .map_err(|_| "Invalid mantle element")
                })
                .transpose()?,
            f.get("fate_mantle_class")
                .map(|value| value.trim())
                .filter(|value| !value.is_empty()),
        ),
        "divine_mind_fall" => engine.record_divine_mind_fall(
            d,
            value(f, "source")?,
            f.contains_key("actual_gross_violation"),
        ),
        "divine_mind_atonement" => engine.record_divine_mind_atonement(
            d,
            value(f, "source")?,
            f.contains_key("actual_completed_atonement"),
        ),
        "divine_mind_grace_baseline" => engine.record_divine_mind_grace_baseline(
            d,
            scalar(f, "included")?,
            value(f, "source")?,
            f.contains_key("actual_total"),
        ),
        "feint_ac_provenance" => engine.record_feint_ac_provenance(
            d,
            value(f, "target")?,
            scalar(f, "included_dodge")?,
            value(f, "source")?,
            f.contains_key("actual_complete_ac"),
        ),
        "divine_mind_deception_feint" => engine.feint_with_deception_aura_action(
            d,
            value(f, "target")?,
            number(f, "die")?,
            number(f, "opposed_die")?,
            f.contains_key("spend_focus"),
            value(f, "source")?,
            f.contains_key("actual_context"),
            f.get("feint_action")
                .filter(|value| !value.trim().is_empty())
                .map(|value| value.trim()),
        ),
        "planar_aura_pinpoint" => engine.pinpoint_planar_aura_creature(
            d,
            value(f, "event")?,
            value(f, "target")?,
            value(f, "source")?,
            f.contains_key("actual_creature"),
        ),
        "death_aura_observe" => engine.observe_death_aura(
            d,
            value(f, "event")?,
            value(f, "observer")?,
            value(f, "target")?,
            value(f, "source")?,
            f.contains_key("actual_target"),
        ),
        "aura_mindlink_exchange" => engine.record_aura_mindlink_exchange(
            d,
            value(f, "event")?,
            value(f, "sender")?,
            value(f, "recipient")?,
            value(f, "message")?,
            value(f, "source")?,
            f.contains_key("actual_exchange"),
        ),
        "grapple_escape_skill" => {
            let mut opponents = Vec::new();
            for index in 0..16 {
                let key = |suffix: &str| format!("opponent_{index}_{suffix}");
                let actor = f.get(&key("actor")).map(|value| value.trim()).unwrap_or("");
                if actor.is_empty() {
                    continue;
                }
                let die = f
                    .get(&key("die"))
                    .filter(|value| !value.trim().is_empty())
                    .map(|value| value.parse().map_err(|_| "Invalid opponent grapple d20"))
                    .transpose()?;
                let modifier = f
                    .get(&key("modifier"))
                    .filter(|value| !value.trim().is_empty())
                    .map(|value| {
                        value
                            .parse()
                            .map_err(|_| "Invalid opponent grapple modifier")
                    })
                    .transpose()?;
                let mut rerolls = Vec::new();
                let pairs = f.get(&key("rerolls")).map(String::as_str).unwrap_or("");
                if pairs.len() > 2000 {
                    return Err("Tie-break dice entry is too long".into());
                }
                for pair in pairs.split_whitespace() {
                    let (own, other) = pair.split_once('/').ok_or(
                        "Enter tie-break dice as self/opponent pairs, separated by spaces",
                    )?;
                    rerolls.push([
                        own.parse().map_err(|_| "Invalid self tie-break d20")?,
                        other
                            .parse()
                            .map_err(|_| "Invalid opponent tie-break d20")?,
                    ]);
                }
                opponents.push(GrappleEscapeOpponent {
                    rerolls,
                    actor: actor.into(),
                    holding: f.contains_key(&key("holding")),
                    die,
                    modifier,
                });
            }
            engine.escape_grapple_with_skill_from_mantle(
                d,
                &GrappleEscapeRequest {
                    spend_freedom_focus: f.contains_key("spend_freedom_focus"),
                    event: value(f, "event")?.into(),
                    die: number(f, "die")?,
                    opponents,
                    x: scalar(f, "x")?,
                    y: scalar(f, "y")?,
                    destination_clear: f.contains_key("destination_clear"),
                    actual_context: f.contains_key("actual_context"),
                    source: value(f, "source")?.into(),
                },
                f.get("freedom_class")
                    .map(|value| value.trim())
                    .filter(|value| !value.is_empty()),
            )
        }
        "physical_power_check" => engine.resolve_physical_power_check_from_mantle(
            d,
            &pcgen_core::magic::PhysicalPowerCheckRequest {
                resist_bull_rush: f.contains_key("resist_bull_rush"),
                included_earth: f
                    .get("included_earth")
                    .filter(|value| !value.trim().is_empty())
                    .map(|value| value.parse().map_err(|_| "Invalid included earth bonus"))
                    .transpose()?
                    .unwrap_or(0),
                spend_freedom_focus: f.contains_key("spend_freedom_focus"),
                execute_pin_escape: f.contains_key("execute_pin_escape"),
                escape_artist: f.contains_key("escape_artist"),
                resist_or_escape: f.contains_key("resist_or_escape"),
                included_freedom: f
                    .get("included_freedom")
                    .filter(|value| !value.trim().is_empty())
                    .map(|value| value.parse().map_err(|_| "Invalid included Freedom bonus"))
                    .transpose()?
                    .unwrap_or(0),
                event: value(f, "event")?.into(),
                actor: value(f, "actor")?.into(),
                opponent: value(f, "opponent")?.into(),
                grapple: f.contains_key("grapple"),
                die: number(f, "die")?,
                opposed_die: number(f, "opposed_die")?,
                modifier: scalar(f, "modifier")?,
                opposing_modifier: scalar(f, "opposing_modifier")?,
                included_aura: number(f, "included_aura")?,
                strength: number(f, "strength")?,
                opposing_strength: number(f, "opposing_strength")?,
                source: value(f, "source")?.into(),
                actual_context: f.contains_key("actual_context"),
            },
            f.get("freedom_class")
                .map(|value| value.trim())
                .filter(|value| !value.is_empty()),
        ),
        "divine_mind_knowledge" => engine.resolve_mantle_knowledge_with_fate(
            d,
            &pcgen_core::magic::DivineMindKnowledgeRequest {
                spend_knowledge_focus: f.contains_key("spend_knowledge_focus"),
                question: value(f, "question")?.into(),
                actor: value(f, "actor")?.into(),
                skill: value(f, "skill")?.into(),
                die: number(f, "die")?,
                dc: scalar(f, "dc")?,
                actual_ranks: scalar(f, "actual_ranks")?,
                modifier: scalar(f, "modifier")?,
                included_aura: number(f, "included_aura")?,
                source: value(f, "source")?.into(),
                actual_context: f.contains_key("actual_context"),
            },
            f.get("fate_mantle_class")
                .map(|value| value.trim())
                .filter(|value| !value.is_empty()),
        ),
        "divine_mind_ally_perception" => {
            let dc = f
                .get("dc")
                .filter(|value| !value.trim().is_empty())
                .map(|value| value.parse().map_err(|_| "Invalid check DC"))
                .transpose()?;
            engine.resolve_divine_mind_ally_perception(
                d,
                &pcgen_core::magic::DivineMindAllyPerception {
                    included_time_bonus: f
                        .get("included_time_bonus")
                        .filter(|value| !value.trim().is_empty())
                        .map(|value| {
                            value
                                .parse()
                                .map_err(|_| "Invalid included Time-aura initiative bonus")
                        })
                        .transpose()?
                        .unwrap_or(0),
                    event: value(f, "event")?.into(),
                    actor: value(f, "actor")?.into(),
                    kind: serde_json::from_value(serde_json::Value::String(
                        value(f, "check_kind")?.into(),
                    ))
                    .map_err(|_| "Invalid allied perception check")?,
                    die: number(f, "die")?,
                    modifier: scalar(f, "modifier")?,
                    included_morale: number(f, "included_morale")?,
                    other_morale: number(f, "other_morale")?,
                    dc,
                    actual_context: f.contains_key("actual_context"),
                    source: value(f, "source")?.into(),
                },
            )
        }
        "divine_mind_ally_weapon_attack" => {
            let mut traits = Vec::new();
            for (key, kind) in [
                ("bludgeoning", pcgen_core::combat::WeaponTrait::Bludgeoning),
                ("piercing", pcgen_core::combat::WeaponTrait::Piercing),
                ("slashing", pcgen_core::combat::WeaponTrait::Slashing),
            ] {
                if f.contains_key(key) {
                    traits.push(kind);
                }
            }
            engine.resolve_divine_mind_ally_weapon_attack(
                d,
                &pcgen_core::magic::DivineMindAllyWeaponAttack {
                    included_justice_bonus: f
                        .get("included_justice_bonus")
                        .filter(|value| !value.trim().is_empty())
                        .map(|value| {
                            value
                                .parse()
                                .map_err(|_| "Invalid included Justice attack bonus")
                        })
                        .transpose()?
                        .unwrap_or(0),
                    wielded_weapon: f.contains_key("wielded_weapon"),
                    included_pain_bonus: f
                        .get("included_pain_bonus")
                        .filter(|value| !value.trim().is_empty())
                        .map(|value| {
                            value
                                .parse()
                                .map_err(|_| "Invalid included Pain aura damage bonus")
                        })
                        .transpose()?
                        .unwrap_or(0),
                    event: value(f, "event")?.into(),
                    attacker: value(f, "attacker")?.into(),
                    target: value(f, "target")?.into(),
                    die: number(f, "die")?,
                    attack_bonus: scalar(f, "attack_bonus")?,
                    armor_class: scalar(f, "armor_class")?,
                    included_attack_morale: number(f, "included_attack_morale")?,
                    other_attack_morale: number(f, "other_attack_morale")?,
                    included_defense_morale: number(f, "included_defense_morale")?,
                    other_defense_morale: number(f, "other_defense_morale")?,
                    included_damage_morale: number(f, "included_damage_morale")?,
                    other_damage_morale: number(f, "other_damage_morale")?,
                    critical_multiplier: number(f, "critical_multiplier")?,
                    weapon_source: serde_json::from_value(serde_json::Value::String(
                        value(f, "weapon_source")?.into(),
                    ))
                    .map_err(|_| "Invalid physical weapon delivery")?,
                    traits,
                    actual_context: f.contains_key("actual_context"),
                    source: value(f, "source")?.into(),
                },
            )
        }
        "divine_mind_basic_auras" => {
            use pcgen_core::magic::DivineMindAura::*;
            let auras = [
                ("attack", Attack),
                ("defense", Defense),
                ("perception", Perception),
                ("conflict", Conflict),
                ("time", Time),
                ("good", Good),
                ("evil", Evil),
                ("magic", Magic),
                ("law", Law),
                ("chaos", Chaos),
                ("guardian", Guardian),
                ("knowledge", Knowledge),
                ("deception", Deception),
                ("pain_and_suffering", PainAndSuffering),
                ("physical_power", PhysicalPower),
                ("freedom", Freedom),
                ("life", Life),
                ("mental_power", MentalPower),
                ("communication", Communication),
                ("death", Death),
                ("the_planes", ThePlanes),
                ("justice", Justice),
                ("energy", Energy),
                ("creation", Creation),
                ("natural_world", NaturalWorld),
                ("repose", Repose),
                ("force", Force),
            ]
            .into_iter()
            .filter_map(|(key, aura)| f.contains_key(key).then_some(aura))
            .collect::<Vec<_>>();
            let auras = auras
                .into_iter()
                .chain(
                    [
                        ("elements", Elements),
                        ("light_and_darkness", LightAndDarkness),
                        ("corruption_and_madness", CorruptionAndMadness),
                        ("destruction", Destruction),
                        ("fate", Fate),
                        ("consumption", Consumption),
                    ]
                    .into_iter()
                    .filter_map(|(key, aura)| f.contains_key(key).then_some(aura)),
                )
                .collect::<Vec<_>>();
            let started = f
                .get("meditation_started")
                .filter(|value| !value.trim().is_empty())
                .map(|value| value.parse().map_err(|_| "Invalid meditation start second"))
                .transpose()?;
            if value(f, "method")? == "begin_meditation" {
                engine.begin_divine_mind_aura_meditation(
                    d,
                    &auras,
                    value(f, "source")?,
                    f.contains_key("actual_context"),
                )
            } else {
                let energy = if auras.contains(&Energy) {
                    Some(
                        serde_json::from_value(serde_json::Value::String(
                            value(f, "activation_energy")?.into(),
                        ))
                        .map_err(|_| "Select cold, electricity or fire for Energy aura")?,
                    )
                } else {
                    None
                };
                let element = if auras.contains(&Elements) {
                    Some(
                        serde_json::from_value(serde_json::Value::String(
                            value(f, "activation_element")?.into(),
                        ))
                        .map_err(|_| "Select air, earth, fire or water for Elements aura")?,
                    )
                } else {
                    None
                };
                engine.change_divine_mind_auras_with_options(
                    d,
                    &auras,
                    energy,
                    element,
                    value(f, "method")?,
                    started,
                    value(f, "source")?,
                    f.contains_key("actual_context"),
                )
            }
        }
        "divine_mind_aura_meditation_abandon" => {
            engine.abandon_divine_mind_aura_meditation(d, value(f, "source")?)
        }
        "divine_mind_source_alignment" => engine.record_divine_mind_source_alignment(
            d,
            value(f, "actor")?,
            value(f, "alignment")?,
            value(f, "source")?,
            f.contains_key("actual"),
        ),
        "divine_mind_resistance_baseline" => engine.record_divine_mind_resistance_baseline(
            d,
            value(f, "target")?,
            [
                number(f, "fortitude")?,
                number(f, "reflex")?,
                number(f, "will")?,
            ],
            value(f, "source")?,
            f.contains_key("conditional_excluded"),
        ),
        "divine_mind_time_save_baseline" => engine.record_divine_mind_time_save_baseline(
            d,
            value(f, "target")?,
            scalar(f, "included")?,
            value(f, "source")?,
            f.contains_key("actual_total"),
        ),
        "divine_mind_aura_suppression" => engine.record_divine_mind_aura_suppression(
            d,
            f.contains_key("suppressed"),
            value(f, "source")?,
        ),
        "one_round_hail_start" => {
            let armor = ArmorContext {
                armor: serde_json::from_value(serde_json::Value::String(
                    value(f, "one_round_armor")?.into(),
                ))
                .map_err(|_| "Invalid armor")?,
                shield: serde_json::from_value(serde_json::Value::String(
                    value(f, "one_round_shield")?.into(),
                ))
                .map_err(|_| "Invalid shield")?,
                armor_failure: number(f, "one_round_armor_failure")?,
                shield_failure: number(f, "one_round_shield_failure")?,
            };
            let defensive = f
                .get("one_round_defensive_die")
                .filter(|value| !value.trim().is_empty())
                .map(|value| {
                    value
                        .parse()
                        .map_err(|_| "Invalid defensive Concentration d20")
                })
                .transpose()?;
            let injuries = super::forms::activation_injuries(f, "one_round_initial_injury_")?;
            engine.begin_hail_of_stone_with_injuries(
                d,
                &CastRequest {
                    class_id: value(f, "one_round_track")?.into(),
                    spell: "Hail of Stone".into(),
                    armor: Some(armor),
                    ..Default::default()
                },
                f.contains_key("one_round_initial_resolved"),
                defensive,
                &injuries,
            )
        }
        "one_round_injury" => engine.resolve_one_round_casting_injury(
            d,
            value(f, "one_round_casting")?,
            scalar(f, "one_round_injury_index")?,
            number(f, "one_round_injury_die")?,
        ),
        "one_round_distraction" => {
            let kind = serde_json::from_value(serde_json::Value::String(
                value(f, "one_round_distraction_kind")?.into(),
            ))
            .map_err(|_| "Invalid distraction kind")?;
            engine.resolve_one_round_distraction(
                d,
                value(f, "one_round_casting")?,
                value(f, "one_round_distraction_event")?,
                kind,
                value(f, "one_round_distraction_source")?,
                number(f, "one_round_distraction_die")?,
            )
        }
        "one_round_spell_distraction" => engine.resolve_one_round_spell_distraction(
            d,
            value(f, "one_round_casting")?,
            value(f, "one_round_source_casting")?,
            scalar(f, "one_round_source_round")?,
            number(f, "one_round_spell_distraction_die")?,
            f.contains_key("one_round_spell_distraction_confirmed"),
        ),
        "one_round_complete" => {
            let die = f
                .get("one_round_failure_die")
                .filter(|value| !value.trim().is_empty())
                .map(|value| {
                    value
                        .parse()
                        .map_err(|_| "Invalid arcane failure percentile")
                })
                .transpose()?;
            engine.complete_one_round_casting_with_failure(
                d,
                value(f, "one_round_casting")?,
                f.contains_key("one_round_other_resolved"),
                die,
            )
        }
        "one_round_end" => engine.end_one_round_casting(
            d,
            value(f, "one_round_casting")?,
            value(f, "one_round_end_reason")?,
        ),
        "hail_area_allocate" => {
            let recipients = f
                .iter()
                .filter(|(name, _)| name.starts_with("hail_target_"))
                .map(|(_, target)| target.clone())
                .collect();
            engine.allocate_hail_of_stone_area(
                d,
                value(f, "one_round_casting")?,
                scalar(f, "hail_x")?,
                scalar(f, "hail_y")?,
                recipients,
                value(f, "hail_geometry_source")?,
                f.contains_key("hail_footprint_confirmed"),
                f.contains_key("hail_origin_path"),
            )
        }
        "wu_jen_book_access" => engine.record_wu_jen_book_access(
            d,
            value(f, "wu_jen_book")?,
            f.contains_key("wu_jen_book_available"),
            value(f, "wu_jen_book_source")?,
        ),
        "wu_jen_book_capacity" => engine.record_wu_jen_book_capacity(
            d,
            value(f, "wu_jen_book")?,
            number(f, "book_pages")?,
            value(f, "wu_jen_book_source")?,
            f.contains_key("actual_book"),
        ),
        "writing_reconstruction_begin"
        | "writing_reconstruction_abandon"
        | "writing_register"
        | "writing_decipher"
        | "writing_study_begin"
        | "writing_study_complete"
        | "writing_study_abandon"
        | "writing_ink_supply"
        | "writing_inscription_begin"
        | "writing_inscription_abandon" => super::spellbook_learning_forms::execute(engine, d, f),
        "guardian_spirit_queue" => engine.queue_guardian_spirit_spell_save(
            d,
            value(f, "guardian_casting")?,
            number(f, "guardian_die")?,
            f.contains_key("guardian_immediate"),
        ),
        "guardian_spirit_clear" => engine.clear_guardian_spirit_save(d),
        "guardian_spirit_poison_queue" => engine.queue_guardian_spirit_poison_save(
            d,
            scalar(f, "guardian_exposure")?,
            f.contains_key("guardian_secondary"),
            number(f, "guardian_poison_die")?,
            f.contains_key("guardian_poison_immediate"),
        ),
        "guardian_spirit_slippery_queue" => engine.queue_guardian_spirit_slippery_save(
            d,
            value(f, "guardian_retry")?,
            number(f, "guardian_slippery_die")?,
            f.contains_key("guardian_slippery_immediate"),
        ),
        "guardian_spirit_negative_level_queue" => engine.queue_guardian_spirit_negative_level_save(
            d,
            scalar(f, "guardian_negative_level")?,
            number(f, "guardian_negative_die")?,
            f.contains_key("guardian_negative_immediate"),
        ),
        "guardian_spirit_disease_queue" => {
            let index = scalar(f, "guardian_disease")?;
            let die = number(f, "guardian_disease_die")?;
            let immediate = f.contains_key("guardian_disease_immediate");
            if f.contains_key("guardian_disease_extra") {
                engine.queue_guardian_spirit_disease_secondary_save(d, index, die, immediate)
            } else {
                engine.queue_guardian_spirit_disease_save(d, index, die, immediate)
            }
        }
        "wu_jen_taboo_breach" => engine.record_wu_jen_taboo_breach(
            d,
            value(f, "taboo_event")?,
            scalar(f, "taboo_level")?,
            value(f, "taboo_source")?,
            f.contains_key("taboo_confirmed"),
        ),
        "wu_jen_extra_taboo_breach" => engine.record_extra_wu_jen_taboo_breach(
            d,
            value(f, "taboo_event")?,
            scalar(f, "extra_taboo_slot")?,
            value(f, "taboo_source")?,
            f.contains_key("taboo_confirmed"),
        ),
        "watchful_spirit_initiative" => engine.reroll_watchful_spirit_initiative(
            d,
            value(f, "initiative_event")?,
            value(f, "initiative_source")?,
            number(f, "original_die")?,
            number(f, "reroll_die")?,
            f.contains_key("initiative_immediate"),
        ),
        "monk_load"
        | "deflect_arrows"
        | "stunning_fist_declare"
        | "monk_flurry"
        | "empty_body_shunt"
        | "actor_plane"
        | "empty_body_start"
        | "empty_body_end"
        | "monk_communication"
        | "abundant_step"
        | "palm_declare"
        | "palm_blow"
        | "palm_trigger" => super::monk_forms::execute(engine, d, f),
        op if op.starts_with("combat_") => super::combat_forms::execute(engine, d, f),
        op if op.starts_with("tactical_") => super::tactical_forms::execute(engine, d, f),
        op if op.starts_with("necro_") => super::necromancy_forms::execute(engine, d, f),
        "scout_turn_start" => engine.begin_scout_turn(d, value(f, "turn_id")?),
        "scout_battle_save_bind" => engine.bind_scout_battle_save(
            d,
            scalar(f, "included")?,
            scalar(f, "other_competence")?,
            value(f, "source")?,
            f.contains_key("actual_total"),
        ),
        "native_initiative" => engine.record_native_initiative_with_fate(
            d,
            value(f, "initiative_event")?,
            number(f, "initiative_die")?,
            value(f, "initiative_source")?,
            f.get("initiative_fate_class")
                .map(String::as_str)
                .filter(|value| !value.trim().is_empty()),
            f.contains_key("initiative_fate_prior"),
        ),
        "scout_skirmish_movement" => {
            engine.record_scout_skirmish_movement(d, f.contains_key("actual_movement"))
        }
        "scout_turn_end" => engine.end_scout_own_turn(d),
        "ninja_jump" => engine.ninja_jump_check(
            d,
            number(f, "die")?,
            number(f, "jump_dc")?,
            f.contains_key("running_start"),
            f.contains_key("suppressed"),
        ),
        "ninja_ghost_mind" => engine.ninja_ghost_mind(
            d,
            value(f, "casting")?,
            number(f, "die")?,
            f.contains_key("targeted"),
        ),
        "ninja_ghost_sight" => engine.ninja_ghost_sight(
            d,
            value(f, "target")?,
            f.contains_key("ordinary_visibility"),
        ),
        "drain_recovery_choices" => engine.queue_drain_recovery_choices(
            d,
            value(f, "recovery_loss_choices")?
                .lines()
                .map(str::trim)
                .filter(|line| !line.is_empty())
                .map(str::to_owned)
                .collect(),
        ),
        "drain_prepared_choices" => engine.queue_drain_prepared_choices(
            d,
            value(f, "target")?,
            value(f, "prepared_loss_choices")?
                .lines()
                .map(str::trim)
                .filter(|line| !line.is_empty())
                .map(str::to_owned)
                .collect(),
        ),
        "external_spell_effect" => {
            let delivery = if f.contains_key("external_ranged_attack") {
                Some(pcgen_core::spelltheft::ExternalRangedDelivery {
                    target: value(f, "external_target")?.into(),
                    hit: f.contains_key("external_attack_hit"),
                    path: serde_json::from_value(serde_json::Value::String(
                        value(f, "external_attack_path")?.into(),
                    ))
                    .map_err(|_| "Invalid source-to-target path")?,
                })
            } else {
                None
            };
            engine.materialize_external_spell_attempt(
                d,
                value(f, "external_attempt")?,
                delivery.as_ref(),
            )
        }
        "entropic_ranged_spell" => engine.resolve_entropic_ranged_spell(
            d,
            value(f, "incoming_casting")?,
            f.contains_key("requires_ranged_attack"),
            f.contains_key("otherwise_hit"),
            number(f, "ward_percentile")?,
        ),
        "entropic_trail_segment" => {
            engine.record_entropic_trail_segment(d, value(f, "trail_segment")?)
        }
        "entropic_scent" => engine.entropic_scent_interaction(
            d,
            if f.contains_key("scent_tracking") {
                Some(value(f, "trail_segment")?)
            } else {
                None
            },
            f.contains_key("ordinary_scent_success"),
        ),
        "stand_up_prone" => engine.stand_actor_from_prone(
            d,
            value(f, "target")?,
            f.contains_key("move_available"),
            f.contains_key("opportunities_resolved"),
        ),
        "actor_size_category" => engine.record_actor_size_category(
            d,
            value(f, "target")?,
            serde_json::from_value(serde_json::Value::String(value(f, "creature_size")?.into()))
                .map_err(|_| "Invalid creature size category")?,
        ),
        "timed_level_restoration" => engine.record_timed_level_restoration(
            d,
            value(f, "target")?,
            value(f, "restoration_source")?,
            f.contains_key("completed_restoration"),
        ),
        "vitriolic_acid" => engine.resolve_vitriolic_acid(
            d,
            value(f, "acid_casting")?,
            [number(f, "acid_die_one")?, number(f, "acid_die_two")?],
            None,
        ),
        "record_move_action" => {
            engine.record_spent_move_action(d, f.contains_key("actual_move_action"))
        }
        "lower_spell_resistance" => {
            engine.lower_own_spell_resistance(d, f.contains_key("standard_available"))
        }
        "swashbuckler_dodge_target" => engine.designate_swashbuckler_dodge(
            d,
            value(f, "target")?,
            f.contains_key("during_action"),
        ),
        "native_melee_flank" => engine.queue_native_melee_flank(
            d,
            value(f, "target")?,
            f.contains_key("qualifying_flank"),
            number(f, "included_flank_bonus")?,
        ),
        "phantom_threat_flank" => engine.queue_phantom_threat_flank(
            d,
            value(f, "target")?,
            f.contains_key("anti_flanking_resolved"),
            number(f, "included_flank_bonus")?,
        ),
        "favored_spirits_begin"
        | "favored_spirits_complete"
        | "favored_spirits_injury"
        | "favored_spirits_manage" => super::favored_spirits_forms::execute(engine, d, f),
        "native_xp_initialize" | "native_xp_change" | "native_xp_rebind" => {
            super::experience_forms::execute(engine, d, f)
        }
        "augment_familiar_guide" => engine.guide_augment_familiar(
            d,
            value(f, "casting")?,
            value(f, "source")?,
            f.contains_key("suppressed"),
        ),
        "augment_familiar_maintain" => engine.maintain_augment_familiar(d, value(f, "casting")?),
        "augment_familiar_grapple_maintain" => {
            engine.maintain_grappled_augment_familiar(d, value(f, "casting")?, number(f, "die")?)
        }
        "augment_familiar_environment" => engine.resolve_augment_familiar_environment(
            d,
            value(f, "casting")?,
            value(f, "event")?,
            serde_json::from_value(serde_json::Value::String(value(f, "environment")?.into()))
                .map_err(|_| "Invalid distraction kind")?,
            value(f, "source")?,
            number(f, "die")?,
        ),
        "augment_familiar_spell_distraction" => engine.resolve_augment_familiar_spell_distraction(
            d,
            value(f, "casting")?,
            value(f, "source_casting")?,
            number(f, "round")?,
            number(f, "die")?,
        ),
        "familiar_resistance_baseline" => engine.record_familiar_resistance_baseline(
            d,
            value(f, "target")?,
            [
                number(f, "fortitude_resistance")?,
                number(f, "reflex_resistance")?,
                number(f, "will_resistance")?,
            ],
            value(f, "source")?,
            f.contains_key("native_bonus_excluded"),
        ),
        "familiar_enhancement_baseline" => engine.record_familiar_enhancement_baseline(
            d,
            value(f, "target")?,
            [
                number(f, "strength_enhancement")?,
                number(f, "dexterity_enhancement")?,
                number(f, "constitution_enhancement")?,
            ],
            value(f, "source")?,
            f.contains_key("native_bonus_excluded"),
        ),
        "augment_familiar_injury" => engine.resolve_augment_familiar_injury(
            d,
            value(f, "casting")?,
            scalar(f, "injury")?,
            number(f, "die")?,
        ),
        "augment_familiar_stop" => {
            engine.stop_augment_familiar_concentration(d, value(f, "casting")?)
        }
        "native_melee_flank_clear" => engine.clear_native_melee_flank(d),
        "swashbuckler_lucky_attack" => engine.queue_swashbuckler_lucky_attack(
            d,
            value(f, "target")?,
            serde_json::from_value(serde_json::Value::String(value(f, "lucky_phase")?.into()))
                .map_err(|_| "Invalid Lucky attack-roll phase")?,
            number(f, "lucky_reroll")?,
        ),
        "swashbuckler_lucky_attack_clear" => engine.clear_swashbuckler_lucky_attack(d),
        "swashbuckler_lucky_save" => engine.queue_swashbuckler_lucky_save(
            d,
            value(f, "lucky_save_casting")?,
            serde_json::from_value(serde_json::Value::String(
                value(f, "lucky_save_kind")?.into(),
            ))
            .map_err(|_| "Invalid Lucky save kind")?,
            number(f, "lucky_save_reroll")?,
        ),
        "swashbuckler_lucky_save_clear" => engine.clear_swashbuckler_lucky_save(d),
        "swashbuckler_lucky_slippery" => engine.queue_swashbuckler_lucky_slippery(
            d,
            value(f, "retry")?,
            number(f, "lucky_reroll")?,
        ),
        "swashbuckler_lucky_poison" => engine.queue_swashbuckler_lucky_poison(
            d,
            scalar(f, "lucky_poison_index")?,
            f.contains_key("lucky_poison_secondary"),
            number(f, "lucky_poison_reroll")?,
        ),
        "swashbuckler_lucky_check" => engine.resolve_swashbuckler_lucky_check(
            d,
            &pcgen_core::tactics::LuckyCheckRequest {
                event: value(f, "lucky_check_event")?.into(),
                kind: serde_json::from_value(serde_json::Value::String(
                    value(f, "lucky_check_kind")?.into(),
                ))
                .map_err(|_| "Invalid Lucky check kind")?,
                subject: value(f, "lucky_check_subject")?.into(),
                dc: scalar(f, "lucky_check_dc")?,
                original: number(f, "lucky_check_original")?,
                reroll: number(f, "lucky_check_reroll")?,
            },
        ),
        "swashbuckler_melee_defense" => {
            let mut traits = Vec::new();
            for (key, kind) in [
                ("bludgeoning", pcgen_core::combat::WeaponTrait::Bludgeoning),
                ("piercing", pcgen_core::combat::WeaponTrait::Piercing),
                ("slashing", pcgen_core::combat::WeaponTrait::Slashing),
            ] {
                if f.contains_key(key) {
                    traits.push(kind);
                }
            }
            engine.resolve_swashbuckler_melee_defense(
                d,
                &pcgen_core::tactics::SwashbucklerDefenseRequest {
                    event: value(f, "event")?.into(),
                    attacker: value(f, "attacker")?.into(),
                    die: number(f, "die")?,
                    attack_bonus: scalar(f, "attack_bonus")?,
                    supplied_ac: scalar(f, "supplied_ac")?,
                    included_class_bonus: scalar(f, "included_class_bonus")?,
                    denied_dexterity: f.contains_key("denied_dexterity"),
                    traits,
                    source: value(f, "source")?.into(),
                    actual_attack_and_defenses: f.contains_key("actual_attack_and_defenses"),
                },
            )
        }
        "swashbuckler_dodge_defense" => engine.resolve_swashbuckler_dodge_defense(
            d,
            value(f, "attacker")?,
            f.contains_key("melee_attack"),
            f.contains_key("denied_dexterity"),
        ),
        "restored_spell_resistance" => engine.resolve_restored_spell_resistance(
            d,
            value(f, "sr_casting")?,
            value(f, "target")?,
            f.get("restored_sr_die")
                .filter(|value| !value.trim().is_empty())
                .map(|value| value.parse::<u32>())
                .transpose()
                .map_err(|_| "Invalid restored SR d20")?,
            f.contains_key("external_resistance_up"),
        ),
        "encounter_familiar" => engine.record_encounter_familiar(
            d,
            value(f, "master")?,
            value(f, "familiar")?,
            value(f, "relationship_source")?,
        ),
        "ordinary_familiar_hp" => engine.synchronize_ordinary_familiar_health(
            d,
            value(f, "familiar")?,
            value(f, "source")?,
            f.contains_key("ordinary_confirmed"),
        ),
        "familiar_attack_terms" => engine.explain_familiar_natural_attack(d, value(f, "familiar")?),
        "familiar_touch_attack_terms" => engine.explain_familiar_touch_attack(
            d,
            value(f, "familiar")?,
            f.contains_key("use_finesse"),
        ),
        "familiar_finesse_fact" => engine.record_familiar_finesse(
            d,
            value(f, "familiar")?,
            f.contains_key("has_finesse"),
            value(f, "source")?,
        ),
        "familiar_touch_object_contact" => engine.record_familiar_ineligible_object_contact(
            d,
            value(f, "object")?,
            value(f, "event")?,
            value(f, "source")?,
            f.contains_key("actual_contact"),
            serde_json::from_value(serde_json::Value::String(value(f, "physical_path")?.into()))
                .map_err(|_| "Invalid familiar contact path")?,
        ),
        "familiar_save_terms" => engine.explain_familiar_saves(d, value(f, "familiar")?),
        "familiar_growth_sync" => {
            let intelligence = f
                .get("included_intelligence")
                .filter(|text| !text.trim().is_empty());
            let armor = f
                .get("included_familiar_armor")
                .filter(|text| !text.trim().is_empty());
            let included=match (intelligence,armor) {
                (None,None)=>None,
                (Some(intelligence),Some(armor))=>Some((intelligence.parse().map_err(|_|"Invalid included Intelligence base")?,armor.parse().map_err(|_|"Invalid included familiar armor adjustment")?)),
                _=>return Err("Supply both included growth components or leave both blank to reuse a current binding".into()),
            };
            engine.synchronize_familiar_growth(
                d,
                value(f, "familiar")?,
                included,
                value(f, "source")?,
                f.contains_key("native_adjustments_excluded"),
            )
        }
        "familiar_master_level" => engine.record_external_familiar_master_level(
            d,
            value(f, "master")?,
            number(f, "effective_familiar_level")?,
            value(f, "source")?,
        ),
        "familiar_save_sync" => {
            let fields = [
                f.get("fortitude_included_base"),
                f.get("reflex_included_base"),
                f.get("will_included_base"),
            ];
            let blank = fields
                .iter()
                .filter(|value| value.is_none_or(|text| text.trim().is_empty()))
                .count();
            let included = if blank == 3 {
                None
            } else if blank == 0 {
                Some([
                    scalar(f, "fortitude_included_base")?,
                    scalar(f, "reflex_included_base")?,
                    scalar(f, "will_included_base")?,
                ])
            } else {
                return Err("Supply all three included base saves or leave all three blank to use a current stored binding".into());
            };
            engine.synchronize_familiar_saves(
                d,
                value(f, "familiar")?,
                included,
                value(f, "source")?,
                f.contains_key("native_modifiers_excluded"),
            )
        }
        "familiar_master_base_saves" => engine.record_familiar_master_base_saves(
            d,
            value(f, "master")?,
            [
                scalar(f, "fortitude_base")?,
                scalar(f, "reflex_base")?,
                scalar(f, "will_base")?,
            ],
            value(f, "source")?,
            f.contains_key("base_only"),
        ),
        "hexblade_familiar_bind" => {
            engine.bind_hexblade_familiar_actor(d, value(f, "familiar")?, value(f, "source")?)
        }
        "confusion_cannot_act" => {
            engine.confusion_cannot_act(d, f.contains_key("required_action_impossible"))
        }
        "confusion_turn" => engine.record_confusion_turn(d, number(f, "confusion_percentile")?),
        "magic_missile_allocate" => {
            let mut source_paths = BTreeMap::new();
            for line in f
                .get("missile_source_paths")
                .map(String::as_str)
                .unwrap_or("")
                .lines()
                .map(str::trim)
                .filter(|line| !line.is_empty())
            {
                let (target, path) = line
                    .split_once('|')
                    .ok_or("Each external missile path must be target ID | path")?;
                if target.trim().is_empty() {
                    return Err("External missile path needs a target ID".into());
                }
                let path = serde_json::from_value(serde_json::Value::String(path.trim().into()))
                    .map_err(|_| "Invalid external missile path")?;
                if source_paths
                    .insert(target.trim().to_string(), path)
                    .is_some()
                {
                    return Err("Supply each external missile target path only once".into());
                }
            }
            engine.allocate_magic_missiles(
                d,
                value(f, "missile_casting")?,
                pcgen_core::combat::MagicMissileAllocation {
                    targets: value(f, "missile_targets")?
                        .lines()
                        .map(str::trim)
                        .filter(|line| !line.is_empty())
                        .map(str::to_owned)
                        .collect(),
                    shielded_targets: value(f, "missile_shielded")?
                        .lines()
                        .map(str::trim)
                        .filter(|line| !line.is_empty())
                        .map(str::to_owned)
                        .collect(),
                    source_paths,
                },
                f.contains_key("visible_targets"),
                f.contains_key("shield_status_resolved"),
            )
        }
        "shield_dismiss" => engine.dismiss_native_shield(
            d,
            value(f, "shield_casting")?,
            f.contains_key("standard_available"),
            f.contains_key("gesture_available"),
        ),
        "confusion_approach" => engine.approach_confusion_caster(
            d,
            &pcgen_core::combat::ConfusionApproach {
                x: scalar(f, "approach_x")?,
                y: scalar(f, "approach_y")?,
                path_feet: number(f, "approach_feet")?,
                weapon_attack_impossible: f.contains_key("weapon_attack_impossible"),
                move_available: f.contains_key("move_available"),
                clear_land_path: f.contains_key("clear_land_path"),
                opportunities_resolved: f.contains_key("opportunities_resolved"),
            },
        ),
        "confusion_flee" => engine.flee_confusion_caster(
            d,
            &pcgen_core::combat::ConfusionFlight {
                x: scalar(f, "flee_x")?,
                y: scalar(f, "flee_y")?,
                full_round_available: f.contains_key("full_round_available"),
                clear_visible_land_path: f.contains_key("clear_visible_land_path"),
                maximum_escape_route: f.contains_key("maximum_escape_route"),
                endurance_resolved: f.contains_key("endurance_resolved"),
                opportunities_resolved: f.contains_key("opportunities_resolved"),
            },
        ),
        "confusion_behavior" => {
            let behavior = engine.confusion_behavior(
                d,
                value(f, "target")?,
                number(f, "confusion_percentile")?,
            )?;
            Ok(PlayResult {state:d.class_play.clone(),success:true,facts:vec![format!("Confusion behavior {behavior:?}. If the indicated action is impossible, babble instead. Being attacked overrides the next-turn roll with attacking the attackers while still confused. This query does not execute movement or attacks.")]})
        }
        "warlock_blast_dismiss" => engine.dismiss_warlock_blast_effect(
            d,
            value(f, "blast_casting")?,
            f.contains_key("standard_available"),
            f.contains_key("gesture_available"),
        ),
        "brimstone_burning" => engine.resolve_brimstone_burning(
            d,
            value(f, "target")?,
            [number(f, "burn_die_one")?, number(f, "burn_die_two")?],
            f.get("burn_massive")
                .filter(|value| !value.trim().is_empty())
                .map(|value| value.parse::<u32>())
                .transpose()
                .map_err(|_| "Invalid massive-damage d20")?,
        ),
        "brimstone_extinguish" => engine.extinguish_actor_brimstone(
            d,
            value(f, "target")?,
            f.contains_key("full_round_available"),
        ),
        "brimstone_suppression" => engine.record_brimstone_suppression(
            d,
            value(f, "burn_casting")?,
            f.contains_key("suppressed"),
        ),
        "blind_melee" => engine.queue_blind_melee(
            d,
            value(f, "target")?,
            scalar(f, "blind_die")?,
            f.get("blind_retry")
                .filter(|value| !value.trim().is_empty())
                .map(|value| value.parse::<u32>())
                .transpose()
                .map_err(|_| "Invalid Blind-Fight percentile")?,
        ),
        "ninja_observer" => engine.record_ninja_observer(
            d,
            value(f, "target")?,
            value(f, "source")?,
            f.contains_key("sees_ninja"),
            f.contains_key("nonsighted"),
            f.contains_key("blind_fight"),
            f.contains_key("uncanny_dodge"),
            scalar(f, "dodge_bonus")?,
        ),
        "ninja_ghost_start" => {
            let mode = serde_json::from_value(serde_json::Value::String(value(f, "mode")?.into()))
                .map_err(|_| "Invalid Ninja ghost mode")?;
            engine.activate_ninja_ghost(
                d,
                mode,
                f.contains_key("own_action"),
                f.contains_key("action_available"),
            )
        }
        "ninja_ethereal_move" => engine.ninja_ethereal_move(
            d,
            scalar(f, "x")?,
            scalar(f, "y")?,
            number(f, "path_feet")?,
            f.contains_key("move_available"),
            f.contains_key("no_barrier"),
        ),
        "ninja_ethereal_perception" => engine.ninja_ethereal_perception(
            d,
            value(f, "target")?,
            f.contains_key("ordinary_sight"),
            f.contains_key("ordinary_hearing"),
        ),
        "ninja_ghost_end" => {
            let dice = f
                .get("dice")
                .map(String::as_str)
                .unwrap_or("")
                .split_whitespace()
                .map(|value| value.parse().map_err(|_| "Invalid shunting d6"))
                .collect::<Result<Vec<u32>, _>>()?;
            let massive = f
                .get("massive")
                .filter(|value| !value.trim().is_empty())
                .map(|value| value.parse().map_err(|_| "Invalid massive damage save"))
                .transpose()?;
            engine.end_ninja_ghost(
                d,
                f.contains_key("standard_available"),
                scalar(f, "x")?,
                scalar(f, "y")?,
                f.contains_key("open_space"),
                f.contains_key("nearest"),
                &dice,
                massive,
            )
        }
        "ninja_turn_begin" => engine.begin_ninja_turn(d, value(f, "turn_id")?),
        "reactive_init" => engine.initialize_reactive_actions(d),
        "reactive_begin" => engine.begin_reactive_turn_with_sr_choice(
            d,
            value(f, "turn_id")?,
            f.contains_key("keep_sr_lowered"),
            f.contains_key("sr_standard_available"),
        ),
        "reactive_end" => engine.end_reactive_turn(d),
        "ninja_turn_end" => engine.end_ninja_turn(d),
        "ninja_ghost_strike_start" => {
            engine.activate_ninja_ghost_strike(d, f.contains_key("move_available"))
        }
        "ninja_ghost_strike_external" => {
            engine.consume_external_ninja_ghost_strike(d, value(f, "target")?)
        }
        "poison_attack_reflex" => engine.queue_poison_attack_reflex(d, number(f, "die")?),
        "poison_temporary_condition" => engine.record_poison_temporary_condition(
            d,
            scalar(f, "exposure")?,
            value(f, "condition")?,
            number(f, "remaining_seconds")?,
            value(f, "source")?,
            f.contains_key("actual_effect"),
        ),
        "poison_ability_stage" => {
            let roll = f
                .get("die")
                .filter(|value| !value.trim().is_empty())
                .map(|value| value.parse().map_err(|_| "Invalid poison save d20"))
                .transpose()?;
            let dice = f
                .get("dice")
                .map(String::as_str)
                .unwrap_or("")
                .split_whitespace()
                .map(|value| value.parse().map_err(|_| "Invalid poison damage die"))
                .collect::<Result<Vec<u32>, _>>()?;
            engine.resolve_poison_ability_stage(
                d,
                scalar(f, "exposure")?,
                f.contains_key("secondary"),
                roll,
                &dice,
                scalar(f, "other_bonus")?,
            )
        }
        "ninja_poison_apply" => {
            let percentile = f
                .get("percentile")
                .filter(|value| !value.trim().is_empty())
                .map(|value| value.parse().map_err(|_| "Invalid application percentile"))
                .transpose()?;
            engine.apply_weapon_poison(
                d,
                value(f, "weapon")?,
                pcgen_core::tactics::WeaponPoison {
                    dose_id: value(f, "dose_id")?.into(),
                    name: value(f, "poison_name")?.into(),
                    source: value(f, "poison_source")?.into(),
                    kind: serde_json::from_value(serde_json::Value::String(
                        value(f, "poison_kind")?.into(),
                    ))
                    .map_err(|_| "Invalid weapon poison kind")?,
                },
                percentile,
            )
        }
        "ninja_sudden_strike_clear" => engine.clear_ninja_sudden_strike(d),
        "rogue_sneak_clear" => engine.clear_rogue_sneak_attack(d),
        "lurk_solid_activate" => engine.activate_lurk_solid_strike(
            d,
            number(f, "lurk_points")?,
            value(f, "lurk_source")?,
        ),
        "lurk_power_learn" => engine.learn_lurk_power(
            d,
            number(f, "lurk_learning_level")?,
            value(f, "lurk_power")?,
            scalar(f, "lurk_learning_intelligence")?,
            value(f, "lurk_learning_source")?,
            f.contains_key("lurk_historical_confirmed"),
        ),
        "lurk_solid_end" => engine.end_lurk_solid_strike(d, value(f, "lurk_reason")?),
        "lurk_mental_activate" => engine.activate_lurk_mental_assault(
            d,
            number(f, "lurk_points")?,
            value(f, "lurk_ability")?,
            value(f, "lurk_source")?,
        ),
        "lurk_mental_end" => engine.end_lurk_mental_assault(d, value(f, "lurk_reason")?),
        "lurk_ghost_activate" => engine.activate_lurk_ghost_touch(d, value(f, "lurk_source")?),
        "lurk_deceptive_defense" => engine.record_lurk_deceptive_defense(
            d,
            value(f, "target")?,
            scalar(f, "included_dodge")?,
            f.contains_key("uncanny_dodge"),
            number(f, "effective_rogue_level")?,
            value(f, "source")?,
        ),
        "lurk_deceptive_end" => engine.end_lurk_deceptive(d, value(f, "lurk_reason")?),
        "lurk_ignore_concealment_end" => {
            engine.end_lurk_ignore_concealment(d, value(f, "lurk_reason")?)
        }
        "lurk_ghost_end" => engine.end_lurk_ghost_touch(d, value(f, "lurk_reason")?),
        "lurk_aligned_end" => engine.end_lurk_aligned_attack(d, value(f, "lurk_reason")?),
        "lurk_constructs_end" => {
            engine.end_lurk_precision_exception(d, true, value(f, "lurk_reason")?)
        }
        "lurk_undead_end" => {
            engine.end_lurk_precision_exception(d, false, value(f, "lurk_reason")?)
        }
        "external_psionic_focus" => engine.record_external_psionic_focus(
            d,
            value(f, "target")?,
            number(f, "actual_pp")?,
            f.contains_key("actual_focus"),
            f.contains_key("actual_acquisition"),
            value(f, "source")?,
        ),
        "deitys_favor_apply" => {
            let ruling = match f
                .get("favor_equal_duration")
                .map(|value| value.trim())
                .filter(|value| !value.is_empty())
            {
                Some(selected) => Some((selected, value(f, "favor_duration_source")?)),
                None => None,
            };
            engine.apply_deitys_favor_with_duration_ruling(
                d,
                value(f, "casting")?,
                value(f, "favor_targets")?
                    .split_whitespace()
                    .map(str::to_owned)
                    .collect(),
                value(f, "source")?,
                ruling,
            )
        }
        "favored_soul_deitys_favor" => engine.select_favored_soul_deitys_favor(
            d,
            value(f, "source")?,
            f.contains_key("historical_favor"),
        ),
        "favored_soul_alternative_feat" => engine.acquire_favored_soul_alternative_feat_with_skill(
            d,
            number(f, "acquisition_level")?,
            value(f, "alternative_feat")?,
            f.get("alternative_skill")
                .filter(|value| !value.trim().is_empty())
                .map(String::as_str),
            value(f, "source")?,
        ),
        "favored_soul_weapon_feat" => engine.acquire_favored_soul_weapon_feat(
            d,
            number(f, "acquisition_level")?,
            value(f, "source")?,
            f.contains_key("historical_weapon"),
        ),
        "favored_soul_wings" => {
            engine.select_favored_soul_wings(d, value(f, "wing_appearance")?, value(f, "source")?)
        }
        "favored_soul_dr" => {
            engine.select_favored_soul_dr(d, value(f, "dr_bypass")?, value(f, "source")?)
        }
        "favored_soul_suppression" => engine.record_favored_soul_suppression(
            d,
            f.contains_key("suppressed"),
            value(f, "source")?,
        ),
        "favored_soul_resistance" => engine.select_favored_soul_resistance(
            d,
            number(f, "acquisition_level")?,
            serde_json::from_value(serde_json::Value::String(value(f, "energy_type")?.into()))
                .map_err(|_| "Invalid energy type")?,
            value(f, "source")?,
            f.contains_key("historical_choice"),
        ),
        "divine_mind_power_cost" => engine.record_divine_mind_power_cost(
            d,
            value(f, "power_name")?,
            number(f, "base_pp_cost")?,
            value(f, "source")?,
        ),
        "lurk_power_cost" => engine.record_lurk_power_cost(
            d,
            value(f, "power_name")?,
            number(f, "base_pp_cost")?,
            value(f, "source")?,
        ),
        "psionic_drain_choices" => engine.record_psionic_drain_choices(
            d,
            value(f, "target")?,
            if value(f, "target")? == "self" {
                value(f, "power_loss_resources")?
                    .split(';')
                    .map(str::trim)
                    .filter(|entry| !entry.is_empty())
                    .map(str::to_owned)
                    .collect()
            } else {
                value(f, "power_loss_resources")?
                    .split_whitespace()
                    .map(str::to_owned)
                    .collect()
            },
            value(f, "source")?,
        ),
        "lurk_stygian_activate" => {
            engine.activate_lurk_stygian(d, number(f, "stygian_points")?, value(f, "source")?)
        }
        "lurk_stygian_resistance" => engine.prepare_lurk_stygian_resistance_check(
            d,
            value(f, "target")?,
            number(f, "stygian_die")?,
            number(f, "actual_pr")?,
            number(f, "pr_die")?,
            value(f, "source")?,
            f.contains_key("stygian_reference_policy"),
        ),
        "lurk_stygian_prepare" => engine.prepare_lurk_stygian(
            d,
            value(f, "target")?,
            number(f, "stygian_die")?,
            f.contains_key("stygian_resistance_passed"),
            value(f, "source")?,
        ),
        "lurk_stygian_end" => engine.end_lurk_stygian(d, value(f, "source")?),
        "lurk_power_drain_activate" => engine.activate_lurk_power_drain(
            d,
            f.contains_key("greater_drain"),
            value(f, "source")?,
        ),
        "lurk_power_drain_end" => engine.end_lurk_power_drain(d, value(f, "source")?),
        "lurk_synaptic_prepare" => engine.prepare_lurk_synaptic(
            d,
            value(f, "target")?,
            number(f, "will_die")?,
            value(f, "source")?,
        ),
        "lurk_synaptic_end" => engine.end_lurk_synaptic(d, value(f, "lurk_reason")?),
        "lurk_stunning_prepare" => engine.prepare_lurk_stunning(
            d,
            value(f, "target")?,
            number(f, "fort_die")?,
            value(f, "source")?,
        ),
        "lurk_stunning_end" => engine.end_lurk_stunning(d, value(f, "lurk_reason")?),
        "lurk_unfocusing_prepare" => engine.prepare_lurk_unfocusing(
            d,
            value(f, "target")?,
            number(f, "will_die")?,
            f.contains_key("target_focused"),
            value(f, "source")?,
        ),
        "lurk_unfocusing_end" => engine.end_lurk_unfocusing(d, value(f, "lurk_reason")?),
        "lurk_planar_end" => engine.end_lurk_planar(d, value(f, "lurk_reason")?),
        "lurk_planar_roll" => {
            let dice = f
                .get("planar_dice")
                .map(String::as_str)
                .unwrap_or("")
                .split_whitespace()
                .map(|die| die.parse().map_err(|_| "Invalid Planar Attack d6"))
                .collect::<Result<Vec<u32>, _>>()?;
            engine.record_lurk_planar_roll(
                d,
                value(f, "target")?,
                value(f, "target_alignment")?,
                dice,
                value(f, "source")?,
            )
        }
        "lurk_extra_sneak_end" => engine.end_lurk_extra_sneak(d, value(f, "lurk_reason")?),
        "lurk_augments_activate" => engine.activate_lurk_augments(
            d,
            &pcgen_core::lurk::AugmentSelection {
                stygian_points: if f.contains_key("select_stygian") {
                    Some(number(f, "combined_stygian_points")?)
                } else {
                    None
                },
                power_drain: if f.contains_key("select_power_drain") {
                    Some(f.contains_key("select_greater_drain"))
                } else {
                    None
                },
                synaptic_points: if f.contains_key("select_synaptic") {
                    Some(number(f, "synaptic_points")?)
                } else {
                    None
                },
                stunning_points: if f.contains_key("select_lurk_stunning") {
                    Some(number(f, "stunning_points")?)
                } else {
                    None
                },
                unfocusing_points: if f.contains_key("select_unfocusing") {
                    Some(number(f, "unfocusing_points")?)
                } else {
                    None
                },
                additional_sneak_points: if f.contains_key("select_extra_sneak") {
                    Some(number(f, "extra_sneak_points")?)
                } else {
                    None
                },
                solid_points: if f.contains_key("select_solid") {
                    Some(number(f, "solid_points")?)
                } else {
                    None
                },
                mental_assault: if f.contains_key("select_mental") {
                    Some((
                        number(f, "mental_points")?,
                        value(f, "lurk_ability")?.into(),
                    ))
                } else {
                    None
                },
                ghost_touch: f.contains_key("select_ghost"),
                ignore_concealment: f.contains_key("select_ignore_concealment"),
                deceptive_strike: f.contains_key("select_deceptive"),
                planar_attack: if f.contains_key("select_planar") {
                    Some((
                        number(f, "planar_points")?,
                        value(f, "planar_alignment")?.into(),
                    ))
                } else {
                    None
                },
                aligned_attack: f
                    .get("aligned_attack")
                    .filter(|value| !value.is_empty())
                    .cloned(),
                sneak_attack_undead: f.contains_key("select_undead"),
                sneak_attack_constructs: f.contains_key("select_constructs"),
            },
            value(f, "lurk_source")?,
        ),
        "lurk_solid_mental_activate" => engine.activate_lurk_solid_and_mental(
            d,
            number(f, "solid_points")?,
            number(f, "mental_points")?,
            value(f, "lurk_ability")?,
            value(f, "lurk_source")?,
        ),
        "rogue_opportunist" => {
            let optional = |key: &str| -> Result<Option<u32>, String> {
                f.get(key)
                    .filter(|value| !value.trim().is_empty())
                    .map(|value| value.parse().map_err(|_| format!("Invalid {key}")))
                    .transpose()
            };
            let critical = f
                .get("critical_dice")
                .filter(|value| !value.trim().is_empty())
                .map(|value| value.parse().map_err(|_| "Invalid critical dice total"))
                .transpose()?;
            let strike = pcgen_core::tactics::MeleeStrike {
                target: value(f, "target")?.into(),
                roll: number(f, "die")?,
                weapon_dice_roll: scalar(f, "damage_dice")?,
                confirmation_roll: optional("confirm")?,
                critical_dice_roll: critical,
                spell: pcgen_core::class_play::DefenseRequest {
                    massive_roll: optional("massive")?,
                    ..Default::default()
                },
            };
            engine.rogue_opportunist(
                d,
                value(f, "hit_id")?,
                &strike,
                f.contains_key("immediate"),
                f.contains_key("cover"),
                f.contains_key("concealment"),
            )
        }
        "rogue_sneak_queue" => {
            let dice = value(f, "dice")?
                .split_whitespace()
                .map(|die| die.parse().map_err(|_| "Invalid Rogue Sneak Attack d6"))
                .collect::<Result<Vec<u32>, _>>()?;
            engine.queue_rogue_sneak_attack_for_delivery(
                d,
                pcgen_core::tactics::RogueSneakAttack {
                    target: value(f, "target")?.into(),
                    dice,
                    denied_dexterity: f.contains_key("denied"),
                    qualifying_flank: f.contains_key("flank"),
                    discernible_anatomy: f.contains_key("anatomy"),
                    vitals_reachable: f.contains_key("vitals"),
                    target_has_concealment: f.contains_key("concealment"),
                },
                f.contains_key("ranged_precision"),
            )
        }
        "ninja_sudden_strike_queue" => {
            let dice = value(f, "dice")?
                .split_whitespace()
                .map(|die| die.parse().map_err(|_| "Invalid Sudden Strike d6"))
                .collect::<Result<Vec<u32>, _>>()?;
            engine.queue_ninja_sudden_strike(
                d,
                pcgen_core::tactics::NinjaSuddenStrike {
                    target: value(f, "target")?.into(),
                    dice,
                    denied_dexterity: f.contains_key("denied_dexterity"),
                    discernible_anatomy: f.contains_key("anatomy"),
                    vitals_reachable: f.contains_key("vitals"),
                    target_has_concealment: f.contains_key("concealment"),
                    lethal_attack: f.contains_key("lethal"),
                },
            )
        }
        "ninja_speed_climb" => {
            let dice = value(f, "fall_dice")?
                .split_whitespace()
                .map(|die| die.parse().map_err(|_| "Invalid falling d6"))
                .collect::<Result<Vec<u32>, _>>()?;
            let massive = f
                .get("fall_massive")
                .filter(|value| !value.trim().is_empty())
                .map(|value| value.parse().map_err(|_| "Invalid massive-damage d20"))
                .transpose()?;
            engine.ninja_speed_climb(
                d,
                &pcgen_core::tactics::NinjaSpeedClimb {
                    die: number(f, "die")?,
                    dc: number(f, "dc")?,
                    distance_feet: number(f, "distance")?,
                    free_hand: f.contains_key("free_hand"),
                    starts_horizontal: f.contains_key("starts_horizontal"),
                    ends_horizontal: f.contains_key("ends_horizontal"),
                    completes_round_movement: f.contains_key("completes_round"),
                    surface_climbable: f.contains_key("climbable"),
                    fall_height_feet: number(f, "fall_height")?,
                    fall_onto_hard_ground: f.contains_key("hard_ground"),
                    fall_wall_within_reach: f.contains_key("fall_wall"),
                    fall_dice: dice,
                    massive_roll: massive,
                },
            )
        }
        "ninja_ki_suppression" => {
            engine.record_ninja_ki_suppression(d, f.contains_key("suppressed"))
        }
        "draconic_aura_activate" => engine.activate_draconic_aura(
            d,
            serde_json::from_value(serde_json::Value::String(value(f, "aura")?.into()))
                .map_err(|_| "Invalid Draconic Aura")?,
        ),
        "draconic_aura_dismiss" => engine.dismiss_draconic_aura(d),
        "draconic_adaptation_share" => engine.share_extraordinary_draconic_adaptation(
            d,
            f.iter()
                .filter(|(key, _)| key.starts_with("adaptation_recipient_"))
                .map(|(_, target)| target.clone())
                .collect(),
        ),
        "draconic_adaptation_rescind" => engine.rescind_draconic_adaptation(d),
        "draconic_adaptation_suppress" => {
            engine.record_draconic_adaptation_magic_suppression(d, f.contains_key("suppressed"))
        }
        "draconic_adaptation_suppression_source" => engine
            .record_draconic_adaptation_suppression_source(
                d,
                value(f, "suppression_target")?,
                value(f, "suppression_source")?,
                f.contains_key("source_present"),
            ),
        "feather_descent_begin" => engine.begin_draconic_feather_descent(
            d,
            value(f, "descent_casting")?,
            number(f, "descent_height")?,
        ),
        "feather_descent_advance" => {
            engine.advance_draconic_feather_descent(d, number(f, "descent_seconds")?)
        }
        "feather_descent_interrupt" => {
            engine.interrupt_draconic_feather_descent(d, value(f, "descent_source")?)
        }
        "draconic_feather_fall" => {
            let defensive = f
                .get("fall_defensive_die")
                .filter(|value| !value.trim().is_empty())
                .map(|value| {
                    value
                        .parse()
                        .map_err(|_| "Invalid defensive Concentration d20")
                })
                .transpose()?;
            let mut injuries = super::forms::activation_injuries(f, "fall_activation_injury_")?;
            injuries.extend(super::forms::activation_injuries(f, "fall_native_injury_")?);
            let environment: Vec<pcgen_core::spelltheft::SpellLikeEnvironmentCheck> = f
                .get("fall_environment")
                .filter(|value| !value.trim().is_empty())
                .map(|value| {
                    serde_json::from_str(value).map_err(|error| {
                        format!("Invalid actual Feather Fall environment checks: {error}")
                    })
                })
                .transpose()?
                .unwrap_or_default();
            engine.activate_draconic_feather_fall(
                d,
                f.contains_key("fall_free_fall"),
                f.contains_key("fall_load"),
                defensive,
                f.contains_key("fall_threats_resolved"),
                &injuries,
                &environment,
            )
        }
        "dragon_voice_activate" => {
            let die = f
                .get("voice_defensive_die")
                .filter(|value| !value.trim().is_empty())
                .map(|value| {
                    value
                        .parse()
                        .map_err(|_| "Invalid defensive Concentration roll")
                })
                .transpose()?;
            let mut injuries = super::forms::activation_injuries(f, "voice_activation_injury_")?;
            injuries.extend(super::forms::activation_injuries(
                f,
                "voice_native_injury_",
            )?);
            if let Some(hit) = f
                .get("voice_injury_hit")
                .filter(|hit| !hit.trim().is_empty())
            {
                injuries.push(pcgen_core::spelltheft::SpellLikeActivationInjury {
                    hit_id: hit.clone(),
                    die: number(f, "voice_injury_die")?,
                });
            }
            let environment: Vec<pcgen_core::spelltheft::SpellLikeEnvironmentCheck> = f
                .get("voice_environment")
                .filter(|value| !value.trim().is_empty())
                .map(|value| {
                    serde_json::from_str(value).map_err(|error| {
                        format!("Invalid actual Ventriloquism environment checks: {error}")
                    })
                })
                .transpose()?
                .unwrap_or_default();
            let recipients = f
                .iter()
                .filter(|(key, _)| key.starts_with("voice_recipient_"))
                .map(|(_, target)| target.clone())
                .collect();
            engine.activate_draconic_ventriloquism_with_sharing(
                d,
                scalar(f, "voice_x")?,
                scalar(f, "voice_y")?,
                f.contains_key("voice_line_of_effect"),
                die,
                f.contains_key("voice_threats_resolved"),
                &injuries,
                &environment,
                &recipients,
            )
        }
        "dragon_voice_emit" => engine.emit_draconic_ventriloquism(
            d,
            value(f, "projection_id")?,
            value(f, "voice_sound")?,
            f.get("voice_language")
                .map(String::as_str)
                .filter(|language| !language.trim().is_empty()),
            f.contains_key("voice_vocalizable"),
            f.iter()
                .filter(|(key, _)| key.starts_with("voice_listener_"))
                .map(|(_, listener)| listener.clone())
                .collect(),
            value(f, "voice_hearing_source")?,
        ),
        "dragon_voice_disbelief" => engine.disbelieve_draconic_ventriloquism_with_warning(
            d,
            value(f, "projection_id")?,
            value(f, "voice_observer")?,
            number(f, "voice_save")?,
            f.contains_key("voice_interacted"),
            f.contains_key("voice_use_warning"),
        ),
        "dragon_voice_proof" => engine.record_ventriloquism_proof(
            d,
            value(f, "projection_id")?,
            value(f, "voice_proof_listener")?,
            value(f, "voice_proof_source")?,
            f.contains_key("voice_proof_confirmed"),
        ),
        "dragon_voice_warning" => engine.record_ventriloquism_warning(
            d,
            value(f, "projection_id")?,
            value(f, "voice_warning_from")?,
            value(f, "voice_warning_listener")?,
            value(f, "voice_warning_source")?,
            f.contains_key("voice_warning_communicated"),
        ),
        "dragon_voice_suppress" => engine.record_ventriloquism_suppression(
            d,
            value(f, "projection_id")?,
            value(f, "voice_suppression_source")?,
            f.contains_key("voice_suppression_present"),
        ),
        "dragon_voice_dismiss" => {
            engine.dismiss_draconic_ventriloquism(d, value(f, "projection_id")?)
        }
        "dragon_voice_dispel" => {
            let die = f
                .get("voice_dispel_die")
                .filter(|value| !value.trim().is_empty())
                .map(|value| value.parse().map_err(|_| "Invalid dispel-check d20"))
                .transpose()?;
            engine.dispel_draconic_ventriloquism(
                d,
                value(f, "projection_id")?,
                value(f, "voice_dispel_casting")?,
                die,
                f.contains_key("voice_dispel_path"),
            )
        }
        "external_frightful_presence" => {
            let save_die = f
                .get("presence_save")
                .filter(|value| !value.trim().is_empty())
                .map(|value| {
                    value
                        .parse()
                        .map_err(|_| "Invalid Frightful Presence Will d20")
                })
                .transpose()?;
            engine.resolve_external_frightful_presence(
                d,
                &pcgen_core::fear::FrightfulPresenceRequest {
                    event: value(f, "presence_event")?.into(),
                    origin: value(f, "presence_origin")?.into(),
                    target: value(f, "presence_target")?.into(),
                    source: value(f, "presence_source")?.into(),
                    trigger_and_eligibility_confirmed: f.contains_key("presence_confirmed"),
                    radius_feet: number(f, "presence_radius")?,
                    dc: scalar(f, "presence_dc")?,
                    save_die,
                    failed_condition: value(f, "presence_condition")?.into(),
                    duration_rounds: number(f, "presence_rounds")?,
                },
            )
        }
        "spider_climb_traverse" => engine.traverse_spider_climb(
            d,
            serde_json::from_value(serde_json::Value::String(value(f, "climb_source")?.into()))
                .map_err(|_| "Invalid Spider Climb source")?,
            serde_json::from_value(serde_json::Value::String(value(f, "climb_surface")?.into()))
                .map_err(|_| "Invalid climbing surface")?,
            number(f, "climb_distance")?,
            f.contains_key("both_hands_free"),
            false,
            f.contains_key("movement_interruptions_resolved"),
        ),
        "draconic_adaptation_activate" => {
            let defensive = f
                .get("defensive_die")
                .filter(|value| !value.trim().is_empty())
                .map(|value| {
                    value
                        .parse()
                        .map_err(|_| "Invalid defensive Concentration d20")
                })
                .transpose()?;
            let mut injuries =
                super::forms::activation_injuries(f, "adaptation_activation_injury_")?;
            injuries.extend(super::forms::activation_injuries(
                f,
                "adaptation_native_injury_",
            )?);
            if let Some(hit) = f.get("injury_hit_id").filter(|hit| !hit.trim().is_empty()) {
                injuries.push(pcgen_core::spelltheft::SpellLikeActivationInjury {
                    hit_id: hit.clone(),
                    die: number(f, "injury_die")?,
                });
            }
            let recipients = f
                .iter()
                .filter(|(key, _)| key.starts_with("adaptation_spell_recipient_"))
                .map(|(_, target)| target.clone())
                .collect();
            let environment: Vec<pcgen_core::spelltheft::SpellLikeEnvironmentCheck> = f
                .get("adaptation_environment")
                .filter(|value| !value.trim().is_empty())
                .map(|value| {
                    serde_json::from_str(value).map_err(|error| {
                        format!("Invalid actual adaptation environment checks: {error}")
                    })
                })
                .transpose()?
                .unwrap_or_default();
            engine.activate_draconic_adaptation_with_context(
                d,
                defensive,
                f.contains_key("threats_resolved"),
                &injuries,
                &recipients,
                &environment,
            )
        }
        "draconic_vigor_turn" => {
            engine.resolve_draconic_vigor_turn(d, number(f, "eligible_hit_point_loss")?)
        }
        "draconic_energy_shield" => engine.resolve_draconic_energy_shield(
            d,
            value(f, "hit_id")?,
            serde_json::from_value(serde_json::Value::String(value(f, "contact")?.into()))
                .map_err(|_| "Invalid Energy Shield contact")?,
        ),
        "hamper_magic_queue" => engine.queue_hamper_magic_attack(
            d,
            pcgen_core::spelltheft::HamperMagicAttack {
                target: value(f, "target")?.into(),
                dice_forgone: number(f, "dice_forgone")?,
                will_die: number(f, "will_die")?,
                will_bonus: 0,
                adjudication: value(f, "adjudication")?.into(),
            },
        ),
        "eldritch_erosion_queue" => engine.queue_eldritch_erosion_attack_with_pool(
            d,
            value(f, "target")?,
            serde_json::from_value(serde_json::Value::String(value(f, "precision")?.into()))
                .map_err(|_| "Invalid ambush precision pool")?,
            value(f, "source")?,
            f.contains_key("before_attack_roll"),
        ),
        "eldritch_erosion_clear" => engine.clear_eldritch_erosion_attack(d),
        "dark_companion_magic" => engine.record_dark_companion_magic_cause(
            d,
            value(f, "magic_kind")?,
            value(f, "suppression_cause")?,
            value(f, "source")?,
            f.contains_key("actual_magic"),
        ),
        "dark_companion_reform" => engine.reform_dark_companion(
            d,
            [scalar(f, "companion_x")?, scalar(f, "companion_y")?],
            value(f, "source")?,
            f.contains_key("actual_return"),
        ),
        "dark_companion_recall" => engine.recall_dark_companion(
            d,
            [scalar(f, "companion_x")?, scalar(f, "companion_y")?],
            value(f, "source")?,
            f.contains_key("line_of_effect_lost"),
        ),
        "dark_companion_interrupt" => engine.interrupt_dark_companion_creation(
            d,
            value(f, "source")?,
            f.contains_key("actual_interruption"),
        ),
        "dark_companion_move" => engine.move_dark_companion(
            d,
            [scalar(f, "companion_x")?, scalar(f, "companion_y")?],
            value(f, "movement_mode")?,
            number(f, "path_feet")?,
            value(f, "source")?,
            f.contains_key("actual_route"),
        ),
        "cleric_conversion_polarity" => engine.record_cleric_conversion_polarity(
            d,
            match value(f, "conversion_polarity")? {
                "cure" => true,
                "inflict" => false,
                _ => return Err("Choose cure or inflict".into()),
            },
            value(f, "source")?,
            f.contains_key("actual_polarity"),
        ),
        "cleric_preparation_spending" => engine.classify_cleric_preparation_spending(
            d,
            value(f, "prepared_spell")?,
            number(f, "ordinary_spent")?,
            number(f, "domain_spent")?,
            value(f, "source")?,
            f.contains_key("actual_spending"),
        ),
        "cleric_preparation_kinds" => engine.record_cleric_preparation_kinds(
            d,
            value(f, "prepared_spell")?,
            number(f, "ordinary_copies")?,
            number(f, "domain_copies")?,
            value(f, "source")?,
            f.contains_key("actual_preparation"),
        ),
        "spontaneous_domain_replace" => engine.replace_spontaneous_domain_after_loss(
            d,
            value(f, "domain")?,
            value(f, "loss_reason")?,
            value(f, "source")?,
            f.contains_key("actual_domain_loss"),
        ),
        "cleric_war_retire" => engine.retire_cleric_war_weapon(
            d,
            value(f, "retirement_reason")?,
            value(f, "source")?,
            f.contains_key("actual_retirement"),
        ),
        "ordinary_reading" => engine.record_ordinary_reading(
            d,
            value(f, "event")?,
            value(f, "document")?,
            value(f, "language")?,
            value(f, "source")?,
            f.contains_key("actual_reading"),
        ),
        "barbarian_literacy" => engine.record_barbarian_literacy(
            d,
            value(f, "source")?,
            f.contains_key("actual_payment"),
        ),
        "scroll_creator_decipher" => engine.decipher_scroll_with_creator(
            d,
            value(f, "scroll_id")?,
            value(f, "creator")?,
            value(f, "source")?,
            f.contains_key("actual_creator"),
        ),
        "scroll_spellcraft_decipher" => engine.decipher_registered_scroll_check(
            d,
            value(f, "scroll_id")?,
            if f.contains_key("take_ten") {
                None
            } else {
                Some(number(f, "die")?)
            },
            !f.contains_key("actual_quiet"),
            f.contains_key("included_scroll_synergy"),
            value(f, "school_modifier")?
                .parse::<i32>()
                .map_err(|_| "Invalid specialist modifier".to_string())?,
            f.contains_key("included_school_modifier"),
            value(f, "source")?,
            f.contains_key("actual_reading"),
        ),
        "magic_domain_scroll_register" => engine.register_magic_domain_scroll(
            d,
            value(f, "scroll_id")?,
            value(f, "inscription")?,
            value(f, "scroll_spell")?,
            number(f, "scroll_cl")?,
            value(f, "source")?,
            f.contains_key("actual_scroll"),
        ),
        "cleric_war_weapon" => engine.bind_cleric_war_weapon(
            d,
            value(f, "source")?,
            f.contains_key("actual_war_domain"),
        ),
        "cleric_faith_event" => engine.record_cleric_faith_event(
            d,
            f.contains_key("faith_restored"),
            value(f, "source")?,
            f.contains_key("actual_faith_event"),
        ),
        "spontaneous_domain_select" => engine.select_spontaneous_domain_casting(
            d,
            value(f, "domain")?,
            value(f, "source")?,
            f.contains_key("historical"),
        ),
        "bardic_knack_select" => {
            engine.select_bardic_knack(d, value(f, "source")?, f.contains_key("historical"))
        }
        "dark_companion_select" => {
            engine.select_dark_companion(d, value(f, "source")?, f.contains_key("historical"))
        }
        "dark_companion_begin" => engine.begin_dark_companion_creation(
            d,
            value(f, "source")?,
            f.contains_key("materials_paid"),
        ),
        "dark_companion_complete" => engine.complete_dark_companion_creation(
            d,
            [scalar(f, "companion_x")?, scalar(f, "companion_y")?],
            value(f, "source")?,
            f.contains_key("uninterrupted"),
        ),
        "spellskill_activate" => engine.record_spellskill_activation_with_action(
            d,
            serde_json::from_value(serde_json::Value::String(value(f, "pair")?.into()))
                .map_err(|_| "Invalid Spellskill pair")?,
            serde_json::from_value(serde_json::Value::String(
                value(f, "activation_action")?.into(),
            ))
            .map_err(|_| "Invalid Spellskill action ruling")?,
            value(f, "activation_source")?,
            f.contains_key("actual_spellskill_context"),
        ),
        "spellskill_suppression" => engine.record_spellskill_suppression(
            d,
            f.contains_key("spellskill_suppressed"),
            value(f, "suppression_source")?,
            f.contains_key("actual_spellskill_suppression"),
        ),
        "spelleater_remedy" => engine.consume_spelleater_remedy(
            d,
            value(f, "stored_id")?,
            serde_json::from_value(serde_json::Value::String(value(f, "remedy")?.into()))
                .map_err(|_| "Invalid Spelleater remedy")?,
        ),
        "spelleater_restoration" => engine.consume_spelleater_restoration(
            d,
            value(f, "stored_id")?,
            f.get("drained_ability")
                .map(String::as_str)
                .filter(|ability| !ability.is_empty()),
            f.contains_key("other_components_resolved"),
        ),
        "spelleater_heal" => engine.consume_spelleater_healing(
            d,
            value(f, "stored_id")?,
            f.contains_key("spell_like"),
        ),
        "cast_deafness_roll" => engine.queue_cast_deafness_roll(d, number(f, "die")?),
        "detection_environment" => engine.resolve_detection_environment(
            d,
            value(f, "detection")?,
            value(f, "event")?,
            serde_json::from_value(serde_json::Value::String(value(f, "environment")?.into()))
                .map_err(|_| "Invalid detection environment")?,
            value(f, "source")?,
            number(f, "die")?,
        ),
        "detection_spell_distraction" => engine.resolve_detection_spell_distraction(
            d,
            value(f, "detection")?,
            value(f, "source_casting")?,
            number(f, "source_round")?,
            number(f, "die")?,
            f.contains_key("actual_distraction"),
        ),
        "paladin_detect_start"
        | "paladin_detect_study"
        | "paladin_detect_injury"
        | "paladin_detect_end"
        | "paladin_evil_residual" => super::paladin_detection_forms::execute(engine, d, f),
        "spirit_meditation_begin"
        | "spirit_meditation_complete"
        | "spirit_meditation_interrupt"
        | "spirit_recovery"
        | "spirit_chastise"
        | "spirit_follow_guide"
        | "spirit_ghost_warrior_touch"
        | "spirit_ghost_warrior_weapon" => super::spirit_shaman_forms::execute(engine, d, f),
        "incorporeal_melee_queue" => {
            engine.queue_incorporeal_melee(d, value(f, "target")?, number(f, "die")?)
        }
        "incorporeal_melee_clear" => engine.clear_incorporeal_melee(d),
        "spirit_form_suppression"
        | "spirit_form_move"
        | "spirit_form_materialize"
        | "spirit_form_spell_check"
        | "spirit_form_touch"
        | "spirit_form_activate"
        | "spirit_form_end"
        | "spirit_possession_end"
        | "spirit_possession_record"
        | "spirit_exorcism" => super::spirit_shaman_forms::execute(engine, d, f),
        "spirit_external_death" | "spirit_recall" => {
            super::spirit_shaman_forms::execute(engine, d, f)
        }
        "spirit_affliction_origin" => super::spirit_shaman_forms::execute(engine, d, f),
        "spirit_guide_class_assign"
        | "spirit_guide_class_resume"
        | "spirit_guide_suppression"
        | "spirit_detect_dispel"
        | "spirit_guide_resume"
        | "spirit_guide_detect"
        | "spirit_detect_start"
        | "spirit_detect_study"
        | "spirit_detect_injury"
        | "spirit_detect_end"
        | "spirit_detect_residual" => super::spirit_detection_forms::execute(engine, d, f),
        "spirit_warding_dispel"
        | "spirit_warding_begin"
        | "spirit_warding_complete"
        | "spirit_warding_interrupt"
        | "spirit_warding_injury"
        | "spirit_warding_path"
        | "spirit_warding_manage"
        | "spirit_circle_save_baseline"
        | "spirit_circle_ac_baseline" => super::spirit_warding_forms::execute(engine, d, f),
        "spirit_blessing_dispel"
        | "spirit_blessing_begin"
        | "spirit_blessing_complete"
        | "spirit_blessing_interrupt"
        | "spirit_blessing_injury"
        | "spirit_blessing_manage"
        | "spirit_blessing_ac_baseline"
        | "spirit_blessing_save_baseline"
        | "spirit_category_evidence" => super::spirit_blessing_forms::execute(engine, d, f),
        "samurai_kiai"
        | "samurai_blade_initialize"
        | "samurai_draw"
        | "samurai_sheathe"
        | "samurai_daisho"
        | "samurai_dishonor"
        | "samurai_atonement"
        | "samurai_prestige_permission"
        | "samurai_staredown"
        | "samurai_blade_draw"
        | "samurai_presence" => super::samurai_forms::execute(engine, d, f),
        "hexblade_curse" | "hexblade_curse_remove" | "hexblade_unluck" => {
            super::hexblade_forms::execute(engine, d, f)
        }
        "cast_arcane_failure_roll" => engine.queue_cast_arcane_failure_roll(d, number(f, "die")?),
        "grappled_casting_check" => engine.queue_grappled_casting_check_with_repose(
            d,
            number(f, "die")?,
            f.contains_key("components_in_hand"),
            f.contains_key("spend_repose_focus"),
        ),
        "spellthief_suppression" => {
            engine.record_spellthief_supernatural_suppression(d, f.contains_key("suppressed"))
        }
        "warlock_suppression" => {
            engine.record_warlock_supernatural_suppression(d, f.contains_key("suppressed"))
        }
        "warlock_invocation_suppression" => {
            engine.record_warlock_invocation_suppression(d, f.contains_key("suppressed"))
        }
        "warlock_luck_save_sync" => {
            engine.synchronize_warlock_luck_saves(d, f.contains_key("exclude_invocation"))
        }
        "warlock_invocation_vision" => engine.warlock_invocation_vision(
            d,
            &pcgen_core::warlock::InvocationVisionRequest {
                target: value(f, "target")?.into(),
                otherwise_visible: f.contains_key("otherwise_visible"),
                unlit: f.contains_key("unlit"),
                magical_darkness: f.contains_key("magical_darkness"),
                invisible: f.contains_key("invisible"),
            },
        ),
        "warlock_voidsense_location" => engine.warlock_voidsense_location(
            d,
            value(f, "target")?,
            f.contains_key("nonvisual_conditions_allow"),
        ),
        "warlock_fell_flight_profile" => engine.warlock_fell_flight_profile(d),
        "warlock_blast_deliver" | "single_ray_deliver" => {
            let optional = |key: &str| -> Result<Option<u32>, String> {
                f.get(key)
                    .filter(|value| !value.trim().is_empty())
                    .map(|value| value.parse().map_err(|_| format!("Invalid {key}")))
                    .transpose()
            };
            let damage_roll = f
                .get("blast_damage")
                .filter(|value| !value.trim().is_empty())
                .map(|value| value.parse::<i64>().map_err(|_| "Invalid blast damage"))
                .transpose()?;
            let defense = pcgen_core::class_play::DefenseRequest {
                effect_roll: optional("ray_effect_die")?,
                target: value(f, "target")?.into(),
                sr_roll: optional("blast_sr")?,
                save_roll: optional("blast_essence_save")?,
                sr_lowered: f.contains_key("sr_lowered"),
                damage_roll,
                massive_roll: optional("blast_massive")?,
                ..Default::default()
            };
            let ray = pcgen_core::warlock::EldritchBlastDelivery {
                repelling: if f.contains_key("repelling_facts") {
                    Some(pcgen_core::warlock::RepellingImpact {
                        distance_die: number(f, "repelling_die")?,
                        travelled_feet: number(f, "repelling_feet")?,
                        destination_x: scalar(f, "repelling_x")?,
                        destination_y: scalar(f, "repelling_y")?,
                        directly_away: f.contains_key("repelling_away"),
                        solid_collision: f.contains_key("repelling_collision"),
                        collision_dice: value(f, "repelling_dice")?
                            .split_whitespace()
                            .map(|die| die.parse::<u32>().map_err(|_| "Invalid collision d6"))
                            .collect::<Result<Vec<_>, _>>()?,
                    })
                } else {
                    None
                },
                casting: value(f, "blast_casting")?.into(),
                attack_die: number(f, "blast_attack")?,
                confirmation: optional("blast_confirmation")?,
                target_in_melee: f.contains_key("target_in_melee"),
                concealment: number(f, "blast_concealment")?,
                concealment_die: optional("blast_concealment_die")?,
                incorporeal_die: optional("blast_incorporeal_die")?,
                defense,
            };
            if value(f, "op")? == "single_ray_deliver" {
                let nonvisual = ray.concealment;
                if let Some(visual) = optional("ray_visual_chance")? {
                    engine.deliver_single_ray_with_concealment_components(
                        d,
                        &ray.into(),
                        visual,
                        nonvisual,
                    )
                } else {
                    engine.deliver_single_ray_with_concealment_kind(
                        d,
                        &ray.into(),
                        f.contains_key("ray_visual_concealment"),
                    )
                }
            } else {
                engine.deliver_eldritch_blast_with_concealment_components(
                    d,
                    &ray,
                    optional("blast_visual_chance")?.unwrap_or(0),
                    ray.concealment,
                )
            }
        }
        "warlock_spiderwalk_profile" => {
            engine.warlock_spiderwalk_profile(d, f.contains_key("hands_free"))
        }
        "warlock_walk_unseen_attack" => engine.record_walk_unseen_hostile_action(
            d,
            value(f, "source")?,
            f.contains_key("direct_attack_or_foe_spell"),
        ),
        "warlock_skill_invocation_dismiss" => engine.dismiss_warlock_skill_invocation(
            d,
            value(f, "invocation")?,
            f.contains_key("standard_available"),
        ),
        "warlock_skill_invocation_start" => {
            let optional = |key: &str| -> Result<Option<u32>, String> {
                f.get(key)
                    .filter(|value| !value.trim().is_empty())
                    .map(|value| value.parse().map_err(|_| format!("Invalid {key}")))
                    .transpose()
            };
            let armor = pcgen_core::magic::ArmorContext {
                armor: serde_json::from_value(serde_json::Value::String(
                    value(f, "armor_weight")?.into(),
                ))
                .map_err(|_| "Invalid armor weight")?,
                shield: serde_json::from_value(serde_json::Value::String(
                    value(f, "shield_weight")?.into(),
                ))
                .map_err(|_| "Invalid shield weight")?,
                armor_failure: number(f, "armor_failure")?,
                shield_failure: number(f, "shield_failure")?,
            };
            let mut injuries = vec![];
            for index in 0..4 {
                let hit_key = format!("invocation_injury_{index}");
                let die_key = format!("invocation_injury_die_{index}");
                let hit = f.get(&hit_key).map(|value| value.trim()).unwrap_or("");
                let roll = f.get(&die_key).map(|value| value.trim()).unwrap_or("");
                if hit.is_empty() && roll.is_empty() {
                    continue;
                }
                if hit.is_empty() {
                    return Err("Supply the invocation injury hit ID".into());
                }
                injuries.push(pcgen_core::warlock::InvocationInjury {
                    hit_id: hit.into(),
                    die: roll.parse().map_err(|_| "Invalid invocation injury d20")?,
                });
            }
            let save = f
                .get("luck_save")
                .filter(|value| !value.trim().is_empty())
                .map(|value| {
                    serde_json::from_value(serde_json::Value::String(value.clone()))
                        .map_err(|_| "Invalid invocation save type")
                })
                .transpose()?;
            let blast_shape = f
                .get("blast_shape")
                .filter(|value| !value.trim().is_empty())
                .map(|value| {
                    serde_json::from_value(serde_json::Value::String(value.clone()))
                        .map_err(|_| "Invalid blast shape")
                })
                .transpose()?;
            let blast_essence = f
                .get("blast_essence")
                .filter(|value| !value.trim().is_empty())
                .map(|value| {
                    serde_json::from_value(serde_json::Value::String(value.clone()))
                        .map_err(|_| "Invalid blast essence")
                })
                .transpose()?;
            engine.activate_warlock_skill_invocation(
                d,
                &pcgen_core::warlock::SkillInvocationActivation {
                    name: value(f, "invocation")?.into(),
                    blast_shape,
                    blast_essence,
                    save,
                    armor,
                    standard_available: f.contains_key("standard_available"),
                    somatic_available: f.contains_key("somatic_available"),
                    defensive_die: optional("defensive_die")?,
                    failure_die: optional("failure_die")?,
                    injuries,
                },
            )
        }
        "warlock_resilience_start" => engine.activate_warlock_resilience(d),
        "weapon_finesse_sequence" => {
            let modes = value(f, "ability_sequence")?
                .split(',')
                .map(|mode| match mode.trim().to_ascii_lowercase().as_str() {
                    "dex" => Ok(true),
                    "str" => Ok(false),
                    _ => Err("Use comma-separated DEX or STR for each actual attack"),
                })
                .collect::<Result<Vec<_>, _>>()?;
            engine.queue_weapon_finesse_sequence(
                d,
                value(f, "equipment")?,
                &modes,
                number(f, "shield_check_penalty")?,
                value(f, "source")?,
                f.contains_key("actual_context"),
            )
        }
        "weapon_finesse_choice" => engine.queue_weapon_finesse(
            d,
            value(f, "equipment")?,
            f.contains_key("use_finesse"),
            f.get("shield_check_penalty")
                .filter(|value| !value.trim().is_empty())
                .map(|value| value.parse().map_err(|_| "Invalid shield check penalty"))
                .transpose()?
                .unwrap_or(0),
            f.get("source").map(String::as_str).unwrap_or(""),
            f.contains_key("actual_context"),
        ),
        "melee_damage_mode" => engine.select_melee_nonlethal_mode(
            d,
            match value(f, "damage_mode")? {
                "nonlethal" => true,
                "lethal" => false,
                _ => return Err("Invalid melee damage mode".into()),
            },
        ),
        "nonlethal_wounds" => {
            let fast = number(f, "nonlethal_eligible")?;
            let magical = if f.contains_key("nonlethal_magical") {
                number(f, "nonlethal_magical")?
            } else {
                fast
            };
            engine.record_nonlethal_healing_eligibility(
                d,
                value(f, "target")?,
                number(f, "nonlethal_total")?,
                fast,
                magical,
                value(f, "nonlethal_source")?,
            )
        }
        "warlock_resilience_turn" => {
            engine.resolve_warlock_resilience_turn(d, number(f, "eligible_wounds")?)
        }
        "spellthief_spellgrace" => engine.spellgrace_casting_context(d, value(f, "casting")?),
        "cursed_blow_complete" => engine.complete_cursed_blow_payment(
            d,
            value(f, "payment_class")?,
            number(f, "slot_level")?,
            f.get("prepared_spell")
                .map(String::as_str)
                .filter(|name| !name.trim().is_empty()),
            number(f, "will_die")?,
            value(f, "adjudication")?,
        ),
        "spelltheft_register" => {
            use pcgen_core::spelltheft::*;
            let mut spells = BTreeMap::new();
            for index in 0..8 {
                let key = |suffix: &str| format!("s{index}_{suffix}");
                let id = f.get(&key("id")).map(String::as_str).unwrap_or("").trim();
                if id.is_empty() {
                    continue;
                }
                let spell = TheftSpell {
                    source_class: f
                        .get(&key("class"))
                        .map(|value| value.trim())
                        .filter(|value| !value.is_empty())
                        .map(str::to_owned),
                    spell: value(f, &key("spell"))?.into(),
                    level: number(f, &key("level"))?,
                    caster_level: number(f, &key("cl"))?,
                    save_dc: scalar(f, &key("dc"))?,
                    arcane: f.contains_key(&key("arcane")),
                    prepared_metamagic: f
                        .get(&key("metamagic"))
                        .map(String::as_str)
                        .unwrap_or("")
                        .split(',')
                        .map(str::trim)
                        .filter(|value| !value.is_empty())
                        .map(str::to_owned)
                        .collect(),
                };
                if spells.insert(id.into(), spell).is_some() {
                    return Err("Duplicate spell resource ID".into());
                }
            }
            let resources = if f.contains_key("spontaneous") {
                let mut slots = BTreeMap::new();
                for level in 0..=9 {
                    slots.insert(level, number(f, &format!("slots_{level}"))?);
                }
                SpellResources::Spontaneous {
                    known: spells,
                    slots,
                    blocked_until: BTreeMap::new(),
                }
            } else {
                SpellResources::Prepared { spells }
            };
            let ledger = CasterLedger {
                source: value(f, "source")?.into(),
                resources,
            };
            if f.contains_key("external_recovery") {
                engine.recover_external_caster_spells(
                    d,
                    value(f, "target")?,
                    value(f, "recovery_id")?,
                    ledger,
                    f.contains_key("completed_recovery"),
                    value(f, "external_recovery_choices")?
                        .lines()
                        .map(str::trim)
                        .filter(|line| !line.is_empty())
                        .map(str::to_owned)
                        .collect(),
                )
            } else {
                engine.register_spelltheft_caster(d, value(f, "target")?, ledger)
            }
        }
        "spelltheft_willing" => {
            let random = f
                .get("random")
                .filter(|value| !value.trim().is_empty())
                .map(|value| value.parse().map_err(|_| "Invalid random selection roll"))
                .transpose()?;
            let discard = f
                .get("discard")
                .map(String::as_str)
                .unwrap_or("")
                .lines()
                .map(str::trim)
                .filter(|id| !id.is_empty())
                .map(str::to_owned)
                .collect::<Vec<_>>();
            engine.steal_willing_spell_with_consumption(
                d,
                value(f, "target")?,
                f.get("resource").map(String::as_str).unwrap_or(""),
                random,
                &discard,
                f.contains_key("standard_available"),
                spelleater_consumption(f)?.as_ref(),
            )
        }
        "spelltheft_external_attempt" => engine.record_spelltheft_caster_attempt(
            d,
            value(f, "target")?,
            value(f, "attempt_id")?,
            value(f, "resource")?,
            f.contains_key("committed"),
            f.contains_key("succeeded"),
        ),
        "spelltheft_energy_touch" | "spelltheft_energy_queue" => {
            let requested = f
                .get("energy")
                .filter(|value| !value.trim().is_empty())
                .map(|value| {
                    serde_json::from_value(serde_json::Value::String(value.clone()))
                        .map_err(|_| "Invalid energy type")
                })
                .transpose()?;
            let random = f
                .get("random")
                .filter(|value| !value.trim().is_empty())
                .map(|value| value.parse().map_err(|_| "Invalid resistance random roll"))
                .transpose()?;
            let expires = f
                .get("source_expires")
                .filter(|value| !value.trim().is_empty())
                .map(|value| {
                    value
                        .parse()
                        .map_err(|_| "Invalid temporary resistance expiry")
                })
                .transpose()?;
            if value(f, "op")? == "spelltheft_energy_queue" {
                engine.queue_steal_energy_attack(
                    d,
                    pcgen_core::spelltheft::StealEnergyAttack {
                        target: value(f, "target")?.into(),
                        energy: requested,
                        random_roll: random,
                        source: value(f, "source")?.into(),
                        source_expires: expires,
                    },
                )
            } else {
                engine.steal_willing_energy_resistance(
                    d,
                    value(f, "target")?,
                    requested,
                    random,
                    value(f, "source")?,
                    expires,
                    f.contains_key("standard_available"),
                )
            }
        }
        "spelltheft_energy_clear" => engine.clear_steal_energy_attack(d),
        "spelltheft_sr_touch" | "spelltheft_sr_queue" => {
            let expires = f
                .get("source_expires")
                .filter(|value| !value.trim().is_empty())
                .map(|value| value.parse().map_err(|_| "Invalid temporary SR expiration"))
                .transpose()?;
            if value(f, "op")? == "spelltheft_sr_queue" {
                engine.queue_steal_sr_attack(
                    d,
                    pcgen_core::spelltheft::StealSpellResistanceAttack {
                        target: value(f, "target")?.into(),
                        source: value(f, "source")?.into(),
                        source_expires: expires,
                    },
                )
            } else {
                engine.steal_willing_spell_resistance(
                    d,
                    value(f, "target")?,
                    value(f, "source")?,
                    expires,
                    f.contains_key("standard_available"),
                )
            }
        }
        "spelltheft_sr_clear" => engine.clear_steal_sr_attack(d),
        "spelltheft_sla_register" => engine.register_spell_like_source(
            d,
            value(f, "target")?,
            value(f, "ability_id")?,
            pcgen_core::spelltheft::SpellLikeSource {
                source: value(f, "source")?.into(),
                spell: value(f, "spell")?.into(),
                spell_level: number(f, "level")?,
                caster_level: number(f, "cl")?,
                save_dc: scalar(f, "dc")?,
                remaining: if f.contains_key("at_will") {
                    None
                } else {
                    Some(number(f, "remaining")?)
                },
                currently_available: f.contains_key("usable"),
                action: serde_json::from_value(serde_json::Value::String(
                    value(f, "action")?.into(),
                ))
                .map_err(|_| "Invalid original SLA action")?,
            },
        ),
        "spelltheft_sla_touch" | "spelltheft_sla_queue" => {
            let random = f
                .get("random")
                .filter(|value| !value.trim().is_empty())
                .map(|value| value.parse().map_err(|_| "Invalid SLA random roll"))
                .transpose()?;
            let consume = spelleater_consumption(f)?;
            if value(f, "op")? == "spelltheft_sla_queue" {
                engine.queue_steal_sla_attack(
                    d,
                    pcgen_core::spelltheft::StealSpellLikeAttack {
                        target: value(f, "target")?.into(),
                        ability_id: f.get("ability_id").map(String::as_str).unwrap_or("").into(),
                        random_roll: random,
                        consume,
                    },
                )
            } else {
                engine.steal_willing_spell_like_with_consumption(
                    d,
                    value(f, "target")?,
                    f.get("ability_id").map(String::as_str).unwrap_or(""),
                    random,
                    f.contains_key("standard_available"),
                    consume.as_ref(),
                )
            }
        }
        "spelltheft_sla_clear" => engine.clear_steal_sla_attack(d),
        "spelltheft_effect_touch" | "spelltheft_effect_queue" => {
            let random = f
                .get("random")
                .filter(|value| !value.trim().is_empty())
                .map(|value| value.parse().map_err(|_| "Invalid effect selection roll"))
                .transpose()?;
            if value(f, "op")? == "spelltheft_effect_queue" {
                engine.queue_steal_effect_attack(
                    d,
                    pcgen_core::spelltheft::StealSpellEffectAttack {
                        target: value(f, "target")?.into(),
                        casting: f.get("casting").map(String::as_str).unwrap_or("").into(),
                        random_roll: random,
                        can_affect_self: f.contains_key("can_affect_self"),
                        dispelable: f.contains_key("dispelable"),
                    },
                )
            } else {
                engine.steal_willing_spell_effect(
                    d,
                    value(f, "target")?,
                    f.get("casting").map(String::as_str).unwrap_or(""),
                    random,
                    f.contains_key("can_affect_self"),
                    f.contains_key("dispelable"),
                    f.contains_key("standard_available"),
                )
            }
        }
        "spelltheft_effect_clear" => engine.clear_steal_effect_attack(d),
        "spelltheft_sla_use" => {
            let die = f
                .get("defensive_die")
                .filter(|value| !value.trim().is_empty())
                .map(|value| value.parse().map_err(|_| "Invalid SLA Concentration d20"))
                .transpose()?;
            let mut injuries = vec![];
            for index in 0..4 {
                let hit_key = format!("sla_injury_{index}");
                let die_key = format!("sla_injury_die_{index}");
                let hit = f.get(&hit_key).map(|value| value.trim()).unwrap_or("");
                let roll = f.get(&die_key).map(|value| value.trim()).unwrap_or("");
                if hit.is_empty() && roll.is_empty() {
                    continue;
                }
                if hit.is_empty() {
                    return Err("Supply the SLA activation injury hit ID".into());
                }
                injuries.push(pcgen_core::spelltheft::SpellLikeActivationInjury {
                    hit_id: hit.into(),
                    die: roll
                        .parse()
                        .map_err(|_| "Invalid SLA injury Concentration d20")?,
                });
            }
            let environment: Vec<pcgen_core::spelltheft::SpellLikeEnvironmentCheck> = f
                .get("sla_environment")
                .filter(|value| !value.trim().is_empty())
                .map(|value| {
                    serde_json::from_str(value)
                        .map_err(|error| format!("Invalid SLA environment checks: {error}"))
                })
                .transpose()?
                .unwrap_or_default();
            engine.use_stolen_spell_like_with_context(
                d,
                value(f, "stored_id")?,
                f.contains_key("action_available"),
                f.contains_key("suppressed"),
                die,
                &injuries,
                &environment,
            )
        }
        "spelltheft_sla_source_use" => engine.consume_source_spell_like(
            d,
            value(f, "target")?,
            value(f, "ability_id")?,
            value(f, "attempt_id")?,
            f.contains_key("committed"),
        ),
        "spelltheft_attack_clear" => engine.clear_steal_spell_attack(d),
        "spelltheft_cast" => {
            let optional = |key: &str| -> Result<Option<u32>, String> {
                f.get(key)
                    .filter(|value| !value.trim().is_empty())
                    .map(|value| value.parse().map_err(|_| format!("Invalid {key}")))
                    .transpose()
            };
            let request = pcgen_core::spelltheft::StolenSpellCast {
                immediate_absorption: f.contains_key("immediate_absorption"),
                subsequent_turn: f.contains_key("subsequent_turn"),
                action_available: f.contains_key("action_available"),
                components_available: f.contains_key("components_available"),
                armor_failure: number(f, "armor_failure")?,
                shield_failure: number(f, "shield_failure")?,
                failure_die: optional("failure_die")?,
                deaf_die: optional("deaf_die")?,
                defensive_die: optional("defensive_die")?,
            };
            let own = f.get("own_spell").map(String::as_str).unwrap_or("").trim();
            if own.is_empty() {
                engine.cast_stolen_spell(d, value(f, "stored_id")?, &request)
            } else {
                let armor = pcgen_core::magic::ArmorContext {
                    armor: serde_json::from_value(serde_json::Value::String(
                        value(f, "armor_weight")?.into(),
                    ))
                    .map_err(|_| "Invalid actual armor weight")?,
                    shield: serde_json::from_value(serde_json::Value::String(
                        value(f, "shield_weight")?.into(),
                    ))
                    .map_err(|_| "Invalid actual shield weight")?,
                    armor_failure: request.armor_failure,
                    shield_failure: request.shield_failure,
                };
                engine.cast_spellthief_with_stolen_energy(
                    d,
                    value(f, "stored_id")?,
                    own,
                    armor,
                    &request,
                )
            }
        }
        "spelltheft_attack_queue" => {
            let random_roll = f
                .get("random")
                .filter(|value| !value.trim().is_empty())
                .map(|value| value.parse().map_err(|_| "Invalid random selection roll"))
                .transpose()?;
            let discard = f
                .get("discard")
                .map(String::as_str)
                .unwrap_or("")
                .lines()
                .map(str::trim)
                .filter(|id| !id.is_empty())
                .map(str::to_owned)
                .collect();
            engine.queue_steal_spell_attack(
                d,
                pcgen_core::spelltheft::StealSpellAttack {
                    target: value(f, "target")?.into(),
                    requested: f.get("resource").map(String::as_str).unwrap_or("").into(),
                    random_roll,
                    discard,
                    consume: spelleater_consumption(f)?,
                },
            )
        }
        "read_magic_ward_identify" => {
            let level = f
                .get("ward_spell_level")
                .filter(|value| !value.trim().is_empty())
                .map(|value| value.parse().map_err(|_| "Invalid symbol spell level"))
                .transpose()?;
            engine.identify_ward_with_read_magic(
                d,
                value(f, "reading_event")?,
                value(f, "session")?,
                value(f, "writing")?,
                value(f, "ward_kind")?,
                level,
                number(f, "spellcraft_die")?,
                value(f, "source")?,
                f.contains_key("actual_context"),
            )
        }
        "magical_inscription_register" => engine.register_magical_inscription(
            d,
            value(f, "writing")?,
            value(f, "document")?,
            number(f, "pages")?,
            value(f, "source")?,
        ),
        "native_read_magic_end" => {
            engine.end_native_read_magic(d, value(f, "session")?, value(f, "source")?)
        }
        "native_read_magic_decipher" => engine.decipher_with_native_read_magic(
            d,
            value(f, "reading_event")?,
            value(f, "session")?,
            value(f, "writing")?,
            scalar(f, "reading_started")?,
            number(f, "pages")?,
            value(f, "source")?,
            f.contains_key("actual_context"),
        ),
        "ghost_sound_listen" => {
            let bonus = f
                .get("external_listen_bonus")
                .filter(|value| !value.trim().is_empty())
                .map(|value| {
                    value
                        .parse()
                        .map_err(|_| "Invalid external Listen modifier")
                })
                .transpose()?;
            engine.listen_for_native_ghost_sound(
                d,
                value(f, "listen_event")?,
                value(f, "casting")?,
                value(f, "listener")?,
                number(f, "listen_die")?,
                bonus,
                scalar(f, "base_listen_dc")?,
                number(f, "doors")?,
                number(f, "walls")?,
                f.contains_key("listen_distracted"),
                f.contains_key("listen_retry"),
                value(f, "source")?,
                f.contains_key("actual_context"),
            )
        }
        "ghost_sound_proof" => engine.prove_native_ghost_sound(
            d,
            value(f, "casting")?,
            value(f, "listener")?,
            value(f, "source")?,
            f.contains_key("actual_context"),
        ),
        "ghost_sound_warning" => engine.warn_native_ghost_sound(
            d,
            value(f, "casting")?,
            value(f, "warning_from")?,
            value(f, "listener")?,
            value(f, "source")?,
            f.contains_key("actual_context"),
        ),
        "ghost_sound_hear" => {
            let die = f
                .get("will_die")
                .filter(|value| !value.trim().is_empty())
                .map(|value| value.parse().map_err(|_| "Invalid Will d20"))
                .transpose()?;
            engine.hear_native_ghost_sound_with_warning(
                d,
                value(f, "casting")?,
                value(f, "listener")?,
                die,
                f.contains_key("interaction"),
                value(f, "source")?,
                f.contains_key("actual_context"),
                f.contains_key("use_warning"),
            )
        }
        "ghost_sound_dismiss" => engine.dismiss_native_ghost_sound(
            d,
            value(f, "casting")?,
            value(f, "source")?,
            f.contains_key("actual_context"),
        ),
        "duskblade_ghost_sound" => {
            let defensive_die = f
                .get("defensive_die")
                .filter(|value| !value.trim().is_empty())
                .map(|value| {
                    value
                        .parse()
                        .map_err(|_| "Invalid defensive Concentration d20")
                })
                .transpose()?;
            let activation = pcgen_core::tactics::DetectMagicActivation {
                defensive_die,
                injuries: Vec::new(),
                environment: Vec::new(),
            };
            engine.activate_duskblade_ghost_sound(
                d,
                [scalar(f, "sound_x")?, scalar(f, "sound_y")?],
                value(f, "sound_character")?,
                number(f, "human_volume")?,
                value(f, "source")?,
                &activation,
                f.contains_key("sla_suppressed"),
                f.contains_key("actual_context"),
            )
        }
        "dancing_lights_dismiss" => engine.dismiss_dancing_lights(
            d,
            value(f, "casting")?,
            value(f, "source")?,
            f.contains_key("actual_context"),
        ),
        "dancing_lights_move" => {
            let positions = value(f, "light_positions")?
                .split_whitespace()
                .map(|entry| {
                    let (x, y) = entry.split_once(',').ok_or("Use x,y grid pairs")?;
                    Ok([
                        x.parse::<i32>().map_err(|_| "Invalid light x")?,
                        y.parse::<i32>().map_err(|_| "Invalid light y")?,
                    ])
                })
                .collect::<Result<Vec<[i32; 2]>, String>>()?;
            let feet = value(f, "light_path_feet")?
                .split_whitespace()
                .map(|value| {
                    value
                        .parse::<u32>()
                        .map_err(|_| "Invalid light path distance")
                })
                .collect::<Result<Vec<_>, _>>()?;
            engine.redirect_dancing_lights(
                d,
                value(f, "casting")?,
                [scalar(f, "center_x")?, scalar(f, "center_y")?],
                positions,
                feet,
                value(f, "source")?,
                f.contains_key("actual_context"),
            )
        }
        "duskblade_dancing_lights" => {
            let positions = value(f, "light_positions")?
                .split_whitespace()
                .map(|entry| {
                    let (x, y) = entry
                        .split_once(',')
                        .ok_or("Use x,y grid coordinates separated by spaces")?;
                    Ok([
                        x.parse::<i32>().map_err(|_| "Invalid light x")?,
                        y.parse::<i32>().map_err(|_| "Invalid light y")?,
                    ])
                })
                .collect::<Result<Vec<[i32; 2]>, String>>()?;
            let defensive_die = f
                .get("defensive_die")
                .filter(|value| !value.trim().is_empty())
                .map(|value| {
                    value
                        .parse()
                        .map_err(|_| "Invalid defensive Concentration d20")
                })
                .transpose()?;
            let activation = pcgen_core::tactics::DetectMagicActivation {
                defensive_die,
                injuries: Vec::new(),
                environment: Vec::new(),
            };
            engine.activate_duskblade_dancing_lights(
                d,
                [scalar(f, "center_x")?, scalar(f, "center_y")?],
                positions,
                value(f, "source")?,
                &activation,
                f.contains_key("sla_suppressed"),
                f.contains_key("actual_context"),
            )
        }
        "duskblade_read_magic" => {
            let defensive_die = f
                .get("defensive_die")
                .filter(|value| !value.trim().is_empty())
                .map(|value| {
                    value
                        .parse()
                        .map_err(|_| "Invalid defensive Concentration d20")
                })
                .transpose()?;
            let activation = pcgen_core::tactics::DetectMagicActivation {
                defensive_die,
                injuries: Vec::new(),
                environment: Vec::new(),
            };
            engine.activate_duskblade_read_magic(
                d,
                value(f, "source")?,
                &activation,
                f.contains_key("sla_suppressed"),
                f.contains_key("actual_context"),
            )
        }
        "duskblade_flare" => {
            let defensive_die = f
                .get("defensive_die")
                .filter(|value| !value.trim().is_empty())
                .map(|value| {
                    value
                        .parse()
                        .map_err(|_| "Invalid defensive Concentration d20")
                })
                .transpose()?;
            let activation = pcgen_core::tactics::DetectMagicActivation {
                defensive_die,
                injuries: Vec::new(),
                environment: Vec::new(),
            };
            engine.activate_duskblade_flare(
                d,
                value(f, "target")?,
                f.contains_key("sightless"),
                value(f, "source")?,
                &activation,
                f.contains_key("sla_suppressed"),
                f.contains_key("actual_context"),
            )
        }
        "spellthief_detect_start" | "warlock_detect_start" | "duskblade_detect_start" => {
            let defensive_die = f
                .get("defensive_die")
                .filter(|value| !value.trim().is_empty())
                .map(|value| {
                    value
                        .parse()
                        .map_err(|_| "Invalid defensive Concentration d20")
                })
                .transpose()?;
            let injuries = f
                .get("activation_injuries")
                .map(String::as_str)
                .unwrap_or("")
                .lines()
                .map(str::trim)
                .filter(|line| !line.is_empty())
                .map(|line| {
                    let (id, die) = line
                        .rsplit_once('|')
                        .ok_or("Use one hit ID | Concentration d20 per line")?;
                    Ok(pcgen_core::tactics::DetectionInjuryCheck {
                        hit_id: id.trim().into(),
                        die: die
                            .trim()
                            .parse()
                            .map_err(|_| "Invalid injury Concentration d20")?,
                    })
                })
                .collect::<Result<Vec<_>, String>>()?;
            let environment = f
                .get("activation_environment")
                .filter(|value| !value.trim().is_empty())
                .map(|value| {
                    serde_json::from_str(value)
                        .map_err(|error| format!("Invalid detection environment checks: {error}"))
                })
                .transpose()?
                .unwrap_or_default();
            let activation = pcgen_core::tactics::DetectMagicActivation {
                defensive_die,
                injuries,
                environment,
            };
            let class = match value(f, "op")? {
                "warlock_detect_start" => "Warlock",
                "duskblade_detect_start" => "Duskblade",
                _ => "Spellthief",
            };
            engine.activate_detect_magic_with_initial_auras(
                d,
                class,
                value(f, "area")?,
                f.contains_key("standard_available"),
                f.contains_key("sla_suppressed"),
                &activation,
                &magic_aura_facts(f)?,
            )
        }
        "spellthief_detect_end" => engine.end_spellthief_detect_magic(d),
        "spellthief_arcane_start" => engine.start_spellthief_arcane_sight(
            d,
            f.contains_key("own_action"),
            f.contains_key("swift_available"),
            f.contains_key("sla_suppressed"),
        ),
        "spellthief_arcane_end" => {
            engine.end_spellthief_arcane_sight(d, f.contains_key("standard_available"))
        }
        "spellthief_arcane_focus" => {
            let optional = |key: &str| -> Result<Option<u32>, String> {
                f.get(key)
                    .filter(|value| !value.trim().is_empty())
                    .map(|value| value.parse().map_err(|_| format!("Invalid {key}")))
                    .transpose()
            };
            engine.focus_spellthief_arcane_sight(
                d,
                value(f, "target")?,
                f.contains_key("standard_available"),
                f.contains_key("visible"),
                f.contains_key("sla_suppressed"),
                &pcgen_core::tactics::ArcaneSightCreatureFacts {
                    source: value(f, "source")?.into(),
                    has_arcane_casting: f.contains_key("has_arcane"),
                    has_divine_casting: f.contains_key("has_divine"),
                    has_spell_like_abilities: f.contains_key("has_sla"),
                    available_arcane_level: optional("arcane_level")?,
                    available_divine_level: optional("divine_level")?,
                    available_spell_like_level: optional("sla_level")?,
                },
            )
        }
        "spellthief_detect_injury" => {
            engine.resolve_detect_magic_injury(d, scalar(f, "injury_index")?, number(f, "die")?)
        }
        "lingering_magic_aura" => {
            let optional = |key: &str| -> Result<Option<u32>, String> {
                f.get(key)
                    .filter(|value| !value.trim().is_empty())
                    .map(|value| value.parse().map_err(|_| format!("Invalid {key}")))
                    .transpose()
            };
            engine.record_lingering_magic_aura(
                d,
                value(f, "aura_id")?,
                value(f, "aura_source")?,
                optional("spell_level")?,
                optional("item_level")?,
                scalar(f, "ended_at")?,
                number(f, "duration_die")?,
            )
        }
        "spellthief_detect_study" | "spellthief_arcane_scan" | "spellthief_detect_initial" => {
            let auras = magic_aura_facts(f)?;
            if value(f, "op")? == "spellthief_arcane_scan" {
                engine.scan_spellthief_arcane_sight(d, &auras, f.contains_key("sla_suppressed"))
            } else if value(f, "op")? == "spellthief_detect_initial" {
                engine.report_detect_magic_initial_round(
                    d,
                    &auras,
                    f.contains_key("sla_suppressed"),
                )
            } else {
                let grapple_die = f
                    .get("grapple_die")
                    .filter(|value| !value.trim().is_empty())
                    .map(|value| {
                        value
                            .parse::<u32>()
                            .map_err(|_| "Invalid grapple maintenance d20")
                    })
                    .transpose()?;
                let environment: Vec<pcgen_core::spelltheft::SpellLikeEnvironmentCheck> = f
                    .get("maintenance_environment")
                    .filter(|value| !value.trim().is_empty())
                    .map(|value| {
                        serde_json::from_str(value).map_err(|error| {
                            format!("Invalid detection maintenance environment: {error}")
                        })
                    })
                    .transpose()?
                    .unwrap_or_default();
                engine.study_spellthief_detect_magic_with_context(
                    d,
                    value(f, "area")?,
                    &auras,
                    f.contains_key("standard_available"),
                    f.contains_key("sla_suppressed"),
                    grapple_die,
                    &environment,
                )
            }
        }
        "ninja_ki_dodge_start" => engine.activate_ninja_ki_dodge(
            d,
            f.contains_key("own_action"),
            f.contains_key("swift_available"),
        ),
        "ninja_ki_dodge_check" => {
            let reroll = f
                .get("reroll")
                .filter(|value| !value.trim().is_empty())
                .map(|value| value.parse().map_err(|_| "Invalid Blind-Fight percentile"))
                .transpose()?;
            engine.ninja_concealment_reaction(
                d,
                value(f, "hit_id")?,
                number(f, "percentile")?,
                f.contains_key("true_seeing"),
                f.contains_key("bypass_invisible"),
                number(f, "other_concealment")?,
                f.contains_key("blind_fight"),
                reroll,
            )
        }
        "scout_free_movement" => engine.scout_free_movement(
            d,
            serde_json::from_value(serde_json::Value::String(value(f, "freedom_case")?.into()))
                .map_err(|_| "Invalid Free Movement case")?,
        ),
        "scout_sense_target" => engine.record_scout_sensory_context(
            d,
            value(f, "target")?,
            f.contains_key("channels_blocked"),
            f.contains_key("vacuum"),
        ),
        "scout_crossbow_reload" => engine.scout_crossbow_reload(
            d,
            serde_json::from_value(serde_json::Value::String(value(f, "crossbow")?.into()))
                .map_err(|_| "Invalid crossbow type")?,
        ),
        "scout_skirmish_clear" => engine.clear_scout_skirmish(d),
        "scout_skirmish_queue" => {
            let dice = value(f, "dice")?
                .split_whitespace()
                .map(|die| die.parse().map_err(|_| "Invalid Skirmish d6"))
                .collect::<Result<Vec<u32>, _>>()?;
            engine.queue_scout_skirmish(
                d,
                pcgen_core::tactics::SkirmishStrike {
                    target: value(f, "target")?.into(),
                    dice,
                    anatomy_visible: f.contains_key("anatomy_visible"),
                    vital_spot_reachable: f.contains_key("vital_reachable"),
                },
            )
        }
        "scout_flawless_stride"
        | "tracking"
        | "trail_presence"
        | "hide_opposed"
        | "hide_eligibility"
        | "undergrowth"
        | "age_transition" => super::tracking_forms::execute(engine, d, f),
        "favored_enemy_skill" => super::favored_enemy_forms::skill(engine, d, f),
        "actor_subtypes" => super::favored_enemy_forms::subtypes(d, f),
        "ascetic_mage_empower"
        | "wild_shape_forced_return"
        | "companion_shared_end"
        | "druid_fall"
        | "druid_atonement"
        | "druid_equipment_use"
        | "druid_equipment_violation"
        | "animal_companion_synchronize"
        | "animal_companion_enchantment_save"
        | "animal_companion_handle"
        | "animal_companion_ceremony_interrupt"
        | "thousand_faces_change"
        | "thousand_faces_end"
        | "wild_shape_attacks"
        | "wild_shape_start"
        | "wild_shape_end" => super::druid_forms::execute(engine, d, f),
        "knight_loyalty_lucky"
        | "knight_rally_presence"
        | "knight_rally_record"
        | "knight_rally_retry"
        | "knight_call_battle"
        | "knight_code_violation"
        | "knight_loyalty_record"
        | "knight_loyalty_native"
        | "knight_loyalty_external"
        | "knight_land_movement"
        | "knight_land_movement_clear"
        | "knight_shield_block"
        | "knight_foe_turn"
        | "knight_foe_turn_end"
        | "knight_ac"
        | "knight_terrain"
        | "knight_land_path"
        | "knight_path_plan"
        | "knight_vigilant" => super::knight_defense_forms::execute(engine, d, f),
        "spirit_form_weapon_zero"
        | "spirit_form_weapon_defense"
        | "shield_ally_activate"
        | "shield_ally_end_turn"
        | "shield_ally_commit"
        | "record_riding_mount"
        | "incoming_weapon_hit"
        | "mounted_combat_reaction"
        | "incoming_weapon_cancelled_close"
        | "incoming_weapon_damage" => super::mounted_forms::execute(engine, d, f),
        "melee_weapon_attack" => super::tactical_forms::melee(engine, d, f),
        "register_trap" => engine.register_trap(
            d,
            value(f, "trap")?,
            number(f, "search_dc")?,
            number(f, "disable_dc")?,
            f.contains_key("magical"),
            f.contains_key("disarmable"),
        ),
        "core_uncanny_flanking" => engine.core_uncanny_flanking(d, number(f, "rogue_levels")?),
        "trap_weapon_attack" => {
            let traits: Vec<pcgen_core::combat::WeaponTrait> =
                serde_json::from_str(value(f, "trap_weapon_traits")?)
                    .map_err(|error| format!("Invalid trap weapon traits: {error}"))?;
            engine.resolve_mechanical_trap_weapon_attack(
                d,
                &pcgen_core::rogue::TrapWeaponAttackRequest {
                    event: value(f, "trap_attack_event")?.into(),
                    trap: value(f, "trap")?.into(),
                    source_actor: value(f, "trap_source_actor")?.into(),
                    source: value(f, "trap_attack_source")?.into(),
                    die: number(f, "trap_attack_die")?,
                    attack_modifier: scalar(f, "trap_attack_modifier")?,
                    baseline_ac: scalar(f, "trap_baseline_ac")?,
                    denied_dexterity: f.contains_key("denied_dexterity"),
                    delivery: if f.contains_key("trap_attack_ranged") {
                        pcgen_core::tactics::PhysicalWeaponSource::Ranged
                    } else {
                        pcgen_core::tactics::PhysicalWeaponSource::Melee
                    },
                    traits,
                },
            )
        }
        "trap_sense_defense" => {
            let roll = f.get("roll").filter(|value| !value.trim().is_empty());
            let dc = f.get("dc").filter(|value| !value.trim().is_empty());
            let reflex = match (roll, dc) {
                (Some(roll), Some(dc)) => Some((
                    roll.parse().map_err(|_| "Invalid Reflex d20")?,
                    dc.parse().map_err(|_| "Invalid trap DC")?,
                )),
                (None, None) => None,
                _ => return Err("Supply both the Reflex die and DC, or leave both blank".into()),
            };
            engine.trap_sense_defense(
                d,
                value(f, "trap")?,
                f.contains_key("denied_dexterity"),
                reflex,
            )
        }
        "trap_skill" => {
            let action =
                serde_json::from_value(serde_json::Value::String(value(f, "trap_action")?.into()))
                    .map_err(|_| "Invalid trap action")?;
            let roll = f
                .get("roll")
                .filter(|value| !value.trim().is_empty())
                .map(|value| value.parse().map_err(|_| "Invalid trap skill d20"))
                .transpose()?;
            if f.contains_key("resolve_work") {
                let work = pcgen_core::rogue::TrapWork {
                    tools: serde_json::from_value(serde_json::Value::String(
                        value(f, "tools")?.into(),
                    ))
                    .map_err(|_| "Invalid trap tools")?,
                    included_tool_modifier: scalar(f, "included_tools")?,
                    complexity: serde_json::from_value(serde_json::Value::String(
                        value(f, "complexity")?.into(),
                    ))
                    .map_err(|_| "Invalid device complexity")?,
                    time_dice: f
                        .get("time_dice")
                        .map(String::as_str)
                        .unwrap_or("")
                        .split_whitespace()
                        .map(|die| die.parse().map_err(|_| "Invalid duration d4"))
                        .collect::<Result<Vec<u32>, _>>()?,
                    leave_no_trace: f.contains_key("no_trace"),
                    uninterrupted: f.contains_key("uninterrupted"),
                };
                engine.resolve_trap_work(
                    d,
                    value(f, "trap")?,
                    action,
                    roll,
                    f.contains_key("distracted"),
                    &work,
                )
            } else {
                engine.resolve_trap_skill_with_take_ten(
                    d,
                    value(f, "trap")?,
                    action,
                    roll,
                    f.contains_key("distracted"),
                )
            }
        }
        "heroics_hearing_resumed"
        | "heroics_hearing_ended"
        | "heroics_start"
        | "heroics_stop"
        | "bard_suggestion"
        | "bard_suggestion_restored_sr"
        | "bard_suggestion_complete"
        | "fascinate_threat"
        | "fascinate_start"
        | "fascinate_maintain"
        | "countersong_stop"
        | "countersong_retry"
        | "countersong_round"
        | "competence_start"
        | "competence_maintain"
        | "competence_check"
        | "courage_start"
        | "courage_stop"
        | "courage_listener"
        | "save_morale_included" => super::bard_forms::execute(engine, d, f),
        "greatness_hearing_ended"
        | "greatness_competence"
        | "greatness_start"
        | "greatness_stop"
        | "bard_concentration"
        | "freedom_release"
        | "freedom_start"
        | "freedom_maintain"
        | "freedom_stop" => super::bard_forms::execute(engine, d, f),
        "skill_total" => super::rogue_forms::skill_total(engine, d, f),
        "defensive_roll" => super::rogue_forms::defensive(engine, d, f),
        "slippery_mind" => engine.retry_slippery_mind(d, value(f, "retry")?, number(f, "roll")?),
        "monk_ki_suppression" => engine.record_monk_ki_strike_suppression(
            d,
            value(f, "ki_source")?,
            f.contains_key("ki_source_present"),
        ),
        "monk_diamond_body_suppression" => engine.record_monk_diamond_body_suppression(
            d,
            value(f, "diamond_body_source")?,
            f.contains_key("diamond_body_present"),
        ),
        "magical_type_precedence" => engine.record_magical_type_precedence(
            d,
            serde_json::from_value(serde_json::Value::String(value(f, "type_priority")?.into()))
                .map_err(|_| "Choose an actual capstone precedence")?,
            value(f, "type_priority_source")?,
            f.contains_key("type_priority_confirmed"),
        ),
        "slippery_mind_forgo" => engine.forgo_slippery_mind(d, value(f, "retry")?),
        "ability_recovery_day" => {
            let targets = value(f, "recovery_target")?
                .lines()
                .map(str::trim)
                .filter(|target| !target.is_empty())
                .map(str::to_owned)
                .collect::<Vec<_>>();
            let care: Option<std::collections::BTreeMap<String, u32>> =
                if f.contains_key("recovery_care") {
                    Some(
                        serde_json::from_str(value(f, "recovery_care_rolls")?)
                            .map_err(|error| format!("Invalid per-patient Heal rolls: {error}"))?,
                    )
                } else {
                    None
                };
            engine.recover_ability_damage_group_day(
                d,
                &targets,
                f.contains_key("recovery_bed_rest"),
                f.contains_key("recovery_allowed"),
                care.as_ref(),
                f.contains_key("recovery_care_conditions"),
                value(f, "recovery_source")?,
            )
        }
        "paladin_fall" => engine.record_paladin_fall(
            d,
            serde_json::from_value(serde_json::Value::String(value(f, "reason")?.into()))
                .map_err(|_| "Invalid fall reason")?,
            value(f, "note")?,
        ),
        "paladin_courage_suppression" => engine.record_paladin_courage_suppression(
            d,
            f.contains_key("suppressed"),
            value(f, "source")?,
        ),
        "paladin_atonement" => {
            engine.record_paladin_atonement(d, value(f, "note")?, f.contains_key("completed"))
        }
        "devoted_inquisitor_save" => engine.record_devoted_inquisitor_save(d, number(f, "roll")?),
        "paladin_smite" => super::paladin_forms::smite(engine, d, f),
        "paladin_mount_bind" => engine.bind_paladin_mount(
            d,
            value(f, "mount_actor")?,
            value(f, "mount_source")?,
            value(f, "mount_gear")?
                .lines()
                .map(str::trim)
                .filter(|item| !item.is_empty())
                .map(str::to_owned)
                .collect(),
        ),
        "paladin_mount_call" => engine.call_paladin_mount(
            d,
            value(f, "mount_x")?
                .parse()
                .map_err(|_| "Invalid mount arrival X")?,
            value(f, "mount_y")?
                .parse()
                .map_err(|_| "Invalid mount arrival Y")?,
            f.contains_key("mount_arrival_clear"),
        ),
        "paladin_mount_dismiss" => engine.dismiss_paladin_mount(d),
        "paladin_mount_death" => {
            engine.record_paladin_mount_death(d, value(f, "mount_death_source")?)
        }
        "paladin_mount_release" => engine.release_paladin_mount(d),
        "paladin_mount_saves" => {
            let mut own = [0; 3];
            let mut included = [0; 3];
            for index in 0..3 {
                own[index] = value(f, &format!("mount_own_{index}"))?
                    .parse()
                    .map_err(|_| "Invalid mount own base save")?;
                included[index] = value(f, &format!("mount_included_{index}"))?
                    .parse()
                    .map_err(|_| "Invalid included base save")?;
            }
            engine.record_paladin_mount_saves(
                d,
                pcgen_core::class_play::PaladinMountSaveFacts {
                    source: value(f, "mount_save_source")?.into(),
                    own_base: own,
                    included_base: included,
                },
            )
        }
        "paladin_remove_disease" => {
            let defensive = f
                .get("paladin_disease_defensive_die")
                .filter(|value| !value.trim().is_empty())
                .map(|value| {
                    value
                        .parse()
                        .map_err(|_| "Invalid defensive Concentration d20")
                })
                .transpose()?;
            let mut injuries = Vec::new();
            for index in 0..4 {
                let hit = f
                    .get(&format!("disease_injury_{index}_id"))
                    .map(String::as_str)
                    .unwrap_or("")
                    .trim();
                let die = f
                    .get(&format!("disease_injury_{index}_die"))
                    .map(String::as_str)
                    .unwrap_or("")
                    .trim();
                if hit.is_empty() && die.is_empty() {
                    continue;
                }
                if hit.is_empty() {
                    return Err("Select the actual injury for each Concentration roll".into());
                }
                injuries.push(pcgen_core::spelltheft::SpellLikeActivationInjury {
                    hit_id: hit.into(),
                    die: die
                        .parse()
                        .map_err(|_| "Supply a Concentration d20 for each selected injury")?,
                });
            }
            let sr = f
                .get("paladin_disease_sr_die")
                .filter(|value| !value.trim().is_empty())
                .map(|value| value.parse().map_err(|_| "Invalid Remove Disease SR d20"))
                .transpose()?;
            let fortitude = f
                .get("paladin_disease_fortitude_die")
                .filter(|value| !value.trim().is_empty())
                .map(|value| value.parse().map_err(|_| "Invalid recipient Fortitude d20"))
                .transpose()?;
            let mut environment = Vec::new();
            for key in [
                "vigorous_motion",
                "violent_motion",
                "extraordinary_motion",
                "entangled",
                "blinding_wind_rain",
                "wind_driven_debris",
            ] {
                if !f.contains_key(&format!("disease_env_{key}")) {
                    continue;
                }
                environment.push(pcgen_core::spelltheft::SpellLikeEnvironmentCheck {
                    kind: serde_json::from_value(serde_json::Value::String(key.into()))
                        .map_err(|_| "Invalid environment kind")?,
                    die: number(f, &format!("disease_env_{key}_die"))?,
                    source: value(f, &format!("disease_env_{key}_source"))?.into(),
                    actual_during_activation: true,
                    spell: None,
                });
            }
            for index in 0..2 {
                if !f.contains_key(&format!("disease_spell_{index}_actual")) {
                    continue;
                }
                environment.push(pcgen_core::spelltheft::SpellLikeEnvironmentCheck {
                    kind: pcgen_core::tactics::DetectionEnvironment::NondamagingSpell,
                    die: number(f, &format!("disease_spell_{index}_die"))?,
                    source: value(f, &format!("disease_spell_{index}_source"))?.into(),
                    actual_during_activation: true,
                    spell: Some(pcgen_core::spelltheft::SpellLikeDistractionSource {
                        casting: value(f, &format!("disease_spell_{index}_casting"))?.into(),
                        round: number(f, &format!("disease_spell_{index}_round"))?,
                    }),
                });
            }
            engine.paladin_remove_disease_with_environment(
                d,
                value(f, "target")?,
                f.contains_key("resistance_lowered"),
                defensive,
                f.contains_key("paladin_disease_threats_resolved"),
                f.contains_key("paladin_disease_suppressed"),
                &injuries,
                sr,
                f.contains_key("paladin_disease_save_waived"),
                fortitude,
                &environment,
            )
        }
        "disease_cure_minimum" => engine.record_disease_cure_minimum(
            d,
            scalar(f, "disease_index")?,
            number(f, "minimum_caster_level")?,
            value(f, "source")?,
            f.contains_key("actual_rule"),
        ),
        "wild_empathy" => super::social_forms::execute(engine, d, f),
        "bardic_knowledge"
        | "dragon_vitality"
        | "dragon_commune_begin"
        | "dragon_commune_distraction"
        | "dragon_commune_maintain"
        | "dragon_commune_injury"
        | "dragon_commune_end"
        | "dragon_commune_answer"
        | "resolve_feature"
        | "combat_facts"
        | "end_rage"
        | "ability_time"
        | "end_ability_encounter" => super::feature_forms::execute(engine, d, f),
        "cast_record" => {
            let mut cloaked_target_sources = std::collections::BTreeMap::new();
            for entry in f
                .get("cloaked_target_sources")
                .map(String::as_str)
                .unwrap_or("")
                .split(';')
                .map(str::trim)
                .filter(|entry| !entry.is_empty())
            {
                let (target, source) = entry.split_once('=').ok_or(
                    "Cloaked target evidence must use actor=source entries separated by semicolons",
                )?;
                if cloaked_target_sources
                    .insert(target.trim().to_owned(), source.trim().to_owned())
                    .is_some()
                {
                    return Err("Duplicate Cloaked Casting actor evidence".into());
                }
            }
            let mut request = CastRequest {
                cloaked_target_sources,
                quick_cast: f.contains_key("quick_cast"),
                target: f.get("cast_target").filter(|s| !s.is_empty()).cloned(),
                target_denied_dex: f.contains_key("target_denied_dex"),
                class_id: value(f, "track")?.into(),
                spell: value(f, "spell")?.into(),
                ..Default::default()
            };
            for name in [
                "empower", "enlarge", "extend", "maximize", "silent", "still", "widen", "quicken",
            ] {
                if f.contains_key(&format!("apply_{name}"))
                    || f.contains_key(&format!("sudden_{name}"))
                {
                    let rule = serde_json::from_value(serde_json::Value::String(name.into()))
                        .map_err(|_| "Unknown metamagic")?;
                    request.metamagic.push(rule);
                    if f.contains_key(&format!("sudden_{name}")) {
                        request.sudden.push(rule);
                    }
                }
            }
            let instant = value(f, "instant")?;
            if !instant.is_empty() {
                let rule = serde_json::from_value(serde_json::Value::String(instant.into()))
                    .map_err(|_| "Unknown metamagic")?;
                request.instant_metamagic = Some(rule);
                if !request.metamagic.contains(&rule) {
                    request.metamagic.push(rule);
                }
            }
            if f.get("domain_sacrifice")
                .is_some_and(|name| !name.trim().is_empty())
                && ([
                    "illumination_mode",
                    "familiar_toucher",
                    "familiar_spell",
                    "companion_spell",
                    "mount_spell",
                ]
                .iter()
                .any(|key| f.get(*key).is_some_and(|value| !value.trim().is_empty()))
                    || f.contains_key("familiar_touch_contact"))
            {
                return Err("Domain conversion cannot be combined with another delivery path; its preparation payment must not be silently ignored".into());
            }
            if f.get("cleric_prepared_origin")
                .is_some_and(|value| !value.is_empty())
                && ([
                    "domain_sacrifice",
                    "illumination_mode",
                    "familiar_toucher",
                    "familiar_spell",
                    "companion_spell",
                    "mount_spell",
                ]
                .iter()
                .any(|key| f.get(*key).is_some_and(|value| !value.trim().is_empty()))
                    || f.contains_key("familiar_touch_contact")
                    || f.contains_key("invisibility_attack"))
            {
                return Err("Prepared-origin casting requires its own delivery path; do not combine it with conversion, sharing or alternate delivery")?;
            }
            if let Some(mode) = f.get("illumination_mode").filter(|value| !value.is_empty()) {
                if [
                    "familiar_toucher",
                    "familiar_spell",
                    "companion_spell",
                    "mount_spell",
                ]
                .iter()
                .any(|key| f.get(*key).is_some_and(|value| !value.trim().is_empty()))
                    || f.contains_key("familiar_touch_contact")
                    || f.contains_key("invisibility_attack")
                {
                    return Err("Choose one delivery: direct illumination object touch or familiar/companion/mount delivery; the direct object operation is not a completed foe attack".into());
                }
                return match mode.as_str() {
                    "establish" => engine.cast_native_illumination(
                        d,
                        &request,
                        value(f, "illumination_anchor")?,
                        value(f, "illumination_source")?,
                    ),
                    "dispel" => engine.cast_light_to_dispel(
                        d,
                        &request,
                        value(f, "opposing_illumination")?,
                        value(f, "illumination_source")?,
                    ),
                    _ => Err("Invalid illumination use".into()),
                };
            }
            if let Some(familiar) = f
                .get("familiar_toucher")
                .filter(|value| !value.trim().is_empty())
            {
                if ["familiar_spell", "companion_spell", "mount_spell"]
                    .iter()
                    .any(|key| f.get(*key).is_some_and(|value| !value.is_empty()))
                    || f.contains_key("invisibility_attack")
                {
                    return Err("Familiar touch designation uses its own casting path; simultaneous sharing and completed foe-attack classification are not implemented for this path".into());
                }
                engine.cast_familiar_touch_spell(
                    d,
                    &request,
                    familiar.trim(),
                    f.contains_key("familiar_touch_contact"),
                )
            } else if let Some(mode) = f.get("familiar_spell").filter(|value| !value.is_empty()) {
                if f.contains_key("invisibility_attack") {
                    return Err("Familiar sharing is a self/companion delivery path; do not classify it as a completed foe-targeting spell".into());
                }
                let animal = f.get("companion_spell").filter(|value| !value.is_empty());
                let mount = f.get("mount_spell").filter(|value| !value.is_empty());
                if (animal.is_some() || mount.is_some())
                    && (mode != "share_self"
                        || animal.is_some_and(|value| value != "share_self")
                        || mount.is_some_and(|value| value != "share_self"))
                {
                    return Err(
                        "Simultaneous sharing requires Share Self for every selected recipient"
                            .into(),
                    );
                }
                let mode = serde_json::from_value(serde_json::Value::String(mode.clone()))
                    .map_err(|_| "Invalid familiar spell mode")?;
                engine.cast_familiar_spell(d, &request, mode, animal.is_some(), mount.is_some())
            } else if let Some(mode) = f.get("mount_spell").filter(|value| !value.is_empty()) {
                if f.contains_key("invisibility_attack") {
                    return Err("Mount sharing is a separate delivery path; do not classify its casting as a completed foe-targeting spell".into());
                }
                if let Some(companion_mode) =
                    f.get("companion_spell").filter(|value| !value.is_empty())
                {
                    if mode != "share_self" || companion_mode != "share_self" {
                        return Err("Simultaneous native sharing requires Share Self for both recipients; Personal Instead selects one recipient".into());
                    }
                    return engine.cast_companion_and_mount_spell(d, &request);
                }
                let mode = serde_json::from_value(serde_json::Value::String(mode.clone()))
                    .map_err(|_| "Invalid mount spell mode")?;
                engine.cast_paladin_mount_spell(d, &request, mode)
            } else if let Some(mode) = f.get("companion_spell").filter(|value| !value.is_empty()) {
                if f.contains_key("invisibility_attack") {
                    return Err("Companion sharing is a separate delivery path; do not classify its casting as a completed foe-targeting spell".into());
                }
                let mode = serde_json::from_value(serde_json::Value::String(mode.clone()))
                    .map_err(|_| "Invalid companion spell mode")?;
                engine.cast_companion_spell(d, &request, mode)
            } else if let Some(origin) = f
                .get("cleric_prepared_origin")
                .filter(|value| !value.is_empty())
            {
                let domain = match origin.as_str() {
                    "ordinary" => false,
                    "domain" => true,
                    _ => return Err("Choose ordinary or domain prepared origin".into()),
                };
                engine.cast_cleric_prepared_origin(
                    d,
                    &request,
                    domain,
                    value(f, "cleric_prepared_source")?,
                )
            } else if let Some(sacrifice) = f
                .get("domain_sacrifice")
                .filter(|name| !name.trim().is_empty())
            {
                if f.contains_key("invisibility_attack") {
                    return Err("Domain conversion requires its own invisibility ordering integration; do not classify it through this ordinary-cast shortcut".into());
                }
                let timing = match f
                    .get("domain_sudden_timing")
                    .map(String::as_str)
                    .unwrap_or("")
                {
                    "" => None,
                    "no_delay" => Some((true, value(f, "domain_sudden_source")?)),
                    "delay" => Some((false, value(f, "domain_sudden_source")?)),
                    _ => return Err("Invalid Sudden conversion timing ruling".into()),
                };
                if d.class_play.spontaneous_domain_casting.is_some() {
                    engine.cast_spontaneous_domain_with_sudden_timing(
                        d,
                        &request,
                        sacrifice,
                        value(f, "domain_conversion_source")?,
                        timing,
                    )
                } else {
                    engine.cast_spontaneous_cleric_with_sudden_timing(
                        d,
                        &request,
                        sacrifice,
                        value(f, "domain_conversion_source")?,
                        timing,
                    )
                }
            } else {
                engine.cast_and_record_with_invisibility_attack(
                    d,
                    &request,
                    f.contains_key("invisibility_attack"),
                )
            }
        }
        "scene_actor" => super::scene_forms::execute(engine, d, f),
        "refresh" => engine.refresh_class_resources(d, value(f, "period")?),
        "advance_class" => engine.advance_class_time(d, number(f, "seconds")?),
        "ability" => {
            let request = match value(f, "ability")? {
                "wings" => ClassActionRequest::GrowWings {
                    spent_seconds: 0,
                    use_seconds: number(f, "seconds")?,
                    armor_or_restrictive_clothing: f.contains_key("restricted"),
                    grappling: f.contains_key("grappling"),
                },
                "sacred_spell" => ClassActionRequest::SacredSpell {
                    spell: value(f, "spell")?.into(),
                    spent: 0,
                },
                "exorcism" => ClassActionRequest::Exorcism {
                    roll: number(f, "roll")?,
                    possessor_hit_dice: number(f, "hd")?,
                    possessor_charisma: value(f, "cha")?.parse().map_err(|_| "Invalid Charisma")?,
                },
                "defense" => ClassActionRequest::SacredDefense {
                    target_kind: value(f, "target_kind")?.into(),
                    desecrated: f.contains_key("desecrated"),
                },
                "tapestry" => ClassActionRequest::WeaveTapestry {
                    class_id: value(f, "track")?.into(),
                    roll: roll(f)?,
                    threatened: f.contains_key("threatened"),
                    distracted: f.contains_key("distracted"),
                    members: parse_targets(f, "members_")?.recipients,
                },
                _ => return Err("Unknown class ability".into()),
            };
            engine.use_class_ability(
                d,
                &request,
                f.get("victim").map(String::as_str).unwrap_or(""),
                f.get("possessor").map(String::as_str).unwrap_or(""),
            )
        }
        "register_trigger" | "use_trigger" | "register_preset" => {
            super::item_forms::execute(engine, d, f)
        }
        "save_defenses"
        | "resolve_defenses"
        | "save_health"
        | "advance_effect"
        | "dying_turn"
        | "environmental_check"
        | "rest_armor_fatigue"
        | "sleep_armor"
        | "hard_ground_fall"
        | "damage_concentration" => super::defense_forms::execute(engine, d, f),
        "metamagic_use" => {
            let rule = |s: &str| {
                serde_json::from_value(serde_json::Value::String(s.into()))
                    .map_err(|_| "Unknown metamagic".to_string())
            };
            let existing = f
                .keys()
                .filter_map(|s| s.strip_prefix("existing_"))
                .map(rule)
                .collect::<Result<Vec<_>, _>>()?;
            engine.use_metamagic_feature(
                d,
                &MetamagicRequest {
                    mode: serde_json::from_value(serde_json::Value::String(
                        value(f, "mode")?.into(),
                    ))
                    .map_err(|_| "Unknown ability")?,
                    spell: value(f, "spell")?.into(),
                    spell_list: value(f, "spell_list")?.into(),
                    existing,
                    apply: rule(value(f, "apply")?)?,
                    inside_sanctum: false,
                    roll: roll(f)?,
                    threatened: f.contains_key("threatened"),
                    distracted: f.contains_key("distracted"),
                    spent: 0,
                    adjacent: f.contains_key("adjacent"),
                    within_effect: f.contains_key("within"),
                    willing_ally: f.contains_key("willing"),
                    readied_action: f.contains_key("readied"),
                    ongoing_effect: f.contains_key("ongoing"),
                },
            )
        }
        "store_weaving" => engine.store_weaving(
            d,
            &CastRequest {
                spellguard_touch: f.contains_key("spellguard_touch"),
                class_id: d
                    .class_play
                    .resources
                    .tapestry
                    .as_ref()
                    .ok_or("No tapestry")?
                    .casting_track
                    .clone(),
                spell: value(f, "spell")?.into(),
                tapestry_targets: Some(parse_targets(f, "")?),
                ..Default::default()
            },
        ),
        "release_weaving" => {
            let n = d
                .class_play
                .resources
                .tapestry
                .as_ref()
                .ok_or("No tapestry")?
                .stored
                .len();
            let targets = (0..n)
                .map(|i| parse_targets(f, &format!("s{i}_")))
                .collect::<Result<Vec<_>, _>>()?;
            engine.release_weaving(d, &targets)
        }
        _ => Err("Unknown operation".into()),
    }
}
