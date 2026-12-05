//! Exhaustive canonical fingerprint encoders for the 9-atom `MechanismIR`
//! and 8-table [`crate::encounter_ledger::EncounterLedger`].
//!
//! Zero `Debug` formatting is used anywhere in this module. Every struct
//! is exhaustively destructured and every enum is exhaustively matched so adding
//! any new semantic field or variant causes a compile error until hashed.

use super::atoms::{
    AuraProjectionSpec, ChannelDelta, ClockSpec, ConcurrencySlot, ConditionEffectSpec,
    ConditionOperation, DamageKindTag, DamageStageHook, DamageTransformSpec, DrRule,
    EnergyResistRule, HookTrigger, MechanismAtom, PoolKind, PoolResetCadence, PoolSpec,
    PostRollInterruptKind, RageHpMode, RelationalMarkSpec, ReplacePolicy, RiderHookSpec,
    RiderPayload, RollHookStage, RollModifierSpec, RollPoolPolicy, SaveDamageEffect,
    TimedOverlaySpec,
};
use super::spec::{
    ActionEconomyCost, ActorId, AuraConsent, ChoiceItem, ConcurrencyGroupId, ConditionId,
    DecisionSlotSpec, HookTag, MechanismId, MechanismSpec, ParamSpec, PoolId, RebindCadence,
};
use crate::abstract_values::{BypassFormula, DiceTerm};
use crate::coords::{AuraSourceKey, ChannelId, LeaseId};
use crate::encounter_ledger::{
    ActiveAuraState, ActiveCondition, ActorConditionState, AuraConsentKey, ClockInstanceKey,
    ConcurrencyCapKey, ConditionSuppressionMask, CooldownLockout, DailyChoiceLockKey,
    EncounterClock, EncounterLedger, LockoutKey, PoolKey, PoolState, RelationalMarkKey,
    RelationalMarkState, SustainedClockState, TempHpEntry, TimedOverlayLease,
};
use crate::fingerprint::FingerprintHasher;
use std::collections::{BTreeMap, BTreeSet};

/// Exhaustive canonical byte-stream encoder for `mechanisms` and `encounter_ledger` types.
pub trait CanonicalHash {
    fn canonical_hash(&self, hasher: &mut FingerprintHasher);
}

impl<T: CanonicalHash + ?Sized> CanonicalHash for &T {
    fn canonical_hash(&self, hasher: &mut FingerprintHasher) {
        (**self).canonical_hash(hasher);
    }
}

impl CanonicalHash for str {
    fn canonical_hash(&self, hasher: &mut FingerprintHasher) {
        hasher.write_str(self);
    }
}

impl CanonicalHash for String {
    fn canonical_hash(&self, hasher: &mut FingerprintHasher) {
        hasher.write_str(self);
    }
}

impl CanonicalHash for bool {
    fn canonical_hash(&self, hasher: &mut FingerprintHasher) {
        hasher.write_bool(*self);
    }
}

impl CanonicalHash for u8 {
    fn canonical_hash(&self, hasher: &mut FingerprintHasher) {
        hasher.write_u32(u32::from(*self));
    }
}

impl CanonicalHash for u32 {
    fn canonical_hash(&self, hasher: &mut FingerprintHasher) {
        hasher.write_u32(*self);
    }
}

impl CanonicalHash for u64 {
    fn canonical_hash(&self, hasher: &mut FingerprintHasher) {
        hasher.write_u64(*self);
    }
}

impl CanonicalHash for i32 {
    fn canonical_hash(&self, hasher: &mut FingerprintHasher) {
        hasher.write_i32(*self);
    }
}

impl CanonicalHash for i64 {
    fn canonical_hash(&self, hasher: &mut FingerprintHasher) {
        hasher.write_i64(*self);
    }
}

impl CanonicalHash for ChannelId {
    fn canonical_hash(&self, hasher: &mut FingerprintHasher) {
        hasher.write_channel_id(self);
    }
}

