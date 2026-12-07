//! Canonical `EncounterLedger` pool, sustained-clock, relational-mark, cooldown-lockout,
//! and condition adapters for divine classes (Cleric Turn/Rebuke Undead & Channel Energy,
//! Spontaneous Domain Casting, Druid Wild Shape / A Thousand Faces / prohibited-armor
//! lockout, Favored Soul Wings & Deity's Favor, and Paladin Smite Evil / Lay on Hands /
//! Remove Disease / Special Mount death lockout).

use super::{CHANNEL_ENERGY_POOL_ID, TURN_UNDEAD_POOL_ID};
use crate::{
    class_play::PlayResult,
    paladin::{PaladinRemoveDiseaseRequest, PF1_LAY_ON_HANDS_POOL_ID},
    primitives::{
        ledger_error_to_engine_error,
        pool::{
            ledger_pool_counter, spend_ledger_pool, sync_ledger_hp_from_play, sync_ledger_pool,
            DailyCounter, LedgerPoolSpendRequest,
        },
        timed::{
            is_lockout_active, is_sustained_clock_active, record_lockout_seconds,
            sync_ledger_clock_from_seconds, SECONDS_PER_HOUR, SECONDS_PER_ROUND,
        },
    },
    CharacterDraft, Engine, EngineError, EngineResult,
};
use pcgen_core::{
    class_play::ClassPlay,
    druid::{ThousandFacesAppearance, WildShapeForm},
    encounter_ledger::{
        ApplyMarkRequest, EncounterLedger, LockoutKey, PoolKey, StartClockRequest, TempHpEntry,
    },
    magic::CastRequest,
    mechanisms::{ActorId, ChannelDelta, ConditionId, MechanismId, PoolId, PoolResetCadence},
};
use std::collections::BTreeSet;

/// Canonical Table 2 daily pool ID for Druid Animal/Plant Wild Shape uses.
pub const WILD_SHAPE_POOL_ID: &str = "druid:wild_shape";
/// Canonical Table 2 daily pool ID for Druid Elemental Wild Shape uses.
pub const ELEMENTAL_SHAPE_POOL_ID: &str = "druid:elemental_shape";
/// Canonical Table 2 daily pool ID for Cleric Spontaneous Domain Casting conversions.
pub const DOMAIN_SPONTANEOUS_POOL_ID: &str = "divine:spontaneous_domain_casts";
/// Canonical Table 2 daily pool ID for Favored Soul Deity's Favor applications.
pub const FAVORED_SOUL_DEITYS_FAVOR_POOL_ID: &str = "divine:deitys_favor_casts";
/// Canonical Table 2 daily pool ID for 3.5e Paladin Smite Evil uses.
pub const PALADIN_SMITE_EVIL_POOL_ID: &str = "paladin:smite_evil";
/// Canonical Table 2 daily pool ID for Paladin Lay on Hands (shared with PF1/3.5e adapters).
pub const PALADIN_LAY_ON_HANDS_POOL_ID: &str = PF1_LAY_ON_HANDS_POOL_ID;
/// Canonical Table 2 weekly pool ID for Paladin Remove Disease uses (`Manual` cadence).
pub const PALADIN_REMOVE_DISEASE_POOL_ID: &str = "paladin:remove_disease";
/// Canonical Table 2 daily pool ID for Paladin Special Mount calling uses.
pub const PALADIN_CALL_MOUNT_POOL_ID: &str = "paladin:call_mount";

/// Prefix for Table 3 clocks tracking bolstered undead turning-HD windows.
pub const BOLSTER_UNDEAD_CLOCK_PREFIX: &str = "divine:bolster_undead:";
/// Canonical Table 3 sustained clock ID for active Druid Wild Shape.
pub const WILD_SHAPE_CLOCK_ID: &str = "druid:wild_shape";
/// Canonical Table 3 sustained clock ID for active Druid *A Thousand Faces*.
pub const THOUSAND_FACES_CLOCK_ID: &str = "druid:thousand_faces";
/// Canonical Table 3 sustained clock ID for Favored Soul permanent wings.
pub const FAVORED_SOUL_WINGS_CLOCK_ID: &str = "favored_soul:wings";
/// Prefix for Table 3 sustained clocks tracking active *Deity's Favor* temporary HP windows.
pub const DEITYS_FAVOR_CLOCK_PREFIX: &str = "favored_soul:deitys_favor:";
/// Canonical Table 3 sustained clock ID for an active called Paladin Special Mount.
pub const PALADIN_MOUNT_CLOCK_ID: &str = "paladin:special_mount";

/// Canonical Table 4 relational mark kind for Paladin Smite Evil target marks.
pub const SMITE_EVIL_MARK_KIND: &str = "paladin_smite_evil";

/// Canonical Table 7 cooldown lockout kind for Druid 24-hour prohibited-armor lockouts.
pub const DRUID_PROHIBITED_ARMOR_LOCKOUT_KIND: &str = "druid:prohibited_armor_lockout";
/// Canonical Table 7 cooldown lockout kind for Paladin 30-day Special Mount death lockouts.
pub const PALADIN_MOUNT_DEATH_LOCKOUT_KIND: &str = "paladin:mount_death_30d";

/// Prefix for Table 8 condition instances mirroring Turn/Rebuke Undead effects.
pub const TURNING_CONDITION_PREFIX: &str = "divine:turning:";

/// Duration of the Paladin Special Mount death lockout (30 days in seconds).
pub const PALADIN_MOUNT_DEATH_LOCKOUT_SECONDS: u64 = 30 * 24 * SECONDS_PER_HOUR;
/// Duration of the Druid prohibited armor/shield violation lockout (24 hours in seconds).
pub const DRUID_PROHIBITED_ARMOR_LOCKOUT_SECONDS: u64 = 24 * SECONDS_PER_HOUR;

const WILD_SHAPE_MIRROR_KEY: &str = "druid_wild_shape";
const ELEMENTAL_SHAPE_MIRROR_KEY: &str = "druid_elemental_shape";
const SPONTANEOUS_DOMAIN_MIRROR_KEY: &str = "divine_spontaneous_domain_casts";
const DEITYS_FAVOR_MIRROR_KEY: &str = "favored_soul_deitys_favor_uses";
const PALADIN_SMITE_MIRROR_KEY: &str = "paladin_smite_evil";
const PALADIN_LOH_MIRROR_KEY: &str = "Paladin: Lay on Hands";
const PALADIN_REMOVE_DISEASE_MIRROR_KEY: &str = "paladin_remove_disease";
const PALADIN_CALL_MOUNT_MIRROR_KEY: &str = "paladin_call_mount";
const DEITYS_FAVOR_TEMP_HP_KEY: &str = "Deity's Favor";

/// Paired `ClassPlay` + canonical `EncounterLedger` result for divine operations.
#[derive(Debug)]
pub struct DivineLedgerOutcome {
    pub play: PlayResult,
    pub ledger: EncounterLedger,
    pub pool: Option<DailyCounter>,
}

/// Daily capacity for 3.5e Paladin Smite Evil (`(1 + level / 5).min(5)` for Paladin 1+).
pub const fn paladin_smite_daily_capacity(paladin_level: u32) -> u32 {
    if paladin_level == 0 {
        0
    } else {
        let raw = 1 + paladin_level / 5;
        if raw > 5 {
            5
        } else {
            raw
        }
    }
}

/// Weekly capacity for 3.5e Paladin Remove Disease (`level / 3 - 1` for Paladin 6+).
pub const fn paladin_remove_disease_weekly_capacity(paladin_level: u32) -> u32 {
    if paladin_level < 6 {
        0
    } else {
        paladin_level / 3 - 1
    }
}

/// Stable Table 3 `clock_id` for a bolstered undead HD window on `target`.
pub fn bolster_undead_clock_id(target: &str) -> String {
    format!("{BOLSTER_UNDEAD_CLOCK_PREFIX}{target}")
}

/// Stable Table 3 `clock_id` for an active *Deity's Favor* temporary HP window on `target`.
pub fn deitys_favor_clock_id(target: &str) -> String {
    format!("{DEITYS_FAVOR_CLOCK_PREFIX}{target}")
}

/// Return `true` when `actor` has an active Wild Shape sustained clock in `EncounterLedger`.
pub fn is_wild_shape_active_in_ledger(ledger: &EncounterLedger, actor: &ActorId) -> bool {
    is_sustained_clock_active(ledger, actor, WILD_SHAPE_CLOCK_ID)
}

/// Return `true` when `actor` has an active *A Thousand Faces* clock in `EncounterLedger`.
pub fn is_thousand_faces_active_in_ledger(ledger: &EncounterLedger, actor: &ActorId) -> bool {
    is_sustained_clock_active(ledger, actor, THOUSAND_FACES_CLOCK_ID)
}

/// Return `true` when `target` currently has an active bolstered-undead clock in `EncounterLedger`.
pub fn is_undead_bolstered_in_ledger(ledger: &EncounterLedger, target: &ActorId) -> bool {
    is_sustained_clock_active(ledger, target, &bolster_undead_clock_id(target.as_str()))
}

