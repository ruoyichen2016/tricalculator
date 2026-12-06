//! CPsi p.71 Time mantle: one native direct incoming weapon damage delay.
use crate::divine_mind::aura_engine::{
    reject_input, reject_rule, ActionCost, AuraContext, LegacyExt, MantleAuraEngine, MantleGate,
    OptionExt, QueuedTriggerLedger,
};
use crate::{class_play::PlayResult, CharacterDraft, Engine, EngineError, EngineResult};
use pcgen_core::{
    class_play::ClassPlay,
    magic::{
        TimeKnightContextChoice, TimeKnightResolution, TimeKnightSettlementStatus,
        TimeMantleAttackSource, TimeMantleDelayedDamage, TimeMantleKnightSettlement,
        TimeMantleSource,
    },
};

fn attack_source_snapshot(
    d: &CharacterDraft,
    state: &ClassPlay,
    attacker: &str,
    target: &str,
    registered_seconds: Option<u64>,
    now: u64,
) -> TimeMantleAttackSource {
    TimeMantleAttackSource {
        attacker: attacker.into(),
        target: target.into(),
        registered_seconds,
        knight_level: d.level_in_class("Knight"),
        lawful_knight: crate::knight_defense::lawful(d),
        fighting_challenge: state
            .combat
            .tactics
            .fighting
            .as_ref()
            .is_some_and(|challenge| challenge.target == attacker && challenge.expires > now),
        test_of_mettle: state
            .combat
            .tactics
            .mettle
            .get(attacker)
            .is_some_and(|until| *until > now),
        mettle_reward_used: state.combat.tactics.mettle_reward,
    }
}

fn settle_delayed_knight_defeat(
    d: &CharacterDraft,
    state: &mut ClassPlay,
    hit: &str,
    original: Option<&TimeMantleAttackSource>,
    settlement_context: Option<&TimeMantleAttackSource>,
    hp_transition: (i64, i64),
    facts: &mut Vec<String>,
) -> EngineResult<()> {
    let (defeat_before, defeat_after) = hp_transition;
    if !(defeat_before >= 0
        && defeat_after <= 0
        && defeat_after < defeat_before
        && d.level_in_class("Knight") > 0)
    {
        return Ok(());
    }
    let mut knight_context = None;
    let status = if let Some(original) = original {
        knight_context = settlement_context.cloned();
        let unchanged = settlement_context.is_some_and(|current| {
            original.knight_level == current.knight_level
                && original.lawful_knight == current.lawful_knight
                && original.fighting_challenge == current.fighting_challenge
                && original.test_of_mettle == current.test_of_mettle
                && original.mettle_reward_used == current.mettle_reward_used
        });
        if unchanged {
            crate::tactical_features::record_native_knight_defeat(
                d,
                state,
                crate::tactical_features::NativeKnightDefeat {
                    attacker: &original.attacker,
                    original_target: &original.target,
                    event: &format!("time:{hit}"),
                    before: defeat_before,
                    after: defeat_after,
                },
                facts,
            )
            .engine()?;
            facts.push("Delayed Knight defeat used matching impact and settlement eligibility; no new choice between competing source-time interpretations was needed.".into());
            TimeKnightSettlementStatus::MatchingContext
        } else {
            facts.push("Delayed Knight defeat reached zero/negative HP with changed challenge or Knight context. Impact evidence is retained; challenge loss/reward requires sourced reconciliation and was not inferred from the new context.".into());
            TimeKnightSettlementStatus::ChangedContext
        }
    } else {
        facts.push("Legacy delayed Knight defeat has no original attacker/challenge snapshot; no challenge expenditure or reward was fabricated.".into());
        TimeKnightSettlementStatus::MissingImpactEvidence
    };
    let seconds = state.scene.encounter.seconds;
    state
        .psionics
        .time_mantle_damage
        .get_mut(hit)
        .or_rule("Delayed record disappeared")?
        .knight_settlement = Some(TimeMantleKnightSettlement {
        resolution: None,
        context: knight_context,
        before: defeat_before,
        after: defeat_after,
        seconds,
        status,
    });
    Ok(())
}

