//! PHB Paladin Detect Evil scene facts and concentration controls.
use super::{
    detection_cone_forms::{
        activation_injuries_json, append_barrier_thickness_fields, env_checks_json, opt_u32,
        parse_barriers, parse_index, render_end_action, render_pending_injuries,
        render_residual_aura_form, start_activation_form, study_round_form, InjuryCopyStyle,
        MaintenanceEnvPlacement, PendingInjurySpec, ResidualAuraSpec, StartActivationSpec,
        StartContextLayout, StudyRoundSpec, PALADIN_BARRIER_LABELS,
    },
    form_spec::{FieldBuilder, FieldDef as F, FormCtx, FormSpec},
    forms::{number, value, FormError, FormResult},
};
use pcgen_core::tactics::{EvilAura, EvilAuraKind};
use pcgen_engine::{class_play::PlayResult, CharacterDraft, Engine};
use std::collections::BTreeMap;

const AURA_LEADING_FIELDS: &[F<'static>] = &[
    F::Text("Aura identity", "id"),
    F::Text("Scene/rule evidence", "source"),
    F::Num("Ordinary evil creature HD", "creature"),
    F::Num("Undead HD", "undead"),
    F::Num("Evil outsider HD", "outsider"),
    F::Num("Cleric of evil deity level", "cleric"),
    F::Num("Evil spell/item caster level", "magic"),
    F::NumVal("Distance in feet", "distance", "0"),
];

const AURA_TRAILING_FIELDS: &[F<'static>] = &[
    F::Check("Within the current cone", "cone"),
    F::Check("Aura source in line of sight", "sight"),
    F::Check("Blocked by lead sheet", "lead"),
];

fn add_aura_fields(form: FormSpec) -> FormSpec {
    form.paragraph("Enter sourced evil aura facts. Leave unused aura IDs blank. For each aura enter every applicable category; ordinary danger, animals, traps and poison are not inherently evil. No school or spell-name identification is granted.")
        .for_each(0..4, |f, index| {
            let prefix = format!("evil_{index}_");
            f.details(format!("Aura {}", index + 1), |g| {
                let g = g.prefixed(&prefix, AURA_LEADING_FIELDS);
                let g = append_barrier_thickness_fields(g, &prefix, PALADIN_BARRIER_LABELS);
                g.prefixed(&prefix, AURA_TRAILING_FIELDS)
            })
        })
}

fn auras(f: &BTreeMap<String, String>) -> FormResult<Vec<EvilAura>> {
    let mut result = vec![];
    for index in 0..4 {
        let prefix = format!("evil_{index}_");
        let key = |suffix: &str| format!("{prefix}{suffix}");
        let id = f.get(&key("id")).map(String::as_str).unwrap_or("").trim();
        if id.is_empty() {
            continue;
        }
        let mut categories = vec![];
        for (suffix, kind) in [
            ("creature", EvilAuraKind::Creature),
            ("undead", EvilAuraKind::Undead),
            ("outsider", EvilAuraKind::Outsider),
            ("cleric", EvilAuraKind::EvilCleric),
            ("magic", EvilAuraKind::Magic),
        ] {
            if let Some(level) = opt_u32(f, &key(suffix), "Invalid evil aura HD/level")? {
                categories.push((kind, level));
            }
        }
        let source = value(f, &key("source"))?.into();
        let distance_feet = number(f, &key("distance"))?;
        let barriers = parse_barriers(f, &prefix)?;
        result.push(EvilAura {
            id: id.into(),
            source,
            categories,
            distance_feet,
            within_cone: f.contains_key(&key("cone")),
            in_line_of_sight: f.contains_key(&key("sight")),
            stone_inches: barriers.stone_inches,
            metal_inches: barriers.metal_inches,
            lead_sheet: barriers.lead_sheet,
            wood_or_dirt_inches: barriers.wood_or_dirt_inches,
        });
    }
    Ok(result)
}

pub(super) fn render(out: &mut String, id: &str, d: &CharacterDraft) {
    if d.level_in_class("Paladin") == 0
        && d.class_play.combat.tactics.paladin_evil_detection.is_none()
    {
        return;
    }
    let mut ui = FormCtx::new(out, id, d.class_play.revision);
    ui.details_intro(
        "Paladin Detect Evil",
        "At-will spell-like detection, 60-foot cone. Activation and each later concentration round spend a standard action. First round: presence; second: count and strongest power; third: power and location, or direction without sight. Overwhelming evil may stun the observer.",
        |ui| {
            render_residual_aura_form(
                ui,
                ResidualAuraSpec {
                    details_summary: None,
                    details_intro: "",
                    op: "paladin_evil_residual",
                    submit: "Record residual evil aura",
                    form_note: Some(
                        "Record an ended source once. Reuse its aura identity in observations; the residual is dim and never an active power.",
                    ),
                    id_label: "Ended aura identity",
                    fields: &[
                        F::Text("Evidence of source ending/destruction", "source"),
                        F::Num(
                            "Original power: 1 faint, 2 moderate, 3 strong, 4 overwhelming",
                            "power",
                        ),
                        F::Num("Source end second", "ended_at"),
                        F::Num("Duration d6 (frozen once)", "die"),
                    ],
                },
            );
            render_session_or_start(ui, d);
        },
    );
}

