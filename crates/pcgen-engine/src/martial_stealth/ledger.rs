//! Canonical `EncounterLedger` adapters for `martial_stealth`:
//! - Daily/weekly resource pools (`Table 2 pools`): Ninja Ki Power, Monk Stunning Fist,
//!   Monk Empty Body, Monk Abundant Step, Monk Quivering Palm, Samurai Kiai Smite,
//!   and Swashbuckler Lucky.
//! - Active duration clocks (`Table 3 sustained_clocks`) and `Table 8` conditions +
//!   non-destructive suppression masks: Ninja Ghost Step (invisibility/etherealness),
//!   Ghost Strike, Ki Dodge concealment, Monk Empty Body etherealness, Monk Ki Strike /
//!   Diamond Body & Ninja Ki suppression masks, and Quivering Palm pending vibrations.
//! - Relational target marks (`Table 4 relational_marks`) and per-target lockouts
//!   (`Table 7 cooldown_lockouts`): Ranger Favored Enemy marks, Swashbuckler Dodge
//!   target mark, Samurai Frightful Presence / Staredown 24h per-target lockouts,
//!   and Quivering Palm per-target lockouts.

use crate::{
    class_play::PlayResult,
    ninja_ghost::EndNinjaGhostRequest,
    primitives::{
        ledger_error_to_engine_error,
        pool::{ledger_pool_counter, sync_ledger_pool, DailyCounter},
        timed::{
            is_lockout_active, is_sustained_clock_active, record_lockout_seconds,
            sync_ledger_clock_from_seconds, SECONDS_PER_ROUND,
        },
    },
    CharacterDraft, Engine, EngineError, EngineResult,
};
use pcgen_core::{
    class_play::ClassPlay,
    encounter_ledger::{ApplyMarkRequest, EncounterLedger, LockoutKey, PoolKey, StartClockRequest},
    mechanisms::{ActorId, ChannelDelta, ConditionId, MechanismId, PoolId, PoolResetCadence},
    tactics::NinjaGhostMode,
};
use std::collections::BTreeSet;

/// Canonical Table 2 daily pool ID for Ninja Ki Power.
pub const NINJA_KI_POOL_ID: &str = "martial:ninja_ki";
/// Canonical Table 2 daily pool ID for Monk Stunning Fist.
pub const STUNNING_FIST_POOL_ID: &str = "martial:stunning_fist";
/// Canonical Table 2 daily pool ID for Monk Empty Body rounds.
pub const MONK_EMPTY_BODY_POOL_ID: &str = "martial:monk_empty_body";
/// Canonical Table 2 daily pool ID for Monk Abundant Step.
pub const MONK_ABUNDANT_STEP_POOL_ID: &str = "martial:monk_abundant_step";
/// Canonical Table 2 weekly (manual-cadence) pool ID for Monk Quivering Palm.
pub const QUIVERING_PALM_POOL_ID: &str = "martial:quivering_palm";
/// Canonical Table 2 daily pool ID for Samurai Kiai Smite.
pub const SAMURAI_KIAI_POOL_ID: &str = "martial:samurai_kiai";
/// Canonical Table 2 daily pool ID for Swashbuckler Lucky.
pub const SWASHBUCKLER_LUCKY_POOL_ID: &str = "martial:swashbuckler_lucky";

/// Canonical `ClassPlay.scene.resources.daily` mirror keys.
pub const NINJA_KI_MIRROR_KEY: &str = "ninja_ki";
pub const STUNNING_FIST_MIRROR_KEY: &str = "stunning_fist";
pub const MONK_EMPTY_BODY_MIRROR_KEY: &str = "monk_empty_body_rounds";
pub const MONK_ABUNDANT_STEP_MIRROR_KEY: &str = "monk_abundant_step";
pub const QUIVERING_PALM_WEEKLY_MIRROR_KEY: &str = "monk_quivering_palm";
pub const SAMURAI_KIAI_MIRROR_KEY: &str = "samurai_kiai_smite";
pub const SWASHBUCKLER_LUCKY_MIRROR_KEY: &str = "swashbuckler_lucky";

/// Canonical Table 3 clock ID for Ninja Ghost Step / Ghost Walk.
pub const NINJA_GHOST_CLOCK_ID: &str = "martial:ninja_ghost";
/// Canonical Table 3 clock ID for Ninja Ghost Strike.
pub const NINJA_GHOST_STRIKE_CLOCK_ID: &str = "martial:ninja_ghost_strike";
/// Canonical Table 3 clock ID for Ninja Ki Dodge concealment.
pub const NINJA_KI_DODGE_CLOCK_ID: &str = "martial:ninja_ki_dodge";
/// Canonical Table 3 clock ID for Monk Empty Body etherealness.
pub const MONK_EMPTY_BODY_CLOCK_ID: &str = "martial:monk_empty_body";
/// Prefix for Table 3 Quivering Palm pending vibration clocks.
pub const QUIVERING_PALM_CLOCK_PREFIX: &str = "martial:quivering_palm:";

/// Prefix for Table 8 martial/stealth condition instances.
pub const MARTIAL_CONDITION_PREFIX: &str = "martial:cond:";
/// Prefix for Table 8 martial/stealth non-destructive suppression masks.
pub const MARTIAL_SUPPRESSION_MASK_PREFIX: &str = "martial:suppress:";
/// Prefix for Table 8 Monk Ki Strike suppression masks.
pub const MONK_KI_STRIKE_MASK_PREFIX: &str = "martial:suppress:monk_ki_strike:";
/// Prefix for Table 8 Monk Diamond Body suppression masks.
pub const MONK_DIAMOND_BODY_MASK_PREFIX: &str = "martial:suppress:monk_diamond_body:";
/// Canonical Table 8 Ninja Ki suppression mask ID.
pub const NINJA_KI_SUPPRESSION_MASK_ID: &str = "martial:suppress:ninja_ki";

/// Canonical Table 4 relational mark kind for Ranger Favored Enemy target marks.
pub const FAVORED_ENEMY_MARK_KIND: &str = "favored_enemy";
/// Canonical Table 4 relational mark kind for Swashbuckler Dodge target designation.
pub const SWASHBUCKLER_DODGE_MARK_KIND: &str = "swashbuckler_dodge";

/// Canonical Table 7 per-target lockout kind for Samurai Frightful Presence 24h save immunity.
pub const SAMURAI_FRIGHTFUL_PRESENCE_LOCKOUT_KIND: &str = "martial:samurai_frightful_presence";
/// Canonical Table 7 per-target lockout kind for Samurai Staredown 24h per-target lockouts.
pub const SAMURAI_STAREDOWN_LOCKOUT_KIND: &str = "martial:samurai_staredown";
/// Canonical Table 7 per-target lockout kind for Quivering Palm pending/active target lockouts.
pub const QUIVERING_PALM_LOCKOUT_KIND: &str = "martial:quivering_palm_target";

/// Daily Stunning Fist capacity (`monk_level + non_monk_levels / 4`).
pub fn stunning_fist_daily_capacity(d: &CharacterDraft) -> u32 {
    let monk = d.level_in_class("Monk");
    monk + d.total_level().saturating_sub(monk) / 4
}

/// Daily Samurai Kiai Smite capacity (`1/2/3/4` at Samurai levels `3/7/12/17`).
pub const fn samurai_kiai_daily_capacity(level: u32) -> u32 {
    if level >= 17 {
        4
    } else if level >= 12 {
        3
    } else if level >= 7 {
        2
    } else if level >= 3 {
        1
    } else {
        0
    }
}

