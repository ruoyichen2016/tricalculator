//! Ordinary forms for executable class abilities; the engine owns all arithmetic.
use super::{
    forms::{begin, checked, input, number, value},
    ui::escape,
};
use pcgen_core::{class_play::*, magic::*};
use pcgen_engine::{class_play::PlayResult, CharacterDraft, Engine};
use std::{collections::BTreeMap, fmt::Write};
fn actor_select(out: &mut String, d: &CharacterDraft) {
    out.push_str("<label>Target<select name=target>");
    for id in d.class_play.scene.actors.keys() {
        let _ = write!(out, "<option>{}</option>", escape(id));
    }
    out.push_str("</select></label>");
}
pub(super) fn render(out: &mut String, id: &str, d: &CharacterDraft, engine: &Engine) {
    out.push_str("<section id=\"skills-and-field\"><h2>Skills, movement &amp; field subsystems</h2><p>Resolve skill interactions, movement, tracking, companions and ongoing field effects.</p>");
    super::social_forms::render(out, id, d);
    if d.level_in_class("Bard") > 0 {
        let spent = d
            .class_play
            .scene
            .resources
            .daily
            .get("bardic_music")
            .copied()
            .unwrap_or(0);
        let _ = write!(
            out,
            "<p>Bardic music daily uses spent: {spent}/{}.</p>",
            engine.bardic_music_daily_limit(d)
        );
    }
    super::bard_forms::render(out, id, d);
    super::monk_forms::render(out, id, d, engine);
    super::druid_forms::render(out, id, d, engine);
    super::tracking_forms::render(out, id, d, engine);
    super::ardent_forms::render(out, id, engine, d);
    super::rogue_forms::render(out, id, d);
    super::paladin_forms::render(out, id, d, engine);
    super::favored_enemy_forms::render(out, id, d);
    out.push_str("</section>");
    super::necromancy_forms::render(out, id, d, engine);
    super::combat_forms::render(out, id, d, engine);
    out.push_str("<section id=\"tactical-actions\"><h2>Tactical actions</h2><p>Melee attacks, positioning, mounted combat and channeling.</p>");
    super::tactical_forms::render(out, id, d, engine);
    super::knight_defense_forms::render(out, id, d, engine);
    super::mounted_forms::render(out, id, d);
    out.push_str("</section>");
    out.push_str("<section id=class-abilities><h2>Resolve class abilities</h2><p>Actions update encounter HP and saved resources together. Area abilities include every eligible actor in range; enter all required saves before submitting.</p>");
    if d.level_in_class("Dragon Shaman") >= 14 {
        out.push_str("<details><summary>Commune with Dragon Spirit</summary><p>Ten minutes of uninterrupted casting; seven-day recovery. No material, focus or XP cost. Answers depend on the spirit's knowledge and GM adjudication. Pausing, discussing answers or other activity ends questioning.</p>");
        begin(out, id, d.class_play.revision, "dragon_commune_begin");
        out.push_str("<button>Begin commune</button></form>");
        if let Some(session) = &d.class_play.draconic.dragon_commune {
            let _=write!(out,"<p>Continuous casting maintained through time {}. Continue at each six-second boundary until the ten-minute casting interval is covered.</p>",session.casting_maintained_until);
            if !session.ended && session.casting_maintained_until < session.ready_at {
                begin(out, id, d.class_play.revision, "dragon_commune_maintain");
                out.push_str("<button>Maintain one full-round casting action</button></form>");
            }
            let _ = write!(
                out,
                "<p>Ready at {}; expires at {}; {} / {} questions recorded; ended: {}.</p>",
                session.ready_at,
                session.expires,
                session.answers.len(),
                session.question_limit,
                session.ended
            );
            if let Some(reason) = &session.end_reason {
                let _ = write!(out, "<p>Ending reason: {}</p>", escape(reason));
            }
            if !session.ended {
                begin(out, id, d.class_play.revision, "dragon_commune_end");
                input(
                    out,
                    "Interruption, pause, discussion or voluntary ending reason",
                    "end_reason",
                    "",
                    "text",
                );
                out.push_str("<button>End commune</button></form>");
            }
            for entry in &session.answers {
                let _ = write!(
                    out,
                    "<p>{} — {} (source: {})</p>",
                    escape(&entry.question),
                    escape(&entry.answer),
                    escape(&entry.source)
                );
            }
            for event in &session.distractions {
                let _ = write!(
                    out,
                    "<p>Distraction {}: {} vs DC {}; passed {}.</p>",
                    escape(&event.source),
                    event.total,
                    event.difficulty,
                    event.passed
                );
            }
            if !session.ended && d.class_play.scene.encounter.seconds < session.ready_at {
                begin(out, id, d.class_play.revision, "dragon_commune_distraction");
                out.push_str("<label>Casting distraction<select name=distraction_kind><option value=vigorous>Vigorous motion</option><option value=violent>Violent motion</option><option value=rain>Wind with rain or sleet</option><option value=debris>Wind with hail, dust or debris</option><option value=grapple>Grappling or pinned</option><option value=entangled>Entangled</option><option value=spell>Noninjury distracting spell</option></select></label><p>Magically caused weather uses the distracting spell's save DC. Record a separate event for each required check.</p>");
                input(
                    out,
                    "Unique distraction event source",
                    "distraction_source",
                    "",
                    "text",
                );
                input(
                    out,
                    "Distracting spell save DC (spell only)",
                    "distraction_dc",
                    "0",
                    "number",
                );
                input(out, "Concentration d20", "distraction_die", "", "number");
                out.push_str("<button>Resolve distraction</button></form>");
            }
            for (index, injury) in session.injuries.iter().enumerate() {
                let _ = write!(
                    out,
                    "<p>Casting injury {index}: damage {}, continuous {}, result {:?}.</p>",
                    injury.damage, injury.continuous, injury.passed
                );
                if !session.ended && injury.passed.is_none() {
                    begin(out, id, d.class_play.revision, "dragon_commune_injury");
                    let _ = write!(out, "<input type=hidden name=injury_index value={index}>");
                    input(out, "Concentration d20", "injury_die", "", "number");
                    out.push_str("<button>Resolve casting injury</button></form>");
                }
            }
            begin(out, id, d.class_play.revision, "dragon_commune_answer");
            input(out, "Yes/no question", "question", "", "text");
            input(
                out,
                "Adjudicated answer (at most five words)",
                "answer",
                "",
                "text",
            );
            input(
                out,
                "Answer source / GM ruling",
                "answer_source",
                "",
                "text",
            );
            checked(
                out,
                "Casting and questioning remained uninterrupted",
                "uninterrupted",
                false,
            );
            out.push_str("<button>Record answer</button></form>");
        }
        out.push_str("</details>");
    }
    if d.level_in_class("Dragon Shaman") >= 19 {
        match engine.dragon_shaman_flight(d) {
            Ok(flight) => {
                let _=write!(out,"<p>Draconic Wings: {} feet, good maneuverability. Heavy or overloaded load prevents winged flight: {}. Other flight sources, aerial routes and existing-wing replacement are resolved separately.</p>",flight.speed_feet,flight.heavy_load_prevents_flight);
            }
            Err(error) => {
                let _ = write!(out, "<p>Draconic Wings: {}</p>", escape(&error));
            }
        }
    }
    if d.level_in_class("Dragon Shaman") >= 6 {
        out.push_str("<details><summary>Touch of Vitality: combined healing and condition removal</summary><p>One standard action spends healing points and cure costs from the same daily pool. Condition and ability damage removal require level 11. Each actual ability damage point restored costs 5 points, or 10 for a living construct. Living constructs receive half the allocated HP healing, rounded down. Permanent drain cannot be restored. Poison removal closes existing exposure stages; disease removal preserves recorded special cure restrictions. Prior damage and drain need separate recovery. Each current negative level removed costs 20 points; permanent experience-level loss cannot be restored. Removal uses stored energy-drain records before timed levels.</p>");
        begin(out, id, d.class_play.revision, "dragon_vitality");
        actor_select(out, d);
        input(
            out,
            "Pool points allocated to HP healing",
            "healing",
            "0",
            "number",
        );
        if d.level_in_class("Dragon Shaman") >= 11 {
            input(
                out,
                "Current negative levels to remove",
                "remove_negative_levels",
                "0",
                "number",
            );
            out.push_str("<p>For explicit source selection, select records below; their count replaces the count field. Select records belonging to the chosen recipient only.</p>");
            for (index, level) in d
                .class_play
                .divine
                .necromancy
                .negative_levels
                .iter()
                .enumerate()
            {
                checked(
                    out,
                    &format!(
                        "Energy drain {index}: {} (save due {})",
                        level.target, level.due
                    ),
                    &format!("vitality_drain_{index}"),
                    false,
                );
            }
            for (index, level) in d
                .class_play
                .divine
                .necromancy
                .timed_negative_levels
                .iter()
                .enumerate()
                .filter(|(_, level)| level.expires > d.class_play.scene.encounter.seconds)
            {
                checked(
                    out,
                    &format!(
                        "Timed level {index}: {} / {} (expires {})",
                        level.target, level.source, level.expires
                    ),
                    &format!("vitality_timed_{index}"),
                    false,
                );
            }
            for ability in ["STR", "DEX", "CON", "INT", "WIS", "CHA"] {
                input(
                    out,
                    &format!("{ability} damage points to restore"),
                    &format!("restore_{ability}"),
                    "0",
                    "number",
                );
            }
            for (condition, cost) in [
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
            ] {
                checked(
                    out,
                    &format!("Remove {condition} ({cost} points)"),
                    &format!("cure_{condition}"),
                    false,
                );
            }
            out.push_str("<p>Remove poisoned also ends temporary conditions linked to actual poison exposures, including poison-induced unconsciousness after both saves are resolved. It preserves existing instantaneous damage and independent unconsciousness. This cure grants no protection against future poison exposures.</p>");
        }
        out.push_str("<button>Apply Touch of Vitality</button></form></details>");
    }
    if d.level_in_class("Bard") > 0 {
        out.push_str("<details><summary>Bardic knowledge</summary><p>Roll a d20; taking 10 or 20 is unavailable. The GM sets the difficulty and supplies the lore. Success does not identify a magic item's powers.</p>");
        begin(out, id, d.class_play.revision, "bardic_knowledge");
        input(
            out,
            "Unique actual lore-check event ID",
            "event",
            "",
            "text",
        );
        input(out, "Actual lore question", "question", "", "text");
        input(
            out,
            "GM difficulty and applicable insight source",
            "source",
            "",
            "text",
        );
        input(out, "D20 roll", "die", "", "number");
        input(
            out,
            "Difficulty (usual values: 10, 20, 25, 30)",
            "difficulty",
            "20",
            "number",
        );
        input(
            out,
            "Other applicable insight bonus (does not stack with Obscure Lore)",
            "insight",
            "0",
            "number",
        );
        out.push_str("<label>Optional Fate granted ability (daily use and actual focus)<select name=fate_mantle_class><option value=\"\">Do not expend</option><option value=Ardent>Ardent Fate mantle</option><option value=\"Divine Mind\">Divine Mind Fate mantle</option></select></label><p>Choose granted Fate before this actual roll and include the choice in the source. Requires the actual current campaign day. This is separate from declaring the Fate aura below.</p>");
        out.push_str("<p>For a selected Fate aura die, first declare Bardic Knowledge using this exact event ID and the same other insight bonus. Obscure Lore is derived separately; insight bonuses do not stack.</p><button>Resolve actual knowledge check</button></form>");
        for (event, check) in &d.class_play.bard.bardic_knowledge_events {
            if check.fate_mantle_increase > 0 {
                out.push_str(&format!("<p>Event {}: Fate granted-ability increase +{}; final total below includes it.</p>",escape(event),check.fate_mantle_increase));
            }
            out.push_str(&format!("<p>{}: {} — total {} vs DC {}, passed {}, competing insight +{}, Fate increase +{}, second {}. {}</p>",escape(event),escape(&check.question),check.total,check.difficulty,check.passed,check.competing_insight,check.fate_increase,check.seconds,escape(&check.source)));
        }
        out.push_str("</details>");
    }
    for (target, a) in &d.class_play.scene.actors {
        let _ = write!(
            out,
            "<details><summary>{} · combat facts</summary>",
            escape(target)
        );
        begin(out, id, d.class_play.revision, "combat_facts");
        let _ = write!(
            out,
            "<input type=hidden name=target value=\"{}\">",
            escape(target)
        );
        let c = d.class_play.scene.encounter.combat.get(target);
        checked(
            out,
            "Immune to fear / mind-affecting fear",
            "fear_immune",
            c.is_some_and(|c| c.fear_immune),
        );
        for (label, name, n) in [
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
        ] {
            input(
                out,
                label,
                name,
                &n.map(|n| n.to_string()).unwrap_or_default(),
                "number",
            );
        }
        let _ = a;
        out.push_str("<button>Save combat facts</button></form></details>");
    }
    match engine.class_feature_values(d) {
        Ok(features) => {
            for f in features {
                let Some(rule) = f.resolution else { continue };
                if rule == FeatureResolution::QuickCast {
                    continue;
                }
                let _ = write!(
                    out,
                    "<details><summary>{} · {}</summary>",
                    escape(&f.class_id),
                    escape(&f.name)
                );
                if let Some(classification) = &f.classification {
                    let _ = write!(
                        out,
                        "<p>{}. Classification source: {}</p>",
                        classification.kind.label(),
                        escape(&classification.source)
                    );
                } else {
                    out.push_str("<p>Ability classification has not yet been transcribed; effect similarity does not establish a category.</p>");
                }
                begin(out, id, d.class_play.revision, "resolve_feature");
                let _=write!(out,"<input type=hidden name=class value=\"{}\"><input type=hidden name=feature value=\"{}\">",escape(&f.class_id),escape(&f.name));
                match rule {
                    FeatureResolution::KnightChallenge { mode } => {
                        if mode == pcgen_core::tactics::ChallengeMode::Daunting {
                            out.push_str("<p>The book leaves this challenge's duration unspecified. Enter your table's ruling.</p>");
                            input(out, "Duration (rounds)", "duration_rounds", "", "number");
                            input(out, "Ruling reason", "duration_reason", "", "text");
                        }
                        if mode == pcgen_core::tactics::ChallengeMode::Fighting {
                            actor_select(out, d);
                        } else {
                            for (i, target) in d.class_play.scene.actors.keys().enumerate() {
                                let _ = write!(
                                    out,
                                    "<input type=hidden name=target_{i} value=\"{}\">",
                                    escape(target)
                                );
                                input(
                                    out,
                                    &format!("{target}: Will d20 (if eligible)"),
                                    &format!("save_{i}"),
                                    "",
                                    "number",
                                );
                            }
                        }
                    }
                    FeatureResolution::BreathWeapon => {
                        out.push_str("<label>Direction<select name=target><option value=east>East</option><option value=west>West</option><option value=north>North</option><option value=south>South</option></select></label>");
                        input(
                            out,
                            "Shared breath damage roll",
                            "damage_roll",
                            "",
                            "number",
                        );
                        input(out, "Recharge d4", "opposed_roll", "", "number");
                        for (i, target) in d.class_play.scene.actors.keys().enumerate() {
                            let _ = write!(
                                out,
                                "<input type=hidden name=target_{i} value=\"{}\">",
                                escape(target)
                            );
                            input(
                                out,
                                &format!("{target}: Reflex d20 (if in area)"),
                                &format!("save_{i}"),
                                "",
                                "number",
                            );
                            input(
                                out,
                                &format!("{target}: massive-damage Fortitude d20 (if needed)"),
                                &format!("massive_{i}"),
                                "",
                                "number",
                            );
                        }
                    }
                    FeatureResolution::QuickCast => unreachable!(),
                    FeatureResolution::Vitality {
                        touch,
                        radius_feet,
                        dice_sides,
                        points,
                        self_only,
                        ..
                    } => {
                        if radius_feet.is_none() {
                            if self_only {
                                out.push_str("<input type=hidden name=target value=self>");
                            } else {
                                actor_select(out, d);
                            }
                        }
                        if touch {
                            super::necromancy_forms::touch_inputs(out, d);
                            input(
                                out,
                                "Melee touch attack d20 (only for damaging touches)",
                                "roll",
                                "",
                                "number",
                            );
                        }
                        if dice_sides.is_some() {
                            input(
                                out,
                                "Damage roll (one total for an area)",
                                "damage_roll",
                                "",
                                "number",
                            );
                        }
                        if points {
                            input(out, "Points to spend", "amount", "1", "number");
                        }
                        if radius_feet.is_some() {
                            out.push_str("<p>Living targets make the listed save; undead are healed by negative energy.</p>");
                        }
                        for (i, target) in d.class_play.scene.actors.keys().enumerate() {
                            let _ = write!(
                                out,
                                "<input type=hidden name=target_{i} value=\"{}\">",
                                escape(target)
                            );
                            input(
                                out,
                                &format!("{target}: save d20 (if required)"),
                                &format!("save_{i}"),
                                "",
                                "number",
                            );
                            input(
                                out,
                                &format!("{target}: massive damage Fortitude d20 (if required)"),
                                &format!("massive_{i}"),
                                "",
                                "number",
                            );
                        }
                    }
                    FeatureResolution::FearAura { .. } => {
                        for (i, target) in d.class_play.scene.actors.keys().enumerate() {
                            let _ = write!(
                                out,
                                "<input type=hidden name=target_{i} value=\"{}\">",
                                escape(target)
                            );
                            input(
                                out,
                                &format!("{target}: Will save d20"),
                                &format!("save_{i}"),
                                "",
                                "number",
                            );
                        }
                    }
                    FeatureResolution::SurpriseFeint => {
                        actor_select(out, d);
                        input(
                            out,
                            "Feint action: standard, move or swift (blank uses fastest granted)",
                            "feint_action",
                            "",
                            "text",
                        );
                        input(out, "Your Bluff d20", "roll", "", "number");
                        input(
                            out,
                            "Opponent Sense Motive d20",
                            "opposed_roll",
                            "",
                            "number",
                        );
                    }
                    FeatureResolution::Rage => {
                        out.push_str("<p>Start during your own action. Actual HP increases with Constitution and is removed when rage ends. One rage per encounter; spellcasting and spell-trigger items are blocked while raging.</p>");
                        checked(
                            out,
                            "It is currently my own action in initiative",
                            "during_own_action",
                            false,
                        );
                    }
                }
                out.push_str("<button>Resolve &amp; apply ability</button></form></details>");
            }
        }
        Err(e) => {
            let _ = write!(out, "<p class=error>{}</p>", escape(&e));
        }
    }
    for c in &d.class_play.scene.encounter.conditions {
        let _ = write!(
            out,
            "<p><strong>{}</strong>: {} ({})</p>",
            escape(&c.target),
            escape(&c.name),
            escape(&c.source)
        );
    }
    for (target, until) in &d.class_play.scene.encounter.feints {
        let _ = write!(
            out,
            "<p>{}: Surprise Casting until ability clock {until}; remain in melee.</p>",
            escape(target)
        );
    }
    if let Some(r) = &d.class_play.scene.encounter.rage {
        let _ = write!(
            out,
            "<p>Raging: {} seconds remain.</p>",
            r.remaining_seconds
        );
        begin(out, id, d.class_play.revision, "end_rage");
        out.push_str("<button>End rage</button></form>");
    }
    if d.class_play.scene.encounter.fatigued {
        out.push_str("<p>Fatigued: STR -2, DEX -2; cannot run or charge.</p>");
    }
    out.push_str("<details><summary>Encounter clock &amp; fatigue reset</summary>");
    begin(out, id, d.class_play.revision, "ability_time");
    input(
        out,
        "Elapsed ability time (seconds)",
        "seconds",
        "6",
        "number",
    );
    out.push_str("<button>Advance ability time</button></form>");
    begin(out, id, d.class_play.revision, "end_ability_encounter");
    out.push_str(
        "<button>End encounter &amp; clear encounter fatigue</button></form></details></section>",
    );
}
fn optional<T: std::str::FromStr>(
    f: &BTreeMap<String, String>,
    key: &str,
) -> Result<Option<T>, String> {
    f.get(key)
        .filter(|v| !v.trim().is_empty())
        .map(|v| v.parse().map_err(|_| format!("Invalid {key}")))
        .transpose()
}
pub(super) fn execute(
    e: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> Result<PlayResult, String> {
    match value(f, "op")? {
        "bardic_knowledge" => e.resolve_bardic_knowledge_with_fate_mantle(
            d,
            value(f, "event")?,
            value(f, "question")?,
            &pcgen_engine::bard::BardicKnowledgeRequest {
                die: number(f, "die")?,
                difficulty: number(f, "difficulty")?,
            },
            f.get("insight")
                .filter(|value| !value.is_empty())
                .map(|value| value.parse::<i32>().map_err(|_| "Invalid insight bonus"))
                .transpose()?
                .unwrap_or(0),
            value(f, "source")?,
            f.get("fate_mantle_class")
                .map(|value| value.trim())
                .filter(|value| !value.is_empty()),
        ),
        "combat_facts" => e.save_combat_facts(
            d,
            value(f, "target")?,
            CombatFacts {
                fear_immune: f.contains_key("fear_immune"),
                touch_ac: value(f, "touch_ac")?
                    .parse()
                    .map_err(|_| "Invalid touch AC")?,
                hit_dice: number(f, "hit_dice")?,
                intelligence: number(f, "intelligence")?,
                sense_motive: value(f, "sense_motive")?
                    .parse()
                    .map_err(|_| "Invalid Sense Motive")?,
                base_attack_bonus: value(f, "base_attack_bonus")?
                    .parse()
                    .map_err(|_| "Invalid BAB")?,
            },
        ),
        "dragon_commune_begin" => e.begin_dragon_commune(d),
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
                _ => return Err("Unknown commune distraction kind".into()),
            };
            e.check_dragon_commune_distraction(
                d,
                kind,
                value(f, "distraction_source")?,
                number(f, "distraction_die")?,
            )
        }
        "dragon_commune_maintain" => e.maintain_dragon_commune_casting(d),
        "dragon_commune_injury" => e.resolve_dragon_commune_injury(
            d,
            usize::try_from(number(f, "injury_index")?).map_err(|_| "Invalid injury index")?,
            number(f, "injury_die")?,
        ),
        "dragon_commune_end" => e.end_dragon_commune(d, value(f, "end_reason")?),
        "dragon_commune_answer" => e.answer_dragon_commune(
            d,
            value(f, "question")?,
            value(f, "answer")?,
            value(f, "answer_source")?,
            f.contains_key("uninterrupted"),
        ),
        "dragon_vitality" => {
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
            let indices = |prefix: &str| -> Result<Vec<usize>, String> {
                f.keys()
                    .filter_map(|key| key.strip_prefix(prefix))
                    .map(|index| {
                        index
                            .parse()
                            .map_err(|_| "Invalid negative-level record index".into())
                    })
                    .collect()
            };
            let drain = indices("vitality_drain_")?;
            let timed = indices("vitality_timed_")?;
            if drain.is_empty() && timed.is_empty() {
                e.touch_dragon_vitality_cures(
                    d,
                    value(f, "target")?,
                    number(f, "healing")?,
                    &conditions,
                    &recovery,
                    levels,
                )
            } else {
                let count = u32::try_from(drain.len() + timed.len())
                    .map_err(|_| "Too many selected negative levels")?;
                e.touch_dragon_vitality_selected(
                    d,
                    value(f, "target")?,
                    number(f, "healing")?,
                    &conditions,
                    &recovery,
                    count,
                    Some((&drain, &timed)),
                )
            }
        }
        "resolve_feature" => {
            let mut r = FeatureRequest {
                during_own_action: f.contains_key("during_own_action"),
                duration_ruling: optional(f, "duration_rounds")?.map(|rounds| {
                    FeatureDurationRuling {
                        rounds,
                        reason: f.get("duration_reason").cloned().unwrap_or_default(),
                    }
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
            e.resolve_class_feature_with_feint_action(
                d,
                &r,
                f.get("feint_action")
                    .filter(|value| !value.trim().is_empty())
                    .map(|value| value.trim()),
            )
        }
        "end_rage" => e.end_rage(d),
        "ability_time" => e.advance_ability_time(d, number(f, "seconds")?),
        "end_ability_encounter" => e.end_ability_encounter(d),
        _ => Err("Unknown class ability operation".into()),
    }
}
