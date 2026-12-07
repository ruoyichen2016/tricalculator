//! Canonical `EncounterLedger` adapters for Spirit Shaman pools, sustained clocks,
//! Table 8 non-destructive suppression masks, Table 4 relational spirit wards/marks,
//! and Table 7 24-hour Exorcism lockouts.
//!
//! Converges:
//! - Table 2 (`pools`): Chastise Spirits, Spirit Form, Warding of the Spirits,
//!   Recall Spirit, and Favored of the Spirits capacity/usage tracking.
//! - Table 3 (`sustained_clocks`) + Table 8 (`suppression_masks`): Spirit Form,
//!   Blessing of the Spirits, Warding of the Spirits, Favored of the Spirits, and
//!   Weaken Spirits duration clocks with non-destructive suppression masks.
//! - Table 4 (`relational_marks`): Blessing of the Spirits ward mark, Warding of the
//!   Spirits circle ward marks, Spirit Form mark, Spirit Possession marks, and
//!   Weakened Spirit marks.
//! - Table 7 (`cooldown_lockouts`): 24-hour same-host/same-possessor Exorcism bans.

use crate::{
    class_play::PlayResult,
    primitives::{
        ledger_error_to_engine_error,
        pool::{sync_ledger_pool, DailyCounter},
        timed::{
            is_lockout_active, is_sustained_clock_active, record_lockout_seconds,
            sync_ledger_clock_from_seconds, SECONDS_PER_HOUR, SECONDS_PER_ROUND,
        },
    },
    CharacterDraft, Engine, EngineError, EngineResult,
};
use pcgen_core::{
    class_play::{ClassPlay, TargetPath},
    encounter_ledger::{ApplyMarkRequest, EncounterLedger, LockoutKey, PoolKey, StartClockRequest},
    mechanisms::{ActorId, ChannelDelta, ConditionId, MechanismId, PoolId, PoolResetCadence},
};
use std::collections::{BTreeMap, BTreeSet};

/// Canonical Table 2 daily pool ID for Chastise Spirits.
pub const CHASTISE_SPIRITS_POOL_ID: &str = "spirit:chastise_spirits";
/// Legacy `ClassPlay.scene.resources.daily` mirror key for Chastise Spirits.
pub const CHASTISE_SPIRITS_DAILY_KEY: &str = "spirit_shaman_chastise";
/// Canonical Table 2 daily pool ID for Spirit Form.
pub const SPIRIT_FORM_POOL_ID: &str = "spirit:spirit_form";
/// Legacy `ClassPlay.scene.resources.daily` mirror key for Spirit Form.
pub const SPIRIT_FORM_DAILY_KEY: &str = "spirit_shaman_form";
/// Canonical Table 2 daily pool ID for Warding of the Spirits.
pub const SPIRIT_WARDING_POOL_ID: &str = "spirit:warding";
/// Legacy `ClassPlay.scene.resources.daily` mirror key for Warding of the Spirits.
pub const SPIRIT_WARDING_DAILY_KEY: &str = "spirit_shaman_warding";
/// Canonical Table 2 weekly pool ID for Recall Spirit.
pub const RECALL_SPIRIT_POOL_ID: &str = "spirit:recall_spirit";
/// Legacy `ClassPlay.scene.resources.weekly` mirror key for Recall Spirit.
pub const RECALL_SPIRIT_WEEKLY_KEY: &str = "spirit_shaman_recall";
/// Canonical Table 2 active-protection pool ID for Favored of the Spirits.
pub const FAVORED_SPIRITS_POOL_ID: &str = "spirit:favored_spirits";

/// Canonical Table 3 clock ID for active Spirit Form.
pub const SPIRIT_FORM_CLOCK_ID: &str = "spirit:spirit_form";
/// Canonical Table 3 clock ID for active Blessing of the Spirits.
pub const SPIRIT_BLESSING_CLOCK_ID: &str = "spirit:blessing";
/// Prefix for Table 3 Warding of the Spirits circle duration clocks (`spirit:warding:{index}`).
pub const SPIRIT_WARDING_CLOCK_PREFIX: &str = "spirit:warding:";
/// Canonical Table 3 clock ID for active Favored of the Spirits protection.
pub const FAVORED_SPIRITS_CLOCK_ID: &str = "spirit:favored_spirits";
/// Prefix for Table 3 Weakened Spirit duration clocks (`spirit:weakened:{target}`).
pub const WEAKENED_SPIRIT_CLOCK_PREFIX: &str = "spirit:weakened:";

/// Prefix for Table 8 non-destructive Spirit Shaman suppression masks.
pub const SPIRIT_SUPPRESSION_MASK_PREFIX: &str = "spirit:suppress:";
/// Canonical Table 8 suppression mask ID for suppressed Spirit Form.
pub const SPIRIT_FORM_SUPPRESSION_MASK_ID: &str = "spirit:suppress:spirit_form";
/// Canonical Table 8 suppression mask ID for suppressed Blessing of the Spirits.
pub const SPIRIT_BLESSING_SUPPRESSION_MASK_ID: &str = "spirit:suppress:blessing";
/// Prefix for Table 8 suppression masks on Warding of the Spirits circles.
pub const SPIRIT_WARDING_SUPPRESSION_MASK_PREFIX: &str = "spirit:suppress:warding:";
/// Canonical Table 8 suppression mask ID for suppressed Favored of the Spirits protection.
pub const FAVORED_SPIRITS_SUPPRESSION_MASK_ID: &str = "spirit:suppress:favored_spirits";

/// Canonical Table 4 relational mark kind for Blessing of the Spirits (`(self, kind, self)`).
pub const SPIRIT_BLESSING_WARD_MARK_KIND: &str = "spirit_blessing_ward";
/// Canonical Table 4 relational mark kind for Warding of the Spirits circle coverage.
pub const SPIRIT_WARDING_CIRCLE_MARK_KIND: &str = "spirit_warding_circle";
/// Canonical Table 4 relational mark kind for active Spirit Form incorporeality.
pub const SPIRIT_FORM_MARK_KIND: &str = "spirit_form";
/// Canonical Table 4 relational mark kind for active spirit possession (`(possessor, kind, host)`).
pub const SPIRIT_POSSESSION_MARK_KIND: &str = "spirit_possession";
/// Canonical Table 4 relational mark kind for active Weaken Spirits debuffs.
pub const WEAKENED_SPIRIT_MARK_KIND: &str = "spirit_weakened";

/// Canonical Table 7 lockout kind for the 24-hour same-host/same-possessor Exorcism ban.
pub const EXORCISM_BAN_LOCKOUT_KIND: &str = "spirit:exorcism_ban";
/// Duration of the Spirit Shaman Exorcism same-host/same-possessor ban in seconds (24 hours).
pub const EXORCISM_BAN_SECONDS: u64 = 24 * SECONDS_PER_HOUR;

/// Stable Table 3 `clock_id` for Warding of the Spirits circle `index`.
pub fn spirit_warding_clock_id(index: usize) -> String {
    format!("{SPIRIT_WARDING_CLOCK_PREFIX}{index}")
}

/// Stable Table 8 suppression `mask_id` for Warding of the Spirits circle `index`.
pub fn spirit_warding_suppression_mask_id(index: usize) -> String {
    format!("{SPIRIT_WARDING_SUPPRESSION_MASK_PREFIX}{index}")
}

/// Stable Table 3 `clock_id` for an active Weaken Spirits debuff on `target`.
pub fn weakened_spirit_clock_id(target: &str) -> String {
    format!("{WEAKENED_SPIRIT_CLOCK_PREFIX}{target}")
}