impl CanonicalHash for AuraSourceKey {
    fn canonical_hash(&self, hasher: &mut FingerprintHasher) {
        hasher.write_aura_source_key(self);
    }
}

impl CanonicalHash for LeaseId {
    fn canonical_hash(&self, hasher: &mut FingerprintHasher) {
        hasher.write_lease_id(*self);
    }
}

impl CanonicalHash for DiceTerm {
    fn canonical_hash(&self, hasher: &mut FingerprintHasher) {
        hasher.write_dice_term(*self);
    }
}

impl CanonicalHash for BypassFormula {
    fn canonical_hash(&self, hasher: &mut FingerprintHasher) {
        hasher.write_bypass_formula(self);
    }
}

impl<T: CanonicalHash> CanonicalHash for Option<T> {
    fn canonical_hash(&self, hasher: &mut FingerprintHasher) {
        match self {
            None => hasher.write_tag("Option::None"),
            Some(v) => {
                hasher.write_tag("Option::Some");
                v.canonical_hash(hasher);
            }
        }
    }
}

impl<T: CanonicalHash> CanonicalHash for [T] {
    fn canonical_hash(&self, hasher: &mut FingerprintHasher) {
        hasher.write_tag("Slice");
        hasher.write_u64(self.len() as u64);
        for item in self {
            item.canonical_hash(hasher);
        }
    }
}

impl<T: CanonicalHash> CanonicalHash for Vec<T> {
    fn canonical_hash(&self, hasher: &mut FingerprintHasher) {
        self.as_slice().canonical_hash(hasher);
    }
}

impl<T: CanonicalHash> CanonicalHash for BTreeSet<T> {
    fn canonical_hash(&self, hasher: &mut FingerprintHasher) {
        hasher.write_tag("BTreeSet");
        hasher.write_u64(self.len() as u64);
        for item in self {
            item.canonical_hash(hasher);
        }
    }
}

impl<K: CanonicalHash, V: CanonicalHash> CanonicalHash for BTreeMap<K, V> {
    fn canonical_hash(&self, hasher: &mut FingerprintHasher) {
        hasher.write_tag("BTreeMap");
        hasher.write_u64(self.len() as u64);
        for (key, value) in self {
            key.canonical_hash(hasher);
            value.canonical_hash(hasher);
        }
    }
}

macro_rules! hash_newtype_id {
    ($ty:ident) => {
        impl CanonicalHash for $ty {
            fn canonical_hash(&self, hasher: &mut FingerprintHasher) {
                hasher.write_tag(stringify!($ty));
                hasher.write_str(self.as_str());
            }
        }
    };
}

macro_rules! hash_struct {
    ($ty:ident { $($field:ident),+ $(,)? }) => {
        impl CanonicalHash for $ty {
            fn canonical_hash(&self, hasher: &mut FingerprintHasher) {
                let Self { $($field),+ } = self;
                hasher.write_tag(concat!("struct:", stringify!($ty)));
                $(
                    hasher.write_tag(concat!("field:", stringify!($field)));
                    $field.canonical_hash(hasher);
                )+
                hasher.write_tag(concat!("end:", stringify!($ty)));
            }
        }
    };
}

macro_rules! hash_unit_enum {
    ($ty:ident { $($var:ident),+ $(,)? }) => {
        impl CanonicalHash for $ty {
            fn canonical_hash(&self, hasher: &mut FingerprintHasher) {
                match self {
                    $(
                        Self::$var => {
                            hasher.write_tag(concat!(stringify!($ty), "::", stringify!($var)));
                        }
                    )+
                }
            }
        }
    };
}

// ---------------------------------------------------------------------------
// spec.rs
// ---------------------------------------------------------------------------

hash_newtype_id!(MechanismId);
hash_newtype_id!(ActorId);
hash_newtype_id!(ConcurrencyGroupId);
hash_newtype_id!(PoolId);
hash_newtype_id!(ConditionId);
hash_newtype_id!(HookTag);

