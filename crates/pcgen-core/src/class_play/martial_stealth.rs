//! Monk martial arts, Rogue/Scout/Tracking stealth state, ambush feats, and Spellthief precision strikes.
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

define_play_section! {
    /// Monk martial arts, Rogue/Scout/Tracking stealth state, ambush feats, and Spellthief precision strikes.
    pub struct MartialStealthPlay {
        pub stunning_fist_stuns: Vec<StunningFistStun>,
        pub stunned_held_drops: Vec<StunnedHeldDrop>,
        pub stunning_fist_used_turn: Option<u64>,
        pub devoted_inquisitor_dazes: Vec<DevotedInquisitorDaze>,
        pub monk_ki_strike_suppressions: BTreeSet<String>,
        pub monk_diamond_body_suppressions: BTreeSet<String>,
        pub ascetic_mage_empowerment: Option<AsceticMageEmpowerment>,
        pub empty_body: Option<EmptyBodyState>,
        /// Dimension Door action lock in the encounter's six-second turn model.
        pub dimension_door_actions_until: Option<u64>,
        /// Actual own-turn identity takes precedence over legacy elapsed seconds.
        pub dimension_door_action_turn: Option<u64>,
        pub pending_quivering_palm: Option<String>,
        /// Victim -> absolute expiration; multiple weekly uses may overlap.
        pub quivering_palms: BTreeMap<String, u64>,
        pub traps: BTreeMap<String, crate::rogue::TrapRecord>,
        pub trap_weapon_attacks: BTreeMap<String, crate::rogue::TrapWeaponAttack>,
        pub slippery_mind: BTreeMap<String, crate::rogue::SlipperyMindRetry>,
        pub woodland_stride_moves: BTreeMap<String, crate::tracking::WoodlandStrideMove>,
        pub tracking_attempts: BTreeMap<String, Vec<crate::tracking::TrackingAttempt>>,
        pub scout_battle_save_baseline: Option<ScoutBattleSaveBaseline>,
        pub throws_rounds: Vec<crate::ambush::ThrowsRound>,
        pub shuriken_stocks: BTreeMap<String, crate::ambush::ShurikenStock>,
        pub burning_link_connections: Vec<crate::ambush::BurningLinkConnection>,
        pub burning_link_attack: Option<crate::ambush::BurningLinkAttack>,
        pub burning_link_outcomes: Vec<crate::ambush::BurningLinkOutcome>,
        pub lacerate_hands: BTreeMap<String, crate::painful_strike::LacerateHands>,
        pub lacerate_attack: Option<crate::painful_strike::LacerateAttack>,
        pub lacerate_outcomes: Vec<crate::painful_strike::LacerateOutcome>,
        pub painful_strike_attack: Option<crate::painful_strike::PainfulStrikeAttack>,
        pub painful_strike_targets: BTreeMap<String, crate::painful_strike::PainfulStrikeTarget>,
        pub painful_strike_effects: Vec<crate::painful_strike::PainfulStrikeEffect>,
        pub hinder_attack: Option<crate::ambush_hinder::HinderAttack>,
        pub hinder_effects: Vec<crate::ambush_hinder::HinderEffect>,
        pub hinder_land_profiles: BTreeMap<String, crate::ambush_hinder::HinderLandProfile>,
        pub hinder_moves: BTreeMap<String, crate::ambush_hinder::HinderMove>,
        pub dazzling_strike_attack: Option<crate::sensory_ambush::DazzlingStrikeAttack>,
        pub ring_the_ear_attack: Option<crate::sensory_ambush::RingTheEarAttack>,
        pub sensory_ambush_effects: Vec<crate::sensory_ambush::SensoryAmbushEffect>,
        pub weaken_heart_attack: Option<crate::weaken_heart::WeakenHeartAttack>,
        pub weaken_heart_effects: Vec<crate::weaken_heart::WeakenHeartEffect>,
        pub weaken_heart_attempts: Vec<crate::weaken_heart::WeakenHeartAttempt>,
        pub weaken_heart_checks: Vec<crate::weaken_heart::WeakenHeartCheck>,
        pub eldritch_erosion_attack: Option<crate::ambush::EldritchErosionAttack>,
        pub eldritch_erosion_effects: BTreeMap<String, crate::ambush::EldritchErosionEffect>,
        pub hamper_magic_attack: Option<crate::spelltheft::HamperMagicAttack>,
        pub hampered_magic: BTreeMap<String, crate::spelltheft::HamperMagicEffect>,
        pub cursed_blow_opportunity: Option<crate::spelltheft::CursedBlowOpportunity>,
        pub cursed_blow_effects: Vec<crate::spelltheft::CursedBlowEffect>,
        pub spellskill: Option<crate::spelltheft::SpellskillEffect>,
    }
    skipped {
        /// Derived query context only; never persisted as an entered save component.
        pub scout_battle_save_adjustment: i32,
        /// Highest current competence contribution in a bound Scout save query.
        pub scout_battle_competence: Option<i32>,
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StunnedHeldDrop {
    pub target: String,
    pub seconds: u64,
    pub items: BTreeMap<String, String>,
    pub unresolved_hands: bool,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StunningFistStun {
    pub target: String,
    pub applied_turn: u64,
    pub ends_on_turn: u64,
    pub started: u64,
    pub ended: Option<u64>,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DevotedInquisitorDaze {
    pub target: String,
    pub applied_turn: u64,
    pub ends_on_turn: u64,
    pub started: u64,
    pub ended: Option<u64>,
    pub dc: i64,
    pub die: u32,
    pub save_bonus: i32,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EmptyBodyState {
    pub started: u64,
    pub expires: u64,
    pub reserved_rounds: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScoutBattleSaveBaseline {
    pub entered_fortitude: i32,
    pub included_battle_fortitude: i32,
    pub other_competence: i32,
    pub seconds: u64,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AsceticMageEmpowerment {
    pub bonus: u32,
    pub expires: u64,
    pub ends_at_turn: u64,
}
