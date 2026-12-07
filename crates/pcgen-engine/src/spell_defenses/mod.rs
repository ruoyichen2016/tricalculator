//! Atomic per-event spell defenses and encounter HP; casting variables are frozen.

mod damage;
mod delivery;
pub mod ledger;
mod profiles;
pub mod recording;
mod resistance;
mod saving;

pub use ledger::{
    active_energy_absorption_pools, consume_energy_absorption_pool, end_spell_ward_in_ledger,
    energy_absorb_pool_id, is_spell_ward_active_in_ledger, record_spell_ward_in_ledger,
    register_energy_absorption_pool, spell_ward_clock_id, sync_spell_defenses_to_ledger,
    SpellDamagePipelineOutcome, SpellWardKind, ENERGY_ABSORB_POOL_PREFIX, SPELL_WARD_CLOCK_PREFIX,
};

#[cfg(test)]
mod tests;