hash_unit_enum!(ActionEconomyCost {
    Free,
    Immediate,
    Swift,
    Move,
    Standard,
    FullRound,
    NonAction,
});

hash_unit_enum!(RebindCadence {
    BuildPermanent,
    DailyRest,
    EncounterTimed,
});

hash_unit_enum!(AuraConsent {
    AcceptExternal,
    UseOwnRageStats,
    Decline,
});

hash_struct!(ChoiceItem {
    value,
    label,
    summary,
    prerequisites,
});

impl CanonicalHash for ParamSpec {
    fn canonical_hash(&self, hasher: &mut FingerprintHasher) {
        match self {
            Self::TargetActor {
                name,
                label,
                required,
                allow_self,
            } => {
                hasher.write_tag("ParamSpec::TargetActor");
                name.canonical_hash(hasher);
                label.canonical_hash(hasher);
                required.canonical_hash(hasher);
                allow_self.canonical_hash(hasher);
            }
            Self::EvictFromGroup {
                name,
                label,
                group,
                required_weight,
            } => {
                hasher.write_tag("ParamSpec::EvictFromGroup");
                name.canonical_hash(hasher);
                label.canonical_hash(hasher);
                group.canonical_hash(hasher);
                required_weight.canonical_hash(hasher);
            }
            Self::AuraConsent {
                name,
                label,
                source_key,
                allow_own_rage_stats,
            } => {
                hasher.write_tag("ParamSpec::AuraConsent");
                name.canonical_hash(hasher);
                label.canonical_hash(hasher);
                source_key.canonical_hash(hasher);
                allow_own_rage_stats.canonical_hash(hasher);
            }
            Self::FlexChoiceChain {
                name,
                label,
                catalog_key,
                max_choices,
                daily_lock_key,
            } => {
                hasher.write_tag("ParamSpec::FlexChoiceChain");
                name.canonical_hash(hasher);
                label.canonical_hash(hasher);
                catalog_key.canonical_hash(hasher);
                max_choices.canonical_hash(hasher);
                daily_lock_key.canonical_hash(hasher);
            }
            Self::Integer {
                name,
                label,
                min,
                max,
                default_value,
            } => {
                hasher.write_tag("ParamSpec::Integer");
                name.canonical_hash(hasher);
                label.canonical_hash(hasher);
                min.canonical_hash(hasher);
                max.canonical_hash(hasher);
                default_value.canonical_hash(hasher);
            }
            Self::Boolean {
                name,
                label,
                default_checked,
            } => {
                hasher.write_tag("ParamSpec::Boolean");
                name.canonical_hash(hasher);
                label.canonical_hash(hasher);
                default_checked.canonical_hash(hasher);
            }
            Self::Select {
                name,
                label,
                options,
                required,
            } => {
                hasher.write_tag("ParamSpec::Select");
                name.canonical_hash(hasher);
                label.canonical_hash(hasher);
                options.canonical_hash(hasher);
                required.canonical_hash(hasher);
            }
        }
    }
}

hash_struct!(DecisionSlotSpec {
    slot_id,
    label,
    prompt,
    cadence,
    count,
    distinct_from,
    allow_unbound_no_op,
    options,
});

hash_struct!(MechanismSpec {
    id,
    name,
    description,
    action_cost,
    emits_invoke_hooks,
    required_features,
    params,
    atoms,
});

// ---------------------------------------------------------------------------
// atoms.rs
// ---------------------------------------------------------------------------

hash_struct!(ChannelDelta {
    channel,
    bonus_type,
    amount,
});

hash_unit_enum!(PoolResetCadence {
    Daily,
    Encounter,
    PerRound,
    Manual,
});

hash_unit_enum!(PoolKind {
    DiscreteUses,
    PointPool,
    RoundPool,
});

hash_struct!(PoolSpec {
    pool_id,
    max_charges,
    spend_cost,
    cadence,
    kind,
    clamp_to_remaining,
});

hash_unit_enum!(ReplacePolicy {
    SkipLinger,
    NormalCease,
});

