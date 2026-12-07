//! Source-specific Dragon #344 sensory ambush declarations and outcomes.
use super::{
    form_spec::{FieldBuilder, FieldDef as F, FormCtx, FormSpec},
    forms::{number, value, FormError, FormResult},
};
use pcgen_core::{ambush::AmbushPrecisionPool, sensory_ambush::DazzlingIllumination};
use pcgen_engine::{class_play::PlayResult, CharacterDraft, Engine};
use std::collections::BTreeMap;

const PRECISION_POOLS: &[(&str, &str)] = &[
    ("sneak_attack", "Sneak Attack"),
    ("sudden_strike", "Sudden Strike"),
    ("skirmish", "Skirmish"),
];

const COMMON_FIELDS: &[F<'static>] = &[
    F::Text("Target of the queued precision attack", "target"),
    F::Sel("Precision pool to pay from", "precision", PRECISION_POOLS),
    F::Text("Actual feat declaration source", "source"),
    F::Check(
        "This feat and its cost were declared before the attack roll",
        "declared_before_attack_roll",
    ),
];

pub(super) fn render(out: &mut String, id: &str, d: &CharacterDraft) {
    if ["Rogue", "Spellthief", "Ninja", "Scout"]
        .iter()
        .all(|class| d.level_in_class(class) == 0)
        && d.class_play
            .martial_stealth
            .sensory_ambush_effects
            .is_empty()
    {
        return;
    }
    let mut ui = FormCtx::new(out, id, d.class_play.revision);
    ui.details_intro(
        "Dazzling Strike and Ring the Ear (Dragon 344)",
        "Original magazine rules, pp.102–103. Acquire the exact magazine feat and queue the actual precision attack first. Each declared feat pays distinct dice from its selected pool; at least one die must remain after all ambush costs. The next native melee attempt consumes these declarations even on a miss or a different target.",
        |ui| {
            render_dazzling_strike(ui, d);
            render_ring_the_ear(ui, d);
            render_effects(ui, d);
        },
    );
}

fn render_dazzling_strike(ui: &mut FormCtx, d: &CharacterDraft) {
    ui.form(
        FormSpec::new("dazzling_strike_queue", "Declare Dazzling Strike")
            .defs(COMMON_FIELDS)
            .defs(&[
                F::NumVal(
                    "Precision dice to sacrifice; also the number of dazzled rounds",
                    "dice_forgone",
                    "1",
                ),
                F::Text(
                    "Current illumination, uncovered sources and light paths evidence",
                    "illumination_source",
                ),
                F::Check(
                    "Current native light and darkness paths are clear and their sources uncovered",
                    "native_paths_uncovered",
                ),
                F::Check(
                    "Self's current position has sourced ambient bright light if native light does not establish it",
                    "ambient_bright_self",
                ),
                F::Check(
                    "The target's current position has sourced ambient bright light if native light does not establish it",
                    "ambient_bright_target",
                ),
            ])
            .footer("Both actual positions must be brightly illuminated. Light and Daylight use their live source positions and bright radii. Darkvision and low-light vision do not make the area bright. Refresh the declaration after time, positions or light sources change. Unresolved magical-darkness overlap is not overridden by ambient evidence."),
    );
    if let Some(pending) = &d.class_play.martial_stealth.dazzling_strike_attack {
        ui.p(format!(
            "Dazzling Strike pending against {}, paying {} {:?} dice; {} rounds on a qualified hit. {}",
            pending.target,
            pending.dice_forgone,
            pending.precision,
            pending.dice_forgone,
            pending.source
        ));
        ui.action("dazzling_strike_clear", "Clear unused Dazzling Strike");
    }
}

