//! Native learned class powers: explicit ownership, finite PP and real effects.
use super::forms::{begin, checked, input, number, value};
use super::ui::escape;
use pcgen_core::native_powers::*;
use pcgen_engine::{class_play::PlayResult, CharacterDraft, Engine};
use std::collections::BTreeMap;

fn check_fields(out: &mut String, key: &str, label: &str) {
    input(
        out,
        &format!("{label}: Concentration d20 (blank if not applicable)"),
        &format!("{key}_die"),
        "",
        "number",
    );
    checked(
        out,
        &format!("{label}: expend actual psionic focus instead of rolling"),
        &format!("{key}_focus"),
        false,
    );
}

pub(super) fn render(out: &mut String, id: &str, d: &CharacterDraft) {
    if d.level_in_class("Divine Mind") == 0
        && d.level_in_class("Ardent") == 0
        && d.level_in_class("Lurk") == 0
        && d.class_play.psionics.native_power_effects.is_empty()
    {
        return;
    }
    out.push_str("<details><summary>Manifest a learned native power</summary><p>Force Screen supplies a force shield bonus; Vigor supplies temporary hit points. Choose the class that actually learned the power. That class determines the manifester level; Ardent/Divine Mind use Wisdom; Lurk uses Intelligence. Burst uses a swift action; Force Screen, Vigor and Chameleon use a standard action. Actual shared power points are spent.</p>");
    begin(out, id, d.class_play.revision, "native_power_manifest");
    out.push_str("<label>Manifesting class<select name=manifesting_class>");
    if d.level_in_class("Ardent") > 0 {
        out.push_str("<option value=ardent>Ardent</option>");
    }
    if d.level_in_class("Divine Mind") > 0 {
        out.push_str("<option value=divine_mind>Divine Mind</option>");
    }
    if d.level_in_class("Lurk") > 0 {
        out.push_str("<option value=lurk>Lurk</option>");
    }
    out.push_str("</select></label>");
    input(
        out,
        "Unique actual manifestation attempt ID",
        "attempt",
        "",
        "text",
    );
    out.push_str("<label>Power<select name=power><option value=offensive_precognition>Precognition, Offensive — attack insight</option><option value=chameleon>Chameleon — Hide enhancement</option><option value=burst>Burst — one-round land speed</option><option value=force_screen>Force Screen — Force mantle</option><option value=vigor>Vigor — Physical Power mantle</option></select></label>");
    input(out,"Additional PP: Force Screen in multiples of 4; Vigor in multiples of 1; Burst/Chameleon zero","additional_points","0","number");
    checked(
        out,
        "Offensive Precognition: spend six of the additional PP for swift manifestation",
        "swift_augmentation",
        false,
    );
    out.push_str("<p>Each required Concentration check is separate. Combat Manifestation is applied only when its conditions hold. Failure loses the action and points; failing to omit a display only restores the normal display.</p>");
    for (key, label) in [
        ("defensive", "Manifest defensively"),
        ("grappled", "Grappled or pinned"),
        ("entangled", "Entangled"),
        ("display", "Omit the power's display"),
    ] {
        check_fields(out, key, label);
    }
    out.push_str("<details><summary>Other actual distractions during this manifestation</summary>");
    for (key, label) in [
        ("vigorous", "Vigorous motion"),
        ("violent", "Violent motion"),
        ("extraordinary", "Extraordinary motion"),
        ("wind_rain", "Blinding wind and rain"),
        ("wind_debris", "Wind-driven debris"),
    ] {
        check_fields(out, key, label);
    }
    out.push_str("<label>Actual injury during this manifestation<select name=injury_event><option value=\"\">No selected injury</option>");
    for (index, event) in d
        .class_play
        .combat
        .native_damage_events
        .iter()
        .enumerate()
        .filter(|(_, event)| {
            event.target == "self"
                && event.seconds == d.class_play.scene.encounter.seconds
                && event.damage > 0
        })
    {
        out.push_str(&format!(
            "<option value=\"{index}\">Damage {index}: {} HP; continuous {}; {}</option>",
            event.damage,
            event.continuous,
            escape(&event.source)
        ));
    }
    out.push_str("</select></label>");
    check_fields(out, "injury", "Selected actual injury");
    input(
        out,
        "Actual resolved nondamaging distracting casting ID",
        "distraction_casting",
        "",
        "text",
    );
    input(
        out,
        "That effect's resolution round",
        "distraction_round",
        "0",
        "number",
    );
    check_fields(out, "nondamaging", "Selected nondamaging effect");
    out.push_str("</details>");
    input(
        out,
        "Actual opportunity attacks, selected distractions and scene source",
        "source",
        "",
        "text",
    );
    checked(out,"Opportunity attacks and all other applicable manifestation circumstances have been resolved","actual_context",false);
    out.push_str("<button>Spend action and points; resolve the power</button></form>");
    begin(out, id, d.class_play.revision, "native_power_suppression");
    input(
        out,
        "Actual psionic suppression event ID",
        "event",
        "",
        "text",
    );
    input(
        out,
        "Established suppression or ending source",
        "source",
        "",
        "text",
    );
    checked(
        out,
        "This source is starting (unchecked ends the same existing source)",
        "suppressed",
        false,
    );
    checked(
        out,
        "This suppression change actually occurred",
        "actual_context",
        false,
    );
    out.push_str("<p>Suppression withholds benefits and remaining Vigor hit points while original durations continue. It does not create a field or restore spent hit points. Ordinary native targeted dispel can end these powers.</p><button>Record actual suppression change</button></form>");
    let character_id = id;
    for (id, effect) in &d.class_play.psionics.native_power_effects {
        if matches!(
            effect.power,
            NativePower::Chameleon | NativePower::OffensivePrecognition
        ) && effect.ended.is_none()
            && effect.expires > d.class_play.scene.encounter.seconds
        {
            begin(
                out,
                character_id,
                d.class_play.revision,
                "native_power_dismiss",
            );
            input(out, "Native effect ID", "effect", id, "text");
            input(out, "Actual dismissal source", "source", "", "text");
            out.push_str("<button>Dismiss selected power (standard action)</button></form>");
        }
        out.push_str(&format!("<p>{}: {} {:?}, amount {}, ML {}, expires at {}, ended {:?}, withheld temporary HP {:?}. {}</p>",escape(id),effect.class.name(),effect.power,effect.amount,effect.manifester_level,effect.expires,effect.ended.as_ref().map(|(time,reason)|(*time,escape(reason))),effect.suppressed_temporary_hp,escape(&effect.source)));
        acquisition_history(out, effect.acquisition.as_ref());
        if let Some(source) = &effect.manifestation_source {
            out.push_str(&format!("<p>Manifestation source: {}</p>", escape(source)));
        }
    }
    for (id, attempt) in &d.class_play.psionics.native_power_attempts {
        out.push_str(&format!("<p>Attempt {}: {} {:?}, manifested {}, paid {} PP, reserve {} → {}, ML {}, Wisdom {}, DC {}, effect {:?}. {}</p>",escape(id),attempt.class.name(),attempt.request.power,attempt.manifested,attempt.cost,attempt.reserve_before,attempt.reserve_after,attempt.manifester_level,attempt.wisdom,attempt.save_dc,attempt.effect.as_ref().map(|id|escape(id)),escape(&attempt.request.source)));
        acquisition_history(out, attempt.acquisition.as_ref());
    }
    out.push_str("<p>Currently implemented: Force Screen and Vigor. Other powers, multiple simultaneous injury inputs in this form, external emitter reactions, metapsionics, alternate ML modifiers and unresolved psionic negative-level resource loss require further implementation. The power API supports multiple distinct injury inputs.</p></details>");
}