pub(crate) fn knight_context_matches(
    d: &CharacterDraft,
    state: &ClassPlay,
    original: &TimeMantleAttackSource,
) -> bool {
    let now = state.scene.encounter.seconds;
    original.knight_level == d.level_in_class("Knight")
        && original.lawful_knight == crate::knight_defense::lawful(d)
        && original.fighting_challenge
            == state
                .combat
                .tactics
                .fighting
                .as_ref()
                .is_some_and(|challenge| {
                    challenge.target == original.attacker && challenge.expires > now
                })
        && original.test_of_mettle
            == state
                .combat
                .tactics
                .mettle
                .get(&original.attacker)
                .is_some_and(|until| *until > now)
        && original.mettle_reward_used == state.combat.tactics.mettle_reward
}

pub(crate) fn require_no_due_damage(state: &ClassPlay) -> EngineResult<()> {
    reject_rule(
        state.psionics.time_mantle_damage.values().any(|record| {
            record.resolved.is_none()
                && record.damage.is_some()
                && record.due <= state.scene.encounter.seconds
        }),
        "Resolve due Time-mantle delayed damage before taking another action; a later defense cannot cancel the recorded impact",
    )
}

pub(crate) fn require_clock_boundary(state: &ClassPlay, next: u64) -> EngineResult<()> {
    for record in state
        .psionics
        .time_mantle_damage
        .values()
        .filter(|record| record.resolved.is_none())
    {
        reject_rule(
            record.damage.is_none(),
            "Resolve the original Time-bound hit's final damage before advancing the encounter clock",
        )?;
        if record.due < next || record.due <= state.scene.encounter.seconds {
            return Err(EngineError::rule_failure(format!(
                "Advance only to Time delayed damage deadline {} and settle it before continuing",
                record.due
            )));
        }
    }
    Ok(())
}

pub(crate) fn capture(
    d: &CharacterDraft,
    state: &mut ClassPlay,
    hit: &str,
    amount: i64,
    fort: i32,
    massive: Option<u32>,
    facts: &mut Vec<String>,
) -> EngineResult<bool> {
    let Some(record) = state.psionics.time_mantle_damage.get_mut(hit) else {
        return Ok(false);
    };
    reject_rule(
        record.damage.is_some()
            || record.resolved.is_some()
            || record.activated != state.scene.encounter.seconds,
        "Resolve the bound Time-mantle weapon damage once in its activation second before advancing time",
    )?;
    reject_input(
        amount >= 50 && massive.is_none_or(|die| !(1..=20).contains(&die)),
        "Freeze the original massive-damage Fortitude d20 with delayed damage of 50 or more",
    )?;
    record.damage = Some(amount);
    record.original_fortitude = Some(fort);
    record.massive_die = massive;
    record.massive_saved = if amount >= 50 {
        Some(crate::feature_resolution::saving_throw_succeeds(
            d,
            "self",
            massive.or_missing("Original massive-damage die missing")?,
            fort,
            15,
        ))
    } else {
        None
    };
    if amount == 0 {
        record.resolved = Some(state.scene.encounter.seconds);
    }
    facts.push(format!("Time mantle captured {amount} final weapon damage after original defenses; HP loss and damage injury events delayed until {}. Original Fortitude {fort} and massive-damage die {massive:?} frozen. No second mitigation or new immunity is applied later.", record.due));
    Ok(true)
}

