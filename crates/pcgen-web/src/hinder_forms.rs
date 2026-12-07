//! Dragon #344 Hinder declarations and ordinary affected-actor movement.
use super::{
    form_spec::{FieldBuilder, FieldDef as F, FormCtx, FormSpec},
    forms::{number, value, FormError, FormResult},
};
use pcgen_engine::{class_play::PlayResult, CharacterDraft, Engine};
use std::collections::BTreeMap;

pub(super) fn render(out: &mut String, id: &str, d: &CharacterDraft) {
    if d.level_in_class("Scout") == 0 && d.class_play.martial_stealth.hinder_effects.is_empty() {
        return;
    }
    let mut ui = FormCtx::new(out, id, d.class_play.revision);
    ui.details_intro(
        "Hinder (Dragon 344): Skirmish ambush",
        "Dragon #344 pp.102–103. Requires Improved Initiative and Skirmish +2d6. Declare before the attack and sacrifice one qualified Skirmish die while retaining at least one. A hit reduces base land speed by the chosen amount, up to ten feet, for one minute. Separate hits stack to a five-foot floor and expire independently. Other movement modes are unaffected.",
        |ui| {
            ui.form_defs(
                "hinder_land_profile",
                "Record target land-speed baseline",
                &[
                    F::Text("Registered target actor ID", "target"),
                    F::NumVal(
                        "Actual unhindered base land speed, in feet",
                        "base_land_speed",
                        "30",
                    ),
                    F::Text("Actual form and base land speed source", "source"),
                ],
            );
            ui.status_items(
                d.class_play
                    .martial_stealth
                    .hinder_land_profiles
                    .iter()
                    .map(|(target, profile)| {
                        format!(
                            "{target}: unhindered base land speed {} feet, recorded at second {}. {}",
                            profile.base_land_speed, profile.seconds, profile.source
                        )
                    }),
            );
            ui.form(
                FormSpec::new(
                    "hinder_queue",
                    "Declare Hinder on the next native melee attack",
                )
                .defs(&[
                    F::Text("Target of the queued Skirmish attack", "target"),
                    F::NumVal("Chosen reduction, 1 through 10 feet", "reduction_feet", "10"),
                    F::Text("Actual declaration source", "source"),
                    F::Check(
                        "Hinder was declared before this attack roll",
                        "declared_before_attack_roll",
                    ),
                ])
                .footer("Queue actual Skirmish first. Hinder specifically spends Skirmish. Combining it with Eldritch Erosion paid from the same pool requires four dice: two for Erosion, one for Hinder and one retained."),
            );
            if let Some(pending) = &d.class_play.martial_stealth.hinder_attack {
                ui.p(format!(
                    "Pending target {}, reduction {} feet, declared at {}. {}",
                    pending.target, pending.reduction_feet, pending.declared, pending.source
                ));
                ui.action("hinder_clear", "Clear unused Hinder declaration");
            }
            let now = d.class_play.scene.encounter.seconds;
            ui.status_items(
                d.class_play
                    .martial_stealth
                    .hinder_effects
                    .iter()
                    .map(|effect| {
                        format!(
                            "{}: {}-foot reduction, paid Skirmish die {}, started {}, expires {}, currently active {}. {}",
                            effect.target,
                            effect.reduction_feet,
                            effect.forgone_die,
                            effect.started,
                            effect.expires,
                            effect.started <= now && effect.expires > now,
                            effect.source
                        )
                    }),
            );
            ui.form(
                FormSpec::new(
                    "hinder_land_move",
                    "Move actor within current land-speed budget",
                )
                .defs(&[
                    F::Text("Registered external moving actor ID", "target"),
                    F::Text("Unique actual move-action event ID", "event"),
                    F::NumVal("Destination grid x", "x", "0"),
                    F::NumVal("Destination grid y", "y", "0"),
                    F::NumVal("Actual complete route length in feet", "path_feet", "5"),
                    F::Text(
                        "Actual move action, route, speed conditions and reactions source",
                        "source",
                    ),
                    F::Check(
                        "This external actor has the actual move action available",
                        "move_action_available",
                    ),
                    F::Check(
                        "This is ordinary unobstructed land movement without armor/load or other speed changes",
                        "ordinary_land_conditions",
                    ),
                    F::Check(
                        "All required opportunities and reactions are absent or resolved",
                        "opportunities_resolved",
                    ),
                ])
                .footer("The route is bounded by the actor's Hinder-adjusted land speed and changes its actual position. The external actor's action availability is sourced; this does not spend self's action or implement a full external turn. Self uses its existing native movement consumers."),
            );
            ui.status_items(
                d.class_play
                    .martial_stealth
                    .hinder_moves
                    .iter()
                    .map(|(event, movement)| {
                        format!(
                            "{event}: {} moved {} feet from {:?} to {:?}; speed {}/{} feet after Hinder, second {}. {}",
                            movement.target,
                            movement.path_feet,
                            movement.from,
                            movement.to,
                            movement.effective_land_speed,
                            movement.base_land_speed,
                            movement.seconds,
                            movement.source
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
        "hinder_land_profile" => Ok(engine.record_hinder_land_profile(
            d,
            value(f, "target")?,
            number(f, "base_land_speed")?,
            value(f, "source")?,
        )?),
        "hinder_queue" => Ok(engine.queue_hinder_attack(
            d,
            value(f, "target")?,
            pcgen_core::ambush::AmbushPrecisionPool::Skirmish,
            number(f, "reduction_feet")?,
            value(f, "source")?,
            f.contains_key("declared_before_attack_roll"),
        )?),
        "hinder_clear" => Ok(engine.clear_hinder_attack(d)?),
        "hinder_land_move" => Ok(engine.move_hindered_actor(
            d,
            &pcgen_core::ambush_hinder::HinderLandMoveRequest {
                target: value(f, "target")?.into(),
                event: value(f, "event")?.into(),
                x: value(f, "x")?
                    .parse()
                    .map_err(|_| FormError::invalid_field("Invalid destination x"))?,
                y: value(f, "y")?
                    .parse()
                    .map_err(|_| FormError::invalid_field("Invalid destination y"))?,
                path_feet: number(f, "path_feet")?,
                move_action_available: f.contains_key("move_action_available"),
                ordinary_land_conditions: f.contains_key("ordinary_land_conditions"),
                opportunities_resolved: f.contains_key("opportunities_resolved"),
                source: value(f, "source")?.into(),
            },
        )?),
        _ => Err(FormError::invalid_field("Unknown Hinder action")),
    }
}
