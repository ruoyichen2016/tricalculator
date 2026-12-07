//! Read-only stress replay: ordinary English forms, shared engine rules, no encounter writes.
use super::form_spec::{
    paragraph, DetailsSpec, FieldBuilder, FormSpec, SectionSpec, StatusList, TableSpec,
};
use super::ui::escape;
use super::*;
use axum::Form;
use pcgen_engine_cases::{martial_case::MartialCaseReport, EngineCasesExt};
use std::{collections::BTreeMap, fmt::Write};

const MARTIAL_CHECKS: &[(&str, &str)] = &[
    ("flanking", "Target flanked"),
    ("precision_immune", "Target immune to precision damage"),
    ("fire_immune", "Target immune to fire"),
    (
        "mic",
        "Use MIC Deadly Precision (+1d6); otherwise Complete Adventurer (+2d6 sneak only)",
    ),
    ("occupied", "Teleport destination occupied"),
    ("unseen", "Target not visible before teleport"),
    ("no_nightstick", "No Nightstick"),
];

fn render(state: &AppState, id: &str, f: &BTreeMap<String, String>) -> String {
    let mut out = super::ui::start(
        super::ui::Page::Cases,
        id,
        "Martial stress replay",
        "Full class progression first; then audit the proposed combination.",
        &[],
    );
    SectionSpec::new("martial-replay", "Shadow pounce / Ruby Knight Vindicator").render(
        &mut out,
        |out| {
            let _ = write!(
                out,
                "<p>This is a read-only case study, not a saved character or a certified legal build. <a href=\"/cases?case=shadow-pounce&id={}\">Back to case overview</a> · <a href=\"/classes?id={}\">Read the full class progressions</a>.</p>",
                super::ui::url(id),
                super::ui::url(id),
            );
            FormSpec::new("martial_replay", "Recalculate case")
                .action("/martial")
                .hidden("submitted", "1")
                .checked(
                    "Target denied Dexterity",
                    "denied_dex",
                    f.is_empty() || f.contains_key("denied_dex"),
                )
                .for_each(MARTIAL_CHECKS, |form, &(name, label)| {
                    form.checked(label, name, f.contains_key(name))
                })
                .number(
                    "Fire resistance",
                    "resistance",
                    f.get("resistance").map(String::as_str).unwrap_or("0"),
                )
                .number(
                    "Distance for each teleport (feet)",
                    "distance",
                    f.get("distance").map(String::as_str).unwrap_or("50"),
                )
                .render(out, id, 0);
        },
    );
    match evaluate_martial_case(state, f) {
        Err(e) => super::ui::notice_form_error(&mut out, &e),
        Ok(r) => render_martial_report(&mut out, &r),
    }
    super::ui::finish(
        &mut out,
        "Rules and resources are evaluated by the engine; the forum numbers are not inputs",
    );
    out
}

fn evaluate_martial_case(
    state: &AppState,
    f: &BTreeMap<String, String>,
) -> forms::FormResult<MartialCaseReport> {
    let mut c = pcgen_engine_cases::cases::shadow_pounce_case()?.clone();
    if !f.is_empty() {
        c.plan.denied_dex = f.contains_key("denied_dex");
    }
    c.plan.flanking = f.contains_key("flanking");
    c.plan.precision_immune = f.contains_key("precision_immune");
    c.plan.fire_immune = f.contains_key("fire_immune");
    c.plan.deadly_precision_mic = f.contains_key("mic");
    c.plan.teleport_destination_clear = !f.contains_key("occupied");
    c.plan.target_visible_before = !f.contains_key("unseen");
    c.plan.nightstick = !f.contains_key("no_nightstick");
    c.plan.fire_resistance = f.get("resistance").map_or(Ok(0), |n| {
        n.parse::<u32>().map_err(|_| {
            forms::FormError::invalid_field("Fire resistance must be a nonnegative integer")
        })
    })?;
    c.plan.teleport_distance_feet = f.get("distance").map_or(Ok(50), |n| {
        n.parse::<u32>().map_err(|_| {
            forms::FormError::invalid_field("Teleport distance must be a nonnegative integer")
        })
    })?;
    let engine = cached_engine(
        state,
        &state
            .config
            .cohort_root
            .join(super::DEFAULT_RULE_PROFILE_REL),
    )?;
    Ok(engine.audit_martial_case(&c))
}

fn render_martial_report(out: &mut String, r: &MartialCaseReport) {
    SectionSpec::new("martial-audit", "Build audit").render(out, |out| {
        paragraph(
            out,
            &format!(
                "BAB {}. Base saves: {:?}.",
                r.base_attack_bonus, r.base_saves
            ),
        );
        StatusList::from_items(
            r.build_errors
                .iter()
                .chain(&r.training.errors)
                .chain(&r.unresolved)
                .cloned(),
        )
        .render_list(out);
        let mut table = TableSpec::new([
            "Track",
            "Initiator level",
            "Known capacity",
            "Readied",
            "Stances",
        ]);
        for (n, t) in &r.training.tracks {
            table = table.row([
                n.clone(),
                t.initiator_level.to_string(),
                t.known_capacity.to_string(),
                t.readied_capacity.to_string(),
                t.stance_capacity.to_string(),
            ]);
        }
        table.render(out);
        out.push_str("<h3>Ordinary action rules</h3>");
        for e in &r.action_rules_probe.errors {
            super::ui::notice(out, e, true);
        }
    });
    SectionSpec::new("martial-probe", "Counterfactual resource probe")
        .intro("This separately assumes free Divine Impetus and removes the illegal Greater Divine Surge selection. It does not validate the character.")
        .render(out, |out| {
            StatusList::from_items(r.resource_probe_assumptions.iter().cloned()).render_list(out);
            let p = &r.resource_probe;
            paragraph(
                out,
                &format!(
                    "{} full attacks; {} main-hand and {} off-hand attacks; {} turning attempts remain.",
                    p.full_attacks, p.main_attacks, p.off_attacks, p.turning_remaining
                ),
            );
            paragraph(
                out,
                &format!(
                    "One full attack: main {:?}; off {:?}.",
                    p.main_attack_bonuses, p.off_attack_bonuses
                ),
            );
            if let Some(avg) = p.all_hit_average {
                paragraph(
                    out,
                    &format!(
                        "Conditional all-hit damage: {}–{}; mean {:.1}. No attack rolls or criticals are simulated.",
                        p.hit_damage_min, p.hit_damage_max, avg
                    ),
                );
            }
            for e in &p.errors {
                super::ui::notice(out, e, true);
            }
            StatusList::from_items(p.damage_notes.iter().cloned()).render_paragraphs(out);
            DetailsSpec::new("Action ledger").render(out, |out| {
                out.push_str("<ol>");
                for n in &p.log {
                    let _ = write!(out, "<li>{}</li>", escape(n));
                }
                out.push_str("</ol>");
            });
        });
}

pub(super) async fn page(
    State(state): State<AppState>,
    Query(q): Query<BTreeMap<String, String>>,
) -> axum::response::Response {
    let id = q.get("id").cloned().unwrap_or_default();
    super::ui::render_blocking(
        super::ui::Page::Cases,
        id.clone(),
        "Martial stress replay",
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
    super::flash::redirect_form_map("/martial", f)
}
