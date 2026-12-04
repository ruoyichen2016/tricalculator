//! English controls for native Detect Spirits cone observations.
use super::forms::{begin, checked, input, number, value};
use pcgen_core::spirit_shaman::{SpiritEvidenceKind, SpiritObservation};
use pcgen_engine::{class_play::PlayResult, CharacterDraft, Engine};
use std::collections::BTreeMap;
fn observation_inputs(out: &mut String, d: &CharacterDraft) {
    out.push_str("<p>Include every known spirit in the studied cone. Record actual geometry, barriers and sight; invisibility does not erase its aura, and detecting an aura does not grant vision or remove attack concealment. Additional spirit categories require their actual source.</p>");
    for (index, (target, actor)) in d.class_play.scene.actors.iter().enumerate() {
        if target == "self"
            || actor.dead
            || actor.body == pcgen_core::class_play::TargetBody::Object
        {
            continue;
        }
        let key = |suffix: &str| format!("spirit_observe_{index}_{suffix}");
        out.push_str(&format!(
            "<details><summary>{}</summary>",
            super::ui::escape(target)
        ));
        out.push_str(&format!(
            "<label><input type=checkbox name=\"{}\">This actor is within the studied cone</label>",
            key("cone")
        ));
        checked(out, "Actor actually in line of sight", &key("sight"), false);
        checked(out, "Blocked by a lead sheet", &key("lead"), false);
        for (label, suffix) in [
            ("Stone barrier inches", "stone"),
            ("Metal barrier inches", "metal"),
            ("Wood/dirt barrier inches", "wood"),
        ] {
            input(out, label, &key(suffix), "0", "number");
        }
        input(
            out,
            "Cone/barrier/sight evidence",
            &key("source"),
            "",
            "text",
        );
        out.push_str(&format!("<label>Additional spirit category<select name=\"{}\"><option value=\"\">Creature type/subtype only</option><option value=\"astral\">Astral form/body</option><option value=\"folk\">Spirit folk</option><option value=\"telthor\">Telthor</option><option value=\"spell\">Spell-created spirit</option></select></label>",key("category")));
        input(
            out,
            "Additional category evidence",
            &key("extra_source"),
            "",
            "text",
        );
        out.push_str("</details>");
    }
    for (index, (identity, residual)) in
        d.class_play.spirit.spirit_residual_auras.iter().enumerate()
    {
        if residual.expires <= d.class_play.scene.encounter.seconds {
            continue;
        }
        let key = |suffix: &str| format!("spirit_residual_observe_{index}_{suffix}");
        out.push_str(&format!("<details><summary>Dim residual {}</summary><p>Fixed location ({},{}), {:?}; expires at {}.</p>",super::ui::escape(identity),residual.x,residual.y,residual.plane,residual.expires));
        checked(
            out,
            "Residual location is within the studied cone",
            &key("cone"),
            false,
        );
        checked(
            out,
            "Residual location is in line of sight",
            &key("sight"),
            false,
        );
        checked(out, "Blocked by lead sheet", &key("lead"), false);
        for (label, suffix) in [
            ("Stone barrier inches", "stone"),
            ("Metal barrier inches", "metal"),
            ("Wood/dirt barrier inches", "wood"),
        ] {
            input(out, label, &key(suffix), "0", "number");
        }
        input(
            out,
            "Current cone/barrier/sight evidence",
            &key("source"),
            "",
            "text",
        );
        out.push_str("</details>");
    }
}
fn observations(
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> Result<Vec<SpiritObservation>, String> {
    let mut result = Vec::new();
    for (index, (target, actor)) in d.class_play.scene.actors.iter().enumerate() {
        if target == "self"
            || actor.dead
            || actor.body == pcgen_core::class_play::TargetBody::Object
        {
            continue;
        }
        let key = |suffix: &str| format!("spirit_observe_{index}_{suffix}");
        if !f.contains_key(&key("cone")) {
            continue;
        }
        let kind = match f.get(&key("category")).map(String::as_str).unwrap_or("") {
            "" => None,
            "astral" => Some(SpiritEvidenceKind::AstralFormOrBody),
            "folk" => Some(SpiritEvidenceKind::SpiritFolk),
            "telthor" => Some(SpiritEvidenceKind::Telthor),
            "spell" => Some(SpiritEvidenceKind::SpellCreatedSpirit),
            _ => return Err("Unknown additional spirit category".into()),
        };
        let additional = kind
            .map(|kind| value(f, &key("extra_source")).map(|source| (kind, source.into())))
            .transpose()?;
        result.push(SpiritObservation {
            target: target.clone(),
            source: value(f, &key("source"))?.into(),
            within_cone: true,
            in_line_of_sight: f.contains_key(&key("sight")),
            stone_inches: number(f, &key("stone"))?,
            metal_inches: number(f, &key("metal"))?,
            wood_or_dirt_inches: number(f, &key("wood"))?,
            lead_sheet: f.contains_key(&key("lead")),
            additional,
        });
    }
    for (index, (identity, residual)) in
        d.class_play.spirit.spirit_residual_auras.iter().enumerate()
    {
        if residual.expires <= d.class_play.scene.encounter.seconds {
            continue;
        }
        let key = |suffix: &str| format!("spirit_residual_observe_{index}_{suffix}");
        if !f.contains_key(&key("cone")) {
            continue;
        }
        result.push(SpiritObservation {
            target: identity.clone(),
            source: value(f, &key("source"))?.into(),
            within_cone: true,
            in_line_of_sight: f.contains_key(&key("sight")),
            stone_inches: number(f, &key("stone"))?,
            metal_inches: number(f, &key("metal"))?,
            wood_or_dirt_inches: number(f, &key("wood"))?,
            lead_sheet: f.contains_key(&key("lead")),
            additional: None,
        });
    }
    Ok(result)
}
pub(super) fn render(out: &mut String, id: &str, d: &CharacterDraft) {
    if d.level_in_class("Spirit Shaman") < 3 && d.class_play.spirit.spirit_detection.is_none() {
        return;
    }
    if d.level_in_class("Spirit Shaman") >= 10 {
        for (kind, guided) in [
            (
                "detect_magic",
                d.class_play
                    .combat
                    .tactics
                    .spellthief_detect_magic
                    .as_ref()
                    .map(|session| session.guide_source.is_some()),
            ),
            (
                "detect_evil",
                d.class_play
                    .combat
                    .tactics
                    .paladin_evil_detection
                    .as_ref()
                    .map(|session| session.guide_source.is_some()),
            ),
        ] {
            if let Some(guided) = guided {
                out.push_str(&format!("<p>Guide Magic / {}: guide maintains concentration {}. Original duration and staged study remain.</p>",kind,guided));
                begin(
                    out,
                    id,
                    d.class_play.revision,
                    if guided {
                        "spirit_guide_class_resume"
                    } else {
                        "spirit_guide_class_assign"
                    },
                );
                input(out, "Actual detection kind", "detection", kind, "hidden");
                input(
                    out,
                    "Actual handover/assignment evidence",
                    "source",
                    "",
                    "text",
                );
                if guided {
                    input(
                        out,
                        "Shaman grapple/pin maintenance d20 if applicable",
                        "grapple_die",
                        "",
                        "number",
                    );
                    input(
                        out,
                        "Actual handover environmental checks (JSON array)",
                        "handover_environment",
                        "[]",
                        "text",
                    );
                    out.push_str("<button>Return own detection concentration (standard action)</button></form>");
                } else {
                    checked(out, "Guide Magic is suppressed", "suppressed", false);
                    out.push_str(
                        "<button>Assign guide to this detection (free action)</button></form>",
                    );
                }
            }
        }
    }
    if d.level_in_class("Spirit Shaman") >= 10
        || !d.class_play.spirit.guide_magic_suppressions.is_empty()
    {
        out.push_str("<details><summary>Guide Magic source suppression</summary><p>The supernatural ability can be suppressed; the internal guide is not a targetable creature. A lost concentration effect ends and does not return when suppression ends. Record each independent source separately.</p>");
        begin(out, id, d.class_play.revision, "spirit_guide_suppression");
        input(
            out,
            "Unique actual suppression-instance identity",
            "event",
            "",
            "text",
        );
        input(
            out,
            "Actual supernatural-source event evidence",
            "source",
            "",
            "text",
        );
        checked(
            out,
            "This source begins suppressing Guide Magic (uncheck only to end this exact instance)",
            "suppressed",
            true,
        );
        checked(
            out,
            "Actual source event has been resolved",
            "actual_event",
            false,
        );
        out.push_str("<button>Record Guide Magic source event</button></form>");
        for record in &d.class_play.spirit.guide_magic_suppressions {
            out.push_str(&format!("<p>Source {}; began {}; ended {:?}; interrupted spirit detections {}; interrupted Augment Familiar spells {}; interrupted Magic/Evil detections {}/{}; evidence {}.</p>",super::ui::escape(&record.event),record.started,record.ended.as_ref().map(|(seconds,_)|seconds),record.interrupted_detections.len(),record.interrupted_augments.len(),record.interrupted_magic.len(),record.interrupted_evil.len(),super::ui::escape(&record.source)));
        }
        out.push_str("</details>");
    }

    out.push_str("<p>Detect Spirits uses registered actual self Hit Dice as its default SLA caster level, adjusted for negative levels and Hamper Magic. Class spellcasting CL and level adjustment do not replace HD.</p>");
    out.push_str("<details><summary>Detect Spirits</summary><p>At-will spell-like 60-foot cone, concentration up to one minute per caster level. First round: presence; second: count/strongest; third: strength/location or direction without sight. A good observer may be stunned by an overwhelming active spirit. Dim residual auras never cause that stun. Complete cone discovery and Guide Magic remain incomplete.</p>");
    out.push_str("<details><summary>Record a destroyed spirit's lingering aura</summary>");
    begin(out, id, d.class_play.revision, "spirit_detect_residual");
    for (label, key, default, kind) in [
        (
            "Unique residual identity (not an actor ID)",
            "aura_id",
            "",
            "text",
        ),
        (
            "Original strength: 1 faint, 2 moderate, 3 strong, 4 overwhelming",
            "power",
            "",
            "number",
        ),
        (
            "Actual destruction encounter second",
            "ended_at",
            "",
            "number",
        ),
        ("Fixed source location x", "x", "", "number"),
        ("Fixed source location y", "y", "", "number"),
        ("One frozen duration d6", "die", "", "number"),
        (
            "Destroyed spirit and original power/location evidence",
            "source",
            "",
            "text",
        ),
    ] {
        input(out, label, key, default, kind);
    }
    out.push_str("<label>Source plane<select name=\"plane\"><option value=\"material\">Material</option><option value=\"ethereal\">Ethereal</option></select></label>");
    checked(
        out,
        "The spirit was actually destroyed here; this is not ordinary travel",
        "destroyed",
        false,
    );
    out.push_str("<button>Record one immutable residual</button></form></details>");
    if let Some(session) = &d.class_play.spirit.spirit_detection {
        out.push_str("<details><summary>External targeted dispel</summary><p>Ordinary or Greater Dispel Magic aimed at this SLA. Confirm its source casting succeeded and paid its action/resources. This does not dispel the supernatural Guide Magic ability.</p>");
        begin(out, id, d.class_play.revision, "spirit_detect_dispel");
        for (label, key, kind) in [
            ("Unique source dispel event", "event", "text"),
            ("External registered caster", "attacker", "text"),
            ("Actual external caster level", "caster_level", "number"),
            ("Dispel check d20", "die", "number"),
            ("Source casting and expenditure evidence", "source", "text"),
        ] {
            input(out, label, key, "", kind);
        }
        checked(
            out,
            "Source is Greater Dispel Magic (+20 cap, otherwise +10)",
            "greater",
            false,
        );
        checked(
            out,
            "Actual targeted dispel casting succeeded and resources were paid",
            "casting_resolved",
            false,
        );
        out.push_str("<button>Resolve dispel check once</button></form></details>");
        if session.guide_source.is_some() {
            out.push_str("<p>Guide Magic maintains this SLA: no shaman standard action or injury/grapple check. Observe each new cone study round separately.</p>");
            begin(out, id, d.class_play.revision, "spirit_guide_resume");
            input(out, "Actual handover evidence", "source", "", "text");
            input(
                out,
                "Shaman grapple/pin maintenance Concentration d20, if applicable",
                "grapple_die",
                "",
                "number",
            );
            input(
                out,
                "Actual handover environmental checks (JSON array)",
                "handover_environment",
                "[]",
                "text",
            );
            out.push_str("<button>Resume own concentration (standard action, no aura report)</button></form>");
        } else if d.level_in_class("Spirit Shaman") >= 10 {
            begin(out, id, d.class_play.revision, "spirit_guide_detect");
            input(out, "Guide Magic assignment evidence", "source", "", "text");
            checked(out, "Guide Magic is suppressed", "suppressed", false);
            out.push_str("<button>Assign spirit guide (free action)</button></form>");
        }
        out.push_str(&format!(
            "<p>Study round {}; next round at {}; maximum expiry {}.</p>",
            session.rounds, session.next_study, session.expires
        ));
        for (index, injury) in session
            .injuries
            .iter()
            .enumerate()
            .filter(|(_, injury)| injury.passed.is_none())
        {
            begin(out, id, d.class_play.revision, "spirit_detect_injury");
            input(
                out,
                "Pending actual injury index",
                "index",
                &index.to_string(),
                "number",
            );
            input(out, "Concentration d20", "die", "", "number");
            out.push_str(&format!("<p>Damage {}, continuous {}. Existing damage is not applied again.</p><button>Resolve injury concentration</button></form>",injury.damage,injury.continuous));
        }
        begin(out, id, d.class_play.revision, "spirit_detect_study");
        if session.guide_source.is_none() {
            input(
                out,
                "Actual maintenance environmental checks (JSON array)",
                "maintenance_environment",
                "[]",
                "text",
            );
        }
        input(
            out,
            "Current cone-area identity (change when studying a different area)",
            "area",
            &session.area,
            "text",
        );
        input(
            out,
            "Grappled/pinned maintenance Concentration d20, if applicable",
            "grapple_die",
            "",
            "number",
        );
        checked(out, "Spell-like power suppressed", "suppressed", false);
        observation_inputs(out, d);
        out.push_str(if session.guide_source.is_some() {
            "<button>Report next guide-maintained observation round</button></form>"
        } else {
            "<button>Study next concentration round (standard action)</button></form>"
        });
        begin(out, id, d.class_play.revision, "spirit_detect_end");
        out.push_str("<button>End Detect Spirits</button></form>");
    } else {
        begin(out, id, d.class_play.revision, "spirit_detect_start");
        input(out, "Studied cone-area identity", "area", "", "text");
        input(
            out,
            "Defensive Concentration d20, if used",
            "defensive_die",
            "",
            "number",
        );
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
        checked(
            out,
            "Ordinary activation threats and interruptions resolved",
            "threats_resolved",
            false,
        );
        checked(out, "Spell-like power suppressed", "suppressed", false);
        observation_inputs(out, d);
        out.push_str("<button>Activate and report first round (standard action)</button></form>");
    }
    out.push_str("</details>");
}
pub(super) fn execute(
    engine: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> Result<PlayResult, String> {
    let optional = |key: &str| -> Result<Option<u32>, String> {
        f.get(key)
            .filter(|v| !v.trim().is_empty())
            .map(|v| v.parse().map_err(|_| format!("Invalid {key} d20")))
            .transpose()
    };
    match value(f, "op")? {
        "spirit_guide_class_assign" => engine.guide_class_detection(
            d,
            value(f, "detection")?,
            value(f, "source")?,
            f.contains_key("suppressed"),
        ),
        "spirit_guide_class_resume" => {
            let environment: Vec<pcgen_core::spelltheft::SpellLikeEnvironmentCheck> =
                serde_json::from_str(
                    f.get("handover_environment")
                        .map(String::as_str)
                        .unwrap_or("[]"),
                )
                .map_err(|error| format!("Invalid handover environment: {error}"))?;
            engine.resume_class_detection_with_environment(
                d,
                value(f, "detection")?,
                value(f, "source")?,
                optional("grapple_die")?,
                &environment,
            )
        }
        "spirit_guide_suppression" => engine.record_guide_magic_suppression(
            d,
            value(f, "event")?,
            f.contains_key("suppressed"),
            value(f, "source")?,
            f.contains_key("actual_event"),
        ),
        "spirit_detect_dispel" => engine.dispel_detect_spirits_with_kind(
            d,
            value(f, "event")?,
            value(f, "attacker")?,
            number(f, "caster_level")?,
            number(f, "die")?,
            f.contains_key("greater"),
            value(f, "source")?,
            f.contains_key("casting_resolved"),
        ),
        "spirit_guide_resume" => {
            let die = f
                .get("grapple_die")
                .filter(|v| !v.trim().is_empty())
                .map(|v| v.parse().map_err(|_| "Invalid grapple maintenance die"))
                .transpose()?;
            let environment: Vec<pcgen_core::spelltheft::SpellLikeEnvironmentCheck> =
                serde_json::from_str(
                    f.get("handover_environment")
                        .map(String::as_str)
                        .unwrap_or("[]"),
                )
                .map_err(|error| format!("Invalid handover environment: {error}"))?;
            engine.resume_detect_spirits_with_environment(d, value(f, "source")?, die, &environment)
        }
        "spirit_guide_detect" => {
            engine.guide_detect_spirits(d, value(f, "source")?, f.contains_key("suppressed"))
        }
        "spirit_detect_residual" => engine.record_spirit_residual_aura(
            d,
            value(f, "aura_id")?,
            number(f, "power")?,
            value(f, "ended_at")?
                .parse()
                .map_err(|_| "Invalid spirit destruction time")?,
            value(f, "x")?.parse().map_err(|_| "Invalid residual x")?,
            value(f, "y")?.parse().map_err(|_| "Invalid residual y")?,
            serde_json::from_value(serde_json::Value::String(value(f, "plane")?.into()))
                .map_err(|_| "Invalid residual plane")?,
            number(f, "die")?,
            f.contains_key("destroyed"),
            value(f, "source")?,
        ),
        "spirit_detect_start" => {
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
            engine.start_detect_spirits_with_context(
                d,
                value(f, "area")?,
                &observations(d, f)?,
                f.contains_key("suppressed"),
                optional("defensive_die")?,
                f.contains_key("threats_resolved"),
                &injuries,
                &environment,
            )
        }
        "spirit_detect_study" => {
            let environment: Vec<pcgen_core::spelltheft::SpellLikeEnvironmentCheck> =
                serde_json::from_str(
                    f.get("maintenance_environment")
                        .map(String::as_str)
                        .unwrap_or("[]"),
                )
                .map_err(|error| format!("Invalid maintenance environment: {error}"))?;
            engine.study_detect_spirits_with_context(
                d,
                value(f, "area")?,
                &observations(d, f)?,
                f.contains_key("suppressed"),
                optional("grapple_die")?,
                &environment,
            )
        }
        "spirit_detect_injury" => engine.resolve_detect_spirits_injury(
            d,
            value(f, "index")?
                .parse()
                .map_err(|_| "Invalid detection injury index")?,
            number(f, "die")?,
        ),
        "spirit_detect_end" => engine.end_detect_spirits(d),
        _ => Err("Unknown Detect Spirits operation".into()),
    }
}
