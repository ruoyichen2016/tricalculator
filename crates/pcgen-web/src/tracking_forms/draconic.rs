//! Dragon Shaman, Draconic Adaptation, and NPC Frightful Presence forms.
use crate::forms::{begin, checked, input};
use crate::ui::escape;
use pcgen_engine::{CharacterDraft, Engine};

pub(super) fn render(out: &mut String, id: &str, d: &CharacterDraft, engine: &Engine) {
    render_ventriloquism(out, id, d);
    render_frightful_presence(out, id, d);
    render_feather_fall_and_adaptations(out, id, d);
    render_dragon_shaman(out, id, d, engine);
}

fn render_ventriloquism(out: &mut String, id: &str, d: &CharacterDraft) {
    if d.choices
        .get("Dragon Shaman.Totem")
        .is_some_and(|totem| totem.eq_ignore_ascii_case("Blue"))
        || !d.class_play.draconic.draconic_ventriloquism.is_empty()
    {
        out.push_str("<details><summary>Blue adaptation: Ventriloquism</summary><p>Relocate only sounds you can normally make vocally. Known-language speech remains required. Disbelieving listeners still hear the sound.</p>");
        begin(out, id, d.class_play.revision, "dragon_voice_activate");
        for (label, key, default, kind) in [
            ("Projected origin X", "voice_x", "0", "number"),
            ("Projected origin Y", "voice_y", "0", "number"),
            (
                "Defensive Concentration d20 (optional)",
                "voice_defensive_die",
                "",
                "number",
            ),
        ] {
            input(out, label, key, default, kind);
        }
        checked(
            out,
            "Line of effect to projected origin",
            "voice_line_of_effect",
            false,
        );
        checked(
            out,
            "Ordinary activation threats and disruption resolved",
            "voice_threats_resolved",
            false,
        );
        crate::forms::activation_injury_inputs(out, d, "voice_activation_injury_");
        crate::forms::native_activation_injury_inputs(out, d, "voice_native_injury_");
        out.push_str("<label>Actual activation environment checks (JSON)<textarea name=voice_environment rows=3>[]</textarea></label><p>Use typed actual motion, weather, entanglement or resolved nondamaging-spell distractions. Current entanglement requires its actual check, DC 15 under the documented equivalent-spell casting interpretation. Injury damage is not applied again.</p>");
        if d.level_in_class("Dragon Shaman") >= 13 {
            out.push_str("<p>Share at activation: also spends one swift action. Original sound-origin point and expiry are retained. Shared ally speech is pending native language records; nonspeech vocal sounds are supported.</p>");
            for (index, (target, _)) in d
                .class_play
                .scene
                .actors
                .iter()
                .filter(|(target, actor)| {
                    target.as_str() != "self" && actor.allied && actor.living()
                })
                .enumerate()
            {
                out.push_str(&format!("<label><input type=checkbox name=voice_recipient_{index} value=\"{}\">{}</label>",escape(target),escape(target)));
            }
        }
        out.push_str("<button>Activate projection (standard; sharing adds swift)</button></form>");
        for (key, effect) in
            d.class_play
                .draconic
                .draconic_ventriloquism
                .iter()
                .filter(|(key, effect)| {
                    effect.expires > d.class_play.scene.encounter.seconds
                        && d.class_play
                            .scene
                            .cast_effects
                            .get(*key)
                            .is_some_and(|cast| !cast.ended)
                })
        {
            let hidden = format!(
                "<input type=hidden name=projection_id value=\"{}\">",
                escape(key)
            );
            out.push_str(&format!(
                "<p>Projection {} at ({},{}); {} seconds remaining.</p>",
                escape(key),
                effect.x,
                effect.y,
                effect.expires - d.class_play.scene.encounter.seconds
            ));
            begin(out, id, d.class_play.revision, "dragon_voice_emit");
            out.push_str(&hidden);
            input(
                out,
                "Actual vocal sound or speech",
                "voice_sound",
                "",
                "text",
            );
            input(
                out,
                "Known language (blank for nonspeech vocal sound)",
                "voice_language",
                "",
                "text",
            );
            checked(
                out,
                "Actually vocalized; physically able to produce this ordinary sound",
                "voice_vocalizable",
                false,
            );
            for (index, listener) in d.class_play.scene.actors.keys().enumerate() {
                let escaped = escape(listener);
                out.push_str(&format!("<label><input type=checkbox name=voice_listener_{index} value=\"{escaped}\">{escaped} actually heard the sound</label>"));
            }
            input(
                out,
                "Audibility and hearing adjudication source",
                "voice_hearing_source",
                "",
                "text",
            );
            out.push_str("<button>Record actual projected vocalization</button></form>");
            begin(out, id, d.class_play.revision, "dragon_voice_disbelief");
            out.push_str(&hidden);
            out.push_str("<label>Actual listener<select name=voice_observer>");
            for listener in effect.heard.iter().filter(|listener| {
                listener.as_str() != "self"
                    && effect.disbelief.get(*listener) != Some(&true)
                    && (!effect.disbelief.contains_key(*listener)
                        || effect.warnings.contains_key(*listener)
                            && !effect.warning_saves.contains(*listener))
            }) {
                let escaped = escape(listener);
                out.push_str(&format!("<option value=\"{escaped}\">{escaped}</option>"));
            }
            out.push_str("</select></label>");
            input(out, "Will d20", "voice_save", "10", "number");
            checked(
                out,
                "Qualifying interaction with the illusion confirmed",
                "voice_interacted",
                false,
            );
            checked(
                out,
                "Use recorded communicated warning (+4, once)",
                "voice_use_warning",
                false,
            );
            out.push_str("<button>Resolve listener disbelief</button></form>");
            begin(out, id, d.class_play.revision, "dragon_voice_proof");
            out.push_str(&hidden);
            out.push_str("<label>Observer faced with proof<select name=voice_proof_listener><option value=self>Creator (own casting)</option>");
            for listener in effect
                .heard
                .iter()
                .filter(|listener| listener.as_str() != "self")
            {
                let escaped = escape(listener);
                out.push_str(&format!("<option value=\"{escaped}\">{escaped}</option>"));
            }
            out.push_str("</select></label>");
            input(
                out,
                "Actual proof and adjudication source",
                "voice_proof_source",
                "",
                "text",
            );
            checked(
                out,
                "Actual proof established, beyond suspicion or another person's claim",
                "voice_proof_confirmed",
                false,
            );
            out.push_str("<button>Record recognition from proof (no save)</button></form>");
            begin(out, id, d.class_play.revision, "dragon_voice_warning");
            out.push_str(&hidden);
            out.push_str("<label>Recorded disbeliever<select name=voice_warning_from>");
            for (listener, recognized) in &effect.disbelief {
                if *recognized {
                    let escaped = escape(listener);
                    out.push_str(&format!("<option value=\"{escaped}\">{escaped}</option>"));
                }
            }
            out.push_str(
                "</select></label><label>Warned listener<select name=voice_warning_listener>",
            );
            for listener in effect.heard.iter().filter(|listener| {
                listener.as_str() != "self"
                    && effect.disbelief.get(*listener) != Some(&true)
                    && !effect.warnings.contains_key(*listener)
            }) {
                let escaped = escape(listener);
                out.push_str(&format!("<option value=\"{escaped}\">{escaped}</option>"));
            }
            out.push_str("</select></label>");
            input(
                out,
                "Actual communication and adjudication source",
                "voice_warning_source",
                "",
                "text",
            );
            checked(
                out,
                "Disbelief successfully communicated to this listener",
                "voice_warning_communicated",
                false,
            );
            out.push_str("<button>Record communicated warning</button></form>");
            begin(out, id, d.class_play.revision, "dragon_voice_suppress");
            out.push_str(&hidden);
            input(
                out,
                "Suppression source at projected effect",
                "voice_suppression_source",
                "",
                "text",
            );
            checked(
                out,
                "Source present (clear to remove this source)",
                "voice_suppression_present",
                true,
            );
            out.push_str("<button>Record projection suppression source</button></form>");
            begin(out, id, d.class_play.revision, "dragon_voice_dismiss");
            out.push_str(&hidden);
            out.push_str("<button>Dismiss projection (standard)</button></form>");
            begin(out, id, d.class_play.revision, "dragon_voice_dispel");
            out.push_str(&hidden);
            out.push_str("<label>Already cast, unused dispel<select name=voice_dispel_casting>");
            for (casting, cast) in &d.class_play.scene.cast_effects {
                if !cast.ended
                    && cast.resolved.is_empty()
                    && matches!(
                        cast.impact,
                        Some(pcgen_core::combat::TouchImpact::Dispel { .. })
                    )
                {
                    out.push_str(&format!(
                        "<option value=\"{}\">{}: {}</option>",
                        escape(casting),
                        escape(casting),
                        escape(&cast.spell)
                    ));
                }
            }
            out.push_str("</select></label>");
            input(
                out,
                "Dispel d20 (unneeded for original caster)",
                "voice_dispel_die",
                "",
                "number",
            );
            checked(
                out,
                "Line of effect and point suppression interaction resolved",
                "voice_dispel_path",
                false,
            );
            out.push_str("<button>Resolve existing dispel against projection</button></form>");
        }
        out.push_str("</details>");
    }
}

