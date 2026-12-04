//! Complete Psionic Ardent: chronological, immutable acquisition choices.
use super::forms::{begin, checked, input, number, value};
use super::ui::escape;
use pcgen_core::ardent::{power_acquisition_level, ArdentHistoricalLearning, MANTLE_LEVELS};
use pcgen_engine::{CharacterDraft, Engine};
use std::collections::{BTreeMap, BTreeSet};

fn select(out: &mut String, label: &str, name: &str, options: impl IntoIterator<Item = String>) {
    out.push_str(&format!(
        "<label>{}<select name=\"{}\">",
        escape(label),
        escape(name)
    ));
    for option in options {
        out.push_str(&format!(
            "<option value=\"{}\">{}</option>",
            escape(&option),
            escape(&option)
        ));
    }
    out.push_str("</select></label>");
}

pub(super) fn render(out: &mut String, id: &str, engine: &Engine, d: &CharacterDraft) {
    let class_level = d.level_in_class("Ardent");
    if class_level == 0 && d.ardent_learning.is_empty() {
        return;
    }
    let open = d.ardent_learning.last_key_value().map(|(level, _)| *level);
    let next_level = open.map_or(1, |level| level + 1);
    let primary = engine
        .ardent_primary_mantles(d)
        .ok()
        .map(|values| values.into_iter().collect::<BTreeSet<_>>());
    let counts =
        d.ardent_powers
            .values()
            .fold(BTreeMap::<String, u32>::new(), |mut counts, power| {
                *counts.entry(power.mantle.clone()).or_default() += 1;
                counts
            });
    if class_level > 0 && d.level_in_class("Divine Mind") == 0 {
        let acquired = |name: &str| {
            d.ardent_mantles.values().any(|record| {
                record.mantle == name && record.acquisition_class_level <= class_level
            })
        };
        if acquired("Time") {
            out.push_str("<details><summary>Time mantle: delay actual incoming weapon damage</summary><p>Once per day, spend an immediate action and actual psionic focus. This supported path binds a current direct weapon hit on living self before damage, with no temporary HP or Shield Ally split at impact. Resolve original damage before advancing to its one-round deadline.</p>");
            begin(out, id, d.class_play.revision, "time_mantle_delay_weapon");
            input(
                out,
                "Current direct incoming weapon hit ID on self",
                "hit",
                "",
                "text",
            );
            input(
                out,
                "Actual unsuppressed damaging trigger source",
                "source",
                "",
                "text",
            );
            checked(
                out,
                "Actual unsuppressed Time mantle and damaging trigger are established",
                "actual_context",
                false,
            );
            out.push_str(
                "<button>Spend focus and immediate action to delay damage</button></form>",
            );
            for (hit, record) in &d.class_play.psionics.time_mantle_damage {
                out.push_str(&format!(
                    "<p>{}: activated {}, due {}, frozen damage {:?}, settled {:?}. {}</p>",
                    escape(hit),
                    record.activated,
                    record.due,
                    record.damage,
                    record.resolved,
                    escape(&record.source)
                ));
                for source in &record.mantle_sources {
                    out.push_str(&format!(
                        "<p>Time mantle source {}: {}</p>",
                        escape(&source.class_id),
                        escape(&source.acquisition_source)
                    ));
                }
                if record.damage.is_some()
                    && record.resolved.is_none()
                    && record.due <= d.class_play.scene.encounter.seconds
                {
                    begin(out, id, d.class_play.revision, "time_mantle_damage_resolve");
                    out.push_str(&format!(
                        "<input type=hidden name=hit value=\"{}\">",
                        escape(hit)
                    ));
                    out.push_str("<button>Apply due original damage once</button></form>");
                }
            }
            out.push_str("<p>Later immunity does not cancel original damage. The fixed damage is not mitigated a second time. Spell/energy packets, temporary HP at original impact and additional body regimes require further support.</p></details>");
        }
        if acquired("Knowledge") {
            out.push_str("<details><summary>Knowledge mantle: actual lore check</summary><p>Focused Knowledge permits checks as if trained. Spending focus supplies +5 on this one check and removes focused training; the existing native consumer requires actual ranks for a DC above 10 after expenditure. This operation does not grant lore answers or a retry.</p>");
            begin(out, id, d.class_play.revision, "divine_mind_knowledge");
            for (name, value) in [
                ("actor", "self"),
                ("actual_ranks", "0"),
                ("modifier", "0"),
                ("included_aura", "0"),
            ] {
                out.push_str(&format!(
                    "<input type=hidden name={name} value=\"{value}\">"
                ));
            }
            for (label, key, default, kind) in [
                (
                    "Stable actual lore-question identity",
                    "question",
                    "",
                    "text",
                ),
                ("Native Knowledge subskill", "skill", "", "text"),
                ("Actual d20", "die", "", "number"),
                ("Actual question difficulty", "dc", "10", "number"),
                (
                    "Question, difficulty and actual circumstances source",
                    "source",
                    "",
                    "text",
                ),
            ] {
                input(out, label, key, default, kind);
            }
            checked(
                out,
                "Spend actual Knowledge mantle focus for +5",
                "spend_knowledge_focus",
                false,
            );
            checked(
                out,
                "Actual question and check circumstances are established",
                "actual_context",
                false,
            );
            super::fate_granted_forms::knowledge_choice(out);
            out.push_str("<button>Resolve native Knowledge check</button></form>");
            for result in d
                .class_play
                .psionics
                .divine_mind_knowledge_checks
                .values()
                .filter(|result| result.actor == "self")
            {
                if result.fate_mantle_bonus > 0 {
                    out.push_str(&format!(
                        "<p>Fate granted-ability increase +{} is included in the final total.</p>",
                        result.fate_mantle_bonus
                    ));
                }
                out.push_str(&format!(
                    "<p>{}: {}, total {} vs DC {}, passed {}; focus bonus {}. {}</p>",
                    escape(&result.question),
                    escape(&result.skill),
                    result.total,
                    result.dc,
                    result.passed,
                    result.focus_bonus,
                    escape(&result.source)
                ));
                for source in &result.mantle_sources {
                    out.push_str(&format!(
                        "<p>Knowledge mantle source {}: {}</p>",
                        escape(&source.class_id),
                        escape(&source.acquisition_source)
                    ));
                }
            }
            out.push_str("</details>");
        }
        if acquired("Energy") {
            out.push_str("<details><summary>Energy mantle: temporary resistance</summary><p>Spend a standard action and actual psionic focus for resistance 5, increasing to 10 at Ardent 10. Duration is 3 + current Wisdom modifier rounds. Resistance does not require regaining focus and does not add to another resistance of the same type.</p>");
            begin(out, id, d.class_play.revision, "energy_mantle_resistance");
            out.push_str("<input type=hidden name=energy_class value=Ardent><label>Energy type<select name=energy_type><option value=acid>Acid</option><option value=cold>Cold</option><option value=electricity>Electricity</option><option value=fire>Fire</option><option value=sonic>Sonic</option></select></label>");
            input(
                out,
                "Actual activation circumstances and source",
                "source",
                "",
                "text",
            );
            checked(
                out,
                "Actual standard action and native focus are available",
                "actual_action",
                false,
            );
            out.push_str("<button>Activate sourced Ardent energy resistance</button></form>");
            for effect in &d.class_play.psionics.energy_mantle_resistance {
                out.push_str(&format!(
                    "<p>{:?} resistance {}, {} through {}. {}</p>",
                    effect.energy,
                    effect.amount,
                    effect.started,
                    effect.expires,
                    escape(&effect.source)
                ));
                if let Some(source) = &effect.acquisition {
                    out.push_str(&format!(
                        "<p>Source {} {}, Wisdom {}, mantle acquisition: {}</p>",
                        escape(&source.class_id),
                        source.class_level,
                        source.wisdom,
                        escape(&source.mantle_source)
                    ));
                }
            }
            out.push_str("</details>");
        }
        if acquired("Light and Darkness") {
            out.push_str(
                "<details><summary>Light and Darkness mantle: fixed sense choice</summary>",
            );
            if let Some(record) = &d.class_play.psionics.ardent_sense {
                out.push_str(&format!("<p>Choice {:?}; acquisition baseline low-light multiplier {}, darkvision {} feet; mantle slot {}, Ardent {}, character level {}. Mantle: {}. Choice: {}</p>",record.sense.choice,record.sense.low_light_multiplier,record.sense.darkvision_feet,record.mantle_slot,record.acquisition_class_level,record.sense.character_level,escape(&record.mantle_source),escape(&record.sense.source)));
            } else {
                begin(out, id, d.class_play.revision, "ardent_sense");
                out.push_str("<label>Acquisition choice<select name=sense_choice><option value=low_light_vision>Low-light vision</option><option value=darkvision>Darkvision 60 feet</option><option value=double_low_light_vision>Double existing low-light range (requires both senses)</option><option value=extend_darkvision>Extend existing darkvision 30 feet (requires both senses)</option></select></label>");
                input(
                    out,
                    "Actual live acquisition choice and source",
                    "source",
                    "",
                    "text",
                );
                out.push_str("<p>Choose once when actually acquiring the mantle. Historical choices and repeated grants from another class require their own acquisition history.</p><button>Record Ardent sense choice</button></form>");
            }
            begin(
                out,
                id,
                d.class_play.revision,
                "divine_mind_sense_visibility",
            );
            for (label, key, default, kind) in [
                ("Observed registered target", "target", "", "text"),
                (
                    "Registered radial light source (blank for none)",
                    "light_source",
                    "",
                    "text",
                ),
                ("Ordinary bright radius, feet", "bright", "0", "number"),
                (
                    "Ordinary shadowy outer radius, feet",
                    "shadowy",
                    "0",
                    "number",
                ),
                (
                    "Actual lighting, source path and visibility circumstances",
                    "source",
                    "",
                    "text",
                ),
            ] {
                input(out, label, key, default, kind);
            }
            checked(out, "Target is invisible", "invisible", false);
            checked(
                out,
                "Target is otherwise visible; hiding and obstructions are resolved",
                "otherwise_visible",
                false,
            );
            out.push_str("<p>Ordinary radial illumination only. Magical darkness and special light effects require their own rules. This observation does not set attack concealment.</p><button>Resolve actual mantle vision observation</button></form></details>");
        }
        if acquired("Freedom") {
            out.push_str("<details><summary>Freedom mantle: opposed grapple checks</summary><p>Choose the actual grapple or Escape Artist check below. The source is the acquired Ardent Freedom mantle. Complete external modifiers and physical circumstances remain sourced scene facts. The general Escape Artist escape form resolves escaping the entire grapple.</p>");
            for escape_artist in [false, true] {
                begin(out, id, d.class_play.revision, "physical_power_check");
                for (name, value) in [
                    ("actor", "self"),
                    ("freedom_class", "Ardent"),
                    ("resist_or_escape", "on"),
                    ("included_aura", "0"),
                    ("included_earth", "0"),
                    ("strength", "10"),
                    ("opposing_strength", "10"),
                ] {
                    out.push_str(&format!(
                        "<input type=hidden name={name} value=\"{value}\">"
                    ));
                }
                if escape_artist {
                    out.push_str("<input type=hidden name=escape_artist value=on><p>Escape Artist against the opponent's grapple check.</p>");
                } else {
                    out.push_str("<input type=hidden name=grapple value=on><p>Grapple check resisting or escaping a grapple.</p>");
                }
                for (label, key, default) in [
                    ("Unique actual check event", "event", ""),
                    ("Registered opponent actor ID", "opponent", ""),
                    ("Actual d20", "die", ""),
                    ("Opponent d20", "opposed_die", ""),
                    (
                        "Complete own modifier (ignored for native pin escape)",
                        "modifier",
                        "0",
                    ),
                    (
                        "Complete opponent grapple modifier",
                        "opposing_modifier",
                        "0",
                    ),
                    (
                        "Freedom aura already included, if supplied by an external emitter",
                        "included_freedom",
                        "0",
                    ),
                    (
                        "Actual check, modifiers and physical circumstances source",
                        "source",
                        "",
                    ),
                ] {
                    input(
                        out,
                        label,
                        key,
                        default,
                        if [
                            "die",
                            "opposed_die",
                            "modifier",
                            "opposing_modifier",
                            "included_freedom",
                        ]
                        .contains(&key)
                        {
                            "number"
                        } else {
                            "text"
                        },
                    );
                }
                out.push_str("<input type=hidden name=spend_freedom_focus value=on><p>This Freedom use spends actual psionic focus for the Ardent manifester-level bonus on an executed success or failure.</p>");
                if escape_artist {
                    checked(out,"Execute native pin escape: spend a standard action; success leaves self grappling","execute_pin_escape",false);
                }
                checked(
                    out,
                    "Actual check prerequisites and circumstances are resolved",
                    "actual_context",
                    false,
                );
                out.push_str("<button>Resolve this actual check</button></form>");
            }
            for (event, result) in &d.class_play.psionics.physical_power_checks {
                if let Some(source) = &result.freedom_source {
                    out.push_str(&format!("<p>{}: {} ML {}, total {} vs {}, passed {}. Acquisition: {}. Check: {}</p>",escape(event),escape(&source.class_id),source.manifester_level,result.total,result.opposed,result.passed,escape(&source.acquisition_source),escape(&result.request.source)));
                }
            }
            out.push_str("</details>");
        }
        if acquired("Physical Power") {
            out.push_str("<details><summary>Physical Power granted ability</summary>");
            begin(out, id, d.class_play.revision, "physical_power_mantle");
            out.push_str("<label>Ability<select name=physical_ability><option value=strength>Strength</option><option value=dexterity>Dexterity</option><option value=constitution>Constitution</option></select></label>");
            input(
                out,
                "Actual free-action circumstances",
                "source",
                "",
                "text",
            );
            checked(
                out,
                "Actual own-turn free action and psionic focus are available",
                "actual_action",
                false,
            );
            out.push_str("<button>Spend focus for one-round +2 ability bonus</button></form>");
            for effect in &d.class_play.psionics.physical_power_boosts {
                out.push_str(&format!("<p>{} +2: {} through {}, before own turn {}; ended {:?}; actual HP contribution {}. {}</p>",effect.ability.key(),effect.started,effect.expires,effect.expires_before_turn,effect.ended,effect.hp_bonus,escape(&effect.source)));
            }
            out.push_str("</details>");
        }
        if acquired("Communication") {
            out.push_str("<details><summary>Communication mantle: rushed Diplomacy</summary>");
            begin(
                out,
                id,
                d.class_play.revision,
                "communication_rushed_diplomacy",
            );
            for (label, key, default, kind) in [
                ("Unique interaction ID", "event", "", "text"),
                ("Registered interlocutor actor ID", "target", "", "text"),
                ("Diplomacy d20", "die", "", "number"),
                (
                    "Interlocutor languages, comma-separated",
                    "target_languages",
                    "",
                    "text",
                ),
                (
                    "Actual conversation and renewed-attempt permission source",
                    "source",
                    "",
                    "text",
                ),
            ] {
                input(out, label, key, default, kind);
            }
            out.push_str("<label>Initial attitude<select name=initial><option value=hostile>Hostile</option><option value=unfriendly>Unfriendly</option><option value=indifferent>Indifferent</option><option value=friendly>Friendly</option><option value=helpful>Helpful</option></select></label>");
            checked(
                out,
                "Both participants can actually hear this conversation",
                "audible",
                false,
            );
            checked(
                out,
                "The real interaction and any repeat-attempt permission are established",
                "actual_context",
                false,
            );
            out.push_str("<button>Spend full-round action on rushed Diplomacy</button></form>");
            for result in d.class_play.scene.rushed_diplomacy.values() {
                out.push_str(&format!(
                    "<p>{}: Diplomacy {}, {:?} to {:?}. {}</p>",
                    escape(&result.event),
                    result.total,
                    result.initial,
                    result.result,
                    escape(&result.source)
                ));
            }
            out.push_str("</details>");
        }
    }
    out.push_str("<details><summary>Ardent learning and mantle choices</summary><p>Record each acquired Ardent level in order. Choose its mantles before its powers, and record any level 8 or 15 priority decision before advancing. Recorded choices and learning contexts cannot be overwritten.</p>");
    if let Some(level) = open {
        out.push_str(&format!("<p>Open learning level: Ardent {level}. Current character: Ardent {class_level}, total level {}.</p>",d.total_level()));
    }
    if next_level <= class_level && next_level <= 20 {
        begin(out, id, d.class_play.revision, "ardent_learning_level");
        input(
            out,
            "Next acquired Ardent class level",
            "level",
            &next_level.to_string(),
            "number",
        );
        checked(
            out,
            "This is an earlier learning level with historical evidence",
            "historical",
            next_level < class_level,
        );
        input(
            out,
            "Total character level at that earlier acquisition",
            "historical_character_level",
            "",
            "number",
        );
        input(
            out,
            "Actual Wisdom at that earlier acquisition",
            "historical_wisdom",
            "",
            "number",
        );
        input(
            out,
            "Historical level and Wisdom evidence (required for earlier levels)",
            "historical_source",
            "",
            "text",
        );
        input(out, "Actual level acquisition source", "source", "", "text");
        out.push_str("<p>For the current Ardent level, leave historical mode unchecked; current character level and Wisdom are derived. Earlier levels require their actual historical values.</p><button>Record this learning level once</button></form>");
    }

    let mantle_slot = d.ardent_mantles.len() as u32 + 1;
    if let Some(acquisition) = MANTLE_LEVELS
        .get(mantle_slot.saturating_sub(1) as usize)
        .copied()
        .filter(|level| Some(*level) == open)
    {
        begin(out, id, d.class_play.revision, "ardent_mantle_select");
        input(
            out,
            "Next mantle slot",
            "slot",
            &mantle_slot.to_string(),
            "number",
        );
        select(
            out,
            "New mantle",
            "mantle",
            engine.ardent_mantle_options().into_iter().filter(|mantle| {
                !d.ardent_mantles
                    .values()
                    .any(|record| record.mantle == *mantle)
            }),
        );
        input(out, "Actual mantle choice source", "source", "", "text");
        out.push_str(&format!("<p>This mantle is acquired at Ardent {acquisition}. The first two mantle slots are primary; later slots begin as secondary.</p><button>Select this mantle once</button></form>"));
    }

    let power_slot = d.ardent_powers.len() as u32 + 1;
    if let Some(acquisition) =
        power_acquisition_level(power_slot).filter(|level| Some(*level) == open)
    {
        begin(out, id, d.class_play.revision, "ardent_power_select");
        input(
            out,
            "Next known-power slot",
            "slot",
            &power_slot.to_string(),
            "number",
        );
        select(
            out,
            "Acquired source mantle",
            "mantle",
            d.ardent_mantles
                .values()
                .filter(|record| record.acquisition_class_level <= acquisition)
                .map(|record| record.mantle.clone()),
        );
        input(
            out,
            "Power name from that mantle's printed list",
            "power",
            "",
            "text",
        );
        input(
            out,
            "Actual learned-power choice source",
            "source",
            "",
            "text",
        );
        out.push_str("<p>The learning level's Wisdom and manifester level determine eligibility. The first two powers must cost 1 PP. Primary and secondary counts, duplicate powers, mandatory catch-up and any printed exhaustion exception are enforced when selecting.</p><button>Learn this power once</button></form>");
    }

    if let Some(level) =
        open.filter(|level| [8, 15].contains(level) && !d.ardent_priority.contains_key(level))
    {
        begin(out, id, d.class_play.revision, "ardent_priority_decide");
        input(
            out,
            "Ardent priority-decision level",
            "level",
            &level.to_string(),
            "number",
        );
        out.push_str("<label>Decision<select name=decision><option value=keep>Keep the current primary mantles</option><option value=swap>Swap one primary and one secondary mantle</option></select></label>");
        if let Some(primary) = &primary {
            select(
                out,
                "Primary mantle to demote (swap only)",
                "demote",
                primary.iter().cloned(),
            );
            select(
                out,
                "Secondary mantle to promote (swap only)",
                "promote",
                d.ardent_mantles
                    .values()
                    .filter(|record| !primary.contains(&record.mantle))
                    .map(|record| record.mantle.clone()),
            );
        }
        input(out, "Actual priority decision source", "source", "", "text");
        out.push_str("<p>Complete this level's mantle acquisition first. A promoted mantle that trails another mantle creates a mandatory next-level learning obligation until its known-power count exceeds every other mantle. Keeping priorities is also a recorded decision.</p><button>Record this priority decision once</button></form>");
    }

    out.push_str("<details><summary>Recorded acquisition history</summary>");
    for (level, record) in &d.ardent_learning {
        out.push_str(&format!("<p>Ardent {level}: character level {}, Wisdom {}, baseline ML {}, historical {}. {}</p>",record.character_level,record.wisdom,record.manifester_level,record.historical,escape(&record.source)));
    }
    for (slot, record) in &d.ardent_mantles {
        let priority = match &primary {
            Some(primary) if primary.contains(&record.mantle) => "primary",
            Some(_) => "secondary",
            None => "initial primary selection incomplete",
        };
        out.push_str(&format!("<p>Mantle slot {slot}: {} ({priority}), {} known powers; acquired at Ardent {}, character level {}. {}</p>",escape(&record.mantle),counts.get(&record.mantle).copied().unwrap_or(0),record.acquisition_class_level,record.character_level,escape(&record.source)));
    }
    for (slot, power) in &d.ardent_powers {
        out.push_str(&format!("<p>Power slot {slot}: {} from {}, level {}, minimum {} PP; acquired at Ardent {}, character level {}; exhaustion exception {}. {}</p>",escape(&power.power_name),escape(&power.mantle),power.power_level,power.minimum_power_points,power.acquisition_class_level,power.character_level,power.exhausted_choice,escape(&power.source)));
    }
    for (level, decision) in &d.ardent_priority {
        let description = match (&decision.demoted, &decision.promoted) {
            (Some(old), Some(new)) => format!("Demoted {}; promoted {}", escape(old), escape(new)),
            _ => "Kept the existing primary mantles".into(),
        };
        let catch_up = if decision.catch_up_required {
            match decision.catch_up_completed {
                Some(level) => format!("Mandatory learning completed at Ardent {level}"),
                None => "Mandatory next-level learning remains incomplete".into(),
            }
        } else {
            "No mandatory catch-up was required".into()
        };
        out.push_str(&format!(
            "<p>Ardent {level} priority: {description}. {catch_up}. {}</p>",
            escape(&decision.source)
        ));
    }
    out.push_str("</details><p>These operations record learning and mantle priorities. Knowing a power does not by itself implement its manifestation or effects. Historical learning uses baseline Ardent manifester levels; other learning modifiers require further support.</p></details>");
}

