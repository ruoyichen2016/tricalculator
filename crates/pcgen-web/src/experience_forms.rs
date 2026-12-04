//! English source-bound actual experience accounting controls.
use super::forms::{begin, checked, input, number, value};
use pcgen_engine::{class_play::PlayResult, CharacterDraft, Engine};
use std::collections::BTreeMap;
pub(super) fn render(out: &mut String, id: &str, d: &CharacterDraft) {
    out.push_str("<details><summary>Actual XP balance and paid costs</summary><p>Use actual current XP and effective character level including racial Hit Dice and level adjustment. Per-class or gestalt lane gains are not a current balance. These records grant no level or resource refresh.</p>");
    if let Some(ledger) = &d.class_play.scene.experience {
        out.push_str(&format!("<p>Current XP {}; actual ECL {}; character levels {}; actual HD {}. Recorded costs survive rest and page reload.</p>",ledger.balance,ledger.effective_level,ledger.character_levels,ledger.hit_dice));
        begin(out, id, d.class_play.revision, "native_xp_change");
        input(out, "Unique actual XP event", "event", "", "text");
        input(out, "Positive actual XP amount", "amount", "", "number");
        checked(
            out,
            "This is an actual XP gain (uncheck for an actual cost)",
            "gain",
            false,
        );
        input(
            out,
            "Actual gain/cost source evidence",
            "source",
            "",
            "text",
        );
        checked(
            out,
            "This XP event actually occurred",
            "actual_event",
            false,
        );
        out.push_str("<button>Record actual XP event once</button></form>");
        begin(out, id, d.class_play.revision, "native_xp_rebind");
        input(
            out,
            "Actual current effective character level",
            "effective_level",
            "",
            "number",
        );
        input(
            out,
            "Actual level/HD/race/source evidence",
            "source",
            "",
            "text",
        );
        checked(
            out,
            "This is the actual current ECL including adjustment",
            "actual_event",
            false,
        );
        out.push_str("<button>Rebind current level facts without changing XP</button></form>");
    } else {
        begin(out, id, d.class_play.revision, "native_xp_initialize");
        input(out, "Actual current XP balance", "balance", "", "number");
        input(
            out,
            "Actual effective character level including adjustment",
            "effective_level",
            "",
            "number",
        );
        input(
            out,
            "Actual current balance and ECL evidence",
            "source",
            "",
            "text",
        );
        checked(
            out,
            "These are actual current facts, not an XP award",
            "actual_event",
            false,
        );
        out.push_str("<button>Initialize actual XP once</button></form>");
    }
    out.push_str("<p>Level-draining XP loss and automatic ECL derivation remain unfinished. Favored of the Spirits pays through this ledger; its exceptional source/trigger paths remain partial. Do not re-enter a native cost as an external cost.</p></details>");
}
pub(super) fn execute(
    engine: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> Result<PlayResult, String> {
    match value(f, "op")? {
        "native_xp_initialize" => engine.initialize_native_experience(
            d,
            value(f, "balance")?
                .parse()
                .map_err(|_| "Invalid actual XP balance")?,
            number(f, "effective_level")?,
            value(f, "source")?,
            f.contains_key("actual_event"),
        ),
        "native_xp_change" => engine.change_native_experience(
            d,
            value(f, "event")?,
            number(f, "amount")?,
            f.contains_key("gain"),
            value(f, "source")?,
            f.contains_key("actual_event"),
        ),
        "native_xp_rebind" => engine.rebind_native_experience_level(
            d,
            number(f, "effective_level")?,
            value(f, "source")?,
            f.contains_key("actual_event"),
        ),
        _ => Err("Unknown actual XP operation".into()),
    }
}
