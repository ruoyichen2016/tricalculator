//! Native learned class powers: explicit ownership, finite PP and real effects.
use super::{
    form_spec::{FieldBuilder, FieldDef as F, FormCtx, FormSpec, SelectOption},
    forms::{number, value, FormError, FormResult},
};
use pcgen_core::native_powers::*;
use pcgen_engine::{class_play::PlayResult, CharacterDraft, Engine};
use std::collections::BTreeMap;

const NATIVE_POWER_OPTIONS: &[(&str, &str)] = &[
    (
        "offensive_precognition",
        "Precognition, Offensive — attack insight",
    ),
    ("chameleon", "Chameleon — Hide enhancement"),
    ("burst", "Burst — one-round land speed"),
    ("force_screen", "Force Screen — Force mantle"),
    ("vigor", "Vigor — Physical Power mantle"),
];

const CORE_CHECKS: &[(&str, &str)] = &[
    ("defensive", "Manifest defensively"),
    ("grappled", "Grappled or pinned"),
    ("entangled", "Entangled"),
    ("display", "Omit the power's display"),
];

const DISTRACTION_CHECKS: &[(&str, &str)] = &[
    ("vigorous", "Vigorous motion"),
    ("violent", "Violent motion"),
    ("extraordinary", "Extraordinary motion"),
    ("wind_rain", "Blinding wind and rain"),
    ("wind_debris", "Wind-driven debris"),
];

fn check_fields<B: FieldBuilder>(builder: B, key: &str, label: &str) -> B {
    builder
        .number(
            format!("{label}: Concentration d20 (blank if not applicable)"),
            format!("{key}_die"),
            "",
        )
        .check(
            format!("{label}: expend actual psionic focus instead of rolling"),
            format!("{key}_focus"),
        )
}

fn manifesting_class_options(d: &CharacterDraft) -> Vec<SelectOption> {
    [
        ("Ardent", "ardent"),
        ("Divine Mind", "divine_mind"),
        ("Lurk", "lurk"),
    ]
    .into_iter()
    .filter(|(class_name, _)| d.level_in_class(class_name) > 0)
    .map(|(class_name, val)| SelectOption::new(val, class_name))
    .collect()
}

fn injury_event_options(d: &CharacterDraft) -> Vec<SelectOption> {
    let mut options = vec![SelectOption::new("", "No selected injury")];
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
        options.push(SelectOption::new(
            index.to_string(),
            format!(
                "Damage {index}: {} HP; continuous {}; {}",
                event.damage, event.continuous, event.source
            ),
        ));
    }
    options
}

pub(super) fn render(out: &mut String, id: &str, d: &CharacterDraft) {
    if d.level_in_class("Divine Mind") == 0
        && d.level_in_class("Ardent") == 0
        && d.level_in_class("Lurk") == 0
        && d.class_play.psionics.native_power_effects.is_empty()
    {
        return;
    }
    let mut ui = FormCtx::new(out, id, d.class_play.revision);
    ui.details_wrap(
        "Manifest a learned native power",
        "Force Screen supplies a force shield bonus; Vigor supplies temporary hit points. Choose the class that actually learned the power. That class determines the manifester level; Ardent/Divine Mind use Wisdom; Lurk uses Intelligence. Burst uses a swift action; Force Screen, Vigor and Chameleon use a standard action. Actual shared power points are spent.",
        "Currently implemented: Force Screen and Vigor. Other powers, multiple simultaneous injury inputs in this form, external emitter reactions, metapsionics, alternate ML modifiers and unresolved psionic negative-level resource loss require further implementation. The power API supports multiple distinct injury inputs.",
        |ui| {
            render_manifest_form(ui, d);
            render_suppression_form(ui);
            render_effects_and_attempts(ui, d);
        },
    );
}

fn render_manifest_form(ui: &mut FormCtx, d: &CharacterDraft) {
    ui.form(
        FormSpec::new(
            "native_power_manifest",
            "Spend action and points; resolve the power",
        )
        .select(
            "Manifesting class",
            "manifesting_class",
            manifesting_class_options(d),
        )
        .defs(&[
            F::Text("Unique actual manifestation attempt ID", "attempt"),
            F::Sel("Power", "power", NATIVE_POWER_OPTIONS),
            F::NumVal(
                "Additional PP: Force Screen in multiples of 4; Vigor in multiples of 1; Burst/Chameleon zero",
                "additional_points",
                "0",
            ),
            F::Check(
                "Offensive Precognition: spend six of the additional PP for swift manifestation",
                "swift_augmentation",
            ),
            F::Note("Each required Concentration check is separate. Combat Manifestation is applied only when its conditions hold. Failure loses the action and points; failing to omit a display only restores the normal display."),
        ])
        .for_each(CORE_CHECKS, |f, &(key, label)| check_fields(f, key, label))
        .details("Other actual distractions during this manifestation", |g| {
            let g = g
                .for_each(DISTRACTION_CHECKS, |g, &(key, label)| {
                    check_fields(g, key, label)
                })
                .select(
                    "Actual injury during this manifestation",
                    "injury_event",
                    injury_event_options(d),
                );
            let g = check_fields(g, "injury", "Selected actual injury").defs(&[
                F::Text(
                    "Actual resolved nondamaging distracting casting ID",
                    "distraction_casting",
                ),
                F::NumVal("That effect's resolution round", "distraction_round", "0"),
            ]);
            check_fields(g, "nondamaging", "Selected nondamaging effect")
        })
        .defs(&[
            F::Text(
                "Actual opportunity attacks, selected distractions and scene source",
                "source",
            ),
            F::Check(
                "Opportunity attacks and all other applicable manifestation circumstances have been resolved",
                "actual_context",
            ),
        ]),
    );
}

