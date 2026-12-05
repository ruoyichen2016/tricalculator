//! 8-Table `EncounterLedger` runtime state for deterministic tabletop encounters.
//!
//! Tables:
//! 1. `clock` — turn/round clock + monotonic [`LeaseId`] allocator
//! 2. `pools` — bounded resource pools keyed by `(ActorId, PoolId)`
//! 3. `sustained_clocks` (+ `concurrency_caps`) — sustained toggles, linger rounds, weighted concurrency
//! 4. `relational_marks` — directed marks keyed strictly by `(Source, Kind, Target)`
//! 5. `timed_overlays` (+ `daily_choice_locks`) — dynamic leases keyed by monotonic `LeaseId(u64)`
//! 6. `aura_consents` (+ `active_auras`) — per-recipient consent (`AcceptExternal | UseOwnRageStats | Decline`)
//! 7. `cooldown_lockouts` — target-scoped or self cooldowns (e.g. Witch Hex 24h immunity)
//! 8. `conditions` — active conditions, non-destructive suppression masks, and HP buffers

use crate::coords::{AuraSourceKey, LeaseId};
use crate::mechanisms::{
    ActionEconomyCost, ActorId, AuraConsent, ChannelDelta, ConcurrencyGroupId, ConcurrencySlot,
    ConditionId, MechanismId, PoolId, PoolResetCadence, ReplacePolicy,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

/// Seconds per standard d20 combat round.
pub const SECONDS_PER_ROUND: u64 = 6;

/// Seconds in a 24-hour lockout period (e.g. Witch Hex per-target immunity).
pub const SECONDS_PER_HOUR: u64 = 3_600;

/// Structured error returned by [`EncounterLedger`] state mutations.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LedgerError {
    Overflow(String),
    InsufficientPool {
        pool_id: PoolId,
        remaining: u32,
        requested: u32,
    },
    ConcurrencyEvictionRequired {
        group: ConcurrencyGroupId,
        occupied: u32,
        capacity: u32,
        needed_weight: u32,
    },
    InvalidEvictionTarget {
        group: ConcurrencyGroupId,
        target: String,
    },
    LockedOut {
        kind: String,
        expires_seconds: u64,
    },
    DailyChoiceLocked {
        lock_key: String,
        locked_choices: Vec<String>,
    },
    ConsentOverrideDisallowed {
        source_key: AuraSourceKey,
    },
    MarkNotFound {
        source: ActorId,
        kind: String,
        target: ActorId,
    },
    MarkTargetCapExceeded {
        source: ActorId,
        kind: String,
        max_targets: u32,
    },
}

impl fmt::Display for LedgerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Overflow(ctx) => write!(f, "arithmetic overflow: {ctx}"),
            Self::InsufficientPool {
                pool_id,
                remaining,
                requested,
            } => write!(
                f,
                "insufficient charges in pool '{pool_id}': {remaining} remaining, {requested} needed"
            ),
            Self::ConcurrencyEvictionRequired {
                group,
                occupied,
                capacity,
                needed_weight,
            } => write!(
                f,
                "concurrency group '{group}' requires explicit eviction (occupied {occupied}/{capacity}, needed {needed_weight})"
            ),
            Self::InvalidEvictionTarget { group, target } => {
                write!(f, "invalid eviction target '{target}' in group '{group}'")
            }
            Self::LockedOut {
                kind,
                expires_seconds,
            } => write!(f, "lockout active for '{kind}' until {expires_seconds}s"),
            Self::DailyChoiceLocked {
                lock_key,
                locked_choices,
            } => write!(
                f,
                "daily choice lock '{lock_key}' requires locked selection [{}]",
                locked_choices.join(", ")
            ),
            Self::ConsentOverrideDisallowed { source_key } => write!(
                f,
                "aura '{source_key}' does not allow UseOwnRageStats override"
            ),
            Self::MarkNotFound {
                source,
                kind,
                target,
            } => write!(
                f,
                "relational mark ({source}, {kind}, {target}) not found"
            ),
            Self::MarkTargetCapExceeded {
                source,
                kind,
                max_targets,
            } => write!(
                f,
                "relational mark '{kind}' for '{source}' reached max active targets ({max_targets})"
            ),
        }
    }
}

impl std::error::Error for LedgerError {}

/// Table 1: Turn/round clock and monotonic [`LeaseId`] generator.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct EncounterClock {
    pub round: u64,
    pub turn_index: u32,
    pub elapsed_seconds: u64,
    pub active_actor: Option<ActorId>,
    pub next_lease_id: LeaseId,
}

impl Default for EncounterClock {
    fn default() -> Self {
        Self {
            round: 1,
            turn_index: 0,
            elapsed_seconds: 0,
            active_actor: None,
            next_lease_id: LeaseId::new(1),
        }
    }
}

/// Composite key for Table 2 (`pools`).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct PoolKey {
    pub actor: ActorId,
    pub pool_id: PoolId,
}

impl PoolKey {
    pub fn new(actor: impl Into<ActorId>, pool_id: impl Into<PoolId>) -> Self {
        Self {
            actor: actor.into(),
            pool_id: pool_id.into(),
        }
    }
}

/// Resource pool state tracked in Table 2.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct PoolState {
    pub capacity: u32,
    pub spent: u32,
    pub cadence: PoolResetCadence,
}

impl PoolState {
    pub fn new(capacity: u32, cadence: PoolResetCadence) -> Self {
        Self {
            capacity,
            spent: 0,
            cadence,
        }
    }

    pub const fn remaining(&self) -> u32 {
        self.capacity.saturating_sub(self.spent)
    }
}

/// Composite key for Table 3 (`sustained_clocks`).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct ClockInstanceKey {
    pub actor: ActorId,
    pub clock_id: String,
}

impl ClockInstanceKey {
    pub fn new(actor: impl Into<ActorId>, clock_id: impl Into<String>) -> Self {
        Self {
            actor: actor.into(),
            clock_id: clock_id.into(),
        }
    }
}

/// Active or lingering sustained clock entry in Table 3.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct SustainedClockState {
    pub mechanism_id: MechanismId,
    pub display_name: String,
    pub concurrency: Option<ConcurrencySlot>,
    pub started_round: u64,
    pub expires_round: Option<u64>,
    pub linger_rounds: u32,
    pub lingering_until_round: Option<u64>,
    pub active: bool,
    #[serde(default)]
    pub on_cease_conditions: Vec<ConditionId>,
}

/// Composite key for concurrency capacity overrides (`(ActorId, ConcurrencyGroupId)`).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct ConcurrencyCapKey {
    pub actor: ActorId,
    pub group: ConcurrencyGroupId,
}

impl ConcurrencyCapKey {
    pub fn new(actor: impl Into<ActorId>, group: impl Into<ConcurrencyGroupId>) -> Self {
        Self {
            actor: actor.into(),
            group: group.into(),
        }
    }
}

/// Reference to an active occupant consuming weight inside a concurrency group.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ConcurrencyOccupant {
    /// Stable eviction handle (`"clock:<clock_id>"` or `"lease:<u64>"`).
    pub occupant_id: String,
    pub label: String,
    pub weight: u32,
    pub mechanism_id: MechanismId,
}

/// Composite key for Table 4 (`relational_marks`), strictly keyed by `(Source, Kind, Target)`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct RelationalMarkKey {
    pub source: ActorId,
    pub kind: String,
    pub target: ActorId,
}

impl RelationalMarkKey {
    pub fn new(
        source: impl Into<ActorId>,
        kind: impl Into<String>,
        target: impl Into<ActorId>,
    ) -> Self {
        Self {
            source: source.into(),
            kind: kind.into(),
            target: target.into(),
        }
    }
}

/// Active directed mark stored in Table 4.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct RelationalMarkState {
    pub mechanism_id: MechanismId,
    pub applied_round: u64,
    #[serde(default)]
    pub applied_order: u64,
    pub expires_round: Option<u64>,
    pub bypass_dr: bool,
    #[serde(default)]
    pub channel_deltas: Vec<ChannelDelta>,
    pub active: bool,
}

/// Encounter-timed dynamic overlay lease stored in Table 5 under monotonic [`LeaseId`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct TimedOverlayLease {
    pub lease_id: LeaseId,
    pub actor: ActorId,
    pub mechanism_id: MechanismId,
    pub overlay_kind: String,
    pub concurrency: Option<ConcurrencySlot>,
    /// Ordered choice chain (e.g. `["power_attack", "cleave", "great_cleave"]`).
    pub granted_choices: Vec<String>,
    pub started_round: u64,
    pub expires_round: u64,
    pub action_cost: ActionEconomyCost,
    pub daily_lock_key: Option<String>,
}

/// Key for daily choice locks (e.g. *Paragon Surge* daily feat lock).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct DailyChoiceLockKey {
    pub actor: ActorId,
    pub lock_key: String,
}

impl DailyChoiceLockKey {
    pub fn new(actor: impl Into<ActorId>, lock_key: impl Into<String>) -> Self {
        Self {
            actor: actor.into(),
            lock_key: lock_key.into(),
        }
    }
}

/// Key for Table 6 (`aura_consents`): `(recipient, source_key)`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct AuraConsentKey {
    pub recipient: ActorId,
    pub source_key: AuraSourceKey,
}

