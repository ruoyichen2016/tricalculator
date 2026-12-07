//! 8-Table `EncounterLedger` runtime state for deterministic tabletop encounters.
//!
//! Tables:
//! 1. `clock` — turn/round clock + monotonic [`LeaseId`] allocator
//! 2. `pools` — bounded resource pools keyed by `(ActorId, PoolId)`
//! 3. `sustained_clocks` (+ `concurrency_caps`) — sustained toggles, linger rounds, weighted concurrency
//! 4. `relational_marks` — directed marks keyed strictly by `(Source, Kind, Target)`
//! 5. `timed_overlays` (+ `daily_choice_locks`) — dynamic leases keyed by monotonic `LeaseId(u64)`
//! 6. `aura_consents` (+ `active_auras`) — per-recipient consent (`AcceptExternal | UseOwnRageStats | Decline`)
//! 7. `cooldown_lockouts` — target-scoped or self cooldowns (e.g. Witch Hex 24h immunity)
//! 8. `conditions` — active conditions, non-destructive suppression masks, and HP buffers

#[path = "encounter_ledger/clocks_marks.rs"]
mod clocks_marks;
#[path = "encounter_ledger/conditions_time.rs"]
mod conditions_time;
#[path = "encounter_ledger/overlays_auras.rs"]
mod overlays_auras;
#[path = "encounter_ledger/pools.rs"]
mod pools;
#[path = "encounter_ledger/types.rs"]
mod types;

#[cfg(test)]
#[path = "encounter_ledger/tests.rs"]
mod tests;

pub use types::{
    AcquireLeaseRequest, ActiveAuraState, ActiveCondition, ActorConditionState, ApplyMarkRequest,
    AuraConsentKey, ClockInstanceKey, ConcurrencyCapKey, ConcurrencyOccupant,
    ConditionSuppressionMask, CooldownLockout, DailyChoiceLockKey, EncounterClock, EncounterLedger,
    LedgerError, LockoutKey, PoolKey, PoolState, RelationalMarkKey, RelationalMarkState,
    StartClockRequest, SustainedClockState, TempHpEntry, TimedOverlayLease, SECONDS_PER_HOUR,
    SECONDS_PER_ROUND,
};
