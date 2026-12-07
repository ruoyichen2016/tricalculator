//! Canonical `EncounterLedger` adapters for `items_and_features`:
//! - Staff daily recharge & item charges (Table 2 `pools` + Table 7 `cooldown_lockouts`)
//! - Class feature daily pools (`class_features.rs` / `class_actions.rs` / `feature_resolution.rs`)
//! - Timed fear (`fear.rs`), poison (`poison_use.rs`, `poison_damage.rs`), and environment
//!   (`environment.rs`) effects (Table 3 `sustained_clocks`, Table 7 `cooldown_lockouts`,
//!   Table 8 `conditions` + non-destructive `suppression_masks` + HP buffers).

use super::{ItemCastResolution, StaffEditionRule, StaffRechargeRequest, StaffRechargeResolution};
use crate::{
    class_play::PlayResult,
    primitives::{
        ledger_error_to_engine_error,
        pool::{
            ledger_pool_counter, spend_ledger_pool, sync_ledger_hp_from_play, sync_ledger_pool,
            DailyCounter, LedgerPoolSpendRequest,
        },
        timed::{
            is_lockout_active, is_sustained_clock_active, record_lockout_seconds,
            sync_ledger_clock_from_seconds, SECONDS_PER_ROUND,
        },
    },
    CharacterDraft, Engine, EngineError, EngineResult,
};
use pcgen_core::{
    class_play::{ClassPlay, FeatureRequest, TriggerItem, TriggerKind},
    dragon_aura::DraconicAdaptation,
    encounter_ledger::{EncounterLedger, LockoutKey, PoolKey, StartClockRequest},
    fear::FrightfulPresenceRequest,
    magic::SpellRule,
    mechanisms::{ActorId, ConditionId, MechanismId, PoolId, PoolResetCadence},
};
use std::collections::BTreeSet;

/// Standard maximum charge capacity for spell-trigger wands.
pub const WAND_MAX_CHARGES: u32 = 50;
/// Default daily charge capacity for daily-use rods when not explicitly registered.
pub const DEFAULT_ROD_DAILY_CHARGES: u32 = 3;
/// Secondary poison save onset delay (1 minute = 60 seconds).
pub const POISON_SECONDARY_DELAY_SECONDS: u64 = 60;

/// Prefix for Table 2 spell-trigger item charge pools (`wands`, `staves`).
pub const ITEM_CHARGE_POOL_PREFIX: &str = "item_charges:";
/// Prefix for Table 2 daily-reset rod/item charge pools (`PoolResetCadence::Daily`).
pub const ROD_DAILY_CHARGE_POOL_PREFIX: &str = "item_rod_daily:";
/// Prefix for Table 2 encounter-reset item charge pools (`PoolResetCadence::Encounter`).
pub const ENCOUNTER_ITEM_CHARGE_POOL_PREFIX: &str = "item_encounter:";

/// Prefix for Table 2 class feature daily pools (`PoolResetCadence::Daily`).
pub const CLASS_FEATURE_DAILY_POOL_PREFIX: &str = "class_feature:daily:";
/// Canonical Table 2 daily pool ID for Guardian Spirit save replacement.
pub const GUARDIAN_SPIRIT_SAVE_POOL_ID: &str = "class_feature:daily:guardian_spirit_save";
/// Canonical Table 2 daily pool ID for Wu Jen Watchful Spirit initiative rerolls.
pub const WATCHFUL_SPIRIT_INITIATIVE_POOL_ID: &str =
    "class_feature:daily:watchful_spirit_initiative";
/// Canonical Table 2 daily pool ID for Bardic Music daily uses.
pub const BARDIC_MUSIC_DAILY_POOL_ID: &str = "class_feature:daily:bardic_music";

/// Table 7 lockout kind for per-source 24-hour Frightful Presence save immunity.
pub const FRIGHTFUL_PRESENCE_LOCKOUT_KIND: &str = "fear:frightful_presence_save_immunity";
/// Table 7 lockout kind for general 24-hour fear save immunity.
pub const FEAR_IMMUNITY_LOCKOUT_KIND: &str = "fear:save_immunity";
/// Table 3 sustained-clock prefix for active fear effects.
pub const FEAR_CLOCK_PREFIX: &str = "fear:effect:";
/// Table 8 condition instance prefix for active fear conditions.
pub const FEAR_CONDITION_PREFIX: &str = "fear:cond:";
/// Table 8 non-destructive suppression mask prefix for fear suppression (e.g. *Remove Fear*).
pub const FEAR_SUPPRESSION_MASK_PREFIX: &str = "fear:suppress:";

/// Table 7 lockout kind prefix for unresolved 60-second secondary poison onset windows.
pub const POISON_SECONDARY_WINDOW_LOCKOUT_KIND: &str = "poison:secondary_onset_wait";
/// Table 3 sustained-clock prefix for source-bound temporary poison conditions.
pub const POISON_CLOCK_PREFIX: &str = "poison:cond_clock:";
/// Table 8 condition instance prefix for source-bound temporary poison conditions.
pub const POISON_CONDITION_PREFIX: &str = "poison:cond:";
/// Table 8 non-destructive suppression mask prefix for *Neutralize Poison* protections.
pub const POISON_NEUTRALIZE_MASK_PREFIX: &str = "poison:neutralize:";
/// Table 3 sustained-clock prefix for active *Neutralize Poison* protections.
pub const POISON_NEUTRALIZE_CLOCK_PREFIX: &str = "poison:neutralize_clock:";

/// Table 8 condition instance prefix for `"Sleep in armor"` fatigue/exhaustion.
pub const ENVIRONMENT_ARMOR_FATIGUE_PREFIX: &str = "environment:armor_sleep:";
/// Table 3 sustained-clock prefix for active Draconic Adaptation environmental effects.
pub const ENVIRONMENT_ADAPTATION_CLOCK_PREFIX: &str = "environment:draconic_adaptation:";
/// Table 3 sustained-clock prefix for active tracked Feather Fall descents.
pub const ENVIRONMENT_FEATHER_DESCENT_CLOCK_PREFIX: &str = "environment:feather_descent:";
/// Table 8 non-destructive suppression mask prefix for environmental protection (*Endure Elements*).
pub const ENVIRONMENT_SUPPRESSION_MASK_PREFIX: &str = "environment:suppress:";

fn normalize_slug(raw: &str) -> String {
    raw.trim()
        .to_ascii_lowercase()
        .chars()
        .map(|ch| {
            if ch.is_ascii_alphanumeric() || ch == '_' || ch == '-' || ch == ':' {
                ch
            } else {
                '_'
            }
        })
        .collect()
}

fn seconds_to_rounds_ceil(seconds: u64) -> u32 {
    u32::try_from(seconds.div_ceil(SECONDS_PER_ROUND))
        .unwrap_or(u32::MAX)
        .max(1)
}

fn clear_prefixed_clocks(ledger: &mut EncounterLedger, prefix: &str) -> EngineResult<()> {
    let keys: Vec<(ActorId, String)> = ledger
        .sustained_clocks
        .keys()
        .filter(|key| key.clock_id.starts_with(prefix))
        .map(|key| (key.actor.clone(), key.clock_id.clone()))
        .collect();
    for (actor, clock_id) in keys {
        ledger
            .cease_clock(&actor, &clock_id)
            .map_err(ledger_error_to_engine_error)?;
    }
    Ok(())
}

fn clear_prefixed_conditions(ledger: &mut EncounterLedger, prefix: &str) {
    for state in ledger.conditions.values_mut() {
        state
            .active_conditions
            .retain(|entry| !entry.instance_id.starts_with(prefix));
    }
}

fn clear_prefixed_suppression_masks(ledger: &mut EncounterLedger, prefix: &str) {
    for state in ledger.conditions.values_mut() {
        state
            .suppression_masks
            .retain(|mask| !mask.mask_id.starts_with(prefix));
    }
}

fn fear_condition_set() -> BTreeSet<ConditionId> {
    BTreeSet::from([
        ConditionId::new("shaken"),
        ConditionId::new("frightened"),
        ConditionId::new("panicked"),
    ])
}

fn poison_suppressed_condition_set() -> BTreeSet<ConditionId> {
    [
        "poisoned",
        "blinded",
        "deafened",
        "confused",
        "dazed",
        "dazzled",
        "exhausted",
        "fatigued",
        "nauseated",
        "sickened",
        "stunned",
        "paralyzed",
        "unconscious",
    ]
    .into_iter()
    .map(ConditionId::new)
    .collect()
}

/// Edition-appropriate maximum charge capacity for a spell-trigger item.
pub const fn trigger_item_max_charges(kind: TriggerKind, edition: StaffEditionRule) -> u32 {
    match kind {
        TriggerKind::Wand => WAND_MAX_CHARGES,
        TriggerKind::Staff => edition.max_charges(),
    }
}

/// Canonical Table 2 [`PoolId`] for a spell-trigger item's charge pool (`wand` / `staff`).
pub fn item_charge_pool_id(item_id: &str) -> EngineResult<PoolId> {
    let trimmed = item_id.trim();
    if trimmed.is_empty() {
        return Err(EngineError::invalid_input("Item ID is required"));
    }
    Ok(PoolId::new(format!(
        "{ITEM_CHARGE_POOL_PREFIX}{}",
        normalize_slug(trimmed)
    )))
}

