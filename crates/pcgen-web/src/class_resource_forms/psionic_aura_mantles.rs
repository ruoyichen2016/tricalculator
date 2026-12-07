//! Consolidated psionic aura and mantle forms (Complete Psionic):
//! - Consumption psychic aura (original PP payments and immediate PP theft)
//! - Consumption mantle (granted nearby-wound temporary HP reaction)
//! - Corruption and Madness psychic aura (hostile casting Concentration & SLA effects)
//! - Fate psychic aura (one chosen d20 per recipient per campaign day)
//! - Magic mantle (one-time Use Magic Device cross-class rank reconciliation)
//! - Pain and Suffering mantle (granted next-melee damage feedback)

use super::serde_form::{opt_scalar, parse_enum};
use crate::{
    form_spec::{FieldBuilder, FieldDef as F, FormCtx, FormSpec, StatusList},
    forms::{number, value, FormError, FormResult},
};
use pcgen_engine::{class_play::PlayResult, CharacterDraft, Engine};
use std::collections::BTreeMap;

const CASTING_KINDS: &[(&str, &str)] = &[
    ("spell", "Spell"),
    ("spell_like", "Spell-like ability"),
    ("power", "Power"),
];

const FATE_ROLL_KINDS: &[(&str, &str)] = &[
    ("melee_attack", "Self melee attack"),
    ("melee_confirmation", "Self melee critical confirmation"),
    ("spell_save", "Recipient spell saving throw"),
    ("psionic_focus", "Self Concentration to gain psionic focus"),
    ("bardic_knowledge", "Self Bardic Knowledge"),
    (
        "initiative",
        "Self initiative (subject is the new event ID)",
    ),
    (
        "performance_concentration",
        "Self Concentration to maintain a performance",
    ),
];

fn has_mantle(d: &CharacterDraft, name: &str) -> bool {
    d.ardent_mantles
        .values()
        .map(|record| record.mantle.as_str())
        .chain(
            d.divine_mind_mantles
                .values()
                .map(|record| record.mantle.as_str()),
        )
        .any(|mantle| mantle.eq_ignore_ascii_case(name))
}

fn render_gated(
    out: &mut String,
    id: &str,
    d: &CharacterDraft,
    show: bool,
    copy: (&str, &str, Option<&str>),
    body: impl FnOnce(&mut FormCtx),
) {
    if !show {
        return;
    }
    let mut ui = FormCtx::new(out, id, d.class_play.revision);
    match copy.2 {
        Some(footer) => ui.details_wrap(copy.0, copy.1, footer, body),
        None => ui.details_intro(copy.0, copy.1, body),
    }
}

fn render_sources<'a>(
    ui: &mut FormCtx,
    prefix: &str,
    sources: impl IntoIterator<Item = (&'a str, &'a str)>,
) {
    for (class, source) in sources {
        ui.p(format!("{prefix} {class}: {source}"));
    }
}