/// Stable Table 3 `clock_id` for a pending Quivering Palm vibration on `target`.
pub fn quivering_palm_clock_id(target: &str) -> String {
    format!("{QUIVERING_PALM_CLOCK_PREFIX}{target}")
}

/// Return `true` when `target` has an active Samurai Frightful Presence 24h lockout in Table 7.
pub fn is_samurai_frightful_presence_locked_out(ledger: &EncounterLedger, target: &str) -> bool {
    is_lockout_active(
        ledger,
        &LockoutKey::per_target(
            ActorId::new("self"),
            SAMURAI_FRIGHTFUL_PRESENCE_LOCKOUT_KIND,
            target,
        ),
    )
}

/// Return `true` when `target` has an active Samurai Staredown per-target lockout in Table 7.
pub fn is_samurai_staredown_locked_out(ledger: &EncounterLedger, target: &str) -> bool {
    is_lockout_active(
        ledger,
        &LockoutKey::per_target(ActorId::new("self"), SAMURAI_STAREDOWN_LOCKOUT_KIND, target),
    )
}

/// Record a Samurai Staredown per-target lockout lasting `duration_seconds` in Table 7.
pub fn record_samurai_staredown_lockout(
    ledger: &mut EncounterLedger,
    target: &str,
    duration_seconds: u64,
    reason: impl Into<String>,
) -> EngineResult<u64> {
    if target.trim().is_empty() || target == "self" {
        return Err(EngineError::invalid_input(
            "Samurai Staredown lockout requires a non-self target",
        ));
    }
    record_lockout_seconds(
        ledger,
        LockoutKey::per_target(ActorId::new("self"), SAMURAI_STAREDOWN_LOCKOUT_KIND, target),
        duration_seconds,
        reason,
    )
}

/// Return `true` when `target` has an active Quivering Palm per-target lockout in Table 7.
pub fn is_quivering_palm_target_locked_out(ledger: &EncounterLedger, target: &str) -> bool {
    is_lockout_active(
        ledger,
        &LockoutKey::per_target(ActorId::new("self"), QUIVERING_PALM_LOCKOUT_KIND, target),
    )
}

fn remaining_rounds(expires: u64, now: u64) -> u32 {
    u32::try_from(expires.saturating_sub(now).div_ceil(SECONDS_PER_ROUND))
        .unwrap_or(u32::MAX)
        .max(1)
}

