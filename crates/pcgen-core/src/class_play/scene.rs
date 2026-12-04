//! Core encounter clock, actors, planes, health/nonlethal, protections, spell defenses, cast effects, resources, social, fear, aging, experience, illumination, and readings.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

define_play_section! {
    /// Core encounter clock, actors, planes, health/nonlethal, protections, spell defenses, cast effects, resources, social, fear, aging, experience, illumination, and readings.
    pub struct ScenePlay {
        pub encounter: AbilityEncounter,
        pub actors: BTreeMap<String, SceneActor>,
        /// Scene plane facts; absent actors default to Material.
        pub actor_planes: BTreeMap<String, EncounterPlane>,
        /// Plane frozen at creation of each persistent casting.
        pub casting_planes: BTreeMap<String, EncounterPlane>,
        /// Explicit target alignment facts; absence is unknown.
        pub actor_evil: BTreeMap<String, bool>,
        /// Explicit scene subtypes used by source-sensitive class rules.
        pub actor_subtypes: BTreeMap<String, Vec<String>>,
        pub health: BTreeMap<String, HitPoints>,
        pub nonlethal_wounds: BTreeMap<String, NonlethalWounds>,
        pub protections: BTreeMap<String, Protections>,
        pub defenses: BTreeMap<String, SpellDefenses>,
        pub spell_defense_times: BTreeMap<String, BTreeMap<String, u64>>,
        pub touch_incorporeal_defenses: BTreeMap<String, crate::magic::TouchIncorporealDefense>,
        pub cast_effects: BTreeMap<String, CastEffect>,
        pub concentration_checks: BTreeMap<String, ConcentrationCheck>,
        pub resources: ClassResources,
        pub experience: Option<crate::experience::NativeExperience>,
        pub aging: crate::aging::AgingState,
        pub ability_recovery_days: Vec<crate::rogue::AbilityRecoveryDay>,
        /// Disease names with unresolved special cure prerequisites, by actor.
        pub disease_cure_blocks: BTreeMap<String, Vec<String>>,
        /// NPC attitudes toward the current character; distinct from allegiance or control.
        pub social_attitudes: BTreeMap<String, crate::social::Attitude>,
        pub rushed_diplomacy: BTreeMap<String, crate::social::RushedDiplomacyOutcome>,
        pub wild_empathy_outcomes: Vec<crate::social::WildEmpathyOutcome>,
        pub fear_escalations: BTreeMap<String, crate::fear::FearEscalation>,
        pub fear_save_sources: BTreeMap<String, crate::fear::FearSaveSource>,
        pub frightful_presence_events: BTreeMap<String, crate::fear::FrightfulPresenceEvent>,
        pub frightful_presence_save_immunity: BTreeMap<String, BTreeMap<String, u64>>,
        pub native_illumination: BTreeMap<String, crate::magic::NativeIllumination>,
        pub light_dispels: BTreeMap<String, crate::magic::LightDispelOutcome>,
        pub native_initiative_checks: BTreeMap<String, NativeInitiativeCheck>,
        pub barbarian_literacy: Option<BarbarianLiteracy>,
        pub ordinary_readings: BTreeMap<String, OrdinaryReading>,
        pub magical_type_precedence: Vec<MagicalTypePrecedence>,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MagicalTypePriority {
    PerfectSelf,
    SpiritWhoWalks,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MagicalTypePrecedence {
    pub priority: MagicalTypePriority,
    pub original_type: String,
    pub monk_level: u32,
    pub spirit_shaman_level: u32,
    pub seconds: u64,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NonlethalWounds {
    /// Fast-healable wounds form a subset of this magically healable total.
    /// Legacy absent values preserve the former shared eligible subset.
    #[serde(default)]
    pub magical_healing_eligible: Option<u32>,
    pub amount: u32,
    pub fast_healing_eligible: u32,
    pub source: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EncounterPlane {
    Material,
    Ethereal,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AbilityEncounter {
    #[serde(default)]
    pub cooldowns: BTreeMap<String, u64>,
    pub seconds: u64,
    pub combat: BTreeMap<String, CombatFacts>,
    pub conditions: Vec<EncounterCondition>,
    pub last_used: BTreeMap<String, u64>,
    pub rage: Option<RageState>,
    pub rage_used: bool,
    pub fatigued: bool,
    pub feints: BTreeMap<String, u64>,
    pub fear_immunity: BTreeMap<String, u64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CombatFacts {
    pub fear_immune: bool,
    pub touch_ac: i32,
    pub hit_dice: u32,
    pub intelligence: u32,
    pub sense_motive: i32,
    pub base_attack_bonus: i32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EncounterCondition {
    pub aura_radius_feet: Option<u32>,
    pub source: String,
    pub target: String,
    pub name: String,
    pub remaining_seconds: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RageState {
    pub remaining_seconds: u32,
    pub ability_bonus: i32,
    pub will_bonus: i32,
    pub hp_bonus: i64,
    pub tireless: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FeatureRequest {
    /// Current initiative fact for abilities that begin only during own action.
    #[serde(default)]
    pub during_own_action: bool,
    /// PHB II does not state Daunting Challenge's duration.
    #[serde(default)]
    pub duration_ruling: Option<FeatureDurationRuling>,
    #[serde(default)]
    pub affliction: crate::necromancy::AfflictionRolls,
    pub class_id: String,
    pub feature: String,
    pub target: String,
    pub roll: Option<u32>,
    pub opposed_roll: Option<u32>,
    pub amount: u32,
    pub damage_roll: Option<i64>,
    pub saves: BTreeMap<String, u32>,
    pub massive_rolls: BTreeMap<String, u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FeatureDurationRuling {
    pub rounds: u32,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DomainLevelRuling {
    pub level: u32,
    pub reason: String,
}

/// Resource expenditure survives page loads. Refreshes are explicit calendar events.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ClassResources {
    #[serde(default)]
    pub prepared_spent: BTreeMap<String, u32>,
    pub daily: BTreeMap<String, u32>,
    pub weekly: BTreeMap<String, u32>,
    pub wings_seconds: u32,
    /// Victim IDs protected from the same possessor; seconds remaining.
    pub exorcised: BTreeMap<String, BTreeMap<String, u32>>,
    pub tapestry: Option<TapestryState>,
    pub slots_spent: BTreeMap<String, BTreeMap<u32, u32>>,
    pub turning_spent: u32,
    pub instant_spent: u32,
    pub trigger_items: BTreeMap<String, TriggerItem>,
    pub sudden_spent: BTreeMap<String, u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TapestryState {
    pub casting_track: String,
    pub members: Vec<String>,
    pub remaining_seconds: u32,
    pub stored: Vec<StoredWeaving>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StoredWeaving {
    #[serde(default)]
    pub source_class: Option<String>,
    #[serde(default)]
    pub penetration_bonus: i32,
    #[serde(default)]
    pub bypass_sr: bool,
    #[serde(default)]
    pub cloaked_casting: Option<CloakedCastingTarget>,
    pub spell: String,
    pub caster_level: i32,
    pub save_dc: i32,
    pub effective_level: i32,
    pub duration: Option<String>,
    pub range: crate::magic::SpellRange,
    pub range_feet: Option<u32>,
    pub metamagic: Vec<crate::magic::SpellRule>,
    pub targets: crate::magic::TapestryTargets,
    pub material_cost_gp: u32,
    pub xp_cost: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TriggerItem {
    pub powers: BTreeMap<String, TriggerPower>,
    pub kind: TriggerKind,
    pub caster_level: u32,
    pub casting_track: String,
    pub charges: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TriggerPower {
    pub spell: String,
    pub spell_list: String,
    pub base_charges: u32,
    /// A pre-heightened power's effective spell level, as specified by the item.
    pub heightened_level: Option<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TriggerKind {
    Wand,
    Staff,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TargetBody {
    Living,
    Undead,
    Construct,
    LivingConstruct,
    Object,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TargetPath {
    Clear,
    Obscured,
    Solid,
    TransparentSolid,
}

/// Current encounter facts, not user-supplied rules verdicts. Coordinates are
/// occupied 5-foot squares on a planar battle grid; `self` identifies the caster.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SceneActor {
    pub body: TargetBody,
    pub creature_type: String,
    pub dead: bool,
    pub allied: bool,
    pub willing: bool,
    pub unconscious: bool,
    pub x: i32,
    pub y: i32,
    pub space: u32,
    pub touch_reach_feet: u32,
    /// Current path from caster to actor. Fog blocks sight but not effect;
    /// glass blocks effect but not sight. This is an environmental fact.
    pub path: TargetPath,
}

impl SceneActor {
    pub fn living(&self) -> bool {
        !self.dead && matches!(self.body, TargetBody::Living | TargetBody::LivingConstruct)
    }
    pub fn willing(&self) -> bool {
        self.willing || self.unconscious
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpellDefenses {
    pub fortitude: i32,
    pub reflex: i32,
    pub will: i32,
    pub spell_resistance: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NativeInitiativeCheck {
    pub die: u32,
    pub modifier: i32,
    pub total: i64,
    pub seconds: u64,
    pub source: String,
}

/// Origin of an effect, recorded at creation rather than inferred from school.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum EffectOrigin {
    #[default]
    Spell,
    SpellLike {
        actor_id: String,
        creature_type: String,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CastEffect {
    #[serde(default)]
    pub cloaked_casting: Option<CloakedCastingTarget>,
    /// Original source corporeality; effect theft must retain this snapshot.
    #[serde(default)]
    pub caster_incorporeal: Option<bool>,
    /// Native spirit classification at original casting, not the effect thief's.
    #[serde(default)]
    pub caster_spirit: Option<bool>,
    #[serde(default)]
    pub native_ranged_attack_required: bool,
    #[serde(default)]
    pub native_blast: Option<crate::warlock::BlastParameters>,
    /// Original casting actor; absent legacy events were cast by self.
    /// Effect theft changes the recipient, never this source identity.
    #[serde(default)]
    pub caster_actor: Option<String>,
    #[serde(default)]
    pub prepared_metamagic: Vec<crate::magic::SpellRule>,
    #[serde(default)]
    pub recurring_damage: bool,
    #[serde(default)]
    pub origin: EffectOrigin,
    pub source_class: Option<String>,
    /// Original donor track for transferred energy, not a grant of self's class features.
    #[serde(default)]
    pub donor_source_class: Option<String>,
    #[serde(default)]
    pub original_arcane: Option<bool>,
    /// Lower bound from the original casting track, not its metamagic slot cost.
    #[serde(default)]
    pub original_base_spell_level: Option<u32>,
    /// Actual effective level, including Heighten, separate from slot cost.
    #[serde(default)]
    pub original_effective_spell_level: Option<u32>,
    /// Prepared or spontaneous resource level actually committed by the source.
    #[serde(default)]
    pub original_resource_spell_level: Option<u32>,
    /// One attack's flat HP-damage rider, not a modification of the spell dice.
    #[serde(default)]
    pub attack_damage_bonus: i32,
    pub requires_touch: bool,
    pub contact_sequence: u32,
    pub duration_multiplier: u32,
    #[serde(default)]
    pub impact: Option<crate::combat::TouchImpact>,
    #[serde(default)]
    pub damage_kind: Option<crate::combat::DamageKind>,
    #[serde(default)]
    pub targeting: Option<crate::magic::TargetingRule>,
    #[serde(default)]
    pub hit_point_damage: Option<bool>,
    #[serde(default)]
    pub undead_immunity: Option<bool>,
    #[serde(default)]
    pub bypass_sr: bool,
    pub energy: Option<crate::magic::Energy>,
    pub round: u32,
    pub rounds: u32,
    pub ended: bool,
    pub bound_target: Option<String>,
    pub sr_results: BTreeMap<String, bool>,
    pub spell: String,
    pub caster_level: i32,
    pub save_dc: i32,
    pub penetration_bonus: i32,
    pub defense: Option<crate::magic::SpellDefenseRule>,
    pub damage_bounds: Option<(i64, i64)>,
    /// Frozen per-projectile bounds, preserving a once-per-casting Edge bonus.
    #[serde(default)]
    pub damage_packets: Vec<(i64, i64)>,
    pub shared_damage: bool,
    pub shared_damage_roll: Option<i64>,
    pub resolved: BTreeMap<String, DefenseOutcome>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DefenseOutcome {
    pub resisted: bool,
    pub saved: Option<bool>,
    pub damage: Option<i64>,
    pub effect: String,
    pub facts: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct DefenseRequest {
    #[serde(default)]
    pub absorb: Option<crate::spelltheft::AbsorbSpellRequest>,
    /// This effect is delivered by a trap, rather than the character casting on itself.
    #[serde(default)]
    pub trap: bool,
    #[serde(default)]
    pub effect_roll: Option<u32>,
    #[serde(default)]
    pub dispel_rolls: BTreeMap<String, u32>,
    #[serde(default)]
    pub destination: Option<(i32, i32)>,
    #[serde(default)]
    pub destination_path: Option<TargetPath>,
    pub massive_roll: Option<u32>,
    pub target: String,
    pub sr_roll: Option<u32>,
    pub save_roll: Option<u32>,
    pub waive_save: bool,
    pub sr_lowered: bool,
    pub damage_roll: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HitPoints {
    pub maximum: i64,
    pub current: i64,
    pub temporary: i64,
    pub stable: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Protections {
    pub resistance: BTreeMap<crate::magic::Energy, u32>,
    pub immunity: Vec<crate::magic::Energy>,
    /// SR-style spell immunity. Does not stop spells which do not allow SR.
    pub spell_immunity: bool,
    pub evasion: Evasion,
    pub armor_blocks_evasion: bool,
    pub helpless: bool,
    pub bound_or_squeezing: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Evasion {
    #[default]
    None,
    Evasion,
    Improved,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ConcentrationCheck {
    pub spell: String,
    pub dc: i64,
    pub success: Option<bool>,
    pub fact: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BodyImmunity {
    Sickened,
    Nauseated,
    MindAffecting,
    Poison,
    Sleep,
    Paralysis,
    Stunning,
    Dazed,
    Disease,
    DeathEffects,
    CriticalHits,
    /// Independently sourced immunity to precision damage, not ordinary criticals.
    PrecisionDamage,
    NonlethalDamage,
    AbilityDrain,
    EnergyDrain,
    PhysicalAbilityDamage,
    Fatigue,
    Exhaustion,
    FortitudeUnlessObjectOrHarmless,
    MassiveDamage,
}

impl TargetBody {
    pub fn immunities(self) -> &'static [BodyImmunity] {
        use BodyImmunity::*;
        if self == Self::Undead {
            &[
                MindAffecting,
                Poison,
                Sleep,
                Paralysis,
                Stunning,
                Disease,
                DeathEffects,
                CriticalHits,
                NonlethalDamage,
                AbilityDrain,
                EnergyDrain,
                PhysicalAbilityDamage,
                Fatigue,
                Exhaustion,
                FortitudeUnlessObjectOrHarmless,
                MassiveDamage,
            ]
        } else {
            &[]
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CloakedCastingTarget {
    pub target: String,
    pub class_level: u32,
    pub penetration_bonus: i32,
    pub bypass_sr: bool,
    #[serde(default)]
    pub targets: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BarbarianLiteracy {
    pub skill_points: u32,
    pub character_level: u32,
    pub seconds: u64,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OrdinaryReading {
    pub document: String,
    pub language: String,
    pub seconds: u64,
    pub source: String,
}
