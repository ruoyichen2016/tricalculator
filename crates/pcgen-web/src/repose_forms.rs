//! Shared Repose single-check declaration for actual native consumers.
use super::{
    forms::{begin, checked, input, value},
    ui::escape,
};
use pcgen_engine::{class_play::PlayResult, CharacterDraft, Engine};
use std::collections::BTreeMap;
pub(super) fn render(out: &mut String, id: &str, d: &CharacterDraft) {
    let selected = d
        .ardent_mantles
        .values()
        .any(|record| record.mantle.eq_ignore_ascii_case("Repose"))
        || d.divine_mind_mantles
            .values()
            .any(|record| record.mantle.eq_ignore_ascii_case("Repose"));
    if !selected && d.class_play.psionics.repose_uses.is_empty() {
        return;
    }
    out.push_str("<details><summary>Repose mantle: one actual Concentration check</summary><p>Declare a free-action focus expenditure for the immediately following supported actual check in the current own turn. The check transaction spends focus and adds +5 once; the focused passive +2 is absent for that roll. Merely declaring or previewing spends nothing.</p>");
    begin(out, id, d.class_play.revision, "repose_declare");
    input(
        out,
        "Actual free-action circumstances and check purpose",
        "source",
        "",
        "text",
    );
    checked(
        out,
        "The actual own-turn free action and native focus are available",
        "actual_free_action",
        false,
    );
    checked(
        out,
        "Declared before rolling the actual check",
        "before_roll",
        false,
    );
    out.push_str("<button>Declare one Repose check</button></form>");
    if let Some(declaration) = &d.class_play.psionics.repose_declaration {
        out.push_str(&format!(
            "<p>Pending in own turn {}, second {}. {}</p>",
            declaration.turn,
            declaration.seconds,
            escape(&declaration.source)
        ));
        begin(out, id, d.class_play.revision, "repose_clear");
        out.push_str("<button>Clear unused declaration</button></form>");
    }
    for use_record in &d.class_play.psionics.repose_uses {
        out.push_str(&format!(
            "<p>{}: +{}, focus spent at second {}. {}</p>",
            escape(&use_record.check),
            use_record.bonus,
            use_record.seconds,
            escape(&use_record.declaration.source)
        ));
        for source in &use_record.sources {
            out.push_str(&format!(
                "<p>Repose source {}: {}</p>",
                escape(&source.class_id),
                escape(&source.acquisition_source)
            ));
        }
    }
    out.push_str("<p>Supported consumers include ordinary casting, integrated spell-like/invocation/rite checks, native personal-power manifestation, psionic-focus meditation and performance Concentration. Other check entrypoints still need integration. Clear a stale declaration after time or turn changes. Do not combine this declaration with another option spending the same focus, including the existing grapple-specific Repose option.</p></details>");
}
pub(super) fn execute(
    engine: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> Result<PlayResult, String> {
    match value(f, "op")? {
        "repose_declare" => engine.declare_repose_check(
            d,
            value(f, "source")?,
            f.contains_key("actual_free_action"),
            f.contains_key("before_roll"),
        ),
        "repose_clear" => engine.clear_repose_check(d),
        _ => Err("Unknown Repose operation".into()),
    }
}