hash_struct!(ConcurrencySlot {
    group,
    weight,
    on_replace,
});

hash_struct!(ClockSpec {
    clock_id,
    display_name,
    max_duration_rounds,
    upkeep_pool,
    upkeep_cost_per_round,
    linger_rounds,
    concurrency,
    on_cease_conditions,
});

hash_struct!(RelationalMarkSpec {
    kind,
    duration_rounds,
    max_targets_per_source,
    replace_oldest_on_exceed,
    bypass_dr,
    channel_deltas,
    target_cooldown_hours,
});

impl CanonicalHash for HookTrigger {
    fn canonical_hash(&self, hasher: &mut FingerprintHasher) {
        match self {
            Self::InvokeHook { hook_tag } => {
                hasher.write_tag("HookTrigger::InvokeHook");
                hook_tag.canonical_hash(hasher);
            }
            Self::SustainedActive { clock_id } => {
                hasher.write_tag("HookTrigger::SustainedActive");
                clock_id.canonical_hash(hasher);
            }
        }
    }
}

impl CanonicalHash for RiderPayload {
    fn canonical_hash(&self, hasher: &mut FingerprintHasher) {
        match self {
            Self::CureConditions { conditions } => {
                hasher.write_tag("RiderPayload::CureConditions");
                conditions.canonical_hash(hasher);
            }
            Self::ApplyCondition {
                condition,
                duration_rounds,
            } => {
                hasher.write_tag("RiderPayload::ApplyCondition");
                condition.canonical_hash(hasher);
                duration_rounds.canonical_hash(hasher);
            }
            Self::AddChannelDeltas { deltas } => {
                hasher.write_tag("RiderPayload::AddChannelDeltas");
                deltas.canonical_hash(hasher);
            }
            Self::GrantTempHp { pool_name, amount } => {
                hasher.write_tag("RiderPayload::GrantTempHp");
                pool_name.canonical_hash(hasher);
                amount.canonical_hash(hasher);
            }
            Self::ExtendMarkRounds {
                mark_kind,
                extra_rounds,
            } => {
                hasher.write_tag("RiderPayload::ExtendMarkRounds");
                mark_kind.canonical_hash(hasher);
                extra_rounds.canonical_hash(hasher);
            }
            Self::AddDamageTransform { transform } => {
                hasher.write_tag("RiderPayload::AddDamageTransform");
                transform.canonical_hash(hasher);
            }
            Self::AddRollModifier { modifier } => {
                hasher.write_tag("RiderPayload::AddRollModifier");
                modifier.canonical_hash(hasher);
            }
        }
    }
}

hash_struct!(RiderHookSpec {
    rider_id,
    label,
    trigger,
    required_features,
    payload,
});

hash_struct!(AuraProjectionSpec {
    source_key,
    radius_feet,
    affects_self,
    affects_allies,
    affects_enemies,
    requires_consent,
    own_rage_override_allowed,
    shared_clock_id,
    granted_deltas,
    shared_rider_clocks,
});

hash_struct!(TimedOverlaySpec {
    overlay_kind,
    duration_rounds,
    concurrency,
    max_chain_len,
    allow_independent_lease,
    daily_choice_lock_key,
    action_cost,
    catalog_key,
});

impl CanonicalHash for ConditionOperation {
    fn canonical_hash(&self, hasher: &mut FingerprintHasher) {
        match self {
            Self::Apply {
                condition,
                duration_rounds,
                source,
                stack_escalation,
            } => {
                hasher.write_tag("ConditionOperation::Apply");
                condition.canonical_hash(hasher);
                duration_rounds.canonical_hash(hasher);
                source.canonical_hash(hasher);
                stack_escalation.canonical_hash(hasher);
            }
            Self::Remove { conditions } => {
                hasher.write_tag("ConditionOperation::Remove");
                conditions.canonical_hash(hasher);
            }
            Self::SuppressMask {
                mask_id,
                suppressed_conditions,
                duration_rounds,
                source,
            } => {
                hasher.write_tag("ConditionOperation::SuppressMask");
                mask_id.canonical_hash(hasher);
                suppressed_conditions.canonical_hash(hasher);
                duration_rounds.canonical_hash(hasher);
                source.canonical_hash(hasher);
            }
        }
    }
}