/// Daily capacity for Chastise Spirits (`max(0, 3 + Cha modifier)` for Spirit Shaman 2–20).
pub fn chastise_spirits_daily_capacity(engine: &Engine, d: &CharacterDraft) -> u32 {
    let level = d.level_in_class("Spirit Shaman");
    if !(2..=20).contains(&level) {
        return 0;
    }
    let snapshot = engine.evaluate(d);
    let cha = snapshot
        .stats
        .get("CHA")
        .copied()
        .or_else(|| d.stats.get("CHA").copied())
        .unwrap_or(10);
    let cha_mod = (cha - 10).div_euclid(2);
    u32::try_from((3i64 + i64::from(cha_mod)).max(0)).unwrap_or(0)
}

/// Daily capacity for Spirit Form (`1` at level 9+, `2` at level 15+, `3` at level 20+).
pub const fn spirit_form_daily_capacity(spirit_shaman_level: u32) -> u32 {
    if spirit_shaman_level >= 20 {
        3
    } else if spirit_shaman_level >= 15 {
        2
    } else if spirit_shaman_level >= 9 {
        1
    } else {
        0
    }
}

/// Daily capacity for Warding of the Spirits (`1` at Spirit Shaman 7+).
pub const fn spirit_warding_daily_capacity(spirit_shaman_level: u32) -> u32 {
    if spirit_shaman_level >= 7 {
        1
    } else {
        0
    }
}

/// Weekly capacity for Recall Spirit (`1` at Spirit Shaman 11+).
pub const fn recall_spirit_weekly_capacity(spirit_shaman_level: u32) -> u32 {
    if spirit_shaman_level >= 11 {
        1
    } else {
        0
    }
}

/// Concurrent active-protection capacity for Favored of the Spirits (`1` at Spirit Shaman 19+).
pub const fn favored_spirits_capacity(spirit_shaman_level: u32) -> u32 {
    if spirit_shaman_level >= 19 {
        1
    } else {
        0
    }
}

/// Return `true` when Spirit Form's Table 3 clock is currently active on `actor`.
pub fn is_spirit_form_active(ledger: &EncounterLedger, actor: &ActorId) -> bool {
    is_sustained_clock_active(ledger, actor, SPIRIT_FORM_CLOCK_ID)
}

/// Return `true` when Spirit Form is suppressed by a Table 8 suppression mask on `actor`.
pub fn is_spirit_form_suppressed(ledger: &EncounterLedger, actor: &ActorId) -> bool {
    ledger.is_condition_suppressed(actor, &ConditionId::new("spirit_form"))
}

/// Return `true` when Blessing of the Spirits's Table 3 clock is active on `actor`.
pub fn is_spirit_blessing_active(ledger: &EncounterLedger, actor: &ActorId) -> bool {
    is_sustained_clock_active(ledger, actor, SPIRIT_BLESSING_CLOCK_ID)
}

/// Return `true` when Blessing of the Spirits is suppressed by a Table 8 mask on `actor`.
pub fn is_spirit_blessing_suppressed(ledger: &EncounterLedger, actor: &ActorId) -> bool {
    ledger.is_condition_suppressed(actor, &ConditionId::new("spirit_blessing"))
}

/// Return `true` when Warding of the Spirits circle `index` is active on `actor` in Table 3.
pub fn is_spirit_warding_active(ledger: &EncounterLedger, actor: &ActorId, index: usize) -> bool {
    is_sustained_clock_active(ledger, actor, &spirit_warding_clock_id(index))
}

/// Return `true` when Warding of the Spirits circle `index` has an active Table 8 suppression mask.
pub fn is_spirit_warding_suppressed(
    ledger: &EncounterLedger,
    center: &ActorId,
    index: usize,
) -> bool {
    let mask_id = spirit_warding_suppression_mask_id(index);
    ledger.conditions.get(center).is_some_and(|state| {
        state.suppression_masks.iter().any(|mask| {
            mask.mask_id == mask_id
                && mask
                    .expires_round
                    .is_none_or(|exp| exp > ledger.clock.round)
        })
    })
}

/// Return `true` when Favored of the Spirits's Table 3 clock is currently active on `actor`.
pub fn is_favored_spirits_active(ledger: &EncounterLedger, actor: &ActorId) -> bool {
    is_sustained_clock_active(ledger, actor, FAVORED_SPIRITS_CLOCK_ID)
}

/// Return `true` when Favored of the Spirits is suppressed by a Table 8 mask on `actor`.
pub fn is_favored_spirits_suppressed(ledger: &EncounterLedger, actor: &ActorId) -> bool {
    ledger.is_condition_suppressed(actor, &ConditionId::new("favored_spirits"))
}

/// Return `true` when `possessor` is currently barred from possessing `host` via Table 7 Exorcism ban.
pub fn is_exorcism_ban_active(ledger: &EncounterLedger, host: &str, possessor: &str) -> bool {
    is_lockout_active(
        ledger,
        &LockoutKey::per_target(
            ActorId::new(host),
            EXORCISM_BAN_LOCKOUT_KIND,
            ActorId::new(possessor),
        ),
    )
}

fn remaining_rounds(expires: u64, now: u64) -> u32 {
    u32::try_from(expires.saturating_sub(now).div_ceil(SECONDS_PER_ROUND))
        .unwrap_or(u32::MAX)
        .max(1)
}

fn spirit_ward_channel_deltas() -> Vec<ChannelDelta> {
    vec![
        ChannelDelta::new("defense.ac.vs_spirit", "deflection", 2),
        ChannelDelta::new("defense.save.vs_spirit", "resistance", 2),
    ]
}

fn cease_prefixed_clocks(
    ledger: &mut EncounterLedger,
    actor: &ActorId,
    prefix: &str,
) -> EngineResult<()> {
    let stale: Vec<String> = ledger
        .sustained_clocks
        .keys()
        .filter(|key| key.actor == *actor && key.clock_id.starts_with(prefix))
        .map(|key| key.clock_id.clone())
        .collect();
    for clock_id in stale {
        ledger
            .cease_clock(actor, &clock_id)
            .map_err(ledger_error_to_engine_error)?;
    }
    Ok(())
}

pub(crate) fn remove_suppression_mask(
    ledger: &mut EncounterLedger,
    actor: &ActorId,
    mask_id: &str,
) {
    if let Some(cond) = ledger.conditions.get_mut(actor) {
        cond.suppression_masks
            .retain(|mask| mask.mask_id != mask_id);
    }
}

fn remove_prefixed_suppression_masks(ledger: &mut EncounterLedger, prefix: &str) {
    for cond in ledger.conditions.values_mut() {
        cond.suppression_masks
            .retain(|mask| !mask.mask_id.starts_with(prefix));
    }
}

fn sync_max_pool(
    ledger: &mut EncounterLedger,
    actor: &ActorId,
    pool_id: &str,
    mirror_spent: u32,
    capacity: u32,
    cadence: PoolResetCadence,
) {
    let id = PoolId::new(pool_id);
    let existing = ledger
        .pools
        .get(&PoolKey::new(actor.clone(), id.clone()))
        .map_or(0, |pool| pool.spent);
    let spent = mirror_spent.max(existing);
    if capacity > 0 || spent > 0 {
        sync_ledger_pool(
            ledger,
            actor,
            &id,
            DailyCounter {
                spent,
                capacity: capacity.max(spent),
            },
            cadence,
        );
    }
}

