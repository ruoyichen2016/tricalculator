//! Fate mantle's granted check bonus, without psychic aura eligibility.
use super::{
    forms::{begin, checked, input, number, value},
    ui::escape,
};
use pcgen_engine::{class_play::PlayResult, CharacterDraft, Engine};
use std::collections::BTreeMap;
pub(super) fn knowledge_choice(out: &mut String) {
    out.push_str("<label>Optional pre-roll Fate granted ability<select name=fate_mantle_class><option value=\"\">Do not expend</option><option value=Ardent>Ardent Fate mantle</option><option value=\"Divine Mind\">Divine Mind Fate mantle</option></select></label><p>Requires today's unused granted benefit and actual focus. The same focus cannot pay Knowledge's +5; spending it removes focused training before this check.</p>");
}
pub(super) fn render(out: &mut String, id: &str, d: &CharacterDraft) {
    let acquired = d
        .ardent_mantles
        .values()
        .any(|record| record.mantle.eq_ignore_ascii_case("Fate"))
        || d.divine_mind_mantles
            .values()
            .any(|record| record.mantle.eq_ignore_ascii_case("Fate"));
    if !acquired && d.class_play.psionics.fate_mantle_uses.is_empty() {
        return;
    }
    out.push_str("<details><summary>Fate granted ability: daily class-level d20 bonus</summary><p>This is separate from the Fate psychic aura. Spend actual focus on one supported self physical check per campaign day. Add the explicitly selected granting class's actual level; source classes do not stack.</p>");
    if let Some(day) = d.class_play.psionics.fate_aura_days.last() {
        out.push_str(&format!(
            "<p>Current campaign day: {}.</p>",
            escape(&day.id)
        ));
    }
    begin(out, id, d.class_play.revision, "fate_campaign_day");
    input(out, "Actual calendar day ID", "day", "", "text");
    input(out, "Calendar boundary evidence", "source", "", "text");
    checked(
        out,
        "Initial actual day or actual later calendar boundary",
        "actual_new_day",
        false,
    );
    out.push_str("<button>Record actual campaign day</button></form>");
    begin(out, id, d.class_play.revision, "fate_mantle_check");
    input(out, "Unique actual check event", "event", "", "text");
    out.push_str("<label>Granting class<select name=fate_class><option value=Ardent>Ardent</option><option value=\"Divine Mind\">Divine Mind</option></select></label>");
    input(
        out,
        "Native physical skill (blank for an ability check)",
        "skill",
        "",
        "text",
    );
    out.push_str("<label>Ability (blank for skill)<select name=ability><option value=\"\">Use skill</option><option value=STR>Strength</option><option value=DEX>Dexterity</option><option value=CON>Constitution</option></select></label>");
    input(out, "Actual d20", "die", "", "number");
    input(out, "Actual task difficulty", "difficulty", "10", "number");
    input(
        out,
        "Actual task, paid action and pre-roll Fate choice source",
        "source",
        "",
        "text",
    );
    checked(out,"This is the actual check and Fate was chosen before rolling; task/action eligibility is resolved","actual_context",false);
    out.push_str("<button>Spend daily Fate and focus on this physical check</button></form><p>The check grants no task action or movement. Failure still spends the use and focus. Attacks, saves, mental skills and other d20 consumers remain to be connected.</p>");
    out.push_str("<h4>Actual mental skill or ability check</h4>");
    begin(out, id, d.class_play.revision, "fate_mental_check");
    input(out, "Unique actual check event", "event", "", "text");
    input(
        out,
        "Native mental skill (blank for ability check; Knowledge uses the separate form)",
        "skill",
        "",
        "text",
    );
    out.push_str("<label>Ability (blank for skill)<select name=ability><option value=\"\">Use skill</option><option value=INT>Intelligence</option><option value=WIS>Wisdom</option><option value=CHA>Charisma</option></select></label><label>Granting class<select name=fate_class><option value=Ardent>Ardent</option><option value=\"Divine Mind\">Divine Mind</option></select></label>");
    input(out, "Actual d20", "die", "", "number");
    input(out, "Actual difficulty", "difficulty", "10", "number");
    input(
        out,
        "Task eligibility, paid action and prior Fate choice source",
        "source",
        "",
        "text",
    );
    checked(out,"The check is actually attempted; Fate was chosen before rolling and task/action circumstances are resolved","actual_context",false);
    out.push_str("<button>Spend daily Fate and focus on the actual mental check</button></form><p>Native skill training, sensory restrictions and modifiers still apply. Task-specific eligibility, retries and social or other consequences require their own source context; this form grants no free task action or automatic outcome.</p>");
    for check in &d.class_play.psionics.fate_mental_checks {
        out.push_str(&format!(
            "<p>{}: {} ({}) with Fate +{}, final total {} vs DC {}, passed {}. {}</p>",
            escape(&check.event),
            escape(&check.check),
            escape(&check.ability),
            check.bonus,
            check.total,
            check.difficulty,
            check.passed,
            escape(&check.source)
        ));
    }
    for record in &d.class_play.psionics.fate_mantle_uses {
        out.push_str(&format!(
            "<p>Day {}, event {}, d20 {}, +{} from {} at second {}. Mantle: {}. Check: {}</p>",
            escape(&record.day),
            escape(&record.event),
            record.die,
            record.class_level,
            escape(&record.class_id),
            record.seconds,
            escape(&record.mantle_source),
            escape(&record.source)
        ));
    }
    out.push_str("<h4>Next actual Concentration check</h4>");
    if let Some(declaration) = &d.class_play.psionics.fate_mantle_concentration {
        out.push_str(&format!(
            "<p>Pending {} Concentration choice at second {}. {}</p>",
            escape(&declaration.class_id),
            declaration.seconds,
            escape(&declaration.source)
        ));
        begin(out, id, d.class_play.revision, "fate_concentration_clear");
        out.push_str("<button>Clear unused Concentration choice</button></form>");
    } else {
        begin(out, id, d.class_play.revision, "fate_concentration_queue");
        out.push_str("<label>Granting class<select name=fate_class><option value=Ardent>Ardent</option><option value=\"Divine Mind\">Divine Mind</option></select></label>");
        input(
            out,
            "Actual next-check choice and circumstances source",
            "source",
            "",
            "text",
        );
        checked(
            out,
            "Chosen before the actual Concentration roll",
            "before_roll",
            false,
        );
        out.push_str("<button>Declare Fate for next supported Concentration check</button></form>");
    }
    out.push_str("<p>The next connected actual Concentration check consumes the choice at this scene time. Clear Repose first. No focus, die or daily use is spent by declaring.</p><h4>Melee attack choice</h4>");
    if let Some(declaration) = &d.class_play.psionics.fate_mantle_melee {
        out.push_str(&format!(
            "<p>Pending {} against {}, scene second {}. {}</p>",
            escape(&declaration.class_id),
            escape(&declaration.target),
            declaration.seconds,
            escape(&declaration.source)
        ));
        begin(out, id, d.class_play.revision, "fate_mantle_melee_clear");
        out.push_str("<button>Clear unused melee choice</button></form>");
    } else {
        begin(out, id, d.class_play.revision, "fate_mantle_melee_queue");
        input(out, "Actual melee target actor", "target", "", "text");
        out.push_str("<label>Granting class<select name=fate_class><option value=Ardent>Ardent</option><option value=\"Divine Mind\">Divine Mind</option></select></label>");
        input(
            out,
            "Actual pre-roll choice and attack context source",
            "source",
            "",
            "text",
        );
        checked(
            out,
            "Chosen before the actual attack roll",
            "before_roll",
            false,
        );
        out.push_str("<button>Declare Fate for the next matching melee attack</button></form>");
    }
    out.push_str("<p>Declaration spends nothing. The actual matching melee attack consumes focus and the daily use before deriving modifiers, even on a miss. Confirmation is a separate d20 and does not inherit this bonus.</p><h4>Knowledge question</h4>");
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
    input(out, "Stable actual lore question", "question", "", "text");
    input(out, "Native Knowledge subskill", "skill", "", "text");
    input(out, "Actual d20", "die", "", "number");
    input(out, "Actual difficulty", "dc", "10", "number");
    input(
        out,
        "Question, task and pre-roll choice source",
        "source",
        "",
        "text",
    );
    knowledge_choice(out);
    checked(
        out,
        "This is the actual question and check with resolved task circumstances",
        "actual_context",
        false,
    );
    out.push_str("<button>Resolve Knowledge question</button></form><p>Fate does not grant ranks or training. After focus expenditure, an untrained Knowledge check remains limited to DC 10. The same question cannot be retried.</p>");
    for result in d
        .class_play
        .psionics
        .divine_mind_knowledge_checks
        .values()
        .filter(|result| result.fate_mantle_bonus > 0)
    {
        out.push_str(&format!(
            "<p>{}: {} with Fate +{}, final total {} vs DC {}, passed {}. {}</p>",
            escape(&result.question),
            escape(&result.skill),
            result.fate_mantle_bonus,
            result.total,
            result.dc,
            result.passed,
            escape(&result.source)
        ));
    }
    out.push_str("</details>");
}
pub(super) fn execute(
    engine: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> Result<PlayResult, String> {
    match value(f, "op")? {
        "fate_mental_check" => {
            return engine.resolve_fate_mental_check(
                d,
                value(f, "event")?,
                f.get("skill")
                    .map(|value| value.trim())
                    .filter(|value| !value.is_empty()),
                f.get("ability")
                    .map(|value| value.trim())
                    .filter(|value| !value.is_empty()),
                value(f, "fate_class")?,
                number(f, "die")?,
                number(f, "difficulty")?,
                value(f, "source")?,
                f.contains_key("actual_context"),
            )
        }
        "fate_concentration_queue" => {
            return engine.queue_fate_concentration(
                d,
                value(f, "fate_class")?,
                value(f, "source")?,
                f.contains_key("before_roll"),
            )
        }
        "fate_concentration_clear" => return engine.clear_fate_concentration(d),
        "fate_mantle_melee_queue" => {
            return engine.queue_fate_mantle_melee(
                d,
                value(f, "target")?,
                value(f, "fate_class")?,
                value(f, "source")?,
                f.contains_key("before_roll"),
            )
        }
        "fate_mantle_melee_clear" => return engine.clear_fate_mantle_melee(d),
        "fate_mantle_check" => {}
        _ => return Err("Unknown Fate granted operation".into()),
    }
    engine.resolve_physical_check_with_fate(
        d,
        value(f, "event")?,
        "self",
        f.get("skill")
            .map(|value| value.trim())
            .filter(|value| !value.is_empty()),
        f.get("ability")
            .map(|value| value.trim())
            .filter(|value| !value.is_empty()),
        number(f, "die")?,
        number(f, "difficulty")?,
        value(f, "source")?,
        f.contains_key("actual_context"),
        Some(value(f, "fate_class")?),
    )
}