/// Canonical Table 2 [`PoolId`] for a daily-charged rod or item (`PoolResetCadence::Daily`).
pub fn rod_daily_pool_id(rod_id: &str) -> EngineResult<PoolId> {
    let trimmed = rod_id.trim();
    if trimmed.is_empty() {
        return Err(EngineError::invalid_input("Rod ID is required"));
    }
    Ok(PoolId::new(format!(
        "{ROD_DAILY_CHARGE_POOL_PREFIX}{}",
        normalize_slug(trimmed)
    )))
}

/// Canonical Table 2 [`PoolId`] for an encounter-charged item (`PoolResetCadence::Encounter`).
pub fn encounter_item_pool_id(item_id: &str) -> EngineResult<PoolId> {
    let trimmed = item_id.trim();
    if trimmed.is_empty() {
        return Err(EngineError::invalid_input("Item ID is required"));
    }
    Ok(PoolId::new(format!(
        "{ENCOUNTER_ITEM_CHARGE_POOL_PREFIX}{}",
        normalize_slug(trimmed)
    )))
}

/// Canonical Table 2 [`PoolId`] for a daily class feature resource key.
pub fn class_feature_daily_pool_id(daily_key: &str) -> EngineResult<PoolId> {
    let trimmed = daily_key.trim();
    if trimmed.is_empty() {
        return Err(EngineError::invalid_input(
            "Class feature daily pool key is required",
        ));
    }
    Ok(PoolId::new(format!(
        "{CLASS_FEATURE_DAILY_POOL_PREFIX}{}",
        normalize_slug(trimmed)
    )))
}

/// Register or update an item charge pool in Table 2 (`pools`) with an explicit [`PoolResetCadence`].
pub fn register_item_charge_pool(
    ledger: &mut EncounterLedger,
    actor: &ActorId,
    item_id: &str,
    capacity: u32,
    remaining_charges: u32,
    cadence: PoolResetCadence,
) -> EngineResult<PoolId> {
    if capacity == 0 {
        return Err(EngineError::invalid_input(
            "Item charge pool capacity must be positive",
        ));
    }
    let pool_id = match cadence {
        PoolResetCadence::Daily => rod_daily_pool_id(item_id)?,
        PoolResetCadence::Encounter => encounter_item_pool_id(item_id)?,
        PoolResetCadence::Manual | PoolResetCadence::PerRound => item_charge_pool_id(item_id)?,
    };
    let effective_cap = capacity.max(remaining_charges);
    let spent = effective_cap.saturating_sub(remaining_charges);
    sync_ledger_pool(
        ledger,
        actor,
        &pool_id,
        DailyCounter {
            spent,
            capacity: effective_cap,
        },
        cadence,
    );
    Ok(pool_id)
}

/// Synchronize spell-trigger item charges (`wands`, `staves`), daily-use rod pools
/// (`PoolResetCadence::Daily`), and per-encounter item pools (`PoolResetCadence::Encounter`)
/// from `ClassPlay` onto `EncounterLedger` Table 2 (`pools`).
pub fn sync_item_charges_to_ledger(
    state: &ClassPlay,
    edition: StaffEditionRule,
    ledger: &mut EncounterLedger,
) -> EngineResult<()> {
    sync_ledger_clock_from_seconds(ledger, state.scene.encounter.seconds)?;
    let self_actor = ActorId::new("self");

    for (item_id, item) in &state.scene.resources.trigger_items {
        let pool_id = item_charge_pool_id(item_id)?;
        let capacity = trigger_item_max_charges(item.kind, edition).max(item.charges);
        let spent = capacity.saturating_sub(item.charges);
        sync_ledger_pool(
            ledger,
            &self_actor,
            &pool_id,
            DailyCounter { spent, capacity },
            PoolResetCadence::Manual,
        );
    }

    for (key, &spent) in &state.scene.resources.daily {
        if key.starts_with(ROD_DAILY_CHARGE_POOL_PREFIX) {
            let pool_id = PoolId::new(key.as_str());
            let existing =
                ledger_pool_counter(ledger, &self_actor, &pool_id, DEFAULT_ROD_DAILY_CHARGES);
            let capacity = existing.capacity.max(DEFAULT_ROD_DAILY_CHARGES).max(spent);
            sync_ledger_pool(
                ledger,
                &self_actor,
                &pool_id,
                DailyCounter { spent, capacity },
                PoolResetCadence::Daily,
            );
        } else if key.starts_with(ENCOUNTER_ITEM_CHARGE_POOL_PREFIX) {
            let pool_id = PoolId::new(key.as_str());
            let existing = ledger_pool_counter(ledger, &self_actor, &pool_id, 1);
            let capacity = existing.capacity.max(1).max(spent);
            sync_ledger_pool(
                ledger,
                &self_actor,
                &pool_id,
                DailyCounter { spent, capacity },
                PoolResetCadence::Encounter,
            );
        }
    }

    Ok(())
}

/// Spend `amount` charges from a spell-trigger item (`wand` / `staff`) in Table 2 (`pools`),
/// keeping `state.scene.resources.trigger_items[item_id].charges` synchronized when provided.
pub fn spend_item_charges_in_ledger(
    ledger: &mut EncounterLedger,
    state: Option<&mut ClassPlay>,
    actor: &ActorId,
    item_id: &str,
    amount: u32,
    edition: StaffEditionRule,
) -> EngineResult<DailyCounter> {
    if amount == 0 {
        return Err(EngineError::invalid_input(
            "Item charge spend must be positive",
        ));
    }
    let pool_id = item_charge_pool_id(item_id)?;
    let key = PoolKey::new(actor.clone(), pool_id.clone());
    let mirror = state
        .as_ref()
        .and_then(|play| play.scene.resources.trigger_items.get(item_id))
        .map(|item| {
            let cap = trigger_item_max_charges(item.kind, edition).max(item.charges);
            DailyCounter {
                spent: cap.saturating_sub(item.charges),
                capacity: cap,
            }
        });

    let (capacity, cadence) = match (ledger.pools.get(&key).cloned(), mirror) {
        (Some(existing), Some(mirror_counter)) => {
            let merged_cap = existing.capacity.max(mirror_counter.capacity);
            let existing_rem = existing.remaining();
            let mirror_rem = mirror_counter.remaining();
            let authoritative_rem = existing_rem.min(mirror_rem);
            let merged_spent = merged_cap.saturating_sub(authoritative_rem);
            sync_ledger_pool(
                ledger,
                actor,
                &pool_id,
                DailyCounter {
                    spent: merged_spent,
                    capacity: merged_cap,
                },
                existing.cadence,
            );
            (merged_cap, existing.cadence)
        }
        (None, Some(mirror_counter)) => {
            sync_ledger_pool(
                ledger,
                actor,
                &pool_id,
                mirror_counter,
                PoolResetCadence::Manual,
            );
            (mirror_counter.capacity, PoolResetCadence::Manual)
        }
        (Some(existing), None) => (existing.capacity, existing.cadence),
        (None, None) => (0, PoolResetCadence::Manual),
    };

    let (_, after) = spend_ledger_pool(
        ledger,
        LedgerPoolSpendRequest {
            actor,
            pool_id: &pool_id,
            capacity,
            amount,
            cadence,
            clamp_to_remaining: false,
        },
    )?;

    if let Some(play) = state {
        if let Some(item) = play.scene.resources.trigger_items.get_mut(item_id) {
            item.charges = after.remaining();
        }
    }
    Ok(after)
}

/// Credit a PF1 staff recharge (`+1 charge`) into Table 2 (`pools`) and synchronize the
/// `ClassPlay.scene.resources.trigger_items` mirror when present.
pub fn credit_staff_recharge_in_ledger(
    ledger: &mut EncounterLedger,
    state: Option<&mut ClassPlay>,
    actor: &ActorId,
    staff_id: &str,
    updated_staff: &TriggerItem,
    edition: StaffEditionRule,
) -> EngineResult<DailyCounter> {
    let pool_id = item_charge_pool_id(staff_id)?;
    let capacity = trigger_item_max_charges(updated_staff.kind, edition).max(updated_staff.charges);
    let counter = DailyCounter {
        spent: capacity.saturating_sub(updated_staff.charges),
        capacity,
    };
    sync_ledger_pool(ledger, actor, &pool_id, counter, PoolResetCadence::Manual);
    if let Some(play) = state {
        if let Some(existing) = play.scene.resources.trigger_items.get_mut(staff_id) {
            existing.charges = updated_staff.charges;
        }
    }
    Ok(counter)
}

/// Spend `amount` daily charges from a rod or daily-use item (`PoolResetCadence::Daily`),
/// mirroring spent count into `state.scene.resources.daily` when provided.
pub fn spend_rod_daily_charge_in_ledger(
    ledger: &mut EncounterLedger,
    state: Option<&mut ClassPlay>,
    actor: &ActorId,
    rod_id: &str,
    uses_per_day: u32,
    amount: u32,
) -> EngineResult<DailyCounter> {
    if uses_per_day == 0 || amount == 0 {
        return Err(EngineError::invalid_input(
            "Rod daily capacity and charge spend must be positive",
        ));
    }
    let pool_id = rod_daily_pool_id(rod_id)?;
    let mirror_spent = state
        .as_ref()
        .and_then(|play| play.scene.resources.daily.get(pool_id.as_str()).copied())
        .unwrap_or(0);
    let ledger_spent = ledger_pool_counter(ledger, actor, &pool_id, uses_per_day).spent;
    sync_ledger_pool(
        ledger,
        actor,
        &pool_id,
        DailyCounter {
            spent: mirror_spent.max(ledger_spent),
            capacity: uses_per_day,
        },
        PoolResetCadence::Daily,
    );
    let (_, after) = spend_ledger_pool(
        ledger,
        LedgerPoolSpendRequest {
            actor,
            pool_id: &pool_id,
            capacity: uses_per_day,
            amount,
            cadence: PoolResetCadence::Daily,
            clamp_to_remaining: false,
        },
    )?;
    if let Some(play) = state {
        play.scene
            .resources
            .daily
            .insert(pool_id.as_str().to_string(), after.spent);
    }
    Ok(after)
}

