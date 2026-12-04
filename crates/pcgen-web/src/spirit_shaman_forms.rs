//! Native Spirit Shaman daily meditation and retrieved-variant controls.
use super::forms::{begin, checked, input, number, value};
use pcgen_core::{
    magic::SpellRule,
    spirit_shaman::{SpiritRetrievalChoice, SpiritSlotExpenditure},
};
use pcgen_engine::{class_play::PlayResult, CharacterDraft, Engine};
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
pub(super) fn retrieval_choices(
    f: &BTreeMap<String, String>,
) -> Result<Vec<SpiritRetrievalChoice>, String> {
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
                    .map_err(|_| "Invalid retrieved Heighten level")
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
    if d.level_in_class("Spirit Shaman") == 0 {
        return;
    }
    if d.level_in_class("Spirit Shaman") >= 9 || !d.class_play.spirit.spirit_forms.is_empty() {
        out.push_str("<details><summary>Spirit Form — partial native execution</summary><p>Standard-action supernatural transformation, one minute; 1/day at level 9, 2/day at 15, 3/day at 20. Base body/type evidence is preserved. Native AC removes ordinary material armor/shields and positive natural armor, retains force Shield, and grants current Charisma deflection (minimum +1, highest typed bonus only). Refresh spirit-ward component records after AC changes. Ghost-touch equipment, optional touch riders, unsupported nonweapon sources, interior cover/perception and automatic materialization remain unfinished. Horizontal solid movement uses a sourced route, exterior adjacency and force-barrier checks.</p>");
        if d.class_play.spirit.spirit_forms.last().is_some_and(|form| {
            form.inside_solid
                && (form.ended.is_some()
                    || form.suppressed
                    || form.expires <= d.class_play.scene.encounter.seconds)
        }) {
            begin(out, id, d.class_play.revision, "spirit_form_materialize");
            out.push_str("<p>Resolve actual source-specific materialization before further actions. No automatic ejection, distance or damage is inferred from ethereal abilities.</p>");
            input(out, "Actual resolved open destination x", "x", "", "number");
            input(out, "Actual resolved open destination y", "y", "", "number");
            input(
                out,
                "Placement and all resolved consequence evidence",
                "source",
                "",
                "text",
            );
            checked(
                out,
                "Actual open-space placement and all consequences have been resolved",
                "resolved",
                false,
            );
            out.push_str(
                "<button>Record resolved materialization (no action refresh)</button></form>",
            );
        }
        if let Some(form) = d.class_play.spirit.spirit_forms.last().filter(|form| {
            form.ended.is_none() && form.expires > d.class_play.scene.encounter.seconds
        }) {
            out.push_str(&format!(
                "<p>Started {}; expires {}; suppressed {}.</p>",
                form.started, form.expires, form.suppressed
            ));
            begin(out, id, d.class_play.revision, "spirit_form_suppression");
            input(
                out,
                "Actual suppression/restoration source",
                "source",
                "",
                "text",
            );
            checked(
                out,
                "Spirit Form is now suppressed (uncheck only when actual suppression ends)",
                "suppressed",
                form.suppressed,
            );
            checked(
                out,
                "Actual source event has been resolved",
                "actual_event",
                false,
            );
            out.push_str("<button>Record actual Spirit Form suppression state</button></form>");
            out.push_str("<details><summary>Form suppression history</summary>");
            for event in &form.suppression_history {
                out.push_str(&format!(
                    "<p>Second {}: suppressed {}; source {}.</p>",
                    event.seconds,
                    event.suppressed,
                    super::ui::escape(&event.source)
                ));
            }
            out.push_str("</details>");

            if !form.released_grapples.is_empty() {
                out.push_str("<details><summary>Grapples/pins released by Spirit Form</summary>");
                for condition in &form.released_grapples {
                    out.push_str(&format!("<p>{}; original source {}. This condition is not restored when the form ends.</p>",super::ui::escape(&condition.name),super::ui::escape(&condition.source)));
                }
                out.push_str("</details>");
            }
            out.push_str(&format!("<p>Inside solid terrain: {}. Interior attack/perception and cover rules remain incomplete; emerge before using the native special touch.</p>",form.inside_solid));
            begin(out, id, d.class_play.revision, "spirit_form_move");
            for (label, key) in [
                ("Destination x", "x"),
                ("Destination y", "y"),
                ("Actual five-foot-grid path length, feet", "path_feet"),
                (
                    "Largest fully crossed solid object's space, feet (0 if none)",
                    "object_space",
                ),
            ] {
                input(
                    out,
                    label,
                    key,
                    if key == "object_space" { "0" } else { "" },
                    "number",
                );
            }
            checked(out, "Destination is inside a solid object", "inside", false);
            checked(
                out,
                "The entire route remains adjacent to each object's exterior",
                "adjacent",
                false,
            );
            checked(
                out,
                "No force effect blocks any part of the actual path",
                "force_clear",
                false,
            );
            checked(
                out,
                "Actual movement opportunities and interruptions resolved",
                "opportunities",
                false,
            );
            input(
                out,
                "Actual route/object-size/barrier evidence",
                "source",
                "",
                "text",
            );
            out.push_str("<button>Move in Spirit Form (one move action)</button></form>");
            begin(out, id, d.class_play.revision, "spirit_form_touch");
            for (label, key, kind) in [
                ("Registered corporeal creature target", "target", "text"),
                ("Melee touch attack d20", "attack_die", "number"),
                (
                    "Critical confirmation d20 if threatened",
                    "confirmation",
                    "number",
                ),
                (
                    "Actual damage d6 results (one, or two on confirmed critical)",
                    "damage_dice",
                    "text",
                ),
                ("Actual concealment percent (0–50)", "concealment", "number"),
                (
                    "Concealment percentile if required",
                    "concealment_die",
                    "number",
                ),
                (
                    "Blind-Fight concealment reroll if required",
                    "concealment_retry",
                    "number",
                ),
                ("Target/visibility evidence", "source", "text"),
            ] {
                input(
                    out,
                    label,
                    key,
                    if key == "concealment" { "0" } else { "" },
                    kind,
                );
            }
            out.push_str("<button>Spirit Form melee touch (standard action)</button></form>");
            begin(out, id, d.class_play.revision, "spirit_form_spell_check");
            out.push_str("<p>Freeze one independent corporeal-source spell/SLA HP-damage percentile for the current source round/contact. Force, negative energy, incorporeal source, weakening and non-HP effects need no roll. Save/SR/attack delivery still resolves separately.</p>");
            input(
                out,
                "Actual native source casting ID",
                "casting",
                "",
                "text",
            );
            input(
                out,
                "Separate Spirit Form damage-ignore percentile",
                "die",
                "",
                "number",
            );
            out.push_str(
                "<button>Record source-bound spell damage percentile once</button></form>",
            );
            begin(out, id, d.class_play.revision, "spirit_form_end");
            input(out, "Actual form-ending source", "source", "", "text");
            checked(
                out,
                "Form actually ends; materialization consequences resolved separately",
                "actual_end",
                false,
            );
            out.push_str("<button>Record actual Spirit Form ending</button></form>");
        } else {
            begin(out, id, d.class_play.revision, "spirit_form_activate");
            input(out, "Actual activation evidence", "source", "", "text");
            checked(
                out,
                "Supernatural activation is suppressed",
                "suppressed",
                false,
            );
            out.push_str("<button>Activate partial Spirit Form (standard action and daily use)</button></form>");
        }
        out.push_str("</details>");
    }
    if d.level_in_class("Spirit Shaman") >= 11 {
        out.push_str("<details><summary>Poison and disease origin evidence</summary><p>Recall Spirit cures ordinary poison and disease, preserving magical/supernatural afflictions. Unknown legacy origins require actual source evidence. Classifying an origin does not cure the case or reverse its existing damage. Completed poison stages may still have temporary effects, so their source records remain available for classification.</p>");
        for (index, case) in d.class_play.divine.necromancy.diseases.iter().enumerate() {
            out.push_str(&format!(
                "<p>Disease {} on {}: {}; current origin {:?}.</p>",
                index,
                super::ui::escape(&case.target),
                super::ui::escape(&case.rule.name),
                case.origin
            ));
            origin_form(out, id, d.class_play.revision, false, index);
        }
        for (index, exposure) in d
            .class_play
            .combat
            .tactics
            .poison_exposures
            .iter()
            .enumerate()
        {
            out.push_str(&format!(
                "<p>Poison exposure {} on {}: {}; current origin {:?}.</p>",
                index,
                super::ui::escape(&exposure.target),
                super::ui::escape(&exposure.poison.name),
                exposure.origin
            ));
            origin_form(out, id, d.class_play.revision, true, index);
        }
        out.push_str("</details>");
        out.push_str("<details><summary>Recall Spirit</summary><p>Use within one actual round of death, once weekly, by touch. A successful activation restores -1 HP, stable and unconscious, without level/Constitution/spell loss. Ordinary poison/disease is cured after source classification; magical/supernatural afflictions remain. Damaged zero ability scores recover only to one, preserving drain. Nonwaived SR uses its own caster-level check. Special creature recovery remains incomplete.</p>");
        begin(out, id, d.class_play.revision, "spirit_external_death");
        input(out, "Deceased registered actor", "target", "", "text");
        input(
            out,
            "Actual death encounter second",
            "death_seconds",
            "",
            "number",
        );
        input(out, "Death-time and cause evidence", "source", "", "text");
        checked(out, "This is the actual death event", "actual_death", false);
        out.push_str("<button>Record external death without revival</button></form>");
        begin(out, id, d.class_play.revision, "spirit_recall");
        input(out, "Deceased registered target", "target", "", "text");
        checked(
            out,
            "Soul is actually free and willing to return",
            "soul_willing",
            false,
        );
        checked(out,"Intact body and death cause meet Raise Dead eligibility; no old age, death effect or former undead","eligible",false);
        checked(
            out,
            "Harmless spell resistance is actually waived",
            "sr_waived",
            false,
        );
        input(
            out,
            "Caster-level SR d20 (if resistance is not waived)",
            "sr_die",
            "",
            "number",
        );
        checked(
            out,
            "Ordinary spell-like activation threats and interruptions are resolved",
            "threats_resolved",
            false,
        );
        checked(out, "Spell-like ability is suppressed", "suppressed", false);
        input(
            out,
            "Defensive Concentration d20, if used",
            "defensive_die",
            "",
            "number",
        );
        recall_injury_inputs(out, d);
        input(
            out,
            "Soul, body, death-cause and activation evidence",
            "source",
            "",
            "text",
        );
        out.push_str("<button>Activate Recall Spirit (standard action and weekly use)</button></form></details>");
    }
    if d.level_in_class("Spirit Shaman") >= 13 {
        out.push_str("<details><summary>Spirit Shaman Exorcism</summary><p>A full-round class-level check against 10 + possessor Hit Dice + possessor Charisma modifier. Success bars that same possessor from the same host for 24 hours. Source-specific emergence, body return, placement and lingering source effects remain separate.</p>");
        begin(out, id, d.class_play.revision, "spirit_exorcism");
        input(out, "Unique exorcism attempt", "event", "", "text");
        input(out, "Registered possessed host", "host", "", "text");
        input(out, "Class-level check d20", "die", "", "number");
        input(out, "Access and attempt evidence", "source", "", "text");
        checked(
            out,
            "Source-specific access to the host is resolved",
            "access",
            false,
        );
        checked(
            out,
            "Supernatural ability is suppressed",
            "suppressed",
            false,
        );
        out.push_str("<button>Resolve full-round exorcism</button></form></details>");
    }
    if d.level_in_class("Spirit Shaman") >= 6 {
        out.push_str("<details><summary>Ghost Warrior: held weapon</summary><p>Select the actual melee weapon first. This records current holding evidence; it does not draw or enchant an item permanently. Refresh after disarming, releasing or changing the selected weapon.</p>");
        begin(
            out,
            id,
            d.class_play.revision,
            "spirit_ghost_warrior_weapon",
        );
        checked(out, "Selected melee weapon is actually held", "held", false);
        checked(
            out,
            "Supernatural effect is suppressed",
            "suppressed",
            false,
        );
        input(
            out,
            "Current holding/suppression evidence",
            "source",
            "",
            "text",
        );
        out.push_str("<button>Record conditional ghost touch</button></form></details>");
        out.push_str("<details><summary>Ghost Warrior: incoming incorporeal touch</summary><p>Resolve contact against normal AC, including the armor/shield/natural-armor contributions normally ignored by touch attacks. Supply current complete totals after conditions, senses and other defenses. With an active Blessing of the Spirits, normal AC must match the native defense query including its typed deflection adjustment. This records contact only; source damage, energy drain, spell effects and exceptional defenses remain separate.</p>");
        begin(out, id, d.class_play.revision, "spirit_ghost_warrior_touch");
        for (label, key, kind) in [
            ("Unique incoming attack event", "event", "text"),
            ("Registered incorporeal attacker", "attacker", "text"),
            ("Attack d20", "die", "number"),
            ("Current complete attack bonus", "attack_bonus", "number"),
            ("Current complete normal AC", "normal_ac", "number"),
            ("Attack, defense and contact evidence", "source", "text"),
        ] {
            input(out, label, key, "", kind);
        }
        checked(
            out,
            "Ordinary contact circumstances and external attack expenditure are resolved",
            "ordinary_contact",
            false,
        );
        checked(
            out,
            "Supernatural ability is suppressed",
            "suppressed",
            false,
        );
        out.push_str("<button>Resolve contact against normal AC once</button></form></details>");
    }
    for (key, retry) in d
        .class_play
        .spirit
        .follow_guide_retries
        .iter()
        .filter(|(_, retry)| !retry.resolved)
    {
        out.push_str("<details><summary>Follow the Guide: delayed enchantment save</summary>");
        out.push_str(&format!("<p>Source {}; due at second {}; original DC {}. One retry from this ability, without replaying the spell or spending an action. Resolve the actual due event; source-specific Lucky/Guardian Spirit interactions remain incomplete.</p>",super::ui::escape(&retry.casting),retry.due_seconds,retry.dc));
        begin(out, id, d.class_play.revision, "spirit_follow_guide");
        input(out, "Pending retry identity", "retry", key, "text");
        input(out, "Saving throw d20", "die", "", "number");
        checked(
            out,
            "Supernatural ability is suppressed",
            "suppressed",
            false,
        );
        out.push_str("<button>Resolve Follow the Guide once</button></form></details>");
    }
    out.push_str("<details><summary>Spirit Shaman daily spells</summary><p>Meditate quietly for one actual hour at the chosen daily time. Advance time separately, complete meditation, commit the entire retrieved selection, then apply recovery at the same completion time. Actions, casting, damage and recorded incapacity interrupt unfinished meditation. Other class resources are preserved.</p>");
    let record = d.class_play.spirit.spirit_meditation.as_ref();
    let session = record.and_then(|record| record.sessions.last());
    if let Some(session) = session {
        out.push_str(&format!("<p>Meditation started at {}; completed: {:?}; interrupted: {}; retrieval committed: {}; recovery applied: {}.</p>",session.started,session.completed,session.interrupted.is_some(),session.retrieval_committed,session.recovery_applied));
    }
    if session.is_some_and(|session| session.completed.is_none() && session.interrupted.is_none()) {
        begin(out, id, d.class_play.revision, "spirit_meditation_complete");
        checked(
            out,
            "One uninterrupted hour of quiet meditation actually completed",
            "uninterrupted",
            false,
        );
        input(out, "Completion evidence", "source", "", "text");
        out.push_str(
            "<button>Complete timed meditation without restoring slots yet</button></form>",
        );
        begin(
            out,
            id,
            d.class_play.revision,
            "spirit_meditation_interrupt",
        );
        input(out, "Interruption evidence", "source", "", "text");
        out.push_str("<button>Record interruption</button></form>");
    } else {
        begin(out, id, d.class_play.revision, "spirit_meditation_begin");
        let scheduled = record
            .map(|record| record.scheduled_second)
            .unwrap_or((d.class_play.scene.encounter.seconds % 86400) as u32);
        input(
            out,
            "Chosen daily time, seconds after encounter-clock midnight",
            "scheduled_second",
            &scheduled.to_string(),
            "number",
        );
        checked(
            out,
            "This is the first opportunity after missing the chosen time",
            "earliest",
            false,
        );
        input(
            out,
            "Quiet meditation and timing evidence",
            "source",
            "",
            "text",
        );
        out.push_str("<button>Begin one-hour meditation</button></form>");
    }
    if session.is_some_and(|session| session.completed.is_some() && !session.retrieval_committed) {
        begin(out, id, d.class_play.revision, "spirit_retrieval_commit");
        out.push_str("<p>One row per retrieved variant; unused rows stay blank. A base spell and its modified version use separate retrieval capacity. One retrieved identity permits repeated casts using daily slots. Commit once; no later edits to this daily selection. Only held, supported feats are accepted.</p>");
        for index in 0..30 {
            out.push_str(&format!(
                "<details><summary>Retrieved variant {}</summary>",
                index + 1
            ));
            let key = |suffix: &str| format!("retrieve_{index}_{suffix}");
            input(out, "Spell name", &key("spell"), "", "text");
            input(
                out,
                "Heighten effective level, if used",
                &key("heighten"),
                "",
                "number",
            );
            for (name, _) in FEATS {
                checked(out, name, &key(name), false);
            }
            out.push_str("</details>");
        }
        out.push_str("<button>Commit whole daily retrieval</button></form>");
    }
    if session.is_some_and(|session| session.retrieval_committed && !session.recovery_applied) {
        begin(out, id, d.class_play.revision, "spirit_recovery");
        checked(out,"Pre-tracking history for the preceding eight hours is complete, including no casts if empty","history_complete",false);
        out.push_str("<label>Actual casts before native tracking began: one event per line, encounter second, paid slot level, slots spent<textarea name=\"prior_casts\" rows=\"5\"></textarea></label><p>Do not repeat native events or history supplied at an earlier recovery. Active timed negative-level recovery is not supported yet.</p>");
        input(
            out,
            "Recovery and complete-history evidence",
            "source",
            "",
            "text",
        );
        out.push_str("<button>Recover Spirit Shaman slots once</button></form>");
    }
    out.push_str("<p>Wisdom controls spell access and bonus slots; Charisma controls save DC. Cast only an exact retrieved variant. Timed negative-level recovery, dynamic metamagic payments and exceptional source rules remain incomplete.</p></details>");
    if d.level_in_class("Spirit Shaman") >= 2 {
        out.push_str("<details><summary>Chastise Spirits</summary><p>One standard action and daily use. All eligible registered spirits within 30 feet, on the same plane and with line of effect are affected, including allies. Will halves damage. At level 16, exchange three damage dice per round of weakening; a successful save prevents weakening. Timed SR and supported DR loss are implemented; full incorporeal interaction/movement changes remain incomplete.</p>");
        begin(out, id, d.class_play.revision, "spirit_chastise");
        input(
            out,
            "Individual damage d6 results, separated by commas",
            "damage_dice",
            "",
            "text",
        );
        input(
            out,
            "Weakening rounds (level 16+, forgo three damage dice per round)",
            "weaken_rounds",
            "0",
            "number",
        );
        checked(
            out,
            "Supernatural ability is suppressed",
            "suppressed",
            false,
        );
        for (index, (target, actor)) in d.class_play.scene.actors.iter().enumerate() {
            if actor.dead || actor.body == pcgen_core::class_play::TargetBody::Object {
                continue;
            }
            out.push_str(&format!(
                "<details><summary>Spirit candidate: {}</summary>",
                super::ui::escape(target)
            ));
            let key = |suffix: &str| format!("spirit_{index}_{suffix}");
            input(
                out,
                "Will d20 (required only for an affected spirit)",
                &key("will"),
                "",
                "number",
            );
            input(
                out,
                "Massive-damage Fortitude d20, if required",
                &key("massive"),
                "",
                "number",
            );
            out.push_str(&format!("<label>Additional spirit category<select name=\"{}\"><option value=\"\">Use creature type/subtype only</option><option value=\"astral\">Astral form or astral body</option><option value=\"folk\">Spirit folk</option><option value=\"telthor\">Telthor</option><option value=\"spell\">Spell-created spirit creature</option></select></label>",key("category")));
            input(
                out,
                "Evidence for the additional category",
                &key("source"),
                "",
                "text",
            );
            out.push_str("</details>");
        }
        out.push_str("<button>Resolve area pulse and spend one use</button></form></details>");
    }
}
pub(super) fn execute(
    engine: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> Result<PlayResult, String> {
    match value(f, "op")? {
        "spirit_form_suppression" => engine.record_spirit_form_suppression(
            d,
            f.contains_key("suppressed"),
            value(f, "source")?,
            f.contains_key("actual_event"),
        ),
        "spirit_form_move" => engine.move_spirit_form(
            d,
            &pcgen_core::spirit_shaman::SpiritFormMove {
                x: value(f, "x")?
                    .parse()
                    .map_err(|_| "Invalid destination x")?,
                y: value(f, "y")?
                    .parse()
                    .map_err(|_| "Invalid destination y")?,
                path_feet: number(f, "path_feet")?,
                largest_crossed_object_space: number(f, "object_space")?,
                destination_inside: f.contains_key("inside"),
                adjacent_to_exterior: f.contains_key("adjacent"),
                force_path_clear: f.contains_key("force_clear"),
                opportunities_resolved: f.contains_key("opportunities"),
                source: value(f, "source")?.into(),
            },
        ),
        "spirit_form_materialize" => engine.resolve_spirit_form_materialization(
            d,
            value(f, "x")?
                .parse()
                .map_err(|_| "Invalid materialization x")?,
            value(f, "y")?
                .parse()
                .map_err(|_| "Invalid materialization y")?,
            value(f, "source")?,
            f.contains_key("resolved"),
        ),
        "spirit_form_spell_check" => {
            engine.record_spirit_form_spell_check(d, value(f, "casting")?, number(f, "die")?)
        }
        "spirit_form_touch" => {
            let optional = |key: &str| -> Result<Option<u32>, String> {
                f.get(key)
                    .filter(|v| !v.trim().is_empty())
                    .map(|v| v.parse().map_err(|_| format!("Invalid {key} die")))
                    .transpose()
            };
            let dice = value(f, "damage_dice")?
                .split(|c: char| c == ',' || c.is_whitespace())
                .filter(|v| !v.is_empty())
                .map(|v| {
                    v.parse::<u32>()
                        .map_err(|_| "Invalid spirit-touch damage d6".to_string())
                })
                .collect::<Result<Vec<_>, _>>()?;
            engine.spirit_form_touch(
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
            )
        }
        "spirit_form_activate" => {
            engine.activate_spirit_form(d, value(f, "source")?, f.contains_key("suppressed"))
        }
        "spirit_form_end" => {
            engine.end_spirit_form(d, value(f, "source")?, f.contains_key("actual_end"))
        }
        "spirit_affliction_origin" => engine.record_affliction_origin(
            d,
            f.contains_key("poison"),
            value(f, "index")?
                .parse()
                .map_err(|_| "Invalid affliction index")?,
            serde_json::from_value(serde_json::Value::String(value(f, "origin")?.into()))
                .map_err(|_| "Invalid affliction origin")?,
            value(f, "source")?,
        ),
        "spirit_recall" => {
            let die = f
                .get("defensive_die")
                .filter(|die| !die.trim().is_empty())
                .map(|die| {
                    die.parse::<u32>()
                        .map_err(|_| "Invalid defensive Concentration d20")
                })
                .transpose()?;
            let sr_die = f
                .get("sr_die")
                .filter(|die| !die.trim().is_empty())
                .map(|die| {
                    die.parse::<u32>()
                        .map_err(|_| "Invalid Recall Spirit caster-level d20")
                })
                .transpose()?;
            let injuries = super::forms::activation_injuries(f, "recall_")?;
            engine.recall_spirit_with_activation(
                d,
                value(f, "target")?,
                f.contains_key("soul_willing"),
                f.contains_key("eligible"),
                f.contains_key("suppressed"),
                die,
                f.contains_key("threats_resolved"),
                f.contains_key("sr_waived"),
                value(f, "source")?,
                sr_die,
                &injuries,
            )
        }
        "spirit_external_death" => engine.record_external_death(
            d,
            value(f, "target")?,
            value(f, "death_seconds")?
                .parse()
                .map_err(|_| "Invalid death encounter second")?,
            value(f, "source")?,
            f.contains_key("actual_death"),
        ),
        "spirit_possession_end" => engine.end_spirit_possession(
            d,
            value(f, "host")?,
            value(f, "possessor")?,
            value(f, "source")?,
            f.contains_key("actual_end"),
        ),
        "spirit_possession_record" => {
            let began = f
                .get("began")
                .filter(|v| !v.trim().is_empty())
                .map(|v| {
                    v.parse::<u64>()
                        .map_err(|_| "Invalid actual possession onset")
                })
                .transpose()?
                .unwrap_or(d.class_play.scene.encounter.seconds);
            engine.record_spirit_possession_at(
                d,
                value(f, "host")?,
                value(f, "possessor")?,
                began,
                value(f, "source")?,
                f.contains_key("actual_possession"),
            )
        }
        "spirit_exorcism" => engine.exorcise_spirit(
            d,
            value(f, "event")?,
            value(f, "host")?,
            number(f, "die")?,
            f.contains_key("suppressed"),
            f.contains_key("access"),
            value(f, "source")?,
        ),
        "spirit_ghost_warrior_weapon" => engine.record_ghost_warrior_weapon(
            d,
            f.contains_key("held"),
            f.contains_key("suppressed"),
            value(f, "source")?,
        ),
        "spirit_ghost_warrior_touch" => engine.resolve_ghost_warrior_touch(
            d,
            value(f, "event")?,
            value(f, "attacker")?,
            number(f, "die")?,
            value(f, "attack_bonus")?
                .parse()
                .map_err(|_| "Invalid current attack bonus")?,
            value(f, "normal_ac")?
                .parse()
                .map_err(|_| "Invalid current normal AC")?,
            f.contains_key("ordinary_contact"),
            f.contains_key("suppressed"),
            value(f, "source")?,
        ),
        "spirit_follow_guide" => engine.retry_follow_guide(
            d,
            value(f, "retry")?,
            number(f, "die")?,
            f.contains_key("suppressed"),
        ),
        "spirit_chastise" => {
            use pcgen_engine::spirit_shaman::SpiritEvidenceKind;
            let dice = value(f, "damage_dice")?
                .split(',')
                .filter(|die| !die.trim().is_empty())
                .map(|die| {
                    die.trim()
                        .parse::<u32>()
                        .map_err(|_| "Invalid individual Chastise Spirits d6")
                })
                .collect::<Result<Vec<_>, _>>()?;
            let mut will = BTreeMap::new();
            let mut massive = BTreeMap::new();
            let mut additional = BTreeMap::new();
            for (index, (target, actor)) in d.class_play.scene.actors.iter().enumerate() {
                if actor.dead || actor.body == pcgen_core::class_play::TargetBody::Object {
                    continue;
                }
                let key = |suffix: &str| format!("spirit_{index}_{suffix}");
                let optional = |suffix: &str| -> Result<Option<u32>, String> {
                    f.get(&key(suffix))
                        .filter(|v| !v.trim().is_empty())
                        .map(|v| {
                            v.parse()
                                .map_err(|_| format!("Invalid {suffix} d20 for {target}"))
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
                    _ => return Err("Unknown additional spirit category".into()),
                };
                if let Some(kind) = kind {
                    additional.insert(target.clone(), (kind, value(f, &key("source"))?.into()));
                }
            }
            engine.chastise_spirits_with_weakening(
                d,
                &dice,
                &will,
                &additional,
                &massive,
                f.contains_key("suppressed"),
                number(f, "weaken_rounds")?,
            )
        }
        "spirit_meditation_begin" => engine.begin_spirit_meditation(
            d,
            number(f, "scheduled_second")?,
            f.contains_key("earliest"),
            value(f, "source")?,
        ),
        "spirit_meditation_complete" => engine.complete_spirit_meditation(
            d,
            f.contains_key("uninterrupted"),
            value(f, "source")?,
        ),
        "spirit_meditation_interrupt" => engine.interrupt_spirit_meditation(d, value(f, "source")?),
        "spirit_recovery" => {
            let mut prior = Vec::new();
            for line in value(f, "prior_casts")?
                .lines()
                .filter(|line| !line.trim().is_empty())
            {
                let fields = line.split(',').map(str::trim).collect::<Vec<_>>();
                if fields.len() != 3 {
                    return Err(
                        "Each prior cast needs encounter second, paid slot level, slots spent"
                            .into(),
                    );
                }
                prior.push(SpiritSlotExpenditure {
                    seconds: fields[0].parse().map_err(|_| "Invalid prior cast time")?,
                    level: fields[1].parse().map_err(|_| "Invalid prior slot level")?,
                    count: fields[2].parse().map_err(|_| "Invalid prior slot count")?,
                });
            }
            engine.recover_spirit_spells(
                d,
                &prior,
                f.contains_key("history_complete"),
                value(f, "source")?,
            )
        }
        _ => Err("Unknown Spirit Shaman operation".into()),
    }
}
fn origin_form(out: &mut String, id: &str, revision: u64, poison: bool, index: usize) {
    begin(out, id, revision, "spirit_affliction_origin");
    if poison {
        out.push_str("<input type=\"hidden\" name=\"poison\" value=\"1\">");
    }
    out.push_str(&format!(
        "<input type=\"hidden\" name=\"index\" value=\"{index}\">"
    ));
    out.push_str("<label>Actual origin<select name=\"origin\"><option value=\"ordinary\">Ordinary</option><option value=\"magical\">Magical</option><option value=\"supernatural\">Supernatural</option></select></label>");
    input(out, "Origin source evidence", "source", "", "text");
    out.push_str("<button>Record this affliction origin</button></form>");
}

fn recall_injury_inputs(out: &mut String, d: &CharacterDraft) {
    let mut ordinal = 0;
    for (index, event) in d.class_play.combat.native_damage_events.iter().enumerate() {
        if event.target != "self"
            || event.seconds != d.class_play.scene.encounter.seconds
            || event.damage <= 0
        {
            continue;
        }
        out.push_str(&format!("<label><input type=checkbox name=\"recall_use_{ordinal}\" value=\"damage:{index}\">Native damage {index} actually interrupted this activation: {} damage, continuous {}; source {}</label>",event.damage,event.continuous,super::ui::escape(&event.source)));
        input(
            out,
            "This injury's Concentration d20",
            &format!("recall_die_{ordinal}"),
            "",
            "number",
        );
        ordinal += 1;
    }
    for (id, hit) in &d.class_play.combat.tactics.incoming_weapon_hits {
        if hit.target != "self"
            || hit.cancelled
            || hit.resolved_at != Some(d.class_play.scene.encounter.seconds)
            || !hit.resolved_damage.is_some_and(|damage| damage > 0)
            || d.class_play
                .combat
                .native_damage_events
                .iter()
                .any(|event| {
                    event.target == "self" && event.source_hit.as_deref() == Some(id.as_str())
                })
        {
            continue;
        }
        out.push_str(&format!("<label><input type=checkbox name=\"recall_use_{ordinal}\" value=\"{}\">Legacy hit {} actually interrupted this activation</label>",super::ui::escape(id),super::ui::escape(id)));
        input(
            out,
            "This injury's Concentration d20",
            &format!("recall_die_{ordinal}"),
            "",
            "number",
        );
        ordinal += 1;
    }
}