fn sync_spirit_pools(
    engine: &Engine,
    d: &CharacterDraft,
    state: &ClassPlay,
    ledger: &mut EncounterLedger,
    self_actor: &ActorId,
) {
    let level = d.level_in_class("Spirit Shaman");
    let daily = &state.scene.resources.daily;
    let weekly = &state.scene.resources.weekly;

    sync_max_pool(
        ledger,
        self_actor,
        CHASTISE_SPIRITS_POOL_ID,
        daily.get(CHASTISE_SPIRITS_DAILY_KEY).copied().unwrap_or(0),
        chastise_spirits_daily_capacity(engine, d),
        PoolResetCadence::Daily,
    );
    sync_max_pool(
        ledger,
        self_actor,
        SPIRIT_FORM_POOL_ID,
        daily.get(SPIRIT_FORM_DAILY_KEY).copied().unwrap_or(0),
        spirit_form_daily_capacity(level),
        PoolResetCadence::Daily,
    );
    sync_max_pool(
        ledger,
        self_actor,
        SPIRIT_WARDING_POOL_ID,
        daily.get(SPIRIT_WARDING_DAILY_KEY).copied().unwrap_or(0),
        spirit_warding_daily_capacity(level),
        PoolResetCadence::Daily,
    );
    sync_max_pool(
        ledger,
        self_actor,
        RECALL_SPIRIT_POOL_ID,
        weekly.get(RECALL_SPIRIT_WEEKLY_KEY).copied().unwrap_or(0),
        recall_spirit_weekly_capacity(level),
        PoolResetCadence::Manual,
    );

    let favored_cap = favored_spirits_capacity(level);
    let favored_existing = ledger
        .pools
        .get(&PoolKey::new(
            self_actor.clone(),
            PoolId::new(FAVORED_SPIRITS_POOL_ID),
        ))
        .map_or(0, |pool| pool.spent);
    let favored_spent = match state.spirit.favored_spirit_protections.last() {
        Some(prot) if prot.ended.is_none() && prot.trigger.is_none() => 1,
        Some(_) => 0,
        None => favored_existing,
    };
    if favored_cap > 0 || favored_spent > 0 {
        sync_ledger_pool(
            ledger,
            self_actor,
            &PoolId::new(FAVORED_SPIRITS_POOL_ID),
            DailyCounter {
                spent: favored_spent,
                capacity: favored_cap.max(favored_spent),
            },
            PoolResetCadence::Manual,
        );
    }
}

fn sync_spirit_form_state(
    state: &ClassPlay,
    ledger: &mut EncounterLedger,
    self_actor: &ActorId,
    now: u64,
) -> EngineResult<()> {
    let Some(form) = state.spirit.spirit_forms.last() else {
        return Ok(());
    };
    remove_suppression_mask(ledger, self_actor, SPIRIT_FORM_SUPPRESSION_MASK_ID);
    ledger
        .relational_marks
        .retain(|k, _| !(k.source == *self_actor && k.kind == SPIRIT_FORM_MARK_KIND));

    if form.ended.is_none() && form.expires > now {
        let rem = remaining_rounds(form.expires, now);
        ledger
            .start_clock(StartClockRequest {
                actor: self_actor.clone(),
                clock_id: SPIRIT_FORM_CLOCK_ID.to_string(),
                mechanism_id: MechanismId::new("spirit:spirit_form"),
                display_name: "Spirit Form".to_string(),
                concurrency: None,
                max_duration_rounds: Some(rem),
                linger_rounds: 0,
                on_cease_conditions: Vec::new(),
                evict_ids: Vec::new(),
            })
            .map_err(ledger_error_to_engine_error)?;
        if form.suppressed {
            ledger
                .add_suppression_mask(
                    self_actor.clone(),
                    SPIRIT_FORM_SUPPRESSION_MASK_ID.to_string(),
                    BTreeSet::from([ConditionId::new("spirit_form")]),
                    form.suppression_history
                        .last()
                        .map(|entry| entry.source.clone())
                        .unwrap_or_else(|| form.source.clone()),
                    Some(rem),
                )
                .map_err(ledger_error_to_engine_error)?;
        } else {
            ledger
                .apply_relational_mark(ApplyMarkRequest {
                    source: self_actor.clone(),
                    kind: SPIRIT_FORM_MARK_KIND.to_string(),
                    target: self_actor.clone(),
                    mechanism_id: MechanismId::new("spirit:spirit_form"),
                    duration_rounds: Some(rem),
                    max_targets_per_source: 1,
                    replace_oldest_on_exceed: true,
                    bypass_dr: false,
                    channel_deltas: Vec::new(),
                    target_cooldown_hours: None,
                })
                .map_err(ledger_error_to_engine_error)?;
        }
    } else {
        ledger
            .cease_clock(self_actor, SPIRIT_FORM_CLOCK_ID)
            .map_err(ledger_error_to_engine_error)?;
    }
    Ok(())
}

fn sync_spirit_blessing_and_favored(
    state: &ClassPlay,
    ledger: &mut EncounterLedger,
    self_actor: &ActorId,
) -> EngineResult<()> {
    if let Some(blessing) = &state.spirit.spirit_blessing {
        remove_suppression_mask(ledger, self_actor, SPIRIT_BLESSING_SUPPRESSION_MASK_ID);
        ledger
            .relational_marks
            .retain(|k, _| !(k.source == *self_actor && k.kind == SPIRIT_BLESSING_WARD_MARK_KIND));
        if blessing.ended.is_none() {
            ledger
                .start_clock(StartClockRequest {
                    actor: self_actor.clone(),
                    clock_id: SPIRIT_BLESSING_CLOCK_ID.to_string(),
                    mechanism_id: MechanismId::new("spirit:blessing"),
                    display_name: format!("Blessing of the Spirits (CL {})", blessing.caster_level),
                    concurrency: None,
                    max_duration_rounds: None,
                    linger_rounds: 0,
                    on_cease_conditions: Vec::new(),
                    evict_ids: Vec::new(),
                })
                .map_err(ledger_error_to_engine_error)?;
            if blessing.suppressed {
                ledger
                    .add_suppression_mask(
                        self_actor.clone(),
                        SPIRIT_BLESSING_SUPPRESSION_MASK_ID.to_string(),
                        BTreeSet::from([ConditionId::new("spirit_blessing")]),
                        blessing.source.clone(),
                        None,
                    )
                    .map_err(ledger_error_to_engine_error)?;
            } else {
                ledger
                    .apply_relational_mark(ApplyMarkRequest {
                        source: self_actor.clone(),
                        kind: SPIRIT_BLESSING_WARD_MARK_KIND.to_string(),
                        target: self_actor.clone(),
                        mechanism_id: MechanismId::new("spirit:blessing"),
                        duration_rounds: None,
                        max_targets_per_source: 1,
                        replace_oldest_on_exceed: true,
                        bypass_dr: false,
                        channel_deltas: spirit_ward_channel_deltas(),
                        target_cooldown_hours: None,
                    })
                    .map_err(ledger_error_to_engine_error)?;
            }
        } else {
            ledger
                .cease_clock(self_actor, SPIRIT_BLESSING_CLOCK_ID)
                .map_err(ledger_error_to_engine_error)?;
        }
    }

    if let Some(prot) = state.spirit.favored_spirit_protections.last() {
        remove_suppression_mask(ledger, self_actor, FAVORED_SPIRITS_SUPPRESSION_MASK_ID);
        if prot.ended.is_none() && prot.trigger.is_none() {
            ledger
                .start_clock(StartClockRequest {
                    actor: self_actor.clone(),
                    clock_id: FAVORED_SPIRITS_CLOCK_ID.to_string(),
                    mechanism_id: MechanismId::new("spirit:favored_spirits"),
                    display_name: "Favored of the Spirits".to_string(),
                    concurrency: None,
                    max_duration_rounds: None,
                    linger_rounds: 0,
                    on_cease_conditions: Vec::new(),
                    evict_ids: Vec::new(),
                })
                .map_err(ledger_error_to_engine_error)?;
            if prot.suppressed {
                ledger
                    .add_suppression_mask(
                        self_actor.clone(),
                        FAVORED_SPIRITS_SUPPRESSION_MASK_ID.to_string(),
                        BTreeSet::from([ConditionId::new("favored_spirits")]),
                        prot.source.clone(),
                        None,
                    )
                    .map_err(ledger_error_to_engine_error)?;
            }
        } else {
            ledger
                .cease_clock(self_actor, FAVORED_SPIRITS_CLOCK_ID)
                .map_err(ledger_error_to_engine_error)?;
        }
    }
    Ok(())
}