impl AuraConsentKey {
    pub fn new(recipient: impl Into<ActorId>, source_key: impl Into<AuraSourceKey>) -> Self {
        Self {
            recipient: recipient.into(),
            source_key: source_key.into(),
        }
    }
}

/// Active projected aura tracked alongside recipient consents in Table 6.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ActiveAuraState {
    pub source_key: AuraSourceKey,
    pub projector: ActorId,
    pub mechanism_id: MechanismId,
    pub label: String,
    pub radius_feet: u32,
    pub requires_consent: bool,
    pub own_rage_override_allowed: bool,
    pub active: bool,
}

/// Key for Table 7 (`cooldown_lockouts`): `(source, kind, optional target)`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct LockoutKey {
    pub source: ActorId,
    pub kind: String,
    pub target: Option<ActorId>,
}

impl LockoutKey {
    pub fn per_target(
        source: impl Into<ActorId>,
        kind: impl Into<String>,
        target: impl Into<ActorId>,
    ) -> Self {
        Self {
            source: source.into(),
            kind: kind.into(),
            target: Some(target.into()),
        }
    }

    pub fn self_only(source: impl Into<ActorId>, kind: impl Into<String>) -> Self {
        Self {
            source: source.into(),
            kind: kind.into(),
            target: None,
        }
    }
}

/// Cooldown or 24-hour immunity lockout record in Table 7.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct CooldownLockout {
    pub started_seconds: u64,
    pub expires_seconds: u64,
    pub reason: String,
}

/// Active condition instance stored in Table 8.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ActiveCondition {
    pub instance_id: String,
    pub condition: ConditionId,
    pub source: String,
    pub applied_round: u64,
    pub expires_round: Option<u64>,
}

/// Non-destructive condition suppression mask (*Unbreakable Heart*, *Remove Fear*, *Death Ward*).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ConditionSuppressionMask {
    pub mask_id: String,
    pub suppressed_conditions: BTreeSet<ConditionId>,
    pub source: String,
    pub applied_round: u64,
    pub expires_round: Option<u64>,
}

/// Named temporary HP pool entry stored per actor in Table 8.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct TempHpEntry {
    pub remaining: i64,
    pub expires_round: Option<u64>,
}

/// Table 8 entry: per-actor conditions, suppression masks, and HP buffer tracking.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ActorConditionState {
    pub active_conditions: Vec<ActiveCondition>,
    pub suppression_masks: Vec<ConditionSuppressionMask>,
    pub temp_hp_pools: BTreeMap<String, TempHpEntry>,
    pub max_hp: i64,
    pub current_hp: i64,
}

/// Parameters for acquiring a new [`TimedOverlayLease`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AcquireLeaseRequest {
    pub actor: ActorId,
    pub mechanism_id: MechanismId,
    pub overlay_kind: String,
    pub concurrency: Option<ConcurrencySlot>,
    pub granted_choices: Vec<String>,
    pub duration_rounds: u32,
    pub action_cost: ActionEconomyCost,
    pub daily_lock_key: Option<String>,
    pub evict_ids: Vec<String>,
}

/// Parameters for activating a sustained clock in Table 3.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StartClockRequest {
    pub actor: ActorId,
    pub clock_id: String,
    pub mechanism_id: MechanismId,
    pub display_name: String,
    pub concurrency: Option<ConcurrencySlot>,
    pub max_duration_rounds: Option<u32>,
    pub linger_rounds: u32,
    pub on_cease_conditions: Vec<ConditionId>,
    pub evict_ids: Vec<String>,
}

/// Parameters for applying a directed relational mark in Table 4.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApplyMarkRequest {
    pub source: ActorId,
    pub kind: String,
    pub target: ActorId,
    pub mechanism_id: MechanismId,
    pub duration_rounds: Option<u32>,
    /// Maximum concurrent active targets for `(source, kind)`. `0` means unlimited.
    pub max_targets_per_source: u32,
    /// When `true` and `max_targets_per_source` is reached, evicts the oldest active target.
    pub replace_oldest_on_exceed: bool,
    pub bypass_dr: bool,
    pub channel_deltas: Vec<ChannelDelta>,
    pub target_cooldown_hours: Option<u32>,
}

mod entry_map_serde {
    use serde::de::{DeserializeOwned, MapAccess, SeqAccess, Visitor};
    use serde::{Deserializer, Serialize, Serializer};
    use std::collections::BTreeMap;
    use std::fmt;
    use std::marker::PhantomData;

    pub fn serialize<S, K, V>(map: &BTreeMap<K, V>, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
        K: Serialize,
        V: Serialize,
    {
        let entries: Vec<(&K, &V)> = map.iter().collect();
        entries.serialize(serializer)
    }

    pub fn deserialize<'de, D, K, V>(deserializer: D) -> Result<BTreeMap<K, V>, D::Error>
    where
        D: Deserializer<'de>,
        K: Ord + DeserializeOwned,
        V: DeserializeOwned,
    {
        struct EntryMapVisitor<K, V>(PhantomData<(K, V)>);

        impl<'de, K, V> Visitor<'de> for EntryMapVisitor<K, V>
        where
            K: Ord + DeserializeOwned,
            V: DeserializeOwned,
        {
            type Value = BTreeMap<K, V>;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a sequence of [key, value] pairs or an empty map")
            }

            fn visit_seq<A>(self, mut seq: A) -> Result<Self::Value, A::Error>
            where
                A: SeqAccess<'de>,
            {
                let mut map = BTreeMap::new();
                while let Some((k, v)) = seq.next_element::<(K, V)>()? {
                    map.insert(k, v);
                }
                Ok(map)
            }

            fn visit_map<A>(self, mut access: A) -> Result<Self::Value, A::Error>
            where
                A: MapAccess<'de>,
            {
                let mut map = BTreeMap::new();
                while let Some((k, v)) = access.next_entry::<K, V>()? {
                    map.insert(k, v);
                }
                Ok(map)
            }
        }

        deserializer.deserialize_any(EntryMapVisitor(PhantomData))
    }
}

/// Canonical 8-Table Encounter Ledger.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct EncounterLedger {
    /// Table 1: Turn/round clock + monotonic [`LeaseId`] allocator.
    #[serde(default)]
    pub clock: EncounterClock,
    /// Table 2: Bounded resource pools keyed by `(ActorId, PoolId)`.
    #[serde(default, with = "entry_map_serde")]
    pub pools: BTreeMap<PoolKey, PoolState>,
    /// Table 3a: Active and lingering sustained clocks keyed by `(ActorId, clock_id)`.
    #[serde(default, with = "entry_map_serde")]
    pub sustained_clocks: BTreeMap<ClockInstanceKey, SustainedClockState>,
    /// Table 3b: Per-actor concurrency group capacity overrides (defaults to `1`).
    #[serde(default, with = "entry_map_serde")]
    pub concurrency_caps: BTreeMap<ConcurrencyCapKey, u32>,
    /// Table 4: Directed relational marks keyed strictly by `(Source, Kind, Target)`.
    #[serde(default, with = "entry_map_serde")]
    pub relational_marks: BTreeMap<RelationalMarkKey, RelationalMarkState>,
    /// Table 5a: Encounter-timed dynamic overlays keyed by monotonic `LeaseId(u64)`.
    #[serde(default)]
    pub timed_overlays: BTreeMap<LeaseId, TimedOverlayLease>,
    /// Table 5b: Daily choice locks (e.g. *Paragon Surge*).
    #[serde(default, with = "entry_map_serde")]
    pub daily_choice_locks: BTreeMap<DailyChoiceLockKey, Vec<String>>,
    /// Table 6a: Per-recipient aura consents (`AcceptExternal | UseOwnRageStats | Decline`).
    #[serde(default, with = "entry_map_serde")]
    pub aura_consents: BTreeMap<AuraConsentKey, AuraConsent>,
    /// Table 6b: Active projected auras keyed by [`AuraSourceKey`].
    #[serde(default)]
    pub active_auras: BTreeMap<AuraSourceKey, ActiveAuraState>,
    /// Table 7: Target-scoped or self cooldown/24h lockouts.
    #[serde(default, with = "entry_map_serde")]
    pub cooldown_lockouts: BTreeMap<LockoutKey, CooldownLockout>,
    /// Table 8: Per-actor conditions, non-destructive suppression masks, and HP buffers.
    #[serde(default)]
    pub conditions: BTreeMap<ActorId, ActorConditionState>,
}

impl EncounterLedger {
    pub fn new() -> Self {
        Self::default()
    }

    /// Allocate the next strictly increasing monotonic [`LeaseId`].
    pub fn allocate_lease_id(&mut self) -> Result<LeaseId, LedgerError> {
        let current = self.clock.next_lease_id;
        let next = current
            .next()
            .ok_or_else(|| LedgerError::Overflow("LeaseId counter overflow".to_string()))?;
        self.clock.next_lease_id = next;
        Ok(current)
    }

    /// Configure the concurrency capacity for `(actor, group)` (e.g. `2` for Second Judgment,
    /// `3` for Third Judgment or high-level Brawler *Martial Flexibility*).
    pub fn set_concurrency_cap(&mut self, actor: ActorId, group: ConcurrencyGroupId, cap: u32) {
        self.concurrency_caps
            .insert(ConcurrencyCapKey::new(actor, group), cap);
    }

