//! PHB Paladin Detect Evil scene facts and concentration controls.
use super::forms::{begin, checked, input, number, value};
use pcgen_core::tactics::{EvilAura, EvilAuraKind};
use pcgen_engine::{class_play::PlayResult, CharacterDraft, Engine};
use std::collections::BTreeMap;
fn aura_inputs(out: &mut String) {
    out.push_str("<p>Enter sourced evil aura facts. Leave unused aura IDs blank. For each aura enter every applicable category; ordinary danger, animals, traps and poison are not inherently evil. No school or spell-name identification is granted.</p>");
    for index in 0..4 {
        out.push_str(&format!("<details><summary>Aura {}</summary>", index + 1));
        let key = |suffix: &str| format!("evil_{index}_{suffix}");
        input(out, "Aura identity", &key("id"), "", "text");
        input(out, "Scene/rule evidence", &key("source"), "", "text");
        for (label, suffix) in [
            ("Ordinary evil creature HD", "creature"),
            ("Undead HD", "undead"),
            ("Evil outsider HD", "outsider"),
            ("Cleric of evil deity level", "cleric"),
            ("Evil spell/item caster level", "magic"),
        ] {
            input(out, label, &key(suffix), "", "number");
        }
        for (label, suffix, default) in [
            ("Distance in feet", "distance", "0"),
            ("Stone thickness in inches", "stone", "0"),
            ("Metal thickness in inches", "metal", "0"),
            ("Wood/dirt thickness in inches", "wood", "0"),
        ] {
            input(out, label, &key(suffix), default, "number");
        }
        for (label, suffix) in [
            ("Within the current cone", "cone"),
            ("Aura source in line of sight", "sight"),
            ("Blocked by lead sheet", "lead"),
        ] {
            checked(out, label, &key(suffix), false);
        }
        out.push_str("</details>");
    }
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
    out.push_str("<details><summary>Paladin Detect Evil</summary><p>At-will spell-like detection, 60-foot cone. Activation and each later concentration round spend a standard action. First round: presence; second: count and strongest power; third: power and location, or direction without sight. Overwhelming evil may stun the observer.</p>");
    begin(out, id, d.class_play.revision, "paladin_evil_residual");
    out.push_str("<p>Record an ended source once. Reuse its aura identity in observations; the residual is dim and never an active power.</p>");
    for (label, key, default, kind) in [
        ("Ended aura identity", "aura_id", "", "text"),
        (
            "Evidence of source ending/destruction",
            "source",
            "",
            "text",
        ),
        (
            "Original power: 1 faint, 2 moderate, 3 strong, 4 overwhelming",
            "power",
            "",
            "number",
        ),
        ("Source end second", "ended_at", "", "number"),
        ("Duration d6 (frozen once)", "die", "", "number"),
    ] {
        input(out, label, key, default, kind);
    }
    out.push_str("<button>Record residual evil aura</button></form>");
    if let Some(session) = &d.class_play.combat.tactics.paladin_evil_detection {
        if session.guide_source.is_some() {
            out.push_str("<p>Guide Magic maintains Detect Evil. Study reports use no shaman standard action or grapple/injury check; original duration, Paladin eligibility and staged aura consequences remain. Ownership handover is in Spirit Shaman controls.</p>");
        }
        out.push_str(&format!(
            "<p>Round {}; caster level {}; next study at second {}; expires at {}.</p>",
            session.rounds, session.caster_level, session.next_study, session.expires
        ));
        for (index, _injury) in session
            .injuries
            .iter()
            .enumerate()
            .filter(|(_, injury)| injury.passed.is_none())
        {
            begin(out, id, d.class_play.revision, "paladin_detect_injury");
            input(
                out,
                "Pending injury index",
                "index",
                &index.to_string(),
                "number",
            );
            input(out, "Concentration d20", "die", "", "number");
            out.push_str("<button>Resolve injury concentration</button></form>");
        }
        begin(out, id, d.class_play.revision, "paladin_detect_study");
        input(out, "Study area identity", "area", &session.area, "text");
        input(
            out,
            "Grappled/pinned maintenance Concentration d20 (only when applicable)",
            "grapple_die",
            "",
            "number",
        );
        checked(out, "SLA suppressed", "suppressed", false);
        if session.guide_source.is_none() {
            input(
                out,
                "Actual maintenance environmental checks (JSON array)",
                "maintenance_environment",
                "[]",
                "text",
            );
        }
        aura_inputs(out);
        out.push_str("<button>Study next round (standard action)</button></form>");
        begin(out, id, d.class_play.revision, "paladin_detect_end");
        out.push_str("<button>End concentration</button></form>");
    } else {
        begin(out, id, d.class_play.revision, "paladin_detect_start");
        input(out, "Study area identity", "area", "", "text");
        input(
            out,
            "Defensive Concentration d20 (optional)",
            "defensive_die",
            "",
            "number",
        );
        checked(
            out,
            "Ordinary activation threats and interruptions resolved",
            "threats_resolved",
            false,
        );
        checked(out, "SLA suppressed", "suppressed", false);
        input(
            out,
            "Actual activation injuries (JSON array)",
            "activation_injuries",
            "[]",
            "text",
        );
        input(
            out,
            "Actual environmental checks (JSON array)",
            "activation_environment",
            "[]",
            "text",
        );
        aura_inputs(out);
        out.push_str("<button>Activate and report first round (standard action)</button></form>");
    }
    out.push_str("</details>");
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
            engine.activate_paladin_detect_evil_with_context(
                d,
                value(f, "area")?,
                &auras(f)?,
                f.contains_key("suppressed"),
                die,
                f.contains_key("threats_resolved"),
                &injuries,
                &environment,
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