pub(crate) fn render_consumption_aura(out: &mut String, id: &str, d: &CharacterDraft) {
    render_gated(
        out,
        id,
        d,
        d.level_in_class("Divine Mind") > 0
            || !d.class_play.psionics.power_manifester_resources.is_empty(),
        (
            "Original power-point resources and Consumption aura",
            "Complete Psionic p.10. A Consumption reaction uses an immediate action and actual psionic focus to steal 1 power point, increasing to 2 at level 7, 3 at level 14 and 4 at level 20. If the theft would prevent the power, the manifestation is prevented and neither the power cost nor stolen points are paid. The reaction still spends its action and focus. A full reserve has no benefit; partial remaining capacity needs a separate ruling.",
            None,
        ),
        |ui| {
            ui.form_defs(
                "power_manifester_register",
                "Register original reserve once",
                &[
                    F::Text("Registered external manifester actor ID", "actor"),
                    F::NumVal("Actual remaining power points", "available", "0"),
                    F::NumVal("Actual maximum power points", "maximum", "0"),
                    F::NumVal("Actual manifester level", "manifester_level", "1"),
                    F::Text("Actual original resource and manifester source", "source"),
                    F::Check(
                        "This is the actual current external manifester profile",
                        "actual_profile",
                    ),
                ],
            );
            ui.form_defs(
                "manifestation_power_register",
                "Register known power without replenishing points",
                &[
                    F::Text("Registered external manifester actor ID", "actor"),
                    F::Text("Unique known-power resource ID", "resource"),
                    F::Text("Native psionic power name or ID", "power"),
                    F::Text(
                        "Actual known-power access, level and base cost source",
                        "source",
                    ),
                    F::NumVal("Actual power level", "power_level", "1"),
                    F::NumVal("Actual base power-point cost", "base_cost", "1"),
                    F::Check(
                        "This original actor actually knows this power at this level and cost",
                        "actual_known",
                    ),
                ],
            );
            for (actor, ledger) in &d.class_play.psionics.power_manifester_resources {
                ui.details_intro(
                    format!("Manifester {actor}"),
                    format!(
                        "Actual remaining PP {}/{}, manifester level {}, recorded at {}. {}",
                        ledger.available,
                        ledger.maximum,
                        ledger.manifester_level,
                        ledger.registered,
                        ledger.source
                    ),
                    |ui| {
                        ui.status_items(ledger.known.iter().map(|(resource, power)| {
                            format!(
                                "{resource}: {}, level {}, base {} PP. {}",
                                power.power, power.power_level, power.base_cost, power.source
                            )
                        }));
                    },
                );
            }
            ui.form(
                FormSpec::new(
                    "paid_power_attempt",
                    "Commit original power payment and applicable aura rules",
                )
                .defs(&[
                    F::Text("Unique actual manifestation attempt ID", "attempt"),
                    F::Text("Original manifester actor ID", "actor"),
                    F::Text("Original known-power resource ID", "resource"),
                    F::Text(
                        "Actual action, chosen cost, augmentation and other interruption source",
                        "source",
                    ),
                    F::NumVal("Actual chosen power-point cost", "cost", "1"),
                    F::Check(
                        "The original manifestation attempt is actually committed",
                        "actual_context",
                    ),
                    F::Check(
                        "Other original manifestation requirements and interruptions succeeded",
                        "other_succeeded",
                    ),
                    F::Check(
                        "Elect Consumption: spend self's actual focus and immediate action",
                        "consume",
                    ),
                ])
                .footer("For an enemy inside Corruption and Madness, first queue the matching Power Concentration input using this exact actor, attempt and resource. Payment and aura resolution are implemented here. Power effects, attacks, target saves, resistance and augmentation effects remain pending."),
            );
            let mut attempts = StatusList::new();
            for (attempt, result) in &d.class_play.psionics.paid_power_attempts {
                attempts.push_item(format!(
                    "{attempt}: {} uses {}, status {:?}, cost {}, paid {}, reserve {} → {}, second {}. {}",
                    result.actor,
                    result.resource,
                    result.status,
                    result.cost,
                    result.paid,
                    result.reserve_before,
                    result.reserve_after,
                    result.seconds,
                    result.source
                ));
                if let Some(reaction) = &result.consumption {
                    attempts.push_item(format!(
                        "Consumption: amount {}, stolen {}, gained {}, prevented {}; own reserve {} → {} / {}. Immediate action and focus spent. {}",
                        reaction.amount,
                        reaction.stolen,
                        reaction.gained,
                        reaction.prevented,
                        reaction.own_reserve_before,
                        reaction.own_reserve_after,
                        reaction.own_maximum,
                        reaction.aura_source
                    ));
                }
            }
            attempts.render_paragraphs(ui.out);
        },
    );
}