hash_struct!(ConditionEffectSpec {
    operation,
    applies_to_target,
});

impl CanonicalHash for RollPoolPolicy {
    fn canonical_hash(&self, hasher: &mut FingerprintHasher) {
        match self {
            Self::Normal => hasher.write_tag("RollPoolPolicy::Normal"),
            Self::RollTwiceTakeHighest => hasher.write_tag("RollPoolPolicy::RollTwiceTakeHighest"),
            Self::RollTwiceTakeLowest => hasher.write_tag("RollPoolPolicy::RollTwiceTakeLowest"),
            Self::RollMulti {
                count,
                take_highest,
            } => {
                hasher.write_tag("RollPoolPolicy::RollMulti");
                count.canonical_hash(hasher);
                take_highest.canonical_hash(hasher);
            }
        }
    }
}

impl CanonicalHash for PostRollInterruptKind {
    fn canonical_hash(&self, hasher: &mut FingerprintHasher) {
        match self {
            Self::OnceOnlyReroll {
                must_take_second,
                bonus,
            } => {
                hasher.write_tag("PostRollInterruptKind::OnceOnlyReroll");
                must_take_second.canonical_hash(hasher);
                bonus.canonical_hash(hasher);
            }
            Self::OpportuneParry {
                parry_attack_bonus,
                size_diff_penalty,
                riposte_on_success,
            } => {
                hasher.write_tag("PostRollInterruptKind::OpportuneParry");
                parry_attack_bonus.canonical_hash(hasher);
                size_diff_penalty.canonical_hash(hasher);
                riposte_on_success.canonical_hash(hasher);
            }
            Self::DeflectArrows { requires_free_hand } => {
                hasher.write_tag("PostRollInterruptKind::DeflectArrows");
                requires_free_hand.canonical_hash(hasher);
            }
        }
    }
}

impl CanonicalHash for RollHookStage {
    fn canonical_hash(&self, hasher: &mut FingerprintHasher) {
        match self {
            Self::PreRollPool { policy } => {
                hasher.write_tag("RollHookStage::PreRollPool");
                policy.canonical_hash(hasher);
            }
            Self::ConcealmentGate {
                base_miss_chance_percent,
                reroll_miss_on_fail,
                ignore_non_total_concealment,
                total_concealment,
            } => {
                hasher.write_tag("RollHookStage::ConcealmentGate");
                base_miss_chance_percent.canonical_hash(hasher);
                reroll_miss_on_fail.canonical_hash(hasher);
                ignore_non_total_concealment.canonical_hash(hasher);
                total_concealment.canonical_hash(hasher);
            }
            Self::RollDelta {
                channel,
                delta,
                bonus_type,
            } => {
                hasher.write_tag("RollHookStage::RollDelta");
                channel.canonical_hash(hasher);
                delta.canonical_hash(hasher);
                bonus_type.canonical_hash(hasher);
            }
            Self::PostRollInterrupt { kind } => {
                hasher.write_tag("RollHookStage::PostRollInterrupt");
                kind.canonical_hash(hasher);
            }
        }
    }
}

hash_struct!(RollModifierSpec { modifier_id, stage });

hash_unit_enum!(DamageKindTag {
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
});

hash_unit_enum!(SaveDamageEffect {
    None,
    Half,
    Negate,
    Evasion,
    ImprovedEvasion,
    Mettle,
});

hash_struct!(DrRule { amount, bypass });

hash_struct!(EnergyResistRule { energy, amount });

