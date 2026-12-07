//! Dragon 344 p.103: actual ambush delivery and physical-check consequences.
use super::{
    form_spec::{FieldBuilder, FieldDef as F, FormCtx, FormSpec},
    forms::{number, value, FormError, FormResult},
};
use pcgen_engine::{class_play::PlayResult, CharacterDraft, Engine};
use std::collections::BTreeMap;

const PRECISION_POOLS: &[(&str, &str)] = &[
    ("sneak_attack", "Sneak Attack"),
    ("sudden_strike", "Sudden Strike"),
    ("skirmish", "Skirmish"),
];

const PHYSICAL_ABILITIES: &[(&str, &str)] = &[
    ("", "Use the skill above"),
    ("STR", "Strength"),
    ("DEX", "Dexterity"),
    ("CON", "Constitution"),
];

pub(super) fn render(out: &mut String, id: &str, d: &CharacterDraft) {
    let mut ui = FormCtx::new(out, id, d.class_play.revision);
    ui.details_wrap(
        "Weaken the Heart (Dragon 344)",
        "Declare before a melee attack. Sacrifice two qualified precision dice and retain one. A failed Fortitude save creates ten minutes of susceptibility: subsequent physical skill or ability attempts cause fatigue, or exhaustion when already fatigued. The hit itself does not cause fatigue.",
        "Fatigue and exhaustion retain ordinary recovery rules. Healing these conditions does not erase a still-active susceptibility. Additional check consumers remain to be connected; previews never trigger fatigue.",
        |ui| {
            ui.form_defs(
                "weaken_heart_queue",
                "Declare Weaken the Heart",
                &[
                    F::Text("Queued precision attack target", "target"),
                    F::Sel("Precision pool", "precision", PRECISION_POOLS),
                    F::Num("Target Fortitude d20", "die"),
                    F::TextVal(
                        "Actual class used for the printed class-level DC",
                        "dc_class",
                        "Spellthief",
                    ),
                    F::Text(
                        "Source resolving the class-level interpretation",
                        "dc_class_source",
                    ),
                    F::Text("Actual attack declaration source", "source"),
                    F::Check("Declared before the actual attack roll", "before_roll"),
                ],
            );
            if let Some(attack) = &d.class_play.martial_stealth.weaken_heart_attack {
                ui.p(format!(
                    "Pending against {}, selected {:?} precision. {}",
                    attack.target, attack.precision, attack.source
                ));
                ui.action("weaken_heart_clear", "Clear unused declaration");
            }
            ui.form(
                FormSpec::new("weaken_heart_check", "Resolve the actual physical check")
                    .defs(&[
                        F::Text("Unique actual check event", "event"),
                        F::TextVal("Registered check participant", "target", "self"),
                        F::Text(
                            "Native physical skill name (self only; leave blank for ability check)",
                            "skill",
                        ),
                        F::Sel(
                            "Ability check (leave blank for a skill)",
                            "ability",
                            PHYSICAL_ABILITIES,
                        ),
                        F::Num("Actual d20", "die"),
                        F::NumVal("Actual difficulty", "difficulty", "10"),
                        F::Text(
                            "Task eligibility, paid action and circumstances source",
                            "source",
                        ),
                        F::Check(
                            "This check is actually attempted and its task/action circumstances are resolved",
                            "actual_context",
                        ),
                    ])
                    .footer("External actors currently support ordinary physical ability checks from their registered scores. Task-specific bonuses, external skills and action consequences need their own workflow. This form does not grant movement, a free action or task completion."),
            );
            ui.status_items(
                d.class_play
                    .martial_stealth
                    .weaken_heart_effects
                    .iter()
                    .map(|effect| {
                        format!(
                            "{}: paid {:?} {:?} dice, Fortitude {}+{} vs {}, saved/immune {}; susceptibility {} through {}. DC class {} {}, ruling {}. {}",
                            effect.attack.target,
                            effect.forgone_dice,
                            effect.attack.precision,
                            effect.attack.fortitude_die,
                            effect.save_bonus,
                            effect.dc,
                            effect.saved,
                            effect.started,
                            effect.expires,
                            effect.attack.dc_class,
                            effect.class_level,
                            effect.attack.dc_class_source,
                            effect.attack.source
                        )
                    }),
            );
            ui.status_items(
                d.class_play
                    .martial_stealth
                    .weaken_heart_attempts
                    .iter()
                    .map(|attempt| {
                        format!(
                            "{}: {}, second {}, resulting condition {:?}, immune {}. {}",
                            attempt.event,
                            attempt.target,
                            attempt.seconds,
                            attempt.condition,
                            attempt.immune,
                            attempt.source
                        )
                    }),
            );
            ui.status_items(
                d.class_play
                    .martial_stealth
                    .weaken_heart_checks
                    .iter()
                    .map(|check| {
                        format!(
                            "{}: {} {} check {} vs {}, passed {}. {}",
                            check.event,
                            check.target,
                            check.check,
                            check.total,
                            check.difficulty,
                            check.passed,
                            check.source
                        )
                    }),
            );
        },
    );
}
pub(super) fn execute(
    engine: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> FormResult<PlayResult> {
    match value(f, "op")? {
        "weaken_heart_queue" => Ok(engine.queue_weaken_heart_attack(
            d,
            pcgen_engine::weaken_heart::WeakenHeartAttackRequest {
                target: value(f, "target")?,
                precision: serde_json::from_value(serde_json::Value::String(
                    value(f, "precision")?.into(),
                ))
                .map_err(|_| FormError::invalid_field("Invalid precision pool"))?,
                fortitude_die: number(f, "die")?,
                dc_class: value(f, "dc_class")?,
                dc_class_source: value(f, "dc_class_source")?,
                source: value(f, "source")?,
                before_roll: f.contains_key("before_roll"),
            },
        )?),
        "weaken_heart_clear" => Ok(engine.clear_weaken_heart_attack(d)?),
        "weaken_heart_check" => Ok(engine.resolve_weaken_heart_physical_check(
            d,
            pcgen_engine::weaken_heart::PhysicalCheckRequest {
                event: value(f, "event")?,
                target: value(f, "target")?,
                skill: f
                    .get("skill")
                    .map(|value| value.trim())
                    .filter(|value| !value.is_empty()),
                ability: f
                    .get("ability")
                    .map(|value| value.trim())
                    .filter(|value| !value.is_empty()),
                die: number(f, "die")?,
                difficulty: number(f, "difficulty")?,
                source: value(f, "source")?,
                actual_context: f.contains_key("actual_context"),
            },
        )?),
        _ => Err(FormError::invalid_field(
            "Unknown Weaken the Heart operation",
        )),
    }
}