/// Return `true` when `actor` has an active 24-hour Druid prohibited-armor lockout in Table 7.
pub fn is_druid_armor_locked_out(ledger: &EncounterLedger, actor: &ActorId) -> bool {
    is_lockout_active(
        ledger,
        &LockoutKey::self_only(actor.clone(), DRUID_PROHIBITED_ARMOR_LOCKOUT_KIND),
    )
}

/// Return `true` when `actor` has an active 30-day Paladin Special Mount death lockout in Table 7.
pub fn is_paladin_mount_death_locked_out(ledger: &EncounterLedger, actor: &ActorId) -> bool {
    is_lockout_active(
        ledger,
        &LockoutKey::self_only(actor.clone(), PALADIN_MOUNT_DEATH_LOCKOUT_KIND),
    )
}

/// Return the currently active Smite Evil relational mark target for `source`, if any.
pub fn active_smite_evil_target(ledger: &EncounterLedger, source: &ActorId) -> Option<ActorId> {
    let now_round = ledger.clock.round;
    ledger.relational_marks.iter().find_map(|(key, mark)| {
        (key.source == *source
            && key.kind == SMITE_EVIL_MARK_KIND
            && mark.active
            && mark.expires_round.is_none_or(|exp| exp > now_round))
        .then(|| key.target.clone())
    })
}

fn remaining_rounds(expires: u64, now: u64) -> u32 {
    u32::try_from(expires.saturating_sub(now).div_ceil(SECONDS_PER_ROUND))
        .unwrap_or(u32::MAX)
        .max(1)
}