fn render_suppression_form(ui: &mut FormCtx) {
    ui.form(
        FormSpec::new("native_power_suppression", "Record actual suppression change")
            .defs(&[
                F::Text("Actual psionic suppression event ID", "event"),
                F::Text("Established suppression or ending source", "source"),
                F::Check(
                    "This source is starting (unchecked ends the same existing source)",
                    "suppressed",
                ),
                F::Check("This suppression change actually occurred", "actual_context"),
            ])
            .footer("Suppression withholds benefits and remaining Vigor hit points while original durations continue. It does not create a field or restore spent hit points. Ordinary native targeted dispel can end these powers."),
    );
}

fn render_effects_and_attempts(ui: &mut FormCtx, d: &CharacterDraft) {
    for (effect_id, effect) in &d.class_play.psionics.native_power_effects {
        if matches!(
            effect.power,
            NativePower::Chameleon | NativePower::OffensivePrecognition
        ) && effect.ended.is_none()
            && effect.expires > d.class_play.scene.encounter.seconds
        {
            ui.form(
                FormSpec::new(
                    "native_power_dismiss",
                    "Dismiss selected power (standard action)",
                )
                .text("Native effect ID", "effect", effect_id)
                .text("Actual dismissal source", "source", ""),
            );
        }
        ui.p(format!(
            "{effect_id}: {} {:?}, amount {}, ML {}, expires at {}, ended {:?}, withheld temporary HP {:?}. {}",
            effect.class.name(),
            effect.power,
            effect.amount,
            effect.manifester_level,
            effect.expires,
            effect.ended,
            effect.suppressed_temporary_hp,
            effect.source
        ));
        acquisition_history(ui, effect.acquisition.as_ref());
        if let Some(source) = &effect.manifestation_source {
            ui.p(format!("Manifestation source: {source}"));
        }
    }
    for (attempt_id, attempt) in &d.class_play.psionics.native_power_attempts {
        ui.p(format!(
            "Attempt {attempt_id}: {} {:?}, manifested {}, paid {} PP, reserve {} → {}, ML {}, Wisdom {}, DC {}, effect {:?}. {}",
            attempt.class.name(),
            attempt.request.power,
            attempt.manifested,
            attempt.cost,
            attempt.reserve_before,
            attempt.reserve_after,
            attempt.manifester_level,
            attempt.wisdom,
            attempt.save_dc,
            attempt.effect,
            attempt.request.source
        ));
        acquisition_history(ui, attempt.acquisition.as_ref());
    }
}

fn acquisition_history(ui: &mut FormCtx, acquisition: Option<&NativePowerAcquisition>) {
    if let Some(record) = acquisition {
        ui.p(format!(
            "Learned from {} in slot {}, at class level {} / character level {}. Acquisition: {}. Mantle: {}.",
            record.mantle,
            record.learned_slot,
            record.acquisition_class_level,
            record.character_level,
            record.source,
            record.mantle_source
        ));
        if let Some(source) = &record.learning_source {
            ui.p(format!("Learning-level evidence: {source}"));
        }
    } else {
        ui.p("Legacy Divine Mind record: acquisition evidence was not stored with this earlier outcome.");
    }
}

fn roll(f: &BTreeMap<String, String>, key: &str) -> FormResult<Option<PowerConcentrationRoll>> {
    let die = f
        .get(&format!("{key}_die"))
        .filter(|value| !value.trim().is_empty());
    let focus = f.contains_key(&format!("{key}_focus"));
    if die.is_some() && focus {
        return Err(FormError::invalid_field(
            "Choose a d20 or focus expenditure for one check, not both",
        ));
    }
    if focus {
        return Ok(Some(PowerConcentrationRoll::ExpendFocus));
    }
    die.map(|value| {
        value
            .parse::<u32>()
            .map(|die| PowerConcentrationRoll::Die { die })
            .map_err(|_| FormError::invalid_field("Invalid Concentration d20"))
    })
    .transpose()
}

pub(super) fn execute(
    engine: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> FormResult<PlayResult> {
    match value(f, "op")? {
        "native_power_dismiss" => {
            Ok(engine.dismiss_native_power(d, value(f, "effect")?, value(f, "source")?)?)
        }
        "native_power_suppression" => Ok(engine.record_native_power_suppression(
            d,
            value(f, "event")?,
            f.contains_key("suppressed"),
            value(f, "source")?,
            f.contains_key("actual_context"),
        )?),
        "native_power_manifest" => {
            let class = match value(f, "manifesting_class")? {
                "ardent" => NativePowerClass::Ardent,
                "divine_mind" => NativePowerClass::DivineMind,
                "lurk" => NativePowerClass::Lurk,
                _ => {
                    return Err(FormError::invalid_field(
                        "Choose the native class that actually learned this power",
                    ))
                }
            };
            let power = match value(f, "power")? {
                "force_screen" => NativePower::ForceScreen,
                "vigor" => NativePower::Vigor,
                "burst" => NativePower::Burst,
                "chameleon" => NativePower::Chameleon,
                "offensive_precognition" => NativePower::OffensivePrecognition,
                _ => {
                    return Err(FormError::invalid_field(
                        "Choose an implemented native power",
                    ))
                }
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
                        damage_event: event
                            .parse()
                            .map_err(|_| FormError::invalid_field("Invalid injury event"))?,
                    },
                    roll,
                }),
                (None, None) => {}
                _ => {
                    return Err(FormError::invalid_field(
                        "Select both the actual injury and its Concentration input",
                    ))
                }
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
                    return Err(FormError::invalid_field(
                        "Select both the actual nondamaging effect and its Concentration input",
                    ))
                }
            }
            Ok(engine.manifest_native_power_with_swift(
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
            )?)
        }
        _ => Err(FormError::invalid_field("Unknown native power operation")),
    }
}