fn normalize_slug(raw: &str) -> String {
    raw.trim()
        .to_ascii_lowercase()
        .chars()
        .map(|ch| {
            if ch.is_ascii_alphanumeric() || ch == '_' || ch == '-' {
                ch
            } else {
                '_'
            }
        })
        .collect()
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

fn clear_martial_conditions_and_masks(ledger: &mut EncounterLedger) {
    for state in ledger.conditions.values_mut() {
        state
            .active_conditions
            .retain(|entry| !entry.instance_id.starts_with(MARTIAL_CONDITION_PREFIX));
        state
            .suppression_masks
            .retain(|mask| !mask.mask_id.starts_with(MARTIAL_SUPPRESSION_MASK_PREFIX));
    }
}

fn sync_martial_stealth_pools(
    engine: &Engine,
    d: &CharacterDraft,
    state: &ClassPlay,
    ledger: &mut EncounterLedger,
    self_actor: &ActorId,
) {
    let snapshot = engine.evaluate(d);
    let wis = snapshot
        .stats
        .get("WIS")
        .copied()
        .or_else(|| d.stats.get("WIS").copied())
        .unwrap_or(10);

    let ninja_cap = crate::ninja_ki::capacity(d, wis);
    let ninja_spent = state
        .scene
        .resources
        .daily
        .get(NINJA_KI_MIRROR_KEY)
        .copied()
        .unwrap_or(0);
    if ninja_cap > 0 || ninja_spent > 0 {
        sync_ledger_pool(
            ledger,
            self_actor,
            &PoolId::new(NINJA_KI_POOL_ID),
            DailyCounter {
                spent: ninja_spent,
                capacity: ninja_cap.max(ninja_spent),
            },
            PoolResetCadence::Daily,
        );
    }

    let has_stunning = snapshot
        .active_abilities
        .iter()
        .any(|id| id.eq_ignore_ascii_case("stunning_fist"));
    let stun_cap = if has_stunning || d.level_in_class("Monk") > 0 {
        stunning_fist_daily_capacity(d)
    } else {
        0
    };
    let stun_spent = state
        .scene
        .resources
        .daily
        .get(STUNNING_FIST_MIRROR_KEY)
        .copied()
        .unwrap_or(0);
    if stun_cap > 0 || stun_spent > 0 {
        sync_ledger_pool(
            ledger,
            self_actor,
            &PoolId::new(STUNNING_FIST_POOL_ID),
            DailyCounter {
                spent: stun_spent,
                capacity: stun_cap.max(stun_spent),
            },
            PoolResetCadence::Daily,
        );
    }

    let monk_level = d.level_in_class("Monk");
    let empty_cap = if monk_level >= 19 { monk_level } else { 0 };
    let empty_spent = state
        .scene
        .resources
        .daily
        .get(MONK_EMPTY_BODY_MIRROR_KEY)
        .copied()
        .unwrap_or(0);
    if empty_cap > 0 || empty_spent > 0 {
        sync_ledger_pool(
            ledger,
            self_actor,
            &PoolId::new(MONK_EMPTY_BODY_POOL_ID),
            DailyCounter {
                spent: empty_spent,
                capacity: empty_cap.max(empty_spent),
            },
            PoolResetCadence::Daily,
        );
    }

    let step_cap = u32::from(monk_level >= 12);
    let step_spent = state
        .scene
        .resources
        .daily
        .get(MONK_ABUNDANT_STEP_MIRROR_KEY)
        .copied()
        .unwrap_or(0);
    if step_cap > 0 || step_spent > 0 {
        sync_ledger_pool(
            ledger,
            self_actor,
            &PoolId::new(MONK_ABUNDANT_STEP_POOL_ID),
            DailyCounter {
                spent: step_spent,
                capacity: step_cap.max(step_spent),
            },
            PoolResetCadence::Daily,
        );
    }

    let qp_cap = u32::from(monk_level >= 15);
    let qp_spent = state
        .scene
        .resources
        .weekly
        .get(QUIVERING_PALM_WEEKLY_MIRROR_KEY)
        .copied()
        .unwrap_or(0);
    if qp_cap > 0 || qp_spent > 0 {
        sync_ledger_pool(
            ledger,
            self_actor,
            &PoolId::new(QUIVERING_PALM_POOL_ID),
            DailyCounter {
                spent: qp_spent,
                capacity: qp_cap.max(qp_spent),
            },
            PoolResetCadence::Manual,
        );
    }

    let kiai_cap = samurai_kiai_daily_capacity(d.level_in_class("Samurai"));
    let kiai_spent = state
        .scene
        .resources
        .daily
        .get(SAMURAI_KIAI_MIRROR_KEY)
        .copied()
        .unwrap_or(0);
    if kiai_cap > 0 || kiai_spent > 0 {
        sync_ledger_pool(
            ledger,
            self_actor,
            &PoolId::new(SAMURAI_KIAI_POOL_ID),
            DailyCounter {
                spent: kiai_spent,
                capacity: kiai_cap.max(kiai_spent),
            },
            PoolResetCadence::Daily,
        );
    }

    let lucky_cap = u32::from(d.level_in_class("Swashbuckler") >= 11);
    let lucky_spent = state
        .scene
        .resources
        .daily
        .get(SWASHBUCKLER_LUCKY_MIRROR_KEY)
        .copied()
        .unwrap_or(0);
    if lucky_cap > 0 || lucky_spent > 0 {
        sync_ledger_pool(
            ledger,
            self_actor,
            &PoolId::new(SWASHBUCKLER_LUCKY_POOL_ID),
            DailyCounter {
                spent: lucky_spent,
                capacity: lucky_cap.max(lucky_spent),
            },
            PoolResetCadence::Daily,
        );
    }
}

fn sync_martial_clocks(
    state: &ClassPlay,
    ledger: &mut EncounterLedger,
    self_actor: &ActorId,
    now: u64,
) -> EngineResult<()> {
    if let Some(effect) = state
        .combat
        .tactics
        .ninja_ghost_effect
        .as_ref()
        .filter(|effect| effect.expires > now)
    {
        let rem = remaining_rounds(effect.expires, now);
        let (label, cond_name) = match effect.mode {
            NinjaGhostMode::InvisibleStep => ("Ninja Ghost Step (Invisible)", "invisible"),
            NinjaGhostMode::EtherealStep => ("Ninja Ghost Step (Ethereal)", "ethereal"),
            NinjaGhostMode::GhostWalk => ("Ninja Ghost Walk (Ethereal)", "ethereal"),
        };
        ledger
            .start_clock(StartClockRequest {
                actor: self_actor.clone(),
                clock_id: NINJA_GHOST_CLOCK_ID.to_string(),
                mechanism_id: MechanismId::new("martial:ninja_ghost"),
                display_name: label.to_string(),
                concurrency: None,
                max_duration_rounds: Some(rem),
                linger_rounds: 0,
                on_cease_conditions: Vec::new(),
                evict_ids: Vec::new(),
            })
            .map_err(ledger_error_to_engine_error)?;
        ledger
            .apply_condition(
                self_actor.clone(),
                format!("{MARTIAL_CONDITION_PREFIX}ninja_ghost"),
                ConditionId::new(cond_name),
                label.to_string(),
                Some(rem),
            )
            .map_err(ledger_error_to_engine_error)?;
    } else {
        ledger
            .cease_clock(self_actor, NINJA_GHOST_CLOCK_ID)
            .map_err(ledger_error_to_engine_error)?;
    }

    if let Some(strike) = state
        .combat
        .tactics
        .ninja_ghost_strike
        .as_ref()
        .filter(|effect| state.combat.tactics.ninja_turn <= effect.last_turn)
    {
        let rem_turns = u32::try_from(
            strike
                .last_turn
                .saturating_sub(state.combat.tactics.ninja_turn)
                .saturating_add(1),
        )
        .unwrap_or(u32::MAX)
        .max(1);
        ledger
            .start_clock(StartClockRequest {
                actor: self_actor.clone(),
                clock_id: NINJA_GHOST_STRIKE_CLOCK_ID.to_string(),
                mechanism_id: MechanismId::new("martial:ninja_ghost_strike"),
                display_name: "Ninja Ghost Strike".to_string(),
                concurrency: None,
                max_duration_rounds: Some(rem_turns),
                linger_rounds: 0,
                on_cease_conditions: Vec::new(),
                evict_ids: Vec::new(),
            })
            .map_err(ledger_error_to_engine_error)?;
        ledger
            .apply_condition(
                self_actor.clone(),
                format!("{MARTIAL_CONDITION_PREFIX}ninja_ghost_strike"),
                ConditionId::new("ghost_strike"),
                "Ninja Ghost Strike".to_string(),
                Some(rem_turns),
            )
            .map_err(ledger_error_to_engine_error)?;
    } else {
        ledger
            .cease_clock(self_actor, NINJA_GHOST_STRIKE_CLOCK_ID)
            .map_err(ledger_error_to_engine_error)?;
    }

    if let Some(dodge) = state
        .combat
        .tactics
        .ninja_ki_dodge
        .as_ref()
        .filter(|effect| effect.expires > now)
    {
        let rem = remaining_rounds(dodge.expires, now);
        let label = format!("Ninja Ki Dodge ({}% concealment)", dodge.miss_chance);
        ledger
            .start_clock(StartClockRequest {
                actor: self_actor.clone(),
                clock_id: NINJA_KI_DODGE_CLOCK_ID.to_string(),
                mechanism_id: MechanismId::new("martial:ninja_ki_dodge"),
                display_name: label.clone(),
                concurrency: None,
                max_duration_rounds: Some(rem),
                linger_rounds: 0,
                on_cease_conditions: Vec::new(),
                evict_ids: Vec::new(),
            })
            .map_err(ledger_error_to_engine_error)?;
        ledger
            .apply_condition(
                self_actor.clone(),
                format!("{MARTIAL_CONDITION_PREFIX}ninja_ki_dodge"),
                ConditionId::new("concealed"),
                label,
                Some(rem),
            )
            .map_err(ledger_error_to_engine_error)?;
    } else {
        ledger
            .cease_clock(self_actor, NINJA_KI_DODGE_CLOCK_ID)
            .map_err(ledger_error_to_engine_error)?;
    }

    if let Some(empty_body) = state
        .martial_stealth
        .empty_body
        .as_ref()
        .filter(|effect| effect.expires > now)
    {
        let rem = remaining_rounds(empty_body.expires, now);
        ledger
            .start_clock(StartClockRequest {
                actor: self_actor.clone(),
                clock_id: MONK_EMPTY_BODY_CLOCK_ID.to_string(),
                mechanism_id: MechanismId::new("martial:monk_empty_body"),
                display_name: "Monk Empty Body (Ethereal)".to_string(),
                concurrency: None,
                max_duration_rounds: Some(rem),
                linger_rounds: 0,
                on_cease_conditions: Vec::new(),
                evict_ids: Vec::new(),
            })
            .map_err(ledger_error_to_engine_error)?;
        ledger
            .apply_condition(
                self_actor.clone(),
                format!("{MARTIAL_CONDITION_PREFIX}monk_empty_body"),
                ConditionId::new("ethereal"),
                "Monk Empty Body".to_string(),
                Some(rem),
            )
            .map_err(ledger_error_to_engine_error)?;
    } else {
        ledger
            .cease_clock(self_actor, MONK_EMPTY_BODY_CLOCK_ID)
            .map_err(ledger_error_to_engine_error)?;
    }

    Ok(())
}

fn sync_martial_vibrations_stuns_and_suppression(
    state: &ClassPlay,
    ledger: &mut EncounterLedger,
    self_actor: &ActorId,
    now: u64,
) -> EngineResult<()> {
    cease_prefixed_clocks(ledger, self_actor, QUIVERING_PALM_CLOCK_PREFIX)?;
    for (target, &until) in &state.martial_stealth.quivering_palms {
        if until <= now {
            continue;
        }
        let rem = remaining_rounds(until, now);
        ledger
            .start_clock(StartClockRequest {
                actor: self_actor.clone(),
                clock_id: quivering_palm_clock_id(target),
                mechanism_id: MechanismId::new("martial:quivering_palm"),
                display_name: format!("Quivering Palm vibration on {target}"),
                concurrency: None,
                max_duration_rounds: Some(rem),
                linger_rounds: 0,
                on_cease_conditions: Vec::new(),
                evict_ids: Vec::new(),
            })
            .map_err(ledger_error_to_engine_error)?;
        ledger
            .apply_condition(
                ActorId::new(target.as_str()),
                format!("{MARTIAL_CONDITION_PREFIX}quivering_palm:{target}"),
                ConditionId::new("quivering_palm_vibration"),
                "Monk Quivering Palm".to_string(),
                Some(rem),
            )
            .map_err(ledger_error_to_engine_error)?;
    }

    for (idx, stun) in state
        .martial_stealth
        .stunning_fist_stuns
        .iter()
        .enumerate()
        .filter(|(_, stun)| stun.ended.is_none())
    {
        ledger
            .apply_condition(
                ActorId::new(stun.target.as_str()),
                format!("{MARTIAL_CONDITION_PREFIX}stunning_fist:{idx}"),
                ConditionId::new("stunned"),
                stun.source.clone(),
                Some(1),
            )
            .map_err(ledger_error_to_engine_error)?;
    }

    for (target, &until) in &state.combat.tactics.stunned_until {
        if until > now {
            ledger
                .apply_condition(
                    ActorId::new(target.as_str()),
                    format!("{MARTIAL_CONDITION_PREFIX}stunned_until:{target}"),
                    ConditionId::new("stunned"),
                    "Stunning Fist".to_string(),
                    Some(remaining_rounds(until, now)),
                )
                .map_err(ledger_error_to_engine_error)?;
        }
    }

    for source in &state.martial_stealth.monk_ki_strike_suppressions {
        ledger
            .add_suppression_mask(
                self_actor.clone(),
                format!("{MONK_KI_STRIKE_MASK_PREFIX}{}", normalize_slug(source)),
                BTreeSet::from([ConditionId::new("monk_ki_strike")]),
                source.clone(),
                None,
            )
            .map_err(ledger_error_to_engine_error)?;
    }

    for source in &state.martial_stealth.monk_diamond_body_suppressions {
        ledger
            .add_suppression_mask(
                self_actor.clone(),
                format!("{MONK_DIAMOND_BODY_MASK_PREFIX}{}", normalize_slug(source)),
                BTreeSet::from([ConditionId::new("monk_diamond_body")]),
                source.clone(),
                None,
            )
            .map_err(ledger_error_to_engine_error)?;
    }

    if state.combat.tactics.ninja_ki_suppressed {
        let suppressed = BTreeSet::from([
            ConditionId::new("ninja_ki"),
            ConditionId::new("invisible"),
            ConditionId::new("ethereal"),
            ConditionId::new("concealed"),
            ConditionId::new("ghost_strike"),
        ]);
        ledger
            .add_suppression_mask(
                self_actor.clone(),
                NINJA_KI_SUPPRESSION_MASK_ID.to_string(),
                suppressed,
                "Ninja Ki suppression".to_string(),
                None,
            )
            .map_err(ledger_error_to_engine_error)?;
    }

    Ok(())
}

fn sync_favored_enemy_marks_inner(
    engine: &Engine,
    d: &CharacterDraft,
    state: &ClassPlay,
    ledger: &mut EncounterLedger,
    self_actor: &ActorId,
) -> EngineResult<usize> {
    ledger
        .relational_marks
        .retain(|key, _| !(key.source == *self_actor && key.kind == FAVORED_ENEMY_MARK_KIND));

    if d.favored_enemies.is_empty() {
        return Ok(0);
    }

    let mut working = d.clone();
    working.class_play = state.clone();
    let mut synced = 0usize;

    for target in state.scene.actors.keys() {
        if target == "self" {
            continue;
        }
        let identity = engine.scene_enemy_identity(&working, target)?;
        let bonus = engine.favored_enemy_bonus(&working, &identity)?;
        if bonus <= 0 {
            continue;
        }
        ledger
            .apply_relational_mark(ApplyMarkRequest {
                source: self_actor.clone(),
                kind: FAVORED_ENEMY_MARK_KIND.to_string(),
                target: ActorId::new(target.as_str()),
                mechanism_id: MechanismId::new("martial:favored_enemy"),
                duration_rounds: None,
                max_targets_per_source: 0,
                replace_oldest_on_exceed: false,
                bypass_dr: false,
                channel_deltas: vec![
                    ChannelDelta::new("combat.weapon_damage", "untyped", bonus),
                    ChannelDelta::new("skill.bluff", "untyped", bonus),
                    ChannelDelta::new("skill.listen", "untyped", bonus),
                    ChannelDelta::new("skill.sense_motive", "untyped", bonus),
                    ChannelDelta::new("skill.spot", "untyped", bonus),
                    ChannelDelta::new("skill.survival", "untyped", bonus),
                ],
                target_cooldown_hours: None,
            })
            .map_err(ledger_error_to_engine_error)?;
        synced += 1;
    }

    Ok(synced)
}

fn sync_martial_marks_and_lockouts(
    engine: &Engine,
    d: &CharacterDraft,
    state: &ClassPlay,
    ledger: &mut EncounterLedger,
    self_actor: &ActorId,
    now: u64,
) -> EngineResult<()> {
    let _ = sync_favored_enemy_marks_inner(engine, d, state, ledger, self_actor)?;

    ledger
        .relational_marks
        .retain(|key, _| !(key.source == *self_actor && key.kind == SWASHBUCKLER_DODGE_MARK_KIND));
    let swash_level = d.level_in_class("Swashbuckler");
    if swash_level >= 5 {
        if let Some(target) = &state.combat.tactics.swashbuckler_dodge_target {
            let effective = swash_level
                .saturating_sub(crate::necromancy::negative_levels(state, "self").max(0) as u32);
            let bonus = (effective.min(20) / 5) as i32;
            if bonus > 0 {
                ledger
                    .apply_relational_mark(ApplyMarkRequest {
                        source: self_actor.clone(),
                        kind: SWASHBUCKLER_DODGE_MARK_KIND.to_string(),
                        target: ActorId::new(target.as_str()),
                        mechanism_id: MechanismId::new("martial:swashbuckler_dodge"),
                        duration_rounds: None,
                        max_targets_per_source: 1,
                        replace_oldest_on_exceed: true,
                        bypass_dr: false,
                        channel_deltas: vec![ChannelDelta::new("defense.ac", "dodge", bonus)],
                        target_cooldown_hours: None,
                    })
                    .map_err(ledger_error_to_engine_error)?;
            }
        }
    }

    if let Some(targets) = state.scene.frightful_presence_save_immunity.get("self") {
        for (target, &until) in targets {
            let key = LockoutKey::per_target(
                self_actor.clone(),
                SAMURAI_FRIGHTFUL_PRESENCE_LOCKOUT_KIND,
                target.as_str(),
            );
            if until > now {
                let _ = record_lockout_seconds(
                    ledger,
                    key,
                    until.saturating_sub(now),
                    "Samurai Frightful Presence 24-hour save immunity",
                )?;
            } else {
                ledger.cooldown_lockouts.remove(&key);
            }
        }
    }

    for (target, &until) in &state.martial_stealth.quivering_palms {
        let key = LockoutKey::per_target(
            self_actor.clone(),
            QUIVERING_PALM_LOCKOUT_KIND,
            target.as_str(),
        );
        if until > now {
            let _ = record_lockout_seconds(
                ledger,
                key,
                until.saturating_sub(now),
                "Active Quivering Palm vibration target lockout",
            )?;
        } else {
            ledger.cooldown_lockouts.remove(&key);
        }
    }

    Ok(())
}

/// Synchronize all `martial_stealth` pools, duration clocks, conditions, suppression masks,
/// relational marks, and per-target lockouts from `d`/`state` onto `EncounterLedger`
/// without erasing unrelated ledger tables.
pub fn sync_martial_stealth_to_ledger(
    engine: &Engine,
    d: &CharacterDraft,
    state: &ClassPlay,
    ledger: &mut EncounterLedger,
) -> EngineResult<()> {
    let now = state.scene.encounter.seconds;
    sync_ledger_clock_from_seconds(ledger, now)?;
    let self_actor = ActorId::new("self");
    sync_martial_stealth_pools(engine, d, state, ledger, &self_actor);
    clear_martial_conditions_and_masks(ledger);
    sync_martial_clocks(state, ledger, &self_actor, now)?;
    sync_martial_vibrations_stuns_and_suppression(state, ledger, &self_actor, now)?;
    sync_martial_marks_and_lockouts(engine, d, state, ledger, &self_actor, now)?;
    Ok(())
}

/// Paired `ClassPlay` + canonical `EncounterLedger` result for `martial_stealth` operations.
#[derive(Debug)]
pub struct MartialStealthLedgerOutcome {
    pub play: PlayResult,
    pub ledger: EncounterLedger,
}

fn hydrate_daily_pool_from_ledger(
    working: &mut CharacterDraft,
    ledger: &EncounterLedger,
    pool_id: &str,
    mirror_key: &str,
    required_cost: u32,
    insufficient_msg: &str,
) -> EngineResult<()> {
    let key = PoolKey::new(ActorId::new("self"), PoolId::new(pool_id));
    if let Some(pool) = ledger.pools.get(&key) {
        if required_cost > 0 && pool.remaining() < required_cost {
            return Err(EngineError::rule_failure(insufficient_msg));
        }
        let mirror = working
            .class_play
            .scene
            .resources
            .daily
            .get(mirror_key)
            .copied()
            .unwrap_or(0);
        working
            .class_play
            .scene
            .resources
            .daily
            .insert(mirror_key.to_string(), mirror.max(pool.spent));
    }
    Ok(())
}

fn enforce_no_ledger_suppression(
    ledger: &EncounterLedger,
    actor: &ActorId,
    condition_id: &str,
    msg: &str,
) -> EngineResult<()> {
    if ledger.is_condition_suppressed(actor, &ConditionId::new(condition_id)) {
        return Err(EngineError::rule_failure(msg));
    }
    Ok(())
}

fn enforce_no_active_ledger_clock(
    ledger: &EncounterLedger,
    actor: &ActorId,
    clock_id: &str,
    msg: &str,
) -> EngineResult<()> {
    if is_sustained_clock_active(ledger, actor, clock_id) {
        return Err(EngineError::rule_failure(msg));
    }
    Ok(())
}

impl Engine {
    /// Project all `martial_stealth` pools, clocks, conditions, suppression masks,
    /// relational marks, and per-target lockouts from `d.class_play` onto `d.encounter_ledger`.
    pub fn sync_martial_stealth_encounter_ledger(
        &self,
        d: &CharacterDraft,
    ) -> EngineResult<EncounterLedger> {
        let mut ledger = d.encounter_ledger.clone();
        sync_martial_stealth_to_ledger(self, d, &d.class_play, &mut ledger)?;
        Ok(ledger)
    }

    /// Synchronize Ranger Favored Enemy relational target marks (`(self, "favored_enemy", target)`)
    /// from registered scene enemy identities onto `ledger`, returning the number of synced marks.
    pub fn sync_favored_enemy_marks_to_ledger(
        &self,
        d: &CharacterDraft,
        ledger: &mut EncounterLedger,
    ) -> EngineResult<usize> {
        sync_ledger_clock_from_seconds(ledger, d.class_play.scene.encounter.seconds)?;
        let self_actor = ActorId::new("self");
        sync_favored_enemy_marks_inner(self, d, &d.class_play, ledger, &self_actor)
    }

    /// Declare Monk Stunning Fist with authoritative `EncounterLedger` daily pool enforcement
    /// while mirroring updates back into `PlayResult.state`.
    pub fn declare_stunning_fist_with_ledger(
        &self,
        d: &CharacterDraft,
        ledger: &EncounterLedger,
        target: &str,
        fortitude_roll: u32,
    ) -> EngineResult<MartialStealthLedgerOutcome> {
        let mut synced = ledger.clone();
        sync_ledger_clock_from_seconds(&mut synced, d.class_play.scene.encounter.seconds)?;
        let mut working = d.clone();
        hydrate_daily_pool_from_ledger(
            &mut working,
            &synced,
            STUNNING_FIST_POOL_ID,
            STUNNING_FIST_MIRROR_KEY,
            1,
            "No Stunning Fist uses remain today",
        )?;
        let play = self.declare_stunning_fist(&working, target, fortitude_roll)?;
        sync_martial_stealth_to_ledger(self, &working, &play.state, &mut synced)?;
        Ok(MartialStealthLedgerOutcome {
            play,
            ledger: synced,
        })
    }

    /// Enter Monk Empty Body with authoritative `EncounterLedger` daily pool and active clock
    /// enforcement while mirroring updates back into `PlayResult.state`.
    pub fn start_empty_body_with_ledger(
        &self,
        d: &CharacterDraft,
        ledger: &EncounterLedger,
        rounds: u32,
    ) -> EngineResult<MartialStealthLedgerOutcome> {
        let mut synced = ledger.clone();
        sync_ledger_clock_from_seconds(&mut synced, d.class_play.scene.encounter.seconds)?;
        let self_actor = ActorId::new("self");
        enforce_no_active_ledger_clock(
            &synced,
            &self_actor,
            MONK_EMPTY_BODY_CLOCK_ID,
            "End the current Empty Body use first",
        )?;
        enforce_no_active_ledger_clock(
            &synced,
            &self_actor,
            NINJA_GHOST_CLOCK_ID,
            "Resolve the Ninja ghost effect before Empty Body",
        )?;
        let mut working = d.clone();
        hydrate_daily_pool_from_ledger(
            &mut working,
            &synced,
            MONK_EMPTY_BODY_POOL_ID,
            MONK_EMPTY_BODY_MIRROR_KEY,
            rounds,
            "Insufficient Empty Body rounds today",
        )?;
        let play = self.start_empty_body(&working, rounds)?;
        sync_martial_stealth_to_ledger(self, &working, &play.state, &mut synced)?;
        Ok(MartialStealthLedgerOutcome {
            play,
            ledger: synced,
        })
    }

    /// End Monk Empty Body, refunding unused reserved rounds and ceasing its Table 3 clock
    /// and Table 8 ethereal condition while preserving authoritative ledger pool accounting.
    pub fn end_empty_body_with_ledger(
        &self,
        d: &CharacterDraft,
        ledger: &EncounterLedger,
    ) -> EngineResult<MartialStealthLedgerOutcome> {
        let mut synced = ledger.clone();
        sync_ledger_clock_from_seconds(&mut synced, d.class_play.scene.encounter.seconds)?;
        let mut working = d.clone();
        hydrate_daily_pool_from_ledger(
            &mut working,
            &synced,
            MONK_EMPTY_BODY_POOL_ID,
            MONK_EMPTY_BODY_MIRROR_KEY,
            0,
            "Insufficient Empty Body rounds today",
        )?;
        let play = self.end_empty_body(&working)?;
        sync_martial_stealth_to_ledger(self, &working, &play.state, &mut synced)?;
        Ok(MartialStealthLedgerOutcome {
            play,
            ledger: synced,
        })
    }

    /// Activate Ninja Ghost Step / Ghost Walk with authoritative `EncounterLedger` daily ki pool,
    /// suppression mask, and active ethereal/ghost clock enforcement.
    pub fn activate_ninja_ghost_with_ledger(
        &self,
        d: &CharacterDraft,
        ledger: &EncounterLedger,
        mode: NinjaGhostMode,
        own_action: bool,
        action_available: bool,
    ) -> EngineResult<MartialStealthLedgerOutcome> {
        let mut synced = ledger.clone();
        sync_ledger_clock_from_seconds(&mut synced, d.class_play.scene.encounter.seconds)?;
        let self_actor = ActorId::new("self");
        enforce_no_ledger_suppression(
            &synced,
            &self_actor,
            "ninja_ki",
            "Ninja ki is suppressed in the encounter ledger",
        )?;
        enforce_no_active_ledger_clock(
            &synced,
            &self_actor,
            MONK_EMPTY_BODY_CLOCK_ID,
            "Resolve the existing ethereal/ghost effect first",
        )?;
        enforce_no_active_ledger_clock(
            &synced,
            &self_actor,
            NINJA_GHOST_CLOCK_ID,
            "Resolve the existing ethereal/ghost effect first",
        )?;
        let cost = if mode == NinjaGhostMode::GhostWalk {
            2
        } else {
            1
        };
        let mut working = d.clone();
        hydrate_daily_pool_from_ledger(
            &mut working,
            &synced,
            NINJA_KI_POOL_ID,
            NINJA_KI_MIRROR_KEY,
            cost,
            "Insufficient daily Ninja ki uses",
        )?;
        let play = self.activate_ninja_ghost(&working, mode, own_action, action_available)?;
        sync_martial_stealth_to_ledger(self, &working, &play.state, &mut synced)?;
        Ok(MartialStealthLedgerOutcome {
            play,
            ledger: synced,
        })
    }

    /// End Ninja Ghost Step / Ghost Walk, ceasing its Table 3 clock and Table 8 condition
    /// while preserving authoritative daily Ninja ki expenditure in `EncounterLedger`.
    pub fn end_ninja_ghost_with_ledger(
        &self,
        d: &CharacterDraft,
        ledger: &EncounterLedger,
        req: EndNinjaGhostRequest<'_>,
    ) -> EngineResult<MartialStealthLedgerOutcome> {
        let mut synced = ledger.clone();
        sync_ledger_clock_from_seconds(&mut synced, d.class_play.scene.encounter.seconds)?;
        let mut working = d.clone();
        hydrate_daily_pool_from_ledger(
            &mut working,
            &synced,
            NINJA_KI_POOL_ID,
            NINJA_KI_MIRROR_KEY,
            0,
            "Insufficient daily Ninja ki uses",
        )?;
        let play = self.end_ninja_ghost(&working, req)?;
        sync_martial_stealth_to_ledger(self, &working, &play.state, &mut synced)?;
        Ok(MartialStealthLedgerOutcome {
            play,
            ledger: synced,
        })
    }

    /// Activate Ninja Ki Dodge with authoritative `EncounterLedger` daily ki pool and
    /// suppression-mask enforcement, recording its Table 3 clock and Table 8 concealment condition.
    pub fn activate_ninja_ki_dodge_with_ledger(
        &self,
        d: &CharacterDraft,
        ledger: &EncounterLedger,
        own_action: bool,
        swift_available: bool,
    ) -> EngineResult<MartialStealthLedgerOutcome> {
        let mut synced = ledger.clone();
        sync_ledger_clock_from_seconds(&mut synced, d.class_play.scene.encounter.seconds)?;
        let self_actor = ActorId::new("self");
        enforce_no_ledger_suppression(
            &synced,
            &self_actor,
            "ninja_ki",
            "Ninja ki is suppressed in the encounter ledger",
        )?;
        let mut working = d.clone();
        hydrate_daily_pool_from_ledger(
            &mut working,
            &synced,
            NINJA_KI_POOL_ID,
            NINJA_KI_MIRROR_KEY,
            1,
            "No daily Ninja ki uses remain",
        )?;
        let play = self.activate_ninja_ki_dodge(&working, own_action, swift_available)?;
        sync_martial_stealth_to_ledger(self, &working, &play.state, &mut synced)?;
        Ok(MartialStealthLedgerOutcome {
            play,
            ledger: synced,
        })
    }

    /// Activate Samurai Kiai Smite with authoritative `EncounterLedger` daily pool enforcement
    /// while mirroring spent uses back into `PlayResult.state`.
    pub fn activate_samurai_kiai_with_ledger(
        &self,
        d: &CharacterDraft,
        ledger: &EncounterLedger,
    ) -> EngineResult<MartialStealthLedgerOutcome> {
        let mut synced = ledger.clone();
        sync_ledger_clock_from_seconds(&mut synced, d.class_play.scene.encounter.seconds)?;
        let mut working = d.clone();
        hydrate_daily_pool_from_ledger(
            &mut working,
            &synced,
            SAMURAI_KIAI_POOL_ID,
            SAMURAI_KIAI_MIRROR_KEY,
            1,
            "No Kiai Smite daily uses remain",
        )?;
        let play = self.activate_samurai_kiai(&working)?;
        sync_martial_stealth_to_ledger(self, &working, &play.state, &mut synced)?;
        Ok(MartialStealthLedgerOutcome {
            play,
            ledger: synced,
        })
    }
}

/// Read the remaining uses of a `martial_stealth` pool from `EncounterLedger`.
pub fn martial_pool_counter(
    ledger: &EncounterLedger,
    pool_id: &str,
    fallback_capacity: u32,
) -> DailyCounter {
    ledger_pool_counter(
        ledger,
        &ActorId::new("self"),
        &PoolId::new(pool_id),
        fallback_capacity,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use pcgen_core::{
        actions::ReactiveActions,
        advancement::{AdvancementFrame, AdvancementLane},
        class_play::{SceneActor, TargetBody, TargetPath},
        encounter_ledger::RelationalMarkKey,
        favored_enemy::{EnemyCategory, FavoredEnemyAcquisition},
        AttackProgression, ClassDefinition, CompiledEntity, CompiledRulePack, CreatureTraits,
        EntityCategory, EntityId, EntityMetadata, RaceDefinition, SaveProgression,
    };
    use std::collections::BTreeMap;

    fn test_actor(x: i32, y: i32, creature_type: &str, allied: bool) -> SceneActor {
        SceneActor {
            body: TargetBody::Living,
            creature_type: creature_type.to_string(),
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

    fn build_martial_test_engine() -> Engine {
        let mut pack = CompiledRulePack::default();
        pack.races
            .insert("Human".to_string(), RaceDefinition::new("Human", "Human"));
        for (class_name, bab) in [
            ("Monk", AttackProgression::ThreeQuarter),
            ("Ninja", AttackProgression::ThreeQuarter),
            ("Samurai", AttackProgression::Full),
            ("Ranger", AttackProgression::Full),
            ("Swashbuckler", AttackProgression::Full),
        ] {
            let mut def = ClassDefinition::new(class_name, class_name);
            def.hit_die = "d8".to_string();
            def.attack_progression = bab;
            def.base_attack_formula = Some("0".to_string());
            def.fortitude = SaveProgression::Good;
            def.fortitude_formula = Some("2".to_string());
            def.reflex = SaveProgression::Good;
            def.reflex_formula = Some("2".to_string());
            def.will = SaveProgression::Good;
            def.will_formula = Some("2".to_string());
            pack.classes.insert(class_name.to_string(), def);
        }
        pack.entities.push(CompiledEntity {
            id: EntityId::new("35e", "srd", "feat", "stunning_fist"),
            category: EntityCategory::Feat,
            name: "Stunning Fist".to_string(),
            type_tags: Vec::new(),
            effects: Vec::new(),
            requirements: Vec::new(),
            legacy_tags: Vec::new(),
            unsupported_tags: Vec::new(),
            source: "SRD".to_string(),
            ability_category: None,
            temporary_value: None,
            facts: BTreeMap::new(),
            traits: CreatureTraits::default(),
            metadata: EntityMetadata::default(),
        });
        Engine::new(pack)
    }

    fn draft_with_class(class_name: &str, level: u32) -> CharacterDraft {
        let mut draft = CharacterDraft {
            race_id: "Human".to_string(),
            alignment: "LG".to_string(),
            ..Default::default()
        };
        for stat in ["STR", "DEX", "CON", "INT", "WIS", "CHA"] {
            draft.stats.insert(stat.to_string(), 16);
        }
        for lvl in 1..=level {
            draft.advancement.push(AdvancementFrame::new(
                lvl,
                vec![AdvancementLane::primary(class_name, lvl, 8, 0)],
            ));
        }
        draft
            .class_play
            .scene
            .actors
            .insert("self".to_string(), test_actor(0, 0, "humanoid", true));
        draft
            .class_play
            .scene
            .actors
            .insert("foe".to_string(), test_actor(1, 0, "humanoid", false));
        draft
    }

    #[test]
    fn monk_stunning_fist_and_empty_body_enforce_ledger_authority_and_refunds() {
        let engine = build_martial_test_engine();
        let mut draft = draft_with_class("Monk", 19);
        draft
            .abilities
            .push(("FEAT".to_string(), "Stunning Fist".to_string()));
        draft.class_play.combat.tactics.reactive_actions = Some(ReactiveActions {
            turn: 1,
            own_turn_open: true,
            ..Default::default()
        });

        let declared = match engine.declare_stunning_fist_with_ledger(
            &draft,
            &EncounterLedger::new(),
            "foe",
            12,
        ) {
            Ok(out) => out,
            Err(err) => panic!("declare_stunning_fist_with_ledger failed: {err}"),
        };
        let stun_pool = martial_pool_counter(&declared.ledger, STUNNING_FIST_POOL_ID, 0);
        assert_eq!(stun_pool.capacity, 19);
        assert_eq!(stun_pool.spent, 1);
        assert_eq!(
            declared
                .play
                .state
                .scene
                .resources
                .daily
                .get(STUNNING_FIST_MIRROR_KEY),
            Some(&1)
        );

        // Exhausting the ledger pool blocks declaration even when ClassPlay mirror is cleared.
        let mut exhausted_ledger = declared.ledger.clone();
        sync_ledger_pool(
            &mut exhausted_ledger,
            &ActorId::new("self"),
            &PoolId::new(STUNNING_FIST_POOL_ID),
            DailyCounter {
                spent: 19,
                capacity: 19,
            },
            PoolResetCadence::Daily,
        );
        let mut cleared_draft = draft.clone();
        cleared_draft.class_play.scene.resources.daily.clear();
        let blocked =
            engine.declare_stunning_fist_with_ledger(&cleared_draft, &exhausted_ledger, "foe", 10);
        assert!(matches!(blocked, Err(EngineError::RuleFailure(_))));

        // Empty Body reserves rounds, starts sustained clock + ethereal condition, and refunds unused rounds.
        let started = match engine.start_empty_body_with_ledger(&draft, &declared.ledger, 5) {
            Ok(out) => out,
            Err(err) => panic!("start_empty_body_with_ledger failed: {err}"),
        };
        assert!(is_sustained_clock_active(
            &started.ledger,
            &ActorId::new("self"),
            MONK_EMPTY_BODY_CLOCK_ID
        ));
        assert!(started
            .ledger
            .has_effective_condition(&ActorId::new("self"), &ConditionId::new("ethereal")));
        assert_eq!(
            martial_pool_counter(&started.ledger, MONK_EMPTY_BODY_POOL_ID, 0).spent,
            5
        );

        // Clearing ClassPlay empty_body cannot bypass an active ledger clock.
        let dup = engine.start_empty_body_with_ledger(&draft, &started.ledger, 1);
        assert!(matches!(dup, Err(EngineError::RuleFailure(_))));

        // Ending after 1 round (6 seconds) refunds 4 unused rounds on both mirror and ledger.
        let mut active_draft = draft.clone();
        active_draft.class_play = started.play.state.clone();
        active_draft.class_play.scene.encounter.seconds = 6;
        active_draft.class_play.combat.tactics.reactive_actions = Some(ReactiveActions {
            turn: 2,
            own_turn_open: true,
            ..Default::default()
        });
        let ended = match engine.end_empty_body_with_ledger(&active_draft, &started.ledger) {
            Ok(out) => out,
            Err(err) => panic!("end_empty_body_with_ledger failed: {err}"),
        };
        assert!(!is_sustained_clock_active(
            &ended.ledger,
            &ActorId::new("self"),
            MONK_EMPTY_BODY_CLOCK_ID
        ));
        assert_eq!(
            martial_pool_counter(&ended.ledger, MONK_EMPTY_BODY_POOL_ID, 0).spent,
            1
        );
        assert_eq!(
            ended
                .play
                .state
                .scene
                .resources
                .daily
                .get(MONK_EMPTY_BODY_MIRROR_KEY),
            Some(&1)
        );
    }

    #[test]
    fn ninja_ghost_ki_dodge_and_suppression_masks_enforce_ledger_authority() {
        let engine = build_martial_test_engine();
        let draft = draft_with_class("Ninja", 10);

        let ghost = match engine.activate_ninja_ghost_with_ledger(
            &draft,
            &EncounterLedger::new(),
            NinjaGhostMode::InvisibleStep,
            true,
            true,
        ) {
            Ok(out) => out,
            Err(err) => panic!("activate_ninja_ghost_with_ledger failed: {err}"),
        };
        assert_eq!(
            martial_pool_counter(&ghost.ledger, NINJA_KI_POOL_ID, 0).spent,
            1
        );
        assert!(is_sustained_clock_active(
            &ghost.ledger,
            &ActorId::new("self"),
            NINJA_GHOST_CLOCK_ID
        ));
        assert!(ghost
            .ledger
            .has_effective_condition(&ActorId::new("self"), &ConditionId::new("invisible")));

        // Ending after expiration clears the clock and retains authoritative ki expenditure.
        let mut expired_draft = draft.clone();
        expired_draft.class_play = ghost.play.state.clone();
        expired_draft.class_play.scene.encounter.seconds = 6;
        let ended = match engine.end_ninja_ghost_with_ledger(
            &expired_draft,
            &ghost.ledger,
            EndNinjaGhostRequest {
                standard_available: false,
                x: 0,
                y: 0,
                open_space: true,
                nearest_if_shunted: false,
                dice: &[],
                massive_roll: None,
            },
        ) {
            Ok(out) => out,
            Err(err) => panic!("end_ninja_ghost_with_ledger failed: {err}"),
        };
        assert!(!is_sustained_clock_active(
            &ended.ledger,
            &ActorId::new("self"),
            NINJA_GHOST_CLOCK_ID
        ));
        assert_eq!(
            martial_pool_counter(&ended.ledger, NINJA_KI_POOL_ID, 0).spent,
            1
        );

        // Ki Dodge records clock + concealed condition and respects non-destructive suppression mask.
        let mut next_turn = draft.clone();
        next_turn.class_play = ended.play.state.clone();
        next_turn.class_play.scene.encounter.seconds = 12;
        let dodged =
            match engine.activate_ninja_ki_dodge_with_ledger(&next_turn, &ended.ledger, true, true)
            {
                Ok(out) => out,
                Err(err) => panic!("activate_ninja_ki_dodge_with_ledger failed: {err}"),
            };
        assert_eq!(
            martial_pool_counter(&dodged.ledger, NINJA_KI_POOL_ID, 0).spent,
            2
        );
        assert!(is_sustained_clock_active(
            &dodged.ledger,
            &ActorId::new("self"),
            NINJA_KI_DODGE_CLOCK_ID
        ));
        assert!(dodged
            .ledger
            .has_effective_condition(&ActorId::new("self"), &ConditionId::new("concealed")));

        // Suppressing Ninja Ki in the ledger blocks Ki Dodge even when ClassPlay flag is false.
        let mut suppressed_draft = next_turn.clone();
        suppressed_draft
            .class_play
            .combat
            .tactics
            .ninja_ki_suppressed = true;
        let suppressed_ledger =
            match engine.sync_martial_stealth_encounter_ledger(&suppressed_draft) {
                Ok(l) => l,
                Err(err) => panic!("sync suppressed ledger failed: {err}"),
            };
        let blocked =
            engine.activate_ninja_ki_dodge_with_ledger(&next_turn, &suppressed_ledger, true, true);
        assert!(matches!(blocked, Err(EngineError::RuleFailure(_))));
    }

    #[test]
    fn samurai_kiai_favored_enemy_marks_swashbuckler_dodge_and_lockouts_sync() {
        let engine = build_martial_test_engine();

        // Samurai Kiai Smite daily pool authority.
        let mut samurai = draft_with_class("Samurai", 7);
        samurai.class_play.combat.tactics.reactive_actions = Some(ReactiveActions {
            turn: 1,
            own_turn_open: true,
            ..Default::default()
        });
        let kiai = match engine.activate_samurai_kiai_with_ledger(&samurai, &EncounterLedger::new())
        {
            Ok(out) => out,
            Err(err) => panic!("activate_samurai_kiai_with_ledger failed: {err}"),
        };
        let kiai_pool = martial_pool_counter(&kiai.ledger, SAMURAI_KIAI_POOL_ID, 0);
        assert_eq!(kiai_pool.capacity, 2);
        assert_eq!(kiai_pool.spent, 1);

        let mut exhausted_kiai = kiai.ledger.clone();
        sync_ledger_pool(
            &mut exhausted_kiai,
            &ActorId::new("self"),
            &PoolId::new(SAMURAI_KIAI_POOL_ID),
            DailyCounter {
                spent: 2,
                capacity: 2,
            },
            PoolResetCadence::Daily,
        );
        let mut fresh_turn_samurai = samurai.clone();
        fresh_turn_samurai.class_play.scene.resources.daily.clear();
        fresh_turn_samurai
            .class_play
            .combat
            .tactics
            .reactive_actions = Some(ReactiveActions {
            turn: 2,
            own_turn_open: true,
            ..Default::default()
        });
        let kiai_blocked =
            engine.activate_samurai_kiai_with_ledger(&fresh_turn_samurai, &exhausted_kiai);
        assert!(matches!(kiai_blocked, Err(EngineError::RuleFailure(_))));

        // Samurai Staredown 24h per-target lockout helper.
        let mut lockout_ledger = EncounterLedger::new();
        if let Err(err) =
            record_samurai_staredown_lockout(&mut lockout_ledger, "foe", 86_400, "Staredown")
        {
            panic!("record_samurai_staredown_lockout failed: {err}");
        }
        assert!(is_samurai_staredown_locked_out(&lockout_ledger, "foe"));

        // Ranger Favored Enemy relational marks synced from scene enemy identities.
        let mut ranger = draft_with_class("Ranger", 5);
        ranger.favored_enemies.push(FavoredEnemyAcquisition {
            ranger_level: 1,
            new_enemy: EnemyCategory {
                creature_type: "undead".to_string(),
                subtype: None,
            },
            increased_enemy: None,
        });
        ranger.favored_enemies.push(FavoredEnemyAcquisition {
            ranger_level: 5,
            new_enemy: EnemyCategory {
                creature_type: "dragon".to_string(),
                subtype: None,
            },
            increased_enemy: Some(EnemyCategory {
                creature_type: "undead".to_string(),
                subtype: None,
            }),
        });
        ranger
            .class_play
            .scene
            .actors
            .insert("lich".to_string(), test_actor(2, 0, "undead", false));
        let mut fe_ledger = EncounterLedger::new();
        let synced_count = match engine.sync_favored_enemy_marks_to_ledger(&ranger, &mut fe_ledger)
        {
            Ok(n) => n,
            Err(err) => panic!("sync_favored_enemy_marks_to_ledger failed: {err}"),
        };
        assert_eq!(synced_count, 1);
        let mark_key =
            RelationalMarkKey::new(ActorId::new("self"), FAVORED_ENEMY_MARK_KIND, "lich");
        let Some(mark) = fe_ledger.relational_marks.get(&mark_key) else {
            panic!("expected favored_enemy relational mark for lich");
        };
        assert!(mark
            .channel_deltas
            .iter()
            .any(|delta| delta.channel.as_str() == "combat.weapon_damage" && delta.amount == 4));

        // Swashbuckler Dodge relational mark + Quivering Palm lockout/clock + Lucky pool.
        let mut swash = draft_with_class("Swashbuckler", 11);
        swash.class_play.combat.tactics.swashbuckler_dodge_target = Some("foe".to_string());
        swash
            .class_play
            .martial_stealth
            .quivering_palms
            .insert("foe".to_string(), 86_400);
        let swash_ledger = match engine.sync_martial_stealth_encounter_ledger(&swash) {
            Ok(l) => l,
            Err(err) => panic!("sync swash ledger failed: {err}"),
        };
        assert_eq!(
            martial_pool_counter(&swash_ledger, SWASHBUCKLER_LUCKY_POOL_ID, 0).capacity,
            1
        );
        assert!(swash_ledger
            .relational_marks
            .contains_key(&RelationalMarkKey::new(
                ActorId::new("self"),
                SWASHBUCKLER_DODGE_MARK_KIND,
                "foe"
            )));
        assert!(is_quivering_palm_target_locked_out(&swash_ledger, "foe"));
        assert!(is_sustained_clock_active(
            &swash_ledger,
            &ActorId::new("self"),
            &quivering_palm_clock_id("foe")
        ));
    }
}
