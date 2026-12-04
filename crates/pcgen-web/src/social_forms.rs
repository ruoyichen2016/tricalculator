//! Native forms for ordinary Wild Empathy interactions.
use super::{
    forms::{begin, checked, input, number, value},
    ui::escape,
};
use pcgen_core::social::*;
use pcgen_engine::{class_play::PlayResult, CharacterDraft, Engine};
use std::{collections::BTreeMap, fmt::Write};

const ATTITUDES: [(&str, Attitude); 5] = [
    ("hostile", Attitude::Hostile),
    ("unfriendly", Attitude::Unfriendly),
    ("indifferent", Attitude::Indifferent),
    ("friendly", Attitude::Friendly),
    ("helpful", Attitude::Helpful),
];

pub(super) fn render(out: &mut String, id: &str, d: &CharacterDraft) {
    if !d.class_play.scene.wild_empathy_outcomes.is_empty() {
        out.push_str("<details><summary>Recorded Wild Empathy outcomes</summary>");
        for outcome in &d.class_play.scene.wild_empathy_outcomes {
            if !outcome.level_components.is_empty() {
                let _ = write!(
                    out,
                    "<p>Recorded effective level components: {}</p>",
                    escape(&format!("{:?}", outcome.level_components))
                );
            }
            if let Some(source) = &outcome.timing_source {
                let _ = write!(out, "<p>Actual timing adjudication: {}</p>", escape(source));
            }
            if outcome.fate_bonus > 0 {
                let _=write!(out,"<p>Fate granted-ability increase +{} is included in this Wild Empathy result.</p>",outcome.fate_bonus);
            }
            let _=write!(out,"<p>{} against {}: die {}, level contribution {}, Charisma {}, target {}, synergy {}, Link {}, check penalty {}; total {}, {:?} to {:?}, second {}, completed interaction {} seconds. Mantle source: {}</p>",escape(&outcome.class_id),escape(&outcome.target),outcome.die,outcome.level_contribution,outcome.charisma,outcome.target_adjustment,outcome.synergy,outcome.companion_link,outcome.condition_penalty,outcome.total,outcome.initial,outcome.result,outcome.seconds,outcome.interaction_seconds,escape(outcome.acquisition_source.as_deref().unwrap_or("Ordinary class feature")));
        }
        out.push_str("</details>");
    }
    let classes: Vec<_> = ["Druid", "Ranger", "Spirit Shaman", "Divine Mind", "Ardent"]
        .into_iter()
        .filter(|c| {
            d.level_in_class(c) > 0
                && (*c != "Divine Mind"
                    || d.class_play.psionics.divine_mind_fall.is_none()
                        && d.divine_mind_mantles
                            .values()
                            .any(|mantle| mantle.mantle.eq_ignore_ascii_case("Natural World")))
        })
        .filter(|c| {
            *c != "Ardent"
                || d.ardent_mantles.values().any(|mantle| {
                    mantle.mantle.eq_ignore_ascii_case("Natural World")
                        && mantle.acquisition_class_level <= d.level_in_class("Ardent")
                })
        })
        .collect();
    if classes.is_empty() {
        return;
    }
    out.push_str("<section><h2>Wild empathy</h2><p>Resolve an ordinary completed interaction within 30 feet. Account for the elapsed time before submitting. The GM decides whether another attempt is appropriate. Attitude does not grant control.</p>");
    for (target, actor) in &d.class_play.scene.actors {
        let creature_type = actor
            .creature_type
            .trim()
            .to_ascii_lowercase()
            .replace(' ', "_");
        if target == "self" || !matches!(creature_type.as_str(), "animal" | "magical_beast") {
            continue;
        }
        if creature_type == "magical_beast" && classes.iter().all(|class| *class == "Spirit Shaman")
        {
            continue;
        }
        let _ = write!(out, "<details><summary>{}</summary>", escape(target));
        begin(out, id, d.class_play.revision, "wild_empathy");
        checked(
            out,
            "Perform new interaction and advance its time",
            "perform_work",
            false,
        );
        checked(
            out,
            "Interaction is uninterrupted; observation and intervening turns were adjudicated",
            "uninterrupted",
            false,
        );
        let _ = write!(
            out,
            "<input type=hidden name=target value=\"{}\">",
            escape(target)
        );
        out.push_str("<label>Class ability<select name=class>");
        for class in &classes {
            if *class == "Spirit Shaman" && creature_type != "animal" {
                continue;
            }
            let _ = write!(out, "<option>{class}</option>");
        }
        out.push_str("</select></label><label>Initial attitude<select name=attitude>");
        let initial = d
            .class_play
            .scene
            .social_attitudes
            .get(target)
            .copied()
            .unwrap_or(Attitude::Unfriendly);
        for (name, attitude) in ATTITUDES {
            let _ = write!(
                out,
                "<option value={name}{}>{name}</option>",
                if attitude == initial { " selected" } else { "" }
            );
        }
        out.push_str("</select></label><p>Use the saved attitude, or set the initial attitude for a new target. Domestic animals are typically indifferent. For a magical beast, record Intelligence in combat facts first.</p>");
        input(out, "D20 roll", "die", "", "number");
        input(
            out,
            "Actual timing adjudication source (required below 60 seconds)",
            "timing_source",
            "",
            "text",
        );
        input(
            out,
            "Completed interaction seconds (normally 60; shorter needs timing source)",
            "interaction_seconds",
            "60",
            "number",
        );
        checked(
            out,
            "Both participants could study each other throughout the interaction",
            "mutual_observation",
            false,
        );
        out.push_str("<label>Optional Fate granting class<select name=fate_class><option value=\"\">Do not expend</option><option value=Ardent>Ardent Fate mantle</option><option value=\"Divine Mind\">Divine Mind Fate mantle</option></select></label><p>Fate's granting class is separate from the Wild Empathy class above. The actual check spends focus and today's granted benefit before deriving modifiers.</p>");
        input(
            out,
            "Unique actual Fate/Wild Empathy check event (required only when spending Fate)",
            "fate_event",
            "",
            "text",
        );
        input(
            out,
            "Actual interaction and prior Fate choice source (required only when spending Fate)",
            "fate_source",
            "",
            "text",
        );
        checked(
            out,
            "Fate was chosen before the actual Wild Empathy roll",
            "fate_before_roll",
            false,
        );
        out.push_str("<button>Resolve wild empathy</button></form></details>");
    }
    out.push_str("</section>");
}

