//! Paid mantle feedback, independent of Divine Mind psychic auras.
use super::{
    form_spec::{FieldDef as F, FormCtx},
    forms::{number, value},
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
    let mut ui = FormCtx::new(out, id, d.class_play.revision);
    ui.details_wrap(
        "Pain and Suffering: next melee damage feedback",
        "Spend actual focus and an immediate action. The next supported damaging incoming melee hit on self deals half its final damage to the attacker, rounded down. Original damage is not reduced. Misses and zero-damage hits do not resolve the pending effect.",
        "Only native incoming melee weapon damage is connected. Delayed/split damage needs separate ordering; other melee damage entrypoints and exceptional feedback protections remain incomplete. This grants no psychic aura.",
        |ui| {
            if !d
                .class_play
                .psionics
                .pain_mantle_uses
                .iter()
                .any(|record| record.resolved.is_none())
            {
                ui.form_defs(
                    "pain_mantle_activate",
                    "Spend immediate action and focus for feedback",
                    &[
                        F::Text("Actual immediate-action circumstances and source", "source"),
                        F::Num(
                            "Attacker massive-damage Fortitude d20 (reserved only if feedback reaches 50)",
                            "massive_die",
                        ),
                        F::Check(
                            "This is an actual immediate action before the damaging attack resolves",
                            "actual_immediate_action",
                        ),
                    ],
                );
            }
            for record in &d.class_play.psionics.pain_mantle_uses {
                ui.p(format!(
                    "Activated {}; hit {:?}, attacker {:?}, incoming {:?}, feedback {:?}, resolved {:?}. {}",
                    record.activated,
                    record.hit,
                    record.attacker,
                    record.incoming_damage,
                    record.reflected_damage,
                    record.resolved,
                    record.source
                ));
                for (class, source) in &record.sources {
                    ui.p(format!("Original mantle source {class}: {source}"));
                }
            }
        },
    );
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