    /// Effective concurrency capacity for `(actor, group)`, defaulting to `1`.
    pub fn concurrency_cap(&self, actor: &ActorId, group: &ConcurrencyGroupId) -> u32 {
        let key = ConcurrencyCapKey::new(actor.clone(), group.clone());
        self.concurrency_caps.get(&key).copied().unwrap_or(1)
    }

    /// Return all active occupants currently consuming weight in `(actor, group)`.
    pub fn group_occupants(
        &self,
        actor: &ActorId,
        group: &ConcurrencyGroupId,
    ) -> Vec<ConcurrencyOccupant> {
        let mut occupants = Vec::new();
        for (key, state) in &self.sustained_clocks {
            if &key.actor == actor && state.active {
                if let Some(slot) = &state.concurrency {
                    if &slot.group == group {
                        occupants.push(ConcurrencyOccupant {
                            occupant_id: format!("clock:{}", key.clock_id),
                            label: state.display_name.clone(),
                            weight: slot.weight,
                            mechanism_id: state.mechanism_id.clone(),
                        });
                    }
                }
            }
        }
        for (lease_id, lease) in &self.timed_overlays {
            if &lease.actor == actor && lease.expires_round > self.clock.round {
                if let Some(slot) = &lease.concurrency {
                    if &slot.group == group {
                        let choice_label = if lease.granted_choices.is_empty() {
                            lease.overlay_kind.clone()
                        } else {
                            format!(
                                "{} [{}]",
                                lease.overlay_kind,
                                lease.granted_choices.join(" -> ")
                            )
                        };
                        occupants.push(ConcurrencyOccupant {
                            occupant_id: format!("lease:{}", lease_id.as_u64()),
                            label: choice_label,
                            weight: slot.weight,
                            mechanism_id: lease.mechanism_id.clone(),
                        });
                    }
                }
            }
        }
        occupants
    }

    /// Total occupied weight in `(actor, group)`.
    pub fn group_occupancy(&self, actor: &ActorId, group: &ConcurrencyGroupId) -> u32 {
        self.group_occupants(actor, group)
            .iter()
            .fold(0u32, |acc, item| acc.saturating_add(item.weight))
    }

    /// Register or initialize a resource pool in Table 2.
    pub fn register_pool(
        &mut self,
        actor: ActorId,
        pool_id: PoolId,
        capacity: u32,
        cadence: PoolResetCadence,
    ) {
        let key = PoolKey::new(actor, pool_id);
        self.pools
            .entry(key)
            .and_modify(|existing| {
                existing.capacity = capacity;
                existing.cadence = cadence;
            })
            .or_insert_with(|| PoolState::new(capacity, cadence));
    }

    /// Spend `amount` from `(actor, pool_id)` with optional clamping to remaining charges.
    pub fn spend_pool(
        &mut self,
        actor: &ActorId,
        pool_id: &PoolId,
        amount: u32,
        clamp_to_remaining: bool,
    ) -> Result<u32, LedgerError> {
        let key = PoolKey::new(actor.clone(), pool_id.clone());
        let state = self
            .pools
            .get_mut(&key)
            .ok_or_else(|| LedgerError::InsufficientPool {
                pool_id: pool_id.clone(),
                remaining: 0,
                requested: amount,
            })?;
        let remaining = state.remaining();
        let actual_spend = if clamp_to_remaining {
            amount.min(remaining)
        } else {
            amount
        };
        if actual_spend > remaining {
            return Err(LedgerError::InsufficientPool {
                pool_id: pool_id.clone(),
                remaining,
                requested: amount,
            });
        }
        state.spent = state
            .spent
            .checked_add(actual_spend)
            .ok_or_else(|| LedgerError::Overflow("pool spent counter overflow".to_string()))?;
        Ok(actual_spend)
    }

    /// Reset all pools matching `cadence`, and clear daily choice locks on `Daily`.
    pub fn reset_cadence(&mut self, cadence: PoolResetCadence) {
        for state in self.pools.values_mut() {
            if state.cadence == cadence {
                state.spent = 0;
            }
        }
        if cadence == PoolResetCadence::Daily {
            self.daily_choice_locks.clear();
        }
    }

    /// Resolve concurrency displacement for `slot`, returning evicted occupant IDs.
    fn resolve_concurrency(
        &mut self,
        actor: &ActorId,
        slot: &ConcurrencySlot,
        evict_ids: &[String],
    ) -> Result<Vec<String>, LedgerError> {
        let cap = self.concurrency_cap(actor, &slot.group);
        let occupants = self.group_occupants(actor, &slot.group);
        let occupied = occupants
            .iter()
            .fold(0u32, |acc, item| acc.saturating_add(item.weight));
        let needed_total = occupied.saturating_add(slot.weight);
        if needed_total <= cap {
            return Ok(Vec::new());
        }

        // Radio auto-replace rule: cap == 1 && weight == 1 replaces the sole occupant automatically.
        if cap == 1 && slot.weight == 1 && occupants.len() == 1 {
            let target_id = occupants[0].occupant_id.clone();
            self.evict_occupant(actor, &slot.group, &target_id, slot.on_replace)?;
            return Ok(vec![target_id]);
        }

        // Multi-slot group (cap >= 2) or non-radio overflow requires explicit eviction selection.
        let required_to_free = needed_total.saturating_sub(cap);
        let mut freed = 0u32;
        let mut unique_evicts = BTreeSet::new();
        for target_id in evict_ids {
            if !unique_evicts.insert(target_id.clone()) {
                continue;
            }
            let Some(occ) = occupants.iter().find(|o| &o.occupant_id == target_id) else {
                return Err(LedgerError::InvalidEvictionTarget {
                    group: slot.group.clone(),
                    target: target_id.clone(),
                });
            };
            freed = freed.saturating_add(occ.weight);
        }

        if freed < required_to_free {
            return Err(LedgerError::ConcurrencyEvictionRequired {
                group: slot.group.clone(),
                occupied,
                capacity: cap,
                needed_weight: required_to_free,
            });
        }

        let mut evicted = Vec::new();
        for target_id in unique_evicts {
            self.evict_occupant(actor, &slot.group, &target_id, slot.on_replace)?;
            evicted.push(target_id);
        }
        Ok(evicted)
    }

    fn evict_occupant(
        &mut self,
        actor: &ActorId,
        group: &ConcurrencyGroupId,
        occupant_id: &str,
        policy: ReplacePolicy,
    ) -> Result<(), LedgerError> {
        if let Some(clock_id) = occupant_id.strip_prefix("clock:") {
            let key = ClockInstanceKey::new(actor.clone(), clock_id.to_string());
            let Some(clock_state) = self.sustained_clocks.get_mut(&key) else {
                return Err(LedgerError::InvalidEvictionTarget {
                    group: group.clone(),
                    target: occupant_id.to_string(),
                });
            };
            let cease_payload = match policy {
                ReplacePolicy::SkipLinger => {
                    clock_state.active = false;
                    clock_state.lingering_until_round = None;
                    None
                }
                ReplacePolicy::NormalCease => {
                    let linger_until = if clock_state.linger_rounds > 0 {
                        Some(
                            self.clock
                                .round
                                .checked_add(u64::from(clock_state.linger_rounds))
                                .ok_or_else(|| {
                                    LedgerError::Overflow("linger round overflow".to_string())
                                })?,
                        )
                    } else {
                        None
                    };
                    clock_state.active = false;
                    clock_state.lingering_until_round = linger_until;
                    Some((
                        clock_state.on_cease_conditions.clone(),
                        clock_state.display_name.clone(),
                    ))
                }
            };
            if let Some((cease_conditions, source_name)) = cease_payload {
                for cond in cease_conditions {
                    self.apply_condition(
                        actor.clone(),
                        format!("cease:{clock_id}:{cond}"),
                        cond,
                        source_name.clone(),
                        None,
                    )?;
                }
            }
            return Ok(());
        }
        if let Some(raw_lease) = occupant_id.strip_prefix("lease:") {
            let parsed =
                raw_lease
                    .parse::<u64>()
                    .map_err(|_| LedgerError::InvalidEvictionTarget {
                        group: group.clone(),
                        target: occupant_id.to_string(),
                    })?;
            let lease_id = LeaseId::new(parsed);
            if self.timed_overlays.remove(&lease_id).is_none() {
                return Err(LedgerError::InvalidEvictionTarget {
                    group: group.clone(),
                    target: occupant_id.to_string(),
                });
            }
            return Ok(());
        }
        Err(LedgerError::InvalidEvictionTarget {
            group: group.clone(),
            target: occupant_id.to_string(),
        })
    }

    /// Start a sustained clock in Table 3, enforcing concurrency slot rules.
    pub fn start_clock(&mut self, req: StartClockRequest) -> Result<Vec<String>, LedgerError> {
        let expires_round = match req.max_duration_rounds {
            Some(dur) => Some(
                self.clock
                    .round
                    .checked_add(u64::from(dur))
                    .ok_or_else(|| LedgerError::Overflow("clock expiry overflow".to_string()))?,
            ),
            None => None,
        };
        let evicted = match &req.concurrency {
            Some(slot) => self.resolve_concurrency(&req.actor, slot, &req.evict_ids)?,
            None => Vec::new(),
        };
        let key = ClockInstanceKey::new(req.actor, req.clock_id);
        self.sustained_clocks.insert(
            key,
            SustainedClockState {
                mechanism_id: req.mechanism_id,
                display_name: req.display_name,
                concurrency: req.concurrency,
                started_round: self.clock.round,
                expires_round,
                linger_rounds: req.linger_rounds,
                lingering_until_round: None,
                active: true,
                on_cease_conditions: req.on_cease_conditions,
            },
        );
        Ok(evicted)
    }