/// Spend `amount` per-encounter charges from an encounter-charged item (`PoolResetCadence::Encounter`),
/// mirroring spent count into `state.scene.resources.daily` when provided.
pub fn spend_encounter_item_charge_in_ledger(
    ledger: &mut EncounterLedger,
    state: Option<&mut ClassPlay>,
    actor: &ActorId,
    item_id: &str,
    uses_per_encounter: u32,
    amount: u32,
) -> EngineResult<DailyCounter> {
    if uses_per_encounter == 0 || amount == 0 {
        return Err(EngineError::invalid_input(
            "Encounter item capacity and charge spend must be positive",
        ));
    }
    let pool_id = encounter_item_pool_id(item_id)?;
    let mirror_spent = state
        .as_ref()
        .and_then(|play| play.scene.resources.daily.get(pool_id.as_str()).copied())
        .unwrap_or(0);
    let ledger_spent = ledger_pool_counter(ledger, actor, &pool_id, uses_per_encounter).spent;
    sync_ledger_pool(
        ledger,
        actor,
        &pool_id,
        DailyCounter {
            spent: mirror_spent.max(ledger_spent),
            capacity: uses_per_encounter,
        },
        PoolResetCadence::Encounter,
    );
    let (_, after) = spend_ledger_pool(
        ledger,
        LedgerPoolSpendRequest {
            actor,
            pool_id: &pool_id,
            capacity: uses_per_encounter,
            amount,
            cadence: PoolResetCadence::Encounter,
            clamp_to_remaining: false,
        },
    )?;
    if let Some(play) = state {
        play.scene
            .resources
            .daily
            .insert(pool_id.as_str().to_string(), after.spent);
    }
    Ok(after)
}

/// Synchronize acquired class feature daily pools (`ResolvedClassFeature::daily_uses`,
/// Wu Jen Watchful Spirit, Guardian Spirit save replacement, and Bardic Music daily uses)
/// from `draft` / `state` onto `EncounterLedger` Table 2 (`pools`).
pub fn sync_class_feature_daily_pools_to_ledger(
    engine: &Engine,
    draft: &CharacterDraft,
    state: &ClassPlay,
    ledger: &mut EncounterLedger,
) -> EngineResult<()> {
    sync_ledger_clock_from_seconds(ledger, state.scene.encounter.seconds)?;
    let self_actor = ActorId::new("self");

    if let Ok(features) = engine.class_feature_values(draft) {
        for feature in features {
            if let Some(capacity) = feature.daily_uses {
                let daily_key = format!("{}: {}", feature.class_id, feature.name);
                if let Ok(pool_id) = class_feature_daily_pool_id(&daily_key) {
                    sync_ledger_pool(
                        ledger,
                        &self_actor,
                        &pool_id,
                        DailyCounter::from_map(&state.scene.resources.daily, &daily_key, capacity),
                        PoolResetCadence::Daily,
                    );
                }
            }
        }
    }

    let guardian = engine.has_guardian_spirit(draft);
    let guardian_spent = state
        .scene
        .resources
        .daily
        .get("guardian_spirit_save")
        .copied()
        .unwrap_or(0);
    if guardian || guardian_spent > 0 {
        sync_ledger_pool(
            ledger,
            &self_actor,
            &PoolId::new(GUARDIAN_SPIRIT_SAVE_POOL_ID),
            DailyCounter {
                spent: guardian_spent,
                capacity: u32::from(guardian).max(guardian_spent),
            },
            PoolResetCadence::Daily,
        );
    }

    let wu_jen_level = draft.level_in_class("Wu Jen");
    let watchful_spent = state
        .scene
        .resources
        .daily
        .get("watchful_spirit_initiative")
        .copied()
        .unwrap_or(0);
    if wu_jen_level > 0 || watchful_spent > 0 {
        let cap = if wu_jen_level == 0 {
            watchful_spent
        } else if guardian {
            2
        } else {
            1
        };
        sync_ledger_pool(
            ledger,
            &self_actor,
            &PoolId::new(WATCHFUL_SPIRIT_INITIATIVE_POOL_ID),
            DailyCounter {
                spent: watchful_spent,
                capacity: cap.max(watchful_spent),
            },
            PoolResetCadence::Daily,
        );
    }

    let bardic_cap = engine.bardic_music_daily_limit(draft);
    let bardic_spent = state
        .scene
        .resources
        .daily
        .get("bardic_music")
        .copied()
        .unwrap_or(0);
    if bardic_cap > 0 || bardic_spent > 0 {
        sync_ledger_pool(
            ledger,
            &self_actor,
            &PoolId::new(BARDIC_MUSIC_DAILY_POOL_ID),
            DailyCounter {
                spent: bardic_spent,
                capacity: bardic_cap.max(bardic_spent),
            },
            PoolResetCadence::Daily,
        );
    }

    Ok(())
}

/// Spend `amount` uses from a class feature daily pool in Table 2 (`pools`), keeping
/// `state.scene.resources.daily[daily_key]` synchronized when provided.
pub fn spend_class_feature_daily_pool(
    ledger: &mut EncounterLedger,
    state: Option<&mut ClassPlay>,
    actor: &ActorId,
    daily_key: &str,
    capacity: u32,
    amount: u32,
) -> EngineResult<DailyCounter> {
    if amount == 0 {
        return Err(EngineError::invalid_input(
            "Daily feature spend amount must be positive",
        ));
    }
    let pool_id = class_feature_daily_pool_id(daily_key)?;
    let mirror_spent = state
        .as_ref()
        .and_then(|play| play.scene.resources.daily.get(daily_key).copied())
        .unwrap_or(0);
    let ledger_spent = ledger_pool_counter(ledger, actor, &pool_id, capacity).spent;
    sync_ledger_pool(
        ledger,
        actor,
        &pool_id,
        DailyCounter {
            spent: mirror_spent.max(ledger_spent),
            capacity,
        },
        PoolResetCadence::Daily,
    );
    let (_, after) = spend_ledger_pool(
        ledger,
        LedgerPoolSpendRequest {
            actor,
            pool_id: &pool_id,
            capacity,
            amount,
            cadence: PoolResetCadence::Daily,
            clamp_to_remaining: false,
        },
    )?;
    if let Some(play) = state {
        play.scene
            .resources
            .daily
            .insert(daily_key.to_string(), after.spent);
    }
    Ok(after)
}

/// Return `true` when `target` currently has an active 24-hour Frightful Presence
/// save-immunity lockout from `origin` in `EncounterLedger` Table 7.
pub fn is_frightful_presence_locked_out(
    ledger: &EncounterLedger,
    origin: &ActorId,
    target: &ActorId,
) -> bool {
    is_lockout_active(
        ledger,
        &LockoutKey::per_target(
            origin.clone(),
            FRIGHTFUL_PRESENCE_LOCKOUT_KIND,
            target.clone(),
        ),
    )
}

/// Add a non-destructive Table 8 fear suppression mask (e.g. *Remove Fear*, Aura of Courage)
/// suppressing `shaken`, `frightened`, and `panicked` without removing underlying conditions.
pub fn add_fear_suppression_mask(
    ledger: &mut EncounterLedger,
    target: &ActorId,
    mask_slug: &str,
    source: &str,
    duration_rounds: Option<u32>,
) -> EngineResult<String> {
    let trimmed = mask_slug.trim();
    if trimmed.is_empty() || source.trim().is_empty() {
        return Err(EngineError::invalid_input(
            "Fear suppression mask requires a non-empty identifier and source",
        ));
    }
    let mask_id = format!("{FEAR_SUPPRESSION_MASK_PREFIX}{}", normalize_slug(trimmed));
    ledger
        .add_suppression_mask(
            target.clone(),
            mask_id.clone(),
            fear_condition_set(),
            source.to_string(),
            duration_rounds,
        )
        .map_err(ledger_error_to_engine_error)?;
    Ok(mask_id)
}