fn collect_warding_covered_targets(
    state: &ClassPlay,
    ward: &pcgen_core::spirit_shaman::SpiritWarding,
) -> Vec<String> {
    let mut covered = vec![ward.center.clone()];
    let Some(center_actor) = state.scene.actors.get(&ward.center) else {
        return covered;
    };
    let center_plane = crate::monk_actions::actor_plane(state, &ward.center);
    if ward.center == "self" {
        for (target, actor) in &state.scene.actors {
            if target == &ward.center {
                continue;
            }
            if crate::monk_actions::actor_plane(state, target) == center_plane
                && crate::targeting::distance(center_actor, actor) <= 10
                && matches!(actor.path, TargetPath::Clear | TargetPath::Obscured)
            {
                covered.push(target.clone());
            }
        }
    } else {
        for (target, path) in &ward.paths {
            if target == &ward.center {
                continue;
            }
            let Some(recipient) = state.scene.actors.get(target) else {
                continue;
            };
            let target_plane = crate::monk_actions::actor_plane(state, target);
            if target_plane == center_plane
                && crate::targeting::distance(center_actor, recipient) <= 10
                && path.center_position == [center_actor.x, center_actor.y]
                && path.target_position == [recipient.x, recipient.y]
                && path.center_plane == center_plane
                && path.target_plane == target_plane
                && !path.source.trim().is_empty()
                && matches!(path.path, TargetPath::Clear | TargetPath::Obscured)
            {
                covered.push(target.clone());
            }
        }
    }
    covered
}

fn sync_spirit_wardings_and_weakening(
    state: &ClassPlay,
    ledger: &mut EncounterLedger,
    self_actor: &ActorId,
    now: u64,
) -> EngineResult<()> {
    if !state.spirit.spirit_wardings.is_empty() {
        cease_prefixed_clocks(ledger, self_actor, SPIRIT_WARDING_CLOCK_PREFIX)?;
        remove_prefixed_suppression_masks(ledger, SPIRIT_WARDING_SUPPRESSION_MASK_PREFIX);
        ledger
            .relational_marks
            .retain(|k, _| !(k.source == *self_actor && k.kind == SPIRIT_WARDING_CIRCLE_MARK_KIND));
    }

    let mut circle_targets: BTreeMap<String, u32> = BTreeMap::new();
    for (index, ward) in state.spirit.spirit_wardings.iter().enumerate() {
        if ward.ended.is_some() || ward.expires <= now {
            continue;
        }
        let rem = remaining_rounds(ward.expires, now);
        ledger
            .start_clock(StartClockRequest {
                actor: self_actor.clone(),
                clock_id: spirit_warding_clock_id(index),
                mechanism_id: MechanismId::new("spirit:warding"),
                display_name: format!("Warding of the Spirits ({})", ward.center),
                concurrency: None,
                max_duration_rounds: Some(rem),
                linger_rounds: 0,
                on_cease_conditions: Vec::new(),
                evict_ids: Vec::new(),
            })
            .map_err(ledger_error_to_engine_error)?;
        if ward.suppressed {
            ledger
                .add_suppression_mask(
                    ActorId::new(ward.center.as_str()),
                    spirit_warding_suppression_mask_id(index),
                    BTreeSet::from([ConditionId::new("spirit_warding")]),
                    ward.source.clone(),
                    Some(rem),
                )
                .map_err(ledger_error_to_engine_error)?;
        } else {
            for target in collect_warding_covered_targets(state, ward) {
                circle_targets
                    .entry(target)
                    .and_modify(|rounds| *rounds = (*rounds).max(rem))
                    .or_insert(rem);
            }
        }
    }

    for (target, rem) in circle_targets {
        ledger
            .apply_relational_mark(ApplyMarkRequest {
                source: self_actor.clone(),
                kind: SPIRIT_WARDING_CIRCLE_MARK_KIND.to_string(),
                target: ActorId::new(target.as_str()),
                mechanism_id: MechanismId::new("spirit:warding"),
                duration_rounds: Some(rem),
                max_targets_per_source: 0,
                replace_oldest_on_exceed: false,
                bypass_dr: false,
                channel_deltas: spirit_ward_channel_deltas(),
                target_cooldown_hours: None,
            })
            .map_err(ledger_error_to_engine_error)?;
    }

    cease_prefixed_clocks(ledger, self_actor, WEAKENED_SPIRIT_CLOCK_PREFIX)?;
    ledger
        .relational_marks
        .retain(|k, _| k.kind != WEAKENED_SPIRIT_MARK_KIND);
    let mut weakened_by_target: BTreeMap<(String, String), u64> = BTreeMap::new();
    for effect in &state.spirit.weakened_spirits {
        if effect.expires <= now {
            continue;
        }
        weakened_by_target
            .entry((effect.source.clone(), effect.target.clone()))
            .and_modify(|exp| *exp = (*exp).max(effect.expires))
            .or_insert(effect.expires);
    }
    for ((source, target), expires) in weakened_by_target {
        let rem = remaining_rounds(expires, now);
        ledger
            .start_clock(StartClockRequest {
                actor: self_actor.clone(),
                clock_id: weakened_spirit_clock_id(&target),
                mechanism_id: MechanismId::new("spirit:weaken_spirits"),
                display_name: format!("Weakened Spirit ({target})"),
                concurrency: None,
                max_duration_rounds: Some(rem),
                linger_rounds: 0,
                on_cease_conditions: Vec::new(),
                evict_ids: Vec::new(),
            })
            .map_err(ledger_error_to_engine_error)?;
        ledger
            .apply_relational_mark(ApplyMarkRequest {
                source: ActorId::new(source.as_str()),
                kind: WEAKENED_SPIRIT_MARK_KIND.to_string(),
                target: ActorId::new(target.as_str()),
                mechanism_id: MechanismId::new("spirit:weaken_spirits"),
                duration_rounds: Some(rem),
                max_targets_per_source: 0,
                replace_oldest_on_exceed: false,
                bypass_dr: true,
                channel_deltas: Vec::new(),
                target_cooldown_hours: None,
            })
            .map_err(ledger_error_to_engine_error)?;
    }
    Ok(())
}

