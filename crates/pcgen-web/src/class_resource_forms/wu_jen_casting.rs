//! Wu Jen spellbook, Watchful/Guardian Spirit, taboo, and one-round casting forms.

use super::super::forms::{
    activation_injuries, activation_injury_inputs, begin, check, input, number, value,
};
use super::super::ui::escape;
use super::serde_form::{
    checkbox, deserialize_form, from_str, opt_from_str, parse_enum, scalar, select,
};
use pcgen_core::magic::{ArmorContext, CastRequest, SaveKind};
use pcgen_engine::{class_play::PlayResult, CharacterDraft, Engine};
use serde::Deserialize;
use std::collections::BTreeMap;
use std::fmt::Write;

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
    let rev = d.class_play.revision;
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
        .chain(
            d.class_play
                .arcane
                .wu_jen_book_access
                .keys()
                .map(String::as_str),
        )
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
    if engine.has_guardian_spirit(d) || d.class_play.arcane.guardian_spirit_save.is_some() {
        out.push_str("<details><summary>Guardian Spirit saving throw</summary><p>Immediately reroll one saving throw per day. Use the replacement even if worse. This is separate from initiative rerolls.</p>");
        let used = d
            .class_play
            .scene
            .resources
            .daily
            .get("guardian_spirit_save")
            .copied()
            .unwrap_or(0);
        let _ = write!(out, "<p>Saving-throw rerolls spent today: {used}/1.</p>");
        if let Some(pending) = &d.class_play.arcane.guardian_spirit_save {
            let _ = write!(
                out,
                "<p>Pending {:?} save: {}, round {}, encounter second {}, replacement d20 {}.</p>",
                pending.kind,
                escape(&pending.casting),
                pending.round,
                pending.seconds,
                pending.reroll
            );
            begin(out, id, rev, "guardian_spirit_clear");
            out.push_str("<button>Clear unused save input</button></form>");
        } else if used == 0 && engine.has_guardian_spirit(d) {
            begin(out, id, rev, "guardian_spirit_queue");
            out.push_str("<label>Incoming casting<select name=\"guardian_casting\">");
            for (casting, effect) in d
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
            check(
                out,
                "Use immediately after the original save roll, before its consequences are committed",
                "guardian_immediate",
            );
            out.push_str("<button>Queue Guardian Spirit save replacement</button></form><p>Then resolve the incoming spell save with its original d20. The engine applies the queued replacement and spends the use only for an actual save.</p>");
            begin(out, id, rev, "guardian_spirit_poison_queue");
            out.push_str("<label>Poison exposure on self<select name=\"guardian_exposure\">");
            for (index, exposure) in d
                .class_play
                .combat
                .tactics
                .poison_exposures
                .iter()
                .enumerate()
                .filter(|(_, exposure)| exposure.target == "self")
            {
                let progress = d
                    .class_play
                    .combat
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
            check(
                out,
                "Use immediately after the original poison save roll, before consequences are committed",
                "guardian_poison_immediate",
            );
            out.push_str("<button>Queue poison save replacement</button></form><p>Resolve that poison stage with its original save die. The queued replacement changes its actual native save result; it grants no new poison save.</p>");
            if d.class_play
                .martial_stealth
                .slippery_mind
                .values()
                .any(|retry| {
                    !retry.resolved && retry.due_seconds == d.class_play.scene.encounter.seconds
                })
            {
                begin(out, id, rev, "guardian_spirit_slippery_queue");
                out.push_str("<label>Due Slippery Mind retry<select name=\"guardian_retry\">");
                for (key, retry) in
                    d.class_play
                        .martial_stealth
                        .slippery_mind
                        .iter()
                        .filter(|(_, retry)| {
                            !retry.resolved
                                && retry.due_seconds == d.class_play.scene.encounter.seconds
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
                check(
                    out,
                    "Use immediately after the original retry roll, before consequences are committed",
                    "guardian_slippery_immediate",
                );
                out.push_str("<button>Queue Slippery Mind save replacement</button></form><p>Then resolve the selected retry with its original d20. Guardian Spirit changes the roll without granting another retry.</p>");
            }
            if d.class_play.divine.necromancy.diseases.iter().any(|case| {
                case.target == "self" && case.due <= d.class_play.scene.encounter.seconds
            }) {
                begin(out, id, rev, "guardian_spirit_disease_queue");
                out.push_str("<label>Due daily disease save<select name=\"guardian_disease\">");
                for (index, case) in d
                    .class_play
                    .divine
                    .necromancy
                    .diseases
                    .iter()
                    .enumerate()
                    .filter(|(_, case)| {
                        case.target == "self" && case.due <= d.class_play.scene.encounter.seconds
                    })
                {
                    let _ = write!(
                        out,
                        "<option value=\"{index}\">{index}: {} · due {} · consecutive successes {}</option>",
                        escape(&case.rule.name),
                        case.due,
                        case.successes
                    );
                }
                out.push_str("</select></label>");
                input(
                    out,
                    "Replacement Fortitude d20 (1–20)",
                    "guardian_disease_die",
                    "",
                    "number",
                );
                check(
                    out,
                    "Replace only the extra blindness/drain save if actual damage triggers it; leave the primary daily save unchanged",
                    "guardian_disease_extra",
                );
                check(
                    out,
                    "Use immediately after the selected original disease save roll, before consequences are committed",
                    "guardian_disease_immediate",
                );
                out.push_str("<button>Queue daily disease save replacement</button></form><p>Then resolve the selected disease's daily save with its original d20. This does not grant an extra daily save or replace an initial infection check.</p>");
            }
            if d.class_play
                .divine
                .necromancy
                .negative_levels
                .iter()
                .any(|level| {
                    level.target == "self" && level.due <= d.class_play.scene.encounter.seconds
                })
            {
                begin(out, id, rev, "guardian_spirit_negative_level_queue");
                out.push_str(
                    "<label>Due negative-level removal save<select name=\"guardian_negative_level\">",
                );
                for (index, level) in d
                    .class_play
                    .divine
                    .necromancy
                    .negative_levels
                    .iter()
                    .enumerate()
                    .filter(|(_, level)| {
                        level.target == "self" && level.due <= d.class_play.scene.encounter.seconds
                    })
                {
                    let _ = write!(
                        out,
                        "<option value=\"{index}\">Negative level {index} · due {} · DC {}</option>",
                        level.due, level.dc
                    );
                }
                out.push_str("</select></label>");
                input(
                    out,
                    "Replacement Fortitude d20 (1–20)",
                    "guardian_negative_die",
                    "",
                    "number",
                );
                check(
                    out,
                    "Use immediately after the original removal save roll, before consequences are committed",
                    "guardian_negative_immediate",
                );
                out.push_str("<button>Queue negative-level save replacement</button></form><p>Then resolve that negative level normally with the original d20. This grants no early or additional removal save.</p>");
            }
        }
        out.push_str("</details>");
    }
    if !d.extra_wu_jen_spell_secrets.is_empty() {
        begin(out, id, rev, "wu_jen_extra_taboo_breach");
        out.push_str("<label>Violated extra-secret taboo<select name=\"extra_taboo_slot\">");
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
    if !d.class_play.arcane.wu_jen_taboo_breaches.is_empty() {
        out.push_str("<details><summary>Recorded taboo violations</summary><ul>");
        for (event, breach) in &d.class_play.arcane.wu_jen_taboo_breaches {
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
        .scene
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
    if !d.class_play.arcane.watchful_spirit_initiative.is_empty() {
        out.push_str("<details><summary>Recorded initiative rerolls</summary><ul>");
        for (event, record) in &d.class_play.arcane.watchful_spirit_initiative {
            let _ = write!(
                out,
                "<li>{}: dice {}/{}, kept {}, modifier {:+}, total {}; encounter second {}. Source: {}</li>",
                escape(event),
                record.original,
                record.reroll,
                record.selected,
                record.modifier,
                record.total,
                record.seconds,
                escape(&record.source)
            );
        }
        out.push_str("</ul></details>");
    }
    out.push_str("</section>");
}

pub(super) fn render_one_round_casting(
    out: &mut String,
    id: &str,
    d: &CharacterDraft,
    engine: &Engine,
) {
    let rev = d.class_play.revision;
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
        activation_injury_inputs(out, d, "one_round_initial_injury_");
        out.push_str("<button>Begin Hail of Stone · full-round action</button></form><p>The effect completes at your next turn boundary; resolve any frozen arcane spell failure chance then. Starting grants no immediate damage.</p>");
    }
    for (key, casting) in &d.class_play.arcane.one_round_castings {
        let _ = write!(
            out,
            "<details><summary>{}: {}</summary><p>Ready at encounter second {}; completed {}. End reason: {}</p>",
            escape(key),
            escape(&casting.effect.spell),
            casting.ready_at,
            casting.completed,
            escape(casting.ended.as_deref().unwrap_or("None"))
        );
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
        if let Some(area) = d.class_play.arcane.hail_of_stone_areas.get(key) {
            let _ = write!(
                out,
                "<p>Frozen cylinder at ({}, {}), encounter second {}. Creatures: {}. Geometry source: {}</p>",
                area.x,
                area.y,
                area.seconds,
                escape(&area.recipients.iter().cloned().collect::<Vec<_>>().join(", ")),
                escape(&area.geometry_source)
            );
        } else if casting.completed
            && casting.completed_at == Some(d.class_play.scene.encounter.seconds)
            && d.class_play
                .scene
                .cast_effects
                .get(key)
                .is_some_and(|effect| !effect.ended && effect.resolved.is_empty())
        {
            begin(out, id, rev, "hail_area_allocate");
            input(out, "Casting", "one_round_casting", key, "hidden");
            input(out, "Cylinder origin grid x", "hail_x", "0", "number");
            input(out, "Cylinder origin grid y", "hail_y", "0", "number");
            out.push_str(
                "<fieldset><legend>All affected creatures in the confirmed cylinder</legend>",
            );
            for (index, (target, _actor)) in
                d.class_play
                    .scene
                    .actors
                    .iter()
                    .enumerate()
                    .filter(|(_, (_, actor))| {
                        !actor.dead && actor.body != pcgen_core::class_play::TargetBody::Object
                    })
            {
                let _ = write!(
                    out,
                    "<label class=\"check\"><input type=\"checkbox\" name=\"hail_target_{index}\" value=\"{}\">{}</label>",
                    escape(target),
                    escape(target)
                );
            }
            out.push_str("</fieldset>");
            input(
                out,
                "Grid footprint and vertical coverage evidence",
                "hail_geometry_source",
                "",
                "text",
            );
            check(
                out,
                "The selection contains every affected creature in the five-foot-radius, forty-foot-high cylinder",
                "hail_footprint_confirmed",
            );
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
                .scene
                .cast_effects
                .iter()
                .filter(|(_, source)| source.hit_point_damage == Some(false))
            {
                let Some(times) = d.class_play.scene.spell_defense_times.get(source_key) else {
                    continue;
                };
                for (outcome_key, _outcome) in source.resolved.iter().filter(|(event, outcome)| {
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
                    let _ = write!(
                        out,
                        "<p>Nondamaging source {}: {}, effect round {round}, resolved at {seconds}, source DC {}.</p>",
                        escape(source_key),
                        escape(&source.spell),
                        source.save_dc
                    );
                    input(
                        out,
                        "Concentration d20 (1–20)",
                        "one_round_spell_distraction_die",
                        "",
                        "number",
                    );
                    check(
                        out,
                        "This applied spell actually distracted the caster during the pending casting",
                        "one_round_spell_distraction_confirmed",
                    );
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

pub(super) fn execute(
    op: WuJenCastingOp,
    engine: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> Result<PlayResult, String> {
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
            engine.begin_hail_of_stone_with_injuries(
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
            )
        }
        Op::OneRoundInjury => engine.resolve_one_round_casting_injury(
            d,
            value(f, "one_round_casting")?,
            scalar(f, "one_round_injury_index")?,
            number(f, "one_round_injury_die")?,
        ),
        Op::OneRoundDistraction => {
            let kind = parse_enum(f, "one_round_distraction_kind", "Invalid distraction kind")?;
            engine.resolve_one_round_distraction(
                d,
                value(f, "one_round_casting")?,
                value(f, "one_round_distraction_event")?,
                kind,
                value(f, "one_round_distraction_source")?,
                number(f, "one_round_distraction_die")?,
            )
        }
        Op::OneRoundSpellDistraction => engine.resolve_one_round_spell_distraction(
            d,
            value(f, "one_round_casting")?,
            value(f, "one_round_source_casting")?,
            scalar(f, "one_round_source_round")?,
            number(f, "one_round_spell_distraction_die")?,
            f.contains_key("one_round_spell_distraction_confirmed"),
        ),
        Op::OneRoundComplete => {
            let req: OneRoundCompleteForm = deserialize_form(f)?;
            engine.complete_one_round_casting_with_failure(
                d,
                &req.one_round_casting,
                req.one_round_other_resolved,
                req.one_round_failure_die,
            )
        }
        Op::OneRoundEnd => engine.end_one_round_casting(
            d,
            value(f, "one_round_casting")?,
            value(f, "one_round_end_reason")?,
        ),
        Op::HailAreaAllocate => {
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
        Op::WuJenBookAccess => engine.record_wu_jen_book_access(
            d,
            value(f, "wu_jen_book")?,
            f.contains_key("wu_jen_book_available"),
            value(f, "wu_jen_book_source")?,
        ),
        Op::WuJenBookCapacity => {
            let req: WuJenBookCapacityForm = deserialize_form(f)?;
            engine.record_wu_jen_book_capacity(
                d,
                &req.wu_jen_book,
                req.book_pages,
                &req.wu_jen_book_source,
                req.actual_book,
            )
        }
        Op::GuardianSpiritQueue => engine.queue_guardian_spirit_spell_save(
            d,
            value(f, "guardian_casting")?,
            number(f, "guardian_die")?,
            f.contains_key("guardian_immediate"),
        ),
        Op::GuardianSpiritClear => engine.clear_guardian_spirit_save(d),
        Op::GuardianSpiritPoisonQueue => engine.queue_guardian_spirit_poison_save(
            d,
            scalar(f, "guardian_exposure")?,
            f.contains_key("guardian_secondary"),
            number(f, "guardian_poison_die")?,
            f.contains_key("guardian_poison_immediate"),
        ),
        Op::GuardianSpiritSlipperyQueue => engine.queue_guardian_spirit_slippery_save(
            d,
            value(f, "guardian_retry")?,
            number(f, "guardian_slippery_die")?,
            f.contains_key("guardian_slippery_immediate"),
        ),
        Op::GuardianSpiritNegativeLevelQueue => engine.queue_guardian_spirit_negative_level_save(
            d,
            scalar(f, "guardian_negative_level")?,
            number(f, "guardian_negative_die")?,
            f.contains_key("guardian_negative_immediate"),
        ),
        Op::GuardianSpiritDiseaseQueue => {
            let index = scalar(f, "guardian_disease")?;
            let die = number(f, "guardian_disease_die")?;
            let immediate = f.contains_key("guardian_disease_immediate");
            if f.contains_key("guardian_disease_extra") {
                engine.queue_guardian_spirit_disease_secondary_save(d, index, die, immediate)
            } else {
                engine.queue_guardian_spirit_disease_save(d, index, die, immediate)
            }
        }
        Op::WuJenTabooBreach => engine.record_wu_jen_taboo_breach(
            d,
            value(f, "taboo_event")?,
            scalar(f, "taboo_level")?,
            value(f, "taboo_source")?,
            f.contains_key("taboo_confirmed"),
        ),
        Op::WuJenExtraTabooBreach => engine.record_extra_wu_jen_taboo_breach(
            d,
            value(f, "taboo_event")?,
            scalar(f, "extra_taboo_slot")?,
            value(f, "taboo_source")?,
            f.contains_key("taboo_confirmed"),
        ),
        Op::WatchfulSpiritInitiative => {
            let req: WatchfulSpiritInitiativeForm = deserialize_form(f)?;
            engine.reroll_watchful_spirit_initiative(
                d,
                &req.initiative_event,
                &req.initiative_source,
                req.original_die,
                req.reroll_die,
                req.initiative_immediate,
            )
        }
    }
}
