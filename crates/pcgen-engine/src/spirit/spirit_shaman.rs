//! CD p.17: spirit eligibility is not synonymous with incorporeality or plane.

#[path = "ledger.rs"]
pub mod ledger;

#[path = "spirit_shaman_parts/blessing.rs"]
mod blessing;
#[path = "spirit_shaman_parts/chastise.rs"]
mod chastise;
#[path = "spirit_shaman_parts/helpers.rs"]
mod helpers;
#[path = "spirit_shaman_parts/meditation_retrieval.rs"]
mod meditation_retrieval;
#[path = "spirit_shaman_parts/possession_exorcise.rs"]
mod possession_exorcise;
#[path = "spirit_shaman_parts/recall_spirit.rs"]
mod recall_spirit;

pub(crate) use helpers::{
    capture_damage_death, capture_native_death, ghost_touch_weapon,
    incorporeal_damage_ignore_active, interrupt_blessing_rite, interrupt_meditation,
    refresh_blessing_rite, refresh_meditation, retrieved_cast, spirit_sla_caster_level, weakened,
    weakening_removes_reduction,
};
pub use helpers::{
    ChastiseSpiritsRequest, ExorciseSpiritRequest, ExternalSpiritDispel, GhostWarriorTouchRequest,
    RecallSpiritRequest, SpiritEvidenceKind,
};
