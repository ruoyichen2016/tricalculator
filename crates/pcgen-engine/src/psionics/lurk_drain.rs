//! Complete Psionic pp.15–16: delayed, expiring attack-drained PP.
use crate::divine_mind::aura_engine::{
    reject_input, reject_rule, AuraContext, MantleAuraEngine, MantleGate, OptionExt,
    QueuedTriggerLedger,
};
use crate::{class_play::PlayResult, CharacterDraft, Engine, EngineError, EngineResult};
use pcgen_core::class_play::{ClassPlay, LurkDrainedPoints, LurkPowerDrain};
pub(crate) use pcgen_engine_core::play_queries::lurk_drain::temporary_available;

#[derive(Debug, Clone, Copy)]
pub struct LurkStygianResistanceRequest<'a> {
    pub target: &'a str,
    pub negative_die: u32,
    pub resistance: u32,
    pub check_die: u32,
    pub source: &'a str,
    pub reference_policy_confirmed: bool,
}

pub(crate) fn active(
    state: &ClassPlay,
    ledger: &pcgen_core::encounter_ledger::EncounterLedger,
) -> bool {
    ledger.lurk_power_drain().is_some_and(|pending| {
        pending.expires > state.scene.encounter.seconds
            && state
                .combat
                .tactics
                .reactive_actions
                .as_ref()
                .is_some_and(|turn| turn.turn == pending.activated_turn)
    })
}

pub(crate) fn spend(state: &mut ClassPlay, points: u32, purpose: &str) -> EngineResult<()> {
    let ordinary = state
        .psionics
        .psionic_reserve
        .as_ref()
        .map_or(0, |reserve| reserve.available);
    let temp = temporary_available(state)?;
    reject_rule(
        ordinary
            .checked_add(temp)
            .or_overflow("Available PP overflow")?
            < points,
        "Insufficient available ordinary and delayed drained PP",
    )?;
    let turn = state
        .combat
        .tactics
        .reactive_actions
        .as_ref()
        .filter(|turn| turn.own_turn_open)
        .map(|turn| turn.turn);
    let mut remaining = points;
    let mut allocations = Vec::new();
    for (pool_index, pool) in state.psionics.lurk_drained_points.iter_mut().enumerate() {
        if turn == Some(pool.usable_turn) {
            let paid = remaining.min(pool.remaining);
            if paid > 0 {
                let before = pool.remaining;
                pool.remaining -= paid;
                remaining -= paid;
                allocations.push(pcgen_core::class_play::LurkPointAllocation {
                    pool_index,
                    amount: paid,
                    before,
                    after: pool.remaining,
                });
            }
        }
    }
    if remaining > 0 {
        let reserve = state
            .psionics
            .psionic_reserve
            .as_mut()
            .or_missing("Actual ordinary PP reserve unavailable")?;
        reserve.available -= remaining;
    }
    if !allocations.is_empty() {
        state
            .psionics
            .lurk_point_payments
            .push(pcgen_core::class_play::LurkPointPayment {
                seconds: state.scene.encounter.seconds,
                turn,
                purpose: purpose.into(),
                ordinary_paid: remaining,
                temporary_paid: points - remaining,
                allocations,
            });
    }
    Ok(())
}