/// Synchronize Frightful Presence 24h save immunities (Table 7), active fear conditions
/// (Table 8), and fear duration clocks (Table 3) from `ClassPlay` onto `EncounterLedger`
/// while preserving any active non-destructive suppression masks.
pub fn sync_fear_effects_to_ledger(
    state: &ClassPlay,
    ledger: &mut EncounterLedger,
) -> EngineResult<()> {
    sync_ledger_clock_from_seconds(ledger, state.scene.encounter.seconds)?;
    let now = ledger.clock.elapsed_seconds;

    for (origin, targets) in &state.scene.frightful_presence_save_immunity {
        for (target, &until) in targets {
            if until > now {
                let key = LockoutKey::per_target(
                    ActorId::new(origin.as_str()),
                    FRIGHTFUL_PRESENCE_LOCKOUT_KIND,
                    ActorId::new(target.as_str()),
                );
                record_lockout_seconds(
                    ledger,
                    key,
                    until - now,
                    format!("Frightful Presence 24h save immunity from {origin}"),
                )?;
            }
        }
    }

    for (target, &until) in &state.scene.encounter.fear_immunity {
        if until > now {
            let key =
                LockoutKey::self_only(ActorId::new(target.as_str()), FEAR_IMMUNITY_LOCKOUT_KIND);
            record_lockout_seconds(ledger, key, until - now, "24h fear save immunity")?;
        }
    }

    clear_prefixed_conditions(ledger, FEAR_CONDITION_PREFIX);
    clear_prefixed_clocks(ledger, FEAR_CLOCK_PREFIX)?;

    for (idx, cond) in state.scene.encounter.conditions.iter().enumerate() {
        if pcgen_engine_core::play_queries::fear::severity(&cond.name) == 0
            || cond.remaining_seconds == Some(0)
        {
            continue;
        }
        let actor = ActorId::new(cond.target.as_str());
        let slug = cond.name.to_ascii_lowercase();
        let rem_rounds = cond
            .remaining_seconds
            .map(|secs| seconds_to_rounds_ceil(u64::from(secs)));
        ledger
            .apply_condition(
                actor.clone(),
                format!("{FEAR_CONDITION_PREFIX}{idx}:{slug}"),
                ConditionId::new(slug.clone()),
                cond.source.clone(),
                rem_rounds,
            )
            .map_err(ledger_error_to_engine_error)?;
        ledger
            .start_clock(StartClockRequest {
                actor,
                clock_id: format!("{FEAR_CLOCK_PREFIX}{idx}:{slug}"),
                mechanism_id: MechanismId::new("items_and_features:fear"),
                display_name: format!("{} ({})", cond.name, cond.source),
                concurrency: None,
                max_duration_rounds: rem_rounds,
                linger_rounds: 0,
                on_cease_conditions: Vec::new(),
                evict_ids: Vec::new(),
            })
            .map_err(ledger_error_to_engine_error)?;
    }

    Ok(())
}

/// Return `true` when exposure `index` on `target` is still waiting for its 60-second
/// secondary poison save window in `EncounterLedger` Table 7.
pub fn is_poison_secondary_window_pending(
    ledger: &EncounterLedger,
    index: usize,
    target: &ActorId,
) -> bool {
    let key = LockoutKey::per_target(
        ActorId::new("world"),
        format!("{POISON_SECONDARY_WINDOW_LOCKOUT_KIND}:{index}"),
        target.clone(),
    );
    is_lockout_active(ledger, &key)
}

/// Synchronize poison exposures' 60-second secondary onset lockouts (Table 7),
/// *Neutralize Poison* non-destructive suppression masks & clocks (Table 8 + Table 3),
/// source-bound temporary poison conditions (Table 8 + Table 3), and HP buffers from
/// `ClassPlay` onto `EncounterLedger`.
pub fn sync_poison_effects_to_ledger(
    state: &ClassPlay,
    ledger: &mut EncounterLedger,
) -> EngineResult<()> {
    sync_ledger_clock_from_seconds(ledger, state.scene.encounter.seconds)?;
    let now = ledger.clock.elapsed_seconds;

    clear_prefixed_suppression_masks(ledger, POISON_NEUTRALIZE_MASK_PREFIX);
    clear_prefixed_clocks(ledger, POISON_NEUTRALIZE_CLOCK_PREFIX)?;
    for (idx, prot) in state
        .combat
        .tactics
        .neutralized_poison_protections
        .iter()
        .enumerate()
    {
        if prot.started <= now && now < prot.expires {
            let rem_rounds = seconds_to_rounds_ceil(prot.expires - now);
            let actor = ActorId::new(prot.target.as_str());
            ledger
                .add_suppression_mask(
                    actor.clone(),
                    format!("{POISON_NEUTRALIZE_MASK_PREFIX}{idx}"),
                    poison_suppressed_condition_set(),
                    prot.source.clone(),
                    Some(rem_rounds),
                )
                .map_err(ledger_error_to_engine_error)?;
            ledger
                .start_clock(StartClockRequest {
                    actor,
                    clock_id: format!("{POISON_NEUTRALIZE_CLOCK_PREFIX}{idx}"),
                    mechanism_id: MechanismId::new("items_and_features:neutralize_poison"),
                    display_name: format!("Neutralize Poison ({})", prot.source),
                    concurrency: None,
                    max_duration_rounds: Some(rem_rounds),
                    linger_rounds: 0,
                    on_cease_conditions: Vec::new(),
                    evict_ids: Vec::new(),
                })
                .map_err(ledger_error_to_engine_error)?;
        }
    }

    for (idx, exposure) in state.combat.tactics.poison_exposures.iter().enumerate() {
        let secondary_resolved = state
            .combat
            .tactics
            .poison_progress
            .get(&idx)
            .is_some_and(|progress| progress.secondary_resolved);
        let key = LockoutKey::per_target(
            ActorId::new("world"),
            format!("{POISON_SECONDARY_WINDOW_LOCKOUT_KIND}:{idx}"),
            ActorId::new(exposure.target.as_str()),
        );
        if secondary_resolved {
            ledger.cooldown_lockouts.remove(&key);
        } else {
            let due = exposure
                .seconds
                .saturating_add(POISON_SECONDARY_DELAY_SECONDS);
            if due > now {
                record_lockout_seconds(
                    ledger,
                    key,
                    due - now,
                    format!("Secondary poison onset wait ({})", exposure.poison.name),
                )?;
            } else {
                ledger.cooldown_lockouts.remove(&key);
            }
        }
    }

    clear_prefixed_conditions(ledger, POISON_CONDITION_PREFIX);
    clear_prefixed_clocks(ledger, POISON_CLOCK_PREFIX)?;
    for (idx, cond) in state.scene.encounter.conditions.iter().enumerate() {
        if !cond.source.starts_with("native-poison-exposure:") || cond.remaining_seconds == Some(0)
        {
            continue;
        }
        let actor = ActorId::new(cond.target.as_str());
        let slug = cond.name.to_ascii_lowercase();
        let rem_rounds = cond
            .remaining_seconds
            .map(|secs| seconds_to_rounds_ceil(u64::from(secs)));
        ledger
            .apply_condition(
                actor.clone(),
                format!("{POISON_CONDITION_PREFIX}{idx}:{slug}"),
                ConditionId::new(slug.clone()),
                cond.source.clone(),
                rem_rounds,
            )
            .map_err(ledger_error_to_engine_error)?;
        ledger
            .start_clock(StartClockRequest {
                actor,
                clock_id: format!("{POISON_CLOCK_PREFIX}{idx}:{slug}"),
                mechanism_id: MechanismId::new("items_and_features:poison_condition"),
                display_name: format!("Poison {} ({})", cond.name, cond.source),
                concurrency: None,
                max_duration_rounds: rem_rounds,
                linger_rounds: 0,
                on_cease_conditions: Vec::new(),
                evict_ids: Vec::new(),
            })
            .map_err(ledger_error_to_engine_error)?;
    }

    for target_id in state.scene.health.keys() {
        sync_ledger_hp_from_play(ledger, state, target_id);
    }

    Ok(())
}

/// Add a non-destructive Table 8 environmental suppression mask (e.g. *Endure Elements*,
/// cold/heat weather protection) on `target`.
pub fn add_environment_suppression_mask(
    ledger: &mut EncounterLedger,
    target: &ActorId,
    mask_slug: &str,
    suppressed_conditions: BTreeSet<ConditionId>,
    source: &str,
    duration_rounds: Option<u32>,
) -> EngineResult<String> {
    let trimmed = mask_slug.trim();
    if trimmed.is_empty() || source.trim().is_empty() || suppressed_conditions.is_empty() {
        return Err(EngineError::invalid_input(
            "Environment suppression mask requires an identifier, source, and at least one condition",
        ));
    }
    let mask_id = format!(
        "{ENVIRONMENT_SUPPRESSION_MASK_PREFIX}{}",
        normalize_slug(trimmed)
    );
    ledger
        .add_suppression_mask(
            target.clone(),
            mask_id.clone(),
            suppressed_conditions,
            source.to_string(),
            duration_rounds,
        )
        .map_err(ledger_error_to_engine_error)?;
    Ok(mask_id)
}