fn render_frightful_presence(out: &mut String, id: &str, d: &CharacterDraft) {
    if d.class_play.scene.actors.len() >= 2 {
        out.push_str("<details><summary>NPC Frightful Presence</summary><p>Record an actual Frightful Presence trigger. Source creature type determines Draconic Resolve eligibility. This does not resolve ordinary fear spells. Use the NPC ability's actual radius, DC and failed-save effect.</p>");
        begin(
            out,
            id,
            d.class_play.revision,
            "external_frightful_presence",
        );
        for (key, label) in [
            ("presence_origin", "Origin creature"),
            ("presence_target", "Recipient"),
        ] {
            out.push_str(&format!("<label>{label}<select name={key}>"));
            for actor in d.class_play.scene.actors.keys() {
                let escaped = escape(actor);
                out.push_str(&format!("<option value=\"{escaped}\">{escaped}</option>"));
            }
            out.push_str("</select></label>");
        }
        for (label, key, default, kind) in [
            (
                "Unique trigger event identity",
                "presence_event",
                "",
                "text",
            ),
            (
                "Ability and eligibility source",
                "presence_source",
                "",
                "text",
            ),
            ("Actual radius in feet", "presence_radius", "30", "number"),
            ("Will save DC", "presence_dc", "10", "number"),
            (
                "Will d20 (unneeded when immune)",
                "presence_save",
                "",
                "number",
            ),
            (
                "Rolled duration in rounds",
                "presence_rounds",
                "1",
                "number",
            ),
        ] {
            input(out, label, key, default, kind);
        }
        out.push_str("<label>Source's failed-save condition<select name=presence_condition><option value=shaken>Shaken</option><option value=frightened>Frightened</option><option value=panicked>Panicked</option></select></label>");
        checked(out,"Actual NPC trigger, awareness, Hit Dice eligibility and source-specific parameters confirmed","presence_confirmed",false);
        out.push_str(
            "<button>Resolve recipient's Frightful Presence defense</button></form></details>",
        );
    }
}

