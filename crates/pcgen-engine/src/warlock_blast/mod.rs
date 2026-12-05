//! Native unmodified CAr Eldritch Blast: one ray attack, shared SR/damage,
//! plus canonical 6-stage damage & resumable 4-hook roll `MechanismVm` integration.

mod delivery;
mod essences;
mod ongoing;
mod tactics;

pub use delivery::{
    resolve_eldritch_blast_six_stage, start_eldritch_blast_vm, warlock_blast_damage_kind,
    WarlockBlastPipelineRequest, WarlockBlastVmRequest,
};
pub use essences::apply_blast_essence_condition_to_ledger;

#[cfg(test)]
mod tests;
