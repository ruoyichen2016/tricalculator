//! Original Dragon #344 Painful Strike: physiology, declaration and timed effect.
use super::{
    form_spec::{FieldDef as F, FormCtx},
    forms::{value, FormError, FormResult},
};
use pcgen_engine::{class_play::PlayResult, CharacterDraft, Engine};
use std::collections::BTreeMap;

const PRECISION_POOLS: &[(&str, &str)] = &[
    ("sneak_attack", "Sneak Attack"),
    ("sudden_strike", "Sudden Strike"),
    ("skirmish", "Skirmish"),
];

pub(super) fn render(out: &mut String, id: &str, d: &CharacterDraft) {
    let mut ui = FormCtx::new(out, id, d.class_play.revision);
    ui.status_items(
        d.class_play
            .martial_stealth
            .stunning_fist_stuns
            .iter()
            .map(|stun| {
                format!(
                    "Stunning Fist on {}: applied own turn {}, ends before own turn {}, ended at {:?}; source {}.",
                    stun.target, stun.applied_turn, stun.ends_on_turn, stun.ended, stun.source
                )
            }),
    );
    ui.status_items(
        d.class_play
            .martial_stealth
            .stunned_held_drops
            .iter()
            .map(|drop| {
                format!(
                    "Stunned held-object drop: actor {}, second {}, hands/items {:?}; unresolved hand facts {}. Source {}.",
                    drop.target, drop.seconds, drop.items, drop.unresolved_hands, drop.source
                )
            }),
    );
    render_burning_link(&mut ui, d);
    if ["Rogue", "Spellthief", "Ninja", "Scout"]
        .iter()
        .all(|class| d.level_in_class(class) == 0)
        && d.class_play
            .martial_stealth
            .painful_strike_effects
            .is_empty()
        && d.class_play.martial_stealth.lacerate_outcomes.is_empty()
    {
        return;
    }
    ui.details_wrap(
        "Painful Strike and Lacerate (Dragon 344)",
        "Painful Strike requires Strength 13, Power Attack and precision +3d6; pays two distinct dice. Lacerate additionally requires Intelligence 13, Combat Expertise, Improved Disarm and precision +4d6; pays three distinct dice, retaining one. Record actual pain physiology before either attack.",
        "Repeated hits retain separate durations without multiplying the penalty. The magazine specifies no cure; ordinary HP healing and Heal do not remove this effect. Changed physiology or exceptional pain-removal rules need separate resolution. Lacerate now has native paid melee delivery and a two-hand ledger; imported enemy delivery, other anatomies and complete equipment/hand-action coverage remain incomplete.",
        |ui| {
            render_lacerate(ui, d);
            render_painful_strike(ui, d);
        },
    );
}

fn render_burning_link(ui: &mut FormCtx, d: &CharacterDraft) {
    ui.details_intro(
        "Burning Link (Dragon 344)",
        "Only remaining precision damage transfers to a source-bound class-linked creature after a distinct two-die cost. Record recipient HP and DR; base weapon, Strength, poison and energy packets stay on the attacked master.",
        |ui| {
            ui.form_defs(
                "burning_link_record",
                "Record directed connection",
                &[
                    F::Text("Unique connection ID", "connection"),
                    F::Text("Attacked class master", "master"),
                    F::Text("Linked recipient actor", "recipient"),
                    F::Text("Source class", "class_id"),
                    F::Text("Actual source class level", "level"),
                    F::Text(
                        "Granted benefit: hit_dice, hit_points or abilities",
                        "benefit",
                    ),
                    F::Text("Actual class-level grant evidence", "source"),
                    F::Check(
                        "Actual class-level connection, not merely allied status",
                        "actual",
                    ),
                ],
            );
            ui.form_defs(
                "burning_link_queue",
                "Declare Burning Link",
                &[
                    F::Text("Attacked master", "target"),
                    F::Text("Actual connection ID", "connection"),
                    F::Text(
                        "Precision: sneak_attack, sudden_strike or skirmish",
                        "precision",
                    ),
                    F::Text(
                        "Linked recipient massive-damage Fortitude d20 (if needed)",
                        "massive_roll",
                    ),
                    F::Text(
                        "Actual pre-roll declaration and packet interpretation source",
                        "source",
                    ),
                    F::Check("Declared before attack roll", "before_roll"),
                ],
            );
            ui.form_defs(
                "burning_link_end",
                "End class connection",
                &[
                    F::Text("Actual connection ID", "connection"),
                    F::Text("Actual termination evidence", "source"),
                ],
            );
            ui.action("burning_link_clear", "Clear unused Burning Link declaration");
            ui.status_items(
                d.class_play
                    .martial_stealth
                    .burning_link_outcomes
                    .iter()
                    .map(|effect| {
                        format!(
                            "Burning Link {} to {}: paid {:?}, precision {}, applied {}, nonlethal {} at {}.",
                            effect.attack.target,
                            effect.recipient,
                            effect.forgone_dice,
                            effect.transferred_precision,
                            effect.applied_damage,
                            effect.nonlethal,
                            effect.seconds
                        )
                    }),
            );
        },
    );
}

