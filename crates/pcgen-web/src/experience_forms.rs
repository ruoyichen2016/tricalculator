//! English source-bound actual experience accounting controls.
use super::{
    form_spec::{FieldDef as F, FormCtx},
    forms::{number, value},
};
use pcgen_engine::{class_play::PlayResult, CharacterDraft, Engine};
use std::collections::BTreeMap;

pub(super) fn render(out: &mut String, id: &str, d: &CharacterDraft) {
    let mut ui = FormCtx::new(out, id, d.class_play.revision);
    ui.details_wrap(
        "Actual XP balance and paid costs",
        "Use actual current XP and effective character level including racial Hit Dice and level adjustment. Per-class or gestalt lane gains are not a current balance. These records grant no level or resource refresh.",
        "Level-draining XP loss and automatic ECL derivation remain unfinished. Favored of the Spirits pays through this ledger; its exceptional source/trigger paths remain partial. Do not re-enter a native cost as an external cost.",
        |ui| {
            if let Some(ledger) = &d.class_play.scene.experience {
                ui.p(format!(
                    "Current XP {}; actual ECL {}; character levels {}; actual HD {}. Recorded costs survive rest and page reload.",
                    ledger.balance,
                    ledger.effective_level,
                    ledger.character_levels,
                    ledger.hit_dice
                ));
                ui.form_defs(
                    "native_xp_change",
                    "Record actual XP event once",
                    &[
                        F::Text("Unique actual XP event", "event"),
                        F::Num("Positive actual XP amount", "amount"),
                        F::Check(
                            "This is an actual XP gain (uncheck for an actual cost)",
                            "gain",
                        ),
                        F::Text("Actual gain/cost source evidence", "source"),
                        F::Check("This XP event actually occurred", "actual_event"),
                    ],
                );
                ui.form_defs(
                    "native_xp_rebind",
                    "Rebind current level facts without changing XP",
                    &[
                        F::Num("Actual current effective character level", "effective_level"),
                        F::Text("Actual level/HD/race/source evidence", "source"),
                        F::Check(
                            "This is the actual current ECL including adjustment",
                            "actual_event",
                        ),
                    ],
                );
            } else {
                ui.form_defs(
                    "native_xp_initialize",
                    "Initialize actual XP once",
                    &[
                        F::Num("Actual current XP balance", "balance"),
                        F::Num(
                            "Actual effective character level including adjustment",
                            "effective_level",
                        ),
                        F::Text("Actual current balance and ECL evidence", "source"),
                        F::Check(
                            "These are actual current facts, not an XP award",
                            "actual_event",
                        ),
                    ],
                );
            }
        },
    );
}

pub(super) fn execute(
    engine: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> Result<PlayResult, String> {
    match value(f, "op")? {
        "native_xp_initialize" => engine
            .initialize_native_experience(
                d,
                value(f, "balance")?
                    .parse()
                    .map_err(|_| "Invalid actual XP balance")?,
                number(f, "effective_level")?,
                value(f, "source")?,
                f.contains_key("actual_event"),
            )
            .map_err(Into::into),
        "native_xp_change" => engine
            .change_native_experience(
                d,
                value(f, "event")?,
                number(f, "amount")?,
                f.contains_key("gain"),
                value(f, "source")?,
                f.contains_key("actual_event"),
            )
            .map_err(Into::into),
        "native_xp_rebind" => engine
            .rebind_native_experience_level(
                d,
                number(f, "effective_level")?,
                value(f, "source")?,
                f.contains_key("actual_event"),
            )
            .map_err(Into::into),
        _ => Err("Unknown actual XP operation".into()),
    }
}