pub(crate) fn execute_consumption_aura(
    engine: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> FormResult<PlayResult> {
    match value(f, "op")? {
        "power_manifester_register" => Ok(engine.register_power_manifester(
            d,
            pcgen_engine::consumption_aura::PowerManifesterRequest {
                actor: value(f, "actor")?,
                available: number(f, "available")?,
                maximum: number(f, "maximum")?,
                manifester_level: number(f, "manifester_level")?,
                source: value(f, "source")?,
                actual_profile: f.contains_key("actual_profile"),
            },
        )?),
        "manifestation_power_register" => Ok(engine.register_manifestation_power(
            d,
            pcgen_engine::consumption_aura::ManifestationPowerRequest {
                actor: value(f, "actor")?,
                resource: value(f, "resource")?,
                power: value(f, "power")?,
                power_level: number(f, "power_level")?,
                base_cost: number(f, "base_cost")?,
                source: value(f, "source")?,
                actual_known: f.contains_key("actual_known"),
            },
        )?),
        "paid_power_attempt" => Ok(engine.record_paid_power_attempt(
            d,
            pcgen_engine::consumption_aura::PaidPowerAttemptRequest {
                attempt: value(f, "attempt")?,
                actor: value(f, "actor")?,
                resource: value(f, "resource")?,
                cost: number(f, "cost")?,
                consume: f.contains_key("consume"),
                source: value(f, "source")?,
                actual_context: f.contains_key("actual_context"),
                other_manifestation_succeeded: f.contains_key("other_succeeded"),
            },
        )?),
        _ => Err(FormError::invalid_field(
            "Unknown power payment or Consumption action",
        )),
    }
}

pub(crate) fn render_consumption_mantle(out: &mut String, id: &str, d: &CharacterDraft) {
    render_gated(
        out,
        id,
        d,
        has_mantle(d, "Consumption") || !d.class_play.psionics.consumption_wound_uses.is_empty(),
        (
            "Consumption mantle: nearby wound reaction",
            "When an eligible nearby creature is actually wounded, spend an immediate action and actual psionic focus for five temporary HP lasting up to one minute. This is the mantle's granted ability. It does not steal power points.",
            Some("This path supports the latest current living-creature HP wound within ten feet on the same plane. Nonlethal damage, fully absorbed temporary-HP damage, historical events and other body regimes need separate support. Repeated paid uses replace the same pool; they do not add together. Suppression withholds only unspent HP and does not pause expiry."),
        ),
        |ui| {
            if let Some((index, event)) = d
                .class_play
                .combat
                .native_damage_events
                .iter()
                .enumerate()
                .next_back()
            {
                ui.p(format!(
                    "Latest damage event {index}: {}, second {}, damage {}.",
                    event.target, event.seconds, event.damage
                ));
                if let Some(wound) = &event.wound {
                    ui.p(format!(
                        "Actual HP loss {}, body {:?}, captured distance {} feet; planes {:?} / {:?}.",
                        wound.hit_point_loss,
                        wound.target_body,
                        wound.distance_to_self,
                        wound.self_plane,
                        wound.target_plane
                    ));
                } else {
                    ui.p("This event has no supported actual-HP-wound evidence.");
                }
            }
            ui.form_defs(
                "consumption_wound_reaction",
                "Spend focus and immediate action for temporary HP",
                &[
                    F::Num("Latest eligible native damage event index", "damage_event"),
                    F::Text("Actual immediate trigger and circumstances source", "source"),
                    F::Check(
                        "This is the actual immediate wound window; positions and reaction timing are unchanged",
                        "actual_immediate_trigger",
                    ),
                ],
            );
            for record in &d.class_play.psionics.consumption_wound_uses {
                ui.p(format!(
                    "Damage event {}, wounded {}; five temporary HP granted at {}, original expiry {}, ended {:?}, suppressed remaining HP {:?}. {}",
                    record.damage_event,
                    record.wounded,
                    record.started,
                    record.expires,
                    record.ended,
                    record.suppressed_hp,
                    record.source
                ));
                render_sources(
                    ui,
                    "Consumption source",
                    record
                        .sources
                        .iter()
                        .map(|s| (s.class_id.as_str(), s.acquisition_source.as_str())),
                );
            }
        },
    );
}

pub(crate) fn execute_consumption_mantle(
    engine: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> FormResult<PlayResult> {
    Ok(engine.consume_nearby_wound(
        d,
        usize::try_from(number(f, "damage_event")?)
            .map_err(|_| FormError::invalid_field("Invalid damage event"))?,
        value(f, "source")?,
        f.contains_key("actual_immediate_trigger"),
    )?)
}

pub(crate) fn render_corruption_aura(out: &mut String, id: &str, d: &CharacterDraft) {
    render_gated(
        out,
        id,
        d,
        d.level_in_class("Divine Mind") > 0
            || !d.class_play.psionics.corruption_aura_outcomes.is_empty(),
        (
            "Corruption and Madness aura: hostile casting",
            "Complete Psionic p.12. An enemy inside the active aura makes Concentration against 10 + the emitter's Wisdom modifier + half Divine Mind level. A failed committed spell, power or spell-like activation spends its original resource and cannot produce an effect. Queue the check before committing that exact attempt. Powers use the separate original power-point payment workflow; psi-like ability execution remains pending.",
            None,
        ),
        |ui| {
            ui.form_defs(
                "corruption_aura_queue",
                "Queue this attempt's Concentration input",
                &[
                    F::Text("Unique actual casting attempt ID", "attempt"),
                    F::Text("Registered enemy actor ID", "actor"),
                    F::Text(
                        "Original spell-copy, known-spell, SLA or known-power resource ID",
                        "resource",
                    ),
                    F::Text(
                        "Actual enemy classification and complete Concentration modifier source",
                        "source",
                    ),
                    F::Sel("Original resource kind", "kind", CASTING_KINDS),
                    F::Num("Concentration d20", "die"),
                    F::NumVal("Complete Concentration modifier", "modifier", "0"),
                    F::Check(
                        "These are the actual current casting circumstances and original resource",
                        "actual_context",
                    ),
                ],
            );
            if let Some(check) = &d.class_play.psionics.corruption_aura_check {
                ui.p(format!(
                    "Pending {}: {} uses {}, {:?}, d20 {} + {}, at second {}. {}",
                    check.attempt,
                    check.actor,
                    check.resource,
                    check.kind,
                    check.die,
                    check.modifier,
                    check.seconds,
                    check.source
                ));
                ui.action("corruption_aura_clear", "Clear unused check input");
            }
            ui.status_items(
                d.class_play
                    .psionics
                    .corruption_aura_outcomes
                    .iter()
                    .map(|(attempt, outcome)| {
                        format!(
                            "{attempt}: {} Concentration {} vs DC {}, passed {}, at second {}. {}",
                            outcome.check.actor,
                            outcome.total,
                            outcome.dc,
                            outcome.passed,
                            outcome.check.seconds,
                            outcome.check.source
                        )
                    }),
            );
            if d.level_in_class("Spellthief") == 0 {
                ui.details("Original external spell resources and attempts", |ui| {
                    crate::source_resource_forms::spells(ui.out, ui.id, d);
                });
            }
            if d.level_in_class("Spellthief") < 5 {
                ui.details("Original external spell-like resources and attempts", |ui| {
                    crate::source_resource_forms::sla_registration(ui.out, ui.id, d);
                    crate::source_resource_forms::sla_attempt(ui.out, ui.id, d);
                });
            }
            ui.p("Use the existing external spell-effect form after a successful paid spell attempt. Successful paid spell-like attempts can produce supported effects below; target defenses still resolve separately. Touch, ranged-touch and psionic delivery need their own workflows.");
            for (attempt, record) in &d.class_play.psionics.corruption_sla_attempts {
                ui.p(format!(
                    "Paid SLA {attempt}: {} uses {} ({}), caster level {}, DC {}, aura passed {}, second {}, effect {}.",
                    record.actor,
                    record.resource,
                    record.spell,
                    record.caster_level,
                    record.save_dc,
                    record.aura_passed,
                    record.seconds,
                    record.casting.as_deref().unwrap_or("none")
                ));
                if record.aura_passed
                    && record.casting.is_none()
                    && record.seconds == d.class_play.scene.encounter.seconds
                {
                    ui.form(
                        FormSpec::new(
                            "corruption_sla_materialize",
                            "Create this paid SLA's effect once",
                        )
                        .hidden("attempt", attempt)
                        .defs(&[F::Check(
                            "All other original activation requirements succeeded",
                            "other_succeeded",
                        )]),
                    );
                }
            }
        },
    );
}

pub(crate) fn execute_corruption_aura(
    engine: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> FormResult<PlayResult> {
    match value(f, "op")? {
        "corruption_aura_queue" => Ok(engine.queue_corruption_aura_check(
            d,
            pcgen_engine::corruption_aura::CorruptionAuraCheckRequest {
                attempt: value(f, "attempt")?,
                actor: value(f, "actor")?,
                resource: value(f, "resource")?,
                kind: parse_enum(f, "kind", "Invalid casting kind")?,
                die: number(f, "die")?,
                modifier: value(f, "modifier")?
                    .parse()
                    .map_err(|_| FormError::invalid_field("Invalid Concentration modifier"))?,
                source: value(f, "source")?,
                actual_context: f.contains_key("actual_context"),
            },
        )?),
        "corruption_aura_clear" => Ok(engine.clear_corruption_aura_check(d)?),
        "corruption_sla_materialize" => Ok(engine.materialize_corruption_sla_attempt(
            d,
            value(f, "attempt")?,
            f.contains_key("other_succeeded"),
        )?),
        _ => Err(FormError::invalid_field(
            "Unknown Corruption and Madness aura action",
        )),
    }
}

pub(crate) fn render_fate_aura(out: &mut String, id: &str, d: &CharacterDraft) {
    render_gated(
        out,
        id,
        d,
        d.level_in_class("Divine Mind") > 0 || !d.class_play.psionics.fate_aura_uses.is_empty(),
        (
            "Fate psychic aura: one selected d20 per creature per day",
            "Complete Psionic p.12. The active aura supplies +2 insight, increasing at Divine Mind levels 5, 10 and 15 to a maximum +5. Each recipient chooses one supported actual d20 per campaign day. Resting or reactivating the aura does not renew that creature's use. A stronger competing insight bonus can reduce the applied increase to zero while the chosen use is still spent.",
            None,
        ),
        |ui| {
            if let Some(day) = d.class_play.psionics.fate_aura_days.last() {
                ui.p(format!(
                    "Current campaign day: {}, recorded at second {}. {}",
                    day.id, day.seconds, day.source
                ));
            }
            ui.form_defs(
                "fate_campaign_day",
                "Record campaign day",
                &[
                    F::Text("Actual current campaign calendar day ID", "day"),
                    F::Text("Calendar boundary evidence", "source"),
                    F::Check(
                        "This is the initial actual calendar day or an actual later day boundary",
                        "actual_new_day",
                    ),
                ],
            );
            ui.form(
                FormSpec::new("fate_aura_queue", "Declare Fate for this roll")
                    .defs(&[
                        F::TextVal("Aura recipient actor ID", "recipient", "self"),
                        F::Sel("Chosen native d20", "roll", FATE_ROLL_KINDS),
                        F::Text(
                            "Subject: melee target actor, casting ID for save, Concentration for focus, Performance Concentration for a song, or lore-check event ID",
                            "subject",
                        ),
                        F::Num(
                            "Insight: included component for a save, or other applicable bonus for Bardic Knowledge; enter 0 if none and leave blank for melee/Concentration",
                            "included_insight",
                        ),
                        F::Text("Actual choice and save-component source", "source"),
                    ])
                    .footer("The declaration applies to the next matching actual roll at this scene time. Attack and confirmation are separate d20s. Saves bind to the current casting event and registered defenses. Other d20 consumers and selected-die combinations with rerolls need further integration."),
            );
            for (recipient, pending) in &d.class_play.psionics.fate_aura_pending {
                ui.p(format!(
                    "Pending {recipient}: {:?} involving {}, day {}, second {}. {}",
                    pending.roll, pending.subject, pending.day, pending.seconds, pending.source
                ));
                ui.form(
                    FormSpec::new("fate_aura_cancel", "Cancel unused Fate choice")
                        .hidden("recipient", recipient)
                        .defs(&[F::Text("Reason for cancelling the unused choice", "source")]),
                );
            }
            ui.status_items(d.class_play.psionics.fate_aura_uses.iter().map(|used| {
                format!(
                    "{}: {} used {:?} on d20 {}, insight +{}, competing +{}, applied +{}, event {} at second {}. {}",
                    used.day,
                    used.recipient,
                    used.roll,
                    used.die,
                    used.bonus,
                    used.included_insight,
                    used.applied,
                    used.event,
                    used.seconds,
                    used.source
                )
            }));
        },
    );
}

pub(crate) fn execute_fate_aura(
    engine: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> FormResult<PlayResult> {
    match value(f, "op")? {
        "fate_campaign_day" => Ok(engine.record_fate_campaign_day(
            d,
            value(f, "day")?,
            value(f, "source")?,
            f.contains_key("actual_new_day"),
        )?),
        "fate_aura_cancel" => {
            Ok(engine.cancel_divine_mind_fate(d, value(f, "recipient")?, value(f, "source")?)?)
        }
        "fate_aura_queue" => {
            let insight = opt_scalar(f, "included_insight", "Invalid included insight bonus")?;
            Ok(engine.queue_divine_mind_fate(
                d,
                value(f, "recipient")?,
                parse_enum(f, "roll", "Invalid Fate roll kind")?,
                value(f, "subject")?,
                insight,
                value(f, "source")?,
            )?)
        }
        _ => Err(FormError::invalid_field("Unknown Fate aura action")),
    }
}

pub(crate) fn render_magic_mantle(out: &mut String, id: &str, d: &CharacterDraft) {
    render_gated(
        out,
        id,
        d,
        has_mantle(d, "Magic") || !d.magic_skill_reconciliations.is_empty(),
        (
            "Magic mantle: original Use Magic Device purchases",
            "The acquired mantle grants native Use Magic Device class-skill treatment. This explicit current-draft operation adds ranks from complete actual prior cross-class point purchases. It grants no refunded or newly spendable skill points.",
            None,
        ),
        |ui| {
            if d.magic_skill_reconciliations.is_empty() {
                ui.form(
                    FormSpec::new(
                        "magic_mantle_umd_reconcile",
                        "Record the one-time sourced UMD rank adjustment",
                    )
                    .defs(&[
                        F::Num(
                            "All actual prior UMD points paid at the cross-class rate",
                            "prior_points",
                        ),
                        F::Text("Original purchase and acquisition evidence", "source"),
                        F::Check(
                            "These are the complete actual prior cross-class UMD purchases; none was already converted",
                            "complete_actual_purchases",
                        ),
                    ])
                    .footer("Requires an original native rank entry. A complete ordered build history records a separate current-level adjustment after the original purchases; it must reproduce those original ranks exactly. Racial-HD ceilings and Use Psionic Device still require separate integration."),
                );
            }
            for record in &d.magic_skill_reconciliations {
                ui.p(format!(
                    "{}: original {} ranks, prior cross-class points {}, added {}, resulting {} ranks at character level {}. {}",
                    record.skill,
                    record.original_ranks,
                    record.prior_cross_class_points,
                    record.additional_ranks,
                    record.resulting_ranks,
                    record.character_level,
                    record.source
                ));
                render_sources(
                    ui,
                    "Magic mantle source",
                    record
                        .mantle_sources
                        .iter()
                        .map(|(class, source)| (class.as_str(), source.as_str())),
                );
            }
        },
    );
}

pub(crate) fn render_pain_mantle(out: &mut String, id: &str, d: &CharacterDraft) {
    render_gated(
        out,
        id,
        d,
        has_mantle(d, "Pain and Suffering") || !d.class_play.psionics.pain_mantle_uses.is_empty(),
        (
            "Pain and Suffering: next melee damage feedback",
            "Spend actual focus and an immediate action. The next supported damaging incoming melee hit on self deals half its final damage to the attacker, rounded down. Original damage is not reduced. Misses and zero-damage hits do not resolve the pending effect.",
            Some("Only native incoming melee weapon damage is connected. Delayed/split damage needs separate ordering; other melee damage entrypoints and exceptional feedback protections remain incomplete. This grants no psychic aura."),
        ),
        |ui| {
            if !d
                .class_play
                .psionics
                .pain_mantle_uses
                .iter()
                .any(|record| record.resolved.is_none())
            {
                ui.form_defs(
                    "pain_mantle_activate",
                    "Spend immediate action and focus for feedback",
                    &[
                        F::Text("Actual immediate-action circumstances and source", "source"),
                        F::Num(
                            "Attacker massive-damage Fortitude d20 (reserved only if feedback reaches 50)",
                            "massive_die",
                        ),
                        F::Check(
                            "This is an actual immediate action before the damaging attack resolves",
                            "actual_immediate_action",
                        ),
                    ],
                );
            }
            for record in &d.class_play.psionics.pain_mantle_uses {
                ui.p(format!(
                    "Activated {}; hit {:?}, attacker {:?}, incoming {:?}, feedback {:?}, resolved {:?}. {}",
                    record.activated,
                    record.hit,
                    record.attacker,
                    record.incoming_damage,
                    record.reflected_damage,
                    record.resolved,
                    record.source
                ));
                render_sources(
                    ui,
                    "Original mantle source",
                    record
                        .sources
                        .iter()
                        .map(|(class, source)| (class.as_str(), source.as_str())),
                );
            }
        },
    );
}

pub(crate) fn execute_pain_mantle(
    engine: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> FormResult<PlayResult> {
    Ok(engine.activate_pain_mantle(
        d,
        value(f, "source")?,
        f.contains_key("actual_immediate_action"),
        Some(number(f, "massive_die")?),
    )?)
}
