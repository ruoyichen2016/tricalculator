//! PHB II p.27: one supported incoming-weapon trigger, then paid survival.
use crate::{class_play::PlayResult, CharacterDraft, Engine, EngineError, EngineResult};
use pcgen_core::{
    class_play::{ClassPlay, TargetBody},
    loyal_death::*,
};
fn source(value: &str) -> EngineResult<()> {
    if value.trim().is_empty() || value.len() > 4000 {
        Err(EngineError::invalid_input(
            "Record bounded actual injury/body/continuation evidence",
        ))
    } else {
        Ok(())
    }
}
fn open(state: &ClassPlay) -> Option<usize> {
    state
        .combat
        .loyal_death_uses
        .iter()
        .position(|record| record.ended.is_none())
}
pub(crate) fn close_untriggered_weapon(
    state: &mut ClassPlay,
    hit: &str,
    reason: &str,
    facts: &mut Vec<String>,
) {
    if !state
        .combat
        .loyal_death_declaration
        .as_ref()
        .is_some_and(|declaration| {
            declaration.spell.is_none()
                && (declaration.hit == hit
                    || declaration
                        .redirect
                        .as_ref()
                        .is_some_and(|redirect| redirect.hit == hit))
        })
    {
        return;
    }
    if let Some(declaration) = state.combat.loyal_death_declaration.take() {
        state
            .combat
            .loyal_death_closed_declarations
            .push(LoyalDeathClosedDeclaration {
                declaration,
                closed: state.scene.encounter.seconds,
                reason: reason.into(),
            });
        facts.push(format!("Unused Loyal Beyond Death declaration closed for {hit}: {reason}. No survival challenge use spent or refunded."));
    }
}
pub(crate) fn close_untriggered_spell(
    state: &mut ClassPlay,
    casting: &str,
    event: &str,
    reason: &str,
    facts: &mut Vec<String>,
) {
    if !state
        .combat
        .loyal_death_declaration
        .as_ref()
        .is_some_and(|declaration| {
            declaration
                .spell
                .as_ref()
                .is_some_and(|spell| spell.casting == casting && spell.event == event)
        })
    {
        return;
    }
    if let Some(declaration) = state.combat.loyal_death_declaration.take() {
        state
            .combat
            .loyal_death_closed_declarations
            .push(LoyalDeathClosedDeclaration {
                declaration,
                closed: state.scene.encounter.seconds,
                reason: reason.into(),
            });
        facts.push(format!("Unused Loyal Beyond Death spell declaration closed for {casting}/{event}: {reason}. No survival use spent or refunded."));
    }
}
pub(crate) fn close_ended_spell_source(state: &mut ClassPlay, casting: &str, target: &str) {
    // All supported spell-survival declarations concern self. An effect ending
    // on another recipient cannot cancel self's pending injury choice.
    if target != "self" {
        return;
    }
    let event = state
        .combat
        .loyal_death_declaration
        .as_ref()
        .and_then(|declaration| declaration.spell.as_ref())
        .filter(|spell| spell.casting == casting)
        .map(|spell| spell.event.clone());
    if let Some(event) = event {
        close_untriggered_spell(
            state,
            casting,
            &event,
            "Original source effect explicitly ended on self before the declared injury completed",
            &mut Vec::new(),
        );
    }
}
pub(crate) fn active(state: &ClassPlay, target: &str) -> bool {
    target == "self"
        && open(state).is_some_and(|index| {
            state.combat.loyal_death_uses[index].expires >= state.scene.encounter.seconds
        })
        && state
            .scene
            .actors
            .get("self")
            .is_some_and(|actor| !actor.dead && actor.body == TargetBody::Living)
}
pub(crate) fn require_no_due(state: &ClassPlay) -> EngineResult<()> {
    if open(state).is_some_and(|index| {
        state.combat.loyal_death_uses[index].expires <= state.scene.encounter.seconds
    }) {
        return Err(EngineError::rule_failure(
            "Continue or settle due Loyal Beyond Death survival before taking another action",
        ));
    }
    Ok(())
}
pub(crate) fn require_clock(state: &ClassPlay, next: u64) -> EngineResult<()> {
    if open(state).is_some_and(|index| next > state.combat.loyal_death_uses[index].expires) {
        return Err(EngineError::rule_failure("Advance only to the Loyal Beyond Death deadline, then continue or settle it before advancing further"));
    }
    Ok(())
}
pub(crate) fn end_if_dead(state: &mut ClassPlay) {
    if state
        .scene
        .actors
        .get("self")
        .is_some_and(|actor| actor.dead || actor.body != TargetBody::Living)
    {
        if let Some(index) = open(state) {
            state.combat.loyal_death_uses[index].ended = Some((
                state.scene.encounter.seconds,
                "Independent death or changed body ended supported survival".into(),
            ));
        }
    }
}
fn pay(engine: &Engine, d: &CharacterDraft, state: &mut ClassPlay) -> EngineResult<()> {
    if d.level_in_class("Knight") < 20 || !crate::knight_defense::lawful(d) {
        return Err(EngineError::rule_failure(
            "Loyal Beyond Death requires Knight 20 with available Knight's Challenge",
        ));
    }
    let cap = engine
        .class_feature_values(d)?
        .into_iter()
        .find(|feature| feature.class_id == "Knight" && feature.name == "Knight's Challenge")
        .and_then(|feature| feature.daily_uses)
        .ok_or_else(|| EngineError::rule_data("Challenge capacity unavailable"))?
        .checked_add(state.combat.tactics.extra_challenge)
        .ok_or_else(|| EngineError::overflow("Challenge capacity overflow"))?;
    let used = state
        .scene
        .resources
        .daily
        .get("Knight: Knight's Challenge")
        .copied()
        .unwrap_or(0);
    if used >= cap {
        return Err(EngineError::rule_failure(
            "No Knight's Challenge use remains; settle survival instead of continuing",
        ));
    }
    state.scene.resources.daily.insert(
        "Knight: Knight's Challenge".into(),
        used.checked_add(1)
            .ok_or_else(|| EngineError::overflow("Challenge use overflow"))?,
    );
    Ok(())
}
#[derive(Debug, Clone, Copy)]
struct LoyalDeathTriggerInput<'a> {
    hit: &'a str,
    attacker: &'a str,
    original_target: &'a str,
    event: &'a str,
    damage: i64,
}

