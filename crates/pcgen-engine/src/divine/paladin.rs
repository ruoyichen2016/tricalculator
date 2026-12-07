//! Core Paladin class actions using persistent daily/weekly resources.

pub(crate) use pcgen_engine_core::play_queries::paladin::{
    active, divine_grace_bonus, standing_allows,
};

#[path = "paladin_parts/fall_disease.rs"]
mod fall_disease;
#[path = "paladin_parts/lay_on_hands_smite.rs"]
mod lay_on_hands_smite;
#[path = "paladin_parts/mount_courage.rs"]
mod mount_courage;
#[path = "paladin_parts/types_specs.rs"]
mod types_specs;

#[cfg(test)]
#[path = "paladin_parts/tests.rs"]
mod tests;

pub(crate) use mount_courage::{capture_mount_death, mount_death_penalty, refresh_mount};
pub(crate) use types_specs::{
    courage_ally_bonus, divine_grace_save_delta, fear_immune, mount_present, mount_spell_resistance,
};
pub use types_specs::{
    dnd35_lay_on_hands_spec, extra_lay_on_hands_count, pf1_lay_on_hands_spec,
    pf1_mercy_mechanism_spec, pf1_mercy_rider, standard_pf1_mercy_riders, PaladinLayOnHandsRequest,
    PaladinRemoveDiseaseRequest, Pf1LayOnHandsOutcome, Pf1LayOnHandsProfile, Pf1LayOnHandsRequest,
    Pf1MercySuppressionMask, PF1_LAY_ON_HANDS_HOOK_TAG, PF1_LAY_ON_HANDS_POOL_ID,
};
