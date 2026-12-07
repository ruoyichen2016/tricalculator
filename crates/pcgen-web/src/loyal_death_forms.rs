//! PHB II p.27: intact-body injury choice and explicit survival settlement.
use super::{
    form_spec::{FieldBuilder, FieldDef as F, FormCtx, FormSpec},
    forms::{value, FormError, FormResult},
};
use pcgen_engine::{class_play::PlayResult, CharacterDraft, Engine};
use std::collections::BTreeMap;

const CHALLENGE_ORDER_OPTIONS: &[(&str, &str)] = &[
    ("", "Choose the original pre-damage ruling"),
    (
        "defeat_first",
        "Challenge loss/reward before survival payment",
    ),
    (
        "survival_first",
        "Survival payment before challenge loss/reward",
    ),
];

const SURVIVAL_TRANSITIONS: &[(&str, &str)] = &[
    (
        "continue",
        "Continue at deadline: intact body, spend one challenge use",
    ),
    ("stop", "Stop with intact body: settle current HP"),
    (
        "destroy",
        "Actual body destroyed: end survival and mark death",
    ),
];

pub(super) fn render(out: &mut String, id: &str, d: &CharacterDraft) {
    if d.level_in_class("Knight") < 20
        && d.class_play.combat.loyal_death_uses.is_empty()
        && d.class_play
            .combat
            .loyal_death_closed_declarations
            .is_empty()
    {
        return;
    }
    let mut ui = FormCtx::new(out, id, d.class_play.revision);
    ui.details_wrap(
        "Loyal Beyond Death",
        "Declare the actual intact-body survival choice before a supported direct weapon or native spell injury. If final HP reaches zero or below, spend one shared Knight's Challenge use for one more round. Damage is not reduced and no extra action is granted.",
        "At the deadline, advance no further until continuing or settling. Stopping at HP -10 or below causes death; HP above -10 preserves survival unless another death cause applies, with appropriate unconsciousness. No resurrection, HP recovery, immunity to independent death effects or ignored nonlethal/sleep conditions is granted. Other initial damage channels and body regimes remain incomplete.",
        |ui| {
            ui.status_items(
                d.class_play
                    .combat
                    .loyal_death_closed_declarations
                    .iter()
                    .map(|closed| {
                        format!(
                            "Unused survival declaration {} closed at {}: {}. Original source {}. No survival challenge use spent.",
                            closed.declaration.hit,
                            closed.closed,
                            closed.reason,
                            closed.declaration.source
                        )
                    }),
            );
            render_declaration_or_forms(ui, d);
            render_uses(ui, d);
        },
    );
}

fn render_declaration_or_forms(ui: &mut FormCtx, d: &CharacterDraft) {
    if let Some(declaration) = &d.class_play.combat.loyal_death_declaration {
        ui.p(format!(
            "Declared injury {}, second {}. {}",
            declaration.hit, declaration.seconds, declaration.source
        ));
        if let Some(spell) = &declaration.spell {
            ui.p(format!(
                "Original casting {}, spell {}, resolution {}, CL {}, save DC {}.",
                spell.casting, spell.spell, spell.event, spell.caster_level, spell.save_dc
            ));
        }
        if let Some(redirect) = &declaration.redirect {
            ui.p(format!(
                "Original Shield Ally hit {}, attacker {}, ally {}, split {:?}, DR ordering {:?}.",
                redirect.hit,
                redirect.attacker,
                redirect.ally,
                redirect.absorption.share,
                redirect.absorption.mitigation
            ));
        }
        if let Some(order) = declaration.challenge_order {
            ui.p(format!(
                "Pre-damage simultaneous-effect order {order:?}: {}",
                declaration
                    .order_source
                    .as_deref()
                    .unwrap_or("Missing source")
            ));
        } else {
            ui.form(
                FormSpec::new("loyal_death_order", "Record pre-damage ordering ruling")
                    .defs(&[
                        F::ReqSel(
                            "Actual table ruling for simultaneous challenge defeat and survival",
                            "order",
                            CHALLENGE_ORDER_OPTIONS,
                        ),
                        F::Text("Original simultaneous-effect ruling source", "source"),
                        F::Check(
                            "This ruling is established before this injury's damage is rolled/resolved",
                            "before_damage",
                        ),
                    ])
                    .footer("Required when this injury also triggers Fighting Challenge loss or Test of Mettle reward. No official ordering is inferred."),
            );
        }
        ui.action("loyal_death_clear", "Clear unused injury declaration");
    } else if !d
        .class_play
        .combat
        .loyal_death_uses
        .iter()
        .any(|record| record.ended.is_none())
    {
        ui.form_defs(
            "loyal_death_declare",
            "Declare intact-body survival choice",
            &[
                F::Text("Current direct incoming weapon hit ID on self", "hit"),
                F::Text("Actual injury choice and intact-body evidence", "source"),
                F::Check(
                    "This actual injury leaves the body intact; survival is chosen before its damage resolves",
                    "body_intact",
                ),
            ],
        );
        ui.form(
            FormSpec::new("loyal_death_spell", "Declare survival for this spell injury")
                .defs(&[
                    F::Text("Actual native HP-damaging casting ID", "casting"),
                    F::Text(
                        "Original spell injury choice and intact-body evidence",
                        "source",
                    ),
                    F::Check(
                        "This actual spell injury leaves the body intact; survival is chosen before damage",
                        "body_intact",
                    ),
                ])
                .footer("Binds the current self-target resolution, including its round/contact identity and original CL/DC. Disintegration and other unsupported body/death regimes cannot use this route."),
        );
        ui.form(
            FormSpec::new(
                "loyal_death_redirect",
                "Declare survival for Shield Ally absorption",
            )
            .defs(&[
                F::Text(
                    "Current original weapon hit with Shield Ally absorption already committed",
                    "hit",
                ),
                F::Text("Actual absorbed injury and intact-body evidence", "source"),
                F::Check(
                    "The committed absorbed injury leaves my body intact; survival is chosen before damage",
                    "body_intact",
                ),
            ])
            .footer("Protects only the knight's actual absorbed packet. The original ally, attacker, split and DR ordering remain captured."),
        );
    }
}