/// Synchronize armor-sleep fatigue/exhaustion (Table 8), active Draconic Adaptation
/// environmental clocks & *Endure Elements* suppression masks (Table 3 + Table 8),
/// active Feather Fall descents (Table 3), and encounter HP buffers from `ClassPlay`
/// onto `EncounterLedger`.
pub fn sync_environment_effects_to_ledger(
    state: &ClassPlay,
    ledger: &mut EncounterLedger,
) -> EngineResult<()> {
    sync_ledger_clock_from_seconds(ledger, state.scene.encounter.seconds)?;
    let now = ledger.clock.elapsed_seconds;

    clear_prefixed_conditions(ledger, ENVIRONMENT_ARMOR_FATIGUE_PREFIX);
    for (idx, cond) in state.scene.encounter.conditions.iter().enumerate() {
        if cond.source != "Sleep in armor" || cond.remaining_seconds == Some(0) {
            continue;
        }
        let slug = cond.name.to_ascii_lowercase();
        ledger
            .apply_condition(
                ActorId::new(cond.target.as_str()),
                format!("{ENVIRONMENT_ARMOR_FATIGUE_PREFIX}{idx}:{slug}"),
                ConditionId::new(slug),
                cond.source.clone(),
                None,
            )
            .map_err(ledger_error_to_engine_error)?;
    }

    clear_prefixed_clocks(ledger, ENVIRONMENT_ADAPTATION_CLOCK_PREFIX)?;
    clear_prefixed_suppression_masks(ledger, "environment:suppress:endure_elements:");
    for (key, effect) in &state.draconic.draconic_adaptation_effects {
        if effect.expires > now && !effect.sharing_rescinded {
            let rem_rounds = seconds_to_rounds_ceil(effect.expires - now);
            let actor = ActorId::new(effect.target.as_str());
            ledger
                .start_clock(StartClockRequest {
                    actor: actor.clone(),
                    clock_id: format!("{ENVIRONMENT_ADAPTATION_CLOCK_PREFIX}{key}"),
                    mechanism_id: MechanismId::new("items_and_features:draconic_adaptation"),
                    display_name: format!("Draconic Adaptation ({:?})", effect.adaptation),
                    concurrency: None,
                    max_duration_rounds: Some(rem_rounds),
                    linger_rounds: 0,
                    on_cease_conditions: Vec::new(),
                    evict_ids: Vec::new(),
                })
                .map_err(ledger_error_to_engine_error)?;
            if effect.adaptation == DraconicAdaptation::EndureElements {
                ledger
                    .add_suppression_mask(
                        actor,
                        format!("environment:suppress:endure_elements:{key}"),
                        BTreeSet::from([
                            ConditionId::new("ambient_heat"),
                            ConditionId::new("ambient_cold"),
                        ]),
                        format!("Draconic Endure Elements ({key})"),
                        Some(rem_rounds),
                    )
                    .map_err(ledger_error_to_engine_error)?;
            }
        }
    }

    clear_prefixed_clocks(ledger, ENVIRONMENT_FEATHER_DESCENT_CLOCK_PREFIX)?;
    for (idx, descent) in state.draconic.draconic_feather_descents.iter().enumerate() {
        if descent.ended.is_none() {
            let rem_rounds = descent.remaining_feet.div_ceil(60).max(1);
            ledger
                .start_clock(StartClockRequest {
                    actor: ActorId::new("self"),
                    clock_id: format!("{ENVIRONMENT_FEATHER_DESCENT_CLOCK_PREFIX}{idx}"),
                    mechanism_id: MechanismId::new("items_and_features:feather_fall_descent"),
                    display_name: format!("Feather Fall Descent ({})", descent.casting),
                    concurrency: None,
                    max_duration_rounds: Some(rem_rounds),
                    linger_rounds: 0,
                    on_cease_conditions: Vec::new(),
                    evict_ids: Vec::new(),
                })
                .map_err(ledger_error_to_engine_error)?;
        }
    }

    for target_id in state.scene.health.keys() {
        sync_ledger_hp_from_play(ledger, state, target_id);
    }

    Ok(())
}

/// Synchronize all `items_and_features` resource pools, item charges, fear lockouts/clocks,
/// poison suppression/conditions, and environmental effects onto `EncounterLedger`.
pub fn sync_items_and_features_to_ledger(
    engine: &Engine,
    draft: &CharacterDraft,
    state: &ClassPlay,
    ledger: &mut EncounterLedger,
) -> EngineResult<()> {
    let edition = engine.staff_edition_rule(draft);
    sync_item_charges_to_ledger(state, edition, ledger)?;
    sync_class_feature_daily_pools_to_ledger(engine, draft, state, ledger)?;
    sync_fear_effects_to_ledger(state, ledger)?;
    sync_poison_effects_to_ledger(state, ledger)?;
    sync_environment_effects_to_ledger(state, ledger)?;
    Ok(())
}

/// Return `true` when sustained clock `clock_id` is active on `actor` in `EncounterLedger`.
pub fn is_item_feature_clock_active(
    ledger: &EncounterLedger,
    actor: &ActorId,
    clock_id: &str,
) -> bool {
    is_sustained_clock_active(ledger, actor, clock_id)
}

/// Paired `ClassPlay` + canonical `EncounterLedger` result for `items_and_features` flows.
#[derive(Debug)]
pub struct ItemsFeaturesLedgerOutcome {
    pub play: PlayResult,
    pub ledger: EncounterLedger,
}

/// Paired PF1 staff recharge result + synchronized `ClassPlay`, `EncounterLedger`, and Table 2 pool.
#[derive(Debug)]
pub struct StaffRechargeLedgerOutcome {
    pub resolution: StaffRechargeResolution,
    pub state: ClassPlay,
    pub ledger: EncounterLedger,
    pub pool_after: DailyCounter,
}

/// Paired spell-trigger item activation result + synchronized `ClassPlay`, `EncounterLedger`,
/// and Table 2 charge pool.
#[derive(Debug)]
pub struct TriggerItemActivationLedgerOutcome {
    pub preview: ItemCastResolution,
    pub play: PlayResult,
    pub ledger: EncounterLedger,
    pub pool_after: DailyCounter,
}

/// Request parameters for ledger-backed Wu Jen Watchful Spirit initiative rerolls.
#[derive(Debug, Clone, Copy)]
pub struct WatchfulSpiritLedgerRequest<'a> {
    pub event: &'a str,
    pub source: &'a str,
    pub original: u32,
    pub reroll: u32,
    pub immediate_before_order_known: bool,
}

/// Request parameters for ledger-backed source-bound temporary poison conditions.
#[derive(Debug, Clone, Copy)]
pub struct PoisonConditionLedgerRequest<'a> {
    pub index: usize,
    pub name: &'a str,
    pub seconds: u32,
    pub source: &'a str,
    pub actual_effect: bool,
}

/// Request parameters for ledger-backed native poison initial/secondary stage saves.
#[derive(Debug, Clone, Copy)]
pub struct PoisonStageLedgerRequest<'a> {
    pub index: usize,
    pub secondary: bool,
    pub roll: Option<u32>,
    pub dice: &'a [u32],
    pub other_bonus: i32,
}

/// Request parameters for ledger-backed accidental hard-surface falling resolution.
#[derive(Debug, Clone, Copy)]
pub struct AccidentalFallLedgerRequest<'a> {
    pub feet: u32,
    pub wall_within_reach: bool,
    pub dice: &'a [u32],
    pub massive_roll: Option<u32>,
}

impl Engine {
    /// Project all `items_and_features` item charges, daily feature pools, fear states,
    /// poison effects, and environmental states from `draft` onto `draft.encounter_ledger`.
    pub fn sync_items_and_features_encounter_ledger(
        &self,
        draft: &CharacterDraft,
    ) -> EngineResult<EncounterLedger> {
        let mut ledger = draft.encounter_ledger.clone();
        sync_items_and_features_to_ledger(self, draft, &draft.class_play, &mut ledger)?;
        Ok(ledger)
    }

    /// Project class feature daily pools from `draft` onto `draft.encounter_ledger`.
    pub fn sync_class_feature_pools_encounter_ledger(
        &self,
        draft: &CharacterDraft,
    ) -> EngineResult<EncounterLedger> {
        let mut ledger = draft.encounter_ledger.clone();
        sync_class_feature_daily_pools_to_ledger(self, draft, &draft.class_play, &mut ledger)?;
        Ok(ledger)
    }

    /// Recharge a PF1 magic staff (+1 charge), enforcing Table 7 dual daily lockouts and
    /// updating the staff's Table 2 charge pool and `ClassPlay.scene.resources.trigger_items` mirror.
    pub fn recharge_staff_with_ledger(
        &self,
        draft: &CharacterDraft,
        ledger: &EncounterLedger,
        req: &StaffRechargeRequest,
    ) -> EngineResult<StaffRechargeLedgerOutcome> {
        let mut next_ledger = ledger.clone();
        let target_seconds = draft
            .class_play
            .scene
            .encounter
            .seconds
            .max(next_ledger.clock.elapsed_seconds);
        sync_ledger_clock_from_seconds(&mut next_ledger, target_seconds)?;

        let resolution = self.recharge_staff(draft, &mut next_ledger, req)?;
        let mut state = draft.class_play.clone();
        let edition = self.staff_edition_rule(draft);
        let pool_after = credit_staff_recharge_in_ledger(
            &mut next_ledger,
            Some(&mut state),
            &req.actor,
            &req.staff_id,
            &resolution.updated_staff,
            edition,
        )?;
        Ok(StaffRechargeLedgerOutcome {
            resolution,
            state,
            ledger: next_ledger,
            pool_after,
        })
    }