fn trigger_inner(
    engine: &Engine,
    d: &CharacterDraft,
    state: &mut ClassPlay,
    input: LoyalDeathTriggerInput<'_>,
    facts: &mut Vec<String>,
) -> EngineResult<()> {
    let LoyalDeathTriggerInput {
        hit,
        attacker,
        original_target,
        event,
        damage,
    } = input;
    let Some(declaration) = state
        .combat
        .loyal_death_declaration
        .as_ref()
        .filter(|record| record.hit == hit)
        .cloned()
    else {
        return Ok(());
    };
    if declaration.seconds != state.scene.encounter.seconds {
        return Err(EngineError::rule_failure(
            "Renew the actual intact-body Loyal Beyond Death declaration for this current impact",
        ));
    }
    if state
        .scene
        .actors
        .get("self")
        .is_none_or(|actor| actor.dead || actor.unconscious || actor.body != TargetBody::Living)
    {
        return Err(EngineError::rule_failure("The original conscious living-body survival context changed before this injury; reconcile that change before spending a challenge use"));
    }
    let hp = state
        .scene
        .health
        .get("self")
        .ok_or_else(|| EngineError::missing_evidence("Initialize actual self HP"))?;
    let final_hp = hp
        .current
        .checked_sub(damage - hp.temporary.min(damage))
        .ok_or_else(|| EngineError::overflow("Survival HP overflow"))?;
    let before = hp.current;
    state.combat.loyal_death_declaration = None;
    if final_hp > 0 {
        state
            .combat
            .loyal_death_closed_declarations
            .push(LoyalDeathClosedDeclaration {
                declaration,
                closed: state.scene.encounter.seconds,
                reason: "Actual damage did not reduce HP to zero or less".into(),
            });
        facts.push(
            "Loyal Beyond Death trigger did not reduce HP to zero; no challenge use spent.".into(),
        );
        return Ok(());
    }
    if open(state).is_some() {
        return Err(EngineError::rule_failure(
            "Resolve the existing survival period instead of starting another",
        ));
    }
    let defeat = attacker != "self"
        && before >= 0
        && final_hp < before
        && (state
            .combat
            .tactics
            .fighting
            .as_ref()
            .is_some_and(|challenge| {
                challenge.target == attacker && challenge.expires > state.scene.encounter.seconds
            })
            || original_target == "self"
                && state
                    .combat
                    .tactics
                    .mettle
                    .get(attacker)
                    .is_some_and(|until| *until > state.scene.encounter.seconds)
                && !state.combat.tactics.mettle_reward);
    if defeat {
        let order = declaration.challenge_order.ok_or_else(|| {
            EngineError::needs_ruling("Record the actual pre-damage ruling for simultaneous challenge defeat and survival payment before resolving this injury")
        })?;
        let ruling = declaration.order_source.as_deref().ok_or_else(|| {
            EngineError::missing_evidence("Simultaneous challenge/survival ruling source missing")
        })?;
        source(ruling)?;
        if order == KnightSurvivalOrder::DefeatFirst {
            crate::tactical_features::record_native_knight_defeat(
                d,
                state,
                crate::tactical_features::NativeKnightDefeat {
                    attacker,
                    original_target,
                    event,
                    before,
                    after: final_hp,
                },
                facts,
            )?;
            if let Some(record) = state.combat.knight_defeats.get_mut(event) {
                record.source=format!("Actual native HP defeat; challenge consequences settled before survival by explicit ruling: {ruling}");
            }
        }
        facts.push(format!("Simultaneous Knight defeat/survival order {order:?}, explicitly sourced before damage: {ruling}"));
    }
    pay(engine, d, state)?;
    let now = state.scene.encounter.seconds;
    let expires = now
        .checked_add(6)
        .ok_or_else(|| EngineError::overflow("Survival expiry overflow"))?;
    state.combat.loyal_death_uses.push(LoyalDeathUse {
        redirect: declaration.redirect.clone(),
        challenge_order: declaration.challenge_order,
        order_source: declaration.order_source.clone(),
        spell: declaration.spell.clone(),
        hit: hit.into(),
        source: declaration.source.clone(),
        activated: now,
        expires,
        payments: vec![(now, declaration.source)],
        ended: None,
    });
    facts.push(format!("Loyal Beyond Death: one shared challenge use spent for intact-body hit {hit}, projected HP {final_hp}; HP-only death/unconsciousness deferred through {expires}. Original damage still applies; unrelated death is not waived."));
    Ok(())
}
pub(crate) fn trigger(
    engine: &Engine,
    d: &CharacterDraft,
    state: &mut ClassPlay,
    hit: &str,
    damage: i64,
    facts: &mut Vec<String>,
) -> EngineResult<()> {
    if state
        .combat
        .loyal_death_declaration
        .as_ref()
        .is_some_and(|record| {
            record.hit == hit && (record.spell.is_some() || record.redirect.is_some())
        })
    {
        return Err(EngineError::rule_failure("A spell/redirect-bound survival choice cannot be consumed by a same-named direct weapon hit"));
    }
    let attacker = state
        .combat
        .tactics
        .incoming_weapon_hits
        .get(hit)
        .ok_or_else(|| EngineError::missing_evidence("Actual survival hit source unavailable"))?
        .attacker
        .clone();
    let event = format!("weapon:{hit}");
    trigger_inner(
        engine,
        d,
        state,
        LoyalDeathTriggerInput {
            hit,
            attacker: &attacker,
            original_target: "self",
            event: &event,
            damage,
        },
        facts,
    )
}
#[derive(Debug, Clone, Copy)]
pub(crate) struct LoyalDeathSpellTrigger<'a> {
    pub(crate) casting: &'a str,
    pub(crate) event: &'a str,
    pub(crate) attacker: &'a str,
    pub(crate) cast: &'a pcgen_core::class_play::CastEffect,
    pub(crate) damage: i64,
}

