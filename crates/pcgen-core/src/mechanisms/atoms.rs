//! The 9-Atom `MechanismIR` basis.
//!
//! Every encounter mechanism — pools, sustained clocks, weighted concurrency slots,
//! multi-actor relational marks, open-hook riders, consent auras, monotonic timed
//! overlays, condition suppression masks, 4-hook roll modifiers, and 6-stage damage
//! transforms — composes strictly from these 9 orthogonal atoms.

use super::spec::{ActionEconomyCost, ConcurrencyGroupId, ConditionId, HookTag, PoolId};
use crate::abstract_values::{BypassFormula, DiceTerm};
use crate::coords::{AuraSourceKey, ChannelId};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// Channel modifier contributed by a mark, aura, or open rider.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ChannelDelta {
    pub channel: ChannelId,
    pub bonus_type: String,
    pub amount: i32,
}

impl ChannelDelta {
    pub fn new(channel: impl Into<ChannelId>, bonus_type: impl Into<String>, amount: i32) -> Self {
        Self {
            channel: channel.into(),
            bonus_type: bonus_type.into(),
            amount,
        }
    }
}

/// Reset cadence for a bounded [`PoolSpec`] atom.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum PoolResetCadence {
    #[default]
    Daily,
    Encounter,
    PerRound,
    Manual,
}

/// Whether a [`PoolSpec`] tracks discrete uses or divisible points (e.g. 3.5e Lay on Hands).
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum PoolKind {
    #[default]
    DiscreteUses,
    PointPool,
    RoundPool,
}

/// Atom 1: Bounded resource pool deduction / declaration.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct PoolSpec {
    pub pool_id: PoolId,
    pub max_charges: u32,
    pub spend_cost: u32,
    pub cadence: PoolResetCadence,
    pub kind: PoolKind,
    #[serde(default)]
    pub clamp_to_remaining: bool,
}

/// Replacement behavior when a [`ConcurrencySlot`] displaces an active occupant.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum ReplacePolicy {
    /// Immediately terminates the displaced occupant without triggering its linger duration
    /// (e.g. starting a new Bardic Performance skips Lingering Performance of the previous song).
    #[default]
    SkipLinger,
    /// Ceases the displaced occupant normally, allowing configured linger rounds and cease hooks.
    NormalCease,
}

/// Weighted concurrency slot evaluated against `ConcurrencyCap(group)`.
///
/// - When `cap == 1 && weight == 1`: radio auto-replace with no eviction prompt.
/// - When `cap >= 2` (or `occupied + weight > cap` with multiple occupants): requires explicit
///   [`super::spec::ParamSpec::EvictFromGroup`] eviction (e.g. Second/Third Judgment, Stance
///   Mastery, Brawler *Martial Flexibility*).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ConcurrencySlot {
    pub group: ConcurrencyGroupId,
    pub weight: u32,
    pub on_replace: ReplacePolicy,
}

impl ConcurrencySlot {
    pub fn new(
        group: impl Into<ConcurrencyGroupId>,
        weight: u32,
        on_replace: ReplacePolicy,
    ) -> Self {
        Self {
            group: group.into(),
            weight,
            on_replace,
        }
    }
}

/// Atom 2: Sustained toggle / ticking round clock with optional weighted concurrency.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ClockSpec {
    pub clock_id: String,
    pub display_name: String,
    pub max_duration_rounds: Option<u32>,
    pub upkeep_pool: Option<PoolId>,
    #[serde(default)]
    pub upkeep_cost_per_round: u32,
    #[serde(default)]
    pub linger_rounds: u32,
    pub concurrency: Option<ConcurrencySlot>,
    #[serde(default)]
    pub on_cease_conditions: Vec<ConditionId>,
}

/// Atom 3: Directed actor-to-actor mark keyed strictly by `(Source, Kind, Target)`.
///
/// Prevents multi-Paladin `UniqueBuff` collisions when two Paladins Smite the same boss.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct RelationalMarkSpec {
    pub kind: String,
    pub duration_rounds: Option<u32>,
    pub max_targets_per_source: u32,
    #[serde(default)]
    pub replace_oldest_on_exceed: bool,
    #[serde(default)]
    pub bypass_dr: bool,
    #[serde(default)]
    pub channel_deltas: Vec<ChannelDelta>,
    /// Optional per-target lockout cooldown in hours (e.g. `Some(24)` for Witch Hexes).
    pub target_cooldown_hours: Option<u32>,
}

/// Subscription trigger for an open-hook [`RiderHookSpec`] atom.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "trigger", rename_all = "snake_case")]
pub enum HookTrigger {
    /// Fires whenever any mechanism emits `hook_tag` (e.g. Mercies subscribing to `"lay_on_hands"`).
    InvokeHook { hook_tag: HookTag },
    /// Active while the actor sustains `clock_id` (e.g. Rage Powers subscribing to `"rage"`).
    SustainedActive { clock_id: String },
}

