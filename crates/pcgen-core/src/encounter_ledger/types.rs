use crate::coords::{AuraSourceKey, LeaseId};
use crate::mechanisms::{
    ActionEconomyCost, ActorId, AuraConsent, ChannelDelta, ConcurrencyGroupId, ConcurrencySlot,
    ConditionId, MechanismId, PoolId, PoolResetCadence,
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