impl CanonicalHash for RageHpMode {
    fn canonical_hash(&self, hasher: &mut FingerprintHasher) {
        match self {
            Self::ConBonusLethalDrop { con_hp_bonus } => {
                hasher.write_tag("RageHpMode::ConBonusLethalDrop");
                con_hp_bonus.canonical_hash(hasher);
            }
            Self::UnchainedTempHp { temp_hp_grant } => {
                hasher.write_tag("RageHpMode::UnchainedTempHp");
                temp_hp_grant.canonical_hash(hasher);
            }
        }
    }
}

impl CanonicalHash for DamageStageHook {
    fn canonical_hash(&self, hasher: &mut FingerprintHasher) {
        match self {
            Self::RawDice {
                term,
                empowered,
                maximized,
                damage_kind,
                bypass_traits,
                weapon_enhancement,
            } => {
                hasher.write_tag("DamageStageHook::RawDice");
                term.canonical_hash(hasher);
                empowered.canonical_hash(hasher);
                maximized.canonical_hash(hasher);
                damage_kind.canonical_hash(hasher);
                bypass_traits.canonical_hash(hasher);
                weapon_enhancement.canonical_hash(hasher);
            }
            Self::SaveMitigation {
                save_kind,
                dc,
                effect,
            } => {
                hasher.write_tag("DamageStageHook::SaveMitigation");
                save_kind.canonical_hash(hasher);
                dc.canonical_hash(hasher);
                effect.canonical_hash(hasher);
            }
            Self::Vulnerability { damage_kind } => {
                hasher.write_tag("DamageStageHook::Vulnerability");
                damage_kind.canonical_hash(hasher);
            }
            Self::ImmunityOrAbsorb {
                damage_kind,
                immune,
                absorb_pool,
            } => {
                hasher.write_tag("DamageStageHook::ImmunityOrAbsorb");
                damage_kind.canonical_hash(hasher);
                immune.canonical_hash(hasher);
                absorb_pool.canonical_hash(hasher);
            }
            Self::DrOrEnergyResist { dr, energy_resist } => {
                hasher.write_tag("DamageStageHook::DrOrEnergyResist");
                dr.canonical_hash(hasher);
                energy_resist.canonical_hash(hasher);
            }
            Self::DamageSplit {
                linked_actor_id,
                fraction_numerator,
                fraction_denominator,
                label,
            } => {
                hasher.write_tag("DamageStageHook::DamageSplit");
                linked_actor_id.canonical_hash(hasher);
                fraction_numerator.canonical_hash(hasher);
                fraction_denominator.canonical_hash(hasher);
                label.canonical_hash(hasher);
            }
            Self::HpBufferPolicy { rage_hp_mode } => {
                hasher.write_tag("DamageStageHook::HpBufferPolicy");
                rage_hp_mode.canonical_hash(hasher);
            }
        }
    }
}

hash_struct!(DamageTransformSpec {
    transform_id,
    stage,
});

impl CanonicalHash for MechanismAtom {
    fn canonical_hash(&self, hasher: &mut FingerprintHasher) {
        match self {
            Self::Pool(spec) => {
                hasher.write_tag("MechanismAtom::Pool");
                spec.canonical_hash(hasher);
            }
            Self::Clock(spec) => {
                hasher.write_tag("MechanismAtom::Clock");
                spec.canonical_hash(hasher);
            }
            Self::RelationalMark(spec) => {
                hasher.write_tag("MechanismAtom::RelationalMark");
                spec.canonical_hash(hasher);
            }
            Self::OpenRider(spec) => {
                hasher.write_tag("MechanismAtom::OpenRider");
                spec.canonical_hash(hasher);
            }
            Self::AuraProjection(spec) => {
                hasher.write_tag("MechanismAtom::AuraProjection");
                spec.canonical_hash(hasher);
            }
            Self::TimedOverlay(spec) => {
                hasher.write_tag("MechanismAtom::TimedOverlay");
                spec.canonical_hash(hasher);
            }
            Self::ConditionEffect(spec) => {
                hasher.write_tag("MechanismAtom::ConditionEffect");
                spec.canonical_hash(hasher);
            }
            Self::RollModifier(spec) => {
                hasher.write_tag("MechanismAtom::RollModifier");
                spec.canonical_hash(hasher);
            }
            Self::DamageTransform(spec) => {
                hasher.write_tag("MechanismAtom::DamageTransform");
                spec.canonical_hash(hasher);
            }
        }
    }
}

