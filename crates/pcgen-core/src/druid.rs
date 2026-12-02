//! Native Wild Shape facts, independent of imported rule syntax.
use serde::{Deserialize, Serialize};
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DruidEquipmentKind {
    Armor,
    Shield,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DruidEquipmentMaterial {
    Metal,
    Wood,
    OtherNonmetal,
}
/// Actual worn armor/carried shield evidence, not mere inventory ownership.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DruidEquipmentUse {
    pub source: String,
    pub kind: DruidEquipmentKind,
    pub material: DruidEquipmentMaterial,
    pub in_use: bool,
}
impl DruidEquipmentUse {
    pub fn prohibited(&self) -> bool {
        self.in_use
            && match self.kind {
                DruidEquipmentKind::Armor => self.material == DruidEquipmentMaterial::Metal,
                DruidEquipmentKind::Shield => self.material != DruidEquipmentMaterial::Wood,
            }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CompanionSpellMode {
    ShareSelf,
    PersonalInstead,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CompanionSharedSpell {
    #[serde(default)]
    pub familiar: bool,
    pub companion: String,
    pub master_casting: String,
    pub range_limited: bool,
    pub ended: bool,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AnimalCompanionSelection {
    #[serde(default)]
    pub base_profile: Option<CompanionBaseProfile>,
    #[serde(default)]
    pub bonus_tricks: Vec<CompanionTrick>,
    #[serde(default)]
    pub actor_id: Option<String>,
    pub species: String,
    pub race_id: Option<String>,
    pub aquatic_campaign: bool,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CompanionBaseProfile {
    #[serde(default)]
    pub armor_class: Option<i32>,
    #[serde(default)]
    pub touch_armor_class: Option<i32>,
    #[serde(default)]
    pub base_feats: Vec<String>,
    #[serde(default)]
    pub feat_acquisitions: std::collections::BTreeMap<u32, CompanionFeatChoice>,
    #[serde(default)]
    pub class_skills: Vec<String>,
    /// Half-rank units preserve cross-class ranks exactly.
    #[serde(default)]
    pub base_skill_ranks_half: std::collections::BTreeMap<String, u32>,
    /// Creature HD -> skill points spent, keyed by canonical skill name.
    #[serde(default)]
    pub skill_allocations: std::collections::BTreeMap<u32, std::collections::BTreeMap<String, u32>>,
    /// Total creature HD at acquisition -> permanently chosen ability.
    #[serde(default)]
    pub ability_increases: std::collections::BTreeMap<u32, CompanionAbility>,
    pub source: String,
    pub hit_dice: u32,
    pub hit_points: i64,
    pub scores: std::collections::BTreeMap<String, i32>,
    pub base_attack_bonus: i32,
    pub fortitude: i32,
    pub reflex: i32,
    pub will: i32,
    pub natural_armor: u32,
    pub bonus_hit_die_rolls: Vec<u32>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CompanionFeatChoice {
    pub feat_id: String,
    pub context: CompanionFeatContext,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CompanionFeatContext {
    pub hit_dice: u32,
    pub scores: std::collections::BTreeMap<String, i32>,
    pub base_attack_bonus: i32,
    pub skill_ranks_half: std::collections::BTreeMap<String, u32>,
    pub held_feats: Vec<String>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum CompanionAbility {
    Str,
    Dex,
    Con,
    Int,
    Wis,
    Cha,
}
impl CompanionAbility {
    pub fn key(self) -> &'static str {
        match self {
            Self::Str => "STR",
            Self::Dex => "DEX",
            Self::Con => "CON",
            Self::Int => "INT",
            Self::Wis => "WIS",
            Self::Cha => "CHA",
        }
    }
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AnimalCompanionStatistics {
    pub armor_class: Option<i32>,
    pub touch_armor_class: Option<i32>,
    pub skill_ranks_half: std::collections::BTreeMap<String, u32>,
    pub unallocated_skill_points: u32,
    pub total_hit_dice: u32,
    pub hit_points: i64,
    pub scores: std::collections::BTreeMap<String, i32>,
    pub base_attack_bonus: i32,
    pub fortitude: i32,
    pub reflex: i32,
    pub will: i32,
    pub natural_armor: u32,
    pub additional_skill_points: u32,
    pub additional_feat_slots: u32,
    pub unassigned_feat_slots: u32,
    pub unassigned_ability_increases: u32,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CompanionTrick {
    Attack,
    AttackAllCreatures,
    Come,
    Defend,
    Down,
    Fetch,
    Guard,
    Heel,
    Perform,
    Seek,
    Stay,
    Track,
    Work,
}
pub const COMPANION_TRICKS: &[(&str, &str)] = &[
    ("attack", "Attack"),
    (
        "attack_all_creatures",
        "Attack all creatures (requires Attack)",
    ),
    ("come", "Come"),
    ("defend", "Defend"),
    ("down", "Down"),
    ("fetch", "Fetch"),
    ("guard", "Guard"),
    ("heel", "Heel"),
    ("perform", "Perform"),
    ("seek", "Seek"),
    ("stay", "Stay"),
    ("track", "Track"),
    ("work", "Work"),
];
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CompanionCeremony {
    pub selection: AnimalCompanionSelection,
    pub started: u64,
    pub completes_at: u64,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AnimalCompanionGrowth {
    #[serde(default)]
    pub natural_bond_bonus: u32,
    pub master_level: u32,
    pub effective_level: u32,
    pub level_adjustment: u32,
    pub bonus_hit_dice: u32,
    pub natural_armor_bonus: u32,
    pub strength_dexterity_bonus: u32,
    pub bonus_tricks: u32,
    pub evasion: bool,
    pub devotion: bool,
    pub multiattack: bool,
    pub improved_evasion: bool,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ThousandFacesAppearance {
    pub description: String,
    pub height_change_inches: i32,
    pub same_body_type: bool,
    pub used_as_disguise: bool,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ThousandFacesState {
    pub appearance: ThousandFacesAppearance,
    pub expires: u64,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ShapeSize {
    Tiny,
    Small,
    Medium,
    Large,
    Huge,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ShapeKind {
    Animal,
    Plant,
    AirElemental,
    EarthElemental,
    FireElemental,
    WaterElemental,
}
impl ShapeKind {
    pub fn elemental(self) -> bool {
        !matches!(self, Self::Animal | Self::Plant)
    }
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WildShapeForm {
    #[serde(default)]
    pub natural_attacks: Vec<ShapeNaturalAttack>,
    #[serde(default)]
    pub movement: Option<ShapeMovement>,
    #[serde(default)]
    pub anatomy: Option<ShapeAnatomy>,
    #[serde(default)]
    pub physical: Option<ShapePhysicalScores>,
    pub name: String,
    /// Book/page or stable source URL for the selected creature profile.
    pub source: String,
    pub kind: ShapeKind,
    pub size: ShapeSize,
    pub hit_dice: u32,
    pub familiar: bool,
    pub templated: bool,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShapeNaturalAttack {
    pub name: String,
    pub count: u32,
    pub primary: bool,
    pub dice_count: u32,
    pub die_sides: u32,
    pub critical_range: u32,
    pub critical_multiplier: u32,
    pub damage_types: Vec<crate::combat::WeaponTrait>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShapeStrike {
    pub attack_index: usize,
    pub strike: crate::tactics::MeleeStrike,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ShapeMovementMode {
    Walk,
    Fly,
    Swim,
    Climb,
    Burrow,
}
impl ShapeMovementMode {
    pub fn key(self) -> &'static str {
        match self {
            Self::Walk => "walk",
            Self::Fly => "fly",
            Self::Swim => "swim",
            Self::Climb => "climb",
            Self::Burrow => "burrow",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FlightManeuverability {
    Clumsy,
    Poor,
    Average,
    Good,
    Perfect,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShapeMovement {
    /// Feet per move action; an explicit zero walk rate supports immobile forms.
    pub speeds: std::collections::BTreeMap<ShapeMovementMode, u32>,
    pub flight_maneuverability: Option<FlightManeuverability>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShapeAnatomy {
    #[serde(default)]
    pub aquatic: bool,
    #[serde(default)]
    pub intelligible_speech: bool,
    #[serde(default)]
    pub humanlike_hands: bool,
    #[serde(default)]
    pub can_use_trigger_items: bool,
    pub natural_armor: u32,
    pub reach_feet: u32,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShapePhysicalScores {
    pub strength: i32,
    pub dexterity: i32,
    pub constitution: i32,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WildShapeState {
    #[serde(default)]
    pub added_aquatic: bool,
    /// Equipment carried or worn at the moment of changing form.
    #[serde(default)]
    pub melded_equipment: Vec<String>,
    #[serde(default)]
    pub natural_geometry: Option<NaturalGeometry>,
    pub form: WildShapeForm,
    pub started: u64,
    pub expires: u64,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NaturalGeometry {
    pub space: u32,
    pub reach_feet: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DruidFallReason {
    AbandonedNature,
    ProhibitedAlignment,
    TaughtDruidic,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DruidFall {
    pub reason: DruidFallReason,
    pub source_note: String,
    pub recorded_at: u64,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DruidAtonement {
    pub fall: DruidFall,
    pub resolution_note: String,
    pub recorded_at: u64,
}
