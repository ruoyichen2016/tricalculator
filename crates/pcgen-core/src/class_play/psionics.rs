//! Psionic focus/reserve/drain, native powers, Lurk augments/powers, Divine Mind, Ardent, and psionic mantles/auras.
use super::StunningFistStun;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

define_play_section! {
    /// Psionic focus/reserve/drain, native powers, Lurk augments/powers, Divine Mind, Ardent, and psionic mantles/auras.
    pub struct PsionicsPlay {
        pub psionic_reserve: Option<crate::magic::PsionicReserve>,
        pub psionic_focus: Option<crate::magic::PsionicFocus>,
        pub psionic_focus_attempts: Vec<crate::magic::PsionicFocusAttempt>,
        pub external_psionic_focus: BTreeMap<String, ExternalPsionicFocus>,
        pub power_manifester_resources: BTreeMap<String, crate::consumption_aura::PowerManifesterResources>,
        pub psionic_drain_choices: BTreeMap<String, PsionicDrainChoices>,
        pub psionic_level_losses: Vec<PsionicLevelLoss>,
        pub paid_power_attempts: BTreeMap<String, crate::consumption_aura::PaidPowerAttempt>,
        pub native_power_attempts: BTreeMap<String, crate::native_powers::NativePowerAttempt>,
        pub native_power_effects: BTreeMap<String, crate::native_powers::NativePowerEffect>,
        pub native_power_suppressions: BTreeMap<String, crate::native_powers::NativePowerSuppression>,
        pub native_power_turns: BTreeMap<String, u64>,
        pub lurk_power_drain: Option<LurkPowerDrain>,
        pub lurk_stygian: Option<LurkStygian>,
        pub lurk_drained_points: Vec<LurkDrainedPoints>,
        pub lurk_point_payments: Vec<LurkPointPayment>,
        pub lurk_power_costs: BTreeMap<String, LurkPowerCost>,
        pub lurk_solid_strike: Option<LurkSolidStrike>,
        pub lurk_mental_assault: Option<LurkMentalAssault>,
        pub lurk_ghost_touch: Option<LurkGhostTouch>,
        pub lurk_ignore_concealment: Option<LurkIgnoreConcealment>,
        pub lurk_deceptive_strike: Option<LurkDeceptiveStrike>,
        pub lurk_planar_attack: Option<LurkPlanarAttack>,
        pub lurk_unfocusing: Option<LurkUnfocusing>,
        pub lurk_stunning: Option<LurkStunning>,
        pub lurk_synaptic: Option<LurkSynaptic>,
        pub synaptic_blocks: Vec<SynapticBlock>,
        pub lurk_stuns: Vec<StunningFistStun>,
        pub lurk_deceptive_defenses: BTreeMap<String, LurkDeceptiveDefense>,
        pub lurk_aligned_attack: Option<LurkAlignedAttack>,
        pub lurk_sneak_undead: Option<LurkSneakUndead>,
        pub lurk_sneak_constructs: Option<LurkSneakConstructs>,
        pub lurk_extra_sneak: Option<LurkExtraSneak>,
        pub lurk_powers: BTreeMap<u32, crate::lurk::PowerAcquisition>,
        pub divine_mind_power_costs: BTreeMap<String, LurkPowerCost>,
        pub divine_mind_auras: Option<crate::magic::DivineMindAuraState>,
        pub justice_attacks: Vec<crate::magic::JusticeAttackRecord>,
        pub planar_aura_locations: BTreeMap<String, crate::magic::PlanarAuraLocation>,
        pub death_aura_observations: BTreeMap<String, crate::magic::DeathAuraObservation>,
        pub aura_mindlink_exchanges: BTreeMap<String, crate::magic::AuraMindlinkExchange>,
        pub divine_mind_aura_healing: Vec<crate::magic::DivineMindAuraHealing>,
        pub divine_mind_force_grants: Vec<crate::magic::DivineMindForceGrant>,
        pub energy_mantle_resistance: Vec<crate::magic::EnergyMantleResistance>,
        pub physical_power_boosts: Vec<crate::magic::PhysicalPowerBoost>,
        pub divine_mind_sense: Option<crate::magic::LightDarknessSense>,
        pub divine_mind_sense_acquisition: Option<crate::magic::DivineMindSenseAcquisition>,
        pub ardent_sense: Option<crate::ardent::ArdentSense>,
        pub time_mantle_damage: BTreeMap<String, crate::magic::TimeMantleDelayedDamage>,
        pub pain_mantle_uses: Vec<crate::pain_mantle::PainMantleUse>,
        pub fate_mantle_uses: Vec<crate::fate_granted::FateMantleUse>,
        pub fate_mantle_melee: Option<crate::fate_granted::FateMeleeDeclaration>,
        pub fate_mantle_concentration: Option<crate::fate_granted::FateConcentrationDeclaration>,
        pub fate_mental_checks: Vec<crate::fate_granted::FateMentalCheck>,
        pub fate_aura_days: Vec<crate::magic::FateAuraDay>,
        pub fate_aura_pending: BTreeMap<String, crate::magic::FateAuraDeclaration>,
        pub fate_aura_uses: Vec<crate::magic::FateAuraUse>,
        pub physical_power_checks: BTreeMap<String, crate::magic::PhysicalPowerCheckOutcome>,
        pub divine_mind_knowledge_checks: BTreeMap<String, crate::magic::DivineMindKnowledgeOutcome>,
        pub divine_mind_source_alignments: BTreeMap<String, crate::magic::DivineMindSourceAlignment>,
        pub divine_mind_resistance_baselines: BTreeMap<String, crate::magic::DivineMindResistanceBaseline>,
        pub divine_mind_fall: Option<crate::magic::DivineMindFall>,
        pub divine_mind_grace_baseline: Option<(i32, String)>,
        pub divine_mind_atonements: Vec<crate::magic::DivineMindAtonement>,
        pub divine_mind_ally_attacks: BTreeMap<String, crate::magic::DivineMindAllyWeaponOutcome>,
        pub divine_mind_perception_checks: BTreeMap<String, crate::magic::DivineMindPerceptionOutcome>,
        pub divine_mind_time_save_baselines: BTreeMap<String, crate::magic::DivineMindTimeSaveBaseline>,
        pub divine_mind_aura_meditations: Vec<crate::magic::DivineMindAuraMeditation>,
        pub divine_mind_aura_suppression: Option<(u64, String)>,
        pub consumption_wound_uses: Vec<crate::consumption_mantle::ConsumptionWoundUse>,
        pub corruption_aura_check: Option<crate::corruption_aura::CorruptionAuraCheck>,
        pub corruption_aura_outcomes: BTreeMap<String, crate::corruption_aura::CorruptionAuraOutcome>,
        pub corruption_sla_attempts: BTreeMap<String, crate::corruption_aura::CorruptionSlaAttempt>,
        pub repose_declaration: Option<crate::repose::ReposeDeclaration>,
        pub repose_uses: Vec<crate::repose::ReposeUse>,
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LurkExtraSneak {
    pub activated_turn: Option<u64>,
    pub expires: u64,
    pub power_points: u32,
    pub dice: u32,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LurkSolidStrike {
    #[serde(default)]
    pub activated_turn: Option<u64>,
    pub started: u64,
    pub expires: u64,
    pub power_points: u32,
    pub damage: i32,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LurkMentalAssault {
    pub activated_turn: Option<u64>,
    pub expires: u64,
    pub power_points: u32,
    pub ability: String,
    pub damage: u32,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExternalPsionicFocus {
    pub focused: bool,
    #[serde(default)]
    pub available: Option<u32>,
    pub seconds: u64,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SynapticBlock {
    pub target: String,
    pub expires: u64,
    pub ends_on_turn: Option<u64>,
    pub source: String,
}

impl SynapticBlock {
    /// Preserve a captured turn boundary if encounter tracking is temporarily absent.
    pub fn active(&self, seconds: u64, current_turn: Option<u64>) -> bool {
        self.ends_on_turn.map_or(self.expires > seconds, |end| {
            current_turn.is_none_or(|turn| turn < end)
        })
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LurkSynaptic {
    pub activated_turn: Option<u64>,
    pub expires: u64,
    pub power_points: u32,
    pub source: String,
    pub save: Option<LurkUnfocusingSave>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LurkStunning {
    pub activated_turn: Option<u64>,
    pub expires: u64,
    pub power_points: u32,
    pub source: String,
    pub save: Option<LurkStunningSave>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LurkStunningSave {
    pub target: String,
    pub seconds: u64,
    pub die: u32,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LurkUnfocusing {
    pub activated_turn: Option<u64>,
    pub expires: u64,
    pub power_points: u32,
    pub source: String,
    pub save: Option<LurkUnfocusingSave>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LurkUnfocusingSave {
    pub target: String,
    pub seconds: u64,
    pub die: u32,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LurkPlanarAttack {
    pub activated_turn: Option<u64>,
    pub expires: u64,
    pub power_points: u32,
    pub alignment: String,
    pub source: String,
    pub roll: Option<LurkPlanarRoll>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LurkPlanarRoll {
    pub target: String,
    pub seconds: u64,
    pub alignment: String,
    pub dice: Vec<u32>,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LurkDeceptiveStrike {
    pub activated_turn: Option<u64>,
    pub expires: u64,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LurkDeceptiveDefense {
    pub seconds: u64,
    pub normal_ac: i32,
    pub included_dodge: i32,
    pub uncanny_dodge: bool,
    pub effective_rogue_level: u32,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LurkIgnoreConcealment {
    pub activated_turn: Option<u64>,
    pub expires: u64,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LurkGhostTouch {
    pub activated_turn: Option<u64>,
    pub expires: u64,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LurkAlignedAttack {
    pub activated_turn: Option<u64>,
    pub expires: u64,
    pub alignment: String,
    pub owner_alignment: String,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LurkSneakConstructs {
    pub activated_turn: Option<u64>,
    pub expires: u64,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LurkSneakUndead {
    pub activated_turn: Option<u64>,
    pub expires: u64,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LurkPowerDrain {
    pub activated_turn: u64,
    pub expires: u64,
    pub greater: bool,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LurkDrainedPoints {
    pub target: String,
    pub remaining: u32,
    pub drained: u32,
    pub usable_turn: u64,
    pub seconds: u64,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LurkStygian {
    pub activated_turn: u64,
    pub expires: u64,
    pub power_points: u32,
    pub source: String,
    pub impact: Option<LurkStygianImpact>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LurkStygianImpact {
    pub target: String,
    pub seconds: u64,
    pub die: u32,
    pub resistance_passed: bool,
    pub source: String,
    #[serde(default)]
    pub resistance_check: Option<LurkStygianResistanceCheck>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LurkStygianResistanceCheck {
    pub resistance: u32,
    pub die: u32,
    pub native_lurk_manifester_level: u32,
    pub total: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LurkPointPayment {
    pub seconds: u64,
    pub turn: Option<u64>,
    pub purpose: String,
    pub ordinary_paid: u32,
    pub temporary_paid: u32,
    pub allocations: Vec<LurkPointAllocation>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LurkPointAllocation {
    pub pool_index: usize,
    pub amount: u32,
    pub before: u32,
    pub after: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PsionicDrainChoices {
    pub resources: Vec<String>,
    pub seconds: u64,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PsionicLevelLoss {
    pub target: String,
    pub resource: String,
    pub power: String,
    pub power_level: u32,
    pub points_lost: u32,
    pub expires: u64,
    pub source: String,
    pub choice_source: String,
    pub ended: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LurkPowerCost {
    pub points: u32,
    pub source: String,
}
