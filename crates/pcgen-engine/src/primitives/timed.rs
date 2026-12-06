//! Thin v8 `EncounterLedger` adapters for timed-effect lifecycles, round/second
//! clocks, cooldown lockouts, sustained clocks, timed overlay leases, map expiry
//! pruning, and D&D 3.5e caster-level dispel resolution.

use crate::{
    mechanism_vm::roll_pipeline::{evaluate_d20_check, D20CheckSpec, D20NaturalRule},
    primitives::ledger_error_to_engine_error,
    EngineError, EngineResult,
};
use pcgen_core::{
    coords::LeaseId,
    encounter_ledger::{
        ClockInstanceKey, CooldownLockout, EncounterLedger, LockoutKey, SustainedClockState,
        TimedOverlayLease,
    },
    mechanisms::ActorId,
};
use std::collections::BTreeMap;

pub use pcgen_core::encounter_ledger::{SECONDS_PER_HOUR, SECONDS_PER_ROUND};

/// Half-open timed effect window `[starts_at, expires_at)` with explicit
/// termination and suppression flags.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimedWindow {
    pub starts_at: u64,
    pub expires_at: u64,
    pub ended: bool,
    pub suppressed: bool,
}

impl TimedWindow {
    /// Constructs an active window starting at `starts_at` and lasting
    /// `duration_seconds`, failing cleanly on `u64` overflow.
    pub fn from_duration(
        starts_at: u64,
        duration_seconds: u64,
        overflow_context: &str,
    ) -> EngineResult<Self> {
        let expires_at = checked_expiry(starts_at, 1, duration_seconds, overflow_context)?;
        Ok(Self {
            starts_at,
            expires_at,
            ended: false,
            suppressed: false,
        })
    }

    /// Constructs an active second-denominated window starting at `starts_at`
    /// and lasting `rounds * SECONDS_PER_ROUND`.
    pub fn from_rounds(starts_at: u64, rounds: u64, overflow_context: &str) -> EngineResult<Self> {
        let expires_at = round_expiry(starts_at, rounds, overflow_context)?;
        Ok(Self {
            starts_at,
            expires_at,
            ended: false,
            suppressed: false,
        })
    }

    /// Constructs a window from explicit timestamps and status flags.
    pub fn new(starts_at: u64, expires_at: u64, ended: bool, suppressed: bool) -> Self {
        Self {
            starts_at,
            expires_at,
            ended,
            suppressed,
        }
    }

    /// Adapts a v8 [`CooldownLockout`] record (`[started_seconds, expires_seconds)`)
    /// into a [`TimedWindow`].
    pub fn from_lockout(lockout: &CooldownLockout) -> Self {
        Self::new(
            lockout.started_seconds,
            lockout.expires_seconds,
            false,
            false,
        )
    }

    /// Adapts a v8 [`TimedOverlayLease`] record (`[started_round, expires_round)`)
    /// into a round-denominated [`TimedWindow`].
    pub fn from_overlay_lease(lease: &TimedOverlayLease) -> Self {
        Self::new(lease.started_round, lease.expires_round, false, false)
    }

    /// Adapts a bounded v8 [`SustainedClockState`] (`[started_round, expires_round)`)
    /// into a round-denominated [`TimedWindow`], returning `None` for open-ended clocks.
    pub fn from_sustained_clock(clock: &SustainedClockState) -> Option<Self> {
        clock.expires_round.map(|expires_round| {
            Self::new(clock.started_round, expires_round, !clock.active, false)
        })
    }

    /// Returns `true` when `now` falls in `[starts_at, expires_at)` and the
    /// window is neither ended nor suppressed.
    pub fn is_active_at(&self, now: u64) -> bool {
        now >= self.starts_at && is_active_at(self.expires_at, now, self.ended, self.suppressed)
    }

    /// Remaining active units at `now`, returning `0` if ended, before start,
    /// or already expired.
    pub fn remaining_at(&self, now: u64) -> u64 {
        if self.ended || now < self.starts_at {
            0
        } else {
            self.expires_at.saturating_sub(now)
        }
    }

    /// Requires that this window is active at `now`.
    pub fn require_active_at(&self, now: u64, message: &str) -> EngineResult<()> {
        if self.is_active_at(now) {
            Ok(())
        } else {
            Err(EngineError::rule_failure(message))
        }
    }
}

