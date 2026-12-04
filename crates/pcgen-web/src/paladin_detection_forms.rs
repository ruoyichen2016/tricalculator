//! PHB Paladin Detect Evil scene facts and concentration controls.
use super::{
    form_spec::{FieldBuilder, FieldDef as F, FormCtx, FormSpec},
    forms::{number, value},
};
use pcgen_core::tactics::{EvilAura, EvilAuraKind};
use pcgen_engine::{class_play::PlayResult, CharacterDraft, Engine};
use std::collections::BTreeMap;

const AURA_FIELDS: &[F<'static>] = &[
    F::Text("Aura identity", "id"),
    F::Text("Scene/rule evidence", "source"),
    F::Num("Ordinary evil creature HD", "creature"),
    F::Num("Undead HD", "undead"),
    F::Num("Evil outsider HD", "outsider"),
    F::Num("Cleric of evil deity level", "cleric"),
    F::Num("Evil spell/item caster level", "magic"),
    F::NumVal("Distance in feet", "distance", "0"),
    F::NumVal("Stone thickness in inches", "stone", "0"),
    F::NumVal("Metal thickness in inches", "metal", "0"),
    F::NumVal("Wood/dirt thickness in inches", "wood", "0"),
    F::Check("Within the current cone", "cone"),
    F::Check("Aura source in line of sight", "sight"),
    F::Check("Blocked by lead sheet", "lead"),
];

fn add_aura_fields(form: FormSpec) -> FormSpec {
    form.paragraph("Enter sourced evil aura facts. Leave unused aura IDs blank. For each aura enter every applicable category; ordinary danger, animals, traps and poison are not inherently evil. No school or spell-name identification is granted.")
        .for_each(0..4, |f, index| {
            f.details(format!("Aura {}", index + 1), |g| {
                g.prefixed(&format!("evil_{index}_"), AURA_FIELDS)
            })
        })
}