/// Effect payload applied by an open-hook rider.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "payload", rename_all = "snake_case")]
pub enum RiderPayload {
    CureConditions {
        conditions: Vec<ConditionId>,
    },
    ApplyCondition {
        condition: ConditionId,
        duration_rounds: Option<u32>,
    },
    AddChannelDeltas {
        deltas: Vec<ChannelDelta>,
    },
    GrantTempHp {
        pool_name: String,
        amount: i32,
    },
    ExtendMarkRounds {
        mark_kind: String,
        extra_rounds: u32,
    },
    AddDamageTransform {
        transform: DamageTransformSpec,
    },
    AddRollModifier {
        modifier: RollModifierSpec,
    },
}

/// Atom 4: Open rider subscribing to `InvokeHook` or `SustainedActive`, eliminating monolithic chains.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct RiderHookSpec {
    pub rider_id: String,
    pub label: String,
    pub trigger: HookTrigger,
    #[serde(default)]
    pub required_features: Vec<String>,
    pub payload: RiderPayload,
}

/// Atom 5: Projected area aura keyed by [`AuraSourceKey`] with optional recipient consent.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct AuraProjectionSpec {
    pub source_key: AuraSourceKey,
    pub radius_feet: u32,
    pub affects_self: bool,
    pub affects_allies: bool,
    pub affects_enemies: bool,
    /// `true` for consent-gated auras such as Skald *Inspired Rage*.
    pub requires_consent: bool,
    /// `true` when recipients with their own Rage class feature may select `UseOwnRageStats`.
    pub own_rage_override_allowed: bool,
    pub shared_clock_id: Option<String>,
    #[serde(default)]
    pub granted_deltas: Vec<ChannelDelta>,
    #[serde(default)]
    pub shared_rider_clocks: Vec<String>,
}

/// Atom 6: Encounter-timed dynamic overlay keyed by monotonic [`crate::coords::LeaseId`].
///
/// Covers Brawler *Martial Flexibility* sequential chains, independent Swift-action 10-round
/// leases, and *Paragon Surge* `daily_choice_lock`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct TimedOverlaySpec {
    pub overlay_kind: String,
    pub duration_rounds: u32,
    pub concurrency: Option<ConcurrencySlot>,
    /// Maximum sequential choices bound in a single lease (e.g. `1..=3` for Martial Flexibility).
    pub max_chain_len: u32,
    /// When `true`, concurrent leases in this kind coexist under independent `LeaseId`s up to cap.
    pub allow_independent_lease: bool,
    /// Optional daily-lock bucket key (e.g. `Some("paragon_surge")`).
    pub daily_choice_lock_key: Option<String>,
    pub action_cost: ActionEconomyCost,
    #[serde(default)]
    pub catalog_key: String,
}

/// Condition mutation operation for [`ConditionEffectSpec`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum ConditionOperation {
    Apply {
        condition: ConditionId,
        duration_rounds: Option<u32>,
        source: String,
        stack_escalation: Option<ConditionId>,
    },
    Remove {
        conditions: Vec<ConditionId>,
    },
    /// Temporarily suppresses matching conditions without deleting them (*Unbreakable Heart*,
    /// *Remove Fear*, *Death Ward*).
    SuppressMask {
        mask_id: String,
        suppressed_conditions: BTreeSet<ConditionId>,
        duration_rounds: Option<u32>,
        source: String,
    },
}

/// Atom 7: Condition application, cure, or non-destructive suppression mask.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ConditionEffectSpec {
    pub operation: ConditionOperation,
    pub applies_to_target: bool,
}

/// Pre-roll d20 pool policy for Stage 1 of the 4-hook roll pipeline.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum RollPoolPolicy {
    #[default]
    Normal,
    /// Fortune / Luck: roll 2d20, take highest.
    RollTwiceTakeHighest,
    /// Misfortune / Pugwampi: roll 2d20, take lowest.
    RollTwiceTakeLowest,
    /// Generalized N-die pool keeping either highest or lowest.
    RollMulti { count: u8, take_highest: bool },
}

/// Post-roll interrupt kind for Stage 4 of the 4-hook roll pipeline.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "interrupt", rename_all = "snake_case")]
pub enum PostRollInterruptKind {
    /// Once-only reroll strictly enforcing the d20 "never reroll a reroll" law.
    OnceOnlyReroll { must_take_second: bool, bonus: i32 },
    /// Swashbuckler *Opportune Parry* (and optional *Riposte*): opposed attack roll vs incoming attack.
    OpportuneParry {
        parry_attack_bonus: i32,
        size_diff_penalty: i32,
        riposte_on_success: bool,
    },
    /// *Deflect Arrows*: automatic ranged-attack negation when a hand is free.
    DeflectArrows { requires_free_hand: bool },
}