/// Returns `true` when an effect expiring at `expires` is still active at `now`
/// and is neither explicitly `ended` nor `suppressed`.
pub fn is_active_at(expires: u64, now: u64, ended: bool, suppressed: bool) -> bool {
    !ended && !suppressed && now < expires
}

/// Requires that an effect expiring at `expires` is still active at `now` and
/// neither `ended` nor `suppressed`.
pub fn require_active_at(
    expires: u64,
    now: u64,
    ended: bool,
    suppressed: bool,
    message: &str,
) -> EngineResult<()> {
    if is_active_at(expires, now, ended, suppressed) {
        Ok(())
    } else {
        Err(EngineError::rule_failure(message))
    }
}

/// Returns `true` when an elapsed-time window of `duration_seconds` starting at
/// `recorded_at` is active at `now` (`recorded_at <= now < recorded_at + duration_seconds`).
pub fn is_elapsed_window_active(recorded_at: u64, duration_seconds: u64, now: u64) -> bool {
    recorded_at <= now && now - recorded_at < duration_seconds
}

/// Computes `base + count * unit_seconds` with checked arithmetic.
pub fn checked_expiry(
    base: u64,
    count: u64,
    unit_seconds: u64,
    overflow_context: &str,
) -> EngineResult<u64> {
    count
        .checked_mul(unit_seconds)
        .and_then(|delta| base.checked_add(delta))
        .ok_or_else(|| EngineError::overflow(overflow_context))
}

/// Computes `base + rounds * SECONDS_PER_ROUND` with checked arithmetic.
pub fn round_expiry(base: u64, rounds: u64, overflow_context: &str) -> EngineResult<u64> {
    checked_expiry(base, rounds, SECONDS_PER_ROUND, overflow_context)
}

/// Advances a v8 [`EncounterLedger`] clock by `rounds` (`SECONDS_PER_ROUND` each),
/// pruning expired clocks, marks, overlays, lockouts, and conditions.
pub fn advance_ledger_rounds(ledger: &mut EncounterLedger, rounds: u64) -> EngineResult<()> {
    ledger
        .advance_rounds(rounds)
        .map_err(ledger_error_to_engine_error)
}

/// Advances a v8 [`EncounterLedger`] raw second clock, pruning expired lockouts.
pub fn advance_ledger_seconds(ledger: &mut EncounterLedger, seconds: u64) -> EngineResult<()> {
    ledger
        .advance_seconds(seconds)
        .map_err(ledger_error_to_engine_error)
}

/// Synchronizes a v8 [`EncounterLedger`] clock forward to `seconds`, delegating
/// expiry pruning to [`EncounterLedger::advance_rounds`] and
/// [`EncounterLedger::advance_seconds`].
pub fn sync_ledger_clock_from_seconds(
    ledger: &mut EncounterLedger,
    seconds: u64,
) -> EngineResult<()> {
    if seconds > ledger.clock.elapsed_seconds {
        let delta = seconds - ledger.clock.elapsed_seconds;
        let full_rounds = delta / SECONDS_PER_ROUND;
        let remainder = delta % SECONDS_PER_ROUND;
        if full_rounds > 0 {
            advance_ledger_rounds(ledger, full_rounds)?;
        }
        if remainder > 0 {
            advance_ledger_seconds(ledger, remainder)?;
        }
    }
    let derived_round = (ledger.clock.elapsed_seconds / SECONDS_PER_ROUND).saturating_add(1);
    if derived_round > ledger.clock.round {
        let extra_rounds = derived_round - ledger.clock.round;
        let back_secs = extra_rounds.saturating_mul(SECONDS_PER_ROUND);
        ledger.clock.elapsed_seconds = ledger.clock.elapsed_seconds.saturating_sub(back_secs);
        advance_ledger_rounds(ledger, extra_rounds)?;
    }
    Ok(())
}

/// Returns `true` when `key` has an active (unexpired) cooldown lockout in `ledger`.
pub fn is_lockout_active(ledger: &EncounterLedger, key: &LockoutKey) -> bool {
    ledger.active_lockout(key).is_some()
}