    /// Activate a registered spell-trigger item (`wand` / `staff`), debiting Table 2 charges
    /// alongside `ClassPlay.scene.resources.trigger_items` and recording the cast spell effect.
    pub fn activate_trigger_item_with_ledger(
        &self,
        draft: &CharacterDraft,
        ledger: &EncounterLedger,
        item_id: &str,
        power_id: &str,
        metamagic: &[SpellRule],
    ) -> EngineResult<TriggerItemActivationLedgerOutcome> {
        let item = draft
            .class_play
            .scene
            .resources
            .trigger_items
            .get(item_id)
            .ok_or_else(|| EngineError::invalid_input("Unknown spell-trigger item"))?;
        let power = item
            .powers
            .get(power_id)
            .ok_or_else(|| EngineError::invalid_input("Unknown item power"))?;

        let self_actor = ActorId::new("self");
        let pool_id = item_charge_pool_id(item_id)?;
        let mut effective_item = item.clone();
        if let Some(pool) = ledger.pools.get(&PoolKey::new(self_actor.clone(), pool_id)) {
            effective_item.charges = effective_item.charges.min(pool.remaining());
        }

        let preview = self.item_cast_preview(draft, &effective_item, power_id, metamagic)?;
        let mut state = draft.class_play.clone();
        let mut next_ledger = ledger.clone();
        sync_ledger_clock_from_seconds(&mut next_ledger, state.scene.encounter.seconds)?;
        let edition = self.staff_edition_rule(draft);
        let pool_after = spend_item_charges_in_ledger(
            &mut next_ledger,
            Some(&mut state),
            &self_actor,
            item_id,
            preview.charges_spent,
            edition,
        )?;

        let effect = self.record_spell_effect(
            draft,
            &mut state,
            crate::spell_defenses::recording::SpellEffectRecord {
                spell: &power.spell,
                cl: preview.caster_level,
                dc: preview.save_dc,
                damage: preview.damage.as_ref(),
                use_feats: item.kind == TriggerKind::Staff,
                metamagic,
            },
        )?;
        let mut facts = preview.facts.clone();
        facts.push(format!(
            "Recorded casting {effect}; resolve each target's defenses once"
        ));
        let play = crate::primitives::sla::finish_checked(state, true, facts)?;
        Ok(TriggerItemActivationLedgerOutcome {
            preview,
            play,
            ledger: next_ledger,
            pool_after,
        })
    }

    /// Resolve a class feature activation while keeping Table 2 daily pools and encounter
    /// conditions/clocks synchronized in `EncounterLedger`.
    pub fn resolve_class_feature_with_ledger(
        &self,
        draft: &CharacterDraft,
        ledger: &EncounterLedger,
        request: &FeatureRequest,
    ) -> EngineResult<ItemsFeaturesLedgerOutcome> {
        let mut merged_draft = draft.clone();
        let self_actor = ActorId::new("self");
        let daily_key = format!("{}: {}", request.class_id, request.feature);
        if let Ok(pool_id) = class_feature_daily_pool_id(&daily_key) {
            let ledger_spent = ledger_pool_counter(ledger, &self_actor, &pool_id, 0).spent;
            if ledger_spent > 0 {
                let entry = merged_draft
                    .class_play
                    .scene
                    .resources
                    .daily
                    .entry(daily_key)
                    .or_default();
                *entry = (*entry).max(ledger_spent);
            }
        }
        let play = self.resolve_class_feature(&merged_draft, request)?;
        let mut next_ledger = ledger.clone();
        sync_items_and_features_to_ledger(self, draft, &play.state, &mut next_ledger)?;
        Ok(ItemsFeaturesLedgerOutcome {
            play,
            ledger: next_ledger,
        })
    }

    /// Reroll Wu Jen Watchful Spirit initiative while enforcing and debiting its Table 2
    /// daily pool alongside `ClassPlay`.
    pub fn reroll_watchful_spirit_initiative_with_ledger(
        &self,
        draft: &CharacterDraft,
        ledger: &EncounterLedger,
        req: WatchfulSpiritLedgerRequest<'_>,
    ) -> EngineResult<ItemsFeaturesLedgerOutcome> {
        let mut merged_draft = draft.clone();
        let self_actor = ActorId::new("self");
        let ledger_spent = ledger_pool_counter(
            ledger,
            &self_actor,
            &PoolId::new(WATCHFUL_SPIRIT_INITIATIVE_POOL_ID),
            0,
        )
        .spent;
        if ledger_spent > 0 {
            let entry = merged_draft
                .class_play
                .scene
                .resources
                .daily
                .entry("watchful_spirit_initiative".to_string())
                .or_default();
            *entry = (*entry).max(ledger_spent);
        }
        let play = self.reroll_watchful_spirit_initiative(
            &merged_draft,
            req.event,
            req.source,
            req.original,
            req.reroll,
            req.immediate_before_order_known,
        )?;
        let mut next_ledger = ledger.clone();
        sync_class_feature_daily_pools_to_ledger(self, draft, &play.state, &mut next_ledger)?;
        Ok(ItemsFeaturesLedgerOutcome {
            play,
            ledger: next_ledger,
        })
    }

    /// Resolve external Frightful Presence while synchronizing 24h Table 7 save immunities,
    /// Table 8 fear conditions, and Table 3 fear duration clocks onto `EncounterLedger`.
    pub fn resolve_external_frightful_presence_with_ledger(
        &self,
        draft: &CharacterDraft,
        ledger: &EncounterLedger,
        request: &FrightfulPresenceRequest,
    ) -> EngineResult<ItemsFeaturesLedgerOutcome> {
        let mut merged_draft = draft.clone();
        let origin = ActorId::new(request.origin.as_str());
        let target = ActorId::new(request.target.as_str());
        if let Some(lockout) = ledger.active_lockout(&LockoutKey::per_target(
            origin,
            FRIGHTFUL_PRESENCE_LOCKOUT_KIND,
            target,
        )) {
            merged_draft
                .class_play
                .scene
                .frightful_presence_save_immunity
                .entry(request.origin.clone())
                .or_default()
                .entry(request.target.clone())
                .and_modify(|until| *until = (*until).max(lockout.expires_seconds))
                .or_insert(lockout.expires_seconds);
        }
        let play = self.resolve_external_frightful_presence(&merged_draft, request)?;
        let mut next_ledger = ledger.clone();
        sync_fear_effects_to_ledger(&play.state, &mut next_ledger)?;
        Ok(ItemsFeaturesLedgerOutcome {
            play,
            ledger: next_ledger,
        })
    }

    /// Record a source-bound temporary poison condition while synchronizing Table 8 conditions,
    /// Table 3 sustained clocks, and Table 7 secondary onset windows onto `EncounterLedger`.
    pub fn record_poison_temporary_condition_with_ledger(
        &self,
        draft: &CharacterDraft,
        ledger: &EncounterLedger,
        req: PoisonConditionLedgerRequest<'_>,
    ) -> EngineResult<ItemsFeaturesLedgerOutcome> {
        let play = self.record_poison_temporary_condition(
            draft,
            req.index,
            req.name,
            req.seconds,
            req.source,
            req.actual_effect,
        )?;
        let mut next_ledger = ledger.clone();
        sync_poison_effects_to_ledger(&play.state, &mut next_ledger)?;
        Ok(ItemsFeaturesLedgerOutcome {
            play,
            ledger: next_ledger,
        })
    }

    /// Resolve a native poison initial or secondary ability stage while keeping Table 7 onset
    /// lockouts, Table 8 poison conditions/suppression masks/HP, and Table 3 clocks synchronized.
    pub fn resolve_poison_ability_stage_with_ledger(
        &self,
        draft: &CharacterDraft,
        ledger: &EncounterLedger,
        req: PoisonStageLedgerRequest<'_>,
    ) -> EngineResult<ItemsFeaturesLedgerOutcome> {
        let play = self.resolve_poison_ability_stage(
            draft,
            req.index,
            req.secondary,
            req.roll,
            req.dice,
            req.other_bonus,
        )?;
        let mut next_ledger = ledger.clone();
        sync_poison_effects_to_ledger(&play.state, &mut next_ledger)?;
        sync_class_feature_daily_pools_to_ledger(self, draft, &play.state, &mut next_ledger)?;
        Ok(ItemsFeaturesLedgerOutcome {
            play,
            ledger: next_ledger,
        })
    }

    /// Resolve sleeping in current armor while projecting `"Sleep in armor"` fatigue/exhaustion
    /// into `EncounterLedger` Table 8.
    pub fn resolve_sleep_in_current_armor_with_ledger(
        &self,
        draft: &CharacterDraft,
        ledger: &EncounterLedger,
    ) -> EngineResult<ItemsFeaturesLedgerOutcome> {
        let play = self.resolve_sleep_in_current_armor(draft)?;
        let mut next_ledger = ledger.clone();
        sync_environment_effects_to_ledger(&play.state, &mut next_ledger)?;
        Ok(ItemsFeaturesLedgerOutcome {
            play,
            ledger: next_ledger,
        })
    }

    /// Recover armor-sleep fatigue/exhaustion through complete rest while updating Table 8
    /// conditions in `EncounterLedger`.
    pub fn recover_armor_sleep_fatigue_with_ledger(
        &self,
        draft: &CharacterDraft,
        ledger: &EncounterLedger,
        complete_rest_seconds: u32,
    ) -> EngineResult<ItemsFeaturesLedgerOutcome> {
        let play = self.recover_armor_sleep_fatigue(draft, complete_rest_seconds)?;
        let mut next_ledger = ledger.clone();
        sync_environment_effects_to_ledger(&play.state, &mut next_ledger)?;
        Ok(ItemsFeaturesLedgerOutcome {
            play,
            ledger: next_ledger,
        })
    }