fn acquisition_history(out: &mut String, acquisition: Option<&NativePowerAcquisition>) {
    if let Some(record) = acquisition {
        out.push_str(&format!("<p>Learned from {} in slot {}, at class level {} / character level {}. Acquisition: {}. Mantle: {}.</p>",escape(&record.mantle),record.learned_slot,record.acquisition_class_level,record.character_level,escape(&record.source),escape(&record.mantle_source)));
        if let Some(source) = &record.learning_source {
            out.push_str(&format!(
                "<p>Learning-level evidence: {}</p>",
                escape(source)
            ));
        }
    } else {
        out.push_str("<p>Legacy Divine Mind record: acquisition evidence was not stored with this earlier outcome.</p>");
    }
}

fn roll(f: &BTreeMap<String, String>, key: &str) -> Result<Option<PowerConcentrationRoll>, String> {
    let die = f
        .get(&format!("{key}_die"))
        .filter(|value| !value.trim().is_empty());
    let focus = f.contains_key(&format!("{key}_focus"));
    if die.is_some() && focus {
        return Err("Choose a d20 or focus expenditure for one check, not both".into());
    }
    if focus {
        return Ok(Some(PowerConcentrationRoll::ExpendFocus));
    }
    die.map(|value| {
        value
            .parse::<u32>()
            .map(|die| PowerConcentrationRoll::Die { die })
            .map_err(|_| "Invalid Concentration d20".into())
    })
    .transpose()
}