// ---------------------------------------------------------------------------
// encounter_ledger.rs
// ---------------------------------------------------------------------------

hash_struct!(EncounterClock {
    round,
    turn_index,
    elapsed_seconds,
    active_actor,
    next_lease_id,
});

hash_struct!(PoolKey { actor, pool_id });

hash_struct!(PoolState {
    capacity,
    spent,
    cadence,
});

hash_struct!(ClockInstanceKey { actor, clock_id });

hash_struct!(SustainedClockState {
    mechanism_id,
    display_name,
    concurrency,
    started_round,
    expires_round,
    linger_rounds,
    lingering_until_round,
    active,
    on_cease_conditions,
});

hash_struct!(ConcurrencyCapKey { actor, group });

hash_struct!(RelationalMarkKey {
    source,
    kind,
    target,
});

hash_struct!(RelationalMarkState {
    mechanism_id,
    applied_round,
    applied_order,
    expires_round,
    bypass_dr,
    channel_deltas,
    active,
});

hash_struct!(TimedOverlayLease {
    lease_id,
    actor,
    mechanism_id,
    overlay_kind,
    concurrency,
    granted_choices,
    started_round,
    expires_round,
    action_cost,
    daily_lock_key,
});

hash_struct!(DailyChoiceLockKey { actor, lock_key });

hash_struct!(AuraConsentKey {
    recipient,
    source_key,
});

hash_struct!(ActiveAuraState {
    source_key,
    projector,
    mechanism_id,
    label,
    radius_feet,
    requires_consent,
    own_rage_override_allowed,
    active,
});

hash_struct!(LockoutKey {
    source,
    kind,
    target,
});

hash_struct!(CooldownLockout {
    started_seconds,
    expires_seconds,
    reason,
});

hash_struct!(ActiveCondition {
    instance_id,
    condition,
    source,
    applied_round,
    expires_round,
});

hash_struct!(ConditionSuppressionMask {
    mask_id,
    suppressed_conditions,
    source,
    applied_round,
    expires_round,
});

hash_struct!(TempHpEntry {
    remaining,
    expires_round,
});

hash_struct!(ActorConditionState {
    active_conditions,
    suppression_masks,
    temp_hp_pools,
    max_hp,
    current_hp,
});

hash_struct!(EncounterLedger {
    clock,
    pools,
    sustained_clocks,
    concurrency_caps,
    relational_marks,
    timed_overlays,
    daily_choice_locks,
    aura_consents,
    active_auras,
    cooldown_lockouts,
    conditions,
});

/// Deterministic canonical fingerprint of a [`MechanismSpec`].
pub fn mechanism_spec_fingerprint(spec: &MechanismSpec) -> String {
    let mut hasher = FingerprintHasher::new();
    hasher.write_tag("pcgen-rust/mechanisms/spec");
    spec.canonical_hash(&mut hasher);
    hasher.finish()
}

/// Deterministic canonical fingerprint of a [`DecisionSlotSpec`].
pub fn decision_slot_fingerprint(slot: &DecisionSlotSpec) -> String {
    let mut hasher = FingerprintHasher::new();
    hasher.write_tag("pcgen-rust/mechanisms/decision-slot");
    slot.canonical_hash(&mut hasher);
    hasher.finish()
}

/// Deterministic canonical fingerprint of an [`EncounterLedger`].
pub fn encounter_ledger_fingerprint(ledger: &EncounterLedger) -> String {
    let mut hasher = FingerprintHasher::new();
    hasher.write_tag("pcgen-rust/mechanisms/encounter-ledger");
    ledger.canonical_hash(&mut hasher);
    hasher.finish()
}
