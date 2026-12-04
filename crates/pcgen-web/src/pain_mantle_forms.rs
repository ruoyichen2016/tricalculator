//! Paid mantle feedback, independent of Divine Mind psychic auras.
use super::{
    forms::{begin, checked, input, number, value},
    ui::escape,
};
use pcgen_engine::{class_play::PlayResult, CharacterDraft, Engine};
use std::collections::BTreeMap;
pub(super) fn render(out: &mut String, id: &str, d: &CharacterDraft) {
    let acquired = d
        .ardent_mantles
        .values()
        .any(|record| record.mantle.eq_ignore_ascii_case("Pain and Suffering"))
        || d.divine_mind_mantles
            .values()
            .any(|record| record.mantle.eq_ignore_ascii_case("Pain and Suffering"));
    if !acquired && d.class_play.psionics.pain_mantle_uses.is_empty() {
        return;
    }
    out.push_str("<details><summary>Pain and Suffering: next melee damage feedback</summary><p>Spend actual focus and an immediate action. The next supported damaging incoming melee hit on self deals half its final damage to the attacker, rounded down. Original damage is not reduced. Misses and zero-damage hits do not resolve the pending effect.</p>");
    if !d
        .class_play
        .psionics
        .pain_mantle_uses
        .iter()
        .any(|record| record.resolved.is_none())
    {
        begin(out, id, d.class_play.revision, "pain_mantle_activate");
        input(
            out,
            "Actual immediate-action circumstances and source",
            "source",
            "",
            "text",
        );
        input(
            out,
            "Attacker massive-damage Fortitude d20 (reserved only if feedback reaches 50)",
            "massive_die",
            "",
            "number",
        );
        checked(
            out,
            "This is an actual immediate action before the damaging attack resolves",
            "actual_immediate_action",
            false,
        );
        out.push_str("<button>Spend immediate action and focus for feedback</button></form>");
    }
    for record in &d.class_play.psionics.pain_mantle_uses {
        out.push_str(&format!("<p>Activated {}; hit {:?}, attacker {:?}, incoming {:?}, feedback {:?}, resolved {:?}. {}</p>",record.activated,record.hit.as_ref().map(|value|escape(value)),record.attacker.as_ref().map(|value|escape(value)),record.incoming_damage,record.reflected_damage,record.resolved,escape(&record.source)));
        for (class, source) in &record.sources {
            out.push_str(&format!(
                "<p>Original mantle source {}: {}</p>",
                escape(class),
                escape(source)
            ));
        }
    }
    out.push_str("<p>Only native incoming melee weapon damage is connected. Delayed/split damage needs separate ordering; other melee damage entrypoints and exceptional feedback protections remain incomplete. This grants no psychic aura.</p></details>");
}
pub(super) fn execute(
    engine: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> Result<PlayResult, String> {
    engine.activate_pain_mantle(
        d,
        value(f, "source")?,
        f.contains_key("actual_immediate_action"),
        Some(number(f, "massive_die")?),
    )
}