pub(crate) fn resolve_hit(
    state: &mut ClassPlay,
    target: &str,
    damage: i64,
    pending: &LurkPowerDrain,
    facts: &mut Vec<String>,
) -> EngineResult<()> {
    let maximum = u32::try_from(if pending.greater {
        damage.max(0)
    } else {
        damage.max(0) / 2
    })
    .map_err(|_| EngineError::overflow("Power Drain amount overflow"))?;
    if maximum == 0 {
        facts.push("Power Drain: no positive final damage; no points drained".into());
        return Ok(());
    }
    let usable_turn = pending
        .activated_turn
        .checked_add(1)
        .or_overflow("Power Drain turn overflow")?;
    let now = state.scene.encounter.seconds;
    let available = if target == "self" {
        state
            .psionics
            .psionic_reserve
            .as_ref()
            .or_missing("Record actual target PP reserve")?
            .available
    } else if let Some(ledger) = state.psionics.power_manifester_resources.get(target) {
        reject_rule(
            state
                .psionics
                .external_psionic_focus
                .get(target)
                .and_then(|focus| focus.available)
                .is_some_and(|points| points != ledger.available),
            "Target manifestation reserve and focus evidence disagree; reconcile before draining",
        )?;
        ledger.available
    } else {
        let record = state
            .psionics
            .external_psionic_focus
            .get(target)
            .filter(|record| record.seconds == now)
            .or_missing(
                "Record current actual target PP, including zero for a nonpsionic target",
            )?;
        record
            .available
            .or_missing("Target actual PP unavailable")?
    };
    let drained = maximum.min(available);
    if target == "self" {
        state
            .psionics
            .psionic_reserve
            .as_mut()
            .or_missing("Target reserve unavailable")?
            .available -= drained;
    } else {
        if let Some(ledger) = state.psionics.power_manifester_resources.get_mut(target) {
            ledger.available = available - drained;
        }
        if let Some(record) = state.psionics.external_psionic_focus.get_mut(target) {
            record.available = Some(available - drained);
            record.seconds = now;
            record.source = format!("Native Power Drain; previous evidence: {}", record.source);
        }
    }
    state.psionics.lurk_drained_points.push(LurkDrainedPoints {
        target: target.into(),
        remaining: drained,
        drained,
        usable_turn,
        seconds: now,
        source: pending.source.clone(),
    });
    crate::psionic_focus::refresh(state);
    facts.push(format!("Power Drain: {drained} actual target PP removed from {available}; usable only on own turn {usable_turn}, expiring at its end. Source: {}", pending.source));
    Ok(())
}

pub(crate) fn stygian_active(state: &ClassPlay) -> bool {
    state.psionics.lurk_stygian.as_ref().is_some_and(|pending| {
        pending.expires > state.scene.encounter.seconds
            && state
                .combat
                .tactics
                .reactive_actions
                .as_ref()
                .is_some_and(|turn| turn.turn == pending.activated_turn)
    })
}

pub(crate) fn resolve_stygian(
    engine: &Engine,
    d: &CharacterDraft,
    state: &mut ClassPlay,
    ledger: &mut pcgen_core::encounter_ledger::EncounterLedger,
    target: &str,
    pending: &pcgen_core::class_play::LurkStygian,
    facts: &mut Vec<String>,
) -> EngineResult<()> {
    if state
        .scene
        .actors
        .get(target)
        .is_none_or(|actor| actor.dead)
    {
        facts.push("Stygian Weapon: target is already dead after the weapon hit; no additional levels, stun or temporary HP".into());
        return Ok(());
    }
    let impact = pending
        .impact
        .as_ref()
        .filter(|impact| impact.target == target && impact.seconds == state.scene.encounter.seconds)
        .or_missing(
            "Prepare current target Stygian d4 and source-resolved power resistance before this hit",
        )?;
    reject_input(
        !(1..=4).contains(&impact.die),
        "Stygian Weapon needs an actual d4 result",
    )?;
    if let Some(check) = &impact.resistance_check {
        let total = u64::from(check.die) + u64::from(check.native_lurk_manifester_level);
        reject_rule(
            !(1..=20).contains(&check.die)
                || check.native_lurk_manifester_level == 0
                || check.total != total
                || impact.resistance_passed != (total >= u64::from(check.resistance)),
            "Stygian resistance evidence is internally inconsistent",
        )?;
        facts.push(format!(
            "Stygian captured resistance check: {} + {} = {} vs PR {}; source: {}",
            check.die,
            check.native_lurk_manifester_level,
            check.total,
            check.resistance,
            impact.source
        ));
    }
    if !impact.resistance_passed {
        facts.push(format!(
            "Stygian Weapon blocked by source-resolved resistance; source: {}",
            impact.source
        ));
        return Ok(());
    }
    let seconds = u64::from(1 + pending.power_points / 4) * 6;
    if state
        .scene
        .actors
        .get(target)
        .is_some_and(|actor| actor.body == pcgen_core::class_play::TargetBody::Undead)
    {
        let expires = AuraContext::checked_expiry(
            state.scene.encounter.seconds,
            seconds,
            "Stygian duration overflow",
        )?;
        crate::combat::apply_temporary(state, target, "Lurk Stygian Weapon", 5, expires, facts)?;
    } else if crate::combat::immune(
        state,
        target,
        pcgen_core::class_play::BodyImmunity::EnergyDrain,
    ) {
        facts.push("Stygian Weapon: energy-drain immune target; no negative levels".into());
    } else {
        let hd = state
            .scene
            .encounter
            .combat
            .get(target)
            .or_missing("Record target Hit Dice before Stygian Weapon")?
            .hit_dice;
        reject_rule(hd == 0, "Stygian Weapon requires positive target Hit Dice")?;
        if i64::from(crate::necromancy::negative_levels(state, target)) + i64::from(impact.die)
            >= i64::from(hd)
        {
            if !crate::combat::immune(
                state,
                target,
                pcgen_core::class_play::BodyImmunity::Stunning,
            ) {
                let turn = state
                    .combat
                    .tactics
                    .reactive_actions
                    .as_ref()
                    .or_missing("Restore Stygian turn tracking")?
                    .turn;
                state
                    .psionics
                    .lurk_stuns
                    .push(pcgen_core::class_play::StunningFistStun {
                        target: target.into(),
                        applied_turn: turn,
                        ends_on_turn: turn
                            .checked_add(1)
                            .or_overflow("Stygian stun turn overflow")?,
                        started: state.scene.encounter.seconds,
                        ended: None,
                        source: format!("Stygian Weapon threshold stun: {}", pending.source),
                    });
                crate::monk_actions::drop_stunned_objects(
                    state,
                    target,
                    &pending.source,
                    true,
                    facts,
                );
            }
            facts.push("Stygian Weapon reaches target HD: one-round stun instead of new negative levels; no level-count death".into());
        } else {
            crate::necromancy::apply_timed_negative_levels(
                engine,
                d,
                state,
                ledger,
                crate::necromancy::TimedNegativeLevels {
                    source: &format!("Lurk Stygian Weapon: {}", pending.source),
                    target,
                    count: impact.die,
                    seconds,
                },
                facts,
            )?;
        }
    }
    Ok(())
}