pub(super) fn execute(
    engine: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> Result<CharacterDraft, String> {
    match value(f, "op")? {
        "ardent_learning_level" => {
            let historical = if f.contains_key("historical") {
                Some(ArdentHistoricalLearning {
                    character_level: number(f, "historical_character_level")?,
                    wisdom: value(f, "historical_wisdom")?
                        .parse::<i32>()
                        .map_err(|_| "Historical Wisdom must be an integer")?,
                    source: value(f, "historical_source")?.into(),
                })
            } else {
                None
            };
            engine.record_ardent_learning_level(
                d,
                number(f, "level")?,
                historical.as_ref(),
                value(f, "source")?,
            )
        }
        "ardent_mantle_select" => engine.select_ardent_mantle(
            d,
            number(f, "slot")?,
            value(f, "mantle")?,
            value(f, "source")?,
        ),
        "ardent_power_select" => engine.select_ardent_power(
            d,
            number(f, "slot")?,
            value(f, "mantle")?,
            value(f, "power")?,
            value(f, "source")?,
        ),
        "ardent_priority_decide" => {
            let (demote,promote)=match value(f,"decision")? {"keep"=>(None,None),"swap"=>(Some(value(f,"demote")?),Some(value(f,"promote")?)),_=>return Err("Choose to keep the current priorities or swap one primary and secondary mantle".into())};
            engine.decide_ardent_priority(
                d,
                number(f, "level")?,
                demote,
                promote,
                value(f, "source")?,
            )
        }
        _ => Err("Unknown Ardent acquisition operation".into()),
    }
}