fn sync_possessions_and_exorcism_bans(
    d: &CharacterDraft,
    state: &ClassPlay,
    ledger: &mut EncounterLedger,
    now: u64,
) -> EngineResult<()> {
    if !state.spirit.spirit_possessions.is_empty()
        || !state.spirit.ended_spirit_possessions.is_empty()
    {
        ledger
            .relational_marks
            .retain(|k, _| k.kind != SPIRIT_POSSESSION_MARK_KIND);
    }
    for (host, possession) in &state.spirit.spirit_possessions {
        ledger
            .apply_relational_mark(ApplyMarkRequest {
                source: ActorId::new(possession.possessor.as_str()),
                kind: SPIRIT_POSSESSION_MARK_KIND.to_string(),
                target: ActorId::new(host.as_str()),
                mechanism_id: MechanismId::new("spirit:possession"),
                duration_rounds: None,
                max_targets_per_source: 0,
                replace_oldest_on_exceed: false,
                bypass_dr: false,
                channel_deltas: Vec::new(),
                target_cooldown_hours: None,
            })
            .map_err(ledger_error_to_engine_error)?;
    }

    let mut bans: BTreeMap<(String, String), u64> = BTreeMap::new();
    for (key, lockout) in &d.encounter_ledger.cooldown_lockouts {
        if key.kind == EXORCISM_BAN_LOCKOUT_KIND && lockout.expires_seconds > now {
            if let Some(possessor) = &key.target {
                bans.entry((
                    key.source.as_str().to_string(),
                    possessor.as_str().to_string(),
                ))
                .and_modify(|exp| *exp = (*exp).max(lockout.expires_seconds))
                .or_insert(lockout.expires_seconds);
            }
        }
    }
    for event in state.spirit.spirit_exorcisms.values() {
        if !event.expelled {
            continue;
        }
        let until = event.seconds.saturating_add(EXORCISM_BAN_SECONDS);
        if until > now {
            bans.entry((event.host.clone(), event.possessor.clone()))
                .and_modify(|exp| *exp = (*exp).max(until))
                .or_insert(until);
        }
    }
    for ((host, possessor), until) in bans {
        let key = LockoutKey::per_target(
            ActorId::new(host.as_str()),
            EXORCISM_BAN_LOCKOUT_KIND,
            ActorId::new(possessor.as_str()),
        );
        let existing_exp = ledger
            .active_lockout(&key)
            .map_or(0, |lock| lock.expires_seconds);
        let target_exp = until.max(existing_exp);
        if target_exp > now {
            let _ = record_lockout_seconds(
                ledger,
                key,
                target_exp - now,
                format!("Spirit Shaman Exorcism 24h ban ({possessor} vs {host})"),
            )?;
        }
    }
    Ok(())
}

/// Synchronize all Spirit Shaman resources (Table 2 daily/weekly/protection pools,
/// Table 3 sustained clocks, Table 4 relational ward/form/possession/weakening marks,
/// Table 7 24-hour Exorcism lockouts, and Table 8 non-destructive suppression masks)
/// onto `EncounterLedger` without erasing unrelated ledger entries.
pub fn sync_spirit_to_ledger(
    engine: &Engine,
    d: &CharacterDraft,
    state: &ClassPlay,
    ledger: &mut EncounterLedger,
) -> EngineResult<()> {
    let now = state.scene.encounter.seconds;
    sync_ledger_clock_from_seconds(ledger, now)?;
    let effective_now = ledger.clock.elapsed_seconds;
    let self_actor = ActorId::new("self");
    sync_spirit_pools(engine, d, state, ledger, &self_actor);
    sync_spirit_form_state(state, ledger, &self_actor, effective_now)?;
    sync_spirit_blessing_and_favored(state, ledger, &self_actor)?;
    sync_spirit_wardings_and_weakening(state, ledger, &self_actor, effective_now)?;
    sync_possessions_and_exorcism_bans(d, state, ledger, effective_now)?;
    Ok(())
}

fn mirror_ledger_into_play(state: &mut ClassPlay, ledger: &EncounterLedger) {
    let self_actor = ActorId::new("self");
    let now = ledger.clock.elapsed_seconds;
    for (pool_id, daily_key) in [
        (CHASTISE_SPIRITS_POOL_ID, CHASTISE_SPIRITS_DAILY_KEY),
        (SPIRIT_FORM_POOL_ID, SPIRIT_FORM_DAILY_KEY),
        (SPIRIT_WARDING_POOL_ID, SPIRIT_WARDING_DAILY_KEY),
    ] {
        if let Some(pool) = ledger
            .pools
            .get(&PoolKey::new(self_actor.clone(), PoolId::new(pool_id)))
        {
            if pool.spent > 0 {
                let entry = state
                    .scene
                    .resources
                    .daily
                    .entry(daily_key.into())
                    .or_default();
                *entry = (*entry).max(pool.spent);
            }
        }
    }
    if let Some(pool) = ledger.pools.get(&PoolKey::new(
        self_actor,
        PoolId::new(RECALL_SPIRIT_POOL_ID),
    )) {
        if pool.spent > 0 {
            let entry = state
                .scene
                .resources
                .weekly
                .entry(RECALL_SPIRIT_WEEKLY_KEY.into())
                .or_default();
            *entry = (*entry).max(pool.spent);
        }
    }
    let _ = now;
}

pub(crate) fn finalize_spirit_play(
    engine: &Engine,
    d: &CharacterDraft,
    mut next_ledger: EncounterLedger,
    mut play: PlayResult,
) -> EngineResult<PlayResult> {
    sync_spirit_to_ledger(engine, d, &play.state, &mut next_ledger)?;
    mirror_ledger_into_play(&mut play.state, &next_ledger);
    play.ledger = Some(next_ledger);
    Ok(play)
}

pub(crate) fn prepare_staged_ledger(
    ledger: &EncounterLedger,
    seconds: u64,
) -> EngineResult<EncounterLedger> {
    let mut staged = ledger.clone();
    sync_ledger_clock_from_seconds(&mut staged, seconds)?;
    Ok(staged)
}

pub(crate) fn hydrate_daily_pool_into_draft(
    d: &CharacterDraft,
    staged: &EncounterLedger,
    pool_id: &str,
    daily_key: &str,
    exhausted_msg: &str,
) -> EngineResult<CharacterDraft> {
    let key = PoolKey::new(ActorId::new("self"), PoolId::new(pool_id));
    let mut working = d.clone();
    if let Some(pool) = staged.pools.get(&key) {
        if pool.remaining() == 0 {
            return Err(EngineError::rule_failure(exhausted_msg));
        }
        let mirror = working
            .class_play
            .scene
            .resources
            .daily
            .get(daily_key)
            .copied()
            .unwrap_or(0);
        working
            .class_play
            .scene
            .resources
            .daily
            .insert(daily_key.into(), mirror.max(pool.spent));
    }
    Ok(working)
}

pub(crate) fn hydrate_weekly_pool_into_draft(
    d: &CharacterDraft,
    staged: &EncounterLedger,
    pool_id: &str,
    weekly_key: &str,
    exhausted_msg: &str,
) -> EngineResult<CharacterDraft> {
    let key = PoolKey::new(ActorId::new("self"), PoolId::new(pool_id));
    let mut working = d.clone();
    if let Some(pool) = staged.pools.get(&key) {
        if pool.remaining() == 0 {
            return Err(EngineError::rule_failure(exhausted_msg));
        }
        let mirror = working
            .class_play
            .scene
            .resources
            .weekly
            .get(weekly_key)
            .copied()
            .unwrap_or(0);
        working
            .class_play
            .scene
            .resources
            .weekly
            .insert(weekly_key.into(), mirror.max(pool.spent));
    }
    Ok(working)
}

