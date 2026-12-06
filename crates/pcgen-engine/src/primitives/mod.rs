//! Shared `EngineResult`-native rule primitives and thin v8 `EncounterLedger`
//! adapters for timed effect lifecycles, SLA/supernatural activation pipelines,
//! and daily-use / touch-healing pools.

use crate::EngineError;
use pcgen_core::encounter_ledger::LedgerError;

pub mod pool;
pub mod sla;
pub mod timed;

/// Canonical mapping from v8 [`LedgerError`] to typed [`EngineError`].
///
/// Shared across `primitives`, `mechanism_vm`, `divine`, `spirit`, and other
/// ledger-backed engine subsystems so every ledger violation classifies
/// identically.
pub fn ledger_error_to_engine_error(err: LedgerError) -> EngineError {
    match err {
        LedgerError::Overflow(msg) => EngineError::overflow(msg),
        LedgerError::InvalidEvictionTarget { .. } => EngineError::invalid_input(err.to_string()),
        LedgerError::InsufficientPool { .. }
        | LedgerError::ConcurrencyEvictionRequired { .. }
        | LedgerError::LockedOut { .. }
        | LedgerError::DailyChoiceLocked { .. }
        | LedgerError::ConsentOverrideDisallowed { .. }
        | LedgerError::MarkNotFound { .. }
        | LedgerError::MarkTargetCapExceeded { .. } => EngineError::rule_failure(err.to_string()),
    }
}
