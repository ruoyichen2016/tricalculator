//! Native unmodified CAr Eldritch Blast: one ray attack, shared SR/damage,
//! plus canonical 6-stage damage & resumable 4-hook roll `MechanismVm` integration.

mod delivery;
mod essences;
pub mod ledger;
mod ongoing;
mod tactics;

pub use delivery::{
    resolve_eldritch_blast_six_stage, start_eldritch_blast_vm, warlock_blast_damage_kind,
    WarlockBlastPipelineRequest, WarlockBlastVmRequest,
};
pub use essences::apply_blast_essence_condition_to_ledger;
pub(crate) use ledger::{
    cease_warlock_invocation_in_ledger, invocation_slug, sync_warlock_blast_to_ledger,
    WarlockBlastLedgerOutcome, WARLOCK_RESILIENCE_POOL_ID,
};

#[cfg(test)]
mod tests;