impl Engine {
    /// Project all Spirit Shaman pools, clocks, marks, suppression masks, and 24-hour
    /// Exorcism lockouts from `d.class_play` onto `d.encounter_ledger`.
    pub fn sync_spirit_encounter_ledger(
        &self,
        d: &CharacterDraft,
    ) -> EngineResult<EncounterLedger> {
        let mut ledger = d.encounter_ledger.clone();
        sync_spirit_to_ledger(self, d, &d.class_play, &mut ledger)?;
        Ok(ledger)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        primitives::pool::ledger_pool_counter,
        spirit_shaman::{ChastiseSpiritsRequest, ExorciseSpiritRequest, RecallSpiritRequest},
    };
    use pcgen_core::{
        class_play::{CombatFacts, HitPoints, SceneActor, SpellDefenses, TargetBody},
        encounter_ledger::RelationalMarkKey,
        experience::{ExperienceEntry, NativeExperience},
        necromancy::AfflictedActor,
        spirit_shaman::{FavoredSpiritRite, SpiritBlessingRite, SpiritWardingRite},
        AdvancementFrame,
    };

    fn test_engine() -> Engine {
        Engine::new(pcgen_test_support::official_pack().clone())
    }

    fn base_ability_map() -> BTreeMap<String, i32> {
        BTreeMap::from([
            ("STR".into(), 10),
            ("DEX".into(), 12),
            ("CON".into(), 14),
            ("INT".into(), 12),
            ("WIS".into(), 18),
            ("CHA".into(), 14),
        ])
    }

    fn afflicted(scores: BTreeMap<String, i32>) -> AfflictedActor {
        AfflictedActor {
            needs_level_rebuild: false,
            constitution_hp_loss: 0,
            scores,
            damage: BTreeMap::new(),
            drain: BTreeMap::new(),
            immune_disease: false,
            immune_drain: false,
            turn_resistance: 0,
            last_recovery: 0,
            permanent_levels_lost: 0,
        }
    }

    fn actor(creature_type: &str, allied: bool, x: i32) -> SceneActor {
        SceneActor {
            body: TargetBody::Living,
            creature_type: creature_type.into(),
            dead: false,
            allied,
            willing: allied,
            unconscious: false,
            x,
            y: 0,
            space: 1,
            touch_reach_feet: 5,
            path: TargetPath::Clear,
        }
    }

    fn combat_facts(hd: u32) -> CombatFacts {
        CombatFacts {
            fear_immune: false,
            touch_ac: 12,
            hit_dice: hd,
            intelligence: 12,
            sense_motive: 2,
            base_attack_bonus: 5,
        }
    }

    fn shaman_draft(level: u32) -> CharacterDraft {
        let mut draft = CharacterDraft {
            id: "shaman".into(),
            name: "Shaman".into(),
            race_id: "Human".into(),
            alignment: "NG".into(),
            stats: base_ability_map(),
            ..CharacterDraft::default()
        };
        for lvl in 1..=level {
            draft
                .advancement
                .push(AdvancementFrame::single(lvl, "Spirit Shaman", lvl, 8, 0));
        }
        draft
            .class_play
            .scene
            .actors
            .insert("self".into(), actor("Humanoid", true, 0));
        draft
            .class_play
            .scene
            .encounter
            .combat
            .insert("self".into(), combat_facts(level));
        draft.class_play.scene.health.insert(
            "self".into(),
            HitPoints {
                maximum: 120,
                current: 120,
                temporary: 0,
                stable: true,
            },
        );
        draft.class_play.scene.defenses.insert(
            "self".into(),
            SpellDefenses {
                fortitude: 10,
                reflex: 6,
                will: 14,
                spell_resistance: 0,
            },
        );
        draft
            .class_play
            .divine
            .necromancy
            .actors
            .insert("self".into(), afflicted(base_ability_map()));
        draft
    }

    #[test]
    fn spirit_form_and_chastise_enforce_authoritative_pools_and_clocks() {
        let engine = test_engine();
        let mut shaman = shaman_draft(16);
        shaman
            .class_play
            .scene
            .actors
            .insert("fey".into(), actor("Fey", false, 3));
        shaman
            .class_play
            .scene
            .encounter
            .combat
            .insert("fey".into(), combat_facts(6));
        shaman.class_play.scene.health.insert(
            "fey".into(),
            HitPoints {
                maximum: 80,
                current: 80,
                temporary: 0,
                stable: true,
            },
        );
        shaman.class_play.scene.defenses.insert(
            "fey".into(),
            SpellDefenses {
                fortitude: 5,
                reflex: 7,
                will: 4,
                spell_resistance: 0,
            },
        );
        shaman
            .class_play
            .divine
            .necromancy
            .actors
            .insert("fey".into(), afflicted(base_ability_map()));

        // Chastise Spirits with 1 round of Weaken Spirits (16 - 3 = 13d6).
        let dice = [3u32; 13];
        let will = BTreeMap::from([("fey".to_string(), 1u32)]);
        let empty_add = BTreeMap::new();
        let empty_massive = BTreeMap::new();
        let req = ChastiseSpiritsRequest {
            damage_dice: &dice,
            will_dice: &will,
            additional: &empty_add,
            massive_dice: &empty_massive,
            suppressed: false,
            weaken_rounds: 1,
        };
        let Ok(chastised) = engine.chastise_spirits_with_weakening(&shaman, req) else {
            panic!("chastise_spirits_with_weakening should succeed");
        };
        assert!(chastised.ledger.is_some());
        chastised.apply_to(&mut shaman);
        let chastise_pool = ledger_pool_counter(
            &shaman.encounter_ledger,
            &ActorId::new("self"),
            &PoolId::new(CHASTISE_SPIRITS_POOL_ID),
            5,
        );
        assert_eq!((chastise_pool.spent, chastise_pool.capacity), (1, 5));
        assert!(is_sustained_clock_active(
            &shaman.encounter_ledger,
            &ActorId::new("self"),
            &weakened_spirit_clock_id("fey"),
        ));
        assert!(shaman
            .encounter_ledger
            .relational_marks
            .contains_key(&RelationalMarkKey::new(
                "self",
                WEAKENED_SPIRIT_MARK_KIND,
                "fey"
            )));

        // Exhaust Chastise Spirits pool in ledger, clear ClassPlay mirror, and confirm ledger rejects.
        sync_ledger_pool(
            &mut shaman.encounter_ledger,
            &ActorId::new("self"),
            &PoolId::new(CHASTISE_SPIRITS_POOL_ID),
            DailyCounter {
                spent: 5,
                capacity: 5,
            },
            PoolResetCadence::Daily,
        );
        shaman.class_play.scene.resources.daily.clear();
        let blocked = engine.chastise_spirits_with_weakening(&shaman, req);
        assert!(matches!(blocked, Err(EngineError::RuleFailure(_))));

        // Spirit Form activation -> active clock & mark; end -> clock ceased; cleared mirror cannot bypass pool.
        let mut shaman9 = shaman_draft(9);
        let Ok(active_form) = engine.activate_spirit_form(&shaman9, "Shaman shifts", false) else {
            panic!("activate_spirit_form should succeed");
        };
        assert!(active_form.ledger.is_some());
        active_form.apply_to(&mut shaman9);
        let form_pool = ledger_pool_counter(
            &shaman9.encounter_ledger,
            &ActorId::new("self"),
            &PoolId::new(SPIRIT_FORM_POOL_ID),
            1,
        );
        assert_eq!((form_pool.spent, form_pool.capacity), (1, 1));
        assert!(is_spirit_form_active(
            &shaman9.encounter_ledger,
            &ActorId::new("self")
        ));
        assert!(shaman9
            .encounter_ledger
            .relational_marks
            .contains_key(&RelationalMarkKey::new(
                "self",
                SPIRIT_FORM_MARK_KIND,
                "self"
            )));

        let Ok(ended_form) = engine.end_spirit_form(&shaman9, "Voluntary end", true) else {
            panic!("end_spirit_form should succeed");
        };
        assert!(ended_form.ledger.is_some());
        ended_form.apply_to(&mut shaman9);
        assert!(!is_spirit_form_active(
            &shaman9.encounter_ledger,
            &ActorId::new("self")
        ));
        let form_pool_after = ledger_pool_counter(
            &shaman9.encounter_ledger,
            &ActorId::new("self"),
            &PoolId::new(SPIRIT_FORM_POOL_ID),
            1,
        );
        assert_eq!(form_pool_after.spent, 1);

        shaman9.class_play.scene.resources.daily.clear();
        let second_attempt = engine.activate_spirit_form(&shaman9, "Second shift", false);
        assert!(matches!(second_attempt, Err(EngineError::RuleFailure(_))));
    }

