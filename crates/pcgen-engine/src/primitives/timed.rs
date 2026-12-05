//! Shared timed-effect lifecycle, cooldown/elapsed windows, map expiry pruning,
//! and D&D 3.5e caster-level dispel resolution.

use crate::{EngineError, EngineResult};
use std::collections::BTreeMap;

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
        let expires_at = starts_at
            .checked_add(duration_seconds)
            .ok_or_else(|| EngineError::overflow(overflow_context))?;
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

    /// Returns `true` when `now` falls in `[starts_at, expires_at)` and the
    /// window is neither ended nor suppressed.
    pub fn is_active_at(&self, now: u64) -> bool {
        now >= self.starts_at && is_active_at(self.expires_at, now, self.ended, self.suppressed)
    }

    /// Remaining active seconds at `now`, returning `0` if ended, before start,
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

/// Removes all map entries whose expiration timestamp is at or before `now`.
/// Returns the number of pruned entries.
pub fn prune_expired_map<K, V, F>(map: &mut BTreeMap<K, V>, now: u64, expires_of: F) -> usize
where
    K: Ord,
    F: Fn(&V) -> u64,
{
    let before = map.len();
    map.retain(|_, value| expires_of(value) > now);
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

/// Resolves a D&D 3.5e caster-level dispel check:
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
        .filter(|roll| (1..=20).contains(roll))
        .ok_or_else(|| EngineError::invalid_input("Supply a dispel check d20 from 1 to 20"))?;
    let effective_bonus = request.dispeller_caster_level.min(request.max_bonus);
    let total = i64::from(die)
        .checked_add(i64::from(effective_bonus))
        .ok_or_else(|| EngineError::overflow("Dispel check total overflow"))?;
    Ok(DispelOutcome {
        automatic_own_effect: false,
        die: Some(die),
        effective_bonus,
        total: Some(total),
        dc,
        dispelled: total >= dc,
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
}