/// Stage-specific modifier hooked into the 4-hook roll pipeline.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "stage", rename_all = "snake_case")]
pub enum RollHookStage {
    PreRollPool {
        policy: RollPoolPolicy,
    },
    ConcealmentGate {
        base_miss_chance_percent: u8,
        /// *Blind-Fight*: reroll melee miss chance once on failure.
        reroll_miss_on_fail: bool,
        /// *Improved Precise Shot*: ignore concealment less than total (`< 50%` and `!total_concealment`).
        ignore_non_total_concealment: bool,
        total_concealment: bool,
    },
    RollDelta {
        channel: ChannelId,
        delta: i32,
        bonus_type: String,
    },
    PostRollInterrupt {
        kind: PostRollInterruptKind,
    },
}

/// Atom 8: Declarative modifier hooking into the canonical 4-hook roll pipeline.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct RollModifierSpec {
    pub modifier_id: String,
    pub stage: RollHookStage,
}

/// Canonical damage category tag for vulnerability, immunity, absorb, DR, and energy resist.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum DamageKindTag {
    #[default]
    Physical,
    Fire,
    Cold,
    Acid,
    Electricity,
    Sonic,
    Force,
    Positive,
    Negative,
    Precision,
    Untyped,
}

impl DamageKindTag {
    /// True if this damage kind is subject to Energy Resistance / Energy Absorption.
    pub const fn is_energy(self) -> bool {
        matches!(
            self,
            Self::Fire | Self::Cold | Self::Acid | Self::Electricity | Self::Sonic
        )
    }

    /// True if this damage kind is subject to physical Damage Reduction (`DR`).
    pub const fn is_physical(self) -> bool {
        matches!(self, Self::Physical)
    }
}

/// Save mitigation rule for Stage 2 of the 6-stage damage pipeline.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum SaveDamageEffect {
    #[default]
    None,
    Half,
    Negate,
    Evasion,
    ImprovedEvasion,
    Mettle,
}

/// Physical Damage Reduction entry evaluated via [`BypassFormula`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct DrRule {
    pub amount: u32,
    pub bypass: BypassFormula,
}

impl DrRule {
    pub fn new(amount: u32, bypass: BypassFormula) -> Self {
        Self { amount, bypass }
    }
}

/// Energy resistance entry for Stage 5 of the 6-stage damage pipeline.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct EnergyResistRule {
    pub energy: DamageKindTag,
    pub amount: u32,
}

/// Edition-exact Rage hit-point buffer model for Stage 6 of the damage pipeline.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "snake_case")]
pub enum RageHpMode {
    /// 3.5e / PF1 Core Barbarian Rage: CON increase raises current & max HP; ending Rage
    /// drops both by `con_hp_bonus`, which can drop a wounded barbarian into lethal negatives.
    ConBonusLethalDrop { con_hp_bonus: i32 },
    /// PF1 Unchained Barbarian Rage: grants temporary HP absorbed first; ending Rage removes
    /// only unspent temporary HP with zero sudden-death drop.
    UnchainedTempHp { temp_hp_grant: i32 },
}

/// Stage-specific transformation hooked into the canonical 6-stage damage pipeline.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "stage", rename_all = "snake_case")]
pub enum DamageStageHook {
    RawDice {
        term: DiceTerm,
        empowered: bool,
        maximized: bool,
        damage_kind: DamageKindTag,
        #[serde(default)]
        bypass_traits: BTreeSet<String>,
        #[serde(default)]
        weapon_enhancement: i32,
    },
    SaveMitigation {
        save_kind: String,
        dc: i32,
        effect: SaveDamageEffect,
    },
    Vulnerability {
        damage_kind: DamageKindTag,
    },
    ImmunityOrAbsorb {
        damage_kind: DamageKindTag,
        immune: bool,
        absorb_pool: u32,
    },
    DrOrEnergyResist {
        dr: Option<DrRule>,
        energy_resist: Option<EnergyResistRule>,
    },
    DamageSplit {
        linked_actor_id: String,
        fraction_numerator: u32,
        fraction_denominator: u32,
        label: String,
    },
    HpBufferPolicy {
        rage_hp_mode: RageHpMode,
    },
}

/// Atom 9: Declarative transformation hooking into the canonical 6-stage damage pipeline.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct DamageTransformSpec {
    pub transform_id: String,
    pub stage: DamageStageHook,
}

/// The complete 9-atom `MechanismIR` sum type.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "atom", rename_all = "snake_case")]
pub enum MechanismAtom {
    Pool(PoolSpec),
    Clock(ClockSpec),
    RelationalMark(RelationalMarkSpec),
    OpenRider(RiderHookSpec),
    AuraProjection(AuraProjectionSpec),
    TimedOverlay(TimedOverlaySpec),
    ConditionEffect(ConditionEffectSpec),
    RollModifier(RollModifierSpec),
    DamageTransform(DamageTransformSpec),
}
