//! Sourced Magic-mantle skill reconciliation; ordinary class-play persistence.
use super::{
    forms::{begin, checked, input},
    ui::escape,
};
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
    out.push_str("<details><summary>Magic mantle: original Use Magic Device purchases</summary><p>The acquired mantle grants native Use Magic Device class-skill treatment. This explicit current-draft operation adds ranks from complete actual prior cross-class point purchases. It grants no refunded or newly spendable skill points.</p>");
    if d.magic_skill_reconciliations.is_empty() {
        begin(out, id, d.class_play.revision, "magic_mantle_umd_reconcile");
        input(
            out,
            "All actual prior UMD points paid at the cross-class rate",
            "prior_points",
            "",
            "number",
        );
        input(
            out,
            "Original purchase and acquisition evidence",
            "source",
            "",
            "text",
        );
        checked(out,"These are the complete actual prior cross-class UMD purchases; none was already converted","complete_actual_purchases",false);
        out.push_str("<p>Requires an original native rank entry. A complete ordered build history records a separate current-level adjustment after the original purchases; it must reproduce those original ranks exactly. Racial-HD ceilings and Use Psionic Device still require separate integration.</p><button>Record the one-time sourced UMD rank adjustment</button></form>");
    }
    for record in &d.magic_skill_reconciliations {
        out.push_str(&format!("<p>{}: original {} ranks, prior cross-class points {}, added {}, resulting {} ranks at character level {}. {}</p>",escape(&record.skill),record.original_ranks,record.prior_cross_class_points,record.additional_ranks,record.resulting_ranks,record.character_level,escape(&record.source)));
        for (class, source) in &record.mantle_sources {
            out.push_str(&format!(
                "<p>Magic mantle source {}: {}</p>",
                escape(class),
                escape(source)
            ));
        }
    }
    out.push_str("</details>");
}