fn render_lacerate(ui: &mut FormCtx, d: &CharacterDraft) {
    ui.form_defs(
        "lacerate_hands",
        "Register Lacerate hand profile",
        &[
            F::Text("Actual hand owner actor", "target"),
            F::TextVal(
                "Two hand names and held identities (JSON object, null for empty)",
                "hands",
                r#"{"left":null,"right":null}"#,
            ),
            F::Text("Actual anatomy and held-object evidence", "source"),
            F::Check("Actual current hand facts", "actual"),
        ],
    );
    ui.form_defs(
        "lacerate_queue",
        "Declare Lacerate",
        &[
            F::Text("Target", "target"),
            F::Text("Chosen actual hand", "hand"),
            F::Text(
                "Precision: sneak_attack, sudden_strike or skirmish",
                "precision",
            ),
            F::Text("Fortitude d20", "die"),
            F::Text(
                "Character-level and post-mitigation attack-damage DC interpretation evidence",
                "dc_source",
            ),
            F::Text("Before-roll declaration evidence", "source"),
            F::Check("Declared before attack roll", "before_roll"),
        ],
    );
    ui.action("lacerate_clear", "Clear unused Lacerate declaration");
    ui.form_defs(
        "lacerate_pickup",
        "Pick up actual dropped object (move action)",
        &[
            F::Text("Usable self hand", "hand"),
            F::Text("Actual dropped object identity", "item"),
            F::Text("Resolved reach and pickup opportunities evidence", "source"),
            F::Check("Object reachable and opportunities resolved", "reachable"),
        ],
    );
    ui.status_items(
        d.class_play
            .martial_stealth
            .lacerate_outcomes
            .iter()
            .map(|effect| {
                format!(
                    "Lacerate {} hand {}: DC {}, damage {}, saved {}, expires {}, dropped {:?}.",
                    effect.target,
                    effect.hand,
                    effect.dc,
                    effect.damage,
                    effect.saved,
                    effect.expires,
                    effect.dropped
                )
            }),
    );
}

fn render_painful_strike(ui: &mut FormCtx, d: &CharacterDraft) {
    ui.form_defs(
        "painful_strike_target",
        "Record pain susceptibility",
        &[
            F::Text("Registered target actor ID", "target"),
            F::Text(
                "Actual physiology, pain susceptibility and immunity source",
                "source",
            ),
            F::Check("This actual living creature can feel pain", "can_feel_pain"),
            F::Check(
                "These are the creature's actual current physiology facts",
                "actual_physiology",
            ),
        ],
    );
    ui.status_items(
        d.class_play
            .martial_stealth
            .painful_strike_targets
            .iter()
            .map(|(target, profile)| {
                format!(
                    "{target}: {:?}, {}, pain-capable {}; recorded {}. {}",
                    profile.body,
                    profile.creature_type,
                    profile.can_feel_pain,
                    profile.recorded,
                    profile.source
                )
            }),
    );
    ui.form_defs(
        "painful_strike_queue",
        "Declare Painful Strike on the next melee attempt",
        &[
            F::Text("Target of the already queued precision attack", "target"),
            F::Sel("Precision pool", "precision", PRECISION_POOLS),
            F::Text("Actual declaration source", "source"),
            F::Check(
                "The feat and two-die payment were declared before this attack roll",
                "declared_before_attack_roll",
            ),
        ],
    );
    if let Some(pending) = &d.class_play.martial_stealth.painful_strike_attack {
        ui.p(format!(
            "Pending against {}, paying two {:?} dice. {}",
            pending.target, pending.precision, pending.source
        ));
        ui.action(
            "painful_strike_clear",
            "Clear unused Painful Strike declaration",
        );
    }
    ui.status_items(
        d.class_play
            .martial_stealth
            .painful_strike_effects
            .iter()
            .map(|effect| {
                format!(
                    "{}: paid {:?} {:?} dice, started {}, expires {}, active {}. Physiology: {}. Declaration: {}",
                    effect.target,
                    effect.forgone_dice,
                    effect.precision,
                    effect.started,
                    effect.expires,
                    effect.started <= d.class_play.scene.encounter.seconds
                        && effect.expires > d.class_play.scene.encounter.seconds,
                    effect.pain_source.source,
                    effect.source
                )
            }),
    );
}

