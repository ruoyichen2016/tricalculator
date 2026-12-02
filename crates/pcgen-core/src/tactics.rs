//! Factual tactical inputs and class action state; numeric character totals remain derived.
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WarlockResilience {
    pub expires: u64,
    pub fast_healing: u32,
    pub last_turn: u64,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KnightBonusFeat {
    AnimalAffinity,
    Diehard,
    Endurance,
    GreatFortitude,
    IronWill,
    QuickDraw,
    RideByAttack,
    SpiritedCharge,
    Trample,
    WeaponFocusLance,
}
impl KnightBonusFeat {
    pub fn name(self) -> &'static str {
        match self {
            Self::AnimalAffinity => "Animal Affinity",
            Self::Diehard => "Diehard",
            Self::Endurance => "Endurance",
            Self::GreatFortitude => "Great Fortitude",
            Self::IronWill => "Iron Will",
            Self::QuickDraw => "Quick Draw",
            Self::RideByAttack => "Ride-By Attack",
            Self::SpiritedCharge => "Spirited Charge",
            Self::Trample => "Trample",
            Self::WeaponFocusLance => "Weapon Focus",
        }
    }
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct KnightFeatAcquisition {
    pub feat: KnightBonusFeat,
    pub recorded_character_level: u32,
    pub scores_at_recording: BTreeMap<String, i32>,
    pub bab_at_recording: i32,
    pub skill_ranks_at_recording: BTreeMap<String, f64>,
    pub held_abilities_at_recording: BTreeSet<String>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClassFeatAcquisition {
    #[serde(default)]
    pub choice: Option<ClassFeatChoice>,
    pub feat_id: String,
    pub feat_name: String,
    pub recorded_character_level: u32,
    pub scores_at_recording: BTreeMap<String, i32>,
    pub bab_at_recording: i32,
    pub skill_ranks_at_recording: BTreeMap<String, f64>,
    pub held_abilities_at_recording: BTreeSet<String>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ClassFeatChoice {
    Skill { name: String },
    Crossbow { kind: CrossbowKind },
    School { name: String },
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CrossbowKind {
    Hand,
    Light,
    Heavy,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NinjaKiDodge {
    pub expires: u64,
    pub miss_chance: u32,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NinjaGhostStrike {
    pub last_turn: u64,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NinjaGhostMode {
    InvisibleStep,
    EtherealStep,
    GhostWalk,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NinjaGhostEffect {
    pub mode: NinjaGhostMode,
    pub expires: u64,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpellthiefDetectMagic {
    #[serde(default)]
    pub guide_source: Option<String>,
    #[serde(default)]
    pub school_results: BTreeMap<String, Option<String>>,
    #[serde(default)]
    pub source_class: Option<String>,
    #[serde(default)]
    pub injuries: Vec<DetectionConcentrationDamage>,
    pub caster_level: u32,
    pub expires: u64,
    pub concentration_until: u64,
    pub area: String,
    pub rounds: u32,
    pub next_study: u64,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpellthiefArcaneSight {
    pub caster_level: u32,
    pub expires: u64,
    pub school_results: BTreeMap<String, Option<String>>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArcaneSightCreatureFacts {
    pub source: String,
    pub has_arcane_casting: bool,
    pub has_divine_casting: bool,
    pub has_spell_like_abilities: bool,
    pub available_arcane_level: Option<u32>,
    pub available_divine_level: Option<u32>,
    pub available_spell_like_level: Option<u32>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DetectionConcentrationDamage {
    pub damage: i64,
    #[serde(default)]
    pub continuous: bool,
    pub die: Option<u32>,
    pub passed: Option<bool>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DetectMagicAura {
    pub id: String,
    pub source: String,
    pub school: String,
    pub spell_level: Option<u32>,
    pub item_caster_level: Option<u32>,
    pub distance_feet: u32,
    pub within_cone: bool,
    pub stone_inches: u32,
    pub metal_inches: u32,
    pub lead_sheet: bool,
    pub wood_or_dirt_inches: u32,
    pub in_line_of_sight: bool,
    pub spellcraft_die: Option<u32>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LingeringMagicAura {
    pub source: String,
    pub original_strength: u32,
    pub ended_at: u64,
    pub expires: u64,
    pub duration_die: u32,
}
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DetectMagicActivation {
    pub defensive_die: Option<u32>,
    pub injuries: Vec<DetectionInjuryCheck>,
    #[serde(default)]
    pub environment: Vec<crate::spelltheft::SpellLikeEnvironmentCheck>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DetectionInjuryCheck {
    pub hit_id: String,
    pub die: u32,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NinjaObserverFacts {
    pub recorded_at: u64,
    pub source: String,
    pub sees_ninja: bool,
    pub nonsighted: bool,
    pub blind_fight: bool,
    pub uncanny_dodge: bool,
    /// Dodge bonuses included in the recorded target normal AC.
    pub dodge_bonus: i32,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WeaponPoisonKind {
    Contact,
    Injury,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WeaponPoison {
    pub dose_id: String,
    pub name: String,
    pub source: String,
    pub kind: WeaponPoisonKind,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PoisonExposure {
    #[serde(default)]
    pub origin: crate::necromancy::AfflictionOrigin,
    #[serde(default)]
    pub origin_source: String,
    pub poison: WeaponPoison,
    pub target: String,
    pub seconds: u64,
    pub circumstance: String,
}
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PoisonProgress {
    pub initial_resolved: bool,
    pub secondary_resolved: bool,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GrappledCastingCheck {
    #[serde(default)]
    pub spend_repose_focus: bool,
    pub die: u32,
    pub components_in_hand: bool,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DetectionEnvironment {
    VigorousMotion,
    ViolentMotion,
    ExtraordinaryMotion,
    Entangled,
    BlindingWindRain,
    WindDrivenDebris,
    NondamagingSpell,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DetectionDistractionCheck {
    pub detection: String,
    pub kind: DetectionEnvironment,
    pub source: String,
    pub seconds: u64,
    pub die: u32,
    pub total: i64,
    pub dc: i64,
    pub passed: bool,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EvilDetection {
    #[serde(default)]
    pub guide_source: Option<String>,
    #[serde(default)]
    pub injuries: Vec<DetectionConcentrationDamage>,
    pub area: String,
    pub caster_level: u32,
    pub expires: u64,
    pub next_study: u64,
    pub concentration_until: u64,
    pub rounds: u32,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LingeringEvilAura {
    pub source: String,
    pub original_power: u32,
    pub ended_at: u64,
    pub expires: u64,
    pub die: u32,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EvilAuraKind {
    Creature,
    Undead,
    Outsider,
    EvilCleric,
    Magic,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EvilAura {
    pub id: String,
    pub source: String,
    /// Applicable categories and their HD, class level or caster level.
    pub categories: Vec<(EvilAuraKind, u32)>,
    pub distance_feet: u32,
    pub within_cone: bool,
    pub in_line_of_sight: bool,
    pub stone_inches: u32,
    pub metal_inches: u32,
    pub lead_sheet: bool,
    pub wood_or_dirt_inches: u32,
}
/// Retained intervals bind protection to exposure time, not delayed save time.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NeutralizedPoisonProtection {
    pub target: String,
    pub source: String,
    pub started: u64,
    pub expires: u64,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RogueSneakAttack {
    pub target: String,
    pub dice: Vec<u32>,
    pub denied_dexterity: bool,
    pub qualifying_flank: bool,
    pub discernible_anatomy: bool,
    pub vitals_reachable: bool,
    pub target_has_concealment: bool,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NativeMeleeFlank {
    /// Bound spell effect key; expiration/dispel/suppression invalidates it.
    #[serde(default)]
    pub phantom_threat_effect: Option<String>,
    pub target: String,
    pub seconds: u64,
    pub origin_x: i32,
    pub origin_y: i32,
    pub target_x: i32,
    pub target_y: i32,
    pub origin_space: u32,
    pub target_space: u32,
    pub reach_feet: u32,
    pub plane: crate::class_play::EncounterPlane,
    pub included_bonus: u32,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LuckyAttackPhase {
    Attack,
    Confirmation,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NativeLuckyAttack {
    pub target: String,
    pub seconds: u64,
    pub phase: LuckyAttackPhase,
    pub reroll: u32,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NativeLuckySave {
    #[serde(alias = "casting")]
    pub source: String,
    pub save: crate::magic::SaveKind,
    pub seconds: u64,
    pub reroll: u32,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LuckyCheckKind {
    Skill,
    Ability,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LuckyCheckRequest {
    pub event: String,
    pub kind: LuckyCheckKind,
    pub subject: String,
    pub dc: i32,
    pub original: u32,
    pub reroll: u32,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LuckyCheckResult {
    pub request: LuckyCheckRequest,
    pub original_total: i64,
    pub reroll_total: i64,
    pub success: bool,
    pub seconds: u64,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NinjaSuddenStrike {
    pub target: String,
    pub dice: Vec<u32>,
    pub denied_dexterity: bool,
    pub discernible_anatomy: bool,
    pub vitals_reachable: bool,
    pub target_has_concealment: bool,
    pub lethal_attack: bool,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GhostMindCheck {
    #[serde(default)]
    pub caster_actor: Option<String>,
    pub spell: String,
    pub caster_level: i32,
    pub die: u32,
    pub dc: u64,
    pub targeted: bool,
    pub passed: bool,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NinjaSpeedClimb {
    pub die: u32,
    pub dc: u32,
    pub distance_feet: u32,
    pub free_hand: bool,
    pub starts_horizontal: bool,
    pub ends_horizontal: bool,
    pub completes_round_movement: bool,
    pub surface_climbable: bool,
    pub fall_height_feet: u32,
    pub fall_onto_hard_ground: bool,
    pub fall_wall_within_reach: bool,
    pub fall_dice: Vec<u32>,
    pub massive_roll: Option<u32>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScoutSense {
    Blindsense,
    Blindsight,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FreeMovementCase {
    MagicalParalysis,
    MagicalSlow,
    SolidFog,
    Web,
    ResistGrapple,
    EscapeGrapple,
    EscapePin,
    UnderwaterHandWeapon,
    UnderwaterThrownWeapon,
    EscapeRopes,
    NonmagicalParalysis,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScoutSenseResult {
    pub sense: Option<ScoutSense>,
    pub located: bool,
    pub concealment_negated: bool,
    pub distance_feet: u32,
    pub reason: String,
}
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TacticalState {
    #[serde(default)]
    pub external_spell_recoveries: BTreeSet<String>,
    #[serde(default)]
    pub drain_recovery_choices: Vec<String>,
    #[serde(default)]
    pub drain_prepared_choices: BTreeMap<String, Vec<String>>,
    #[serde(default)]
    pub pending_single_rays: BTreeMap<String, u64>,
    #[serde(default)]
    pub pending_magic_missiles: BTreeMap<String, u64>,
    #[serde(default)]
    pub magic_missile_allocations: BTreeMap<String, crate::combat::MagicMissileAllocation>,
    #[serde(default)]
    pub external_ranged_spell_wards: BTreeMap<String, bool>,
    #[serde(default)]
    pub external_spell_effects: BTreeMap<String, String>,
    #[serde(default)]
    pub entropic_ranged_spell_checks: BTreeMap<String, bool>,
    #[serde(default)]
    pub entropic_trail_segments: BTreeMap<String, u64>,
    #[serde(default)]
    pub actor_size_categories: BTreeMap<String, CreatureSize>,
    #[serde(default)]
    pub vitriolic_acid: BTreeMap<String, crate::warlock::VitriolicAcid>,
    #[serde(default)]
    pub own_move_actions: Option<(u64, u32)>,
    #[serde(default)]
    pub own_standard_action_turn: Option<u64>,
    #[serde(default)]
    pub lowered_spell_resistance_turn: Option<u64>,
    #[serde(default)]
    pub lowered_sr_exposures: BTreeSet<(String, String)>,
    #[serde(default)]
    pub pending_restored_sr: BTreeSet<(String, String)>,
    #[serde(default)]
    pub swashbuckler_dodge_target: Option<String>,
    #[serde(default)]
    pub swashbuckler_defenses: BTreeMap<String, SwashbucklerMeleeDefense>,
    #[serde(default)]
    pub next_melee_flank: Option<NativeMeleeFlank>,
    #[serde(default)]
    pub next_lucky_attack: Option<NativeLuckyAttack>,
    #[serde(default)]
    pub next_lucky_save: Option<NativeLuckySave>,
    #[serde(default)]
    pub native_charge_turn: Option<u64>,
    #[serde(default)]
    pub pending_charge_attack: Option<(String, u64)>,
    #[serde(default)]
    pub swashbuckler_lucky_checks: BTreeMap<String, LuckyCheckResult>,
    /// Actual run turn and whether the Run feat preserved Dexterity to AC.
    #[serde(default)]
    pub running_defense: Option<(u64, bool)>,
    #[serde(default)]
    pub encounter_familiars: BTreeMap<String, (String, String)>,
    #[serde(default)]
    pub confusion_last_attack: Option<(String, BTreeSet<String>)>,
    #[serde(default)]
    pub confusion_opportunity_target: Option<String>,
    #[serde(default)]
    pub confusion_turn_sources: BTreeSet<String>,
    #[serde(default)]
    pub confusion_retaliation_pending: BTreeMap<String, BTreeSet<String>>,
    #[serde(default)]
    pub confusion_retaliation_targets: BTreeSet<String>,
    #[serde(default)]
    pub confusion_turn: Option<(u64, crate::combat::ConfusionBehavior)>,
    #[serde(default)]
    pub suppressed_brimstone: BTreeSet<String>,
    #[serde(default)]
    pub brimstone_burns: BTreeMap<String, crate::warlock::BrimstoneBurn>,
    #[serde(default)]
    pub brimstone_last_damage: BTreeMap<String, u64>,
    #[serde(default)]
    pub scout_sensory_context: BTreeMap<String, (u64, bool, bool)>,
    #[serde(default)]
    pub next_blind_melee: Option<(String, u64, u32, Option<u32>)>,
    /// Selected physical damage mode by equipment ID; true means nonlethal.
    #[serde(default)]
    pub weapon_nonlethal_modes: BTreeMap<String, bool>,
    #[serde(default)]
    pub next_weapon_finesse: BTreeMap<String, WeaponFinesseChoice>,
    #[serde(default)]
    pub weapon_finesse_sequences: BTreeMap<String, Vec<Option<WeaponFinesseChoice>>>,
    #[serde(default)]
    pub poison_progress: BTreeMap<usize, PoisonProgress>,
    /// Percentile for the next committed ordinary verbal casting attempt.
    #[serde(default)]
    pub next_cast_deafness_roll: Option<u32>,
    #[serde(default)]
    pub next_cast_arcane_failure_roll: Option<u32>,
    #[serde(default)]
    pub next_grappled_casting_check: Option<GrappledCastingCheck>,
    #[serde(default)]
    pub paladin_evil_detection: Option<EvilDetection>,
    #[serde(default)]
    pub lingering_evil_auras: BTreeMap<String, LingeringEvilAura>,
    #[serde(default)]
    pub detection_distraction_checks: BTreeMap<String, DetectionDistractionCheck>,
    #[serde(default)]
    pub neutralized_poison_protections: Vec<NeutralizedPoisonProtection>,
    #[serde(default)]
    pub weapon_poisons: BTreeMap<String, WeaponPoison>,
    #[serde(default)]
    pub applied_poison_doses: BTreeSet<String>,
    #[serde(default)]
    pub poison_exposures: Vec<PoisonExposure>,
    #[serde(default)]
    pub next_poison_attack_reflex: Option<u32>,
    #[serde(default)]
    pub sudden_strike: Option<NinjaSuddenStrike>,
    #[serde(default)]
    pub rogue_sneak_attack: Option<RogueSneakAttack>,
    #[serde(default)]
    pub rogue_opportunist_round: Option<u64>,
    #[serde(default)]
    pub rogue_opportunist_turn: Option<u64>,
    #[serde(default)]
    pub last_other_melee_damage: Option<String>,
    #[serde(default)]
    pub ghost_mind_checks: BTreeMap<String, GhostMindCheck>,
    #[serde(default)]
    pub ninja_ki_suppressed: bool,
    #[serde(default)]
    pub spellthief_supernatural_suppressed: bool,
    #[serde(default)]
    pub warlock_supernatural_suppressed: bool,
    #[serde(default)]
    pub warlock_resilience: Option<WarlockResilience>,
    #[serde(default)]
    pub warlock_invocations_suppressed: bool,
    #[serde(default)]
    pub warlock_skill_invocations: BTreeMap<String, crate::warlock::ActiveSkillInvocation>,
    /// Native luck contributions already copied into registered self saves.
    #[serde(default)]
    pub warlock_luck_saves_included: Option<[i32; 3]>,
    #[serde(default)]
    pub pending_eldritch_blasts: BTreeMap<String, u64>,
    #[serde(default)]
    pub spellthief_detect_magic: Option<SpellthiefDetectMagic>,
    #[serde(default)]
    pub spelltheft_casters: BTreeMap<String, crate::spelltheft::CasterLedger>,
    #[serde(default)]
    pub spelltheft_external_casts: BTreeMap<String, crate::spelltheft::ExternalSpellAttempt>,
    /// Successful transferred-energy castings, keyed by native CastEffect ID.
    #[serde(default)]
    pub transferred_casting_levels: BTreeMap<String, crate::spelltheft::TransferredCastingLevel>,
    #[serde(default)]
    pub stolen_spells: BTreeMap<String, crate::spelltheft::StolenSpell>,
    #[serde(default)]
    pub spell_like_sources: BTreeMap<String, BTreeMap<String, crate::spelltheft::SpellLikeSource>>,
    #[serde(default)]
    pub stolen_spell_like: BTreeMap<String, crate::spelltheft::StolenSpellLike>,
    #[serde(default)]
    pub stolen_spell_effects: BTreeMap<String, crate::spelltheft::StolenSpellEffect>,
    #[serde(default)]
    pub steal_effect_attack: Option<crate::spelltheft::StealSpellEffectAttack>,
    #[serde(default)]
    pub steal_sla_attack: Option<crate::spelltheft::StealSpellLikeAttack>,
    #[serde(default)]
    pub source_sla_attempts: BTreeSet<String>,
    #[serde(default)]
    pub immediate_absorption: Option<crate::spelltheft::ImmediateAbsorption>,
    #[serde(default)]
    pub stolen_energy_resistance: Vec<crate::spelltheft::EnergyResistanceTheft>,
    #[serde(default)]
    pub stolen_spell_resistance: Vec<crate::spelltheft::SpellResistanceTheft>,
    #[serde(default)]
    pub steal_sr_attack: Option<crate::spelltheft::StealSpellResistanceAttack>,
    #[serde(default)]
    pub steal_energy_attack: Option<crate::spelltheft::StealEnergyAttack>,
    #[serde(default)]
    pub steal_spell_attack: Option<crate::spelltheft::StealSpellAttack>,
    #[serde(default)]
    pub stolen_spell_components_gp_spent: u64,
    #[serde(default)]
    pub stolen_spell_xp_spent: u64,
    #[serde(default)]
    pub spellthief_arcane_sight: Option<SpellthiefArcaneSight>,
    #[serde(default)]
    pub spellthief_next_swift: u64,
    #[serde(default)]
    pub reactive_actions: Option<crate::actions::ReactiveActions>,
    #[serde(default)]
    pub lingering_magic_auras: BTreeMap<String, LingeringMagicAura>,
    #[serde(default)]
    pub ninja_next_swift: u64,
    #[serde(default)]
    pub ninja_ki_dodge: Option<NinjaKiDodge>,
    #[serde(default)]
    pub ninja_ghost_strike: Option<NinjaGhostStrike>,
    #[serde(default)]
    pub ninja_ghost_effect: Option<NinjaGhostEffect>,
    #[serde(default)]
    pub ninja_observers: BTreeMap<String, NinjaObserverFacts>,
    #[serde(default)]
    pub ninja_turn: u64,
    #[serde(default)]
    pub ninja_turn_open: bool,
    #[serde(default)]
    pub ninja_turn_ids: BTreeSet<String>,
    #[serde(default)]
    pub skirmish_strike: Option<SkirmishStrike>,
    #[serde(default)]
    pub scout_turn: Option<ScoutTurn>,
    #[serde(default)]
    pub scout_turn_ids: BTreeSet<String>,
    #[serde(default)]
    pub knight_code_events: BTreeSet<String>,
    #[serde(default)]
    pub loyalty_next_use: u64,
    #[serde(default)]
    pub loyalty_action_turn: Option<u64>,
    #[serde(default)]
    pub loyalty_effects: BTreeMap<String, LoyaltyEffect>,
    #[serde(default)]
    pub rally_effects: BTreeMap<String, RallyFearEffect>,
    #[serde(default)]
    pub shield_ally: Option<ShieldAllyProtection>,
    #[serde(default)]
    pub shield_ally_next_immediate: u64,
    #[serde(default)]
    pub shield_ally_next_full: u64,
    #[serde(default)]
    pub shield_ally_full_turn: Option<u64>,
    #[serde(default)]
    pub shield_block_designated_turn: Option<u64>,
    #[serde(default)]
    pub riding_mount: Option<String>,
    #[serde(default)]
    pub mounted_combat_next_use: u64,
    #[serde(default)]
    pub incoming_weapon_hits: BTreeMap<String, IncomingWeaponHit>,
    #[serde(default)]
    pub shield_block_target: Option<String>,
    #[serde(default)]
    pub knight_foe_turns: BTreeMap<String, KnightFoeTurn>,
    #[serde(default)]
    pub opportunity_events: BTreeSet<String>,
    #[serde(default)]
    pub opportunity_movers: BTreeSet<String>,
    #[serde(default)]
    pub deflect_arrows_next_use: u64,
    #[serde(default)]
    pub deflect_arrows_used_turn: Option<u64>,
    #[serde(default)]
    pub deflected_attacks: BTreeSet<String>,
    #[serde(default)]
    pub stunning_fist: Option<StunningFistDeclaration>,
    #[serde(default)]
    pub stunning_fist_next_use: u64,
    #[serde(default)]
    pub stunned_until: BTreeMap<String, u64>,
    #[serde(default)]
    pub dazed_until: BTreeMap<String, u64>,
    #[serde(default)]
    pub devoted_inquisitor_save: Option<DevotedInquisitorSave>,
    #[serde(default)]
    pub flurry: Option<FlurryRound>,
    pub wounded_in_melee: BTreeSet<String>,
    pub opportunity_round: u64,
    #[serde(default)]
    pub opportunity_turn: Option<u64>,
    pub opportunities_used: u32,
    pub actors: BTreeMap<String, TacticalFacts>,
    pub fighting: Option<FightingChallenge>,
    pub mettle: BTreeMap<String, u64>,
    pub mettle_used: BTreeSet<String>,
    pub daunting_used: BTreeSet<String>,
    pub mettle_reward: bool,
    pub extra_challenge: u32,
    pub channel: Option<ChannelState>,
    #[serde(default)]
    pub channel_action_turn: Option<(String, u64)>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PhysicalWeaponSource {
    Melee,
    Ranged,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScoutTurn {
    pub id: String,
    pub start_x: i32,
    pub start_y: i32,
    pub plane: crate::class_play::EncounterPlane,
    pub expires: u64,
    pub own_turn_open: bool,
    pub qualifying_movement: bool,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SkirmishStrike {
    pub target: String,
    pub dice: Vec<u32>,
    pub anatomy_visible: bool,
    pub vital_spot_reachable: bool,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KnightCodeViolation {
    ClaimedFlankingBonus,
    AttackedFlatFooted,
    DealtLethalToHelpless,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PaladinFallReason {
    WillfulEvil,
    GrossCodeViolation,
    LostLawfulGoodAlignment,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PaladinFall {
    pub reason: PaladinFallReason,
    pub source_note: String,
    pub recorded_at: u64,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PaladinAtonement {
    pub fall: PaladinFall,
    pub resolution_note: String,
    pub recorded_at: u64,
}
/// An ongoing externally resolved mind-affecting ability with an original save.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LoyaltyEffect {
    pub source: String,
    pub save: crate::magic::SaveKind,
    pub dc: i32,
    pub expires: u64,
    pub ended: bool,
}
/// Explicit table ruling: PHB II does not specify DR ordering for transferred damage.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ShieldAllyMitigation {
    AfterAllyDr,
    BeforeRecipientDr,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ShieldAllyShare {
    Half,
    All,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ShieldAllyProtection {
    #[serde(default)]
    pub ends_on_own_turn: Option<u64>,
    pub ally: String,
    pub expires: u64,
    pub mitigation: ShieldAllyMitigation,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ShieldAllyAbsorption {
    #[serde(default)]
    pub elements_aura: Option<crate::magic::ElementsAuraAttack>,
    pub share: ShieldAllyShare,
    pub mitigation: ShieldAllyMitigation,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct IncomingWeaponHit {
    #[serde(default)]
    pub attack_ward_sources: Vec<String>,
    #[serde(default)]
    pub elements_aura: Option<crate::magic::ElementsAuraAttack>,
    #[serde(default)]
    pub registered_seconds: Option<u64>,
    #[serde(default)]
    pub spirit_form_defense: Option<crate::spirit_shaman::SpiritFormWeaponDefense>,
    #[serde(default)]
    pub hexblade_unluck: bool,
    /// Captured before damage; defender incapacitation does not erase contact.
    #[serde(default)]
    pub energy_shield: Option<crate::dragon_aura::EnergyShieldHit>,
    #[serde(default)]
    pub entropic_ward: bool,
    #[serde(default)]
    pub resolved_at: Option<u64>,
    #[serde(default)]
    pub ninja_unseen: bool,
    #[serde(default)]
    pub ninja_concealed: bool,
    #[serde(default)]
    pub ninja_invisibility: bool,
    #[serde(default)]
    pub ninja_ki_miss_chance: u32,
    #[serde(default)]
    pub ki_dodge_checked: bool,
    pub attacker: String,
    pub target: String,
    pub attack_total: i32,
    pub source: PhysicalWeaponSource,
    pub traits: Vec<crate::combat::WeaponTrait>,
    pub cancelled: bool,
    pub mounted_combat_attempted: bool,
    #[serde(default)]
    pub shield_ally_absorption: Option<ShieldAllyAbsorption>,
    pub resolved_damage: Option<i64>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IncomingWeaponDamage {
    #[serde(default)]
    pub defensive_roll: Option<IncomingDefensiveRoll>,
    #[serde(default)]
    pub precision: Vec<IncomingPrecisionDamage>,
    pub dice_count: u32,
    pub die_sides: u32,
    pub dice_total: i64,
    pub flat_bonus: i32,
    pub massive_roll: Option<u32>,
    #[serde(default)]
    pub shield_ally_massive_roll: Option<u32>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IncomingDefensiveRoll {
    pub reflex_roll: u32,
    pub aware: bool,
    pub denied_dexterity: bool,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PrecisionDamageKind {
    SneakAttack,
    SuddenStrike,
    FavoredEnemy,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IncomingPrecisionDamage {
    pub kind: PrecisionDamageKind,
    pub dice_count: u32,
    pub die_sides: u32,
    pub dice_total: i64,
    pub flat_bonus: i32,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct KnightFoeTurn {
    #[serde(default)]
    pub ended: bool,
    #[serde(default)]
    pub started_seconds: Option<u64>,
    pub turn_id: String,
    pub started_threatened: bool,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct KnightTerrainCost {
    pub difficult_terrain: bool,
    pub movement_feet: u32,
    pub permits_five_foot_step: bool,
    pub permits_charge_or_run: bool,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OpportunityEvent {
    #[serde(default)]
    pub cover: bool,
    #[serde(default)]
    pub total_concealment: bool,
    /// Already resolved movement exception, relative to this attacker.
    #[serde(default)]
    pub movement_protection: MovementProtection,
    pub id: String,
    pub opponent: String,
    /// Leaving several threatened squares is one movement opportunity per
    /// opponent in a round; separate nonmovement provocations remain distinct.
    pub movement: bool,
}
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MovementProtection {
    #[default]
    None,
    FiveFootStep,
    /// Starting square of withdrawal; attacker is visible to the mover.
    VisibleAttackerWithdrawStart,
    SuccessfulTumble,
}
/// Facts for a ranged weapon hit resolved outside the native melee resolver.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeflectArrowsRequest {
    pub attack_id: String,
    pub attacker: String,
    pub would_hit: bool,
    pub free_hand: bool,
    pub aware: bool,
    pub flat_footed: bool,
    pub unusually_massive: bool,
    pub spell_generated: bool,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StunningFistDeclaration {
    pub target: String,
    pub fortitude_roll: u32,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FlurryRound {
    pub penalty: i32,
    pub expires: u64,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TacticalFacts {
    pub armor_class: i32,
    pub challenge_rating: f64,
    pub language: bool,
    pub hears: bool,
    pub fled: bool,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FightingChallenge {
    pub target: String,
    pub bonus: i32,
    pub expires: u64,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChannelState {
    pub mode: ChargeMode,
    pub remaining: u32,
    pub attacks_used: u32,
    pub attack_limit: u32,
    pub attacks_closed: bool,

    pub casting: String,
    pub expires: Option<u64>,
    pub targets: BTreeSet<String>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChargeMode {
    Touch,
    StandardChannel,
    FullChannel,
}
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct TouchRequest {
    pub roll: Option<u32>,
    pub confirmation: Option<u32>,
    pub defense: crate::class_play::DefenseRequest,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChallengeMode {
    Fighting,
    Mettle,
    Daunting,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MeleeStrike {
    pub target: String,
    pub roll: u32,
    pub weapon_dice_roll: i64,
    pub confirmation_roll: Option<u32>,
    pub critical_dice_roll: Option<i64>,
    pub spell: crate::class_play::DefenseRequest,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NativeChargeRequest {
    pub x: i32,
    pub y: i32,
    pub full_round_available: bool,
    pub initial_line_of_sight: bool,
    pub straight_route: bool,
    pub closest_attack_space: bool,
    pub destination_clear: bool,
    pub difficult_terrain: bool,
    pub allies_blocking: bool,
    pub no_other_obstruction: bool,
    pub traversal_checks_resolved: bool,
    pub opportunities_resolved: bool,
    pub strike: MeleeStrike,
}
/// Each flurry attack may use a different weapon, including either end of a
/// double weapon with its own enhancement and material facts.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FlurryStrike {
    /// Declare Stunning Fist immediately before this attack; value is the
    /// victim's Fortitude die, applied only after a damaging unarmed hit.
    #[serde(default)]
    pub stunning_fist_save: Option<u32>,
    pub weapon: crate::combat::WeaponSetup,
    pub attack: MeleeStrike,
}
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ChannelRequest {
    #[serde(default)]
    pub opportunity_event: Option<OpportunityEvent>,
    pub opportunity: bool,
    pub finish_attacks: bool,
    pub cast: crate::magic::CastRequest,
    pub full_attack: bool,
    pub resume: bool,
    pub strikes: Vec<MeleeStrike>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CreatureSize {
    Fine,
    Diminutive,
    Tiny,
    Small,
    Medium,
    Large,
    Huge,
    Gargantuan,
    Colossal,
}

/// A sourced nonspell fear effect whose original successful save negates it.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RallyFearEffect {
    pub target: String,
    pub source: String,
    pub save: crate::magic::SaveKind,
    pub dc: i32,
    pub expires: u64,
    pub ended: bool,
    /// Native condition identity -> original casting identity; empty for external state.
    pub conditions: BTreeMap<String, String>,
    /// Exact encounter-condition sources for nonspell fear abilities.
    #[serde(default)]
    pub encounter_sources: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DevotedInquisitorSave {
    pub target: String,
    pub die: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SwashbucklerMeleeDefense {
    pub attacker: String,
    pub seconds: u64,
    pub die: u32,
    pub attack_bonus: i32,
    pub supplied_ac: i32,
    pub included_class_bonus: i32,
    pub actual_class_bonus: i32,
    pub resolved_ac: i32,
    pub hit: bool,
    pub source: String,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SwashbucklerDefenseRequest {
    pub event: String,
    pub attacker: String,
    pub die: u32,
    pub attack_bonus: i32,
    pub supplied_ac: i32,
    pub included_class_bonus: i32,
    pub denied_dexterity: bool,
    pub traits: Vec<crate::combat::WeaponTrait>,
    pub source: String,
    pub actual_attack_and_defenses: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WeaponFinesseChoice {
    pub shield_check_penalty: u32,
    pub source: String,
}
