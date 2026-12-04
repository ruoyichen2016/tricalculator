//! Cleric domains/faith/turning, Necromancy, Air domain turning, Favored Soul, Paladin, and Druid class play.
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

define_play_section! {
    /// Cleric domains/faith/turning, Necromancy, Air domain turning, Favored Soul, Paladin, and Druid class play.
    pub struct DivinePlay {
        pub spontaneous_domain_casting: Option<SpontaneousDomainCasting>,
        pub spontaneous_domain_changes: Vec<SpontaneousDomainChange>,
        pub cleric_faith_events: Vec<ClericFaithEvent>,
        pub cleric_war_weapon: Option<ClericWarWeapon>,
        pub cleric_war_history: Vec<ClericWarRetirement>,
        pub turning_focus_events: Vec<TurningFocusEvent>,
        pub cleric_polarity: Option<ClericPolarity>,
        pub cleric_preparation_kinds: BTreeMap<String, ClericPreparationKinds>,
        pub cleric_domain_slots_spent: BTreeMap<u32, u32>,
        pub necromancy: crate::necromancy::NecromancyState,
        pub air_spent: u32,
        pub air_commands: BTreeMap<String, u32>,
        pub air_effects: BTreeMap<String, AirEffect>,
        pub favored_soul_resistances: BTreeMap<u32, FavoredSoulResistanceChoice>,
        pub favored_soul_weapon_feats: BTreeMap<u32, FavoredSoulWeaponFeat>,
        pub favored_soul_alternative_feats: BTreeMap<u32, FavoredSoulAlternativeFeat>,
        pub favored_soul_deitys_favor: Option<String>,
        pub deity_favor_uses: BTreeMap<String, DeityFavorUse>,
        pub favored_soul_dr_choice: Option<FavoredSoulDrChoice>,
        pub favored_soul_wing_choice: Option<FavoredSoulWingChoice>,
        pub favored_soul_suppression: Option<String>,
        pub pending_smite_target: Option<String>,
        pub paladin_fall: Option<crate::tactics::PaladinFall>,
        pub paladin_courage_suppression: Option<String>,
        pub paladin_courage_suppressions: BTreeSet<String>,
        pub paladin_atonements: Vec<crate::tactics::PaladinAtonement>,
        pub thousand_faces: Option<crate::druid::ThousandFacesState>,
        pub wild_shape: Option<crate::druid::WildShapeState>,
        pub druid_prohibited_equipment_worn: bool,
        pub druid_fall: Option<crate::druid::DruidFall>,
        pub wild_shape_end_source: Option<String>,
        pub druid_atonements: Vec<crate::druid::DruidAtonement>,
        pub druid_equipment_lockout_until: Option<u64>,
        pub druid_equipment_uses: BTreeMap<String, crate::druid::DruidEquipmentUse>,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AirMode {
    TurnEarth,
    RebukeAir,
    BolsterAir,
    DispelTurning,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AirTarget {
    pub id: String,
    pub hit_dice: u32,
    pub turning_resistance: u32,
    pub distance_feet: u32,
    pub total_cover: bool,
    pub air: bool,
    pub earth: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AirRequest {
    pub mode: AirMode,
    pub roll: u32,
    pub damage_die_1: u32,
    pub damage_die_2: u32,
    pub targets: Vec<AirTarget>,
    pub original_turning_check: Option<i32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AirEffect {
    pub outcome: String,
    pub rounds: u32,
    pub effective_hit_dice: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DeityFavorDurationRuling {
    pub selected: String,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DeityFavorUse {
    #[serde(default)]
    pub equal_duration_ruling: Option<DeityFavorDurationRuling>,
    pub targets: std::collections::BTreeSet<String>,
    pub seconds: u64,
    pub spell_level: u32,
    pub actual_class_level: u32,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FavoredSoulAlternativeFeat {
    pub acquisition: crate::tactics::ClassFeatAcquisition,
    pub original_feat: String,
    pub weapon: String,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FavoredSoulWeaponFeat {
    pub feat_id: String,
    pub feat_name: String,
    pub weapon: String,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FavoredSoulWingChoice {
    pub appearance: String,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FavoredSoulDrChoice {
    pub bypass: String,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FavoredSoulResistanceChoice {
    pub energy: crate::magic::Energy,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpontaneousDomainCasting {
    pub domain: String,
    pub source: String,
    pub selected_at: u64,
    #[serde(default)]
    pub original_cure: Option<bool>,
    #[serde(default)]
    pub polarity_source: Option<String>,
    #[serde(default)]
    pub context: Option<SpontaneousDomainContext>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClericPreparationKinds {
    pub spell: String,
    pub level: u32,
    pub copies: u32,
    pub ordinary: u32,
    pub domain: u32,
    pub source: String,
    pub seconds: u64,
    #[serde(default)]
    pub ordinary_spent: u32,
    #[serde(default)]
    pub domain_spent: u32,
    #[serde(default)]
    pub spending_history: Vec<ClericPreparationSpending>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClericPreparationSpending {
    pub seconds: u64,
    pub ordinary: u32,
    pub domain: u32,
    pub aggregate: u32,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpontaneousDomainContext {
    pub alignment: String,
    pub deity: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpontaneousDomainChange {
    pub previous: SpontaneousDomainCasting,
    pub replacement: String,
    pub reason: String,
    pub source: String,
    pub seconds: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClericFaithEvent {
    pub restored: bool,
    pub seconds: u64,
    pub deity: Option<String>,
    pub alignment: String,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClericWarWeapon {
    pub deity: String,
    pub weapon: String,
    pub focus_feat: String,
    pub martial_feat: Option<String>,
    pub source: String,
    pub seconds: u64,
    #[serde(default)]
    pub deity_alignment: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClericWarRetirement {
    pub grant: ClericWarWeapon,
    pub seconds: u64,
    pub reason: String,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TurningFocusEvent {
    pub symbol: String,
    pub presented: bool,
    pub seconds: u64,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClericPolarity {
    pub cure: bool,
    pub alignment: String,
    pub deity: Option<String>,
    pub seconds: u64,
    pub source: String,
}