impl Engine {
    pub fn activate_lurk_stygian(
        &self,
        d: &CharacterDraft,
        points: u32,
        source: &str,
    ) -> EngineResult<PlayResult> {
        reject_input(
            !points.is_multiple_of(4),
            "Stygian Weapon duration enhancement requires complete four-PP increments",
        )?;
        let mut state = self.pay_lurk_augment(d, points, 14, 1, source)?;
        let turn = state
            .combat
            .tactics
            .reactive_actions
            .as_ref()
            .or_missing("Stygian Weapon needs actual turn tracking")?
            .turn;
        let expires = AuraContext::checked_expiry(
            state.scene.encounter.seconds,
            6,
            "Stygian expiry overflow",
        )?;
        state.psionics.lurk_stygian = Some(pcgen_core::class_play::LurkStygian {
            activated_turn: turn,
            expires,
            power_points: points,
            source: source.trim().into(),
            impact: None,
        });
        MantleAuraEngine::finish(state, true, vec![format!("Stygian Weapon activated: one swift action, one daily augment use and {points} PP. Next melee weapon attack; misses waste it. Prepare actual target d4 and resistance evidence before delivery.")])
    }

    pub fn prepare_lurk_stygian(
        &self,
        d: &CharacterDraft,
        target: &str,
        die: u32,
        resistance_passed: bool,
        source: &str,
    ) -> EngineResult<PlayResult> {
        let req_msg = "Record active Stygian Weapon, registered target, actual d4 and bounded resistance-resolution source";
        let trimmed_source = MantleGate::require_source(source, true, 1000, req_msg)?;
        reject_rule(
            !stygian_active(&d.class_play)
                || !d.class_play.scene.actors.contains_key(target)
                || !(1..=4).contains(&die),
            req_msg,
        )?;
        let mut state = d.class_play.clone();
        state
            .psionics
            .lurk_stygian
            .as_mut()
            .or_rule("No Stygian augment")?
            .impact = Some(pcgen_core::class_play::LurkStygianImpact {
            resistance_check: None,
            target: target.into(),
            seconds: state.scene.encounter.seconds,
            die,
            resistance_passed,
            source: trimmed_source.into(),
        });
        MantleAuraEngine::finish(
            state,
            true,
            vec!["Stygian impact evidence recorded; no attack, levels, HP or stun granted".into()],
        )
    }