fn render_feather_fall_and_adaptations(out: &mut String, id: &str, d: &CharacterDraft) {
    if d.level_in_class("Dragon Shaman") >= 3
        && d.choices
            .get("Dragon Shaman.Totem")
            .is_some_and(|totem| totem.eq_ignore_ascii_case("Silver"))
    {
        out.push_str("<details><summary>Silver adaptation: Feather Fall</summary><p>Self only, at will. Uses the actual immediate-action ledger; flat-footed activation is unavailable. Advance descent time separately at 60 feet per round, then resolve the landing in the fall form. Sharing is pending.</p>");
        begin(out, id, d.class_play.revision, "draconic_feather_fall");
        checked(
            out,
            "Actually free-falling (not flying, attacking or charging)",
            "fall_free_fall",
            false,
        );
        checked(
            out,
            "Gear and carried objects are within maximum load",
            "fall_load",
            false,
        );
        checked(
            out,
            "Actual SLA provocation has been resolved",
            "fall_threats_resolved",
            false,
        );
        input(
            out,
            "Defensive Concentration d20 (optional)",
            "fall_defensive_die",
            "",
            "number",
        );
        crate::forms::activation_injury_inputs(out, d, "fall_activation_injury_");
        crate::forms::native_activation_injury_inputs(out, d, "fall_native_injury_");
        out.push_str("<label>Actual activation environment checks (JSON)<textarea name=fall_environment rows=3>[]</textarea></label><button>Activate Feather Fall (immediate)</button></form></details>");
    }
    if d.level_in_class("Dragon Shaman") >= 3
        || !d.class_play.draconic.draconic_feather_descents.is_empty()
    {
        out.push_str("<details><summary>Feather Fall descent and landing</summary><p>Begin at the actual successful activation time using its casting identity and remaining height. Explicit advancement settles elapsed descent and the encounter clock together. Landings coinciding with expiry require an external ordering ruling.</p>");
        for descent in &d.class_play.draconic.draconic_feather_descents {
            out.push_str(&format!("<p>Source {}: started {}, settled {}, original height {} feet, remaining {} feet; {}.</p>",escape(&descent.casting),descent.started,descent.settled_at,descent.height_feet,descent.remaining_feet,escape(descent.ended.as_deref().unwrap_or("Active descent"))));
        }
        begin(out, id, d.class_play.revision, "feather_descent_begin");
        input(
            out,
            "Actual self Feather Fall casting",
            "descent_casting",
            "",
            "text",
        );
        input(
            out,
            "Remaining height at activation (feet)",
            "descent_height",
            "60",
            "number",
        );
        out.push_str("<button>Begin actual descent</button></form>");
        begin(out, id, d.class_play.revision, "feather_descent_advance");
        input(
            out,
            "Actual elapsed seconds",
            "descent_seconds",
            "6",
            "number",
        );
        out.push_str("<button>Advance descent and settle landing/expiry</button></form>");
        begin(out, id, d.class_play.revision, "feather_descent_interrupt");
        input(
            out,
            "Actual interruption or movement-change source",
            "descent_source",
            "",
            "text",
        );
        out.push_str(
            "<button>Record interruption; retain remaining height</button></form></details>",
        );
    }
    if !d
        .class_play
        .draconic
        .draconic_adaptation_activations
        .is_empty()
    {
        out.push_str("<details><summary>Draconic Adaptation activation history</summary>");
        for attempt in &d.class_play.draconic.draconic_adaptation_activations {
            out.push_str(&format!("<p>{:?}, second {}: passed {}; class level {}, caster level {}, save DC {}; standard action spent {}, swift action spent {}.</p>",attempt.adaptation,attempt.seconds,attempt.passed,attempt.class_level,attempt.caster_level,attempt.save_dc,attempt.standard_action_spent,attempt.swift_action_spent));
            out.push_str(&format!(
                "<p>Immediate action spent: {}.</p>",
                attempt.immediate_action_spent
            ));
            for fact in &attempt.facts {
                out.push_str(&format!("<p>{}</p>", escape(fact)));
            }
            for casting in &attempt.castings {
                out.push_str(&format!("<p>Created casting: {}</p>", escape(casting)));
            }
        }
        out.push_str("</details>");
    }
    if d.level_in_class("Dragon Shaman") >= 3
        || !d.class_play.draconic.draconic_adaptation_effects.is_empty()
    {
        out.push_str("<details><summary>Adaptation magic: recipient suppression</summary><p>Record the actual source affecting one recipient. Removing one source preserves others. Suppression does not pause duration or restore a dispelled effect.</p>");
        for (target, sources) in &d
            .class_play
            .draconic
            .draconic_adaptation_suppression_sources
        {
            out.push_str(&format!(
                "<p>{}: {}</p>",
                escape(target),
                escape(&sources.iter().cloned().collect::<Vec<_>>().join(", "))
            ));
        }
        begin(
            out,
            id,
            d.class_play.revision,
            "draconic_adaptation_suppression_source",
        );
        out.push_str("<label>Recipient<select name=suppression_target>");
        for target in d.class_play.scene.actors.keys() {
            let escaped = escape(target);
            out.push_str(&format!("<option value=\"{escaped}\">{escaped}</option>"));
        }
        out.push_str("</select></label>");
        input(
            out,
            "Suppression source identity",
            "suppression_source",
            "",
            "text",
        );
        checked(
            out,
            "This source is present (clear to remove this exact source)",
            "source_present",
            true,
        );
        out.push_str("<button>Record recipient suppression source</button></form></details>");
    }
    if d.level_in_class("Dragon Shaman") >= 3 || d.level_in_class("Warlock") > 0 {
        out.push_str("<details><summary>Spider Climb surface traversal</summary><p>Traverse a wall or ceiling with an active source and both hands free. This spends one move action and records distance; update scene position and height separately. Running is unavailable.</p>");
        begin(out, id, d.class_play.revision, "spider_climb_traverse");
        out.push_str("<label>Source<select name=climb_source><option value=draconic_adaptation>Draconic Adaptation: Spider Climb</option><option value=warlock_spiderwalk>Warlock Spiderwalk</option></select></label><label>Surface<select name=climb_surface><option value=wall>Wall</option><option value=ceiling>Ceiling</option></select></label>");
        input(out, "Traversed feet", "climb_distance", "20", "number");
        checked(
            out,
            "Both hands free throughout traversal",
            "both_hands_free",
            false,
        );
        checked(
            out,
            "Movement interruptions and opportunity attacks already resolved",
            "movement_interruptions_resolved",
            false,
        );
        out.push_str("<button>Traverse surface (move)</button></form></details>");
    }
}

