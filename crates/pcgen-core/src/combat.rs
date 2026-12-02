//! Typed damage, weapon facts and persistent spell effects shared by all encounter actions.
use crate::magic::Energy;
use serde::{Deserialize, Serialize};
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AttackWardKind {
    EntropicShield,
    AuraOfUnluck,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExternalAttackWard {
    pub id: String,
    pub target: String,
    pub kind: AttackWardKind,
    pub started: u64,
    pub expires: u64,
    pub ended: Option<u64>,
    pub source: String,
}
/// Actual damage reaching the common HP/nonlethal concentration boundary.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NativeDamageEvent {
    #[serde(default)]
    pub wound: Option<NativeWound>,
    pub target: String,
    pub seconds: u64,
    pub damage: i64,
    pub continuous: bool,
    pub source: String,
    pub source_hit: Option<String>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NativeWound {
    pub hit_point_loss: i64,
    pub target_body: crate::class_play::TargetBody,
    pub self_position: [i32; 2],
    pub target_position: [i32; 2],
    pub distance_to_self: u32,
    pub self_plane: crate::class_play::EncounterPlane,
    pub target_plane: crate::class_play::EncounterPlane,
}
use std::collections::BTreeMap;
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MagicMissileAllocation {
    /// One target per missile; the first missile carries any frozen Edge bonus.
    pub targets: Vec<String>,
    pub shielded_targets: std::collections::BTreeSet<String>,
    /// Explicit paths from an external caster, never from self's viewpoint.
    #[serde(default)]
    pub source_paths: BTreeMap<String, crate::class_play::TargetPath>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConfusionApproach {
    pub x: i32,
    pub y: i32,
    pub path_feet: u32,
    pub weapon_attack_impossible: bool,
    pub move_available: bool,
    pub clear_land_path: bool,
    pub opportunities_resolved: bool,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConfusionFlight {
    pub x: i32,
    pub y: i32,
    pub full_round_available: bool,
    pub clear_visible_land_path: bool,
    pub maximum_escape_route: bool,
    pub endurance_resolved: bool,
    pub opportunities_resolved: bool,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "energy", rename_all = "snake_case")]
pub enum DamageKind {
    Energy(Energy),
    Untyped,
    NegativeEnergy,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum TouchImpact {
    Flare { sightless: bool, source: String },
    Heal,
    AugmentFamiliar,
    PhantomThreat { seconds: String },
    RemoveCurse,
    Shield,
    Enervation { critical_multiplier: u32 },
    RayStrengthPenalty { seconds: String },
    Vampiric { temporary_seconds: u32 },
    Chill { strength_damage: u32 },
    Fatigue { seconds: String },
    Idiocy { seconds: String },
    Ghoul { radius_feet: u32 },
    Dispel { maximum_bonus: u32 },
    Teleport { feet: String },
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WeaponTrait {
    Bludgeoning,
    Piercing,
    Slashing,
    Magic,
    Epic,
    Silver,
    ColdIron,
    Adamantine,
    Good,
    Evil,
    Lawful,
    Chaotic,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PhysicalReduction {
    pub amount: u32,
    /// Alternatives (OR), each containing requirements (AND). Empty = never bypassed.
    pub bypass: Vec<Vec<WeaponTrait>>,
}
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WeaponMaterial {
    #[default]
    Ordinary,
    Silver,
    ColdIron,
    Adamantine,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WeaponSetup {
    pub equipment: String,
    pub enhancement: u32,
    pub material: WeaponMaterial,
    pub masterwork: bool,
    pub two_handed: bool,
    pub alignments: Vec<WeaponTrait>,
}
/// Per-attack ranged facts, kept separate from melee-only declarations.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RangedWeaponTerms {
    #[serde(default)]
    pub sudden_strike_cost: u32,
    pub range_increment: u32,
    pub maximum_increments: u32,
    pub target_in_melee: bool,
    pub cover_bonus: u32,
    pub visual_concealment: u32,
    pub nonvisual_concealment: u32,
    pub concealment_die: Option<u32>,
    pub incorporeal_die: Option<u32>,
}
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CombatState {
    pub immunities: BTreeMap<String, Vec<crate::class_play::BodyImmunity>>,
    pub weapon: Option<WeaponSetup>,
    pub reductions: BTreeMap<String, Vec<PhysicalReduction>>,
    pub effects: BTreeMap<String, ActiveSpell>,
    pub temporary: BTreeMap<String, BTreeMap<String, TemporaryHP>>,
    #[serde(default)]
    pub spell_temporary_grants: BTreeMap<String, BTreeMap<String, SpellTemporaryGrant>>,
    pub stench: BTreeMap<String, StenchAura>,
    pub exposures: BTreeMap<String, StenchExposure>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpellTemporaryGrant {
    pub pool: String,
    pub amount: i64,
    pub expires: u64,
    pub seconds: u64,
    pub prior_remaining: i64,
    pub resulting_remaining: i64,
    pub resulting_expires: u64,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TemporaryHP {
    pub remaining: i64,
    pub expires: u64,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SpellCondition {
    AugmentFamiliar,
    PhantomThreat,
    Shield,
    RayStrengthPenalty {
        amount: u32,
    },
    Nauseated,
    Confused,
    Blinded,
    HellrimeDexterity,
    Shaken,
    Fatigued,
    Paralyzed,
    Panicked,
    Sickened,
    AbilityPenalty {
        abilities: Vec<String>,
        amount: u32,
        floor: i32,
    },
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ActiveSpell {
    pub casting: String,
    pub name: String,
    pub target: String,
    pub caster_level: i32,
    pub expires: u64,
    pub condition: SpellCondition,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StenchAura {
    pub casting: String,
    pub target: String,
    pub caster_level: i32,
    pub dc: i32,
    pub expires: u64,
    pub radius_feet: u32,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StenchExposure {
    pub aura: String,
    pub target: String,
    pub saved: Option<bool>,
    /// Closed by class poison immunity, without rolling a saving throw.
    #[serde(default)]
    pub class_poison_immune: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConfusionBehavior {
    AttackCaster,
    ActNormally,
    Babble,
    FleeCaster,
    AttackNearest,
    AttackAttackers,
}