/// Records a cooldown lockout lasting `duration_seconds` from `ledger.clock.elapsed_seconds`
/// into Table 7 (`cooldown_lockouts`), returning its expiration second.
pub fn record_lockout_seconds(
    ledger: &mut EncounterLedger,
    key: LockoutKey,
    duration_seconds: u64,
    reason: impl Into<String>,
) -> EngineResult<u64> {
    let started_seconds = ledger.clock.elapsed_seconds;
    let expires_seconds = checked_expiry(
        started_seconds,
        1,
        duration_seconds,
        "Cooldown lockout expiry overflow",
    )?;
    ledger.cooldown_lockouts.insert(
        key,
        CooldownLockout {
            started_seconds,
            expires_seconds,
            reason: reason.into(),
        },
    );
    Ok(expires_seconds)
}

/// Returns `true` when `(actor, clock_id)` is currently active and unexpired on `ledger`.
pub fn is_sustained_clock_active(
    ledger: &EncounterLedger,
    actor: &ActorId,
    clock_id: &str,
) -> bool {
    let key = ClockInstanceKey::new(actor.clone(), clock_id);
    ledger.sustained_clocks.get(&key).is_some_and(|clock| {
        clock.active
            && clock
                .expires_round
                .is_none_or(|exp| is_active_at(exp, ledger.clock.round, false, false))
    })
}

/// Returns `true` when `lease_id` exists in `ledger.timed_overlays` and has not expired.
pub fn is_overlay_lease_active(ledger: &EncounterLedger, lease_id: LeaseId) -> bool {
    ledger.timed_overlays.get(&lease_id).is_some_and(|lease| {
        TimedWindow::from_overlay_lease(lease).is_active_at(ledger.clock.round)
    })
}

/// Removes all map entries whose expiration timestamp is at or before `now`.
/// Returns the number of pruned entries.
pub fn prune_expired_map<K, V, F>(map: &mut BTreeMap<K, V>, now: u64, expires_of: F) -> usize
where
    K: Ord,
    F: Fn(&V) -> u64,
{
    let before = map.len();
    map.retain(|_, value| is_active_at(expires_of(value), now, false, false));
    before - map.len()
}

/// Request inputs for a D&D 3.5e dispel check (`1d20 + min(cl, cap) >= 11 + target_cl`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DispelCheckRequest {
    pub dispeller_caster_level: i32,
    pub max_bonus: i32,
    pub target_caster_level: i32,
    pub die: Option<u32>,
    pub own_effect: bool,
}

/// Structured outcome of a D&D 3.5e dispel check.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DispelOutcome {
    pub automatic_own_effect: bool,
    pub die: Option<u32>,
    pub effective_bonus: i32,
    pub total: Option<i64>,
    pub dc: i64,
    pub dispelled: bool,
}