fn render_dragon_shaman(out: &mut String, id: &str, d: &CharacterDraft, engine: &Engine) {
    if d.level_in_class("Dragon Shaman") > 0 {
        out.push_str("<details><summary>Change totem dragon: week-long ritual</summary><p>A higher-level shaman of the new totem must willingly expend all daily Touch of Vitality on this character for seven successive days. Mentor qualifications and completed expenditures are recorded from external events; this does not spend this character's healing pool.</p>");
        if let Some(ritual) = d
            .dragon_totem_rituals
            .last()
            .filter(|ritual| !ritual.completed && ritual.ended.is_none())
        {
            out.push_str(&format!("<p>{} to {}; mentor {}, Dragon Shaman {}; {}/7 daily expenditures recorded; {} elapsed days.</p>",escape(&ritual.old_totem),escape(&ritual.new_totem),escape(&ritual.mentor),ritual.mentor_level,ritual.days.len(),d.class_play.scene.encounter.seconds.saturating_sub(ritual.started)/86400));
            begin(out, id, d.class_play.revision, "dragon_totem_day");
            checked(
                out,
                "Mentor completed expenditure of all daily Touch of Vitality on this character",
                "all_vitality_expended",
                false,
            );
            input(
                out,
                "Unique completed expenditure event identity",
                "expenditure_source",
                "",
                "text",
            );
            out.push_str("<button>Record this ritual day's expenditure</button></form>");
            begin(out, id, d.class_play.revision, "dragon_totem_complete");
            for &slot in engine.dragon_shaman_skill_focus_levels() {
                if d.level_in_class("Dragon Shaman") >= slot {
                    input(
                        out,
                        &format!("New Skill Focus skill for level {slot} reward"),
                        &format!("focus_{slot}"),
                        "",
                        "text",
                    );
                }
            }
            out.push_str("<button>Complete full week and apply new totem</button></form>");
            begin(out, id, d.class_play.revision, "dragon_totem_end");
            input(out, "Reason to end this ritual", "end_reason", "", "text");
            out.push_str("<button>End ritual, retaining paid expenditure history</button></form>");
        } else {
            begin(out, id, d.class_play.revision, "dragon_totem_begin");
            out.push_str("<label>New totem<select name=new_totem>");
            for totem in [
                "Black", "Blue", "Brass", "Bronze", "Copper", "Gold", "Green", "Red", "Silver",
                "White",
            ] {
                out.push_str(&format!("<option>{totem}</option>"));
            }
            out.push_str("</select></label>");
            input(out, "Registered mentor actor ID", "mentor", "", "text");
            input(
                out,
                "Mentor's Dragon Shaman level",
                "mentor_level",
                "",
                "number",
            );
            input(out, "Mentor's actual totem", "mentor_totem", "", "text");
            input(
                out,
                "Mentor qualification source",
                "mentor_source",
                "",
                "text",
            );
            out.push_str("<button>Begin totem ritual</button></form>");
        }
        out.push_str("</details>");
        if d.level_in_class("Dragon Shaman") >= 3
            && d.choices.get("Dragon Shaman.Totem").is_some_and(|totem| {
                totem.eq_ignore_ascii_case("Brass") || totem.eq_ignore_ascii_case("Copper")
            })
        {
            out.push_str("<details><summary>Self spell-like Draconic Adaptation</summary><p>Brass: Endure Elements. Copper: Spider Climb. At will, self only, standard action. Spell-like ability: no components, spell slots or armor spell failure.</p>");
            begin(
                out,
                id,
                d.class_play.revision,
                "draconic_adaptation_activate",
            );
            input(
                out,
                "Defensive Concentration d20 (optional)",
                "defensive_die",
                "",
                "number",
            );
            checked(
                out,
                "Ordinary activation threats and provocation resolved externally",
                "threats_resolved",
                false,
            );
            crate::forms::activation_injury_inputs(out, d, "adaptation_activation_injury_");
            crate::forms::native_activation_injury_inputs(out, d, "adaptation_native_injury_");
            out.push_str("<label>Actual environmental Concentration inputs (JSON array)<textarea name=adaptation_environment>[]</textarea></label><p>Each entry records kind, die, source and actual_during_activation. A nondamaging_spell entry additionally identifies its actual source casting and round in spell. Current entanglement requires one entangled entry at fixed DC 15 under equivalent-spell casting treatment. Other distractions retain their separate shared DC rules; no missing distraction is silently waived.</p>");
            if d.level_in_class("Dragon Shaman") >= 13 {
                out.push_str("<fieldset><legend>Optional sharing at activation (also spends a swift action)</legend>");
                for (index, (target, actor)) in d.class_play.scene.actors.iter().enumerate() {
                    if target != "self" && actor.allied && !actor.dead {
                        let escaped = escape(target);
                        out.push_str(&format!("<label><input type=checkbox name=adaptation_spell_recipient_{index} value=\"{escaped}\">{escaped}</label>"));
                    }
                }
                out.push_str("</fieldset>");
            }
            out.push_str("<button>Activate adaptation (standard)</button></form>");
            if d.class_play
                .draconic
                .draconic_adaptation_effects
                .values()
                .any(|effect| effect.shared_from.is_some() && !effect.sharing_rescinded)
            {
                begin(
                    out,
                    id,
                    d.class_play.revision,
                    "draconic_adaptation_rescind",
                );
                out.push_str("<button>Rescind adaptation sharing (free)</button></form>");
            }
            begin(
                out,
                id,
                d.class_play.revision,
                "draconic_adaptation_suppress",
            );
            checked(
                out,
                "Additional self-only magic suppression",
                "suppressed",
                d.class_play.draconic.draconic_adaptation_magic_suppressed,
            );
            out.push_str("<button>Record magic suppression state</button></form></details>");
        }
        if d.level_in_class("Dragon Shaman") >= 13 {
            out.push_str("<details><summary>Share extraordinary Draconic Adaptation</summary><p>Select allies within 30 feet. Sharing uses a swift action. Spell-like adaptation sharing must instead be selected when activating that ability.</p>");
            begin(out, id, d.class_play.revision, "draconic_adaptation_share");
            for (index, (target, actor)) in d.class_play.scene.actors.iter().enumerate() {
                if target != "self" && actor.allied && !actor.dead {
                    let escaped = escape(target);
                    out.push_str(&format!("<label><input type=checkbox name=adaptation_recipient_{index} value=\"{escaped}\">{escaped}</label>"));
                }
            }
            out.push_str("<button>Share extraordinary adaptation (swift)</button></form>");
            if let Some(shared) = &d.class_play.draconic.shared_draconic_adaptation {
                out.push_str(&format!(
                    "<p>Shared {:?} with {}.</p>",
                    shared.adaptation,
                    escape(
                        &shared
                            .recipients
                            .iter()
                            .cloned()
                            .collect::<Vec<_>>()
                            .join(", ")
                    )
                ));
                begin(
                    out,
                    id,
                    d.class_play.revision,
                    "draconic_adaptation_rescind",
                );
                out.push_str("<button>Rescind sharing (free)</button></form>");
            }
            out.push_str("</details>");
        }
        out.push_str("<details><summary>Dragon Shaman Skill Focus</summary>");
        for &slot in engine.dragon_shaman_skill_focus_levels() {
            if d.level_in_class("Dragon Shaman") < slot {
                continue;
            }
            if let Some(skill) = d.dragon_skill_focus.get(&slot) {
                out.push_str(&format!(
                    "<p>Level {slot}: Skill Focus ({}).</p>",
                    escape(skill)
                ));
            } else {
                begin(out, id, d.class_play.revision, "dragon_skill_focus_select");
                out.push_str(&format!(
                    "<input type=hidden name=slot value={slot}><p>Level {slot} reward.</p>"
                ));
                input(out, "Skill name or catalog ID", "skill", "", "text");
                checked(
                    out,
                    "Choice made at this class reward's acquisition",
                    "at_acquisition",
                    false,
                );
                out.push_str("<button>Select Skill Focus</button></form>");
            }
        }
        out.push_str("</details>");
        use pcgen_core::dragon_aura::DraconicAura;
        let options = [
            (DraconicAura::EnergyShield, "energy_shield", "Energy Shield"),
            (DraconicAura::Power, "power", "Power"),
            (DraconicAura::Presence, "presence", "Presence"),
            (DraconicAura::Resistance, "resistance", "Resistance"),
            (DraconicAura::Senses, "senses", "Senses"),
            (DraconicAura::Toughness, "toughness", "Toughness"),
            (DraconicAura::Vigor, "vigor", "Vigor"),
        ];
        out.push_str("<details><summary>Draconic Aura</summary><p>One active aura. Activation or switching uses a swift action; dismissal uses a free action. Recipients must be self or allies within 30 feet and line of effect. Power, Presence and Senses affect native self totals; Resistance and Toughness affect encounter mitigation. Vigor can be resolved at self's actual turn start. Energy Shield contacts are resolved under recorded incoming weapon hits; other recipients' Vigor turns remain pending.</p>");
        begin(out, id, d.class_play.revision, "draconic_aura_learn");
        out.push_str("<label>New known aura<select name=aura>");
        for (aura, key, label) in options {
            if !d.draconic_auras.contains(&aura) {
                out.push_str(&format!("<option value={key}>{label}</option>"));
            }
        }
        out.push_str("</select></label>");
        checked(
            out,
            "Choice made when acquiring known-aura capacity",
            "at_acquisition",
            false,
        );
        out.push_str("<button>Learn aura</button></form>");
        begin(out, id, d.class_play.revision, "draconic_aura_activate");
        out.push_str("<label>Known aura<select name=aura>");
        for (aura, key, label) in options {
            if d.draconic_auras.contains(&aura) {
                out.push_str(&format!("<option value={key}>{label}</option>"));
            }
        }
        out.push_str("</select></label><button>Activate or switch aura (swift)</button></form>");
        if let Some(aura) = d.class_play.draconic.draconic_aura {
            out.push_str(&format!("<p>Selected aura: {aura:?}.</p>"));
            begin(out, id, d.class_play.revision, "draconic_aura_dismiss");
            out.push_str("<button>Dismiss aura (free)</button></form>");
            if aura == DraconicAura::Vigor {
                begin(out, id, d.class_play.revision, "draconic_vigor_turn");
                input(
                    out,
                    "Eligible missing HP (exclude starvation, thirst and suffocation)",
                    "eligible_hit_point_loss",
                    "0",
                    "number",
                );
                out.push_str("<button>Resolve Vigor at own-turn start</button></form>");
            }
        }
        out.push_str("</details>");
    }
}