    /// Explicit campaign policy: apply the referenced power's resistance rule
    /// using native Lurk ML. This does not reclassify the Ex augment as a power.
    pub fn prepare_lurk_stygian_resistance_check(
        &self,
        d: &CharacterDraft,
        req: LurkStygianResistanceRequest<'_>,
    ) -> EngineResult<PlayResult> {
        let LurkStygianResistanceRequest {
            target,
            negative_die,
            resistance,
            check_die,
            source,
            reference_policy_confirmed,
        } = req;
        let req_msg = "Confirm the referenced-power resistance policy, bounded actual target PR and actual d20; source must identify the ruling and resistance";
        MantleGate::require_d20(check_die, req_msg)?;
        reject_input(!reference_policy_confirmed || resistance > 100000, req_msg)?;
        let snapshot = MantleGate::evaluate_available(self, d, None)?;
        let level = u32::try_from(
            *snapshot
                .manifester_levels
                .get("Lurk")
                .or_missing("Native Lurk manifester level unavailable")?,
        )
        .ok()
        .filter(|level| *level > 0)
        .or_rule("Require a positive native Lurk manifester level")?;
        let total = u64::from(check_die) + u64::from(level);
        let passed = total >= u64::from(resistance);
        let mut result = self.prepare_lurk_stygian(d, target, negative_die, passed, source)?;
        result
            .state
            .psionics
            .lurk_stygian
            .as_mut()
            .and_then(|pending| pending.impact.as_mut())
            .or_rule("Prepared Stygian impact unavailable")?
            .resistance_check = Some(pcgen_core::class_play::LurkStygianResistanceCheck {
            resistance,
            die: check_die,
            native_lurk_manifester_level: level,
            total,
        });
        result.facts.push(format!("Referenced-power resistance policy: d20 {check_die} + native Lurk ML {level} = {total} vs actual PR {resistance}; passed {passed}. No natural-1/20 automatic result, other-class ML, Lurk Master access bonus or automatic manifestation-only penetration feat bonus. Source: {source}"));
        Ok(result)
    }

    pub fn end_lurk_stygian(&self, d: &CharacterDraft, source: &str) -> EngineResult<PlayResult> {
        MantleGate::require_source(source, true, 1000, "Record why Stygian Weapon ends")?;
        let mut state = d.class_play.clone();
        QueuedTriggerLedger::clear_slot(
            &mut state.psionics.lurk_stygian,
            Some("No pending Stygian Weapon"),
        )?;
        MantleAuraEngine::finish(
            state,
            true,
            vec![format!(
                "Stygian Weapon ended without refund. Source: {source}"
            )],
        )
    }

    pub fn activate_lurk_power_drain(
        &self,
        d: &CharacterDraft,
        greater: bool,
        source: &str,
    ) -> EngineResult<PlayResult> {
        let state = self.pay_lurk_augment(d, 0, if greater { 20 } else { 11 }, 1, source)?;
        let turn = state
            .combat
            .tactics
            .reactive_actions
            .as_ref()
            .or_missing("Power Drain needs actual turn tracking")?
            .turn;
        let expires = AuraContext::checked_expiry(
            state.scene.encounter.seconds,
            6,
            "Power Drain expiry overflow",
        )?;
        let mut ledger = d.encounter_ledger.clone();
        ledger.set_lurk_power_drain(Some(LurkPowerDrain {
            activated_turn: turn,
            expires,
            greater,
            source: source.trim().into(),
        }));
        crate::feature_resolution::finish_ledger(state, ledger, true, vec![format!("{} activated: one swift action and daily augment use; next melee weapon attack, miss wastes it. No PP recovered or transferred yet.", if greater { "Greater Power Drain" } else { "Power Drain" })])
    }

    pub fn end_lurk_power_drain(
        &self,
        d: &CharacterDraft,
        source: &str,
    ) -> EngineResult<PlayResult> {
        MantleGate::require_source(source, true, 1000, "Record why Power Drain ends")?;
        let state = d.class_play.clone();
        let mut ledger = d.encounter_ledger.clone();
        ledger
            .take_lurk_power_drain()
            .or_rule("No pending Power Drain")?;
        crate::feature_resolution::finish_ledger(
            state,
            ledger,
            true,
            vec![format!(
                "Power Drain ended; original action and daily use remain spent. Source: {source}"
            )],
        )
    }
}