pub(crate) fn trigger_spell(
    engine: &Engine,
    d: &CharacterDraft,
    state: &mut ClassPlay,
    trigger: LoyalDeathSpellTrigger<'_>,
    facts: &mut Vec<String>,
) -> EngineResult<()> {
    let LoyalDeathSpellTrigger {
        casting,
        event,
        attacker,
        cast,
        damage,
    } = trigger;
    if active(state, "self") && cast.spell.to_ascii_lowercase().contains("disintegrat") {
        return Err(EngineError::needs_ruling("Resolve disintegration's actual body-destruction ordering before applying damage during Loyal Beyond Death; paid HP survival does not establish body preservation"));
    }
    let Some(declaration) = state
        .combat
        .loyal_death_declaration
        .as_ref()
        .filter(|record| {
            record
                .spell
                .as_ref()
                .is_some_and(|spell| spell.casting == casting && spell.event == event)
        })
        .cloned()
    else {
        return Ok(());
    };
    let original = declaration
        .spell
        .as_ref()
        .ok_or_else(|| EngineError::missing_evidence("Spell survival identity missing"))?;
    if original.spell != cast.spell
        || original.round != cast.round
        || original.contact_sequence != cast.contact_sequence
        || original.caster_level != cast.caster_level
        || original.save_dc != cast.save_dc
        || cast.hit_point_damage != Some(true)
        || cast.spell.to_ascii_lowercase().contains("disintegrat")
    {
        return Err(EngineError::rule_failure("Resolve the original intact-body spell injury; changed parameters or body-destruction rules cannot borrow its survival declaration"));
    }
    let event_id = format!("spell:{casting}:{event}");
    trigger_inner(
        engine,
        d,
        state,
        LoyalDeathTriggerInput {
            hit: &declaration.hit,
            attacker,
            original_target: "self",
            event: &event_id,
            damage,
        },
        facts,
    )
}
pub(crate) fn trigger_shield_ally(
    engine: &Engine,
    d: &CharacterDraft,
    state: &mut ClassPlay,
    hit: &str,
    damage: i64,
    facts: &mut Vec<String>,
) -> EngineResult<()> {
    let Some(declaration) = state
        .combat
        .loyal_death_declaration
        .as_ref()
        .filter(|record| {
            record
                .redirect
                .as_ref()
                .is_some_and(|redirect| redirect.hit == hit)
        })
        .cloned()
    else {
        return Ok(());
    };
    let original = declaration
        .redirect
        .as_ref()
        .ok_or_else(|| EngineError::missing_evidence("Absorbed survival identity missing"))?;
    let incoming = state
        .combat
        .tactics
        .incoming_weapon_hits
        .get(hit)
        .ok_or_else(|| EngineError::missing_evidence("Original Shield Ally hit missing"))?;
    if incoming.cancelled
        || incoming.resolved_damage.is_some()
        || incoming.attacker != original.attacker
        || incoming.target != original.ally
        || incoming.shield_ally_absorption.as_ref() != Some(&original.absorption)
    {
        return Err(EngineError::rule_failure("Resolve the original committed Shield Ally packet; changed source/target/split cannot borrow its survival choice"));
    }
    let event_id = format!("shield-ally:{hit}:self");
    trigger_inner(
        engine,
        d,
        state,
        LoyalDeathTriggerInput {
            hit: &declaration.hit,
            attacker: &original.attacker,
            original_target: &original.ally,
            event: &event_id,
            damage,
        },
        facts,
    )
}
pub(crate) fn trigger_time(
    engine: &Engine,
    d: &CharacterDraft,
    state: &mut ClassPlay,
    hit: &str,
    damage: i64,
    facts: &mut Vec<String>,
) -> EngineResult<()> {
    let identity = format!("time:{hit}");
    if !state
        .combat
        .loyal_death_declaration
        .as_ref()
        .is_some_and(|declaration| declaration.hit == identity)
    {
        return Ok(());
    }
    let record = d
        .class_play
        .psionics
        .time_mantle_damage
        .get(hit)
        .ok_or_else(|| EngineError::missing_evidence("Original delayed hit missing"))?;
    let original = record.original_attack.as_ref().ok_or_else(|| {
        EngineError::missing_evidence("Delayed survival needs original attacker/target evidence")
    })?;
    if record.resolved.is_some()
        || record.due != state.scene.encounter.seconds
        || record.damage != Some(damage)
        || original.target != "self"
        || !crate::time_mantle::knight_context_matches(d, state, original)
    {
        return Err(EngineError::rule_failure("Delayed survival requires this exact due damage and matching impact/settlement Knight eligibility; changed-context survival ordering needs separate resolution"));
    }
    trigger_inner(
        engine,
        d,
        state,
        LoyalDeathTriggerInput {
            hit: &identity,
            attacker: &original.attacker,
            original_target: &original.target,
            event: &identity,
            damage,
        },
        facts,
    )
}
impl Engine {
    pub fn declare_loyal_death_time(
        &self,
        d: &CharacterDraft,
        hit: &str,
        evidence: &str,
        body_intact: bool,
    ) -> EngineResult<PlayResult> {
        source(evidence)?;
        let actor = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or_else(|| EngineError::missing_evidence("Register self"))?;
        let record = d
            .class_play
            .psionics
            .time_mantle_damage
            .get(hit)
            .ok_or_else(|| EngineError::invalid_input("Select the original delayed damage"))?;
        let original = record.original_attack.as_ref().ok_or_else(|| {
            EngineError::missing_evidence("Original delayed attack evidence unavailable")
        })?;
        if !body_intact
            || d.level_in_class("Knight") < 20
            || !crate::knight_defense::lawful(d)
            || actor.dead
            || actor.unconscious
            || actor.body != TargetBody::Living
            || open(&d.class_play).is_some()
            || d.class_play.combat.loyal_death_declaration.is_some()
            || record.resolved.is_some()
            || record.damage.is_none_or(|damage| damage <= 0)
            || record.due != d.class_play.scene.encounter.seconds
            || original.target != "self"
            || !crate::time_mantle::knight_context_matches(d, &d.class_play, original)
        {
            return Err(EngineError::rule_failure("Declare intact-body survival for eligible conscious Knight 20 at this unsettled delayed hit's exact deadline, with matching original/current Knight context and no other survival declaration"));
        }
        let mut state = d.class_play.clone();
        state.combat.loyal_death_declaration = Some(LoyalDeathDeclaration {
            redirect: None,
            spell: None,
            hit: format!("time:{hit}"),
            seconds: state.scene.encounter.seconds,
            source: evidence.trim().into(),
            challenge_order: None,
            order_source: None,
        });
        crate::feature_resolution::finish(state,true,vec!["Loyal Beyond Death declared for the original delayed packet. No HP, challenge use, focus or action is spent now. Record any simultaneous challenge/survival ruling before applying the due damage.".into()])
    }
    pub fn declare_loyal_death_redirect(
        &self,
        d: &CharacterDraft,
        hit: &str,
        evidence: &str,
        body_intact: bool,
    ) -> EngineResult<PlayResult> {
        source(evidence)?;
        if !body_intact
            || d.level_in_class("Knight") < 20
            || !crate::knight_defense::lawful(d)
            || open(&d.class_play).is_some()
            || d.class_play.combat.loyal_death_declaration.is_some()
        {
            return Err(EngineError::rule_failure("Declare one actual intact-body absorbed injury for eligible Knight 20 without another pending survival choice"));
        }
        let actor = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or_else(|| EngineError::missing_evidence("Register self"))?;
        let incoming = d
            .class_play
            .combat
            .tactics
            .incoming_weapon_hits
            .get(hit)
            .ok_or_else(|| {
                EngineError::invalid_input("Select the original confirmed Shield Ally hit")
            })?;
        let absorption = incoming.shield_ally_absorption.clone().ok_or_else(|| {
            EngineError::rule_failure(
                "Commit the actual Shield Ally split before declaring survival for its absorbed packet",
            )
        })?;
        if actor.dead
            || actor.unconscious
            || actor.body != TargetBody::Living
            || incoming.target == "self"
            || incoming.cancelled
            || incoming.resolved_damage.is_some()
            || incoming.registered_seconds != Some(d.class_play.scene.encounter.seconds)
        {
            return Err(EngineError::rule_failure("Require current unresolved committed Shield Ally damage to conscious living self, with an intact body and separate original ally target"));
        }
        let redirect = LoyalDeathRedirect {
            hit: hit.into(),
            attacker: incoming.attacker.clone(),
            ally: incoming.target.clone(),
            absorption,
        };
        let mut state = d.class_play.clone();
        state.combat.loyal_death_declaration = Some(LoyalDeathDeclaration {
            redirect: Some(redirect),
            hit: format!("shield-ally:{hit}:self"),
            seconds: state.scene.encounter.seconds,
            source: evidence.trim().into(),
            spell: None,
            challenge_order: None,
            order_source: None,
        });
        crate::feature_resolution::finish(state,true,vec!["Survival choice bound only to the original committed Shield Ally absorbed packet. Ally damage and its original attack target are not replaced; no challenge use spent until actual self HP qualifies.".into()])
    }
    pub fn set_loyal_death_order(
        &self,
        d: &CharacterDraft,
        order: KnightSurvivalOrder,
        evidence: &str,
        before_damage: bool,
    ) -> EngineResult<PlayResult> {
        source(evidence)?;
        let mut state = d.class_play.clone();
        let now = state.scene.encounter.seconds;
        let declaration = state
            .combat
            .loyal_death_declaration
            .as_mut()
            .ok_or_else(|| EngineError::rule_failure("Declare the actual injury first"))?;
        if !before_damage || declaration.seconds != now || declaration.challenge_order.is_some() {
            return Err(EngineError::rule_failure("Record the original simultaneous-effect ruling once, before this current injury's damage is rolled/resolved"));
        }
        declaration.challenge_order = Some(order);
        declaration.order_source = Some(evidence.trim().into());
        crate::feature_resolution::finish(state,true,vec!["Pre-damage challenge/survival ordering ruling recorded without spending a challenge use or changing HP. This is an explicit adjudication, not invented official errata.".into()])
    }
    pub fn declare_loyal_death_spell(
        &self,
        d: &CharacterDraft,
        casting: &str,
        evidence: &str,
        body_intact: bool,
    ) -> EngineResult<PlayResult> {
        source(evidence)?;
        if !body_intact
            || d.level_in_class("Knight") < 20
            || !crate::knight_defense::lawful(d)
            || open(&d.class_play).is_some()
            || d.class_play.combat.loyal_death_declaration.is_some()
        {
            return Err(EngineError::rule_failure("Declare one actual intact-body spell injury for eligible Knight 20 without an existing survival period or declaration"));
        }
        let actor = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or_else(|| EngineError::missing_evidence("Register self"))?;
        let cast = d
            .class_play
            .scene
            .cast_effects
            .get(casting)
            .ok_or_else(|| EngineError::invalid_input("Select the actual native casting"))?;
        if actor.dead
            || actor.unconscious
            || actor.body != TargetBody::Living
            || cast.ended
            || cast.round >= cast.rounds
            || cast.hit_point_damage != Some(true)
            || cast.damage_bounds.is_none()
            || cast
                .bound_target
                .as_deref()
                .is_some_and(|target| target != "self")
            || cast.spell.to_ascii_lowercase().contains("disintegrat")
        {
            return Err(EngineError::rule_failure("Require conscious living self and an active native HP-damaging spell event that leaves the body intact; disintegration and independent death/body regimes need separate resolution"));
        }
        let event = if cast.requires_touch {
            format!("touch-{}:self", cast.contact_sequence)
        } else {
            format!("{}:self", cast.round)
        };
        if cast.resolved.contains_key(&event) {
            return Err(EngineError::rule_failure("This target's spell injury has already resolved; survival cannot revive a past victim"));
        }
        let spell = LoyalDeathSpell {
            casting: casting.into(),
            event: event.clone(),
            spell: cast.spell.clone(),
            round: cast.round,
            contact_sequence: cast.contact_sequence,
            caster_level: cast.caster_level,
            save_dc: cast.save_dc,
        };
        let mut state = d.class_play.clone();
        state.combat.loyal_death_declaration = Some(LoyalDeathDeclaration {
            redirect: None,
            hit: format!("spell:{casting}:{event}"),
            seconds: state.scene.encounter.seconds,
            source: evidence.trim().into(),
            challenge_order: None,
            order_source: None,
            spell: Some(spell),
        });
        crate::feature_resolution::finish(state,true,vec!["Intact-body survival choice bound to this original casting/target resolution. Spell defenses and damage still resolve normally; only actual final HP reduction to zero spends a challenge use.".into()])
    }
    pub fn declare_loyal_death(
        &self,
        d: &CharacterDraft,
        hit: &str,
        evidence: &str,
        body_intact: bool,
    ) -> EngineResult<PlayResult> {
        source(evidence)?;
        if !body_intact
            || d.level_in_class("Knight") < 20
            || !crate::knight_defense::lawful(d)
            || open(&d.class_play).is_some()
            || d.class_play.combat.loyal_death_declaration.is_some()
        {
            return Err(EngineError::rule_failure("Declare one actual intact-body incoming injury for an eligible Knight 20, with no pending declaration or survival period"));
        }
        let actor = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or_else(|| EngineError::missing_evidence("Register self"))?;
        let incoming = d
            .class_play
            .combat
            .tactics
            .incoming_weapon_hits
            .get(hit)
            .ok_or_else(|| {
                EngineError::invalid_input("Select a confirmed incoming physical weapon hit")
            })?;
        if actor.dead
            || actor.unconscious
            || actor.body != TargetBody::Living
            || incoming.target != "self"
            || incoming.cancelled
            || incoming.resolved_damage.is_some()
            || incoming.shield_ally_absorption.is_some()
            || incoming.registered_seconds != Some(d.class_play.scene.encounter.seconds)
            || d.class_play.psionics.time_mantle_damage.contains_key(hit)
        {
            return Err(EngineError::rule_failure("This route supports a current direct weapon hit on conscious living self, before damage, without delayed/split injury or destroyed body"));
        }
        let mut state = d.class_play.clone();
        state.combat.loyal_death_declaration = Some(LoyalDeathDeclaration {
            redirect: None,
            hit: hit.into(),
            seconds: state.scene.encounter.seconds,
            source: evidence.trim().into(),
            challenge_order: None,
            order_source: None,
            spell: None,
        });
        crate::feature_resolution::finish(state,true,vec!["Intact-body survival choice declared. No challenge use spent until actual damage reduces HP to zero or less; no immediate, swift or other action cost invented.".into()])
    }
    pub fn settle_loyal_death(
        &self,
        d: &CharacterDraft,
        continue_round: bool,
        evidence: &str,
        body_intact: bool,
    ) -> EngineResult<PlayResult> {
        source(evidence)?;
        let index = open(&d.class_play)
            .ok_or_else(|| EngineError::rule_failure("No open Loyal Beyond Death period"))?;
        let mut state = d.class_play.clone();
        let now = state.scene.encounter.seconds;
        let actor = state
            .scene
            .actors
            .get("self")
            .ok_or_else(|| EngineError::missing_evidence("Register self"))?;
        if continue_round {
            if !body_intact
                || actor.dead
                || actor.body != TargetBody::Living
                || now != state.combat.loyal_death_uses[index].expires
                || state
                    .scene
                    .health
                    .get("self")
                    .is_none_or(|hp| hp.current > 0)
            {
                return Err(EngineError::rule_failure("Continue at the exact next-round deadline with an intact living body and HP zero or below; otherwise settle the period"));
            }
            pay(self, d, &mut state)?;
            let record = &mut state.combat.loyal_death_uses[index];
            record.expires = now
                .checked_add(6)
                .ok_or_else(|| EngineError::overflow("Survival expiry overflow"))?;
            record.payments.push((now, evidence.trim().into()));
        } else {
            let hp = state
                .scene
                .health
                .get("self")
                .ok_or_else(|| EngineError::missing_evidence("Actual self HP missing"))?;
            let dead =
                !body_intact || actor.dead || actor.body != TargetBody::Living || hp.current <= -10;
            let unconscious = dead || hp.current < 0 || actor.unconscious;
            let actor = state
                .scene
                .actors
                .get_mut("self")
                .ok_or_else(|| EngineError::missing_evidence("Self disappeared"))?;
            actor.dead = dead;
            actor.unconscious = unconscious;
            state.combat.loyal_death_uses[index].ended = Some((now, evidence.trim().into()));
        }
        crate::feature_resolution::finish(
            state,
            true,
            vec![if continue_round {
                "One further shared challenge use spent for one more survival round; no extra action granted.".into()
            } else {
                "Loyal Beyond Death stopped: HP above -10 preserves survival unless another death cause/body destruction applies; negative HP retains appropriate unconsciousness. No HP restored.".into()
            }],
        )
    }
    pub fn clear_loyal_death_declaration(&self, d: &CharacterDraft) -> EngineResult<PlayResult> {
        let mut state = d.class_play.clone();
        if let Some(declaration) = state.combat.loyal_death_declaration.take() {
            state
                .combat
                .loyal_death_closed_declarations
                .push(LoyalDeathClosedDeclaration {
                    declaration,
                    closed: state.scene.encounter.seconds,
                    reason: "Explicit withdrawal of unused survival declaration".into(),
                });
        }
        crate::feature_resolution::finish(state,true,vec!["Unused survival declaration withdrawn with its original evidence retained; no challenge use spent/refunded and no paid survival round ended.".into()])
    }
    pub fn require_loyal_death_edit(
        &self,
        before: &CharacterDraft,
        after: &CharacterDraft,
    ) -> EngineResult<()> {
        if before.class_play.combat.knight_path_plans != after.class_play.combat.knight_path_plans
            || before.class_play.combat.knight_land_moves
                != after.class_play.combat.knight_land_moves
            || before.class_play.combat.knight_tumble_checks
                != after.class_play.combat.knight_tumble_checks
            || before.encounter_ledger.knight_foe_turn_history()
                != after.encounter_ledger.knight_foe_turn_history()
            || before.class_play.combat.tactics.knight_foe_turns
                != after.class_play.combat.tactics.knight_foe_turns
        {
            return Err(EngineError::rule_failure("Use actual Knight opponent-turn and Tumble operations instead of rewriting movement-protection evidence"));
        }
        if before.class_play.combat.knight_defeats != after.class_play.combat.knight_defeats {
            return Err(EngineError::rule_failure("Use actual source-bound native damage instead of rewriting Knight defeat consequences"));
        }
        if active(&before.class_play, "self")
            && (before.class_play.scene.health.get("self")
                != after.class_play.scene.health.get("self")
                || before
                    .class_play
                    .scene
                    .actors
                    .get("self")
                    .map(|actor| (&actor.body, actor.dead, actor.unconscious))
                    != after
                        .class_play
                        .scene
                        .actors
                        .get("self")
                        .map(|actor| (&actor.body, actor.dead, actor.unconscious))
                || before.stats.get("CON") != after.stats.get("CON"))
        {
            return Err(EngineError::rule_failure("Use actual HP/healing/body transitions or settle Loyal Beyond Death before ordinary edits change its protected HP, body, consciousness or Constitution context"));
        }
        if before.class_play.combat.loyal_death_declaration
            != after.class_play.combat.loyal_death_declaration
            || before.class_play.combat.loyal_death_uses != after.class_play.combat.loyal_death_uses
        {
            return Err(EngineError::rule_failure("Use actual Loyal Beyond Death declaration, continuation and settlement operations instead of rewriting survival evidence"));
        }
        Ok(())
    }
}
