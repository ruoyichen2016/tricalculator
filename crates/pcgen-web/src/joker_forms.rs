//! Ordinary read-only forms; all arithmetic and class rules live in the engine.
use super::form_spec::{paragraph, FieldBuilder, FormSpec, SectionSpec, StatusList, TableSpec};
use super::*;
use axum::Form;
use pcgen_engine::spell_features::{deity_favor, DeityFavorRequest};
use pcgen_engine_cases::EngineCasesExt;
use std::{collections::BTreeMap, fmt::Write};

const DEITY_FAVOR_FIELDS: &[(&str, &str, u32)] = &[
    ("class_level", "Actual Favored Soul level", 4),
    ("spell_level", "Favored Soul spell level", 6),
    ("allies", "Affected allies", 4),
    ("chosen", "Chosen allies", 1),
    ("spell_hp", "Temporary HP from spell itself", 0),
    ("spell_duration", "Spell temporary HP duration (rounds)", 0),
];

fn render(state: &AppState, id: &str, f: &BTreeMap<String, String>) -> String {
    let mut out = ui::start(
        ui::Page::Cases,
        id,
        "The Joker stress case",
        "Class progression, casting type and temporary hit points.",
        &[],
    );
    let q = ui::id_query(id);
    let _ = write!(
        out,
        "<p class=\"sub-nav\"><a href=\"/cases{q}\">← All cases</a> <a href=\"/classes{q}\">All class levels</a> <a href=\"/incarnum{q}\">Warforged case</a> <a href=\"/martial{q}\">Shadow Pounce case</a></p>"
    );
    paragraph(
        &mut out,
        "Read-only analysis of the supplied forum build. Missing history is not treated as satisfied prerequisites.",
    );
    let result = (|| -> forms::FormResult<()> {
        let e = cached_engine(
            state,
            &state
                .config
                .cohort_root
                .join(super::DEFAULT_RULE_PROFILE_REL),
        )?;
        let c = pcgen_engine_cases::cases::joker_case()?;
        let r = e.audit_joker_case(c);
        for message in &r.errors {
            ui::notice(&mut out, message, true);
        }
        let mut table = TableSpec::new([
            "Character level",
            "FS casting contributions",
            "Rejected advancements",
        ]);
        for row in r.milestones {
            table = table.row([
                row.level.to_string(),
                row.favored_soul_casting_level.to_string(),
                row.rejected_advancements.len().to_string(),
            ]);
        }
        table.render(&mut out);
        paragraph(
            &mut out,
            "Totals retain invalid levels for diagnosis. They do not describe a legal character.",
        );
        StatusList::from_items(r.limits).render_list(&mut out);

        SectionSpec::new("deity-favor", "Deity's Favor boundary probe")
            .intro("Assumes the replacement feature is selected and all selected recipients are affected allies. This resolves one use; previous temporary HP pools are not added.")
            .render(&mut out, |out| {
                let mut form = FormSpec::new("joker_replay", "Resolve one use")
                    .action("/joker")
                    .hidden("submitted", "1");
                for &(key, label, default) in DEITY_FAVOR_FIELDS {
                    let val = f
                        .get(key)
                        .map(String::as_str)
                        .filter(|v| !v.is_empty())
                        .map(str::to_string)
                        .unwrap_or_else(|| default.to_string());
                    form = form.number(label, key, val);
                }
                form.render(out, id, 0);
            });
        let value = |key: &str, default: u32| -> forms::FormResult<u32> {
            f.get(key)
                .map(|v| {
                    v.parse()
                        .map_err(|_| forms::FormError::invalid_field(format!("Invalid {key}")))
                })
                .unwrap_or(Ok(default))
        };
        match deity_favor(DeityFavorRequest {
            actual_class_level: value("class_level", 4)?,
            selected: true,
            spell_class: "Favored Soul",
            spell_level: value("spell_level", 6)?,
            affected_allies: value("allies", 4)?,
            chosen_allies: value("chosen", 1)?,
            spell_temporary_hp: value("spell_hp", 0)?,
            spell_duration_rounds: value("spell_duration", 0)?,
        }) {
            Ok(b) => paragraph(
                &mut out,
                &format!(
                    "{} temporary HP; {} rounds; {} recipient(s).",
                    b.temporary_hp, b.duration_rounds, b.recipients
                ),
            ),
            Err(err) => ui::notice_form_error(&mut out, &forms::FormError::from(err)),
        }
        Ok(())
    })();
    if let Err(err) = result {
        ui::notice_form_error(&mut out, &err);
    }
    ui::finish(
        &mut out,
        "Spellguard requires a defensive personal arcane spell; this rider does not change spell type.",
    );
    out
}

pub(super) async fn page(
    State(state): State<AppState>,
    Query(q): Query<BTreeMap<String, String>>,
) -> axum::response::Response {
    let id = q.get("id").cloned().unwrap_or_default();
    ui::render_blocking(
        ui::Page::Cases,
        id.clone(),
        "The Joker stress case",
        move || {
            let empty = BTreeMap::new();
            let active = if q.contains_key("submitted") {
                &q
            } else {
                &empty
            };
            render(&state, &id, active)
        },
    )
    .await
}

pub(super) async fn replay(
    Form(mut f): Form<BTreeMap<String, String>>,
) -> axum::response::Response {
    f.remove("revision");
    f.remove("op");
    super::flash::redirect_form_map("/joker", f)
}
