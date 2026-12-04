//! Dragon 344 p.103: actual ambush delivery and physical-check consequences.
use super::{
    forms::{begin, checked, input, number, value},
    ui::escape,
};
use pcgen_engine::{class_play::PlayResult, CharacterDraft, Engine};
use std::collections::BTreeMap;
pub(super) fn render(out: &mut String, id: &str, d: &CharacterDraft) {
    out.push_str("<details><summary>Weaken the Heart (Dragon 344)</summary><p>Declare before a melee attack. Sacrifice two qualified precision dice and retain one. A failed Fortitude save creates ten minutes of susceptibility: subsequent physical skill or ability attempts cause fatigue, or exhaustion when already fatigued. The hit itself does not cause fatigue.</p>");
    begin(out, id, d.class_play.revision, "weaken_heart_queue");
    input(out, "Queued precision attack target", "target", "", "text");
    out.push_str("<label>Precision pool<select name=precision><option value=sneak_attack>Sneak Attack</option><option value=sudden_strike>Sudden Strike</option><option value=skirmish>Skirmish</option></select></label>");
    input(out, "Target Fortitude d20", "die", "", "number");
    input(
        out,
        "Actual class used for the printed class-level DC",
        "dc_class",
        "Spellthief",
        "text",
    );
    input(
        out,
        "Source resolving the class-level interpretation",
        "dc_class_source",
        "",
        "text",
    );
    input(
        out,
        "Actual attack declaration source",
        "source",
        "",
        "text",
    );
    checked(
        out,
        "Declared before the actual attack roll",
        "before_roll",
        false,
    );
    out.push_str("<button>Declare Weaken the Heart</button></form>");
    if let Some(attack) = &d.class_play.martial_stealth.weaken_heart_attack {
        out.push_str(&format!(
            "<p>Pending against {}, selected {:?} precision. {}</p>",
            escape(&attack.target),
            attack.precision,
            escape(&attack.source)
        ));
        begin(out, id, d.class_play.revision, "weaken_heart_clear");
        out.push_str("<button>Clear unused declaration</button></form>");
    }
    begin(out, id, d.class_play.revision, "weaken_heart_check");
    input(out, "Unique actual check event", "event", "", "text");
    input(
        out,
        "Registered check participant",
        "target",
        "self",
        "text",
    );
    input(
        out,
        "Native physical skill name (self only; leave blank for ability check)",
        "skill",
        "",
        "text",
    );
    out.push_str("<label>Ability check (leave blank for a skill)<select name=ability><option value=\"\">Use the skill above</option><option value=STR>Strength</option><option value=DEX>Dexterity</option><option value=CON>Constitution</option></select></label>");
    input(out, "Actual d20", "die", "", "number");
    input(out, "Actual difficulty", "difficulty", "10", "number");
    input(
        out,
        "Task eligibility, paid action and circumstances source",
        "source",
        "",
        "text",
    );
    checked(
        out,
        "This check is actually attempted and its task/action circumstances are resolved",
        "actual_context",
        false,
    );
    out.push_str("<p>External actors currently support ordinary physical ability checks from their registered scores. Task-specific bonuses, external skills and action consequences need their own workflow. This form does not grant movement, a free action or task completion.</p><button>Resolve the actual physical check</button></form>");
    for effect in &d.class_play.martial_stealth.weaken_heart_effects {
        out.push_str(&format!("<p>{}: paid {:?} {:?} dice, Fortitude {}+{} vs {}, saved/immune {}; susceptibility {} through {}. DC class {} {}, ruling {}. {}</p>",escape(&effect.attack.target),effect.forgone_dice,effect.attack.precision,effect.attack.fortitude_die,effect.save_bonus,effect.dc,effect.saved,effect.started,effect.expires,escape(&effect.attack.dc_class),effect.class_level,escape(&effect.attack.dc_class_source),escape(&effect.attack.source)));
    }
    for attempt in &d.class_play.martial_stealth.weaken_heart_attempts {
        out.push_str(&format!(
            "<p>{}: {}, second {}, resulting condition {:?}, immune {}. {}</p>",
            escape(&attempt.event),
            escape(&attempt.target),
            attempt.seconds,
            attempt.condition,
            attempt.immune,
            escape(&attempt.source)
        ));
    }
    for check in &d.class_play.martial_stealth.weaken_heart_checks {
        out.push_str(&format!(
            "<p>{}: {} {} check {} vs {}, passed {}. {}</p>",
            escape(&check.event),
            escape(&check.target),
            escape(&check.check),
            check.total,
            check.difficulty,
            check.passed,
            escape(&check.source)
        ));
    }
    out.push_str("<p>Fatigue and exhaustion retain ordinary recovery rules. Healing these conditions does not erase a still-active susceptibility. Additional check consumers remain to be connected; previews never trigger fatigue.</p></details>");
}
pub(super) fn execute(
    engine: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> Result<PlayResult, String> {
    match value(f, "op")? {
        "weaken_heart_queue" => engine.queue_weaken_heart_attack(
            d,
            value(f, "target")?,
            serde_json::from_value(serde_json::Value::String(value(f, "precision")?.into()))
                .map_err(|_| "Invalid precision pool")?,
            number(f, "die")?,
            value(f, "dc_class")?,
            value(f, "dc_class_source")?,
            value(f, "source")?,
            f.contains_key("before_roll"),
        ),
        "weaken_heart_clear" => engine.clear_weaken_heart_attack(d),
        "weaken_heart_check" => engine.resolve_weaken_heart_physical_check(
            d,
            value(f, "event")?,
            value(f, "target")?,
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
        ),
        _ => Err("Unknown Weaken the Heart operation".into()),
    }
}