    #[test]
    fn blessing_syncs_clock_mark_and_table8_suppression_mask() {
        let engine = test_engine();
        let mut shaman = shaman_draft(10);

        // Seed ready Blessing rite and complete.
        shaman
            .class_play
            .spirit
            .spirit_blessing_rites
            .push(SpiritBlessingRite {
                started: 0,
                ready_at: 600,
                caster_level: 10,
                source: "Rite start".into(),
                ended: None,
                completed: false,
                injuries: Vec::new(),
            });
        shaman.class_play.scene.encounter.seconds = 600;
        let Ok(blessed) = engine.complete_spirit_blessing(&shaman, true, "Ten minutes done") else {
            panic!("complete_spirit_blessing should succeed");
        };
        assert!(blessed.ledger.is_some());
        blessed.apply_to(&mut shaman);
        let self_id = ActorId::new("self");
        assert!(is_spirit_blessing_active(
            &shaman.encounter_ledger,
            &self_id
        ));
        let blessing_key = RelationalMarkKey::new("self", SPIRIT_BLESSING_WARD_MARK_KIND, "self");
        let Some(mark) = shaman.encounter_ledger.relational_marks.get(&blessing_key) else {
            panic!("blessing ward mark should exist");
        };
        assert_eq!(mark.channel_deltas.len(), 2);
        assert_eq!(
            mark.channel_deltas[0].channel.as_str(),
            "defense.ac.vs_spirit"
        );
        assert_eq!(mark.channel_deltas[0].amount, 2);

        // Suppress Blessing: Table 3 clock stays active, Table 8 suppression mask added, ward mark removed.
        let Ok(suppressed) =
            engine.manage_spirit_blessing(&shaman, "suppress", "Antimagic field", true)
        else {
            panic!("suppress blessing should succeed");
        };
        assert!(suppressed.ledger.is_some());
        suppressed.apply_to(&mut shaman);
        assert!(is_spirit_blessing_active(
            &shaman.encounter_ledger,
            &self_id
        ));
        assert!(is_spirit_blessing_suppressed(
            &shaman.encounter_ledger,
            &self_id
        ));
        assert!(!shaman
            .encounter_ledger
            .relational_marks
            .contains_key(&blessing_key));

        // Tamper ClassPlay mirror to clear suppressed flag; ledger mask still blocks duplicate suppress.
        let mut tampered = shaman.clone();
        if let Some(b) = tampered.class_play.spirit.spirit_blessing.as_mut() {
            b.suppressed = false;
        }
        let dup_suppress =
            engine.manage_spirit_blessing(&tampered, "suppress", "Duplicate AMF", true);
        assert!(matches!(dup_suppress, Err(EngineError::RuleFailure(_))));

        // Restore Blessing -> mask cleared and ward mark restored.
        let Ok(restored) = engine.manage_spirit_blessing(&shaman, "restore", "Left AMF", true)
        else {
            panic!("restore blessing should succeed");
        };
        restored.apply_to(&mut shaman);
        assert!(!is_spirit_blessing_suppressed(
            &shaman.encounter_ledger,
            &self_id
        ));
        assert!(shaman
            .encounter_ledger
            .relational_marks
            .contains_key(&blessing_key));
    }

    #[test]
    fn warding_syncs_clock_circle_marks_and_table8_suppression_mask() {
        let engine = test_engine();
        let mut shaman = shaman_draft(10);
        let self_id = ActorId::new("self");
        shaman
            .class_play
            .scene
            .actors
            .insert("ally".into(), actor("Humanoid", true, 1));
        shaman
            .class_play
            .spirit
            .spirit_warding_rites
            .push(SpiritWardingRite {
                center: "ally".into(),
                rite: SpiritBlessingRite {
                    started: 600,
                    ready_at: 660,
                    caster_level: 10,
                    source: "Warding start".into(),
                    ended: None,
                    completed: false,
                    injuries: Vec::new(),
                },
            });
        shaman.class_play.scene.encounter.seconds = 660;
        let Ok(warded) = engine.complete_spirit_warding(&shaman, "Circle complete", true) else {
            panic!("complete_spirit_warding should succeed");
        };
        assert!(warded.ledger.is_some());
        warded.apply_to(&mut shaman);
        assert!(is_spirit_warding_active(
            &shaman.encounter_ledger,
            &self_id,
            0
        ));
        let circle_key = RelationalMarkKey::new("self", SPIRIT_WARDING_CIRCLE_MARK_KIND, "ally");
        assert!(shaman
            .encounter_ledger
            .relational_marks
            .contains_key(&circle_key));

        let Ok(ward_suppressed) =
            engine.manage_spirit_warding(&shaman, 0, "suppress", "AMF over circle", true)
        else {
            panic!("suppress warding should succeed");
        };
        ward_suppressed.apply_to(&mut shaman);
        assert!(is_spirit_warding_active(
            &shaman.encounter_ledger,
            &self_id,
            0
        ));
        assert!(is_spirit_warding_suppressed(
            &shaman.encounter_ledger,
            &ActorId::new("ally"),
            0,
        ));
        assert!(!shaman
            .encounter_ledger
            .relational_marks
            .contains_key(&circle_key));

        let Ok(ward_restored) =
            engine.manage_spirit_warding(&shaman, 0, "restore", "Left AMF", true)
        else {
            panic!("restore warding should succeed");
        };
        ward_restored.apply_to(&mut shaman);
        assert!(!is_spirit_warding_suppressed(
            &shaman.encounter_ledger,
            &ActorId::new("ally"),
            0,
        ));
        assert!(shaman
            .encounter_ledger
            .relational_marks
            .contains_key(&circle_key));

        let Ok(ward_dispelled) =
            engine.manage_spirit_warding(&shaman, 0, "dispel", "Enemy dispel", true)
        else {
            panic!("dispel warding should succeed");
        };
        ward_dispelled.apply_to(&mut shaman);
        assert!(!is_spirit_warding_active(
            &shaman.encounter_ledger,
            &self_id,
            0
        ));
    }

