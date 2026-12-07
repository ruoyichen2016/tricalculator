//! Shared Repose single-check declaration for actual native consumers.
use super::{
    form_spec::{FieldDef as F, FormCtx},
    forms::{value, FormError, FormResult},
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
    let mut ui = FormCtx::new(out, id, d.class_play.revision);
    ui.details_wrap(
        "Repose mantle: one actual Concentration check",
        "Declare a free-action focus expenditure for the immediately following supported actual check in the current own turn. The check transaction spends focus and adds +5 once; the focused passive +2 is absent for that roll. Merely declaring or previewing spends nothing.",
        "Supported consumers include ordinary casting, integrated spell-like/invocation/rite checks, native personal-power manifestation, psionic-focus meditation and performance Concentration. Other check entrypoints still need integration. Clear a stale declaration after time or turn changes. Do not combine this declaration with another option spending the same focus, including the existing grapple-specific Repose option.",
        |ui| {
            ui.form_defs(
                "repose_declare",
                "Declare one Repose check",
                &[
                    F::Text("Actual free-action circumstances and check purpose", "source"),
                    F::Check(
                        "The actual own-turn free action and native focus are available",
                        "actual_free_action",
                    ),
                    F::Check("Declared before rolling the actual check", "before_roll"),
                ],
            );
            if let Some(declaration) = &d.class_play.psionics.repose_declaration {
                ui.p(format!(
                    "Pending in own turn {}, second {}. {}",
                    declaration.turn, declaration.seconds, declaration.source
                ));
                ui.action("repose_clear", "Clear unused declaration");
            }
            for use_record in &d.class_play.psionics.repose_uses {
                ui.p(format!(
                    "{}: +{}, focus spent at second {}. {}",
                    use_record.check,
                    use_record.bonus,
                    use_record.seconds,
                    use_record.declaration.source
                ));
                for source in &use_record.sources {
                    ui.p(format!(
                        "Repose source {}: {}",
                        source.class_id, source.acquisition_source
                    ));
                }
            }
        },
    );
}

pub(super) fn execute(
    engine: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> FormResult<PlayResult> {
    match value(f, "op")? {
        "repose_declare" => Ok(engine.declare_repose_check(
            d,
            value(f, "source")?,
            f.contains_key("actual_free_action"),
            f.contains_key("before_roll"),
        )?),
        "repose_clear" => Ok(engine.clear_repose_check(d)?),
        _ => Err(FormError::invalid_field("Unknown Repose operation")),
    }
}