fn auras(f: &BTreeMap<String, String>) -> Result<Vec<EvilAura>, String> {
    let mut result = vec![];
    for index in 0..4 {
        let key = |suffix: &str| format!("evil_{index}_{suffix}");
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
            if let Some(level) = f.get(&key(suffix)).filter(|level| !level.trim().is_empty()) {
                categories.push((
                    kind,
                    level.parse().map_err(|_| "Invalid evil aura HD/level")?,
                ));
            }
        }
        result.push(EvilAura {
            id: id.into(),
            source: value(f, &key("source"))?.into(),
            categories,
            distance_feet: number(f, &key("distance"))?,
            within_cone: f.contains_key(&key("cone")),
            in_line_of_sight: f.contains_key(&key("sight")),
            stone_inches: number(f, &key("stone"))?,
            metal_inches: number(f, &key("metal"))?,
            lead_sheet: f.contains_key(&key("lead")),
            wood_or_dirt_inches: number(f, &key("wood"))?,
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
            ui.form(
                FormSpec::new("paladin_evil_residual", "Record residual evil aura")
                    .note("Record an ended source once. Reuse its aura identity in observations; the residual is dim and never an active power.")
                    .defs(&[
                        F::Text("Ended aura identity", "aura_id"),
                        F::Text("Evidence of source ending/destruction", "source"),
                        F::Num(
                            "Original power: 1 faint, 2 moderate, 3 strong, 4 overwhelming",
                            "power",
                        ),
                        F::Num("Source end second", "ended_at"),
                        F::Num("Duration d6 (frozen once)", "die"),
                    ]),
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
        for (index, _injury) in session
            .injuries
            .iter()
            .enumerate()
            .filter(|(_, injury)| injury.passed.is_none())
        {
            ui.form(
                FormSpec::new("paladin_detect_injury", "Resolve injury concentration")
                    .number("Pending injury index", "index", index.to_string())
                    .number("Concentration d20", "die", ""),
            );
        }
        let study = FormSpec::new("paladin_detect_study", "Study next round (standard action)")
            .text("Study area identity", "area", &session.area)
            .defs(&[
                F::Num(
                    "Grappled/pinned maintenance Concentration d20 (only when applicable)",
                    "grapple_die",
                ),
                F::Check("SLA suppressed", "suppressed"),
            ])
            .when(session.guide_source.is_none(), |f| {
                f.text(
                    "Actual maintenance environmental checks (JSON array)",
                    "maintenance_environment",
                    "[]",
                )
            });
        ui.form(add_aura_fields(study));
        ui.action("paladin_detect_end", "End concentration");
    } else {
        let start = FormSpec::new(
            "paladin_detect_start",
            "Activate and report first round (standard action)",
        )
        .defs(&[
            F::Text("Study area identity", "area"),
            F::Num("Defensive Concentration d20 (optional)", "defensive_die"),
            F::Check(
                "Ordinary activation threats and interruptions resolved",
                "threats_resolved",
            ),
            F::Check("SLA suppressed", "suppressed"),
            F::TextVal(
                "Actual activation injuries (JSON array)",
                "activation_injuries",
                "[]",
            ),
            F::TextVal(
                "Actual environmental checks (JSON array)",
                "activation_environment",
                "[]",
            ),
        ]);
        ui.form(add_aura_fields(start));
    }
}

pub(super) fn execute(
    engine: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> Result<PlayResult, String> {
    match value(f, "op")? {
        "paladin_evil_residual" => engine.record_lingering_evil_aura(
            d,
            value(f, "aura_id")?,
            value(f, "source")?,
            number(f, "power")?,
            value(f, "ended_at")?
                .parse()
                .map_err(|_| "Invalid source end time")?,
            number(f, "die")?,
        ),
        "paladin_detect_start" => {
            let die = f
                .get("defensive_die")
                .filter(|die| !die.trim().is_empty())
                .map(|die| {
                    die.parse()
                        .map_err(|_| "Invalid defensive Concentration die")
                })
                .transpose()?;
            let injuries: Vec<pcgen_core::spelltheft::SpellLikeActivationInjury> =
                serde_json::from_str(
                    f.get("activation_injuries")
                        .map(String::as_str)
                        .unwrap_or("[]"),
                )
                .map_err(|error| format!("Invalid activation injuries: {error}"))?;
            let environment: Vec<pcgen_core::spelltheft::SpellLikeEnvironmentCheck> =
                serde_json::from_str(
                    f.get("activation_environment")
                        .map(String::as_str)
                        .unwrap_or("[]"),
                )
                .map_err(|error| format!("Invalid activation environment: {error}"))?;
            let auras = auras(f)?;
            engine.activate_paladin_detect_evil_with_context(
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
            )
        }
        "paladin_detect_study" => {
            let die = f
                .get("grapple_die")
                .filter(|die| !die.trim().is_empty())
                .map(|die| {
                    die.parse::<u32>()
                        .map_err(|_| "Invalid grapple maintenance d20")
                })
                .transpose()?;
            let environment: Vec<pcgen_core::spelltheft::SpellLikeEnvironmentCheck> =
                serde_json::from_str(
                    f.get("maintenance_environment")
                        .map(String::as_str)
                        .unwrap_or("[]"),
                )
                .map_err(|error| format!("Invalid maintenance environment: {error}"))?;
            engine.study_paladin_detect_evil_with_context(
                d,
                value(f, "area")?,
                &auras(f)?,
                f.contains_key("suppressed"),
                die,
                &environment,
            )
        }
        "paladin_detect_injury" => engine.resolve_detect_evil_injury(
            d,
            usize::try_from(number(f, "index")?).map_err(|_| "Invalid injury index")?,
            number(f, "die")?,
        ),
        "paladin_detect_end" => engine.end_paladin_detect_evil(d),
        _ => Err("Unknown Paladin detection operation".into()),
    }
}
