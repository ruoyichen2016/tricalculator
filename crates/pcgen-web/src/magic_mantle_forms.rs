//! Sourced Magic-mantle skill reconciliation; ordinary class-play persistence.
use super::form_spec::{FieldBuilder, FieldDef as F, FormCtx, FormSpec};
use pcgen_engine::CharacterDraft;

pub(super) fn render(out: &mut String, id: &str, d: &CharacterDraft) {
    let acquired = d
        .ardent_mantles
        .values()
        .any(|record| record.mantle.eq_ignore_ascii_case("Magic"))
        || d.divine_mind_mantles
            .values()
            .any(|record| record.mantle.eq_ignore_ascii_case("Magic"));
    if !acquired && d.magic_skill_reconciliations.is_empty() {
        return;
    }
    let mut ui = FormCtx::new(out, id, d.class_play.revision);
    ui.details_intro(
        "Magic mantle: original Use Magic Device purchases",
        "The acquired mantle grants native Use Magic Device class-skill treatment. This explicit current-draft operation adds ranks from complete actual prior cross-class point purchases. It grants no refunded or newly spendable skill points.",
        |ui| {
            if d.magic_skill_reconciliations.is_empty() {
                ui.form(
                    FormSpec::new(
                        "magic_mantle_umd_reconcile",
                        "Record the one-time sourced UMD rank adjustment",
                    )
                    .defs(&[
                        F::Num(
                            "All actual prior UMD points paid at the cross-class rate",
                            "prior_points",
                        ),
                        F::Text("Original purchase and acquisition evidence", "source"),
                        F::Check(
                            "These are the complete actual prior cross-class UMD purchases; none was already converted",
                            "complete_actual_purchases",
                        ),
                    ])
                    .footer("Requires an original native rank entry. A complete ordered build history records a separate current-level adjustment after the original purchases; it must reproduce those original ranks exactly. Racial-HD ceilings and Use Psionic Device still require separate integration."),
                );
            }
            for record in &d.magic_skill_reconciliations {
                ui.p(format!(
                    "{}: original {} ranks, prior cross-class points {}, added {}, resulting {} ranks at character level {}. {}",
                    record.skill,
                    record.original_ranks,
                    record.prior_cross_class_points,
                    record.additional_ranks,
                    record.resulting_ranks,
                    record.character_level,
                    record.source
                ));
                for (class, source) in &record.mantle_sources {
                    ui.p(format!("Magic mantle source {class}: {source}"));
                }
            }
        },
    );
}