pub(super) fn execute(
    engine: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> FormResult<PlayResult> {
    match value(f, "op")? {
        "burning_link_record" => Ok(engine.record_burning_link_connection(
            d,
            pcgen_engine::ambush::BurningLinkConnectionRequest {
                id: value(f, "connection")?,
                master: value(f, "master")?,
                recipient: value(f, "recipient")?,
                class_id: value(f, "class_id")?,
                class_level: value(f, "level")?
                    .parse()
                    .map_err(|_| FormError::invalid_field("Invalid source class level"))?,
                benefit: serde_json::from_value(serde_json::Value::String(
                    value(f, "benefit")?.into(),
                ))
                .map_err(|_| FormError::invalid_field("Invalid class-linked benefit"))?,
                evidence: value(f, "source")?,
                actual_class_grant: f.contains_key("actual"),
            },
        )?),
        "burning_link_end" => Ok(engine.end_burning_link_connection(
            d,
            value(f, "connection")?,
            value(f, "source")?,
        )?),
        "burning_link_clear" => Ok(engine.clear_burning_link(d)?),
        "burning_link_queue" => {
            let massive_roll = f
                .get("massive_roll")
                .filter(|value| !value.trim().is_empty())
                .map(|value| {
                    value.parse::<u32>().map_err(|_| {
                        FormError::invalid_field("Invalid linked-recipient massive-damage d20")
                    })
                })
                .transpose()?;
            Ok(engine.queue_burning_link(
                d,
                pcgen_core::ambush::BurningLinkAttack {
                    target: value(f, "target")?.into(),
                    connection: value(f, "connection")?.into(),
                    precision: serde_json::from_value(serde_json::Value::String(
                        value(f, "precision")?.into(),
                    ))
                    .map_err(|_| FormError::invalid_field("Invalid Burning Link precision pool"))?,
                    massive_roll,
                    declared: d.class_play.scene.encounter.seconds,
                    source: value(f, "source")?.into(),
                },
                f.contains_key("before_roll"),
            )?)
        }
        "lacerate_hands" => Ok(engine.record_lacerate_hands(
            d,
            value(f, "target")?,
            serde_json::from_str(value(f, "hands")?).map_err(|error| {
                FormError::invalid_field(format!("Invalid hand profile: {error}"))
            })?,
            value(f, "source")?,
            f.contains_key("actual"),
        )?),
        "lacerate_queue" => Ok(engine.queue_lacerate(
            d,
            pcgen_core::painful_strike::LacerateAttack {
                target: value(f, "target")?.into(),
                hand: value(f, "hand")?.into(),
                precision: serde_json::from_value(serde_json::Value::String(
                    value(f, "precision")?.into(),
                ))
                .map_err(|_| FormError::invalid_field("Invalid Lacerate precision pool"))?,
                fortitude_die: value(f, "die")?
                    .parse()
                    .map_err(|_| FormError::invalid_field("Invalid Fortitude d20"))?,
                dc_source: value(f, "dc_source")?.into(),
                declared: d.class_play.scene.encounter.seconds,
                source: value(f, "source")?.into(),
            },
            f.contains_key("before_roll"),
        )?),
        "lacerate_clear" => Ok(engine.clear_lacerate(d)?),
        "lacerate_pickup" => Ok(engine.pick_up_lacerate_object(
            d,
            value(f, "hand")?,
            value(f, "item")?,
            value(f, "source")?,
            f.contains_key("reachable"),
        )?),
        "painful_strike_target" => Ok(engine.record_painful_strike_target(
            d,
            value(f, "target")?,
            f.contains_key("can_feel_pain"),
            value(f, "source")?,
            f.contains_key("actual_physiology"),
        )?),
        "painful_strike_queue" => Ok(engine.queue_painful_strike_attack(
            d,
            value(f, "target")?,
            serde_json::from_value(serde_json::Value::String(value(f, "precision")?.into()))
                .map_err(|_| FormError::invalid_field("Invalid Painful Strike precision pool"))?,
            value(f, "source")?,
            f.contains_key("declared_before_attack_roll"),
        )?),
        "painful_strike_clear" => Ok(engine.clear_painful_strike_attack(d)?),
        _ => Err(FormError::invalid_field("Unknown Painful Strike action")),
    }
}