fn render_uses(ui: &mut FormCtx, d: &CharacterDraft) {
    for record in &d.class_play.combat.loyal_death_uses {
        ui.p(format!(
            "Hit {}, activated {}, current deadline {}, paid rounds {}, ended {:?}. {}",
            record.hit,
            record.activated,
            record.expires,
            record.payments.len(),
            record.ended,
            record.source
        ));
        if let Some(spell) = &record.spell {
            ui.p(format!(
                "Original spell trigger: {} / {}, spell {}, CL {}, DC {}.",
                spell.casting, spell.event, spell.spell, spell.caster_level, spell.save_dc
            ));
        }
        if let Some(redirect) = &record.redirect {
            ui.p(format!(
                "Original absorbed injury: hit {}, attacker {}, ally {}, split {:?}, DR ordering {:?}.",
                redirect.hit,
                redirect.attacker,
                redirect.ally,
                redirect.absorption.share,
                redirect.absorption.mitigation
            ));
        }
        if let Some(order) = record.challenge_order {
            ui.p(format!(
                "Captured challenge/survival order {order:?}: {}",
                record.order_source.as_deref().unwrap_or("Missing source")
            ));
        }
        for (seconds, source) in &record.payments {
            ui.p(format!("Challenge use spent at {seconds}: {source}"));
        }
        if record.ended.is_none() {
            ui.form_defs(
                "loyal_death_settle",
                "Apply selected survival transition",
                &[
                    F::Sel(
                        "Actual survival transition",
                        "transition",
                        SURVIVAL_TRANSITIONS,
                    ),
                    F::Text(
                        "Actual continuation, cessation or body-destruction evidence",
                        "source",
                    ),
                ],
            );
        }
    }
}

pub(super) fn execute(
    engine: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> FormResult<PlayResult> {
    match value(f, "op")? {
        "loyal_death_declare" => Ok(engine.declare_loyal_death(
            d,
            value(f, "hit")?,
            value(f, "source")?,
            f.contains_key("body_intact"),
        )?),
        "loyal_death_spell" => Ok(engine.declare_loyal_death_spell(
            d,
            value(f, "casting")?,
            value(f, "source")?,
            f.contains_key("body_intact"),
        )?),
        "loyal_death_redirect" => Ok(engine.declare_loyal_death_redirect(
            d,
            value(f, "hit")?,
            value(f, "source")?,
            f.contains_key("body_intact"),
        )?),
        "loyal_death_order" => Ok(engine.set_loyal_death_order(
            d,
            match value(f, "order")? {
                "defeat_first" => pcgen_core::loyal_death::KnightSurvivalOrder::DefeatFirst,
                "survival_first" => pcgen_core::loyal_death::KnightSurvivalOrder::SurvivalFirst,
                _ => {
                    return Err(FormError::invalid_field(
                        "Choose the actual original challenge/survival ordering ruling",
                    ))
                }
            },
            value(f, "source")?,
            f.contains_key("before_damage"),
        )?),
        "loyal_death_clear" => Ok(engine.clear_loyal_death_declaration(d)?),
        "loyal_death_settle" => match value(f, "transition")? {
            "continue" => Ok(engine.settle_loyal_death(d, true, value(f, "source")?, true)?),
            "stop" => Ok(engine.settle_loyal_death(d, false, value(f, "source")?, true)?),
            "destroy" => Ok(engine.settle_loyal_death(d, false, value(f, "source")?, false)?),
            _ => Err(FormError::invalid_field(
                "Choose the actual survival transition",
            )),
        },
        _ => Err(FormError::invalid_field(
            "Unknown Loyal Beyond Death operation",
        )),
    }
}