fn render_session_or_start(ui: &mut FormCtx, d: &CharacterDraft) {
    if let Some(session) = &d.class_play.combat.tactics.paladin_evil_detection {
        if session.guide_source.is_some() {
            ui.p("Guide Magic maintains Detect Evil. Study reports use no shaman standard action or grapple/injury check; original duration, Paladin eligibility and staged aura consequences remain. Ownership handover is in Spirit Shaman controls.");
        }
        ui.p(format!(
            "Round {}; caster level {}; next study at second {}; expires at {}.",
            session.rounds, session.caster_level, session.next_study, session.expires
        ));
        render_pending_injuries(
            ui,
            &session.injuries,
            PendingInjurySpec {
                op: "paladin_detect_injury",
                submit: "Resolve injury concentration",
                index_label: "Pending injury index",
                index_field: "index",
                style: InjuryCopyStyle::Plain,
            },
        );
        ui.form(study_round_form(
            StudyRoundSpec {
                op: "paladin_detect_study",
                submit: "Study next round (standard action)",
                area_label: "Study area identity",
                area_value: &session.area,
                grapple_label:
                    "Grappled/pinned maintenance Concentration d20 (only when applicable)",
                standard_available_label: None,
                suppressed_label: "SLA suppressed",
                suppressed_field: "suppressed",
                guided: session.guide_source.is_some(),
                env_placement: MaintenanceEnvPlacement::AfterChecks,
            },
            add_aura_fields,
        ));
        render_end_action(ui, "paladin_detect_end", "End concentration");
    } else {
        ui.form(start_activation_form(
            StartActivationSpec {
                op: "paladin_detect_start",
                submit: "Activate and report first round (standard action)",
                area_label: "Study area identity",
                defensive_label: "Defensive Concentration d20 (optional)",
                suppressed_label: "SLA suppressed",
                suppressed_field: "suppressed",
                layout: StartContextLayout::ChecksBeforeJson,
            },
            add_aura_fields,
        ));
    }
}

pub(super) fn execute(
    engine: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> FormResult<PlayResult> {
    match value(f, "op")? {
        "paladin_evil_residual" => Ok(engine.record_lingering_evil_aura(
            d,
            value(f, "aura_id")?,
            value(f, "source")?,
            number(f, "power")?,
            value(f, "ended_at")?
                .parse()
                .map_err(|_| FormError::invalid_field("Invalid source end time"))?,
            number(f, "die")?,
        )?),
        "paladin_detect_start" => {
            let die = opt_u32(f, "defensive_die", "Invalid defensive Concentration die")?;
            let injuries =
                activation_injuries_json(f, "activation_injuries", "Invalid activation injuries")?;
            let environment = env_checks_json(
                f,
                "activation_environment",
                "Invalid activation environment",
            )?;
            let auras = auras(f)?;
            Ok(engine.activate_paladin_detect_evil_with_context(
                d,
                pcgen_engine::paladin_detection::PaladinDetectEvilRequest {
                    area: value(f, "area")?,
                    auras: &auras,
                    suppressed: f.contains_key("suppressed"),
                    defensive_die: die,
                    threats_resolved: f.contains_key("threats_resolved"),
                    injuries: &injuries,
                    environment: &environment,
                },
            )?)
        }
        "paladin_detect_study" => {
            let die = opt_u32(f, "grapple_die", "Invalid grapple maintenance d20")?;
            let environment = env_checks_json(
                f,
                "maintenance_environment",
                "Invalid maintenance environment",
            )?;
            Ok(engine.study_paladin_detect_evil_with_context(
                d,
                value(f, "area")?,
                &auras(f)?,
                f.contains_key("suppressed"),
                die,
                &environment,
            )?)
        }
        "paladin_detect_injury" => Ok(engine.resolve_detect_evil_injury(
            d,
            parse_index(f, "index", "Invalid injury index")?,
            number(f, "die")?,
        )?),
        "paladin_detect_end" => Ok(engine.end_paladin_detect_evil(d)?),
        _ => Err(FormError::invalid_field(
            "Unknown Paladin detection operation",
        )),
    }
}