    #[test]
    fn favored_spirits_and_exorcism_24h_lockout_are_ledger_authoritative() {
        let engine = test_engine();
        let mut shaman = shaman_draft(19);
        let xp_event = "favored-rite:0:0".to_string();
        shaman.class_play.scene.experience = Some(NativeExperience {
            balance: 180_000,
            effective_level: 19,
            character_levels: 19,
            hit_dice: 19,
            race_id: "Human".into(),
            source: "Campaign ledger".into(),
            entries: vec![ExperienceEntry {
                event: xp_event.clone(),
                seconds: 0,
                change: -1000,
                source: "Favored rite cost".into(),
            }],
        });
        shaman
            .class_play
            .spirit
            .favored_spirit_rites
            .push(FavoredSpiritRite {
                xp_event,
                rite: SpiritBlessingRite {
                    started: 0,
                    ready_at: 28_800,
                    caster_level: 19,
                    source: "Eight-hour rite".into(),
                    ended: None,
                    completed: false,
                    injuries: Vec::new(),
                },
            });
        shaman.class_play.scene.encounter.seconds = 28_800;

        let mut wiped = shaman.clone();
        let Ok(favored) = engine.complete_favored_spirits(&shaman, "Rite finished", true) else {
            panic!("complete_favored_spirits should succeed");
        };
        assert!(favored.ledger.is_some());
        favored.apply_to(&mut shaman);
        let self_id = ActorId::new("self");
        assert!(is_favored_spirits_active(
            &shaman.encounter_ledger,
            &self_id
        ));
        let favored_pool = ledger_pool_counter(
            &shaman.encounter_ledger,
            &self_id,
            &PoolId::new(FAVORED_SPIRITS_POOL_ID),
            1,
        );
        assert_eq!((favored_pool.spent, favored_pool.remaining()), (1, 0));

        // Even if ClassPlay protections are wiped and another rite is queued, ledger blocks duplicate.
        wiped.encounter_ledger = shaman.encounter_ledger.clone();
        wiped.class_play.spirit.favored_spirit_protections.clear();
        let duplicate = engine.complete_favored_spirits(&wiped, "Dup", true);
        assert!(matches!(duplicate, Err(EngineError::RuleFailure(_))));

        // Exorcism clears Table 4 possession mark and records 24h Table 7 lockout.
        let mut ex_shaman = shaman_draft(14);
        ex_shaman
            .class_play
            .scene
            .actors
            .insert("host".into(), actor("Humanoid", true, 1));
        let mut ghost = actor("Undead", false, 1);
        ghost.body = TargetBody::Undead;
        ex_shaman
            .class_play
            .scene
            .actors
            .insert("ghost".into(), ghost);
        ex_shaman
            .class_play
            .scene
            .actor_subtypes
            .insert("ghost".into(), vec!["incorporeal".into()]);
        ex_shaman
            .class_play
            .scene
            .encounter
            .combat
            .insert("ghost".into(), combat_facts(5));
        ex_shaman
            .class_play
            .divine
            .necromancy
            .actors
            .insert("ghost".into(), afflicted(base_ability_map()));

        let Ok(possessed) =
            engine.record_spirit_possession(&ex_shaman, "host", "ghost", "Ghost malevolence", true)
        else {
            panic!("record_spirit_possession should succeed");
        };
        assert!(possessed.ledger.is_some());
        possessed.apply_to(&mut ex_shaman);
        let poss_key = RelationalMarkKey::new("ghost", SPIRIT_POSSESSION_MARK_KIND, "host");
        assert!(ex_shaman
            .encounter_ledger
            .relational_marks
            .contains_key(&poss_key));

        let Ok(exorcised) = engine.exorcise_spirit(
            &ex_shaman,
            ExorciseSpiritRequest {
                event: "exorcism-1",
                host: "host",
                die: 18,
                suppressed: false,
                access_confirmed: true,
                source: "Shaman chant",
            },
        ) else {
            panic!("exorcise_spirit should succeed");
        };
        assert!(exorcised.success);
        assert!(exorcised.ledger.is_some());
        exorcised.apply_to(&mut ex_shaman);
        assert!(!ex_shaman
            .encounter_ledger
            .relational_marks
            .contains_key(&poss_key));
        assert!(is_exorcism_ban_active(
            &ex_shaman.encounter_ledger,
            "host",
            "ghost"
        ));

        // Clear ClassPlay exorcism history; EncounterLedger Table 7 lockout still blocks re-possession!
        let mut cleared_bans = ex_shaman.clone();
        cleared_bans.class_play.spirit.spirit_exorcisms.clear();
        cleared_bans.class_play.scene.encounter.seconds = 120;
        let repossession = engine.record_spirit_possession(
            &cleared_bans,
            "host",
            "ghost",
            "Retry possession",
            true,
        );
        assert!(matches!(repossession, Err(EngineError::RuleFailure(_))));

        // After 24 hours (86_400s), Table 7 lockout expires and re-syncing confirms it is gone.
        let mut after_day = ex_shaman.encounter_ledger.clone();
        let Ok(()) = sync_ledger_clock_from_seconds(&mut after_day, EXORCISM_BAN_SECONDS) else {
            panic!("clock advance to 24h should succeed");
        };
        assert!(!is_exorcism_ban_active(&after_day, "host", "ghost"));
    }

    #[test]
    fn sync_spirit_encounter_ledger_and_recall_weekly_pool_authority() {
        let engine = test_engine();
        let mut shaman = shaman_draft(11);
        let mut fallen = actor("Humanoid", true, 1);
        fallen.dead = true;
        shaman.class_play.scene.actors.insert("ally".into(), fallen);
        shaman.class_play.scene.health.insert(
            "ally".into(),
            HitPoints {
                maximum: 50,
                current: -12,
                temporary: 0,
                stable: false,
            },
        );
        shaman.class_play.scene.defenses.insert(
            "ally".into(),
            SpellDefenses {
                fortitude: 6,
                reflex: 4,
                will: 4,
                spell_resistance: 0,
            },
        );
        shaman
            .class_play
            .divine
            .necromancy
            .actors
            .insert("ally".into(), afflicted(base_ability_map()));
        shaman.class_play.spirit.recorded_deaths.insert(
            "ally".into(),
            pcgen_core::spirit_shaman::RecordedDeath {
                seconds: 0,
                source: "Slain".into(),
                revived: None,
            },
        );

        let Ok(synced) = engine.sync_spirit_encounter_ledger(&shaman) else {
            panic!("sync_spirit_encounter_ledger should succeed");
        };
        let self_id = ActorId::new("self");
        assert_eq!(
            ledger_pool_counter(&synced, &self_id, &PoolId::new(RECALL_SPIRIT_POOL_ID), 0)
                .remaining(),
            1
        );
        assert_eq!(
            ledger_pool_counter(&synced, &self_id, &PoolId::new(CHASTISE_SPIRITS_POOL_ID), 0)
                .capacity,
            5
        );
        shaman.encounter_ledger = synced;

        let req = RecallSpiritRequest {
            target: "ally",
            soul_free_willing: true,
            body_and_cause_eligible: true,
            suppressed: false,
            defensive_die: None,
            threats_resolved: true,
            sr_waived: true,
            source: "Touch fallen ally",
        };
        let mut retry_shaman = shaman.clone();
        let Ok(recalled) = engine.recall_spirit(&shaman, req) else {
            panic!("recall_spirit should succeed");
        };
        assert!(recalled.success);
        assert!(recalled.ledger.is_some());
        recalled.apply_to(&mut shaman);
        let recall_pool = ledger_pool_counter(
            &shaman.encounter_ledger,
            &self_id,
            &PoolId::new(RECALL_SPIRIT_POOL_ID),
            1,
        );
        assert_eq!((recall_pool.spent, recall_pool.remaining()), (1, 0));

        // Clearing ClassPlay weekly mirror cannot bypass EncounterLedger's spent weekly pool.
        retry_shaman.encounter_ledger = shaman.encounter_ledger.clone();
        retry_shaman.class_play.scene.resources.weekly.clear();
        let blocked = engine.recall_spirit(&retry_shaman, req);
        assert!(matches!(blocked, Err(EngineError::RuleFailure(_))));
    }
}
