//! Complete Psionic pp.15–16: delayed, expiring attack-drained PP.
use crate::{class_play::PlayResult, CharacterDraft, Engine};
use pcgen_core::class_play::{ClassPlay, LurkDrainedPoints, LurkPowerDrain};
pub(crate) fn active(state: &ClassPlay) -> bool {
    state
        .psionics
        .lurk_power_drain
        .as_ref()
        .is_some_and(|pending| {
            pending.expires > state.scene.encounter.seconds
                && state
                    .combat
                    .tactics
                    .reactive_actions
                    .as_ref()
                    .is_some_and(|turn| turn.turn == pending.activated_turn)
        })
}
fn usable(state: &ClassPlay, pool: &LurkDrainedPoints) -> bool {
    state
        .combat
        .tactics
        .reactive_actions
        .as_ref()
        .is_some_and(|turn| turn.own_turn_open && turn.turn == pool.usable_turn)
}
pub(crate) fn temporary_available(state: &ClassPlay) -> Result<u32, String> {
    state
        .psionics
        .lurk_drained_points
        .iter()
        .filter(|pool| usable(state, pool))
        .try_fold(0u32, |sum, pool| {
            sum.checked_add(pool.remaining)
                .ok_or("Drained PP total overflow".into())
        })
}
pub(crate) fn spend(state: &mut ClassPlay, points: u32, purpose: &str) -> Result<(), String> {
    let ordinary = state
        .psionics
        .psionic_reserve
        .as_ref()
        .map_or(0, |reserve| reserve.available);
    if ordinary
        .checked_add(temporary_available(state)?)
        .ok_or("Available PP overflow")?
        < points
    {
        return Err("Insufficient available ordinary and delayed drained PP".into());
    }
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
            .ok_or("Actual ordinary PP reserve unavailable")?;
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
) -> Result<(), String> {
    let maximum = u32::try_from(if pending.greater {
        damage.max(0)
    } else {
        damage.max(0) / 2
    })
    .map_err(|_| "Power Drain amount overflow")?;
    if maximum == 0 {
        facts.push("Power Drain: no positive final damage; no points drained".into());
        return Ok(());
    }
    let usable_turn = pending
        .activated_turn
        .checked_add(1)
        .ok_or("Power Drain turn overflow")?;
    let now = state.scene.encounter.seconds;
    let available = if target == "self" {
        state
            .psionics
            .psionic_reserve
            .as_ref()
            .ok_or("Record actual target PP reserve")?
            .available
    } else if let Some(ledger) = state.psionics.power_manifester_resources.get(target) {
        if state
            .psionics
            .external_psionic_focus
            .get(target)
            .and_then(|focus| focus.available)
            .is_some_and(|points| points != ledger.available)
        {
            return Err("Target manifestation reserve and focus evidence disagree; reconcile before draining".into());
        }
        ledger.available
    } else {
        let record = state
            .psionics
            .external_psionic_focus
            .get(target)
            .filter(|record| record.seconds == now)
            .ok_or("Record current actual target PP, including zero for a nonpsionic target")?;
        record.available.ok_or("Target actual PP unavailable")?
    };
    let drained = maximum.min(available);
    if target == "self" {
        state
            .psionics
            .psionic_reserve
            .as_mut()
            .ok_or("Target reserve unavailable")?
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
    facts.push(format!("Power Drain: {drained} actual target PP removed from {available}; usable only on own turn {usable_turn}, expiring at its end. Source: {}",pending.source));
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
    target: &str,
    pending: &pcgen_core::class_play::LurkStygian,
    facts: &mut Vec<String>,
) -> Result<(), String> {
    if state
        .scene
        .actors
        .get(target)
        .is_none_or(|actor| actor.dead)
    {
        facts.push("Stygian Weapon: target is already dead after the weapon hit; no additional levels, stun or temporary HP".into());
        return Ok(());
    }
    let impact=pending.impact.as_ref().filter(|impact|impact.target==target && impact.seconds==state.scene.encounter.seconds).ok_or("Prepare current target Stygian d4 and source-resolved power resistance before this hit")?;
    if !(1..=4).contains(&impact.die) {
        return Err("Stygian Weapon needs an actual d4 result".into());
    }
    if let Some(check) = &impact.resistance_check {
        let total = u64::from(check.die) + u64::from(check.native_lurk_manifester_level);
        if !(1..=20).contains(&check.die)
            || check.native_lurk_manifester_level == 0
            || check.total != total
            || impact.resistance_passed != (total >= u64::from(check.resistance))
        {
            return Err("Stygian resistance evidence is internally inconsistent".into());
        }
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
        let expires = state
            .scene
            .encounter
            .seconds
            .checked_add(seconds)
            .ok_or("Stygian duration overflow")?;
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
            .ok_or("Record target Hit Dice before Stygian Weapon")?
            .hit_dice;
        if hd == 0 {
            return Err("Stygian Weapon requires positive target Hit Dice".into());
        }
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
                    .ok_or("Restore Stygian turn tracking")?
                    .turn;
                state
                    .psionics
                    .lurk_stuns
                    .push(pcgen_core::class_play::StunningFistStun {
                        target: target.into(),
                        applied_turn: turn,
                        ends_on_turn: turn.checked_add(1).ok_or("Stygian stun turn overflow")?,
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
                &format!("Lurk Stygian Weapon: {}", pending.source),
                target,
                impact.die,
                seconds,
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
    ) -> Result<PlayResult, String> {
        if !points.is_multiple_of(4) {
            return Err(
                "Stygian Weapon duration enhancement requires complete four-PP increments".into(),
            );
        }
        let mut state = self.pay_lurk_augment(d, points, 14, 1, source)?;
        let turn = state
            .combat
            .tactics
            .reactive_actions
            .as_ref()
            .ok_or("Stygian Weapon needs actual turn tracking")?
            .turn;
        let expires = state
            .scene
            .encounter
            .seconds
            .checked_add(6)
            .ok_or("Stygian expiry overflow")?;
        state.psionics.lurk_stygian = Some(pcgen_core::class_play::LurkStygian {
            activated_turn: turn,
            expires,
            power_points: points,
            source: source.trim().into(),
            impact: None,
        });
        crate::feature_resolution::finish(state,true,vec![format!("Stygian Weapon activated: one swift action, one daily augment use and {points} PP. Next melee weapon attack; misses waste it. Prepare actual target d4 and resistance evidence before delivery.")])
    }
    pub fn prepare_lurk_stygian(
        &self,
        d: &CharacterDraft,
        target: &str,
        die: u32,
        resistance_passed: bool,
        source: &str,
    ) -> Result<PlayResult, String> {
        if !stygian_active(&d.class_play)
            || !d.class_play.scene.actors.contains_key(target)
            || !(1..=4).contains(&die)
            || source.trim().is_empty()
            || source.len() > 1000
        {
            return Err("Record active Stygian Weapon, registered target, actual d4 and bounded resistance-resolution source".into());
        }
        let mut state = d.class_play.clone();
        state
            .psionics
            .lurk_stygian
            .as_mut()
            .ok_or("No Stygian augment")?
            .impact = Some(pcgen_core::class_play::LurkStygianImpact {
            resistance_check: None,
            target: target.into(),
            seconds: state.scene.encounter.seconds,
            die,
            resistance_passed,
            source: source.trim().into(),
        });
        crate::feature_resolution::finish(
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
        target: &str,
        negative_die: u32,
        resistance: u32,
        check_die: u32,
        source: &str,
        reference_policy_confirmed: bool,
    ) -> Result<PlayResult, String> {
        if !reference_policy_confirmed || resistance > 100000 || !(1..=20).contains(&check_die) {
            return Err("Confirm the referenced-power resistance policy, bounded actual target PR and actual d20; source must identify the ruling and resistance".into());
        }
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(snapshot.diagnostics.join("; "));
        }
        let level = u32::try_from(
            *snapshot
                .manifester_levels
                .get("Lurk")
                .ok_or("Native Lurk manifester level unavailable")?,
        )
        .ok()
        .filter(|level| *level > 0)
        .ok_or("Require a positive native Lurk manifester level")?;
        let total = u64::from(check_die) + u64::from(level);
        let passed = total >= u64::from(resistance);
        let mut result = self.prepare_lurk_stygian(d, target, negative_die, passed, source)?;
        result
            .state
            .psionics
            .lurk_stygian
            .as_mut()
            .and_then(|pending| pending.impact.as_mut())
            .ok_or("Prepared Stygian impact unavailable")?
            .resistance_check = Some(pcgen_core::class_play::LurkStygianResistanceCheck {
            resistance,
            die: check_die,
            native_lurk_manifester_level: level,
            total,
        });
        result.facts.push(format!("Referenced-power resistance policy: d20 {check_die} + native Lurk ML {level} = {total} vs actual PR {resistance}; passed {passed}. No natural-1/20 automatic result, other-class ML, Lurk Master access bonus or automatic manifestation-only penetration feat bonus. Source: {source}"));
        Ok(result)
    }
    pub fn end_lurk_stygian(&self, d: &CharacterDraft, source: &str) -> Result<PlayResult, String> {
        if source.trim().is_empty() || source.len() > 1000 {
            return Err("Record why Stygian Weapon ends".into());
        }
        let mut state = d.class_play.clone();
        state
            .psionics
            .lurk_stygian
            .take()
            .ok_or("No pending Stygian Weapon")?;
        crate::feature_resolution::finish(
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
    ) -> Result<PlayResult, String> {
        let mut state = self.pay_lurk_augment(d, 0, if greater { 20 } else { 11 }, 1, source)?;
        let turn = state
            .combat
            .tactics
            .reactive_actions
            .as_ref()
            .ok_or("Power Drain needs actual turn tracking")?
            .turn;
        let expires = state
            .scene
            .encounter
            .seconds
            .checked_add(6)
            .ok_or("Power Drain expiry overflow")?;
        state.psionics.lurk_power_drain = Some(LurkPowerDrain {
            activated_turn: turn,
            expires,
            greater,
            source: source.trim().into(),
        });
        crate::feature_resolution::finish(state,true,vec![format!("{} activated: one swift action and daily augment use; next melee weapon attack, miss wastes it. No PP recovered or transferred yet.",if greater {"Greater Power Drain"} else {"Power Drain"})])
    }
    pub fn end_lurk_power_drain(
        &self,
        d: &CharacterDraft,
        source: &str,
    ) -> Result<PlayResult, String> {
        if source.trim().is_empty() || source.len() > 1000 {
            return Err("Record why Power Drain ends".into());
        }
        let mut state = d.class_play.clone();
        state
            .psionics
            .lurk_power_drain
            .take()
            .ok_or("No pending Power Drain")?;
        crate::feature_resolution::finish(
            state,
            true,
            vec![format!(
                "Power Drain ended; original action and daily use remain spent. Source: {source}"
            )],
        )
    }
}