fn render_ring_the_ear(ui: &mut FormCtx, d: &CharacterDraft) {
    ui.form(
        FormSpec::new("ring_the_ear_queue", "Declare Ring the Ear")
            .defs(COMMON_FIELDS)
            .defs(&[
                F::Num("Target's actual Fortitude d20", "fortitude_die"),
                F::Text(
                    "Actual class selected for the printed class-level DC",
                    "dc_class",
                ),
                F::Text("Source resolving which class level applies", "dc_class_source"),
            ])
            .footer("Requires Improved Unarmed Strike and an actual unarmed strike setup. Sacrifice one die; Fortitude DC is 10 + half the selected actual class level + Strength modifier. The magazine does not settle which class to use for a multiclass character. The die is paid on either save result; failure prevents hearing for one minute."),
    );
    if let Some(pending) = &d.class_play.martial_stealth.ring_the_ear_attack {
        ui.p(format!(
            "Ring the Ear pending against {}, paying one {:?} die; DC class {}. {}",
            pending.target, pending.precision, pending.dc_class, pending.dc_class_source
        ));
        ui.action("ring_the_ear_clear", "Clear unused Ring the Ear");
    }
}

fn render_effects(ui: &mut FormCtx, d: &CharacterDraft) {
    for effect in &d.class_play.martial_stealth.sensory_ambush_effects {
        let active = effect.started <= d.class_play.scene.encounter.seconds
            && effect.expires > d.class_play.scene.encounter.seconds
            && effect.ended.is_none()
            && effect.save.as_ref().is_none_or(|save| !save.passed);
        ui.p(format!(
            "{:?} against {}: paid {:?} {:?} dice; started {}, expires {}, active {}. {}",
            effect.kind,
            effect.target,
            effect.forgone_dice,
            effect.precision,
            effect.started,
            effect.expires,
            active,
            effect.source
        ));
        if let Some(save) = &effect.save {
            ui.p(format!(
                "Fortitude {} + {} vs {}, passed {}; actual {} level {}, Strength modifier {}. {}",
                save.die,
                save.bonus,
                save.dc,
                save.passed,
                save.dc_class,
                save.class_level,
                save.strength_modifier,
                save.source
            ));
        }
        if let Some((at, reason)) = &effect.ended {
            ui.p(format!("Effect ended at {at}: {reason}"));
        }
    }
}

pub(super) fn execute(
    engine: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> FormResult<PlayResult> {
    let pool = || -> FormResult<AmbushPrecisionPool> {
        serde_json::from_value(serde_json::Value::String(value(f, "precision")?.into()))
            .map_err(|_| FormError::invalid_field("Invalid ambush precision pool"))
    };
    match value(f, "op")? {
        "dazzling_strike_queue" => Ok(engine.queue_dazzling_strike_attack(
            d,
            pcgen_engine::sensory_ambush::DazzlingStrikeRequest {
                target: value(f, "target")?,
                precision: pool()?,
                dice_forgone: number(f, "dice_forgone")?,
                illumination: DazzlingIllumination {
                    ambient_bright_self: f.contains_key("ambient_bright_self"),
                    ambient_bright_target: f.contains_key("ambient_bright_target"),
                    native_paths_uncovered: f.contains_key("native_paths_uncovered"),
                    source: value(f, "illumination_source")?.into(),
                },
                source_text: value(f, "source")?,
                declared_before_attack_roll: f.contains_key("declared_before_attack_roll"),
            },
        )?),
        "ring_the_ear_queue" => Ok(engine.queue_ring_the_ear_attack(
            d,
            pcgen_engine::sensory_ambush::RingTheEarRequest {
                target: value(f, "target")?,
                precision: pool()?,
                fortitude_die: number(f, "fortitude_die")?,
                dc_class: value(f, "dc_class")?,
                dc_class_source: value(f, "dc_class_source")?,
                source_text: value(f, "source")?,
                declared_before_attack_roll: f.contains_key("declared_before_attack_roll"),
            },
        )?),
        "dazzling_strike_clear" => Ok(engine.clear_dazzling_strike_attack(d)?),
        "ring_the_ear_clear" => Ok(engine.clear_ring_the_ear_attack(d)?),
        _ => Err(FormError::invalid_field(
            "Unknown Dragon 344 sensory ambush action",
        )),
    }
}