pub(super) fn execute(
    engine: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> Result<PlayResult, String> {
    match value(f, "op")? {
        "native_power_dismiss" => {
            engine.dismiss_native_power(d, value(f, "effect")?, value(f, "source")?)
        }
        "native_power_suppression" => engine.record_native_power_suppression(
            d,
            value(f, "event")?,
            f.contains_key("suppressed"),
            value(f, "source")?,
            f.contains_key("actual_context"),
        ),
        "native_power_manifest" => {
            let class = match value(f, "manifesting_class")? {
                "ardent" => NativePowerClass::Ardent,
                "divine_mind" => NativePowerClass::DivineMind,
                "lurk" => NativePowerClass::Lurk,
                _ => return Err("Choose the native class that actually learned this power".into()),
            };
            let power = match value(f, "power")? {
                "force_screen" => NativePower::ForceScreen,
                "vigor" => NativePower::Vigor,
                "burst" => NativePower::Burst,
                "chameleon" => NativePower::Chameleon,
                "offensive_precognition" => NativePower::OffensivePrecognition,
                _ => return Err("Choose an implemented native power".into()),
            };
            let mut checks = Vec::new();
            for (key, distraction) in [
                ("defensive", PowerDistraction::Defensive),
                ("grappled", PowerDistraction::Grappled),
                ("entangled", PowerDistraction::Entangled),
                ("display", PowerDistraction::SuppressDisplay),
                ("vigorous", PowerDistraction::VigorousMotion),
                ("violent", PowerDistraction::ViolentMotion),
                ("extraordinary", PowerDistraction::ExtraordinaryMotion),
                ("wind_rain", PowerDistraction::BlindingWindRain),
                ("wind_debris", PowerDistraction::WindDrivenDebris),
            ] {
                if let Some(roll) = roll(f, key)? {
                    checks.push(PowerConcentrationInput { distraction, roll });
                }
            }
            let injury = f
                .get("injury_event")
                .filter(|value| !value.trim().is_empty());
            match (injury, roll(f, "injury")?) {
                (Some(event), Some(roll)) => checks.push(PowerConcentrationInput {
                    distraction: PowerDistraction::Injury {
                        damage_event: event.parse().map_err(|_| "Invalid injury event")?,
                    },
                    roll,
                }),
                (None, None) => {}
                _ => return Err("Select both the actual injury and its Concentration input".into()),
            }
            let casting = f
                .get("distraction_casting")
                .filter(|value| !value.trim().is_empty());
            match (casting, roll(f, "nondamaging")?) {
                (Some(casting), Some(roll)) => checks.push(PowerConcentrationInput {
                    distraction: PowerDistraction::NondamagingSpell {
                        casting: casting.clone(),
                        round: number(f, "distraction_round")?,
                    },
                    roll,
                }),
                (None, None) => {}
                _ => {
                    return Err(
                        "Select both the actual nondamaging effect and its Concentration input"
                            .into(),
                    )
                }
            }
            engine.manifest_native_power_with_swift(
                d,
                &ClassPowerManifestRequest {
                    class,
                    manifestation: PowerManifestRequest {
                        attempt: value(f, "attempt")?.into(),
                        power,
                        additional_points: number(f, "additional_points")?,
                        checks,
                        source: value(f, "source")?.into(),
                        actual_opportunities_and_other_distractions_resolved: f
                            .contains_key("actual_context"),
                    },
                },
                f.contains_key("swift_augmentation"),
            )
        }
        _ => Err("Unknown native power operation".into()),
    }
}