fn request(f: &BTreeMap<String, String>) -> Result<WildEmpathyRequest, String> {
    Ok(WildEmpathyRequest {
        class: match value(f, "class")? {
            "Druid" => WildEmpathyClass::Druid,
            "Ranger" => WildEmpathyClass::Ranger,
            "Spirit Shaman" => WildEmpathyClass::SpiritShaman,
            "Divine Mind" => WildEmpathyClass::DivineMind,
            "Ardent" => WildEmpathyClass::Ardent,
            _ => return Err("Choose an acquired Druid, Ranger, Spirit Shaman or Natural World mantle wild empathy track".into()),
        },
        target: value(f, "target")?.into(),
        initial_attitude: ATTITUDES
            .iter()
            .find(|(name, _)| f.get("attitude").is_some_and(|v| v == name))
            .map(|(_, a)| *a)
            .ok_or("Choose a valid initial attitude")?,
        die: number(f, "die")?,
        interaction_seconds: number(f, "interaction_seconds")?,
        timing_source:f.get("timing_source").filter(|source|!source.trim().is_empty()).cloned(),
        mutual_observation: f.contains_key("mutual_observation"),
    })
}

pub(super) fn execute(
    e: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> Result<PlayResult, String> {
    let request = request(f)?;
    let fate = f
        .get("fate_class")
        .map(|value| value.trim())
        .filter(|value| !value.is_empty())
        .map(|class| {
            Ok::<_, String>(pcgen_core::fate_granted::FateCheckChoice {
                class_id: class.into(),
                event: value(f, "fate_event")?.into(),
                source: value(f, "fate_source")?.into(),
                before_roll: f.contains_key("fate_before_roll"),
            })
        })
        .transpose()?;
    if f.contains_key("perform_work") {
        e.perform_wild_empathy_with_fate(
            d,
            &request,
            f.contains_key("uninterrupted"),
            fate.as_ref(),
        )
    } else {
        e.wild_empathy_with_fate(d, &request, fate.as_ref())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn renders_acquired_class_saved_attitude_and_escaped_target() {
        use pcgen_core::{
            class_play::{SceneActor, TargetBody, TargetPath},
            AdvancementFrame,
        };
        let mut d = CharacterDraft::default();
        d.advancement
            .push(AdvancementFrame::single(1, "Ranger", 1, 0, 0));
        d.class_play.scene.actors.insert(
            "wolf<&>".into(),
            SceneActor {
                body: TargetBody::Living,
                creature_type: "animal".into(),
                dead: false,
                allied: false,
                willing: false,
                unconscious: false,
                x: 1,
                y: 0,
                space: 1,
                touch_reach_feet: 5,
                path: TargetPath::Clear,
            },
        );
        d.class_play
            .scene
            .social_attitudes
            .insert("wolf<&>".into(), Attitude::Friendly);
        let mut html = String::new();
        render(&mut html, "test", &d);
        assert!(html.contains("<option>Ranger</option>"));
        assert!(!html.contains("<option>Druid</option>"));
        assert!(html.contains("value=friendly selected"));
        assert!(html.contains("wolf&lt;&amp;&gt;"));
        assert!(!html.contains("wolf<&>"));
        assert!(html.contains("wild_empathy"));
        d.advancement.clear();
        html.clear();
        render(&mut html, "test", &d);
        assert!(html.is_empty());
    }

    #[test]
    fn parses_native_request_and_rejects_unknown_class_or_attitude() {
        let mut fields: BTreeMap<String, String> = [
            ("class", "Ranger"),
            ("target", "wolf"),
            ("attitude", "unfriendly"),
            ("die", "12"),
            ("interaction_seconds", "60"),
            ("mutual_observation", "on"),
        ]
        .into_iter()
        .map(|(k, v)| (k.into(), v.into()))
        .collect();
        let parsed = request(&fields).unwrap();
        assert!(matches!(parsed.class, WildEmpathyClass::Ranger));
        assert_eq!(parsed.initial_attitude, Attitude::Unfriendly);
        assert!(parsed.mutual_observation);
        fields.remove("mutual_observation");
        assert!(!request(&fields).unwrap().mutual_observation);
        fields.insert("attitude".into(), "controlled".into());
        assert!(request(&fields).is_err());
        fields.insert("attitude".into(), "friendly".into());
        fields.insert("class".into(), "Wizard".into());
        assert!(request(&fields).is_err());
    }
}
