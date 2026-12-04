//! Bard performance controls; hearing is an explicit scene fact.
use super::{
    forms::{begin, checked, input, value},
    ui::escape,
};
use pcgen_engine::{class_play::PlayResult, CharacterDraft, Engine};
use std::collections::BTreeMap;
pub(super) fn render(out: &mut String, id: &str, d: &CharacterDraft) {
    if d.level_in_class("Bard") == 0 {
        return;
    }
    out.push_str("<details><summary>Inspire Greatness</summary><p>Choose willing allies who hear the bard within 30 feet. Record two d10 rolls per selected target; leave both blank to exclude a creature.</p>");
    begin(out, id, d.class_play.revision, "greatness_start");
    for target in d.class_play.scene.actors.keys() {
        out.push_str(&format!("<fieldset><legend>{}</legend>", escape(target)));
        input(
            out,
            "First bonus Hit Die",
            &format!("greatness_first_{target}"),
            "",
            "number",
        );
        input(
            out,
            "Second bonus Hit Die",
            &format!("greatness_second_{target}"),
            "",
            "number",
        );
        out.push_str("</fieldset>");
    }
    input(
        out,
        "Deaf performer percentile roll, if required",
        "deaf_roll",
        "",
        "number",
    );
    out.push_str("<button>Start Inspire Greatness</button></form>");
    for performance in &d.class_play.bard.greatness {
        for (target, expiry) in &performance.listeners {
            out.push_str(&format!(
                "<p>{}: Inspire Greatness expires {}</p>",
                escape(target),
                expiry.map_or("after hearing ends".into(), |n| format!(
                    "at encounter second {n}"
                ))
            ));
            if expiry.is_none() {
                begin(out, id, d.class_play.revision, "greatness_hearing_ended");
                out.push_str(&format!("<input type=hidden name=target value=\"{}\"><button>Record loss of hearing</button></form>",escape(target)));
            }
        }
    }
    if d.class_play.bard.greatness.iter().any(|p| p.performing) {
        begin(out, id, d.class_play.revision, "greatness_stop");
        out.push_str("<button>Stop Inspire Greatness</button></form>");
    }
    for target in d.class_play.scene.actors.keys() {
        begin(out, id, d.class_play.revision, "greatness_competence");
        out.push_str(&format!(
            "<p>{}: existing competence components</p><input type=hidden name=target value=\"{}\">",
            escape(target),
            escape(target)
        ));
        input(
            out,
            "Competence already included in attack total",
            "attack",
            &d.class_play
                .bard
                .attack_competence_included
                .get(target)
                .copied()
                .unwrap_or(0)
                .to_string(),
            "number",
        );
        input(
            out,
            "Competence already included in Fortitude total",
            "fortitude",
            &d.class_play
                .bard
                .fortitude_competence_included
                .get(target)
                .copied()
                .unwrap_or(0)
                .to_string(),
            "number",
        );
        out.push_str("<button>Record included components</button></form>");
    }
    out.push_str("</details>");
    if d.class_play.bard.song_of_freedom.is_some()
        || d.class_play.bard.fascinate.is_some()
        || d.class_play.bard.competence.is_some()
    {
        out.push_str("<details><summary>Performance concentration</summary><p>To use a chosen Fate aura die, first declare the Performance Concentration roll for self with that exact subject. The actual distraction check spends the chosen daily use whether the performance continues or ends.</p>");
        if let Some(injury) = d.class_play.bard.performance_injuries.first() {
            out.push_str(&format!("<p>Next pending injury: {} damage; continuous: {}. Include any applicable equivalent spell level in the DC. Resolve injuries in order.</p>",injury.damage,injury.continuous));
        }
        begin(out, id, d.class_play.revision, "bard_concentration");
        input(out, "Distraction and DC basis", "distraction", "", "text");
        input(out, "Concentration d20", "roll", "", "number");
        input(
            out,
            "Adjudicated DC, including applicable spell-level adjustment",
            "difficulty",
            "",
            "number",
        );
        out.push_str("<button>Resolve distraction</button></form></details>");
    }
    out.push_str("<details><summary>Song of Freedom</summary><p>Choose another creature within 30 feet. Maintain concentration for one minute; interruption spends the performance without releasing the target.</p>");
    if let Some(performance) = &d.class_play.bard.song_of_freedom {
        out.push_str(&format!(
            "<p>Target: {}. Next round boundary: {}. Minute completes at: {}.</p>",
            escape(&performance.target),
            performance.concentration_until,
            performance.completes_at
        ));
        if d.class_play.scene.encounter.seconds < performance.completes_at {
            begin(out, id, d.class_play.revision, "freedom_maintain");
            out.push_str("<button>Maintain concentration at round boundary</button></form>");
        } else {
            begin(out, id, d.class_play.revision, "freedom_release");
            out.push_str("<p>Roll separately for each selected effect. Leave a roll blank to exclude it. Confirm spell level and dispelling exceptions from the original effect.</p>");
            let mut shown = std::collections::BTreeSet::new();
            for effect in d
                .class_play
                .combat
                .combat_state
                .effects
                .values()
                .filter(|effect| {
                    effect.target == performance.target
                        && effect.expires > d.class_play.scene.encounter.seconds
                })
            {
                if !shown.insert(&effect.casting) {
                    continue;
                }
                let key = &effect.casting;
                out.push_str(&format!(
                    "<fieldset><legend>{}</legend>",
                    escape(&effect.name)
                ));
                input(
                    out,
                    "Caster-level check d20",
                    &format!("freedom_roll_{key}"),
                    "",
                    "number",
                );
                out.push_str("<p>Original spell level comes from the recorded casting. Missing source levels require the external effect-check path.</p>");
                for (prefix, label) in [
                    ("freedom_dispellable", "Can be dispelled by Dispel Magic"),
                    (
                        "freedom_curse",
                        "Confirmed curse if not enchantment or transmutation",
                    ),
                    ("freedom_item", "Effect comes from a cursed magic item"),
                ] {
                    out.push_str(&format!(
                        "<label><input type=checkbox name=\"{}\">{}</label>",
                        escape(&format!("{prefix}_{key}")),
                        label
                    ));
                }
                out.push_str("</fieldset>");
            }
            for (key, task) in d
                .class_play
                .bard
                .bard_suggestions
                .iter()
                .filter(|(_, task)| {
                    task.target == performance.target
                        && !task.completed
                        && task.expires > d.class_play.scene.encounter.seconds
                })
            {
                out.push_str(&format!(
                    "<fieldset><legend>Bard Suggestion: {}</legend><p>{}</p>",
                    escape(key),
                    escape(&task.instruction)
                ));
                input(
                    out,
                    "Separate caster-level check d20",
                    &format!("freedom_suggestion_{key}"),
                    "",
                    "number",
                );
                out.push_str("</fieldset>");
            }
            out.push_str("<button>Resolve selected effects and finish performance</button></form>");
        }
        begin(out, id, d.class_play.revision, "freedom_stop");
        out.push_str("<button>End performance</button></form>");
    } else {
        begin(out, id, d.class_play.revision, "freedom_start");
        input(out, "Target ID", "target", "", "text");
        input(
            out,
            "Deaf performer percentile roll, if required",
            "deaf_roll",
            "",
            "number",
        );
        out.push_str("<button>Start Song of Freedom</button></form>");
    }
    out.push_str("</details>");
    out.push_str("<details><summary>Inspire Heroics</summary><p>Select willing allies within 30 feet who hear the bard. Benefits require one full round of hearing.</p>");
    begin(out, id, d.class_play.revision, "heroics_start");
    for target in d.class_play.scene.actors.keys() {
        out.push_str(&format!(
            "<label><input type=checkbox name=\"listener_{}\">{}</label>",
            escape(target),
            escape(target)
        ));
    }
    input(
        out,
        "Deaf performer percentile roll, if required",
        "deaf_roll",
        "",
        "number",
    );
    out.push_str("<button>Start Inspire Heroics</button></form>");
    if d.class_play.bard.heroics.iter().any(|p| p.performing) {
        begin(out, id, d.class_play.revision, "heroics_stop");
        out.push_str("<button>Stop Inspire Heroics</button></form>");
    }
    for performance in &d.class_play.bard.heroics {
        for (target, listener) in &performance.listeners {
            out.push_str(&format!(
                "<p>{}: benefits ready at {}; expiration {}</p>",
                escape(target),
                listener.ready_at,
                listener
                    .expires
                    .map_or("while hearing".into(), |n| n.to_string())
            ));
            if listener.expires.is_none() {
                begin(out, id, d.class_play.revision, "heroics_hearing_ended");
                out.push_str(&format!("<input type=hidden name=target value=\"{}\"><button>Record loss of hearing</button></form>",escape(target)));
            } else if performance.performing {
                begin(out, id, d.class_play.revision, "heroics_hearing_resumed");
                out.push_str(&format!("<input type=hidden name=target value=\"{}\"><button>Confirm hearing resumed</button></form>",escape(target)));
            }
        }
    }
    out.push_str("</details>");
    out.push_str("<details><summary>Suggestion and Mass Suggestion</summary>");
    if let Some(p) = &d.class_play.bard.fascinate {
        begin(out, id, d.class_play.revision, "bard_suggestion");
        out.push_str("<label>Suggested activity<textarea name=instruction></textarea></label>");
        checked(
            out,
            "Reasonable wording; not obviously harmful",
            "reasonable",
            false,
        );
        checked(out, "Mass Suggestion", "mass", false);
        input(
            out,
            "Deafness percentile (only when the bard is deaf)",
            "suggest_deaf_roll",
            "",
            "number",
        );
        for target in &p.targets {
            out.push_str(&format!("<p>{}</p>", escape(target)));
            input(
                out,
                "Will d20 (blank excludes target)",
                &format!("suggest_will_{target}"),
                "",
                "number",
            );
            input(
                out,
                "Caster-level d20 against SR, if needed",
                &format!("suggest_sr_{target}"),
                "",
                "number",
            );
            input(
                out,
                "Very reasonable suggestion save penalty (0–2)",
                &format!("suggest_penalty_{target}"),
                "0",
                "number",
            );
            checked(
                out,
                "Target has actually lowered spell resistance",
                &format!("suggest_lowered_{target}"),
                false,
            );
            let name = format!("suggest_language_{target}");
            out.push_str(&format!(
                "<label><input type=checkbox name=\"{}\">Understands the language</label>",
                escape(&name)
            ));
        }
        out.push_str("<button>Make suggestion</button></form>");
    }
    if !d.class_play.bard.bard_suggestion_sources.is_empty() {
        out.push_str("<details><summary>Original Bard Suggestion parameters</summary>");
        for (key, source) in &d.class_play.bard.bard_suggestion_sources {
            out.push_str(&format!("<p>{}: recipient {}, started {}, Bard level {}, native HD {}, baseline CL {}, effective CL {}, DC {}, mass {}, original duration {} seconds, original expiry {}. Hamper source captured: {}.</p>",escape(key),escape(&source.target),source.started,source.bard_level,source.native_hit_dice,source.baseline_caster_level,source.caster_level,source.save_dc,source.mass,source.duration_seconds,source.expires,source.hamper.is_some()));
        }
        out.push_str("</details>");
    }
    for (key, effect) in d
        .class_play
        .bard
        .bard_suggestions
        .iter()
        .filter(|(_, s)| !s.completed && s.expires > d.class_play.scene.encounter.seconds)
    {
        out.push_str(&format!(
            "<p>{}: {} (expires at encounter second {})</p>",
            escape(&effect.target),
            escape(&effect.instruction),
            effect.expires
        ));
        let suppressed = d
            .class_play
            .bard
            .bard_suggestion_suppressions
            .get(key)
            .is_some_and(|sources| !sources.is_empty());
        out.push_str(&format!("<p>Magic suppressed: {suppressed}. Suppressed instructions impose no current magical influence; original expiration continues.</p>"));
        if let Some(sources) = d.class_play.bard.bard_suggestion_suppressions.get(key) {
            for source in sources {
                out.push_str(&format!("<p>Suppression source: {}</p>", escape(source)));
            }
        }
        begin(
            out,
            id,
            d.class_play.revision,
            "bard_suggestion_suppression",
        );
        out.push_str(&format!(
            "<input type=hidden name=suggestion value=\"{}\">",
            escape(key)
        ));
        input(
            out,
            "Actual suppression source identity",
            "suppression_source",
            "",
            "text",
        );
        checked(
            out,
            "Source is present (clear to remove this exact source)",
            "source_present",
            true,
        );
        out.push_str("<button>Record task suppression</button></form>");
        begin(out, id, d.class_play.revision, "bard_suggestion_dispel");
        out.push_str(&format!(
            "<input type=hidden name=suggestion value=\"{}\">",
            escape(key)
        ));
        input(
            out,
            "Actual unused Dispel Magic casting",
            "dispel_casting",
            "",
            "text",
        );
        input(
            out,
            "Dispel-check d20 (not needed for the original caster)",
            "dispel_die",
            "",
            "number",
        );
        checked(
            out,
            "Legal single-effect targeted dispel and line of effect confirmed",
            "dispel_path",
            false,
        );
        out.push_str("<button>Resolve targeted dispel on this Suggestion</button></form>");
        begin(out, id, d.class_play.revision, "bard_suggestion_complete");
        out.push_str(&format!("<input type=hidden name=suggestion value=\"{}\"><button>Mark suggested task completed</button></form>",escape(key)));
        if effect.resistance.as_ref().is_some_and(|resistance| {
            resistance.lowered_on_delivery && resistance.resisted.is_none()
        }) {
            begin(
                out,
                id,
                d.class_play.revision,
                "bard_suggestion_restored_sr",
            );
            out.push_str(&format!(
                "<input type=hidden name=suggestion value=\"{}\">",
                escape(key)
            ));
            input(
                out,
                "Original caster penetration d20 (if needed)",
                "penetration",
                "",
                "number",
            );
            checked(
                out,
                "Recipient resistance has returned on its actual next turn",
                "restored",
                false,
            );
            out.push_str("<button>Resolve first restored-SR check</button></form>");
        }
    }
    out.push_str("</details>");

    out.push_str("<details><summary>Fascinate</summary>");
    begin(out, id, d.class_play.revision, "fascinate_start");
    input(
        out,
        "Perform skill",
        "perform_skill",
        "Perform (Sing)",
        "text",
    );
    input(out, "Perform d20", "perform_roll", "", "number");
    checked(
        out,
        "Peaceful scene; targets see, hear and attend to the bard",
        "peaceful",
        false,
    );
    input(
        out,
        "Deafness percentile (only when starting while deaf)",
        "fascinate_deaf_roll",
        "",
        "number",
    );
    for target in d
        .class_play
        .scene
        .actors
        .keys()
        .filter(|t| t.as_str() != "self")
    {
        input(
            out,
            &format!("{} Will d20 (blank excludes target)", target),
            &format!("will_{target}"),
            "",
            "number",
        );
        input(
            out,
            "Caster-level d20 against spell resistance, if required",
            &format!("fascinate_sr_{target}"),
            "",
            "number",
        );
    }
    out.push_str("<button>Start Fascinate</button></form>");
    if let Some(p) = &d.class_play.bard.fascinate {
        out.push_str(&format!(
            "<p>Fascinated: {}</p>",
            escape(&p.targets.join(", "))
        ));
        begin(out, id, d.class_play.revision, "fascinate_maintain");
        checked(out, "Continue concentrating", "continue", true);
        checked(out, "An obvious threat has appeared", "threat", false);
        out.push_str("<button>Maintain or end Fascinate</button></form>");
        begin(out, id, d.class_play.revision, "fascinate_threat");
        input(
            out,
            "Perform skill",
            "perform_skill",
            "Perform (Sing)",
            "text",
        );
        input(out, "New Perform d20", "perform_roll", "", "number");
        for target in &p.targets {
            input(
                out,
                &format!("{target} Will d20"),
                &format!("will_{target}"),
                "",
                "number",
            );
        }
        out.push_str("<button>Resolve potential threat saves</button></form>");
    }
    out.push_str("</details>");

    out.push_str("<details><summary>Countersong</summary><p>Confirm which creatures hear the bard within 30 feet. Continue at each six-second round boundary, for at most ten rounds.</p>");
    begin(out, id, d.class_play.revision, "countersong_round");
    input(
        out,
        "Perform skill",
        "perform_skill",
        "Perform (Sing)",
        "text",
    );
    input(out, "Perform d20", "perform_roll", "", "number");
    checked(
        out,
        "Start a new performance",
        "start",
        d.class_play.bard.countersong.is_none(),
    );
    input(
        out,
        "Deafness percentile (only for a new performance while deaf)",
        "countersong_deaf_roll",
        "",
        "number",
    );
    for target in d.class_play.scene.actors.keys() {
        out.push_str(&format!(
            "<label><input type=checkbox name=\"listener_{}\">{}</label>",
            escape(target),
            escape(target)
        ));
    }
    out.push_str("<button>Perform countersong round</button></form>");
    if d.class_play.bard.countersong.is_some() {
        begin(out, id, d.class_play.revision, "countersong_stop");
        out.push_str("<button>Stop countersong</button></form>");
        let mut shown = std::collections::BTreeSet::new();
        for effect in d
            .class_play
            .combat
            .combat_state
            .effects
            .values()
            .filter(|e| e.expires > d.class_play.scene.encounter.seconds)
        {
            if !shown.insert((&effect.casting, &effect.target)) {
                continue;
            }
            begin(out, id, d.class_play.revision, "countersong_retry");
            out.push_str(&format!("<input type=hidden name=casting value=\"{}\"><input type=hidden name=target value=\"{}\"><button>Retry {} on {}</button></form>",escape(&effect.casting),escape(&effect.target),escape(&effect.name),escape(&effect.target)));
        }
    }
    out.push_str("</details>");

    out.push_str("<details><summary>Inspire Competence</summary>");
    begin(out, id, d.class_play.revision, "competence_start");
    input(out, "Ally ID", "target", "", "text");
    input(out, "Skill", "skill", "", "text");
    checked(
        out,
        "Mutual sight, hearing and suitable task confirmed",
        "mutual",
        false,
    );
    input(
        out,
        "Deafness percentile (only when the bard is deaf)",
        "competence_deaf_roll",
        "",
        "number",
    );
    out.push_str("<button>Start performance</button></form>");
    if let Some(p) = &d.class_play.bard.competence {
        out.push_str(&format!(
            "<p>{}: {}; concentration until {}, maximum {}</p>",
            escape(&p.target),
            escape(&p.skill),
            p.concentration_until,
            p.maximum_until
        ));
        begin(out, id, d.class_play.revision, "competence_maintain");
        checked(out, "Continue concentrating", "continue", true);
        checked(out, "Mutual sight and hearing confirmed", "mutual", false);
        out.push_str("<button>Maintain or stop</button></form>");
        begin(out, id, d.class_play.revision, "competence_check");
        input(out, "D20", "roll", "", "number");
        input(
            out,
            "Ally skill bonus excluding native Cursed Blow",
            "base_bonus",
            "0",
            "number",
        );
        input(
            out,
            "Competence already included",
            "included",
            "0",
            "number",
        );
        out.push_str("<button>Calculate inspired skill total</button></form>");
    }
    out.push_str("</details>");

    out.push_str("<details><summary>Inspire Courage</summary><p>Starting spends one daily bardic music use. Select allies who can hear the performance. Update listeners when hearing changes; benefits normally linger for five rounds after hearing stops, or one minute with Lingering Song.</p>");
    begin(out, id, d.class_play.revision, "courage_start");
    for target in d.class_play.scene.actors.keys() {
        let name = format!("listener_{target}");
        out.push_str(&format!(
            "<label><input type=checkbox name=\"{}\">{}</label>",
            escape(&name),
            escape(target)
        ));
    }
    input(
        out,
        "Percentile roll if performer is deaf",
        "deaf_roll",
        "",
        "number",
    );
    out.push_str("<button>Start Inspire Courage</button></form>");
    if let Some(p) = &d.class_play.bard.courage {
        out.push_str(&format!(
            "<p>Morale bonus +{}; performing: {}</p>",
            p.bonus, p.performing
        ));
        if p.performing {
            begin(out, id, d.class_play.revision, "courage_stop");
            out.push_str("<button>Stop performance</button></form>");
        }
        for target in d.class_play.scene.actors.keys() {
            begin(out, id, d.class_play.revision, "courage_listener");
            out.push_str(&format!(
                "<input type=hidden name=target value=\"{}\"><p>{}</p>",
                escape(target),
                escape(target)
            ));
            checked(
                out,
                "Currently hears the bard",
                "hearing",
                p.listeners.get(target).is_some_and(|e| e.is_none()),
            );
            out.push_str("<button>Update hearing</button></form>");
        }
    }
    out.push_str("<p>Record positive morale bonuses already included in each listener's saved defense totals, excluding this Inspire Courage effect.</p>");
    for target in d.class_play.scene.actors.keys() {
        begin(out, id, d.class_play.revision, "save_morale_included");
        out.push_str(&format!(
            "<input type=hidden name=target value=\"{}\"><p>{}</p>",
            escape(target),
            escape(target)
        ));
        for kind in ["Fortitude", "Reflex", "Will"] {
            let amount = d
                .class_play
                .bard
                .save_morale_included
                .get(target)
                .and_then(|m| m.get(kind))
                .copied()
                .unwrap_or(0);
            input(out, kind, kind, &amount.to_string(), "number");
        }
        out.push_str("<button>Record included morale</button></form>");
    }
    out.push_str("</details>");
}
pub(super) fn execute(
    e: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> Result<PlayResult, String> {
    match value(f, "op")? {
        "greatness_start" => {
            let mut targets = BTreeMap::new();
            for target in d.class_play.scene.actors.keys() {
                let first = f
                    .get(&format!("greatness_first_{target}"))
                    .filter(|s| !s.trim().is_empty());
                let second = f
                    .get(&format!("greatness_second_{target}"))
                    .filter(|s| !s.trim().is_empty());
                if first.is_none() && second.is_none() {
                    continue;
                }
                targets.insert(
                    target.clone(),
                    [
                        first
                            .ok_or("Supply both bonus Hit Dice")?
                            .parse::<u32>()
                            .map_err(|_| "Invalid first d10")?,
                        second
                            .ok_or("Supply both bonus Hit Dice")?
                            .parse::<u32>()
                            .map_err(|_| "Invalid second d10")?,
                    ],
                );
            }
            let roll = f
                .get("deaf_roll")
                .filter(|s| !s.is_empty())
                .map(|s| s.parse::<u32>().map_err(|_| "Invalid percentile roll"))
                .transpose()?;
            e.start_inspire_greatness(d, &targets, roll)
        }
        "greatness_stop" => e.stop_inspire_greatness(d),
        "greatness_hearing_ended" => e.stop_hearing_greatness(d, value(f, "target")?),
        "greatness_competence" => e.record_included_competence(
            d,
            value(f, "target")?,
            value(f, "attack")?
                .parse()
                .map_err(|_| "Invalid attack component")?,
            value(f, "fortitude")?
                .parse()
                .map_err(|_| "Invalid Fortitude component")?,
        ),
        "bard_concentration" => e.bard_concentration_check(
            d,
            value(f, "roll")?
                .parse()
                .map_err(|_| "Invalid Concentration die")?,
            value(f, "difficulty")?
                .parse()
                .map_err(|_| "Invalid Concentration DC")?,
            value(f, "distraction")?,
        ),
        "freedom_start" => {
            let roll = f
                .get("deaf_roll")
                .filter(|s| !s.is_empty())
                .map(|s| s.parse::<u32>().map_err(|_| "Invalid percentile roll"))
                .transpose()?;
            e.start_song_of_freedom(d, value(f, "target")?, roll)
        }
        "freedom_maintain" => e.maintain_song_of_freedom(d, true),
        "freedom_stop" => e.maintain_song_of_freedom(d, false),
        "freedom_release" => {
            let performance = d
                .class_play
                .bard
                .song_of_freedom
                .as_ref()
                .ok_or("No Song of Freedom performance")?;
            let mut requests = BTreeMap::new();
            for effect in d
                .class_play
                .combat
                .combat_state
                .effects
                .values()
                .filter(|effect| {
                    effect.target == performance.target
                        && effect.expires > d.class_play.scene.encounter.seconds
                })
            {
                let key = &effect.casting;
                let Some(roll) = f
                    .get(&format!("freedom_roll_{key}"))
                    .filter(|s| !s.trim().is_empty())
                else {
                    continue;
                };
                requests.insert(
                    key.clone(),
                    pcgen_core::bard::FreedomReleaseCheck {
                        effect_name: effect.name.clone(),
                        enchantment_transmutation_or_curse: f
                            .contains_key(&format!("freedom_curse_{key}")),
                        caster_level: 0,
                        spell_level: 0, // Native adapter replaces this with original captured level.
                        dispellable: f.contains_key(&format!("freedom_dispellable_{key}")),
                        cursed_item: f.contains_key(&format!("freedom_item_{key}")),
                        roll: roll.parse().map_err(|_| "Invalid caster-level check die")?,
                    },
                );
            }
            let suggestions = f
                .iter()
                .filter_map(|(key, value)| {
                    key.strip_prefix("freedom_suggestion_")
                        .filter(|_| !value.trim().is_empty())
                        .map(|key| (key, value))
                })
                .map(|(key, value)| {
                    Ok((
                        key.to_owned(),
                        value
                            .parse::<u32>()
                            .map_err(|_| "Invalid Suggestion release d20")?,
                    ))
                })
                .collect::<Result<BTreeMap<_, _>, String>>()?;
            e.release_song_of_freedom_effects_with_suggestions(d, &requests, &suggestions)
        }
        "heroics_start" => {
            let targets = d
                .class_play
                .scene
                .actors
                .keys()
                .filter(|id| f.contains_key(&format!("listener_{id}")))
                .cloned()
                .collect::<Vec<_>>();
            let roll = f
                .get("deaf_roll")
                .filter(|s| !s.is_empty())
                .map(|s| s.parse::<u32>().map_err(|_| "Invalid percentile roll"))
                .transpose()?;
            e.start_inspire_heroics(d, &targets, roll)
        }
        "heroics_stop" => e.stop_inspire_heroics(d),
        "heroics_hearing_ended" => e.stop_hearing_heroics(d, value(f, "target")?),
        "heroics_hearing_resumed" => e.resume_hearing_heroics(d, value(f, "target")?),
        "save_morale_included" => {
            let target = value(f, "target")?;
            if !d.class_play.scene.actors.contains_key(target) {
                return Err("Unknown target".into());
            }
            let mut amounts = BTreeMap::new();
            for kind in ["Fortitude", "Reflex", "Will"] {
                let amount = value(f, kind)?
                    .parse::<i32>()
                    .map_err(|_| "Invalid morale bonus")?;
                if !(0..=100).contains(&amount) {
                    return Err("Morale component must be between 0 and 100".into());
                }
                amounts.insert(kind.into(), amount);
            }
            let mut state = d.class_play.clone();
            state
                .bard
                .save_morale_included
                .insert(target.into(), amounts);
            state.revision = state.revision.checked_add(1).ok_or("Revision overflow")?;
            Ok(PlayResult {
                state,
                success: true,
                facts: vec![
                    "Included morale save components recorded; defense totals are unchanged."
                        .into(),
                ],
            })
        }
        "bard_suggestion_complete" => e.complete_bard_suggestion(d, value(f, "suggestion")?),
        "bard_suggestion_dispel" => {
            let die = f
                .get("dispel_die")
                .filter(|value| !value.trim().is_empty())
                .map(|value| value.parse().map_err(|_| "Invalid dispel-check d20"))
                .transpose()?;
            e.dispel_bard_suggestion(
                d,
                value(f, "suggestion")?,
                value(f, "dispel_casting")?,
                die,
                f.contains_key("dispel_path"),
            )
        }
        "bard_suggestion_suppression" => e.record_bard_suggestion_suppression(
            d,
            value(f, "suggestion")?,
            value(f, "suppression_source")?,
            f.contains_key("source_present"),
        ),
        "bard_suggestion_restored_sr" => e.resolve_suggestion_restored_sr(
            d,
            value(f, "suggestion")?,
            f.get("penetration")
                .filter(|value| !value.is_empty())
                .map(|value| value.parse().map_err(|_| "Invalid penetration die"))
                .transpose()?,
            f.contains_key("restored"),
        ),
        "bard_suggestion" => {
            let mut targets = BTreeMap::new();
            for (key, roll) in f {
                let Some(target) = key
                    .strip_prefix("suggest_will_")
                    .filter(|_| !roll.is_empty())
                else {
                    continue;
                };
                let penetration_roll = f
                    .get(&format!("suggest_sr_{target}"))
                    .filter(|s| !s.is_empty())
                    .map(|s| s.parse::<u32>().map_err(|_| "Invalid penetration roll"))
                    .transpose()?;
                targets.insert(
                    target.into(),
                    pcgen_core::bard::SuggestionTarget {
                        will_roll: roll.parse().map_err(|_| "Invalid Will roll")?,
                        penetration_roll,
                        understands_language: f.contains_key(&format!("suggest_language_{target}")),
                        reasonable_save_penalty: super::forms::number(
                            f,
                            &format!("suggest_penalty_{target}"),
                        )?,
                    },
                );
            }
            let lowered = targets
                .keys()
                .filter(|target| f.contains_key(&format!("suggest_lowered_{target}")))
                .cloned()
                .collect();
            let deaf_roll = f
                .get("suggest_deaf_roll")
                .filter(|value| !value.trim().is_empty())
                .map(|value| {
                    value
                        .parse()
                        .map_err(|_| "Invalid Suggestion deafness percentile")
                })
                .transpose()?;
            e.bard_suggestion_with_context(
                d,
                &pcgen_core::bard::BardSuggestionRequest {
                    instruction: value(f, "instruction")?.into(),
                    reasonable_and_not_obviously_harmful: f.contains_key("reasonable"),
                    mass: f.contains_key("mass"),
                    targets,
                },
                &lowered,
                deaf_roll,
            )
        }
        "fascinate_start" => {
            let rolls = f
                .iter()
                .filter_map(|(k, v)| {
                    k.strip_prefix("will_")
                        .filter(|_| !v.is_empty())
                        .map(|id| (id, v))
                })
                .map(|(id, v)| {
                    Ok((
                        id.to_owned(),
                        v.parse::<u32>().map_err(|_| "Invalid Will roll")?,
                    ))
                })
                .collect::<Result<BTreeMap<_, _>, String>>()?;
            let penetration_rolls = f
                .iter()
                .filter_map(|(k, v)| {
                    k.strip_prefix("fascinate_sr_")
                        .filter(|_| !v.is_empty())
                        .map(|id| (id, v))
                })
                .map(|(id, v)| {
                    Ok((
                        id.to_owned(),
                        v.parse::<u32>().map_err(|_| "Invalid penetration roll")?,
                    ))
                })
                .collect::<Result<BTreeMap<_, _>, String>>()?;
            let deaf_roll = f
                .get("fascinate_deaf_roll")
                .filter(|value| !value.trim().is_empty())
                .map(|value| {
                    value
                        .parse()
                        .map_err(|_| "Invalid Fascinate deafness percentile")
                })
                .transpose()?;
            e.start_fascinate_with_deafness(
                d,
                &pcgen_core::bard::FascinateRequest {
                    perform_skill: value(f, "perform_skill")?.into(),
                    perform_roll: super::forms::number(f, "perform_roll")?,
                    will_rolls: rolls,
                    penetration_rolls,
                    peaceful_and_mutually_visible: f.contains_key("peaceful"),
                },
                deaf_roll,
            )
        }
        "fascinate_threat" => {
            let rolls = f
                .iter()
                .filter_map(|(k, v)| {
                    k.strip_prefix("will_")
                        .filter(|_| !v.is_empty())
                        .map(|id| (id, v))
                })
                .map(|(id, v)| {
                    Ok((
                        id.to_owned(),
                        v.parse::<u32>().map_err(|_| "Invalid Will roll")?,
                    ))
                })
                .collect::<Result<BTreeMap<_, _>, String>>()?;
            e.fascinate_potential_threat(
                d,
                value(f, "perform_skill")?,
                super::forms::number(f, "perform_roll")?,
                &rolls,
            )
        }
        "fascinate_maintain" => {
            e.maintain_fascinate(d, f.contains_key("continue"), f.contains_key("threat"))
        }
        "countersong_stop" => e.stop_countersong(d),
        "countersong_retry" => {
            e.countersong_retry_effect(d, value(f, "target")?, value(f, "casting")?)
        }
        "countersong_round" => {
            let listeners = f
                .keys()
                .filter_map(|k| k.strip_prefix("listener_").map(str::to_owned))
                .collect::<Vec<_>>();
            let deaf_roll = f
                .get("countersong_deaf_roll")
                .filter(|value| !value.trim().is_empty())
                .map(|value| {
                    value
                        .parse()
                        .map_err(|_| "Invalid Countersong deafness percentile")
                })
                .transpose()?;
            e.countersong_round_with_deafness(
                d,
                value(f, "perform_skill")?,
                super::forms::number(f, "perform_roll")?,
                &listeners,
                f.contains_key("start"),
                deaf_roll,
            )
        }
        "competence_start" => {
            let deaf_roll = f
                .get("competence_deaf_roll")
                .filter(|value| !value.trim().is_empty())
                .map(|value| {
                    value
                        .parse()
                        .map_err(|_| "Invalid Inspire Competence deafness percentile")
                })
                .transpose()?;
            e.start_inspire_competence_with_deafness(
                d,
                value(f, "target")?,
                value(f, "skill")?,
                f.contains_key("mutual"),
                deaf_roll,
            )
        }
        "competence_maintain" => {
            e.maintain_inspire_competence(d, f.contains_key("continue"), f.contains_key("mutual"))
        }
        "competence_check" => {
            let p = d
                .class_play
                .bard
                .competence
                .as_ref()
                .ok_or("No competence performance")?;
            let total = e.inspired_ally_skill_total(
                d,
                &p.target,
                &p.skill,
                super::forms::number(f, "roll")?,
                value(f, "base_bonus")?
                    .parse()
                    .map_err(|_| "Invalid skill bonus")?,
                super::forms::number(f, "included")?,
            )?;
            let mut state = d.class_play.clone();
            state.revision = state.revision.checked_add(1).ok_or("Revision overflow")?;
            Ok(PlayResult {
                state,
                success: true,
                facts: vec![format!("Inspired ally skill total: {total}")],
            })
        }
        "courage_start" => {
            let listeners = f
                .keys()
                .filter_map(|k| k.strip_prefix("listener_").map(str::to_owned))
                .collect::<Vec<_>>();
            let roll = f
                .get("deaf_roll")
                .filter(|s| !s.is_empty())
                .map(|s| s.parse().map_err(|_| "Invalid percentile roll"))
                .transpose()?;
            e.start_inspire_courage(d, &listeners, roll)
        }
        "courage_stop" => e.stop_inspire_courage(d),
        "courage_listener" => {
            e.update_courage_listener(d, value(f, "target")?, f.contains_key("hearing"))
        }
        _ => Err("Unknown performance action".into()),
    }
}