impl Engine {
    pub fn reconcile_time_knight_resources(
        &self,
        d: &CharacterDraft,
        hit: &str,
        choice: TimeKnightContextChoice,
        source: &str,
        actual_ruling: bool,
    ) -> EngineResult<PlayResult> {
        let record = d
            .class_play
            .psionics
            .time_mantle_damage
            .get(hit)
            .or_input("Unknown original delayed hit")?;
        let settlement = record
            .knight_settlement
            .as_ref()
            .or_rule("No captured delayed Knight defeat")?;
        let original = record
            .original_attack
            .as_ref()
            .or_missing("Original attack evidence is missing; this operation cannot invent it")?;
        let current = settlement
            .context
            .as_ref()
            .or_missing("Original settlement evidence is missing")?;
        let event = format!("time:{hit}");
        let req_msg = "Reconcile one unresolved changed-context delayed defeat in its original settlement second, with an explicit sourced impact/settlement ruling and no previous resource transaction";
        let trimmed_source = MantleGate::require_source(source, actual_ruling, 4000, req_msg)?;
        reject_rule(
            record.resolved.is_none()
                || settlement.status != TimeKnightSettlementStatus::ChangedContext
                || settlement.resolution.is_some()
                || settlement.seconds != d.class_play.scene.encounter.seconds
                || d.class_play.combat.knight_defeats.contains_key(&event)
                || original.attacker != current.attacker
                || original.target != current.target
                || original.attacker == "self",
            req_msg,
        )?;
        let selected = match choice {
            TimeKnightContextChoice::Impact => original,
            TimeKnightContextChoice::Settlement => current,
        };
        let eligible = selected.knight_level > 0 && selected.lawful_knight;
        let lost = eligible && selected.fighting_challenge;
        let gained = eligible
            && selected.target == "self"
            && selected.test_of_mettle
            && !selected.mettle_reward_used;
        reject_rule(
            gained && d.class_play.combat.tactics.mettle_reward,
            "The daily Test of Mettle reward was already consumed; historical reward reordering needs separate resolution",
        )?;
        let mut state = d.class_play.clone();
        if lost {
            let used = state
                .scene
                .resources
                .daily
                .get("Knight: Knight's Challenge")
                .copied()
                .unwrap_or(0);
            state.scene.resources.daily.insert(
                "Knight: Knight's Challenge".into(),
                used.checked_add(2)
                    .or_overflow("Challenge expenditure overflow")?,
            );
            if state
                .combat
                .tactics
                .fighting
                .as_ref()
                .is_some_and(|challenge| challenge.target == original.attacker)
            {
                state.combat.tactics.fighting = None;
            }
        }
        if gained {
            state.combat.tactics.mettle_reward = true;
            state.combat.tactics.extra_challenge = state
                .combat
                .tactics
                .extra_challenge
                .checked_add(1)
                .or_overflow("Mettle reward overflow")?;
        }
        let seconds = state.scene.encounter.seconds;
        state.combat.knight_defeats.insert(
            event,
            pcgen_core::knight_defeat::KnightDefeat {
                original_target: Some(original.target.clone()),
                attacker: original.attacker.clone(),
                before: settlement.before,
                after: settlement.after,
                seconds,
                lost_uses: if lost { 2 } else { 0 },
                gained_use: gained,
                source: format!(
                    "Delayed Time mantle resource-only {choice:?} context ruling: {trimmed_source}"
                ),
            },
        );
        state
            .psionics
            .time_mantle_damage
            .get_mut(hit)
            .and_then(|record| record.knight_settlement.as_mut())
            .or_rule("Settlement record disappeared")?
            .resolution = Some(TimeKnightResolution {
            choice,
            seconds,
            lost_uses: if lost { 2 } else { 0 },
            gained_use: gained,
            source: trimmed_source.into(),
        });
        MantleAuraEngine::finish(state, true, vec![format!("Delayed Knight resource-only reconciliation {hit}: {choice:?}, uses lost {}, reward {gained}. Original HP damage, focus, immediate action and daily Time use are not replayed. Source: {trimmed_source}", if lost { 2 } else { 0 })])
    }