    /// Resolve an accidental hard-surface fall while synchronizing Feather Fall descent clocks
    /// and resulting HP onto `EncounterLedger`.
    pub fn resolve_accidental_hard_surface_fall_with_ledger(
        &self,
        draft: &CharacterDraft,
        ledger: &EncounterLedger,
        req: AccidentalFallLedgerRequest<'_>,
    ) -> EngineResult<ItemsFeaturesLedgerOutcome> {
        let play = self.resolve_accidental_hard_surface_fall(
            draft,
            req.feet,
            req.wall_within_reach,
            req.dice,
            req.massive_roll,
        )?;
        let mut next_ledger = ledger.clone();
        sync_environment_effects_to_ledger(&play.state, &mut next_ledger)?;
        Ok(ItemsFeaturesLedgerOutcome {
            play,
            ledger: next_ledger,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::primitives::timed::advance_ledger_rounds;
    use pcgen_core::{
        advancement::{AdvancementFrame, AdvancementLane},
        class_play::{
            EncounterCondition, HitPoints, SceneActor, TargetBody, TargetPath, TriggerPower,
        },
        dragon_aura::{DraconicAdaptationEffect, DraconicFeatherDescent},
        magic_track::SlotPoolKind,
        rule_lens::HorizonLens,
        tactics::{NeutralizedPoisonProtection, PoisonExposure, WeaponPoison, WeaponPoisonKind},
        CastingType, ClassDefinition, CompiledRulePack, DraftSpell, RaceDefinition,
        SpellDefinition, SpellPowerType,
    };
    use std::collections::BTreeMap;

    fn sample_pf1_staff_engine_and_draft() -> (Engine, CharacterDraft, TriggerItem) {
        let mut pack = CompiledRulePack::default();
        pack.races
            .insert("Human".to_string(), RaceDefinition::new("Human", "Human"));

        let mut wizard = ClassDefinition::new("Wizard", "Wizard");
        wizard.casting_type = CastingType::Prepared;
        wizard.spell_power = SpellPowerType::Arcane;
        wizard.spellcasting_ability = Some("INT".to_string());
        wizard.spell_slots.insert(7, vec![4, 4, 3, 2, 1]);
        pack.classes.insert("Wizard".to_string(), wizard);

        let mut burning = SpellDefinition::new("burning_hands", "Burning Hands");
        burning.school = "Evocation".to_string();
        burning.class_levels.insert("Wizard".to_string(), 1);
        pack.spells.insert("burning_hands".to_string(), burning);

        let mut fireball = SpellDefinition::new("fireball", "Fireball");
        fireball.school = "Evocation".to_string();
        fireball.class_levels.insert("Wizard".to_string(), 3);
        pack.spells.insert("fireball".to_string(), fireball);

        let staff = TriggerItem {
            kind: TriggerKind::Staff,
            caster_level: 8,
            charges: 8,
            casting_track: "Wizard".to_string(),
            powers: BTreeMap::from([
                (
                    "Burning Hands".to_string(),
                    TriggerPower {
                        spell: "Burning Hands".to_string(),
                        spell_list: "Wizard".to_string(),
                        base_charges: 1,
                        heightened_level: None,
                    },
                ),
                (
                    "Fireball".to_string(),
                    TriggerPower {
                        spell: "Fireball".to_string(),
                        spell_list: "Wizard".to_string(),
                        base_charges: 2,
                        heightened_level: None,
                    },
                ),
            ]),
        };

        let mut draft = CharacterDraft {
            race_id: "Human".to_string(),
            horizon_lens: Some(HorizonLens::pf1_core()),
            ..Default::default()
        };
        draft.stats.insert("INT".to_string(), 18);
        for lvl in 1..=7 {
            draft.advancement.push(AdvancementFrame::new(
                lvl,
                vec![AdvancementLane::primary("Wizard", lvl, 4, 0)],
            ));
        }
        draft.spells.push(DraftSpell {
            name: "Burning Hands".to_string(),
            level: 1,
            class_id: Some("Wizard".to_string()),
            times_memorized: 1,
            book: None,
        });
        draft
            .class_play
            .scene
            .resources
            .trigger_items
            .insert("staff_fire".to_string(), staff.clone());

        (Engine::new(pack), draft, staff)
    }

    #[test]
    fn item_charge_pools_cadences_and_pf1_staff_recharge_converge_on_ledger() {
        let (engine, mut draft, staff) = sample_pf1_staff_engine_and_draft();
        let wand = TriggerItem {
            kind: TriggerKind::Wand,
            caster_level: 3,
            charges: 20,
            casting_track: "Wizard".to_string(),
            powers: BTreeMap::from([(
                "Burning Hands".to_string(),
                TriggerPower {
                    spell: "Burning Hands".to_string(),
                    spell_list: "Wizard".to_string(),
                    base_charges: 1,
                    heightened_level: None,
                },
            )]),
        };
        draft
            .class_play
            .scene
            .resources
            .trigger_items
            .insert("wand_flame".to_string(), wand);

        let mut ledger = EncounterLedger::new();
        let actor = ActorId::new("self");
        if let Err(err) = sync_item_charges_to_ledger(
            &draft.class_play,
            StaffEditionRule::Pf1TenChargesRechargeable,
            &mut ledger,
        ) {
            panic!("sync_item_charges_to_ledger failed: {err}");
        }

        let staff_pool = match item_charge_pool_id("staff_fire") {
            Ok(id) => id,
            Err(err) => panic!("staff pool id failed: {err}"),
        };
        let wand_pool = match item_charge_pool_id("wand_flame") {
            Ok(id) => id,
            Err(err) => panic!("wand pool id failed: {err}"),
        };
        assert_eq!(
            ledger_pool_counter(&ledger, &actor, &staff_pool, 0).remaining(),
            8
        );
        assert_eq!(
            ledger_pool_counter(&ledger, &actor, &wand_pool, 0).remaining(),
            20
        );

        let spent = match spend_item_charges_in_ledger(
            &mut ledger,
            Some(&mut draft.class_play),
            &actor,
            "staff_fire",
            2,
            StaffEditionRule::Pf1TenChargesRechargeable,
        ) {
            Ok(counter) => counter,
            Err(err) => panic!("spend_item_charges_in_ledger failed: {err}"),
        };
        assert_eq!(spent.remaining(), 6);
        assert_eq!(
            draft
                .class_play
                .scene
                .resources
                .trigger_items
                .get("staff_fire")
                .map(|item| item.charges),
            Some(6)
        );

        let mut staff_after_spend = staff;
        staff_after_spend.charges = 6;
        let recharge_req = StaffRechargeRequest {
            actor: actor.clone(),
            staff_id: "staff_fire".to_string(),
            staff: staff_after_spend,
            sacrificed_slot_level: 3,
            sacrificed_slot_pool: SlotPoolKind::General,
        };
        let recharged = match engine.recharge_staff_with_ledger(&draft, &ledger, &recharge_req) {
            Ok(out) => out,
            Err(err) => panic!("recharge_staff_with_ledger failed: {err}"),
        };
        assert_eq!(recharged.resolution.new_charges, 7);
        assert_eq!(recharged.pool_after.remaining(), 7);
        assert_eq!(
            recharged
                .state
                .scene
                .resources
                .trigger_items
                .get("staff_fire")
                .map(|item| item.charges),
            Some(7)
        );

        let mut cadence_ledger = recharged.ledger;
        let rod_after = match spend_rod_daily_charge_in_ledger(
            &mut cadence_ledger,
            Some(&mut draft.class_play),
            &actor,
            "rod_wonder",
            3,
            2,
        ) {
            Ok(c) => c,
            Err(err) => panic!("rod spend failed: {err}"),
        };
        assert_eq!(rod_after.remaining(), 1);
        let enc_after = match spend_encounter_item_charge_in_ledger(
            &mut cadence_ledger,
            Some(&mut draft.class_play),
            &actor,
            "anklet_translocation",
            2,
            2,
        ) {
            Ok(c) => c,
            Err(err) => panic!("encounter item spend failed: {err}"),
        };
        assert_eq!(enc_after.remaining(), 0);

        let rod_pool = match rod_daily_pool_id("rod_wonder") {
            Ok(id) => id,
            Err(err) => panic!("rod pool id failed: {err}"),
        };
        let enc_pool = match encounter_item_pool_id("anklet_translocation") {
            Ok(id) => id,
            Err(err) => panic!("encounter pool id failed: {err}"),
        };

        cadence_ledger.reset_cadence(PoolResetCadence::Encounter);
        assert_eq!(
            ledger_pool_counter(&cadence_ledger, &actor, &enc_pool, 0).remaining(),
            2
        );
        assert_eq!(
            ledger_pool_counter(&cadence_ledger, &actor, &rod_pool, 0).remaining(),
            1
        );
        assert_eq!(
            ledger_pool_counter(&cadence_ledger, &actor, &staff_pool, 0).remaining(),
            7
        );

        cadence_ledger.reset_cadence(PoolResetCadence::Daily);
        assert_eq!(
            ledger_pool_counter(&cadence_ledger, &actor, &rod_pool, 0).remaining(),
            3
        );
        assert_eq!(
            ledger_pool_counter(&cadence_ledger, &actor, &staff_pool, 0).remaining(),
            7
        );
    }

    #[test]
    fn daily_feature_pools_spend_and_sync_with_class_play_mirrors() {
        let mut ledger = EncounterLedger::new();
        let mut play = ClassPlay::default();
        let actor = ActorId::new("self");

        let first = match spend_class_feature_daily_pool(
            &mut ledger,
            Some(&mut play),
            &actor,
            "Barbarian: Rage",
            2,
            1,
        ) {
            Ok(c) => c,
            Err(err) => panic!("first daily feature spend failed: {err}"),
        };
        assert_eq!(first.spent, 1);
        assert_eq!(first.remaining(), 1);
        assert_eq!(play.scene.resources.daily.get("Barbarian: Rage"), Some(&1));

        let overspend = spend_class_feature_daily_pool(
            &mut ledger,
            Some(&mut play),
            &actor,
            "Barbarian: Rage",
            2,
            2,
        );
        assert!(matches!(overspend, Err(EngineError::RuleFailure(_))));

        let mut pack = CompiledRulePack::default();
        pack.races
            .insert("Human".to_string(), RaceDefinition::new("Human", "Human"));
        let mut wu_jen = ClassDefinition::new("Wu Jen", "Wu Jen");
        wu_jen.hit_die = "d4".to_string();
        wu_jen.attack_progression = pcgen_core::AttackProgression::Half;
        wu_jen.base_attack_formula = Some("0".to_string());
        wu_jen.fortitude = pcgen_core::SaveProgression::Poor;
        wu_jen.fortitude_formula = Some("0".to_string());
        wu_jen.reflex = pcgen_core::SaveProgression::Poor;
        wu_jen.reflex_formula = Some("0".to_string());
        wu_jen.will = pcgen_core::SaveProgression::Good;
        wu_jen.will_formula = Some("2".to_string());
        pack.classes.insert("Wu Jen".to_string(), wu_jen);
        let engine = Engine::new(pack);

        let mut draft = CharacterDraft {
            race_id: "Human".to_string(),
            ..Default::default()
        };
        for stat in ["STR", "DEX", "CON", "INT", "WIS", "CHA"] {
            draft.stats.insert(stat.to_string(), 14);
        }
        draft.advancement.push(AdvancementFrame::new(
            1,
            vec![AdvancementLane::primary("Wu Jen", 1, 4, 0)],
        ));

        let rerolled = match engine.reroll_watchful_spirit_initiative_with_ledger(
            &draft,
            &EncounterLedger::new(),
            WatchfulSpiritLedgerRequest {
                event: "ambush_round_1",
                source: "GM ambush check",
                original: 4,
                reroll: 17,
                immediate_before_order_known: true,
            },
        ) {
            Ok(out) => out,
            Err(err) => panic!("watchful spirit reroll failed: {err}"),
        };
        let ws_pool = PoolId::new(WATCHFUL_SPIRIT_INITIATIVE_POOL_ID);
        assert_eq!(
            ledger_pool_counter(&rerolled.ledger, &actor, &ws_pool, 0).spent,
            1
        );
        assert_eq!(
            ledger_pool_counter(&rerolled.ledger, &actor, &ws_pool, 0).remaining(),
            0
        );

        let second_same_day = engine.reroll_watchful_spirit_initiative_with_ledger(
            &draft,
            &rerolled.ledger,
            WatchfulSpiritLedgerRequest {
                event: "ambush_round_2",
                source: "Second combat",
                original: 5,
                reroll: 16,
                immediate_before_order_known: true,
            },
        );
        assert!(matches!(second_same_day, Err(EngineError::RuleFailure(_))));
    }

    #[test]
    fn fear_lockouts_clocks_and_non_destructive_suppression_reemerge() {
        let mut play = ClassPlay::default();
        play.scene.encounter.seconds = 12;
        play.scene
            .frightful_presence_save_immunity
            .entry("red_dragon".to_string())
            .or_default()
            .insert("ally".to_string(), 12 + 86_400);
        play.scene.encounter.conditions.push(EncounterCondition {
            aura_radius_feet: None,
            source: "Frightful Presence (red_dragon)".to_string(),
            target: "self".to_string(),
            name: "frightened".to_string(),
            remaining_seconds: Some(30),
        });

        let mut ledger = EncounterLedger::new();
        if let Err(err) = sync_fear_effects_to_ledger(&play, &mut ledger) {
            panic!("sync_fear_effects_to_ledger failed: {err}");
        }
        let self_actor = ActorId::new("self");
        let frightened = ConditionId::new("frightened");
        assert!(is_frightful_presence_locked_out(
            &ledger,
            &ActorId::new("red_dragon"),
            &ActorId::new("ally")
        ));
        assert!(ledger.has_effective_condition(&self_actor, &frightened));
        assert!(is_item_feature_clock_active(
            &ledger,
            &self_actor,
            "fear:effect:0:frightened"
        ));

        if let Err(err) = add_fear_suppression_mask(
            &mut ledger,
            &self_actor,
            "remove_fear",
            "Remove Fear",
            Some(2),
        ) {
            panic!("add_fear_suppression_mask failed: {err}");
        }
        assert!(ledger.is_condition_suppressed(&self_actor, &frightened));
        assert!(!ledger.has_effective_condition(&self_actor, &frightened));

        if let Err(err) = advance_ledger_rounds(&mut ledger, 2) {
            panic!("advance_ledger_rounds failed: {err}");
        }
        assert!(!ledger.is_condition_suppressed(&self_actor, &frightened));
        assert!(ledger.has_effective_condition(&self_actor, &frightened));
    }

    #[test]
    fn poison_neutralize_suppression_secondary_lockout_and_temp_conditions_sync() {
        let mut play = ClassPlay::default();
        play.scene.encounter.seconds = 12;
        play.combat.tactics.poison_exposures.push(PoisonExposure {
            origin: pcgen_core::necromancy::AfflictionOrigin::Unknown,
            origin_source: String::new(),
            poison: WeaponPoison {
                dose_id: "dose-1".to_string(),
                name: "Blue Whinnis".to_string(),
                source: "Trap dart".to_string(),
                kind: WeaponPoisonKind::Injury,
            },
            target: "self".to_string(),
            seconds: 12,
            circumstance: "Dart trap".to_string(),
        });
        play.combat
            .tactics
            .neutralized_poison_protections
            .push(NeutralizedPoisonProtection {
                target: "self".to_string(),
                source: "Neutralize Poison".to_string(),
                started: 0,
                expires: 120,
            });
        play.scene.encounter.conditions.push(EncounterCondition {
            aura_radius_feet: None,
            source: "native-poison-exposure:0:dose-1:initial".to_string(),
            target: "self".to_string(),
            name: "nauseated".to_string(),
            remaining_seconds: Some(36),
        });
        play.scene.health.insert(
            "self".to_string(),
            HitPoints {
                maximum: 32,
                current: 24,
                temporary: 0,
                stable: true,
            },
        );

        let mut ledger = EncounterLedger::new();
        if let Err(err) = sync_poison_effects_to_ledger(&play, &mut ledger) {
            panic!("sync_poison_effects_to_ledger failed: {err}");
        }
        let self_actor = ActorId::new("self");
        let nauseated = ConditionId::new("nauseated");
        assert!(is_poison_secondary_window_pending(&ledger, 0, &self_actor));
        assert!(ledger.is_condition_suppressed(&self_actor, &nauseated));
        assert!(!ledger.has_effective_condition(&self_actor, &nauseated));
        assert!(is_item_feature_clock_active(
            &ledger,
            &self_actor,
            "poison:neutralize_clock:0"
        ));
        assert_eq!(
            ledger
                .conditions
                .get(&self_actor)
                .map(|c| (c.current_hp, c.max_hp)),
            Some((24, 32))
        );
    }

    #[test]
    fn environment_armor_sleep_recovery_and_endure_elements_sync() {
        let mut draft = CharacterDraft::default();
        draft.class_play.scene.actors.insert(
            "self".to_string(),
            SceneActor {
                body: TargetBody::Living,
                creature_type: "humanoid".to_string(),
                dead: false,
                allied: true,
                willing: true,
                unconscious: false,
                x: 0,
                y: 0,
                space: 5,
                touch_reach_feet: 5,
                path: TargetPath::Clear,
            },
        );
        draft
            .class_play
            .scene
            .encounter
            .conditions
            .push(EncounterCondition {
                aura_radius_feet: None,
                source: "Sleep in armor".to_string(),
                target: "self".to_string(),
                name: "fatigued".to_string(),
                remaining_seconds: None,
            });
        draft
            .class_play
            .draconic
            .draconic_adaptation_effects
            .insert(
                "endure-1".to_string(),
                DraconicAdaptationEffect {
                    adaptation: DraconicAdaptation::EndureElements,
                    expires: 3600,
                    target: "self".to_string(),
                    shared_from: None,
                    sharing_rescinded: false,
                },
            );
        draft
            .class_play
            .draconic
            .draconic_feather_descents
            .push(DraconicFeatherDescent {
                casting: "feather-1".to_string(),
                started: 0,
                settled_at: 0,
                height_feet: 120,
                remaining_feet: 120,
                ended: None,
            });

        let mut ledger = EncounterLedger::new();
        if let Err(err) = sync_environment_effects_to_ledger(&draft.class_play, &mut ledger) {
            panic!("sync_environment_effects_to_ledger failed: {err}");
        }
        let self_actor = ActorId::new("self");
        let fatigued = ConditionId::new("fatigued");
        assert!(ledger.has_effective_condition(&self_actor, &fatigued));
        assert!(ledger.is_condition_suppressed(&self_actor, &ConditionId::new("ambient_heat")));
        assert!(is_item_feature_clock_active(
            &ledger,
            &self_actor,
            "environment:draconic_adaptation:endure-1"
        ));
        assert!(is_item_feature_clock_active(
            &ledger,
            &self_actor,
            "environment:feather_descent:0"
        ));

        let engine = Engine::new(CompiledRulePack::default());
        let recovered =
            match engine.recover_armor_sleep_fatigue_with_ledger(&draft, &ledger, 8 * 3600) {
                Ok(out) => out,
                Err(err) => panic!("recover_armor_sleep_fatigue_with_ledger failed: {err}"),
            };
        assert!(!recovered
            .ledger
            .has_effective_condition(&self_actor, &fatigued));
    }
}