/// Resolves a D&D 3.5e caster-level dispel check through the shared `roll_pipeline`
/// d20 check layer (`D20NaturalRule::TotalOnly`):
/// - Dispelling one's own effect succeeds automatically with no die roll or cap.
/// - Otherwise `1d20 + min(dispeller_caster_level, max_bonus) >= 11 + target_caster_level`;
///   natural 1 and natural 20 are not automatic results.
pub fn resolve_dispel_check(request: DispelCheckRequest) -> EngineResult<DispelOutcome> {
    if request.max_bonus < 0
        || request.dispeller_caster_level < 0
        || request.target_caster_level < 0
    {
        return Err(EngineError::invalid_input(
            "Dispel caster levels and bonus cap must be nonnegative",
        ));
    }
    let dc = 11i64
        .checked_add(i64::from(request.target_caster_level))
        .ok_or_else(|| EngineError::overflow("Dispel check DC overflow"))?;
    if request.own_effect {
        return Ok(DispelOutcome {
            automatic_own_effect: true,
            die: None,
            effective_bonus: request.dispeller_caster_level,
            total: None,
            dc,
            dispelled: true,
        });
    }
    let die = request
        .die
        .ok_or_else(|| EngineError::invalid_input("Supply a dispel check d20 from 1 to 20"))?;
    let effective_bonus = request.dispeller_caster_level.min(request.max_bonus);
    let check = evaluate_d20_check(
        D20CheckSpec {
            die,
            modifier: i64::from(effective_bonus),
            dc,
            natural_rule: D20NaturalRule::TotalOnly,
        },
        "Supply a dispel check d20 from 1 to 20",
        "Dispel check total overflow",
    )?;
    Ok(DispelOutcome {
        automatic_own_effect: false,
        die: Some(check.die),
        effective_bonus,
        total: Some(check.total),
        dc,
        dispelled: check.passed,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timed_window_boundaries_ended_suppressed_and_overflow() {
        let window =
            TimedWindow::from_duration(100, 60, "duration overflow").expect("valid timed window");
        assert_eq!(window.starts_at, 100);
        assert_eq!(window.expires_at, 160);
        assert!(!window.is_active_at(99));
        assert!(window.is_active_at(100));
        assert!(window.is_active_at(159));
        assert!(!window.is_active_at(160));
        assert_eq!(window.remaining_at(99), 0);
        assert_eq!(window.remaining_at(100), 60);
        assert_eq!(window.remaining_at(159), 1);
        assert_eq!(window.remaining_at(160), 0);
        assert!(window.require_active_at(120, "inactive").is_ok());

        let err = window
            .require_active_at(160, "effect expired")
            .expect_err("expired window must fail");
        assert_eq!(err, EngineError::rule_failure("effect expired"));

        let suppressed = TimedWindow::new(100, 160, false, true);
        assert!(!suppressed.is_active_at(120));
        assert!(suppressed.require_active_at(120, "suppressed").is_err());

        let ended = TimedWindow::new(100, 160, true, false);
        assert!(!ended.is_active_at(120));
        assert_eq!(ended.remaining_at(120), 0);

        let overflow = TimedWindow::from_duration(u64::MAX - 5, 10, "window overflow")
            .expect_err("overflowing duration must return ArithmeticOverflow");
        assert!(matches!(overflow, EngineError::ArithmeticOverflow(_)));
    }

    #[test]
    fn active_helpers_elapsed_windows_and_prune_expired_map() {
        assert!(is_active_at(200, 199, false, false));
        assert!(!is_active_at(200, 200, false, false));
        assert!(!is_active_at(200, 150, true, false));
        assert!(!is_active_at(200, 150, false, true));
        assert!(require_active_at(200, 199, false, false, "gone").is_ok());
        assert_eq!(
            require_active_at(200, 200, false, false, "gone"),
            Err(EngineError::rule_failure("gone"))
        );

        assert!(!is_elapsed_window_active(100, 30, 99));
        assert!(is_elapsed_window_active(100, 30, 100));
        assert!(is_elapsed_window_active(100, 30, 129));
        assert!(!is_elapsed_window_active(100, 30, 130));

        assert_eq!(checked_expiry(10, 5, 6, "overflow"), Ok(40));
        assert!(matches!(
            checked_expiry(u64::MAX, 1, 6, "overflow"),
            Err(EngineError::ArithmeticOverflow(_))
        ));

        let mut effects = BTreeMap::from([
            ("expired_past", 50u64),
            ("expired_exact", 100u64),
            ("active_soon", 101u64),
            ("active_later", 500u64),
        ]);
        let removed = prune_expired_map(&mut effects, 100, |exp| *exp);
        assert_eq!(removed, 2);
        assert_eq!(effects.len(), 2);
        assert!(effects.contains_key("active_soon"));
        assert!(effects.contains_key("active_later"));
    }

    #[test]
    fn resolve_dispel_check_enforces_cap_own_effect_and_no_auto_nat_1_or_20() {
        // Own effect succeeds automatically without die or bonus cap.
        let own = resolve_dispel_check(DispelCheckRequest {
            dispeller_caster_level: 15,
            max_bonus: 10,
            target_caster_level: 20,
            die: None,
            own_effect: true,
        })
        .expect("own effect auto-dispels");
        assert!(own.automatic_own_effect);
        assert!(own.dispelled);
        assert_eq!(own.dc, 31);
        assert_eq!(own.total, None);

        // Regular Dispel Magic caps CL bonus at +10; natural 20 still fails vs DC 31.
        let capped_fail = resolve_dispel_check(DispelCheckRequest {
            dispeller_caster_level: 15,
            max_bonus: 10,
            target_caster_level: 20,
            die: Some(20),
            own_effect: false,
        })
        .expect("capped dispel check");
        assert_eq!(capped_fail.effective_bonus, 10);
        assert_eq!(capped_fail.total, Some(30));
        assert_eq!(capped_fail.dc, 31);
        assert!(!capped_fail.dispelled);

        // Natural 1 still succeeds when 1 + bonus >= 11 + target_cl.
        let nat1_pass = resolve_dispel_check(DispelCheckRequest {
            dispeller_caster_level: 15,
            max_bonus: 20,
            target_caster_level: 5,
            die: Some(1),
            own_effect: false,
        })
        .expect("nat 1 with high CL succeeds");
        assert_eq!(nat1_pass.total, Some(16));
        assert_eq!(nat1_pass.dc, 16);
        assert!(nat1_pass.dispelled);

        // Invalid die or negative caster level fails with InvalidInput.
        assert!(matches!(
            resolve_dispel_check(DispelCheckRequest {
                dispeller_caster_level: 10,
                max_bonus: 10,
                target_caster_level: 10,
                die: Some(0),
                own_effect: false,
            }),
            Err(EngineError::InvalidInput(_))
        ));
        assert!(matches!(
            resolve_dispel_check(DispelCheckRequest {
                dispeller_caster_level: -1,
                max_bonus: 10,
                target_caster_level: 5,
                die: Some(10),
                own_effect: false,
            }),
            Err(EngineError::InvalidInput(_))
        ));
    }

    #[test]
    fn encounter_ledger_clock_lockout_sustained_and_overlay_adapters_delegate_cleanly() {
        use pcgen_core::{
            encounter_ledger::{AcquireLeaseRequest, StartClockRequest},
            mechanisms::{ActionEconomyCost, MechanismId},
        };

        let mut ledger = EncounterLedger::new();
        let actor = ActorId::new("self");
        assert_eq!(round_expiry(12, 3, "ovf"), Ok(12 + 3 * SECONDS_PER_ROUND));

        // Sustained clock + timed overlay lease + cooldown lockout.
        let started = ledger.start_clock(StartClockRequest {
            actor: actor.clone(),
            clock_id: "detect_evil".into(),
            mechanism_id: MechanismId::new("detect_evil"),
            display_name: "Detect Evil".into(),
            concurrency: None,
            max_duration_rounds: Some(2),
            linger_rounds: 0,
            on_cease_conditions: Vec::new(),
            evict_ids: Vec::new(),
        });
        assert!(started.is_ok());
        assert!(is_sustained_clock_active(&ledger, &actor, "detect_evil"));
        let clock_win = ledger
            .sustained_clocks
            .get(&ClockInstanceKey::new(actor.clone(), "detect_evil"))
            .and_then(TimedWindow::from_sustained_clock)
            .expect("bounded clock window");
        assert_eq!((clock_win.starts_at, clock_win.expires_at), (1, 3));

        let (lease_id, _) = ledger
            .acquire_timed_overlay(AcquireLeaseRequest {
                actor: actor.clone(),
                mechanism_id: MechanismId::new("flex"),
                overlay_kind: "feat".into(),
                concurrency: None,
                granted_choices: vec!["cleave".into()],
                duration_rounds: 2,
                action_cost: ActionEconomyCost::Move,
                daily_lock_key: None,
                evict_ids: Vec::new(),
            })
            .expect("lease acquired");
        assert!(is_overlay_lease_active(&ledger, lease_id));

        let lockout_key = LockoutKey::self_only(actor.clone(), "hex_immunity");
        let exp = record_lockout_seconds(&mut ledger, lockout_key.clone(), 12, "Hex lockout")
            .expect("lockout recorded");
        assert_eq!(exp, 12);
        assert!(is_lockout_active(&ledger, &lockout_key));
        let lockout_win = ledger
            .active_lockout(&lockout_key)
            .map(TimedWindow::from_lockout)
            .expect("active lockout window");
        assert!(lockout_win.is_active_at(6));
        assert!(!lockout_win.is_active_at(12));

        // Syncing clock to 12 seconds advances 2 rounds (round 1 -> 3), expiring all 2-round / 12s entries.
        sync_ledger_clock_from_seconds(&mut ledger, 12).expect("sync clock");
        assert_eq!(ledger.clock.round, 3);
        assert_eq!(ledger.clock.elapsed_seconds, 12);
        assert!(!is_sustained_clock_active(&ledger, &actor, "detect_evil"));
        assert!(!is_overlay_lease_active(&ledger, lease_id));
        assert!(!is_lockout_active(&ledger, &lockout_key));
    }
}