    pub fn delay_time_mantle_weapon_damage(
        &self,
        d: &CharacterDraft,
        hit: &str,
        source: &str,
        actual_unsuppressed_trigger: bool,
    ) -> EngineResult<PlayResult> {
        let gate = MantleAuraEngine::gate(d);
        reject_rule(
            d.class_play
                .psionics
                .pain_mantle_uses
                .iter()
                .any(|record| record.resolved.is_none()),
            "Pending Pain-mantle feedback requires explicit delayed-damage ordering before Time can bind this hit",
        )?;
        let req_msg = "Require an eligible unsuppressed acquired Time mantle, its unused daily delay and an actual damaging trigger with source evidence";
        let trimmed_source =
            MantleGate::require_source(source, actual_unsuppressed_trigger, 4000, req_msg)?;
        gate.require_acquired("Time", req_msg)?;
        reject_rule(
            d.class_play
                .scene
                .resources
                .daily
                .get("time_mantle_delay")
                .copied()
                .unwrap_or(0)
                > 0
                || d.class_play.psionics.time_mantle_damage.contains_key(hit),
            req_msg,
        )?;
        let incoming = d
            .class_play
            .combat
            .tactics
            .incoming_weapon_hits
            .get(hit)
            .or_missing("Record the actual incoming weapon hit first")?;
        reject_rule(
            incoming.target != "self"
                || incoming.cancelled
                || incoming.resolved_damage.is_some()
                || incoming.shield_ally_absorption.is_some()
                || incoming.registered_seconds != Some(d.class_play.scene.encounter.seconds),
            "Time delay currently supports one current uncancelled direct weapon hit on self, before damage and without Shield Ally splitting",
        )?;
        crate::mounted_combat::require_resolved_weapon_miss_chance(incoming).engine()?;
        reject_rule(
            d.class_play.scene.actors.get("self").is_none_or(|actor| {
                actor.dead
                    || actor.unconscious
                    || actor.body != pcgen_core::class_play::TargetBody::Living
            }) || d
                .class_play
                .scene
                .health
                .get("self")
                .is_none_or(|hp| hp.temporary != 0),
            "The supported Time delay requires a conscious living self with initialized HP and no temporary HP at the original impact",
        )?;
        let mut state = d.class_play.clone();
        crate::psionic_focus::refresh(&mut state);
        reject_rule(
            state.psionics.psionic_focus.is_none(),
            "Acquire actual native psionic focus before expending it for Time",
        )?;
        gate.require_supernatural_self()?;
        MantleGate::spend_focus_and_action(&mut state, ActionCost::Immediate)?;
        state
            .scene
            .resources
            .daily
            .insert("time_mantle_delay".into(), 1);
        let mantle_sources = gate
            .granted_sources("Time")
            .into_iter()
            .map(|src| TimeMantleSource {
                class_id: src.class_id.into(),
                acquisition_source: src.acquisition_source,
            })
            .collect();
        let activated = state.scene.encounter.seconds;
        let due = AuraContext::checked_expiry(activated, 6, "Delayed damage time overflow")?;
        let deferred_survival =
            if state
                .combat
                .loyal_death_declaration
                .as_ref()
                .is_some_and(|declaration| {
                    declaration.hit == hit
                        && declaration.spell.is_none()
                        && declaration.redirect.is_none()
                })
            {
                state.combat.loyal_death_declaration.take()
            } else {
                None
            };
        let original_attack = Some(attack_source_snapshot(
            d,
            &d.class_play,
            &incoming.attacker,
            &incoming.target,
            incoming.registered_seconds,
            activated,
        ));
        QueuedTriggerLedger::queue_keyed(
            &mut state.psionics.time_mantle_damage,
            hit,
            TimeMantleDelayedDamage {
                deferred_survival,
                knight_settlement: None,
                original_attack,
                mantle_sources,
                hit: hit.into(),
                activated,
                due,
                source: trimmed_source.into(),
                damage: None,
                original_fortitude: None,
                massive_die: None,
                massive_saved: None,
                resolved: None,
            },
            req_msg,
        )?;
        MantleAuraEngine::finish(state, true, vec![format!("Time mantle delay bound to hit {hit}; immediate action, actual focus and one daily use spent. Resolve the original hit's defenses/damage now; its captured final damage is due at {due}. Source: {source}")])
    }