fn cease_prefixed_clocks(ledger: &mut EncounterLedger, prefix: &str) -> EngineResult<()> {
    let stale: Vec<(ActorId, String)> = ledger
        .sustained_clocks
        .keys()
        .filter(|key| key.clock_id.starts_with(prefix))
        .map(|key| (key.actor.clone(), key.clock_id.clone()))
        .collect();
    for (actor, clock_id) in stale {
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

fn require_ledger_pool_available(
    ledger: &EncounterLedger,
    actor: &ActorId,
    pool_id: &PoolId,
    exhausted_message: &str,
) -> EngineResult<Option<u32>> {
    let key = PoolKey::new(actor.clone(), pool_id.clone());
    if let Some(pool) = ledger.pools.get(&key) {
        if pool.remaining() == 0 {
            return Err(EngineError::rule_failure(exhausted_message));
        }
        Ok(Some(pool.spent))
    } else {
        Ok(None)
    }
}

fn require_no_druid_armor_lockout(ledger: &EncounterLedger, actor: &ActorId) -> EngineResult<()> {
    let key = LockoutKey::self_only(actor.clone(), DRUID_PROHIBITED_ARMOR_LOCKOUT_KIND);
    if let Some(lockout) = ledger.active_lockout(&key) {
        return Err(EngineError::rule_failure(format!(
            "Druid armor/shield violation lockout continues until encounter second {}",
            lockout.expires_seconds
        )));
    }
    Ok(())
}

fn sync_turning_and_channel_to_ledger(
    engine: &Engine,
    d: &CharacterDraft,
    state: &ClassPlay,
    ledger: &mut EncounterLedger,
    self_actor: &ActorId,
) -> EngineResult<()> {
    let now = state.scene.encounter.seconds;
    let snapshot = engine.evaluate(d);

    if let Some(turning) = snapshot.turning {
        let cap = turning.times_per_day.max(0) as u32;
        let spent = state.scene.resources.turning_spent;
        sync_ledger_pool(
            ledger,
            self_actor,
            &PoolId::new(TURN_UNDEAD_POOL_ID),
            DailyCounter {
                spent,
                capacity: cap.max(spent),
            },
            PoolResetCadence::Daily,
        );
    }

    if d.level_in_class("Cleric") > 0 && crate::cleric_faith::active(d) {
        if let Some(polarity) = crate::cleric_faith::default_cleric_channel_polarity(d) {
            if let Ok(profile) =
                engine.pf1_channel_energy_profile_checked(d, polarity, &BTreeSet::new())
            {
                let pool_id = PoolId::new(CHANNEL_ENERGY_POOL_ID);
                let existing =
                    ledger_pool_counter(ledger, self_actor, &pool_id, profile.daily_uses);
                sync_ledger_pool(
                    ledger,
                    self_actor,
                    &pool_id,
                    DailyCounter {
                        spent: existing.spent,
                        capacity: profile.daily_uses.max(existing.spent),
                    },
                    PoolResetCadence::Daily,
                );
            }
        }
    }

    cease_prefixed_clocks(ledger, BOLSTER_UNDEAD_CLOCK_PREFIX)?;
    let mut bolsters_by_target = std::collections::BTreeMap::<String, (u32, u64)>::new();
    for bolster in &state.divine.necromancy.bolsters {
        if bolster.expires <= now {
            continue;
        }
        bolsters_by_target
            .entry(bolster.target.clone())
            .and_modify(|(hd, exp)| {
                *hd = (*hd).max(bolster.effective_hd);
                *exp = (*exp).max(bolster.expires);
            })
            .or_insert((bolster.effective_hd, bolster.expires));
    }
    for (target, (effective_hd, expires)) in bolsters_by_target {
        ledger
            .start_clock(StartClockRequest {
                actor: ActorId::new(target.as_str()),
                clock_id: bolster_undead_clock_id(&target),
                mechanism_id: MechanismId::new("divine:bolster_undead"),
                display_name: format!("Bolstered Undead (effective HD {effective_hd})"),
                concurrency: None,
                max_duration_rounds: Some(remaining_rounds(expires, now)),
                linger_rounds: 0,
                on_cease_conditions: Vec::new(),
                evict_ids: Vec::new(),
            })
            .map_err(ledger_error_to_engine_error)?;
    }

    clear_prefixed_conditions(ledger, TURNING_CONDITION_PREFIX);
    for (idx, cond) in state.scene.encounter.conditions.iter().enumerate() {
        let is_turning_cond = (cond.source == "Turn Undead" && cond.name == "turned")
            || (cond.source == "Rebuke Undead" && cond.name == "cowering");
        if !is_turning_cond || cond.remaining_seconds == Some(0) {
            continue;
        }
        let rounds = cond
            .remaining_seconds
            .map(|secs| remaining_rounds(u64::from(secs), 0));
        ledger
            .apply_condition(
                ActorId::new(cond.target.as_str()),
                format!("{TURNING_CONDITION_PREFIX}{idx}:{}", cond.name),
                ConditionId::new(cond.name.as_str()),
                cond.source.clone(),
                rounds,
            )
            .map_err(ledger_error_to_engine_error)?;
    }

    Ok(())
}

fn sync_druid_to_ledger(
    d: &CharacterDraft,
    state: &ClassPlay,
    ledger: &mut EncounterLedger,
    self_actor: &ActorId,
) -> EngineResult<()> {
    let now = state.scene.encounter.seconds;
    let druid_level = d.level_in_class("Druid");

    let (_, wild_cap) = crate::druid_actions::wild_shape_daily_limit(druid_level, false);
    let wild_spent = state
        .scene
        .resources
        .daily
        .get(WILD_SHAPE_MIRROR_KEY)
        .copied()
        .unwrap_or(0);
    if wild_cap > 0 || wild_spent > 0 {
        sync_ledger_pool(
            ledger,
            self_actor,
            &PoolId::new(WILD_SHAPE_POOL_ID),
            DailyCounter {
                spent: wild_spent,
                capacity: wild_cap.max(wild_spent),
            },
            PoolResetCadence::Daily,
        );
    }

    let (_, elem_cap) = crate::druid_actions::wild_shape_daily_limit(druid_level, true);
    let elem_spent = state
        .scene
        .resources
        .daily
        .get(ELEMENTAL_SHAPE_MIRROR_KEY)
        .copied()
        .unwrap_or(0);
    if elem_cap > 0 || elem_spent > 0 {
        sync_ledger_pool(
            ledger,
            self_actor,
            &PoolId::new(ELEMENTAL_SHAPE_POOL_ID),
            DailyCounter {
                spent: elem_spent,
                capacity: elem_cap.max(elem_spent),
            },
            PoolResetCadence::Daily,
        );
    }

    if let Some(shape) = state
        .divine
        .wild_shape
        .as_ref()
        .filter(|shape| shape.expires > now)
    {
        ledger
            .start_clock(StartClockRequest {
                actor: self_actor.clone(),
                clock_id: WILD_SHAPE_CLOCK_ID.to_string(),
                mechanism_id: MechanismId::new("druid:wild_shape"),
                display_name: format!("Wild Shape ({})", shape.form.name),
                concurrency: None,
                max_duration_rounds: Some(remaining_rounds(shape.expires, now)),
                linger_rounds: 0,
                on_cease_conditions: Vec::new(),
                evict_ids: Vec::new(),
            })
            .map_err(ledger_error_to_engine_error)?;
    } else {
        ledger
            .cease_clock(self_actor, WILD_SHAPE_CLOCK_ID)
            .map_err(ledger_error_to_engine_error)?;
    }

    if let Some(faces) = state
        .divine
        .thousand_faces
        .as_ref()
        .filter(|effect| effect.expires > now)
    {
        ledger
            .start_clock(StartClockRequest {
                actor: self_actor.clone(),
                clock_id: THOUSAND_FACES_CLOCK_ID.to_string(),
                mechanism_id: MechanismId::new("druid:thousand_faces"),
                display_name: "A Thousand Faces".to_string(),
                concurrency: None,
                max_duration_rounds: Some(remaining_rounds(faces.expires, now)),
                linger_rounds: 0,
                on_cease_conditions: Vec::new(),
                evict_ids: Vec::new(),
            })
            .map_err(ledger_error_to_engine_error)?;
    } else {
        ledger
            .cease_clock(self_actor, THOUSAND_FACES_CLOCK_ID)
            .map_err(ledger_error_to_engine_error)?;
    }

    if let Some(until) = d
        .encounter_ledger
        .druid_equipment_lockout_until()
        .filter(|until| *until > now)
    {
        let key = LockoutKey::self_only(self_actor.clone(), DRUID_PROHIBITED_ARMOR_LOCKOUT_KIND);
        let remaining = until.saturating_sub(now);
        let existing_exp = ledger
            .active_lockout(&key)
            .map(|entry| entry.expires_seconds)
            .unwrap_or(0);
        if until > existing_exp {
            let _ = record_lockout_seconds(
                ledger,
                key,
                remaining,
                "Druid 24-hour prohibited armor/shield lockout",
            )?;
        }
    }

    Ok(())
}

fn sync_domain_and_favored_soul_to_ledger(
    d: &CharacterDraft,
    state: &ClassPlay,
    ledger: &mut EncounterLedger,
    self_actor: &ActorId,
) -> EngineResult<()> {
    let now = state.scene.encounter.seconds;

    if state.divine.spontaneous_domain_casting.is_some()
        || state
            .scene
            .resources
            .daily
            .contains_key(SPONTANEOUS_DOMAIN_MIRROR_KEY)
    {
        let pool_id = PoolId::new(DOMAIN_SPONTANEOUS_POOL_ID);
        let ordinary_cap: u32 = state
            .divine
            .cleric_preparation_kinds
            .values()
            .fold(0u32, |acc, rec| acc.saturating_add(rec.ordinary));
        let mirror_spent = state
            .scene
            .resources
            .daily
            .get(SPONTANEOUS_DOMAIN_MIRROR_KEY)
            .copied()
            .unwrap_or(0);
        let existing = ledger_pool_counter(ledger, self_actor, &pool_id, ordinary_cap);
        let capacity = existing.capacity.max(ordinary_cap).max(mirror_spent);
        sync_ledger_pool(
            ledger,
            self_actor,
            &pool_id,
            DailyCounter {
                spent: mirror_spent.max(existing.spent),
                capacity: capacity.max(existing.spent),
            },
            PoolResetCadence::Daily,
        );
    }

    if state.divine.favored_soul_deitys_favor.is_some()
        || !state.divine.deity_favor_uses.is_empty()
        || state
            .scene
            .resources
            .daily
            .contains_key(DEITYS_FAVOR_MIRROR_KEY)
    {
        let pool_id = PoolId::new(FAVORED_SOUL_DEITYS_FAVOR_POOL_ID);
        let recorded_uses = u32::try_from(state.divine.deity_favor_uses.len()).unwrap_or(u32::MAX);
        let mirror_spent = state
            .scene
            .resources
            .daily
            .get(DEITYS_FAVOR_MIRROR_KEY)
            .copied()
            .unwrap_or(0)
            .max(recorded_uses);
        let existing = ledger_pool_counter(ledger, self_actor, &pool_id, mirror_spent);
        let spent = mirror_spent.max(existing.spent);
        sync_ledger_pool(
            ledger,
            self_actor,
            &pool_id,
            DailyCounter {
                spent,
                capacity: existing.capacity.max(spent),
            },
            PoolResetCadence::Daily,
        );
    }

    let mut staged = d.clone();
    staged.class_play = state.clone();
    let has_wings = match crate::favored_soul::flight(&staged) {
        Ok(Some(wings)) => !wings.load_prevents_flight,
        Ok(None) => false,
        Err(_) => d.level_in_class("Favored Soul") >= 17,
    };
    if has_wings {
        ledger
            .start_clock(StartClockRequest {
                actor: self_actor.clone(),
                clock_id: FAVORED_SOUL_WINGS_CLOCK_ID.to_string(),
                mechanism_id: MechanismId::new("favored_soul:wings"),
                display_name: "Favored Soul Wings".to_string(),
                concurrency: None,
                max_duration_rounds: None,
                linger_rounds: 0,
                on_cease_conditions: Vec::new(),
                evict_ids: Vec::new(),
            })
            .map_err(ledger_error_to_engine_error)?;
    } else {
        ledger
            .cease_clock(self_actor, FAVORED_SOUL_WINGS_CLOCK_ID)
            .map_err(ledger_error_to_engine_error)?;
    }

    cease_prefixed_clocks(ledger, DEITYS_FAVOR_CLOCK_PREFIX)?;
    for (target, pools) in &state.combat.combat_state.temporary {
        let target_actor = ActorId::new(target.as_str());
        if let Some(favor) = pools
            .get(DEITYS_FAVOR_TEMP_HP_KEY)
            .filter(|pool| pool.expires > now && pool.remaining > 0)
        {
            let rem_rounds = remaining_rounds(favor.expires, now);
            ledger
                .start_clock(StartClockRequest {
                    actor: target_actor.clone(),
                    clock_id: deitys_favor_clock_id(target),
                    mechanism_id: MechanismId::new("favored_soul:deitys_favor"),
                    display_name: format!("Deity's Favor (+{} temp HP)", favor.remaining),
                    concurrency: None,
                    max_duration_rounds: Some(rem_rounds),
                    linger_rounds: 0,
                    on_cease_conditions: Vec::new(),
                    evict_ids: Vec::new(),
                })
                .map_err(ledger_error_to_engine_error)?;
            let expires_round = ledger.clock.round.saturating_add(u64::from(rem_rounds));
            ledger
                .conditions
                .entry(target_actor)
                .or_default()
                .temp_hp_pools
                .insert(
                    DEITYS_FAVOR_TEMP_HP_KEY.to_string(),
                    TempHpEntry {
                        remaining: favor.remaining,
                        expires_round: Some(expires_round),
                    },
                );
        } else if let Some(entry) = ledger.conditions.get_mut(&target_actor) {
            entry.temp_hp_pools.remove(DEITYS_FAVOR_TEMP_HP_KEY);
        }
    }

    Ok(())
}

fn sync_paladin_pools(
    engine: &Engine,
    d: &CharacterDraft,
    state: &ClassPlay,
    ledger: &mut EncounterLedger,
    self_actor: &ActorId,
    level: u32,
) {
    let smite_cap = paladin_smite_daily_capacity(level);
    let smite_spent = state
        .scene
        .resources
        .daily
        .get(PALADIN_SMITE_MIRROR_KEY)
        .copied()
        .unwrap_or(0);
    if smite_cap > 0 || smite_spent > 0 {
        sync_ledger_pool(
            ledger,
            self_actor,
            &PoolId::new(PALADIN_SMITE_EVIL_POOL_ID),
            DailyCounter {
                spent: smite_spent,
                capacity: smite_cap.max(smite_spent),
            },
            PoolResetCadence::Daily,
        );
    }

    if let Ok(loh_pool) = engine.paladin_lay_on_hands_pool_checked(d) {
        let loh_spent = state
            .scene
            .resources
            .daily
            .get(PALADIN_LOH_MIRROR_KEY)
            .copied()
            .unwrap_or(loh_pool.spent);
        sync_ledger_pool(
            ledger,
            self_actor,
            &PoolId::new(PALADIN_LAY_ON_HANDS_POOL_ID),
            DailyCounter {
                spent: loh_spent,
                capacity: loh_pool.capacity.max(loh_spent),
            },
            PoolResetCadence::Daily,
        );
    }

    let disease_cap = paladin_remove_disease_weekly_capacity(level);
    let disease_spent = state
        .scene
        .resources
        .weekly
        .get(PALADIN_REMOVE_DISEASE_MIRROR_KEY)
        .copied()
        .unwrap_or(0);
    if disease_cap > 0 || disease_spent > 0 {
        sync_ledger_pool(
            ledger,
            self_actor,
            &PoolId::new(PALADIN_REMOVE_DISEASE_POOL_ID),
            DailyCounter {
                spent: disease_spent,
                capacity: disease_cap.max(disease_spent),
            },
            PoolResetCadence::Manual,
        );
    }

    let mount_call_spent = state
        .scene
        .resources
        .daily
        .get(PALADIN_CALL_MOUNT_MIRROR_KEY)
        .copied()
        .unwrap_or(0);
    if level >= 5 || mount_call_spent > 0 {
        sync_ledger_pool(
            ledger,
            self_actor,
            &PoolId::new(PALADIN_CALL_MOUNT_POOL_ID),
            DailyCounter {
                spent: mount_call_spent,
                capacity: u32::from(level >= 5).max(mount_call_spent),
            },
            PoolResetCadence::Daily,
        );
    }
}

/// Synchronize Paladin pools (Smite Evil, Lay on Hands, Remove Disease, Call Mount),
/// Smite Evil Table 4 relational mark, Special Mount Table 3 clock, and 30-day Special Mount
/// death Table 7 lockout from `ClassPlay` onto `EncounterLedger`.
pub fn sync_paladin_to_ledger(
    engine: &Engine,
    d: &CharacterDraft,
    state: &ClassPlay,
    ledger: &mut EncounterLedger,
) -> EngineResult<()> {
    let now = state.scene.encounter.seconds;
    sync_ledger_clock_from_seconds(ledger, now)?;
    let self_actor = ActorId::new("self");
    let level = d.level_in_class("Paladin");
    sync_paladin_pools(engine, d, state, ledger, &self_actor, level);

    let pending_smite = d
        .encounter_ledger
        .pending_smite_target()
        .map(str::to_string);
    ledger
        .relational_marks
        .retain(|key, _| !(key.source == self_actor && key.kind == SMITE_EVIL_MARK_KIND));
    if let Some(target) = pending_smite {
        let snapshot = engine.evaluate(d);
        let cha = snapshot
            .stats
            .get("CHA")
            .copied()
            .or_else(|| d.stats.get("CHA").copied())
            .unwrap_or(10);
        let cha_mod = (cha - 10).div_euclid(2).max(0);
        let dmg_bonus = i32::try_from(level).unwrap_or(i32::MAX);
        ledger
            .apply_relational_mark(ApplyMarkRequest {
                source: self_actor.clone(),
                kind: SMITE_EVIL_MARK_KIND.to_string(),
                target: ActorId::new(target.as_str()),
                mechanism_id: MechanismId::new("paladin:smite_evil"),
                duration_rounds: None,
                max_targets_per_source: 1,
                replace_oldest_on_exceed: false,
                bypass_dr: false,
                channel_deltas: vec![
                    ChannelDelta::new("attack.melee", "untyped", cha_mod),
                    ChannelDelta::new("damage.melee", "untyped", dmg_bonus),
                ],
                target_cooldown_hours: None,
            })
            .map_err(ledger_error_to_engine_error)?;
    }

    if let Some(mount) = state
        .companions
        .paladin_mount
        .as_ref()
        .filter(|m| m.absent_actor.is_none() && m.called_until.is_some_and(|until| until > now))
    {
        if let Some(until) = mount.called_until {
            ledger
                .start_clock(StartClockRequest {
                    actor: self_actor.clone(),
                    clock_id: PALADIN_MOUNT_CLOCK_ID.to_string(),
                    mechanism_id: MechanismId::new("paladin:call_special_mount"),
                    display_name: format!("Special Mount ({})", mount.actor_id),
                    concurrency: None,
                    max_duration_rounds: Some(remaining_rounds(until, now)),
                    linger_rounds: 0,
                    on_cease_conditions: Vec::new(),
                    evict_ids: Vec::new(),
                })
                .map_err(ledger_error_to_engine_error)?;
        }
    } else {
        ledger
            .cease_clock(&self_actor, PALADIN_MOUNT_CLOCK_ID)
            .map_err(ledger_error_to_engine_error)?;
    }

    for death in &state.companions.paladin_mount_deaths {
        let expires = death
            .seconds
            .saturating_add(PALADIN_MOUNT_DEATH_LOCKOUT_SECONDS);
        if expires > now {
            let key = LockoutKey::self_only(self_actor.clone(), PALADIN_MOUNT_DEATH_LOCKOUT_KIND);
            let existing_exp = ledger
                .active_lockout(&key)
                .map(|entry| entry.expires_seconds)
                .unwrap_or(0);
            if expires > existing_exp {
                let _ = record_lockout_seconds(
                    ledger,
                    key,
                    expires.saturating_sub(now),
                    format!(
                        "Paladin Special Mount ({}) 30-day death lockout",
                        death.actor_id
                    ),
                )?;
            }
        }
    }

    for target_id in state.scene.health.keys() {
        sync_ledger_hp_from_play(ledger, state, target_id);
    }

    Ok(())
}

/// Synchronize all divine encounter resources (Turn/Rebuke Undead, PF1 Channel Energy,
/// bolstered undead HD clocks, turning conditions, Druid Wild Shape / Thousand Faces /
/// prohibited-armor lockout, Spontaneous Domain Casting, Favored Soul Wings & Deity's Favor,
/// and Paladin Smite Evil / Lay on Hands / Remove Disease / Mount death lockout) onto
/// `EncounterLedger` without erasing unrelated ledger tables.
pub fn sync_divine_to_ledger(
    engine: &Engine,
    d: &CharacterDraft,
    state: &ClassPlay,
    ledger: &mut EncounterLedger,
) -> EngineResult<()> {
    let now = state.scene.encounter.seconds;
    sync_ledger_clock_from_seconds(ledger, now)?;
    let self_actor = ActorId::new("self");
    sync_turning_and_channel_to_ledger(engine, d, state, ledger, &self_actor)?;
    sync_druid_to_ledger(d, state, ledger, &self_actor)?;
    sync_domain_and_favored_soul_to_ledger(d, state, ledger, &self_actor)?;
    sync_paladin_to_ledger(engine, d, state, ledger)?;
    Ok(())
}

fn spend_or_sync_custom_daily_pool(
    ledger: &mut EncounterLedger,
    state: &mut ClassPlay,
    pool_id: &PoolId,
    mirror_key: &str,
    default_capacity: u32,
) -> EngineResult<DailyCounter> {
    let self_actor = ActorId::new("self");
    let key = PoolKey::new(self_actor.clone(), pool_id.clone());
    let counter = if ledger.pools.contains_key(&key) {
        let existing = ledger_pool_counter(ledger, &self_actor, pool_id, default_capacity);
        let (_, after) = spend_ledger_pool(
            ledger,
            LedgerPoolSpendRequest {
                actor: &self_actor,
                pool_id,
                capacity: existing.capacity,
                amount: 1,
                cadence: PoolResetCadence::Daily,
                clamp_to_remaining: false,
            },
        )?;
        after
    } else {
        let prior = state
            .scene
            .resources
            .daily
            .get(mirror_key)
            .copied()
            .unwrap_or(0);
        let next_spent = prior
            .checked_add(1)
            .ok_or_else(|| EngineError::overflow("Divine daily pool counter overflow"))?;
        let counter = DailyCounter {
            spent: next_spent,
            capacity: default_capacity.max(next_spent),
        };
        sync_ledger_pool(
            ledger,
            &self_actor,
            pool_id,
            counter,
            PoolResetCadence::Daily,
        );
        counter
    };
    state
        .scene
        .resources
        .daily
        .insert(mirror_key.to_string(), counter.spent);
    Ok(counter)
}

impl Engine {
    /// Project all divine pools, clocks, relational marks, lockouts, and conditions from
    /// `d.class_play` onto `d.encounter_ledger`.
    pub fn sync_divine_encounter_ledger(
        &self,
        d: &CharacterDraft,
    ) -> EngineResult<EncounterLedger> {
        let mut ledger = d.encounter_ledger.clone();
        sync_divine_to_ledger(self, d, &d.class_play, &mut ledger)?;
        Ok(ledger)
    }

    /// Project Paladin pools, Smite Evil relational mark, Special Mount clock, and 30-day
    /// Special Mount death lockout from `d.class_play` onto `d.encounter_ledger`.
    pub fn sync_paladin_encounter_ledger(
        &self,
        d: &CharacterDraft,
    ) -> EngineResult<EncounterLedger> {
        let mut ledger = d.encounter_ledger.clone();
        sync_paladin_to_ledger(self, d, &d.class_play, &mut ledger)?;
        Ok(ledger)
    }

    /// Bolster undead while enforcing `EncounterLedger` Table 2 turning pool limits
    /// authoritatively and syncing Table 3 bolstered-HD clocks.
    pub fn bolster_undead_with_ledger(
        &self,
        d: &CharacterDraft,
        ledger: &EncounterLedger,
        roll: u32,
        targets: &[String],
        recipients_adjudicated: bool,
    ) -> EngineResult<DivineLedgerOutcome> {
        let mut next_ledger = ledger.clone();
        sync_ledger_clock_from_seconds(&mut next_ledger, d.class_play.scene.encounter.seconds)?;
        let self_actor = ActorId::new("self");
        let pool_id = PoolId::new(TURN_UNDEAD_POOL_ID);
        let ledger_spent = require_ledger_pool_available(
            &next_ledger,
            &self_actor,
            &pool_id,
            "No rebuking uses remain",
        )?;
        let mut staged = d.clone();
        if let Some(spent) = ledger_spent {
            staged.class_play.scene.resources.turning_spent =
                staged.class_play.scene.resources.turning_spent.max(spent);
        }
        let play = self.bolster_undead(&staged, roll, targets, recipients_adjudicated)?;
        sync_divine_to_ledger(self, &staged, &play.state, &mut next_ledger)?;
        let pool = Some(ledger_pool_counter(&next_ledger, &self_actor, &pool_id, 0));
        Ok(DivineLedgerOutcome {
            play,
            ledger: next_ledger,
            pool,
        })
    }

    /// Dispel undead turning while enforcing `EncounterLedger` Table 2 turning pool limits
    /// authoritatively and clearing dispelled Table 8 `turned` conditions.
    pub fn dispel_undead_turning_with_ledger(
        &self,
        d: &CharacterDraft,
        ledger: &EncounterLedger,
        check: u32,
        dice: [u32; 2],
    ) -> EngineResult<DivineLedgerOutcome> {
        let mut next_ledger = ledger.clone();
        sync_ledger_clock_from_seconds(&mut next_ledger, d.class_play.scene.encounter.seconds)?;
        let self_actor = ActorId::new("self");
        let pool_id = PoolId::new(TURN_UNDEAD_POOL_ID);
        let ledger_spent = require_ledger_pool_available(
            &next_ledger,
            &self_actor,
            &pool_id,
            "No rebuking uses remain",
        )?;
        let turned_before: BTreeSet<String> = d
            .class_play
            .scene
            .encounter
            .conditions
            .iter()
            .filter(|c| c.source == "Turn Undead" && c.name == "turned")
            .map(|c| c.target.clone())
            .collect();
        let mut staged = d.clone();
        if let Some(spent) = ledger_spent {
            staged.class_play.scene.resources.turning_spent =
                staged.class_play.scene.resources.turning_spent.max(spent);
        }
        let play = self.dispel_undead_turning(&staged, check, dice)?;
        let turned_after: BTreeSet<String> = play
            .state
            .scene
            .encounter
            .conditions
            .iter()
            .filter(|c| c.source == "Turn Undead" && c.name == "turned")
            .map(|c| c.target.clone())
            .collect();
        for dispelled in turned_before.difference(&turned_after) {
            next_ledger.remove_condition(
                &ActorId::new(dispelled.as_str()),
                &ConditionId::new("turned"),
            );
        }
        sync_divine_to_ledger(self, &staged, &play.state, &mut next_ledger)?;
        let pool = Some(ledger_pool_counter(&next_ledger, &self_actor, &pool_id, 0));
        Ok(DivineLedgerOutcome {
            play,
            ledger: next_ledger,
            pool,
        })
    }

    /// Start Druid Wild Shape while authoritatively enforcing `EncounterLedger` Table 7
    /// prohibited-armor lockout and Table 2 Wild Shape / Elemental Shape daily pools, then
    /// starting the Table 3 Wild Shape clock.
    pub fn start_wild_shape_with_ledger(
        &self,
        d: &CharacterDraft,
        ledger: &EncounterLedger,
        form: WildShapeForm,
    ) -> EngineResult<DivineLedgerOutcome> {
        let mut next_ledger = ledger.clone();
        sync_ledger_clock_from_seconds(&mut next_ledger, d.class_play.scene.encounter.seconds)?;
        let self_actor = ActorId::new("self");
        require_no_druid_armor_lockout(&next_ledger, &self_actor)?;
        let elemental = form.kind.elemental();
        let (pool_id, mirror_key) = if elemental {
            (
                PoolId::new(ELEMENTAL_SHAPE_POOL_ID),
                ELEMENTAL_SHAPE_MIRROR_KEY,
            )
        } else {
            (PoolId::new(WILD_SHAPE_POOL_ID), WILD_SHAPE_MIRROR_KEY)
        };
        let ledger_spent = require_ledger_pool_available(
            &next_ledger,
            &self_actor,
            &pool_id,
            "No uses remain in this Wild Shape daily pool",
        )?;
        let mut staged = d.clone();
        if let Some(spent) = ledger_spent {
            let entry = staged
                .class_play
                .scene
                .resources
                .daily
                .entry(mirror_key.to_string())
                .or_default();
            *entry = (*entry).max(spent);
        }
        let play = self.start_wild_shape(&staged, form)?;
        sync_divine_to_ledger(self, &staged, &play.state, &mut next_ledger)?;
        let pool = Some(ledger_pool_counter(&next_ledger, &self_actor, &pool_id, 0));
        Ok(DivineLedgerOutcome {
            play,
            ledger: next_ledger,
            pool,
        })
    }

    /// End Druid Wild Shape while enforcing `EncounterLedger` Table 7 lockout and Table 3
    /// Wild Shape clock state, ceasing the Table 3 clock upon reversion.
    pub fn end_wild_shape_with_ledger(
        &self,
        d: &CharacterDraft,
        ledger: &EncounterLedger,
    ) -> EngineResult<DivineLedgerOutcome> {
        let mut next_ledger = ledger.clone();
        sync_ledger_clock_from_seconds(&mut next_ledger, d.class_play.scene.encounter.seconds)?;
        let self_actor = ActorId::new("self");
        require_no_druid_armor_lockout(&next_ledger, &self_actor)?;
        let clock_key = pcgen_core::encounter_ledger::ClockInstanceKey::new(
            self_actor.clone(),
            WILD_SHAPE_CLOCK_ID,
        );
        if next_ledger.sustained_clocks.contains_key(&clock_key)
            && !is_wild_shape_active_in_ledger(&next_ledger, &self_actor)
        {
            return Err(EngineError::rule_failure(
                "No active Wild Shape is recorded in EncounterLedger",
            ));
        }
        let play = self.end_wild_shape(d)?;
        sync_divine_to_ledger(self, d, &play.state, &mut next_ledger)?;
        let pool = next_ledger
            .pools
            .get(&PoolKey::new(self_actor, PoolId::new(WILD_SHAPE_POOL_ID)))
            .map(DailyCounter::from_pool_state);
        Ok(DivineLedgerOutcome {
            play,
            ledger: next_ledger,
            pool,
        })
    }

    /// Activate Druid *A Thousand Faces* while enforcing Table 7 prohibited-armor lockout
    /// and Table 3 Wild Shape natural-form exclusivity, starting the Table 3 clock.
    pub fn change_thousand_faces_with_ledger(
        &self,
        d: &CharacterDraft,
        ledger: &EncounterLedger,
        appearance: ThousandFacesAppearance,
    ) -> EngineResult<DivineLedgerOutcome> {
        let mut next_ledger = ledger.clone();
        sync_ledger_clock_from_seconds(&mut next_ledger, d.class_play.scene.encounter.seconds)?;
        let self_actor = ActorId::new("self");
        require_no_druid_armor_lockout(&next_ledger, &self_actor)?;
        if is_wild_shape_active_in_ledger(&next_ledger, &self_actor) {
            return Err(EngineError::rule_failure(
                "A Thousand Faces requires Druid 13 and the natural form",
            ));
        }
        let play = self.change_thousand_faces(d, appearance)?;
        sync_divine_to_ledger(self, d, &play.state, &mut next_ledger)?;
        Ok(DivineLedgerOutcome {
            play,
            ledger: next_ledger,
            pool: None,
        })
    }

    /// End Druid *A Thousand Faces* while enforcing Table 7 lockout and Table 3 clock state,
    /// ceasing the Table 3 clock upon voluntary restoration.
    pub fn end_thousand_faces_with_ledger(
        &self,
        d: &CharacterDraft,
        ledger: &EncounterLedger,
    ) -> EngineResult<DivineLedgerOutcome> {
        let mut next_ledger = ledger.clone();
        sync_ledger_clock_from_seconds(&mut next_ledger, d.class_play.scene.encounter.seconds)?;
        let self_actor = ActorId::new("self");
        require_no_druid_armor_lockout(&next_ledger, &self_actor)?;
        if is_wild_shape_active_in_ledger(&next_ledger, &self_actor) {
            return Err(EngineError::rule_failure(
                "Voluntary A Thousand Faces alteration requires Druid 13 in natural form",
            ));
        }
        let clock_key = pcgen_core::encounter_ledger::ClockInstanceKey::new(
            self_actor.clone(),
            THOUSAND_FACES_CLOCK_ID,
        );
        if next_ledger.sustained_clocks.contains_key(&clock_key)
            && !is_thousand_faces_active_in_ledger(&next_ledger, &self_actor)
        {
            return Err(EngineError::rule_failure(
                "No active A Thousand Faces alteration is recorded in EncounterLedger",
            ));
        }
        let play = self.end_thousand_faces(d)?;
        sync_divine_to_ledger(self, d, &play.state, &mut next_ledger)?;
        Ok(DivineLedgerOutcome {
            play,
            ledger: next_ledger,
            pool: None,
        })
    }

    /// Cast a Cleric Spontaneous Domain spell while authoritatively enforcing and advancing
    /// the Table 2 Spontaneous Domain Casting pool in `EncounterLedger`.
    pub fn cast_spontaneous_domain_with_ledger(
        &self,
        d: &CharacterDraft,
        ledger: &EncounterLedger,
        request: &CastRequest,
        sacrifice: &str,
        source: &str,
    ) -> EngineResult<DivineLedgerOutcome> {
        let mut next_ledger = ledger.clone();
        sync_ledger_clock_from_seconds(&mut next_ledger, d.class_play.scene.encounter.seconds)?;
        let self_actor = ActorId::new("self");
        let pool_id = PoolId::new(DOMAIN_SPONTANEOUS_POOL_ID);
        let _ = require_ledger_pool_available(
            &next_ledger,
            &self_actor,
            &pool_id,
            "No daily Spontaneous Domain Casting uses remain in EncounterLedger",
        )?;
        let mut play = self.cast_spontaneous_domain(d, request, sacrifice, source)?;
        let ordinary_cap: u32 = play
            .state
            .divine
            .cleric_preparation_kinds
            .values()
            .fold(0u32, |acc, rec| acc.saturating_add(rec.ordinary));
        let pool = spend_or_sync_custom_daily_pool(
            &mut next_ledger,
            &mut play.state,
            &pool_id,
            SPONTANEOUS_DOMAIN_MIRROR_KEY,
            ordinary_cap,
        )?;
        sync_divine_to_ledger(self, d, &play.state, &mut next_ledger)?;
        Ok(DivineLedgerOutcome {
            play,
            ledger: next_ledger,
            pool: Some(pool),
        })
    }

    /// Apply Favored Soul *Deity's Favor* while authoritatively enforcing its Table 2 pool
    /// and synchronizing Table 3 recipient clocks, Favored Soul Wings clock, and Table 8
    /// temporary HP buffers onto `EncounterLedger`.
    pub fn apply_deitys_favor_with_ledger(
        &self,
        d: &CharacterDraft,
        ledger: &EncounterLedger,
        casting: &str,
        targets: BTreeSet<String>,
        source: &str,
    ) -> EngineResult<DivineLedgerOutcome> {
        let mut next_ledger = ledger.clone();
        sync_ledger_clock_from_seconds(&mut next_ledger, d.class_play.scene.encounter.seconds)?;
        let self_actor = ActorId::new("self");
        let pool_id = PoolId::new(FAVORED_SOUL_DEITYS_FAVOR_POOL_ID);
        let _ = require_ledger_pool_available(
            &next_ledger,
            &self_actor,
            &pool_id,
            "No daily Deity's Favor uses remain in EncounterLedger",
        )?;
        let mut play = self.apply_deitys_favor(d, casting, targets, source)?;
        let recorded = u32::try_from(play.state.divine.deity_favor_uses.len()).unwrap_or(u32::MAX);
        let pool = spend_or_sync_custom_daily_pool(
            &mut next_ledger,
            &mut play.state,
            &pool_id,
            DEITYS_FAVOR_MIRROR_KEY,
            recorded,
        )?;
        sync_divine_to_ledger(self, d, &play.state, &mut next_ledger)?;
        Ok(DivineLedgerOutcome {
            play,
            ledger: next_ledger,
            pool: Some(pool),
        })
    }

    /// Declare 3.5e Paladin Smite Evil while authoritatively enforcing `EncounterLedger`
    /// Table 2 Smite Evil daily pool limits and Table 4 single-target relational mark
    /// exclusivity, then recording the Smite Evil mark in Table 4.
    pub fn declare_smite_evil_with_ledger(
        &self,
        d: &CharacterDraft,
        ledger: &EncounterLedger,
        target: &str,
    ) -> EngineResult<DivineLedgerOutcome> {
        let mut next_ledger = ledger.clone();
        sync_ledger_clock_from_seconds(&mut next_ledger, d.class_play.scene.encounter.seconds)?;
        let self_actor = ActorId::new("self");
        let pool_id = PoolId::new(PALADIN_SMITE_EVIL_POOL_ID);
        let ledger_spent = require_ledger_pool_available(
            &next_ledger,
            &self_actor,
            &pool_id,
            "No Smite Evil uses remain",
        )?;
        if active_smite_evil_target(&next_ledger, &self_actor).is_some() {
            return Err(EngineError::rule_failure("A smite is already declared"));
        }
        let mut staged = d.clone();
        if let Some(spent) = ledger_spent {
            let entry = staged
                .class_play
                .scene
                .resources
                .daily
                .entry(PALADIN_SMITE_MIRROR_KEY.to_string())
                .or_default();
            *entry = (*entry).max(spent);
        }
        let play = self.declare_smite_evil(&staged, target)?;
        if let Some(updated) = &play.ledger {
            staged.encounter_ledger = updated.clone();
        }
        sync_paladin_to_ledger(self, &staged, &play.state, &mut next_ledger)?;
        let pool = Some(ledger_pool_counter(
            &next_ledger,
            &self_actor,
            &pool_id,
            paladin_smite_daily_capacity(staged.level_in_class("Paladin")),
        ));
        Ok(DivineLedgerOutcome {
            play,
            ledger: next_ledger,
            pool,
        })
    }

    /// Invoke Paladin *Remove Disease* while authoritatively enforcing the weekly Table 2
    /// pool in `EncounterLedger`, mirroring weekly spend back to `ClassPlay`, and clearing
    /// Table 8 `"diseased"` conditions on cured targets.
    pub fn paladin_remove_disease_with_ledger(
        &self,
        d: &CharacterDraft,
        ledger: &EncounterLedger,
        request: PaladinRemoveDiseaseRequest<'_>,
    ) -> EngineResult<DivineLedgerOutcome> {
        let mut next_ledger = ledger.clone();
        sync_ledger_clock_from_seconds(&mut next_ledger, d.class_play.scene.encounter.seconds)?;
        let self_actor = ActorId::new("self");
        let pool_id = PoolId::new(PALADIN_REMOVE_DISEASE_POOL_ID);
        let ledger_spent = require_ledger_pool_available(
            &next_ledger,
            &self_actor,
            &pool_id,
            "No weekly Remove Disease uses remain",
        )?;
        let mut staged = d.clone();
        if let Some(spent) = ledger_spent {
            let entry = staged
                .class_play
                .scene
                .resources
                .weekly
                .entry(PALADIN_REMOVE_DISEASE_MIRROR_KEY.to_string())
                .or_default();
            *entry = (*entry).max(spent);
        }
        let had_disease_before = staged
            .class_play
            .divine
            .necromancy
            .diseases
            .iter()
            .any(|case| case.target == request.target);
        let play = self.paladin_remove_disease_with_environment(&staged, request)?;
        sync_paladin_to_ledger(self, &staged, &play.state, &mut next_ledger)?;
        let still_diseased = play
            .state
            .divine
            .necromancy
            .diseases
            .iter()
            .any(|case| case.target == request.target);
        if had_disease_before && play.success && !still_diseased {
            next_ledger
                .remove_condition(&ActorId::new(request.target), &ConditionId::new("diseased"));
        }
        let pool = Some(ledger_pool_counter(
            &next_ledger,
            &self_actor,
            &pool_id,
            paladin_remove_disease_weekly_capacity(staged.level_in_class("Paladin")),
        ));
        Ok(DivineLedgerOutcome {
            play,
            ledger: next_ledger,
            pool,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pcgen_core::{
        class_play::{
            CombatFacts, HitPoints, PaladinMountDeath, SceneActor, SpellDefenses, TargetBody,
            TargetPath,
        },
        druid::{
            ShapeAnatomy, ShapeKind, ShapeMovement, ShapeMovementMode, ShapePhysicalScores,
            ShapeSize,
        },
        necromancy::{AfflictedActor, AfflictionOrigin, DiseaseCase, DiseaseRule},
        AdvancementFrame,
    };
    use std::collections::BTreeMap;

    fn living_actor(x: i32, y: i32, allied: bool) -> SceneActor {
        SceneActor {
            body: TargetBody::Living,
            creature_type: "Humanoid".into(),
            dead: false,
            allied,
            willing: allied,
            unconscious: false,
            x,
            y,
            space: 1,
            touch_reach_feet: 5,
            path: TargetPath::Clear,
        }
    }

    fn undead_actor(x: i32, y: i32) -> SceneActor {
        SceneActor {
            body: TargetBody::Undead,
            creature_type: "Undead".into(),
            dead: false,
            allied: false,
            willing: false,
            unconscious: false,
            x,
            y,
            space: 1,
            touch_reach_feet: 5,
            path: TargetPath::Clear,
        }
    }

    fn class_draft(class_id: &str, level: u32, alignment: &str, cha: i32) -> CharacterDraft {
        let mut d = CharacterDraft {
            race_id: "Human".into(),
            alignment: alignment.into(),
            ..CharacterDraft::default()
        };
        for (stat, val) in [
            ("STR", 14),
            ("DEX", 12),
            ("CON", 14),
            ("INT", 10),
            ("WIS", 16),
            ("CHA", cha),
        ] {
            d.stats.insert(stat.into(), val);
        }
        for lvl in 1..=level {
            d.advancement
                .push(AdvancementFrame::single(lvl, class_id, lvl, 8, 0));
        }
        d.class_play
            .scene
            .actors
            .insert("self".into(), living_actor(0, 0, true));
        d.class_play.scene.health.insert(
            "self".into(),
            HitPoints {
                current: 40,
                maximum: 50,
                temporary: 0,
                stable: true,
            },
        );
        d
    }

    fn wolf_form() -> WildShapeForm {
        WildShapeForm {
            natural_attacks: Vec::new(),
            movement: Some(ShapeMovement {
                speeds: BTreeMap::from([(ShapeMovementMode::Walk, 50)]),
                flight_maneuverability: None,
            }),
            anatomy: Some(ShapeAnatomy {
                aquatic: false,
                intelligible_speech: false,
                humanlike_hands: false,
                can_use_trigger_items: false,
                natural_armor: 2,
                reach_feet: 5,
            }),
            physical: Some(ShapePhysicalScores {
                strength: 13,
                dexterity: 15,
                constitution: 15,
            }),
            name: "Wolf".into(),
            source: "SRD Wolf".into(),
            kind: ShapeKind::Animal,
            size: ShapeSize::Medium,
            hit_dice: 2,
            familiar: true,
            templated: false,
        }
    }

    #[test]
    fn turning_bolster_and_dispel_converge_pools_clocks_and_conditions_authoritatively() {
        let engine = Engine::new(pcgen_test_support::official_pack().clone());
        let mut cleric = class_draft("Cleric", 4, "NE", 14);
        cleric
            .class_play
            .scene
            .actors
            .insert("zombie".into(), undead_actor(10, 0));
        cleric.class_play.scene.encounter.combat.insert(
            "zombie".into(),
            CombatFacts {
                fear_immune: true,
                touch_ac: 10,
                hit_dice: 3,
                intelligence: 0,
                sense_motive: 0,
                base_attack_bonus: 1,
            },
        );
        cleric
            .class_play
            .divine
            .necromancy
            .actors
            .insert("zombie".into(), AfflictedActor::default());

        let ledger = EncounterLedger::new();
        let bolstered = match engine.bolster_undead_with_ledger(
            &cleric,
            &ledger,
            18,
            &["zombie".to_string()],
            true,
        ) {
            Ok(out) => out,
            Err(err) => panic!("bolster_undead_with_ledger failed: {err}"),
        };
        assert_eq!(bolstered.play.state.scene.resources.turning_spent, 1);
        assert!(is_undead_bolstered_in_ledger(
            &bolstered.ledger,
            &ActorId::new("zombie")
        ));
        assert_eq!(bolstered.pool.map(|p| (p.spent, p.capacity)), Some((1, 5)));

        // Import an external turning condition and dispel it via ledger-backed dispel.
        let mut after_bolster = cleric.clone();
        after_bolster.class_play = bolstered.play.state;
        after_bolster
            .class_play
            .scene
            .actors
            .insert("rival".into(), living_actor(15, 0, false));
        let ext = match engine.record_external_undead_turning(
            &after_bolster,
            "rival",
            "zombie",
            10,
            60,
            "Rival Cleric turn",
        ) {
            Ok(res) => res,
            Err(err) => panic!("record_external_undead_turning failed: {err}"),
        };
        after_bolster.class_play = ext.state;
        let mut synced = bolstered.ledger.clone();
        assert!(sync_divine_to_ledger(
            &engine,
            &after_bolster,
            &after_bolster.class_play,
            &mut synced
        )
        .is_ok());
        assert!(
            synced.has_effective_condition(&ActorId::new("zombie"), &ConditionId::new("turned"))
        );

        let dispelled =
            match engine.dispel_undead_turning_with_ledger(&after_bolster, &synced, 18, [6, 6]) {
                Ok(out) => out,
                Err(err) => panic!("dispel_undead_turning_with_ledger failed: {err}"),
            };
        assert_eq!(dispelled.play.state.scene.resources.turning_spent, 2);
        assert_eq!(dispelled.pool.map(|p| (p.spent, p.capacity)), Some((2, 5)));
        assert!(!dispelled
            .ledger
            .has_effective_condition(&ActorId::new("zombie"), &ConditionId::new("turned")));

        // Authoritative check: even if ClassPlay mirror turning_spent is cleared to 0,
        // an exhausted EncounterLedger pool still blocks bolster & dispel.
        let mut exhausted_ledger = dispelled.ledger.clone();
        sync_ledger_pool(
            &mut exhausted_ledger,
            &ActorId::new("self"),
            &PoolId::new(TURN_UNDEAD_POOL_ID),
            DailyCounter {
                spent: 5,
                capacity: 5,
            },
            PoolResetCadence::Daily,
        );
        let mut cleared_mirror = after_bolster.clone();
        cleared_mirror.class_play.scene.resources.turning_spent = 0;
        assert!(matches!(
            engine.bolster_undead_with_ledger(
                &cleared_mirror,
                &exhausted_ledger,
                15,
                &["zombie".to_string()],
                true
            ),
            Err(EngineError::RuleFailure(_))
        ));
        assert!(matches!(
            engine.dispel_undead_turning_with_ledger(
                &cleared_mirror,
                &exhausted_ledger,
                15,
                [4, 4]
            ),
            Err(EngineError::RuleFailure(_))
        ));
    }

    #[test]
    fn druid_wild_shape_thousand_faces_and_armor_lockout_are_ledger_authoritative() {
        let engine = Engine::new(pcgen_test_support::official_pack().clone());
        let mut druid = class_draft("Druid", 13, "N", 12);
        let ledger = EncounterLedger::new();

        let shaped = match engine.start_wild_shape_with_ledger(&druid, &ledger, wolf_form()) {
            Ok(out) => out,
            Err(err) => panic!("start_wild_shape_with_ledger failed: {err}"),
        };
        assert_eq!(shaped.pool.map(|p| (p.spent, p.capacity)), Some((1, 4)));
        assert!(is_wild_shape_active_in_ledger(
            &shaped.ledger,
            &ActorId::new("self")
        ));

        // Even if ClassPlay wild_shape is cleared, EncounterLedger's active Wild Shape clock
        // still blocks A Thousand Faces.
        let appearance = ThousandFacesAppearance {
            description: "Weathered traveler".into(),
            height_change_inches: -4,
            same_body_type: true,
            used_as_disguise: true,
        };
        assert!(matches!(
            engine.change_thousand_faces_with_ledger(&druid, &shaped.ledger, appearance.clone()),
            Err(EngineError::RuleFailure(_))
        ));

        druid.class_play = shaped.play.state;
        let reverted = match engine.end_wild_shape_with_ledger(&druid, &shaped.ledger) {
            Ok(out) => out,
            Err(err) => panic!("end_wild_shape_with_ledger failed: {err}"),
        };
        assert!(!is_wild_shape_active_in_ledger(
            &reverted.ledger,
            &ActorId::new("self")
        ));

        druid.class_play = reverted.play.state;
        let disguised =
            match engine.change_thousand_faces_with_ledger(&druid, &reverted.ledger, appearance) {
                Ok(out) => out,
                Err(err) => panic!("change_thousand_faces_with_ledger failed: {err}"),
            };
        assert!(is_thousand_faces_active_in_ledger(
            &disguised.ledger,
            &ActorId::new("self")
        ));

        druid.class_play = disguised.play.state;
        let restored = match engine.end_thousand_faces_with_ledger(&druid, &disguised.ledger) {
            Ok(out) => out,
            Err(err) => panic!("end_thousand_faces_with_ledger failed: {err}"),
        };
        assert!(!is_thousand_faces_active_in_ledger(
            &restored.ledger,
            &ActorId::new("self")
        ));

        // Prohibited armor 24-hour Table 7 lockout blocks Wild Shape even if ClassPlay clears it.
        druid.class_play = restored.play.state;
        let worn = match engine.record_druid_prohibited_equipment(&druid, true) {
            Ok(res) => res,
            Err(err) => panic!("record prohibited armor on failed: {err}"),
        };
        druid.class_play = worn.state;
        let removed = match engine.record_druid_prohibited_equipment(&druid, false) {
            Ok(res) => res,
            Err(err) => panic!("record prohibited armor off failed: {err}"),
        };
        removed.apply_to(&mut druid);
        let locked_ledger = match engine.sync_divine_encounter_ledger(&druid) {
            Ok(l) => l,
            Err(err) => panic!("sync_divine_encounter_ledger failed: {err}"),
        };
        assert!(is_druid_armor_locked_out(
            &locked_ledger,
            &ActorId::new("self")
        ));

        let mut cleared_lockout_mirror = druid.clone();
        cleared_lockout_mirror
            .encounter_ledger
            .set_druid_equipment_lockout_until(None);
        assert!(matches!(
            engine.start_wild_shape_with_ledger(
                &cleared_lockout_mirror,
                &locked_ledger,
                wolf_form()
            ),
            Err(EngineError::RuleFailure(_))
        ));

        // Exhausted Wild Shape Table 2 pool blocks even with cleared ClassPlay daily map.
        let mut exhausted = restored.ledger.clone();
        sync_ledger_pool(
            &mut exhausted,
            &ActorId::new("self"),
            &PoolId::new(WILD_SHAPE_POOL_ID),
            DailyCounter {
                spent: 4,
                capacity: 4,
            },
            PoolResetCadence::Daily,
        );
        let mut fresh_druid = class_draft("Druid", 13, "N", 12);
        fresh_druid.class_play.scene.resources.daily.clear();
        assert!(matches!(
            engine.start_wild_shape_with_ledger(&fresh_druid, &exhausted, wolf_form()),
            Err(EngineError::RuleFailure(_))
        ));
    }

    #[test]
    fn paladin_smite_evil_remove_disease_and_mount_death_lockout_converge_to_ledger() {
        let engine = Engine::new(pcgen_test_support::official_pack().clone());
        let mut paladin = class_draft("Paladin", 6, "LG", 16);
        paladin.class_play.scene.encounter.combat.insert(
            "self".into(),
            CombatFacts {
                fear_immune: true,
                touch_ac: 10,
                hit_dice: 6,
                intelligence: 10,
                sense_motive: 0,
                base_attack_bonus: 6,
            },
        );
        paladin
            .class_play
            .scene
            .actors
            .insert("foe".into(), living_actor(1, 0, false));
        paladin
            .class_play
            .scene
            .actor_evil
            .insert("foe".into(), true);
        paladin
            .class_play
            .scene
            .actors
            .insert("ally".into(), living_actor(1, 0, true));
        paladin.class_play.scene.protections.insert(
            "ally".into(),
            pcgen_core::class_play::Protections::default(),
        );
        paladin.class_play.scene.defenses.insert(
            "ally".into(),
            SpellDefenses {
                fortitude: 2,
                reflex: 2,
                will: 2,
                spell_resistance: 0,
            },
        );
        paladin
            .class_play
            .divine
            .necromancy
            .diseases
            .push(DiseaseCase {
                remove_disease_minimum: None,
                origin: AfflictionOrigin::Ordinary,
                origin_source: "Test disease".into(),
                target: "ally".into(),
                rule: DiseaseRule {
                    name: "Filth Fever".into(),
                    dc: 12,
                    damage: BTreeMap::from([("DEX".into(), 3)]),
                    blindness: false,
                    drain: false,
                },
                due: 86_400,
                successes: 0,
            });

        let mut ledger = EncounterLedger::new();
        assert!(ledger
            .apply_condition(
                ActorId::new("ally"),
                "cond:diseased".into(),
                ConditionId::new("diseased"),
                "Filth Fever".into(),
                None,
            )
            .is_ok());

        let smite = match engine.declare_smite_evil_with_ledger(&paladin, &ledger, "foe") {
            Ok(out) => out,
            Err(err) => panic!("declare_smite_evil_with_ledger failed: {err}"),
        };
        assert_eq!(
            active_smite_evil_target(&smite.ledger, &ActorId::new("self")),
            Some(ActorId::new("foe"))
        );
        assert_eq!(smite.pool.map(|p| (p.spent, p.capacity)), Some((0, 2)));

        // Authoritative Table 4 mark prevents re-declaring Smite even if ClassPlay mirror cleared.
        assert!(matches!(
            engine.declare_smite_evil_with_ledger(&paladin, &smite.ledger, "foe"),
            Err(EngineError::RuleFailure(_))
        ));

        // Authoritative Table 2 Smite pool prevents declaring when exhausted in ledger.
        let mut exhausted_smite = EncounterLedger::new();
        sync_ledger_pool(
            &mut exhausted_smite,
            &ActorId::new("self"),
            &PoolId::new(PALADIN_SMITE_EVIL_POOL_ID),
            DailyCounter {
                spent: 2,
                capacity: 2,
            },
            PoolResetCadence::Daily,
        );
        assert!(matches!(
            engine.declare_smite_evil_with_ledger(&paladin, &exhausted_smite, "foe"),
            Err(EngineError::RuleFailure(_))
        ));

        // Remove Disease spends weekly Manual pool, clears Table 8 diseased condition,
        // and enforces weekly exhaustion even if ClassPlay weekly map is cleared.
        let cured = match engine.paladin_remove_disease_with_ledger(
            &paladin,
            &smite.ledger,
            PaladinRemoveDiseaseRequest {
                target: "ally",
                threats_resolved: true,
                save_waived: true,
                ..PaladinRemoveDiseaseRequest::default()
            },
        ) {
            Ok(out) => out,
            Err(err) => panic!("paladin_remove_disease_with_ledger failed: {err}"),
        };
        assert_eq!(cured.pool.map(|p| (p.spent, p.capacity)), Some((1, 1)));
        assert_eq!(
            cured.play.state.scene.resources.weekly["paladin_remove_disease"],
            1
        );
        assert!(!cured
            .ledger
            .has_effective_condition(&ActorId::new("ally"), &ConditionId::new("diseased")));
        assert!(matches!(
            engine.paladin_remove_disease_with_ledger(
                &paladin,
                &cured.ledger,
                PaladinRemoveDiseaseRequest {
                    target: "ally",
                    threats_resolved: true,
                    save_waived: true,
                    ..PaladinRemoveDiseaseRequest::default()
                },
            ),
            Err(EngineError::RuleFailure(_))
        ));

        // Special Mount 30-day death lockout syncs to Table 7 and expires cleanly after 30 days.
        paladin
            .class_play
            .companions
            .paladin_mount_deaths
            .push(PaladinMountDeath {
                actor_id: "warhorse".into(),
                seconds: 100,
                paladin_level: 6,
                source: "Battle death".into(),
                dropped_gear: Vec::new(),
            });
        paladin.class_play.scene.encounter.seconds = 200;
        let mut paladin_ledger = match engine.sync_paladin_encounter_ledger(&paladin) {
            Ok(l) => l,
            Err(err) => panic!("sync_paladin_encounter_ledger failed: {err}"),
        };
        assert!(is_paladin_mount_death_locked_out(
            &paladin_ledger,
            &ActorId::new("self")
        ));
        assert!(paladin_ledger
            .advance_seconds(PALADIN_MOUNT_DEATH_LOCKOUT_SECONDS)
            .is_ok());
        assert!(!is_paladin_mount_death_locked_out(
            &paladin_ledger,
            &ActorId::new("self")
        ));
    }

    #[test]
    fn domain_spontaneous_and_deitys_favor_enforce_authoritative_ledger_pools() {
        let engine = Engine::new(pcgen_test_support::official_pack().clone());
        let cleric = class_draft("Cleric", 5, "NG", 14);
        let mut exhausted_domain = EncounterLedger::new();
        sync_ledger_pool(
            &mut exhausted_domain,
            &ActorId::new("self"),
            &PoolId::new(DOMAIN_SPONTANEOUS_POOL_ID),
            DailyCounter {
                spent: 1,
                capacity: 1,
            },
            PoolResetCadence::Daily,
        );
        let cast_req = CastRequest {
            class_id: "Cleric".into(),
            spell: "Bless".into(),
            ..CastRequest::default()
        };
        assert!(matches!(
            engine.cast_spontaneous_domain_with_ledger(
                &cleric,
                &exhausted_domain,
                &cast_req,
                "Shield of Faith",
                "Test source"
            ),
            Err(EngineError::RuleFailure(_))
        ));

        let mut favored = class_draft("Favored Soul", 17, "NG", 16);
        favored.class_play.divine.favored_soul_deitys_favor = Some("PHB II".into());
        let mut exhausted_favor = EncounterLedger::new();
        sync_ledger_pool(
            &mut exhausted_favor,
            &ActorId::new("self"),
            &PoolId::new(FAVORED_SOUL_DEITYS_FAVOR_POOL_ID),
            DailyCounter {
                spent: 1,
                capacity: 1,
            },
            PoolResetCadence::Daily,
        );
        assert!(matches!(
            engine.apply_deitys_favor_with_ledger(
                &favored,
                &exhausted_favor,
                "cast-1",
                BTreeSet::from(["self".to_string()]),
                "Test favor"
            ),
            Err(EngineError::RuleFailure(_))
        ));

        let synced = match engine.sync_divine_encounter_ledger(&favored) {
            Ok(l) => l,
            Err(err) => panic!("sync_divine_encounter_ledger failed: {err}"),
        };
        assert!(is_sustained_clock_active(
            &synced,
            &ActorId::new("self"),
            FAVORED_SOUL_WINGS_CLOCK_ID
        ));
    }
}
