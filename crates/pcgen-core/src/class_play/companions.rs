//! Familiars, Hexblade Dark Companion, Druid/Ranger Animal Companion, and Paladin Special Mount.
use super::{EncounterPlane, SceneActor};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

define_play_section! {
    /// Familiars, Hexblade Dark Companion, Druid/Ranger Animal Companion, and Paladin Special Mount.
    pub struct CompanionsPlay {
        pub familiar_growth_bindings: BTreeMap<String, crate::hexblade::FamiliarGrowthBinding>,
        pub familiar_finesse_facts: BTreeMap<String, crate::hexblade::FamiliarFinesseFact>,
        pub familiar_touch_contacts: BTreeMap<String, crate::hexblade::FamiliarTouchContact>,
        pub familiar_touch_actions: BTreeMap<String, crate::hexblade::FamiliarTouchAction>,
        pub familiar_touch_designation: Option<crate::hexblade::FamiliarTouchDesignation>,
        pub familiar_master_levels: BTreeMap<String, crate::hexblade::FamiliarMasterLevel>,
        pub familiar_base_save_bindings: BTreeMap<String, crate::hexblade::FamiliarBaseSaveBinding>,
        pub familiar_master_base_saves: BTreeMap<String, crate::hexblade::FamiliarMasterBaseSaves>,
        pub hexblade_familiar_binding: Option<crate::hexblade::HexbladeFamiliarBinding>,
        pub ordinary_familiar_health: BTreeMap<String, crate::hexblade::OrdinaryFamiliarHealth>,
        pub augment_familiar_sessions: BTreeMap<String, crate::hexblade::AugmentFamiliarSession>,
        pub familiar_resistance_baselines: BTreeMap<String, crate::hexblade::FamiliarResistanceBaseline>,
        pub familiar_enhancement_baselines: BTreeMap<String, crate::hexblade::FamiliarEnhancementBaseline>,
        pub dark_companion: Option<DarkCompanion>,
        pub companion_shared_spells: BTreeMap<String, crate::druid::CompanionSharedSpell>,
        pub companion_shared_end_reasons: BTreeMap<String, String>,
        pub companion_ceremony: Option<crate::druid::CompanionCeremony>,
        /// Released/deceased companion records remain historical and inactive.
        pub animal_companion_retired: bool,
        pub paladin_mount: Option<PaladinMount>,
        pub paladin_mount_deaths: Vec<PaladinMountDeath>,
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PaladinMount {
    pub actor_id: String,
    pub source: String,
    pub gear: Vec<String>,
    pub absent_actor: Option<SceneActor>,
    pub called_until: Option<u64>,
    #[serde(default)]
    pub save_facts: Option<PaladinMountSaveFacts>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PaladinMountSaveFacts {
    pub source: String,
    /// Fortitude, Reflex, Will; base bonuses only, without ability modifiers.
    pub own_base: [i32; 3],
    /// Base components already present in entered scene saving-throw totals.
    pub included_base: [i32; 3],
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PaladinMountDeath {
    pub actor_id: String,
    pub seconds: u64,
    pub paladin_level: u32,
    pub source: String,
    pub dropped_gear: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DarkCompanion {
    pub selection_source: String,
    pub ritual: Option<DarkCompanionRitual>,
    pub position: Option<[i32; 2]>,
    pub plane: EncounterPlane,
    pub suppressed: Option<String>,
    pub dispelled_until: Option<u64>,
    #[serde(default)]
    pub events: Vec<DarkCompanionEvent>,
    #[serde(default)]
    pub pending_recall: Option<String>,
    #[serde(default)]
    pub prior_rituals: Vec<DarkCompanionRitual>,
    #[serde(default)]
    pub movements: Vec<DarkCompanionMove>,
    #[serde(default)]
    pub suppression_causes: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DarkCompanionRitual {
    pub started: u64,
    pub ready: u64,
    pub payment_source: String,
    pub completed: bool,
    pub interrupted: Option<String>,
    #[serde(default)]
    pub interrupted_at: Option<u64>,
    #[serde(default)]
    pub completed_at: Option<u64>,
    #[serde(default)]
    pub completion_source: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DarkCompanionEvent {
    pub seconds: u64,
    pub kind: String,
    pub source: String,
    pub position: Option<[i32; 2]>,
    pub spell_level: u32,
    pub reforms_at: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DarkCompanionMove {
    pub turn: u64,
    pub seconds: u64,
    pub from: [i32; 2],
    pub to: [i32; 2],
    pub mode: String,
    pub speed: u32,
    pub path_feet: u32,
    pub source: String,
}