    /// Cease an active sustained clock normally, triggering linger rounds and cease conditions.
    pub fn cease_clock(
        &mut self,
        actor: &ActorId,
        clock_id: &str,
    ) -> Result<Vec<ConditionId>, LedgerError> {
        let key = ClockInstanceKey::new(actor.clone(), clock_id.to_string());
        let Some(state) = self.sustained_clocks.get_mut(&key) else {
            return Ok(Vec::new());
        };
        if !state.active {
            return Ok(Vec::new());
        }
        let linger_until = if state.linger_rounds > 0 {
            Some(
                self.clock
                    .round
                    .checked_add(u64::from(state.linger_rounds))
                    .ok_or_else(|| LedgerError::Overflow("linger round overflow".to_string()))?,
            )
        } else {
            None
        };
        state.active = false;
        if let Some(until) = linger_until {
            state.lingering_until_round = Some(until);
        }
        let cease_conditions = state.on_cease_conditions.clone();
        let source_name = state.display_name.clone();
        for cond in &cease_conditions {
            self.apply_condition(
                actor.clone(),
                format!("cease:{clock_id}:{cond}"),
                cond.clone(),
                source_name.clone(),
                None,
            )?;
        }
        Ok(cease_conditions)
    }

    fn collect_marks_to_evict(
        &self,
        req: &ApplyMarkRequest,
        target_key: &RelationalMarkKey,
    ) -> Result<Vec<RelationalMarkKey>, LedgerError> {
        if req.max_targets_per_source == 0 {
            return Ok(Vec::new());
        }
        let now_round = self.clock.round;
        let mut active_for_source: Vec<(u64, u64, RelationalMarkKey)> = self
            .relational_marks
            .iter()
            .filter(|(k, m)| {
                *k != target_key
                    && k.source == req.source
                    && k.kind == req.kind
                    && m.active
                    && m.expires_round.is_none_or(|exp| exp > now_round)
            })
            .map(|(k, m)| (m.applied_round, m.applied_order, k.clone()))
            .collect();
        let cap = req.max_targets_per_source as usize;
        if active_for_source.len() < cap {
            return Ok(Vec::new());
        }
        if !req.replace_oldest_on_exceed {
            return Err(LedgerError::MarkTargetCapExceeded {
                source: req.source.clone(),
                kind: req.kind.clone(),
                max_targets: req.max_targets_per_source,
            });
        }
        active_for_source.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)).then(a.2.cmp(&b.2)));
        let remove_count = active_for_source
            .len()
            .saturating_add(1)
            .saturating_sub(cap);
        Ok(active_for_source
            .into_iter()
            .take(remove_count)
            .map(|(_, _, k)| k)
            .collect())
    }

    /// Apply a directed mark keyed strictly by `(Source, Kind, Target)` in Table 4.
    ///
    /// Enforces per-source `(source, kind)` target caps (`max_targets_per_source` /
    /// `replace_oldest_on_exceed`) without ever colliding with distinct sources marking
    /// the same target.
    pub fn apply_relational_mark(&mut self, req: ApplyMarkRequest) -> Result<(), LedgerError> {
        let lockout_key =
            LockoutKey::per_target(req.source.clone(), req.kind.clone(), req.target.clone());
        if let Some(lockout) = self.active_lockout(&lockout_key) {
            return Err(LedgerError::LockedOut {
                kind: req.kind,
                expires_seconds: lockout.expires_seconds,
            });
        }
        let expires_round = match req.duration_rounds {
            Some(dur) => Some(
                self.clock
                    .round
                    .checked_add(u64::from(dur))
                    .ok_or_else(|| LedgerError::Overflow("mark expiry overflow".to_string()))?,
            ),
            None => None,
        };
        let lockout_expires = match req.target_cooldown_hours {
            Some(hours) => {
                let duration_secs =
                    u64::from(hours)
                        .checked_mul(SECONDS_PER_HOUR)
                        .ok_or_else(|| {
                            LedgerError::Overflow("lockout duration overflow".to_string())
                        })?;
                let expires_seconds = self
                    .clock
                    .elapsed_seconds
                    .checked_add(duration_secs)
                    .ok_or_else(|| LedgerError::Overflow("lockout expiry overflow".to_string()))?;
                Some((hours, expires_seconds))
            }
            None => None,
        };
        let key = RelationalMarkKey::new(req.source.clone(), req.kind.clone(), req.target.clone());
        let to_evict = self.collect_marks_to_evict(&req, &key)?;
        let next_order = self
            .relational_marks
            .values()
            .map(|m| m.applied_order)
            .max()
            .unwrap_or(0)
            .saturating_add(1);

        for old_key in to_evict {
            self.relational_marks.remove(&old_key);
        }
        self.relational_marks.insert(
            key,
            RelationalMarkState {
                mechanism_id: req.mechanism_id,
                applied_round: self.clock.round,
                applied_order: next_order,
                expires_round,
                bypass_dr: req.bypass_dr,
                channel_deltas: req.channel_deltas,
                active: true,
            },
        );
        if let Some((hours, expires_seconds)) = lockout_expires {
            self.cooldown_lockouts.insert(
                lockout_key,
                CooldownLockout {
                    started_seconds: self.clock.elapsed_seconds,
                    expires_seconds,
                    reason: format!("{} cooldown ({hours}h)", req.kind),
                },
            );
        }
        Ok(())
    }

    /// Extend an existing relational mark's remaining rounds (e.g. Witch *Cackle* +1 round).
    pub fn extend_relational_mark(
        &mut self,
        key: &RelationalMarkKey,
        extra_rounds: u32,
    ) -> Result<Option<u64>, LedgerError> {
        let Some(mark) = self.relational_marks.get_mut(key) else {
            return Err(LedgerError::MarkNotFound {
                source: key.source.clone(),
                kind: key.kind.clone(),
                target: key.target.clone(),
            });
        };
        if !mark.active {
            return Err(LedgerError::MarkNotFound {
                source: key.source.clone(),
                kind: key.kind.clone(),
                target: key.target.clone(),
            });
        }
        if let Some(current_exp) = mark.expires_round {
            let next_exp = current_exp
                .checked_add(u64::from(extra_rounds))
                .ok_or_else(|| LedgerError::Overflow("mark extension overflow".to_string()))?;
            mark.expires_round = Some(next_exp);
        }
        Ok(mark.expires_round)
    }

    /// Acquire an encounter-timed overlay lease keyed by a fresh monotonic [`LeaseId`].
    ///
    /// Enforces `daily_choice_lock` (e.g. *Paragon Surge*) and concurrency group displacement
    /// (supporting Brawler *Martial Flexibility* sequential chains and independent Swift leases).
    /// All fallible checks (daily lock compatibility, expiry overflow, lease ID overflow, and
    /// concurrency eviction) run before mutating `daily_choice_locks` or `timed_overlays`.
    pub fn acquire_timed_overlay(
        &mut self,
        req: AcquireLeaseRequest,
    ) -> Result<(LeaseId, Vec<String>), LedgerError> {
        let mut pending_daily_lock: Option<DailyChoiceLockKey> = None;
        if let Some(lock_key) = &req.daily_lock_key {
            let dkey = DailyChoiceLockKey::new(req.actor.clone(), lock_key.clone());
            if let Some(locked) = self.daily_choice_locks.get(&dkey) {
                if locked != &req.granted_choices {
                    return Err(LedgerError::DailyChoiceLocked {
                        lock_key: lock_key.clone(),
                        locked_choices: locked.clone(),
                    });
                }
            } else {
                pending_daily_lock = Some(dkey);
            }
        }

        let expires_round = self
            .clock
            .round
            .checked_add(u64::from(req.duration_rounds))
            .ok_or_else(|| LedgerError::Overflow("timed overlay expiry overflow".to_string()))?;
        if self.clock.next_lease_id.next().is_none() {
            return Err(LedgerError::Overflow(
                "LeaseId counter overflow".to_string(),
            ));
        }

        let evicted = match &req.concurrency {
            Some(slot) => self.resolve_concurrency(&req.actor, slot, &req.evict_ids)?,
            None => Vec::new(),
        };

        let lease_id = self.allocate_lease_id()?;
        if let Some(dkey) = pending_daily_lock {
            self.daily_choice_locks
                .insert(dkey, req.granted_choices.clone());
        }
        self.timed_overlays.insert(
            lease_id,
            TimedOverlayLease {
                lease_id,
                actor: req.actor,
                mechanism_id: req.mechanism_id,
                overlay_kind: req.overlay_kind,
                concurrency: req.concurrency,
                granted_choices: req.granted_choices,
                started_round: self.clock.round,
                expires_round,
                action_cost: req.action_cost,
                daily_lock_key: req.daily_lock_key,
            },
        );
        Ok((lease_id, evicted))
    }

    /// Register or update an active projected aura in Table 6.
    pub fn set_active_aura(&mut self, aura: ActiveAuraState) {
        self.active_auras.insert(aura.source_key.clone(), aura);
    }

    /// Record a recipient's consent stance toward an active aura (e.g. Skald *Inspired Rage*).
    pub fn set_aura_consent(
        &mut self,
        recipient: ActorId,
        source_key: AuraSourceKey,
        consent: AuraConsent,
    ) -> Result<(), LedgerError> {
        if consent == AuraConsent::UseOwnRageStats {
            if let Some(aura) = self.active_auras.get(&source_key) {
                if !aura.own_rage_override_allowed {
                    return Err(LedgerError::ConsentOverrideDisallowed { source_key });
                }
            }
        }
        self.aura_consents
            .insert(AuraConsentKey::new(recipient, source_key), consent);
        Ok(())
    }

    /// Effective consent stance for `(recipient, source_key)`.
    pub fn aura_consent(&self, recipient: &ActorId, source_key: &AuraSourceKey) -> AuraConsent {
        let key = AuraConsentKey::new(recipient.clone(), source_key.clone());
        self.aura_consents
            .get(&key)
            .copied()
            .unwrap_or(AuraConsent::Decline)
    }

    /// Return all explicit aura consent choices recorded for `recipient`, keyed by [`AuraSourceKey`].
    pub fn aura_consents_for(&self, recipient: &ActorId) -> BTreeMap<AuraSourceKey, AuraConsent> {
        self.aura_consents
            .iter()
            .filter(|(key, _)| &key.recipient == recipient)
            .map(|(key, &consent)| (key.source_key.clone(), consent))
            .collect()
    }

    /// Return the active lockout record for `key` if not yet expired at current `elapsed_seconds`.
    pub fn active_lockout(&self, key: &LockoutKey) -> Option<&CooldownLockout> {
        self.cooldown_lockouts
            .get(key)
            .filter(|entry| entry.expires_seconds > self.clock.elapsed_seconds)
    }

    /// Apply a condition instance to `actor` in Table 8.
    pub fn apply_condition(
        &mut self,
        actor: ActorId,
        instance_id: String,
        condition: ConditionId,
        source: String,
        duration_rounds: Option<u32>,
    ) -> Result<(), LedgerError> {
        let expires_round =
            match duration_rounds {
                Some(dur) => Some(self.clock.round.checked_add(u64::from(dur)).ok_or_else(
                    || LedgerError::Overflow("condition expiry overflow".to_string()),
                )?),
                None => None,
            };
        let state = self.conditions.entry(actor).or_default();
        state
            .active_conditions
            .retain(|existing| existing.instance_id != instance_id);
        state.active_conditions.push(ActiveCondition {
            instance_id,
            condition,
            source,
            applied_round: self.clock.round,
            expires_round,
        });
        Ok(())
    }

    /// Remove all condition instances matching `condition` from `actor`.
    pub fn remove_condition(&mut self, actor: &ActorId, condition: &ConditionId) -> usize {
        let Some(state) = self.conditions.get_mut(actor) else {
            return 0;
        };
        let before = state.active_conditions.len();
        state
            .active_conditions
            .retain(|entry| &entry.condition != condition);
        before - state.active_conditions.len()
    }

    /// Add a non-destructive condition suppression mask (*Unbreakable Heart*, *Remove Fear*, *Death Ward*).
    pub fn add_suppression_mask(
        &mut self,
        actor: ActorId,
        mask_id: String,
        suppressed_conditions: BTreeSet<ConditionId>,
        source: String,
        duration_rounds: Option<u32>,
    ) -> Result<(), LedgerError> {
        let expires_round =
            match duration_rounds {
                Some(dur) => Some(self.clock.round.checked_add(u64::from(dur)).ok_or_else(
                    || LedgerError::Overflow("suppression mask expiry overflow".to_string()),
                )?),
                None => None,
            };
        let state = self.conditions.entry(actor).or_default();
        state
            .suppression_masks
            .retain(|existing| existing.mask_id != mask_id);
        state.suppression_masks.push(ConditionSuppressionMask {
            mask_id,
            suppressed_conditions,
            source,
            applied_round: self.clock.round,
            expires_round,
        });
        Ok(())
    }

    /// True if `condition` is currently covered by at least one non-expired suppression mask.
    pub fn is_condition_suppressed(&self, actor: &ActorId, condition: &ConditionId) -> bool {
        let Some(state) = self.conditions.get(actor) else {
            return false;
        };
        state.suppression_masks.iter().any(|mask| {
            let alive = mask.expires_round.is_none_or(|exp| exp > self.clock.round);
            alive && mask.suppressed_conditions.contains(condition)
        })
    }

    /// Return all non-expired, non-suppressed conditions currently affecting `actor`.
    pub fn effective_conditions(&self, actor: &ActorId) -> Vec<&ActiveCondition> {
        let Some(state) = self.conditions.get(actor) else {
            return Vec::new();
        };
        state
            .active_conditions
            .iter()
            .filter(|entry| {
                let alive = entry.expires_round.is_none_or(|exp| exp > self.clock.round);
                alive && !self.is_condition_suppressed(actor, &entry.condition)
            })
            .collect()
    }

    /// True if `actor` currently suffers the effective (unsuppressed) `condition`.
    pub fn has_effective_condition(&self, actor: &ActorId, condition: &ConditionId) -> bool {
        self.effective_conditions(actor)
            .iter()
            .any(|entry| &entry.condition == condition)
    }

    /// Advance the encounter clock by `rounds` (defaulting to 6 seconds per round),
    /// expiring elapsed clocks, linger states, marks, overlays, conditions, and masks.
    pub fn advance_rounds(&mut self, rounds: u64) -> Result<(), LedgerError> {
        let added_secs = rounds
            .checked_mul(SECONDS_PER_ROUND)
            .ok_or_else(|| LedgerError::Overflow("round seconds overflow".to_string()))?;
        self.clock.round = self
            .clock
            .round
            .checked_add(rounds)
            .ok_or_else(|| LedgerError::Overflow("round counter overflow".to_string()))?;
        self.clock.elapsed_seconds = self
            .clock
            .elapsed_seconds
            .checked_add(added_secs)
            .ok_or_else(|| LedgerError::Overflow("elapsed seconds overflow".to_string()))?;
        self.prune_expired();
        Ok(())
    }

    /// Advance raw elapsed seconds (e.g. out-of-combat rest or travel) without adding rounds,
    /// pruning elapsed lockouts.
    pub fn advance_seconds(&mut self, seconds: u64) -> Result<(), LedgerError> {
        self.clock.elapsed_seconds = self
            .clock
            .elapsed_seconds
            .checked_add(seconds)
            .ok_or_else(|| LedgerError::Overflow("elapsed seconds overflow".to_string()))?;
        self.cooldown_lockouts
            .retain(|_, lockout| lockout.expires_seconds > self.clock.elapsed_seconds);
        Ok(())
    }

    fn prune_expired(&mut self) {
        let now_round = self.clock.round;
        let now_secs = self.clock.elapsed_seconds;

        for clock in self.sustained_clocks.values_mut() {
            if clock.active && clock.expires_round.is_some_and(|exp| exp <= now_round) {
                clock.active = false;
            }
            if clock
                .lingering_until_round
                .is_some_and(|exp| exp <= now_round)
            {
                clock.lingering_until_round = None;
            }
        }
        self.relational_marks
            .retain(|_, mark| mark.active && mark.expires_round.is_none_or(|exp| exp > now_round));
        self.timed_overlays
            .retain(|_, lease| lease.expires_round > now_round);
        self.cooldown_lockouts
            .retain(|_, lockout| lockout.expires_seconds > now_secs);
        for state in self.conditions.values_mut() {
            state
                .active_conditions
                .retain(|c| c.expires_round.is_none_or(|exp| exp > now_round));
            state
                .suppression_masks
                .retain(|m| m.expires_round.is_none_or(|exp| exp > now_round));
            state.temp_hp_pools.retain(|_, pool| {
                pool.remaining > 0 && pool.expires_round.is_none_or(|e| e > now_round)
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mechanisms::encounter_ledger_fingerprint;

    #[test]
    fn relational_marks_keyed_by_source_kind_target_prevent_multi_paladin_collisions() {
        let mut ledger = EncounterLedger::new();
        let paladin_a = ActorId::new("paladin_a");
        let paladin_b = ActorId::new("paladin_b");
        let dragon = ActorId::new("red_dragon");

        let res_a = ledger.apply_relational_mark(ApplyMarkRequest {
            source: paladin_a.clone(),
            kind: "smite_evil".to_string(),
            target: dragon.clone(),
            mechanism_id: MechanismId::new("smite_evil"),
            duration_rounds: None,
            max_targets_per_source: 1,
            replace_oldest_on_exceed: true,
            bypass_dr: true,
            channel_deltas: vec![ChannelDelta::new("combat.attack", "untyped", 4)],
            target_cooldown_hours: None,
        });
        assert!(res_a.is_ok());

        let res_b = ledger.apply_relational_mark(ApplyMarkRequest {
            source: paladin_b.clone(),
            kind: "smite_evil".to_string(),
            target: dragon.clone(),
            mechanism_id: MechanismId::new("smite_evil"),
            duration_rounds: None,
            max_targets_per_source: 1,
            replace_oldest_on_exceed: true,
            bypass_dr: true,
            channel_deltas: vec![ChannelDelta::new("combat.attack", "untyped", 6)],
            target_cooldown_hours: None,
        });
        assert!(res_b.is_ok());

        assert_eq!(ledger.relational_marks.len(), 2);
        let key_a = RelationalMarkKey::new(paladin_a, "smite_evil", dragon.clone());
        let key_b = RelationalMarkKey::new(paladin_b, "smite_evil", dragon);
        assert_eq!(
            ledger
                .relational_marks
                .get(&key_a)
                .map(|m| m.channel_deltas[0].amount),
            Some(4)
        );
        assert_eq!(
            ledger
                .relational_marks
                .get(&key_b)
                .map(|m| m.channel_deltas[0].amount),
            Some(6)
        );
    }

    #[test]
    fn concurrency_slot_radio_skip_linger_and_multi_slot_explicit_eviction() {
        let mut ledger = EncounterLedger::new();
        let bard = ActorId::new("bard");
        let group = ConcurrencyGroupId::new("bardic_performance");

        // Cap = 1 (default): start Inspire Courage with 2 linger rounds.
        let r1 = ledger.start_clock(StartClockRequest {
            actor: bard.clone(),
            clock_id: "inspire_courage".to_string(),
            mechanism_id: MechanismId::new("inspire_courage"),
            display_name: "Inspire Courage".to_string(),
            concurrency: Some(ConcurrencySlot::new(
                group.clone(),
                1,
                ReplacePolicy::SkipLinger,
            )),
            max_duration_rounds: None,
            linger_rounds: 2,
            on_cease_conditions: Vec::new(),
            evict_ids: Vec::new(),
        });
        assert_eq!(r1, Ok(Vec::new()));

        // Radio auto-replace with SkipLinger cancels lingering of Inspire Courage.
        let r2 = ledger.start_clock(StartClockRequest {
            actor: bard.clone(),
            clock_id: "inspire_greatness".to_string(),
            mechanism_id: MechanismId::new("inspire_greatness"),
            display_name: "Inspire Greatness".to_string(),
            concurrency: Some(ConcurrencySlot::new(
                group.clone(),
                1,
                ReplacePolicy::SkipLinger,
            )),
            max_duration_rounds: None,
            linger_rounds: 2,
            on_cease_conditions: Vec::new(),
            evict_ids: Vec::new(),
        });
        assert_eq!(r2, Ok(vec!["clock:inspire_courage".to_string()]));
        let old = ledger
            .sustained_clocks
            .get(&ClockInstanceKey::new(bard.clone(), "inspire_courage"));
        assert_eq!(
            old.map(|c| (c.active, c.lingering_until_round)),
            Some((false, None))
        );

        // Normal cease triggers lingering_until_round = current + 2.
        let ceased = ledger.cease_clock(&bard, "inspire_greatness");
        assert!(ceased.is_ok());
        let ended = ledger
            .sustained_clocks
            .get(&ClockInstanceKey::new(bard, "inspire_greatness"));
        assert_eq!(
            ended.map(|c| (c.active, c.lingering_until_round)),
            Some((false, Some(3)))
        );

        // Multi-slot group (cap == 2, e.g. Inquisitor Second Judgment) requires explicit eviction.
        let inq = ActorId::new("inquisitor");
        let jgroup = ConcurrencyGroupId::new("judgment");
        ledger.set_concurrency_cap(inq.clone(), jgroup.clone(), 2);

        for j in ["destruction", "justice"] {
            let res = ledger.start_clock(StartClockRequest {
                actor: inq.clone(),
                clock_id: j.to_string(),
                mechanism_id: MechanismId::new(format!("judgment_{j}")),
                display_name: format!("Judgment: {j}"),
                concurrency: Some(ConcurrencySlot::new(
                    jgroup.clone(),
                    1,
                    ReplacePolicy::NormalCease,
                )),
                max_duration_rounds: None,
                linger_rounds: 0,
                on_cease_conditions: Vec::new(),
                evict_ids: Vec::new(),
            });
            assert!(res.is_ok());
        }

        // Adding a 3rd judgment without evict_ids must fail with ConcurrencyEvictionRequired.
        let blocked = ledger.start_clock(StartClockRequest {
            actor: inq.clone(),
            clock_id: "protection".to_string(),
            mechanism_id: MechanismId::new("judgment_protection"),
            display_name: "Judgment: Protection".to_string(),
            concurrency: Some(ConcurrencySlot::new(
                jgroup.clone(),
                1,
                ReplacePolicy::NormalCease,
            )),
            max_duration_rounds: None,
            linger_rounds: 0,
            on_cease_conditions: Vec::new(),
            evict_ids: Vec::new(),
        });
        assert!(matches!(
            blocked,
            Err(LedgerError::ConcurrencyEvictionRequired {
                occupied: 2,
                capacity: 2,
                needed_weight: 1,
                ..
            })
        ));

        // Providing explicit eviction succeeds.
        let ok = ledger.start_clock(StartClockRequest {
            actor: inq.clone(),
            clock_id: "protection".to_string(),
            mechanism_id: MechanismId::new("judgment_protection"),
            display_name: "Judgment: Protection".to_string(),
            concurrency: Some(ConcurrencySlot::new(
                jgroup.clone(),
                1,
                ReplacePolicy::NormalCease,
            )),
            max_duration_rounds: None,
            linger_rounds: 0,
            on_cease_conditions: Vec::new(),
            evict_ids: vec!["clock:destruction".to_string()],
        });
        assert_eq!(ok, Ok(vec!["clock:destruction".to_string()]));
        assert_eq!(ledger.group_occupancy(&inq, &jgroup), 2);
    }

    #[test]
    fn martial_flexibility_monotonic_leases_independent_swift_and_paragon_surge_lock() {
        let mut ledger = EncounterLedger::new();
        let brawler = ActorId::new("brawler");
        let flex_group = ConcurrencyGroupId::new("martial_flexibility");
        ledger.set_concurrency_cap(brawler.clone(), flex_group.clone(), 3);

        // Move action: sequential chain [power_attack, cleave] taking weight 2 for 10 rounds.
        let first = ledger.acquire_timed_overlay(AcquireLeaseRequest {
            actor: brawler.clone(),
            mechanism_id: MechanismId::new("martial_flexibility"),
            overlay_kind: "combat_feat_chain".to_string(),
            concurrency: Some(ConcurrencySlot::new(
                flex_group.clone(),
                2,
                ReplacePolicy::SkipLinger,
            )),
            granted_choices: vec!["power_attack".to_string(), "cleave".to_string()],
            duration_rounds: 10,
            action_cost: ActionEconomyCost::Move,
            daily_lock_key: None,
            evict_ids: Vec::new(),
        });
        let (lease1, _) = match first {
            Ok(v) => v,
            Err(err) => panic!("first lease failed: {err}"),
        };
        assert_eq!(lease1, LeaseId::new(1));

        // Advance 3 rounds, then acquire an independent Swift-action 10-round lease (weight 1).
        assert!(ledger.advance_rounds(3).is_ok());
        let second = ledger.acquire_timed_overlay(AcquireLeaseRequest {
            actor: brawler.clone(),
            mechanism_id: MechanismId::new("martial_flexibility_swift"),
            overlay_kind: "combat_feat_swift".to_string(),
            concurrency: Some(ConcurrencySlot::new(
                flex_group.clone(),
                1,
                ReplacePolicy::SkipLinger,
            )),
            granted_choices: vec!["improved_trip".to_string()],
            duration_rounds: 10,
            action_cost: ActionEconomyCost::Swift,
            daily_lock_key: None,
            evict_ids: Vec::new(),
        });
        let (lease2, _) = match second {
            Ok(v) => v,
            Err(err) => panic!("second swift lease failed: {err}"),
        };
        assert_eq!(lease2, LeaseId::new(2));
        assert!(lease2 > lease1);
        assert_eq!(ledger.group_occupancy(&brawler, &flex_group), 3);

        // Advance 7 more rounds (now round 11): lease1 expires at round 11, lease2 survives until 14!
        assert!(ledger.advance_rounds(7).is_ok());
        assert!(!ledger.timed_overlays.contains_key(&lease1));
        assert!(ledger.timed_overlays.contains_key(&lease2));

        // Paragon Surge daily_choice_lock: first casting locks choice; mismatched second fails.
        let caster = ActorId::new("half_elf_sorcerer");
        let ps1 = ledger.acquire_timed_overlay(AcquireLeaseRequest {
            actor: caster.clone(),
            mechanism_id: MechanismId::new("paragon_surge"),
            overlay_kind: "paragon_surge_feat".to_string(),
            concurrency: None,
            granted_choices: vec!["expanded_arcana".to_string()],
            duration_rounds: 10,
            action_cost: ActionEconomyCost::Standard,
            daily_lock_key: Some("paragon_surge".to_string()),
            evict_ids: Vec::new(),
        });
        assert!(ps1.is_ok());

        let ps_mismatch = ledger.acquire_timed_overlay(AcquireLeaseRequest {
            actor: caster.clone(),
            mechanism_id: MechanismId::new("paragon_surge"),
            overlay_kind: "paragon_surge_feat".to_string(),
            concurrency: None,
            granted_choices: vec!["improved_initiative".to_string()],
            duration_rounds: 10,
            action_cost: ActionEconomyCost::Standard,
            daily_lock_key: Some("paragon_surge".to_string()),
            evict_ids: Vec::new(),
        });
        assert!(matches!(
            ps_mismatch,
            Err(LedgerError::DailyChoiceLocked { .. })
        ));

        // Same choice succeeds, and daily reset clears the lock.
        let ps_same = ledger.acquire_timed_overlay(AcquireLeaseRequest {
            actor: caster.clone(),
            mechanism_id: MechanismId::new("paragon_surge"),
            overlay_kind: "paragon_surge_feat".to_string(),
            concurrency: None,
            granted_choices: vec!["expanded_arcana".to_string()],
            duration_rounds: 10,
            action_cost: ActionEconomyCost::Standard,
            daily_lock_key: Some("paragon_surge".to_string()),
            evict_ids: Vec::new(),
        });
        assert!(ps_same.is_ok());
        ledger.reset_cadence(PoolResetCadence::Daily);
        assert!(ledger.daily_choice_locks.is_empty());
    }

    #[test]
    fn witch_hex_24h_lockout_cackle_extension_aura_consent_and_condition_suppression() {
        let mut ledger = EncounterLedger::new();
        let witch = ActorId::new("witch");
        let ogre = ActorId::new("ogre");

        // Witch applies Evil Eye (duration 3 rounds, 24h target lockout).
        assert!(ledger
            .apply_relational_mark(ApplyMarkRequest {
                source: witch.clone(),
                kind: "evil_eye".to_string(),
                target: ogre.clone(),
                mechanism_id: MechanismId::new("hex_evil_eye"),
                duration_rounds: Some(3),
                max_targets_per_source: 0,
                replace_oldest_on_exceed: false,
                bypass_dr: false,
                channel_deltas: vec![ChannelDelta::new("combat.ac", "untyped", -2)],
                target_cooldown_hours: Some(24),
            })
            .is_ok());

        // Re-applying Evil Eye to same ogre fails due to 24h lockout.
        let dup = ledger.apply_relational_mark(ApplyMarkRequest {
            source: witch.clone(),
            kind: "evil_eye".to_string(),
            target: ogre.clone(),
            mechanism_id: MechanismId::new("hex_evil_eye"),
            duration_rounds: Some(3),
            max_targets_per_source: 0,
            replace_oldest_on_exceed: false,
            bypass_dr: false,
            channel_deltas: Vec::new(),
            target_cooldown_hours: Some(24),
        });
        assert!(matches!(dup, Err(LedgerError::LockedOut { .. })));

        // Cackle extends Evil Eye by +1 round (expires 4 -> 5).
        let mark_key = RelationalMarkKey::new(witch, "evil_eye", ogre.clone());
        assert_eq!(ledger.extend_relational_mark(&mark_key, 1), Ok(Some(5)));

        // Skald Inspired Rage consent choices.
        let aura_key = AuraSourceKey::new("skald:inspired_rage");
        ledger.set_active_aura(ActiveAuraState {
            source_key: aura_key.clone(),
            projector: ActorId::new("skald"),
            mechanism_id: MechanismId::new("inspired_rage"),
            label: "Inspired Rage".to_string(),
            radius_feet: 30,
            requires_consent: true,
            own_rage_override_allowed: true,
            active: true,
        });
        let barb = ActorId::new("barbarian");
        let wiz = ActorId::new("wizard");
        assert!(ledger
            .set_aura_consent(barb.clone(), aura_key.clone(), AuraConsent::UseOwnRageStats)
            .is_ok());
        assert_eq!(
            ledger.aura_consent(&barb, &aura_key),
            AuraConsent::UseOwnRageStats
        );
        assert_eq!(ledger.aura_consent(&wiz, &aura_key), AuraConsent::Decline);

        // Condition suppression mask (Unbreakable Heart suppresses confused for 2 rounds while confused lasts 5).
        let confused = ConditionId::new("confused");
        assert!(ledger
            .apply_condition(
                ogre.clone(),
                "confusion_spell".to_string(),
                confused.clone(),
                "Confusion".to_string(),
                Some(5),
            )
            .is_ok());
        assert!(ledger.has_effective_condition(&ogre, &confused));

        let mask_set = BTreeSet::from([confused.clone()]);
        assert!(ledger
            .add_suppression_mask(
                ogre.clone(),
                "unbreakable_heart".to_string(),
                mask_set,
                "Unbreakable Heart".to_string(),
                Some(2),
            )
            .is_ok());
        assert!(ledger.is_condition_suppressed(&ogre, &confused));
        assert!(!ledger.has_effective_condition(&ogre, &confused));

        // After 2 rounds, Unbreakable Heart expires and Confusion resumes automatically!
        assert!(ledger.advance_rounds(2).is_ok());
        assert!(!ledger.is_condition_suppressed(&ogre, &confused));
        assert!(ledger.has_effective_condition(&ogre, &confused));

        // Deterministic canonical fingerprint changes when state changes.
        let fp1 = encounter_ledger_fingerprint(&ledger);
        assert!(fp1.starts_with("fnv1a64:"));
        assert!(ledger.advance_rounds(1).is_ok());
        let fp2 = encounter_ledger_fingerprint(&ledger);
        assert_ne!(fp1, fp2);
    }

    #[test]
    fn failed_lease_preserves_daily_lock_normal_cease_eviction_applies_conditions_and_mark_caps_enforce(
    ) {
        let mut ledger = EncounterLedger::new();

        // 1. Atomicity: failed acquire_timed_overlay (ConcurrencyEvictionRequired) must NOT mutate daily_choice_locks.
        let caster = ActorId::new("half_elf_brawler");
        let group = ConcurrencyGroupId::new("flex");
        ledger.set_concurrency_cap(caster.clone(), group.clone(), 2);
        assert!(ledger
            .acquire_timed_overlay(AcquireLeaseRequest {
                actor: caster.clone(),
                mechanism_id: MechanismId::new("flex_a"),
                overlay_kind: "flex".to_string(),
                concurrency: Some(ConcurrencySlot::new(
                    group.clone(),
                    2,
                    ReplacePolicy::SkipLinger,
                )),
                granted_choices: vec!["power_attack".to_string(), "cleave".to_string()],
                duration_rounds: 10,
                action_cost: ActionEconomyCost::Move,
                daily_lock_key: None,
                evict_ids: Vec::new(),
            })
            .is_ok());

        let failed_ps = ledger.acquire_timed_overlay(AcquireLeaseRequest {
            actor: caster.clone(),
            mechanism_id: MechanismId::new("paragon_surge"),
            overlay_kind: "paragon_surge".to_string(),
            concurrency: Some(ConcurrencySlot::new(group, 1, ReplacePolicy::SkipLinger)),
            granted_choices: vec!["expanded_arcana".to_string()],
            duration_rounds: 10,
            action_cost: ActionEconomyCost::Standard,
            daily_lock_key: Some("paragon_surge".to_string()),
            evict_ids: Vec::new(),
        });
        assert!(matches!(
            failed_ps,
            Err(LedgerError::ConcurrencyEvictionRequired { .. })
        ));
        assert!(ledger.daily_choice_locks.is_empty());

        // 2. NormalCease eviction applies on_cease_conditions AND linger rounds.
        let barb = ActorId::new("barbarian");
        let stance_group = ConcurrencyGroupId::new("rage_stance");
        assert!(ledger
            .start_clock(StartClockRequest {
                actor: barb.clone(),
                clock_id: "bloodrage".to_string(),
                mechanism_id: MechanismId::new("bloodrage"),
                display_name: "Bloodrage".to_string(),
                concurrency: Some(ConcurrencySlot::new(
                    stance_group.clone(),
                    1,
                    ReplacePolicy::NormalCease,
                )),
                max_duration_rounds: None,
                linger_rounds: 1,
                on_cease_conditions: vec![ConditionId::new("fatigued")],
                evict_ids: Vec::new(),
            })
            .is_ok());
        assert!(ledger
            .start_clock(StartClockRequest {
                actor: barb.clone(),
                clock_id: "calm_stance".to_string(),
                mechanism_id: MechanismId::new("calm_stance"),
                display_name: "Calm Stance".to_string(),
                concurrency: Some(ConcurrencySlot::new(
                    stance_group,
                    1,
                    ReplacePolicy::NormalCease,
                )),
                max_duration_rounds: None,
                linger_rounds: 0,
                on_cease_conditions: Vec::new(),
                evict_ids: Vec::new(),
            })
            .is_ok());
        assert!(ledger.has_effective_condition(&barb, &ConditionId::new("fatigued")));
        let displaced = ledger
            .sustained_clocks
            .get(&ClockInstanceKey::new(barb, "bloodrage"));
        assert_eq!(displaced.and_then(|c| c.lingering_until_round), Some(2));

        // 3. Per-source mark target cap enforcement: replace_oldest_on_exceed = true vs false,
        //    while keeping distinct sources' marks untouched.
        let pal_a = ActorId::new("paladin_a");
        let pal_b = ActorId::new("paladin_b");
        let boss_1 = ActorId::new("boss_1");
        let boss_2 = ActorId::new("boss_2");

        for (src, tgt) in [(&pal_a, &boss_1), (&pal_b, &boss_1)] {
            assert!(ledger
                .apply_relational_mark(ApplyMarkRequest {
                    source: src.clone(),
                    kind: "smite_evil".to_string(),
                    target: tgt.clone(),
                    mechanism_id: MechanismId::new("smite_evil"),
                    duration_rounds: None,
                    max_targets_per_source: 1,
                    replace_oldest_on_exceed: true,
                    bypass_dr: true,
                    channel_deltas: Vec::new(),
                    target_cooldown_hours: None,
                })
                .is_ok());
        }

        // Strict cap (replace_oldest_on_exceed = false) rejects a second target for paladin_a.
        let rejected = ledger.apply_relational_mark(ApplyMarkRequest {
            source: pal_a.clone(),
            kind: "smite_evil".to_string(),
            target: boss_2.clone(),
            mechanism_id: MechanismId::new("smite_evil"),
            duration_rounds: None,
            max_targets_per_source: 1,
            replace_oldest_on_exceed: false,
            bypass_dr: true,
            channel_deltas: Vec::new(),
            target_cooldown_hours: None,
        });
        assert!(matches!(
            rejected,
            Err(LedgerError::MarkTargetCapExceeded { max_targets: 1, .. })
        ));
        assert!(ledger
            .relational_marks
            .contains_key(&RelationalMarkKey::new(
                pal_a.clone(),
                "smite_evil",
                boss_1.clone()
            )));

        // replace_oldest_on_exceed = true evicts paladin_a's boss_1 mark and keeps paladin_b's boss_1 mark!
        assert!(ledger
            .apply_relational_mark(ApplyMarkRequest {
                source: pal_a.clone(),
                kind: "smite_evil".to_string(),
                target: boss_2.clone(),
                mechanism_id: MechanismId::new("smite_evil"),
                duration_rounds: None,
                max_targets_per_source: 1,
                replace_oldest_on_exceed: true,
                bypass_dr: true,
                channel_deltas: Vec::new(),
                target_cooldown_hours: None,
            })
            .is_ok());
        assert!(!ledger
            .relational_marks
            .contains_key(&RelationalMarkKey::new(
                pal_a.clone(),
                "smite_evil",
                boss_1.clone()
            )));
        assert!(ledger
            .relational_marks
            .contains_key(&RelationalMarkKey::new(pal_a, "smite_evil", boss_2)));
        assert!(ledger
            .relational_marks
            .contains_key(&RelationalMarkKey::new(pal_b, "smite_evil", boss_1)));
    }

    #[test]
    fn mark_multi_target_evicts_oldest_allows_refresh_and_skip_linger_skips_cease_conditions() {
        let mut ledger = EncounterLedger::new();
        let slayer = ActorId::new("slayer");
        let foes = [
            ActorId::new("foe_1"),
            ActorId::new("foe_2"),
            ActorId::new("foe_3"),
        ];

        // Cap = 2 in same round: applying foe_1, foe_2, foe_3 evicts oldest (foe_1).
        for foe in &foes {
            assert!(ledger
                .apply_relational_mark(ApplyMarkRequest {
                    source: slayer.clone(),
                    kind: "studied_target".to_string(),
                    target: foe.clone(),
                    mechanism_id: MechanismId::new("studied_target"),
                    duration_rounds: None,
                    max_targets_per_source: 2,
                    replace_oldest_on_exceed: true,
                    bypass_dr: false,
                    channel_deltas: Vec::new(),
                    target_cooldown_hours: None,
                })
                .is_ok());
        }
        assert!(!ledger
            .relational_marks
            .contains_key(&RelationalMarkKey::new(
                slayer.clone(),
                "studied_target",
                foes[0].clone(),
            )));
        assert!(ledger
            .relational_marks
            .contains_key(&RelationalMarkKey::new(
                slayer.clone(),
                "studied_target",
                foes[1].clone(),
            )));
        assert!(ledger
            .relational_marks
            .contains_key(&RelationalMarkKey::new(
                slayer.clone(),
                "studied_target",
                foes[2].clone(),
            )));

        // Refreshing an existing active mark at cap succeeds even with replace_oldest_on_exceed = false.
        assert!(ledger
            .apply_relational_mark(ApplyMarkRequest {
                source: slayer.clone(),
                kind: "studied_target".to_string(),
                target: foes[1].clone(),
                mechanism_id: MechanismId::new("studied_target"),
                duration_rounds: Some(5),
                max_targets_per_source: 2,
                replace_oldest_on_exceed: false,
                bypass_dr: false,
                channel_deltas: Vec::new(),
                target_cooldown_hours: None,
            })
            .is_ok());

        // SkipLinger eviction does NOT apply on_cease_conditions.
        let bard = ActorId::new("skald");
        let perf = ConcurrencyGroupId::new("performance");
        assert!(ledger
            .start_clock(StartClockRequest {
                actor: bard.clone(),
                clock_id: "song_a".to_string(),
                mechanism_id: MechanismId::new("song_a"),
                display_name: "Song A".to_string(),
                concurrency: Some(ConcurrencySlot::new(
                    perf.clone(),
                    1,
                    ReplacePolicy::SkipLinger,
                )),
                max_duration_rounds: None,
                linger_rounds: 2,
                on_cease_conditions: vec![ConditionId::new("fatigued")],
                evict_ids: Vec::new(),
            })
            .is_ok());
        assert!(ledger
            .start_clock(StartClockRequest {
                actor: bard.clone(),
                clock_id: "song_b".to_string(),
                mechanism_id: MechanismId::new("song_b"),
                display_name: "Song B".to_string(),
                concurrency: Some(ConcurrencySlot::new(perf, 1, ReplacePolicy::SkipLinger)),
                max_duration_rounds: None,
                linger_rounds: 0,
                on_cease_conditions: Vec::new(),
                evict_ids: Vec::new(),
            })
            .is_ok());
        assert!(!ledger.has_effective_condition(&bard, &ConditionId::new("fatigued")));

        // Overflow in acquire_timed_overlay also preserves daily_choice_locks atomically.
        ledger.clock.round = u64::MAX;
        let overflow_res = ledger.acquire_timed_overlay(AcquireLeaseRequest {
            actor: bard,
            mechanism_id: MechanismId::new("paragon_surge"),
            overlay_kind: "paragon_surge".to_string(),
            concurrency: None,
            granted_choices: vec!["expanded_arcana".to_string()],
            duration_rounds: 1,
            action_cost: ActionEconomyCost::Standard,
            daily_lock_key: Some("paragon_surge".to_string()),
            evict_ids: Vec::new(),
        });
        assert!(matches!(overflow_res, Err(LedgerError::Overflow(_))));
        assert!(ledger.daily_choice_locks.is_empty());
    }

    #[test]
    fn encounter_ledger_serde_json_round_trip_with_all_struct_keyed_tables() {
        let mut ledger = EncounterLedger::new();
        let hero = ActorId::new("hero");
        let ally = ActorId::new("ally");
        let foe = ActorId::new("foe");
        let group = ConcurrencyGroupId::new("performance");

        ledger.register_pool(
            hero.clone(),
            PoolId::new("ki_pool"),
            5,
            PoolResetCadence::Daily,
        );
        ledger.set_concurrency_cap(hero.clone(), group.clone(), 2);
        assert!(ledger
            .start_clock(StartClockRequest {
                actor: hero.clone(),
                clock_id: "raging_song".to_string(),
                mechanism_id: MechanismId::new("raging_song"),
                display_name: "Raging Song".to_string(),
                concurrency: Some(ConcurrencySlot::new(group, 1, ReplacePolicy::NormalCease)),
                max_duration_rounds: Some(10),
                linger_rounds: 0,
                on_cease_conditions: Vec::new(),
                evict_ids: Vec::new(),
            })
            .is_ok());
        assert!(ledger
            .apply_relational_mark(ApplyMarkRequest {
                source: hero.clone(),
                kind: "smite_evil".to_string(),
                target: foe.clone(),
                mechanism_id: MechanismId::new("smite_evil"),
                duration_rounds: Some(10),
                max_targets_per_source: 1,
                replace_oldest_on_exceed: true,
                bypass_dr: true,
                channel_deltas: vec![ChannelDelta::new("combat.attack", "untyped", 4)],
                target_cooldown_hours: Some(24),
            })
            .is_ok());
        assert!(ledger
            .acquire_timed_overlay(AcquireLeaseRequest {
                actor: hero.clone(),
                mechanism_id: MechanismId::new("paragon_surge"),
                overlay_kind: "paragon_surge".to_string(),
                concurrency: None,
                granted_choices: vec!["expanded_arcana".to_string()],
                duration_rounds: 5,
                action_cost: ActionEconomyCost::Standard,
                daily_lock_key: Some("paragon_surge".to_string()),
                evict_ids: Vec::new(),
            })
            .is_ok());
        assert!(ledger
            .set_aura_consent(
                ally,
                AuraSourceKey::new("raging_song"),
                AuraConsent::AcceptExternal,
            )
            .is_ok());

        let json = match serde_json::to_string(&ledger) {
            Ok(s) => s,
            Err(err) => panic!("EncounterLedger JSON serialize failed: {err}"),
        };
        let restored: EncounterLedger = match serde_json::from_str(&json) {
            Ok(l) => l,
            Err(err) => panic!("EncounterLedger JSON deserialize failed: {err}"),
        };
        assert_eq!(restored, ledger);
        assert_eq!(restored.pools.len(), 1);
        assert_eq!(restored.sustained_clocks.len(), 1);
        assert_eq!(restored.concurrency_caps.len(), 1);
        assert_eq!(restored.relational_marks.len(), 1);
        assert_eq!(restored.daily_choice_locks.len(), 1);
        assert_eq!(restored.aura_consents.len(), 1);
        assert_eq!(restored.cooldown_lockouts.len(), 1);
    }
}