    pub fn resolve_time_mantle_delayed_damage(
        &self,
        d: &CharacterDraft,
        hit: &str,
    ) -> EngineResult<PlayResult> {
        let record = d
            .class_play
            .psionics
            .time_mantle_damage
            .get(hit)
            .or_input("Unknown Time delayed hit")?;
        let damage = record
            .damage
            .or_rule("Resolve the original bound hit damage before delayed settlement")?;
        reject_rule(
            record.resolved.is_some() || d.class_play.scene.encounter.seconds < record.due,
            "Resolve one unsettled delayed damage event after its original one-round deadline",
        )?;
        reject_rule(
            d.class_play
                .scene
                .actors
                .get("self")
                .is_none_or(|actor| actor.body != pcgen_core::class_play::TargetBody::Living),
            "Changed body/HP regimes require a sourced delayed-damage conversion; later immunity cannot erase this recorded damage",
        )?;
        let mut state = d.class_play.clone();
        let mut facts = Vec::new();
        if let Some(original) = record.original_attack.as_ref() {
            facts.push(format!("Delayed damage retains original attacker {}, actual target {}, registered at {:?}; original Knight level {}, lawful {}, Fighting Challenge {}, Test of Mettle {}, prior Mettle reward {}. This provenance does not itself resolve delayed Knight challenge defeat/reward ordering.", original.attacker, original.target, original.registered_seconds, original.knight_level, original.lawful_knight, original.fighting_challenge, original.test_of_mettle, original.mettle_reward_used));
        }
        // The supported original impact had no temporary HP. Newly gained
        // temporary HP are retained but cannot retroactively mitigate it.
        let temporary = state
            .scene
            .health
            .get("self")
            .or_missing("Self HP missing")?
            .temporary;
        state
            .scene
            .health
            .get_mut("self")
            .or_missing("Self HP missing")?
            .temporary = 0;
        // Mark locally before native damage reactions so the due-debt action
        // gate does not block a legitimate reaction to this very settlement.
        let now = state.scene.encounter.seconds;
        state
            .psionics
            .time_mantle_damage
            .get_mut(hit)
            .or_rule("Delayed record disappeared")?
            .resolved = Some(now);
        let settlement_context = record.original_attack.as_ref().map(|original| {
            attack_source_snapshot(
                d,
                &state,
                &original.attacker,
                &original.target,
                Some(now),
                now,
            )
        });
        let event_start = state.combat.native_damage_events.len();
        let defeat_before = state
            .scene
            .health
            .get("self")
            .or_missing("Self HP missing")?
            .current;
        let defeat_after = defeat_before
            .checked_sub(damage)
            .or_overflow("Delayed Knight defeat HP overflow")?;
        reject_rule(
            damage >= 50 && record.massive_saved.is_none(),
            "Legacy delayed massive damage lacks its original-context save outcome; sourced reconciliation is required rather than using current defenses",
        )?;
        crate::loyal_death::trigger_time(self, d, &mut state, hit, damage, &mut facts).engine()?;
        let context = MantleAuraEngine::draft_with_state(d, &state);
        crate::encounter_health::apply_damage_frozen_massive(
            self,
            &context,
            &mut state,
            crate::encounter_health::DamagePacket {
                target: "self",
                damage,
                massive: record.massive_die,
                fort: record
                    .original_fortitude
                    .or_missing("Original Fortitude missing")?,
            },
            record.massive_saved,
            &mut facts,
        )
        .engine()?;
        settle_delayed_knight_defeat(
            d,
            &mut state,
            hit,
            record.original_attack.as_ref(),
            settlement_context.as_ref(),
            (defeat_before, defeat_after),
            &mut facts,
        )?;
        for event in state
            .combat
            .native_damage_events
            .iter_mut()
            .skip(event_start)
            .filter(|event| event.target == "self")
        {
            event.source_hit = Some(hit.into());
            event.source = format!("Time-mantle delayed weapon hit {hit}, original impact {}, attacker {:?}, original target {:?}", record.activated, record.original_attack.as_ref().map(|source| source.attacker.as_str()), record.original_attack.as_ref().map(|source| source.target.as_str()));
        }
        crate::psionic_focus::refresh(&mut state);
        state
            .scene
            .health
            .get_mut("self")
            .or_missing("Self HP missing")?
            .temporary = temporary;
        state
            .psionics
            .time_mantle_damage
            .get_mut(hit)
            .or_rule("Delayed record disappeared")?
            .resolved = Some(state.scene.encounter.seconds);
        facts.push(format!("Time mantle delayed hit {hit}: original final {damage} damage applied once without new DR/resistance/immunity or temporary-HP absorption. Later temporary HP {temporary} retained. Loss of mantle eligibility does not cancel an already delayed impact."));
        MantleAuraEngine::finish(state, true, facts)
    }
}
