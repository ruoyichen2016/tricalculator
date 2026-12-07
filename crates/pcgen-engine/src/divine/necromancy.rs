//! RAW afflictions and rebuking share the encounter ledger and atomic commit path.

/// Origin matters for Purity of Body and inherited ordinary-disease cures.
pub use pcgen_core::necromancy::DiseaseOrigin;
pub use pcgen_engine_core::play_queries::necromancy::negative_levels;

#[path = "ledger.rs"]
pub mod ledger;

#[path = "necromancy_parts/afflictions.rs"]
mod afflictions;
#[path = "necromancy_parts/channel_energy.rs"]
mod channel_energy;
#[path = "necromancy_parts/helpers.rs"]
mod helpers;
#[path = "necromancy_parts/negative_levels.rs"]
mod negative_levels_ops;
#[path = "necromancy_parts/timed_drain.rs"]
mod timed_drain;
#[path = "necromancy_parts/turning.rs"]
mod turning;
#[path = "necromancy_parts/undead_spells.rs"]
mod undead_spells;

#[cfg(test)]
#[path = "necromancy_parts/tests.rs"]
mod tests;

pub use channel_energy::{
    dnd35_turning_mechanism_spec, pf1_channel_energy_spec, ChannelEnergyOutcome,
    ChannelEnergyProfile, ChannelEnergyRequest, ChannelEnergyTarget, ChannelIntent,
    ChannelPolarity, ChannelTargetDisposition, ChannelTargetOutcome, CHANNEL_ENERGY_HOOK_TAG,
    CHANNEL_ENERGY_POOL_ID, CHANNEL_ENERGY_RADIUS_FEET, TURN_UNDEAD_POOL_ID,
};
pub use helpers::NegativeLevelResolution;
pub(crate) use helpers::{
    ability_delta, require_actor, require_turning_action, save_delta, score, score_for_character,
    touch_riders,
};
pub(crate) use timed_drain::{
    apply_timed_negative_levels, expire_timed_negative_levels, recover_timed_level_unconscious,
    restore_negative_levels, TimedNegativeLevels,
};
