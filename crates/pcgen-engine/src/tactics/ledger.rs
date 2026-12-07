//! Canonical `EncounterLedger` adapters for tactical Knight and combat-ward state.
//!
//! Tracks shared Knight's Challenge daily uses in Table 2 (`pools`), active challenge /
//! Shield Ally / external attack ward / Mounted Combat windows in Table 3
//! (`sustained_clocks`), directed Knight's Challenge / Shield Block / Shield Ally marks
//! in Table 4 (`relational_marks`), and per-target challenge & loyalty lockouts in
//! Table 7 (`cooldown_lockouts`), keeping legacy `ClassPlay` mirrors synchronized while
//! enforcing `EncounterLedger` authority in `*_with_ledger` entry points.

use crate::{
    attack_wards::ExternalAttackWardRequest,
    class_play::PlayResult,
    primitives::{
        ledger_error_to_engine_error,
        pool::{ledger_pool_counter, sync_ledger_pool, DailyCounter},
        timed::{
            is_lockout_active, is_sustained_clock_active, record_lockout_seconds,
            sync_ledger_clock_from_seconds, SECONDS_PER_HOUR, SECONDS_PER_ROUND,
        },
    },
    CharacterDraft, Engine, EngineError, EngineResult,
};
use pcgen_core::{
    class_play::ClassPlay,
    combat::AttackWardKind,
    encounter_ledger::{
        ApplyMarkRequest, EncounterLedger, LockoutKey, PoolKey, RelationalMarkKey,
        StartClockRequest,
    },
    mechanisms::{ActorId, ChannelDelta, MechanismId, PoolId, PoolResetCadence},
    tactics::ShieldAllyMitigation,
};

/// Canonical Table 2 daily pool ID for shared Knight's Challenge uses
/// (Fighting Challenge, Test of Mettle, Daunting Challenge, Call to Battle,
/// Bond of Loyalty, and Loyal Beyond Death).
pub const KNIGHTS_CHALLENGE_POOL_ID: &str = "tactics:knights_challenge";
/// Legacy `ClassPlay.scene.resources.daily` mirror key for Knight's Challenge.
pub const KNIGHTS_CHALLENGE_DAILY_KEY: &str = "Knight: Knight's Challenge";

/// Canonical Table 3 clock ID for an active Fighting Challenge window.
pub const FIGHTING_CHALLENGE_CLOCK_ID: &str = "tactics:fighting_challenge";
/// Prefix for Table 3 per-target Test of Mettle active duration clocks.
pub const TEST_OF_METTLE_CLOCK_PREFIX: &str = "tactics:test_of_mettle:";
/// Canonical Table 3 clock ID for an active Loyal Beyond Death survival round.
pub const LOYAL_DEATH_CLOCK_ID: &str = "tactics:loyal_beyond_death";
/// Canonical Table 3 clock ID for an active Shield Ally guard window.
pub const SHIELD_ALLY_CLOCK_ID: &str = "tactics:shield_ally";
/// Prefix for Table 3 external attack ward duration clocks (keyed on target actor).
pub const EXTERNAL_ATTACK_WARD_CLOCK_PREFIX: &str = "tactics:external_attack_ward:";
/// Canonical Table 3 clock ID for a Mounted Combat once-per-round reaction window.
pub const MOUNTED_COMBAT_CLOCK_ID: &str = "tactics:mounted_combat_reaction";

/// Canonical Table 4 relational mark kind for Fighting Challenge (`(self, kind, target)`).
pub const FIGHTING_CHALLENGE_MARK_KIND: &str = "fighting_challenge";
/// Canonical Table 4 relational mark kind for Test of Mettle (`(self, kind, target)`).
pub const TEST_OF_METTLE_MARK_KIND: &str = "test_of_mettle";
/// Canonical Table 4 relational mark kind for Shield Block designated opponent.
pub const SHIELD_BLOCK_MARK_KIND: &str = "shield_block";
/// Canonical Table 4 relational mark kind for Shield Ally warded ally (`(self, shield_ally, ally)`).
pub const SHIELD_ALLY_MARK_KIND: &str = "shield_ally";

/// Canonical Table 7 per-target daily lockout kind for Test of Mettle.
pub const METTLE_TARGET_LOCKOUT_KIND: &str = "tactics:test_of_mettle_target";
/// Canonical Table 7 per-target daily lockout kind for Daunting Challenge.
pub const DAUNTING_TARGET_LOCKOUT_KIND: &str = "tactics:daunting_challenge_target";
/// Canonical Table 7 per-target lockout prefix for resolved Call to Battle fear sources.
pub const CALL_TO_BATTLE_LOCKOUT_PREFIX: &str = "tactics:call_to_battle:";
/// Canonical Table 7 self lockout kind for once-per-round Bond of Loyalty.
pub const BOND_OF_LOYALTY_LOCKOUT_KIND: &str = "tactics:bond_of_loyalty";
/// Canonical Table 7 self lockout kind for once-per-round Mounted Combat reaction.
pub const MOUNTED_COMBAT_LOCKOUT_KIND: &str = "tactics:mounted_combat_round";

/// Canonical Table 2 [`PoolId`] for shared Knight's Challenge uses.
pub fn knights_challenge_pool_id() -> PoolId {
    PoolId::new(KNIGHTS_CHALLENGE_POOL_ID)
}

/// Stable Table 3 `clock_id` for an active Test of Mettle window on `target`.
pub fn test_of_mettle_clock_id(target: &str) -> String {
    format!("{TEST_OF_METTLE_CLOCK_PREFIX}{target}")
}

/// Stable Table 3 `clock_id` for an active external attack ward `ward_id`.
pub fn external_attack_ward_clock_id(ward_id: &str) -> String {
    format!("{EXTERNAL_ATTACK_WARD_CLOCK_PREFIX}{ward_id}")
}

/// Stable Table 7 lockout kind for a resolved Call to Battle fear source `rally_id`.
pub fn call_to_battle_lockout_kind(rally_id: &str) -> String {
    format!("{CALL_TO_BATTLE_LOCKOUT_PREFIX}{rally_id}")
}

/// Return `true` when Fighting Challenge is currently active on `actor` in `EncounterLedger`.
pub fn is_fighting_challenge_active(ledger: &EncounterLedger, actor: &ActorId) -> bool {
    is_sustained_clock_active(ledger, actor, FIGHTING_CHALLENGE_CLOCK_ID)
}

/// Return `true` when Shield Ally protection is currently active on `actor` in `EncounterLedger`.
pub fn is_shield_ally_active(ledger: &EncounterLedger, actor: &ActorId) -> bool {
    is_sustained_clock_active(ledger, actor, SHIELD_ALLY_CLOCK_ID)
}

/// Return `true` when external attack ward `ward_id` is active on `target` in `EncounterLedger`.
pub fn is_external_attack_ward_active(
    ledger: &EncounterLedger,
    target: &ActorId,
    ward_id: &str,
) -> bool {
    is_sustained_clock_active(ledger, target, &external_attack_ward_clock_id(ward_id))
}

/// Return `true` when a Mounted Combat reaction window is currently active on `actor`.
pub fn is_mounted_combat_reaction_active(ledger: &EncounterLedger, actor: &ActorId) -> bool {
    is_sustained_clock_active(ledger, actor, MOUNTED_COMBAT_CLOCK_ID)
}

/// Return `true` when `target` is currently locked out from `kind` by `source` in Table 7.
pub fn is_challenge_target_locked_out(
    ledger: &EncounterLedger,
    source: &ActorId,
    kind: &str,
    target: &ActorId,
) -> bool {
    is_lockout_active(
        ledger,
        &LockoutKey::per_target(source.clone(), kind, target.clone()),
    )
}

/// Return `true` when `actor` has an active Bond of Loyalty once-per-round lockout in Table 7.
pub fn is_bond_of_loyalty_locked_out(ledger: &EncounterLedger, actor: &ActorId) -> bool {
    is_lockout_active(
        ledger,
        &LockoutKey::self_only(actor.clone(), BOND_OF_LOYALTY_LOCKOUT_KIND),
    )
}

/// Resolve total Knight's Challenge daily capacity (`base + extra_challenge`).
pub fn knights_challenge_capacity(engine: &Engine, d: &CharacterDraft, state: &ClassPlay) -> u32 {
    let base = engine
        .class_feature_values(d)
        .ok()
        .and_then(|features| {
            features
                .into_iter()
                .find(|f| f.class_id == "Knight" && f.name == "Knight's Challenge")
                .and_then(|f| f.daily_uses)
        })
        .unwrap_or_else(|| {
            let level = d.level_in_class("Knight");
            if level == 0 {
                0
            } else {
                let cha = d.stats.get("CHA").copied().unwrap_or(10);
                let cha_mod = (cha - 10).div_euclid(2);
                ((level as i32) / 2 + cha_mod).max(1) as u32
            }
        });
    base.saturating_add(state.combat.tactics.extra_challenge)
}

const fn shield_block_ac_bonus(knight_level: u32) -> i32 {
    if knight_level >= 20 {
        3
    } else if knight_level >= 11 {
        2
    } else if knight_level >= 2 {
        1
    } else {
        0
    }
}

const fn attack_ward_slug(kind: AttackWardKind) -> &'static str {
    match kind {
        AttackWardKind::EntropicShield => "entropic_shield",
        AttackWardKind::AuraOfUnluck => "aura_of_unluck",
    }
}

fn remaining_rounds(expires: u64, now: u64) -> u32 {
    u32::try_from(expires.saturating_sub(now).div_ceil(SECONDS_PER_ROUND))
        .unwrap_or(u32::MAX)
        .max(1)
}

fn shield_ally_remaining_rounds(state: &ClassPlay, now: u64) -> Option<u32> {
    let protection = state.combat.tactics.shield_ally.as_ref()?;
    if let Some(end_turn) = protection.ends_on_own_turn {
        let current_turn = state
            .combat
            .tactics
            .reactive_actions
            .as_ref()
            .map(|ra| ra.turn)?;
        if current_turn < end_turn {
            let rem = u32::try_from(end_turn.saturating_sub(current_turn))
                .unwrap_or(u32::MAX)
                .max(1);
            Some(rem)
        } else {
            None
        }
    } else if protection.expires > now {
        Some(remaining_rounds(protection.expires, now))
    } else {
        None
    }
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

fn sync_tactics_pools(
    engine: &Engine,
    d: &CharacterDraft,
    state: &ClassPlay,
    ledger: &mut EncounterLedger,
    self_actor: &ActorId,
) {
    let pool_id = knights_challenge_pool_id();
    let capacity = knights_challenge_capacity(engine, d, state);
    let mirror_spent = state
        .scene
        .resources
        .daily
        .get(KNIGHTS_CHALLENGE_DAILY_KEY)
        .copied()
        .unwrap_or(0);
    let existing_spent = ledger
        .pools
        .get(&PoolKey::new(self_actor.clone(), pool_id.clone()))
        .map_or(0, |pool| pool.spent);
    let effective_spent = existing_spent.max(mirror_spent);
    if capacity > 0 || effective_spent > 0 {
        let effective_cap = if capacity > 0 {
            capacity
        } else {
            effective_spent
        };
        sync_ledger_pool(
            ledger,
            self_actor,
            &pool_id,
            DailyCounter {
                spent: effective_spent,
                capacity: effective_cap,
            },
            PoolResetCadence::Daily,
        );
    }
}

fn sync_challenge_clocks_and_marks(
    state: &ClassPlay,
    ledger: &mut EncounterLedger,
    self_actor: &ActorId,
    now: u64,
) -> EngineResult<()> {
    cease_prefixed_clocks(ledger, self_actor, TEST_OF_METTLE_CLOCK_PREFIX)?;
    ledger.relational_marks.retain(|k, _| {
        !(k.source == *self_actor
            && (k.kind == FIGHTING_CHALLENGE_MARK_KIND || k.kind == TEST_OF_METTLE_MARK_KIND))
    });

    if let Some(challenge) = state
        .combat
        .tactics
        .fighting
        .as_ref()
        .filter(|c| c.expires > now)
    {
        let rem = remaining_rounds(challenge.expires, now);
        ledger
            .start_clock(StartClockRequest {
                actor: self_actor.clone(),
                clock_id: FIGHTING_CHALLENGE_CLOCK_ID.to_string(),
                mechanism_id: MechanismId::new("tactics:fighting_challenge"),
                display_name: format!(
                    "Fighting Challenge vs {} (+{})",
                    challenge.target, challenge.bonus
                ),
                concurrency: None,
                max_duration_rounds: Some(rem),
                linger_rounds: 0,
                on_cease_conditions: Vec::new(),
                evict_ids: Vec::new(),
            })
            .map_err(ledger_error_to_engine_error)?;
        ledger
            .apply_relational_mark(ApplyMarkRequest {
                source: self_actor.clone(),
                kind: FIGHTING_CHALLENGE_MARK_KIND.to_string(),
                target: ActorId::new(challenge.target.as_str()),
                mechanism_id: MechanismId::new("tactics:fighting_challenge"),
                duration_rounds: Some(rem),
                max_targets_per_source: 1,
                replace_oldest_on_exceed: true,
                bypass_dr: false,
                channel_deltas: vec![
                    ChannelDelta::new("combat.attack", "morale", challenge.bonus),
                    ChannelDelta::new("combat.damage", "morale", challenge.bonus),
                    ChannelDelta::new("save.will", "morale", challenge.bonus),
                ],
                target_cooldown_hours: None,
            })
            .map_err(ledger_error_to_engine_error)?;
    } else {
        ledger
            .cease_clock(self_actor, FIGHTING_CHALLENGE_CLOCK_ID)
            .map_err(ledger_error_to_engine_error)?;
    }

    for (target, &expires) in &state.combat.tactics.mettle {
        if expires <= now {
            continue;
        }
        let rem = remaining_rounds(expires, now);
        ledger
            .start_clock(StartClockRequest {
                actor: self_actor.clone(),
                clock_id: test_of_mettle_clock_id(target),
                mechanism_id: MechanismId::new("tactics:test_of_mettle"),
                display_name: format!("Test of Mettle on {target}"),
                concurrency: None,
                max_duration_rounds: Some(rem),
                linger_rounds: 0,
                on_cease_conditions: Vec::new(),
                evict_ids: Vec::new(),
            })
            .map_err(ledger_error_to_engine_error)?;
        ledger
            .apply_relational_mark(ApplyMarkRequest {
                source: self_actor.clone(),
                kind: TEST_OF_METTLE_MARK_KIND.to_string(),
                target: ActorId::new(target.as_str()),
                mechanism_id: MechanismId::new("tactics:test_of_mettle"),
                duration_rounds: Some(rem),
                max_targets_per_source: 0,
                replace_oldest_on_exceed: false,
                bypass_dr: false,
                channel_deltas: Vec::new(),
                target_cooldown_hours: None,
            })
            .map_err(ledger_error_to_engine_error)?;
    }

    if let Some(open_survival) = state
        .combat
        .loyal_death_uses
        .iter()
        .find(|record| record.ended.is_none() && record.expires > now)
    {
        ledger
            .start_clock(StartClockRequest {
                actor: self_actor.clone(),
                clock_id: LOYAL_DEATH_CLOCK_ID.to_string(),
                mechanism_id: MechanismId::new("tactics:loyal_beyond_death"),
                display_name: format!("Loyal Beyond Death ({})", open_survival.hit),
                concurrency: None,
                max_duration_rounds: Some(remaining_rounds(open_survival.expires, now)),
                linger_rounds: 0,
                on_cease_conditions: Vec::new(),
                evict_ids: Vec::new(),
            })
            .map_err(ledger_error_to_engine_error)?;
    } else {
        ledger
            .cease_clock(self_actor, LOYAL_DEATH_CLOCK_ID)
            .map_err(ledger_error_to_engine_error)?;
    }

    Ok(())
}

fn sync_shield_and_mounted_clocks_and_marks(
    d: &CharacterDraft,
    state: &ClassPlay,
    ledger: &mut EncounterLedger,
    self_actor: &ActorId,
    now: u64,
) -> EngineResult<()> {
    ledger.relational_marks.retain(|k, _| {
        !(k.source == *self_actor
            && (k.kind == SHIELD_BLOCK_MARK_KIND || k.kind == SHIELD_ALLY_MARK_KIND))
    });

    if let Some(opponent) = &state.combat.tactics.shield_block_target {
        let bonus = shield_block_ac_bonus(d.level_in_class("Knight"));
        let deltas = if bonus > 0 {
            vec![ChannelDelta::new("defense.ac", "shield", bonus)]
        } else {
            Vec::new()
        };
        ledger
            .apply_relational_mark(ApplyMarkRequest {
                source: self_actor.clone(),
                kind: SHIELD_BLOCK_MARK_KIND.to_string(),
                target: ActorId::new(opponent.as_str()),
                mechanism_id: MechanismId::new("tactics:shield_block"),
                duration_rounds: None,
                max_targets_per_source: 1,
                replace_oldest_on_exceed: true,
                bypass_dr: false,
                channel_deltas: deltas,
                target_cooldown_hours: None,
            })
            .map_err(ledger_error_to_engine_error)?;
    }

    if let (Some(protection), Some(rem)) = (
        state.combat.tactics.shield_ally.as_ref(),
        shield_ally_remaining_rounds(state, now),
    ) {
        ledger
            .start_clock(StartClockRequest {
                actor: self_actor.clone(),
                clock_id: SHIELD_ALLY_CLOCK_ID.to_string(),
                mechanism_id: MechanismId::new("tactics:shield_ally"),
                display_name: format!("Shield Ally protecting {}", protection.ally),
                concurrency: None,
                max_duration_rounds: Some(rem),
                linger_rounds: 0,
                on_cease_conditions: Vec::new(),
                evict_ids: Vec::new(),
            })
            .map_err(ledger_error_to_engine_error)?;
        ledger
            .apply_relational_mark(ApplyMarkRequest {
                source: self_actor.clone(),
                kind: SHIELD_ALLY_MARK_KIND.to_string(),
                target: ActorId::new(protection.ally.as_str()),
                mechanism_id: MechanismId::new("tactics:shield_ally"),
                duration_rounds: Some(rem),
                max_targets_per_source: 1,
                replace_oldest_on_exceed: true,
                bypass_dr: false,
                channel_deltas: Vec::new(),
                target_cooldown_hours: None,
            })
            .map_err(ledger_error_to_engine_error)?;
    } else {
        ledger
            .cease_clock(self_actor, SHIELD_ALLY_CLOCK_ID)
            .map_err(ledger_error_to_engine_error)?;
    }

    let mounted_turn_active = state.combat.mounted_combat_used_turn.is_some()
        && state
            .combat
            .tactics
            .reactive_actions
            .as_ref()
            .is_some_and(|ra| state.combat.mounted_combat_used_turn == Some(ra.turn));
    let mounted_next = state.combat.tactics.mounted_combat_next_use;
    if mounted_next > now || mounted_turn_active {
        let rem = if mounted_next > now {
            remaining_rounds(mounted_next, now)
        } else {
            1
        };
        ledger
            .start_clock(StartClockRequest {
                actor: self_actor.clone(),
                clock_id: MOUNTED_COMBAT_CLOCK_ID.to_string(),
                mechanism_id: MechanismId::new("tactics:mounted_combat"),
                display_name: "Mounted Combat reaction window".to_string(),
                concurrency: None,
                max_duration_rounds: Some(rem),
                linger_rounds: 0,
                on_cease_conditions: Vec::new(),
                evict_ids: Vec::new(),
            })
            .map_err(ledger_error_to_engine_error)?;
    } else {
        ledger
            .cease_clock(self_actor, MOUNTED_COMBAT_CLOCK_ID)
            .map_err(ledger_error_to_engine_error)?;
    }

    Ok(())
}

fn sync_external_attack_wards_to_ledger(
    state: &ClassPlay,
    ledger: &mut EncounterLedger,
    now: u64,
) -> EngineResult<()> {
    for ward in &state.combat.external_attack_wards {
        let target = ActorId::new(ward.target.as_str());
        let clock_id = external_attack_ward_clock_id(&ward.id);
        if ward.ended.is_none() && ward.started <= now && ward.expires > now {
            ledger
                .start_clock(StartClockRequest {
                    actor: target,
                    clock_id,
                    mechanism_id: MechanismId::new(format!(
                        "tactics:external_attack_ward:{}",
                        attack_ward_slug(ward.kind)
                    )),
                    display_name: format!("{:?} ({})", ward.kind, ward.id),
                    concurrency: None,
                    max_duration_rounds: Some(remaining_rounds(ward.expires, now)),
                    linger_rounds: 0,
                    on_cease_conditions: Vec::new(),
                    evict_ids: Vec::new(),
                })
                .map_err(ledger_error_to_engine_error)?;
        } else {
            ledger
                .cease_clock(&target, &clock_id)
                .map_err(ledger_error_to_engine_error)?;
        }
    }
    Ok(())
}

fn sync_tactics_lockouts(
    state: &ClassPlay,
    ledger: &mut EncounterLedger,
    self_actor: &ActorId,
    now: u64,
) -> EngineResult<()> {
    let day_seconds = 24 * SECONDS_PER_HOUR;
    for target in &state.combat.tactics.mettle_used {
        let key = LockoutKey::per_target(
            self_actor.clone(),
            METTLE_TARGET_LOCKOUT_KIND,
            target.as_str(),
        );
        if !is_lockout_active(ledger, &key) {
            let _ = record_lockout_seconds(
                ledger,
                key,
                day_seconds,
                "Test of Mettle once-per-day per-target lockout",
            )?;
        }
    }
    for target in &state.combat.tactics.daunting_used {
        let key = LockoutKey::per_target(
            self_actor.clone(),
            DAUNTING_TARGET_LOCKOUT_KIND,
            target.as_str(),
        );
        if !is_lockout_active(ledger, &key) {
            let _ = record_lockout_seconds(
                ledger,
                key,
                day_seconds,
                "Daunting Challenge once-per-day per-target lockout",
            )?;
        }
    }
    for (rally_id, rally) in &state.combat.tactics.rally_effects {
        if rally.ended && rally.expires > now {
            let key = LockoutKey::per_target(
                self_actor.clone(),
                call_to_battle_lockout_kind(rally_id),
                rally.target.as_str(),
            );
            let _ = record_lockout_seconds(
                ledger,
                key,
                rally.expires.saturating_sub(now),
                format!("Call to Battle resolved fear source {rally_id}"),
            )?;
        }
    }

    let loyalty_key = LockoutKey::self_only(self_actor.clone(), BOND_OF_LOYALTY_LOCKOUT_KIND);
    let loyalty_turn_active = state.combat.tactics.loyalty_action_turn.is_some()
        && state
            .combat
            .tactics
            .reactive_actions
            .as_ref()
            .is_some_and(|ra| {
                ra.own_turn_open && state.combat.tactics.loyalty_action_turn == Some(ra.turn)
            });
    if state.combat.tactics.loyalty_next_use > now {
        let _ = record_lockout_seconds(
            ledger,
            loyalty_key,
            state.combat.tactics.loyalty_next_use.saturating_sub(now),
            "Bond of Loyalty once-per-round lockout",
        )?;
    } else if loyalty_turn_active && !is_lockout_active(ledger, &loyalty_key) {
        let _ = record_lockout_seconds(
            ledger,
            loyalty_key,
            SECONDS_PER_ROUND,
            "Bond of Loyalty once-per-turn lockout",
        )?;
    }

    let mounted_key = LockoutKey::self_only(self_actor.clone(), MOUNTED_COMBAT_LOCKOUT_KIND);
    let mounted_turn_active = state.combat.mounted_combat_used_turn.is_some()
        && state
            .combat
            .tactics
            .reactive_actions
            .as_ref()
            .is_some_and(|ra| state.combat.mounted_combat_used_turn == Some(ra.turn));
    if state.combat.tactics.mounted_combat_next_use > now {
        let _ = record_lockout_seconds(
            ledger,
            mounted_key,
            state
                .combat
                .tactics
                .mounted_combat_next_use
                .saturating_sub(now),
            "Mounted Combat once-per-round reaction lockout",
        )?;
    } else if mounted_turn_active && !is_lockout_active(ledger, &mounted_key) {
        let _ = record_lockout_seconds(
            ledger,
            mounted_key,
            SECONDS_PER_ROUND,
            "Mounted Combat once-per-round reaction lockout",
        )?;
    }

    Ok(())
}

/// Synchronize all tactical Knight pools (Table 2), active duration clocks (Table 3),
/// relational marks (Table 4), and per-target/round lockouts (Table 7) from `state`
/// onto `EncounterLedger` without erasing unrelated ledger tables.
pub fn sync_tactics_to_ledger(
    engine: &Engine,
    d: &CharacterDraft,
    state: &ClassPlay,
    ledger: &mut EncounterLedger,
) -> EngineResult<()> {
    let now = state.scene.encounter.seconds;
    sync_ledger_clock_from_seconds(ledger, now)?;
    let self_actor = ActorId::new("self");
    sync_tactics_pools(engine, d, state, ledger, &self_actor);
    sync_challenge_clocks_and_marks(state, ledger, &self_actor, now)?;
    sync_shield_and_mounted_clocks_and_marks(d, state, ledger, &self_actor, now)?;
    sync_external_attack_wards_to_ledger(state, ledger, now)?;
    sync_tactics_lockouts(state, ledger, &self_actor, now)?;
    Ok(())
}

/// Paired `ClassPlay` + canonical `EncounterLedger` result for tactics operations.
#[derive(Debug)]
pub struct TacticsLedgerOutcome {
    pub play: PlayResult,
    pub ledger: EncounterLedger,
    pub challenge_pool: DailyCounter,
}

fn build_tactics_outcome(
    engine: &Engine,
    d: &CharacterDraft,
    play: PlayResult,
    ledger: EncounterLedger,
) -> TacticsLedgerOutcome {
    let self_actor = ActorId::new("self");
    let cap = knights_challenge_capacity(engine, d, &play.state);
    let challenge_pool =
        ledger_pool_counter(&ledger, &self_actor, &knights_challenge_pool_id(), cap);
    TacticsLedgerOutcome {
        play,
        ledger,
        challenge_pool,
    }
}

impl Engine {
    /// Project Knight's Challenge daily pool, active tactical clocks, relational marks,
    /// and per-target/round lockouts from `d.class_play` onto `d.encounter_ledger`.
    pub fn sync_tactics_encounter_ledger(
        &self,
        d: &CharacterDraft,
    ) -> EngineResult<EncounterLedger> {
        let mut ledger = d.encounter_ledger.clone();
        sync_tactics_to_ledger(self, d, &d.class_play, &mut ledger)?;
        Ok(ledger)
    }

    /// Record an attack event for challenge tracking while authoritatively clearing any
    /// active Test of Mettle relational mark and clock in `EncounterLedger` (preserving
    /// Table 7 per-target daily lockouts) and mirroring back into `PlayResult.state`.
    pub fn record_challenge_attack_with_ledger(
        &self,
        d: &CharacterDraft,
        ledger: &EncounterLedger,
        attacker: &str,
        target: &str,
    ) -> EngineResult<TacticsLedgerOutcome> {
        let mut next_ledger = ledger.clone();
        let now = d.class_play.scene.encounter.seconds;
        sync_ledger_clock_from_seconds(&mut next_ledger, now)?;
        let self_actor = ActorId::new("self");
        let mark_key = RelationalMarkKey::new(self_actor.clone(), TEST_OF_METTLE_MARK_KIND, target);
        let clock_id = test_of_mettle_clock_id(target);
        let active_in_ledger = next_ledger
            .relational_marks
            .get(&mark_key)
            .is_some_and(|mark| mark.active)
            || is_sustained_clock_active(&next_ledger, &self_actor, &clock_id);

        let mut effective = d.clone();
        if attacker != "self"
            && active_in_ledger
            && !effective
                .class_play
                .combat
                .tactics
                .mettle
                .contains_key(target)
        {
            effective
                .class_play
                .combat
                .tactics
                .mettle
                .insert(target.to_string(), now.saturating_add(SECONDS_PER_ROUND));
        }

        let play = self.record_challenge_attack(&effective, attacker, target)?;
        if attacker != "self" {
            next_ledger.relational_marks.remove(&mark_key);
            next_ledger
                .cease_clock(&self_actor, &clock_id)
                .map_err(ledger_error_to_engine_error)?;
        }
        sync_tactics_pools(self, d, &play.state, &mut next_ledger, &self_actor);
        sync_tactics_lockouts(&play.state, &mut next_ledger, &self_actor, now)?;
        Ok(build_tactics_outcome(self, d, play, next_ledger))
    }

    /// Designate a Shield Block opponent while replacing the canonical Table 4 relational
    /// mark `(self, shield_block, opponent)` in `EncounterLedger` and mirroring into `ClassPlay`.
    pub fn designate_shield_block_with_ledger(
        &self,
        d: &CharacterDraft,
        ledger: &EncounterLedger,
        opponent: &str,
        during_own_action: bool,
    ) -> EngineResult<TacticsLedgerOutcome> {
        let mut next_ledger = ledger.clone();
        let now = d.class_play.scene.encounter.seconds;
        sync_ledger_clock_from_seconds(&mut next_ledger, now)?;
        let play = self.designate_shield_block(d, opponent, during_own_action)?;
        let self_actor = ActorId::new("self");
        let bonus = shield_block_ac_bonus(d.level_in_class("Knight"));
        let deltas = if bonus > 0 {
            vec![ChannelDelta::new("defense.ac", "shield", bonus)]
        } else {
            Vec::new()
        };
        next_ledger
            .apply_relational_mark(ApplyMarkRequest {
                source: self_actor.clone(),
                kind: SHIELD_BLOCK_MARK_KIND.to_string(),
                target: ActorId::new(opponent),
                mechanism_id: MechanismId::new("tactics:shield_block"),
                duration_rounds: None,
                max_targets_per_source: 1,
                replace_oldest_on_exceed: true,
                bypass_dr: false,
                channel_deltas: deltas,
                target_cooldown_hours: None,
            })
            .map_err(ledger_error_to_engine_error)?;
        sync_tactics_pools(self, d, &play.state, &mut next_ledger, &self_actor);
        sync_tactics_lockouts(&play.state, &mut next_ledger, &self_actor, now)?;
        Ok(build_tactics_outcome(self, d, play, next_ledger))
    }

    /// Activate Shield Ally while enforcing an authoritative Table 3 guard clock in
    /// `EncounterLedger` (preventing cleared `ClassPlay` mirrors from re-activating over an
    /// active guard window) and recording the `(self, shield_ally, ally)` Table 4 mark.
    pub fn activate_shield_ally_with_ledger(
        &self,
        d: &CharacterDraft,
        ledger: &EncounterLedger,
        ally: &str,
        mitigation: ShieldAllyMitigation,
        immediate_available: bool,
    ) -> EngineResult<TacticsLedgerOutcome> {
        let mut next_ledger = ledger.clone();
        let now = d.class_play.scene.encounter.seconds;
        sync_ledger_clock_from_seconds(&mut next_ledger, now)?;
        let self_actor = ActorId::new("self");
        if is_shield_ally_active(&next_ledger, &self_actor) {
            return Err(EngineError::rule_failure(
                "Shield Ally guard window is already active in the encounter ledger; end it at the knight's next turn before reactivating",
            ));
        }
        let play = self.activate_shield_ally(d, ally, mitigation, immediate_available)?;
        let rem = shield_ally_remaining_rounds(&play.state, now).unwrap_or(1);
        next_ledger
            .start_clock(StartClockRequest {
                actor: self_actor.clone(),
                clock_id: SHIELD_ALLY_CLOCK_ID.to_string(),
                mechanism_id: MechanismId::new("tactics:shield_ally"),
                display_name: format!("Shield Ally protecting {ally}"),
                concurrency: None,
                max_duration_rounds: Some(rem),
                linger_rounds: 0,
                on_cease_conditions: Vec::new(),
                evict_ids: Vec::new(),
            })
            .map_err(ledger_error_to_engine_error)?;
        next_ledger
            .apply_relational_mark(ApplyMarkRequest {
                source: self_actor.clone(),
                kind: SHIELD_ALLY_MARK_KIND.to_string(),
                target: ActorId::new(ally),
                mechanism_id: MechanismId::new("tactics:shield_ally"),
                duration_rounds: Some(rem),
                max_targets_per_source: 1,
                replace_oldest_on_exceed: true,
                bypass_dr: false,
                channel_deltas: Vec::new(),
                target_cooldown_hours: None,
            })
            .map_err(ledger_error_to_engine_error)?;
        sync_tactics_pools(self, d, &play.state, &mut next_ledger, &self_actor);
        sync_tactics_lockouts(&play.state, &mut next_ledger, &self_actor, now)?;
        Ok(build_tactics_outcome(self, d, play, next_ledger))
    }

    /// End Shield Ally at the knight's next turn, ceasing the Table 3 guard clock and
    /// removing the `(self, shield_ally, ally)` Table 4 relational mark in `EncounterLedger`.
    pub fn end_shield_ally_with_ledger(
        &self,
        d: &CharacterDraft,
        ledger: &EncounterLedger,
    ) -> EngineResult<TacticsLedgerOutcome> {
        let mut next_ledger = ledger.clone();
        let now = d.class_play.scene.encounter.seconds;
        sync_ledger_clock_from_seconds(&mut next_ledger, now)?;
        let play = self.end_shield_ally_at_next_turn(d)?;
        let self_actor = ActorId::new("self");
        next_ledger
            .cease_clock(&self_actor, SHIELD_ALLY_CLOCK_ID)
            .map_err(ledger_error_to_engine_error)?;
        next_ledger
            .relational_marks
            .retain(|k, _| !(k.source == self_actor && k.kind == SHIELD_ALLY_MARK_KIND));
        sync_tactics_pools(self, d, &play.state, &mut next_ledger, &self_actor);
        sync_tactics_lockouts(&play.state, &mut next_ledger, &self_actor, now)?;
        Ok(build_tactics_outcome(self, d, play, next_ledger))
    }

    /// Execute Bond of Loyalty while enforcing authoritative Table 2 Knight's Challenge
    /// daily pool limits and Table 7 once-per-round lockouts in `EncounterLedger`, even
    /// when `ClassPlay` mirror counters or cooldown fields have been cleared.
    pub fn bond_of_loyalty_with_ledger(
        &self,
        d: &CharacterDraft,
        ledger: &EncounterLedger,
        key: &str,
        native_spell: bool,
        roll: u32,
    ) -> EngineResult<TacticsLedgerOutcome> {
        let mut next_ledger = ledger.clone();
        let now = d.class_play.scene.encounter.seconds;
        sync_ledger_clock_from_seconds(&mut next_ledger, now)?;
        let self_actor = ActorId::new("self");
        let loyalty_lockout =
            LockoutKey::self_only(self_actor.clone(), BOND_OF_LOYALTY_LOCKOUT_KIND);
        if is_lockout_active(&next_ledger, &loyalty_lockout) {
            return Err(EngineError::rule_failure(
                "Bond of Loyalty has already been used this round",
            ));
        }
        let pool_key = PoolKey::new(self_actor.clone(), knights_challenge_pool_id());
        if next_ledger
            .pools
            .get(&pool_key)
            .is_some_and(|pool| pool.remaining() == 0)
        {
            return Err(EngineError::rule_failure(
                "No Knight's Challenge uses remain",
            ));
        }
        let mut effective = d.clone();
        if let Some(pool) = next_ledger.pools.get(&pool_key) {
            let mirror_spent = effective
                .class_play
                .scene
                .resources
                .daily
                .get(KNIGHTS_CHALLENGE_DAILY_KEY)
                .copied()
                .unwrap_or(0);
            if pool.spent > mirror_spent {
                effective
                    .class_play
                    .scene
                    .resources
                    .daily
                    .insert(KNIGHTS_CHALLENGE_DAILY_KEY.to_string(), pool.spent);
            }
        }
        let play = self.bond_of_loyalty(&effective, key, native_spell, roll)?;
        sync_tactics_pools(self, d, &play.state, &mut next_ledger, &self_actor);
        sync_tactics_lockouts(&play.state, &mut next_ledger, &self_actor, now)?;
        Ok(build_tactics_outcome(self, d, play, next_ledger))
    }

    /// Record an external attack ward while enforcing uniqueness against active Table 3
    /// ward clocks in `EncounterLedger` and starting the canonical ward clock on `req.target`.
    pub fn record_external_attack_ward_with_ledger(
        &self,
        d: &CharacterDraft,
        ledger: &EncounterLedger,
        req: ExternalAttackWardRequest<'_>,
    ) -> EngineResult<TacticsLedgerOutcome> {
        let mut next_ledger = ledger.clone();
        let now = d.class_play.scene.encounter.seconds;
        sync_ledger_clock_from_seconds(&mut next_ledger, now)?;
        let ward_clock_id = external_attack_ward_clock_id(req.id);
        let duplicate_in_ledger = next_ledger.sustained_clocks.keys().any(|k| {
            k.clock_id == ward_clock_id
                && is_sustained_clock_active(&next_ledger, &k.actor, &k.clock_id)
        });
        if duplicate_in_ledger {
            return Err(EngineError::invalid_input(
                "Record a unique actual external Entropic Shield/Aura of Unluck effect, remaining duration and original source; self uses its native ability lifecycle",
            ));
        }
        let play = self.record_external_attack_ward(d, req)?;
        let target = ActorId::new(req.target);
        let expires = now
            .checked_add(req.remaining_seconds)
            .ok_or_else(|| EngineError::overflow("Ward expiration overflow"))?;
        next_ledger
            .start_clock(StartClockRequest {
                actor: target,
                clock_id: ward_clock_id,
                mechanism_id: MechanismId::new(format!(
                    "tactics:external_attack_ward:{}",
                    attack_ward_slug(req.kind)
                )),
                display_name: format!("{:?} ({})", req.kind, req.id),
                concurrency: None,
                max_duration_rounds: Some(remaining_rounds(expires, now)),
                linger_rounds: 0,
                on_cease_conditions: Vec::new(),
                evict_ids: Vec::new(),
            })
            .map_err(ledger_error_to_engine_error)?;
        let self_actor = ActorId::new("self");
        sync_tactics_pools(self, d, &play.state, &mut next_ledger, &self_actor);
        sync_tactics_lockouts(&play.state, &mut next_ledger, &self_actor, now)?;
        Ok(build_tactics_outcome(self, d, play, next_ledger))
    }

    /// End an active external attack ward in both `ClassPlay` and `EncounterLedger` Table 3,
    /// honoring authoritative active ward clocks in `EncounterLedger` even if the `ClassPlay`
    /// mirror vector was cleared.
    pub fn end_external_attack_ward_with_ledger(
        &self,
        d: &CharacterDraft,
        ledger: &EncounterLedger,
        id: &str,
        source: &str,
    ) -> EngineResult<TacticsLedgerOutcome> {
        if source.trim().is_empty() || source.len() > 4000 {
            return Err(EngineError::invalid_input(
                "Record the actual ward-ending source or suppression event",
            ));
        }
        let mut next_ledger = ledger.clone();
        let now = d.class_play.scene.encounter.seconds;
        sync_ledger_clock_from_seconds(&mut next_ledger, now)?;
        let ward_clock_id = external_attack_ward_clock_id(id);
        let active_actors: Vec<ActorId> = next_ledger
            .sustained_clocks
            .keys()
            .filter(|k| {
                k.clock_id == ward_clock_id
                    && is_sustained_clock_active(&next_ledger, &k.actor, &k.clock_id)
            })
            .map(|k| k.actor.clone())
            .collect();
        let active_in_play = d
            .class_play
            .combat
            .external_attack_wards
            .iter()
            .any(|ward| ward.id == id && ward.ended.is_none());

        let play = if active_in_play {
            self.end_external_attack_ward(d, id, source)?
        } else if !active_actors.is_empty() {
            crate::feature_resolution::finish(
                d.class_play.clone(),
                true,
                vec![format!(
                    "External attack ward {id} ended in encounter ledger; original source and historical attack outcomes remain unchanged."
                )],
            )?
        } else {
            return Err(EngineError::rule_failure(
                "No active external attack ward with this identity",
            ));
        };

        for actor in active_actors {
            next_ledger
                .cease_clock(&actor, &ward_clock_id)
                .map_err(ledger_error_to_engine_error)?;
        }
        for ward in &play.state.combat.external_attack_wards {
            if ward.id == id {
                next_ledger
                    .cease_clock(&ActorId::new(ward.target.as_str()), &ward_clock_id)
                    .map_err(ledger_error_to_engine_error)?;
            }
        }
        let self_actor = ActorId::new("self");
        sync_tactics_pools(self, d, &play.state, &mut next_ledger, &self_actor);
        sync_tactics_lockouts(&play.state, &mut next_ledger, &self_actor, now)?;
        Ok(build_tactics_outcome(self, d, play, next_ledger))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pcgen_core::{
        actions::ReactiveActions,
        advancement::{AdvancementFrame, AdvancementLane},
        class_play::{SceneActor, SpellDefenses, TargetBody, TargetPath},
        combat::ExternalAttackWard,
        loyal_death::LoyalDeathUse,
        magic::{ClassMagic, FeatureFormula, SaveKind},
        rules::{CompiledEntity, EntityMetadata},
        tactics::{FightingChallenge, LoyaltyEffect, RallyFearEffect, ShieldAllyProtection},
        vocab::EntityCategory,
        AttackProgression, ClassDefinition, CompiledRulePack, EntityId, RaceDefinition,
        SaveProgression,
    };
    use std::collections::BTreeMap;

    fn test_actor(x: i32, y: i32, allied: bool) -> SceneActor {
        SceneActor {
            body: TargetBody::Living,
            creature_type: "Humanoid".to_string(),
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

    fn knight_test_engine() -> Engine {
        let mut pack = CompiledRulePack::default();
        pack.races
            .insert("Human".to_string(), RaceDefinition::new("Human", "Human"));
        let mut knight = ClassDefinition::new("Knight", "Knight");
        knight.hit_die = "d12".to_string();
        knight.attack_progression = AttackProgression::Full;
        knight.base_attack_formula = Some("16".to_string());
        knight.fortitude = SaveProgression::Poor;
        knight.fortitude_formula = Some("5".to_string());
        knight.reflex = SaveProgression::Poor;
        knight.reflex_formula = Some("5".to_string());
        knight.will = SaveProgression::Good;
        knight.will_formula = Some("10".to_string());
        pack.classes.insert("Knight".to_string(), knight);

        let metadata = EntityMetadata {
            class_magic: Some(ClassMagic {
                feature_values: vec![FeatureFormula {
                    classification: None,
                    at_level: 1,
                    name: "Knight's Challenge".to_string(),
                    values: BTreeMap::new(),
                    daily_uses: Some("floor(CLASSLEVEL / 2) + CHA".to_string()),
                    resolution: None,
                }],
                ..Default::default()
            }),
            ..Default::default()
        };
        pack.entities.push(CompiledEntity {
            id: EntityId::new("dnd35", "test", "class", "Knight"),
            category: EntityCategory::Class,
            name: "Knight".to_string(),
            type_tags: Vec::new(),
            effects: Vec::new(),
            requirements: Vec::new(),
            legacy_tags: Vec::new(),
            unsupported_tags: Vec::new(),
            source: "test".to_string(),
            ability_category: None,
            temporary_value: None,
            facts: BTreeMap::new(),
            traits: Default::default(),
            metadata,
        });
        Engine::new(pack)
    }

    fn knight_draft(level: u32) -> CharacterDraft {
        let mut draft = CharacterDraft {
            race_id: "Human".to_string(),
            alignment: "LG".to_string(),
            ..Default::default()
        };
        for stat in ["STR", "DEX", "CON", "INT", "WIS", "CHA"] {
            draft.stats.insert(stat.to_string(), 14);
        }
        for lvl in 1..=level {
            draft.advancement.push(AdvancementFrame::new(
                lvl,
                vec![AdvancementLane::primary("Knight", lvl, 12, 0)],
            ));
        }
        draft
            .class_play
            .scene
            .actors
            .insert("self".to_string(), test_actor(0, 0, true));
        draft
            .class_play
            .scene
            .actors
            .insert("ally".to_string(), test_actor(1, 0, true));
        draft
            .class_play
            .scene
            .actors
            .insert("foe_a".to_string(), test_actor(2, 0, false));
        draft
            .class_play
            .scene
            .actors
            .insert("foe_b".to_string(), test_actor(3, 0, false));
        draft.class_play.scene.defenses.insert(
            "self".to_string(),
            SpellDefenses {
                fortitude: 7,
                reflex: 7,
                will: 12,
                spell_resistance: 0,
            },
        );
        draft
    }

    fn seed_full_tactics_state(draft: &mut CharacterDraft) {
        draft.class_play.scene.encounter.seconds = 24;
        draft.class_play.combat.tactics.extra_challenge = 1;
        draft
            .class_play
            .scene
            .resources
            .daily
            .insert(KNIGHTS_CHALLENGE_DAILY_KEY.to_string(), 3);
        draft.class_play.combat.tactics.fighting = Some(FightingChallenge {
            target: "foe_a".to_string(),
            bonus: 3,
            expires: 66,
        });
        draft
            .class_play
            .combat
            .tactics
            .mettle
            .insert("foe_b".to_string(), 66);
        draft
            .class_play
            .combat
            .tactics
            .mettle_used
            .insert("foe_b".to_string());
        draft
            .class_play
            .combat
            .tactics
            .daunting_used
            .insert("foe_a".to_string());
        draft.class_play.combat.tactics.shield_block_target = Some("foe_a".to_string());
        draft.class_play.combat.tactics.shield_ally = Some(ShieldAllyProtection {
            ends_on_own_turn: None,
            ally: "ally".to_string(),
            expires: 30,
            mitigation: ShieldAllyMitigation::AfterAllyDr,
        });
        draft.class_play.combat.tactics.mounted_combat_next_use = 30;
        draft.class_play.combat.tactics.loyalty_next_use = 30;
        draft.class_play.combat.tactics.rally_effects.insert(
            "rally-1".to_string(),
            RallyFearEffect {
                target: "ally".to_string(),
                source: "Dragon fear".to_string(),
                save: SaveKind::Will,
                dc: 18,
                expires: 90,
                ended: true,
                conditions: BTreeMap::new(),
                encounter_sources: Vec::new(),
            },
        );
        draft
            .class_play
            .combat
            .loyal_death_uses
            .push(LoyalDeathUse {
                redirect: None,
                spell: None,
                challenge_order: None,
                order_source: None,
                hit: "hit-1".to_string(),
                source: "Greataxe hit".to_string(),
                activated: 24,
                expires: 30,
                payments: vec![(24, "Greataxe hit".to_string())],
                ended: None,
            });
        draft
            .class_play
            .combat
            .external_attack_wards
            .push(ExternalAttackWard {
                id: "ward-1".to_string(),
                target: "foe_a".to_string(),
                kind: AttackWardKind::EntropicShield,
                started: 12,
                expires: 72,
                ended: None,
                source: "Enemy cleric".to_string(),
            });
    }

    #[test]
    fn tactics_ledger_syncs_pools_clocks_marks_and_lockouts() {
        let engine = knight_test_engine();
        let mut draft = knight_draft(16);
        seed_full_tactics_state(&mut draft);

        let ledger = match engine.sync_tactics_encounter_ledger(&draft) {
            Ok(synced) => synced,
            Err(err) => panic!("sync_tactics_encounter_ledger failed: {err}"),
        };
        let self_actor = ActorId::new("self");
        let foe_a = ActorId::new("foe_a");
        let foe_b = ActorId::new("foe_b");
        let ally = ActorId::new("ally");

        // Table 2: Knight 16 + CHA 14 (+2) => 8 + 2 = 10, +1 extra_challenge = 11; 3 spent -> 8 left.
        let pool = ledger_pool_counter(&ledger, &self_actor, &knights_challenge_pool_id(), 0);
        assert_eq!(pool.capacity, 11);
        assert_eq!(pool.spent, 3);
        assert_eq!(pool.remaining(), 8);

        // Table 3: sustained clocks active.
        assert!(is_fighting_challenge_active(&ledger, &self_actor));
        assert!(is_sustained_clock_active(
            &ledger,
            &self_actor,
            &test_of_mettle_clock_id("foe_b")
        ));
        assert!(is_sustained_clock_active(
            &ledger,
            &self_actor,
            LOYAL_DEATH_CLOCK_ID
        ));
        assert!(is_shield_ally_active(&ledger, &self_actor));
        assert!(is_external_attack_ward_active(&ledger, &foe_a, "ward-1"));
        assert!(is_mounted_combat_reaction_active(&ledger, &self_actor));

        // Table 4: relational marks active with expected deltas.
        let fc_mark = ledger.relational_marks.get(&RelationalMarkKey::new(
            self_actor.clone(),
            FIGHTING_CHALLENGE_MARK_KIND,
            foe_a.clone(),
        ));
        assert!(fc_mark.is_some_and(|mark| mark.active && mark.channel_deltas.len() == 3));
        assert!(ledger
            .relational_marks
            .contains_key(&RelationalMarkKey::new(
                self_actor.clone(),
                TEST_OF_METTLE_MARK_KIND,
                foe_b.clone(),
            )));
        let sb_mark = ledger.relational_marks.get(&RelationalMarkKey::new(
            self_actor.clone(),
            SHIELD_BLOCK_MARK_KIND,
            foe_a.clone(),
        ));
        assert!(sb_mark.is_some_and(|mark| {
            mark.active
                && mark
                    .channel_deltas
                    .iter()
                    .any(|delta| delta.channel.as_str() == "defense.ac" && delta.amount == 2)
        }));
        assert!(ledger
            .relational_marks
            .contains_key(&RelationalMarkKey::new(
                self_actor.clone(),
                SHIELD_ALLY_MARK_KIND,
                ally.clone(),
            )));

        // Table 7: per-target & round lockouts active.
        assert!(is_challenge_target_locked_out(
            &ledger,
            &self_actor,
            METTLE_TARGET_LOCKOUT_KIND,
            &foe_b
        ));
        assert!(is_challenge_target_locked_out(
            &ledger,
            &self_actor,
            DAUNTING_TARGET_LOCKOUT_KIND,
            &foe_a
        ));
        assert!(is_challenge_target_locked_out(
            &ledger,
            &self_actor,
            &call_to_battle_lockout_kind("rally-1"),
            &ally
        ));
        assert!(is_bond_of_loyalty_locked_out(&ledger, &self_actor));
        assert!(is_lockout_active(
            &ledger,
            &LockoutKey::self_only(self_actor, MOUNTED_COMBAT_LOCKOUT_KIND)
        ));
    }

    #[test]
    fn shield_block_and_shield_ally_with_ledger_enforce_marks_and_authority() {
        let engine = knight_test_engine();
        let mut draft = knight_draft(16);
        draft.class_play.scene.encounter.seconds = 12;
        draft.class_play.combat.tactics.reactive_actions = Some(ReactiveActions {
            turn: 1,
            own_turn_open: true,
            swift_used: false,
            blocked_through_turn: None,
            turn_ids: ["turn-1".to_string()].into_iter().collect(),
        });

        let sb1 = match engine.designate_shield_block_with_ledger(
            &draft,
            &EncounterLedger::new(),
            "foe_a",
            true,
        ) {
            Ok(out) => out,
            Err(err) => panic!("designate_shield_block_with_ledger foe_a failed: {err}"),
        };
        let self_actor = ActorId::new("self");
        assert_eq!(
            sb1.play.state.combat.tactics.shield_block_target.as_deref(),
            Some("foe_a")
        );
        assert!(sb1
            .ledger
            .relational_marks
            .contains_key(&RelationalMarkKey::new(
                self_actor.clone(),
                SHIELD_BLOCK_MARK_KIND,
                "foe_a"
            )));

        // Re-designating foe_b replaces foe_a via max_targets_per_source = 1.
        draft.class_play = sb1.play.state;
        let sb2 =
            match engine.designate_shield_block_with_ledger(&draft, &sb1.ledger, "foe_b", true) {
                Ok(out) => out,
                Err(err) => panic!("designate_shield_block_with_ledger foe_b failed: {err}"),
            };
        assert!(!sb2
            .ledger
            .relational_marks
            .contains_key(&RelationalMarkKey::new(
                self_actor.clone(),
                SHIELD_BLOCK_MARK_KIND,
                "foe_a"
            )));
        assert!(sb2
            .ledger
            .relational_marks
            .contains_key(&RelationalMarkKey::new(
                self_actor.clone(),
                SHIELD_BLOCK_MARK_KIND,
                "foe_b"
            )));

        // Activate Shield Ally -> records Table 3 clock + Table 4 (self, shield_ally, ally) mark.
        draft.class_play = sb2.play.state;
        let sa = match engine.activate_shield_ally_with_ledger(
            &draft,
            &sb2.ledger,
            "ally",
            ShieldAllyMitigation::AfterAllyDr,
            true,
        ) {
            Ok(out) => out,
            Err(err) => panic!("activate_shield_ally_with_ledger failed: {err}"),
        };
        assert!(is_shield_ally_active(&sa.ledger, &self_actor));
        assert!(sa
            .ledger
            .relational_marks
            .contains_key(&RelationalMarkKey::new(
                self_actor.clone(),
                SHIELD_ALLY_MARK_KIND,
                "ally"
            )));
        assert!(sa.play.state.combat.tactics.shield_ally.is_some());

        // Clearing ClassPlay Shield Ally & swift mirrors cannot bypass active ledger clock.
        let mut tampered = draft.clone();
        tampered.class_play.combat.tactics.shield_ally = None;
        tampered.class_play.combat.tactics.reactive_actions = Some(ReactiveActions {
            turn: 1,
            own_turn_open: true,
            swift_used: false,
            blocked_through_turn: None,
            turn_ids: ["turn-1".to_string()].into_iter().collect(),
        });
        let bypass = engine.activate_shield_ally_with_ledger(
            &tampered,
            &sa.ledger,
            "ally",
            ShieldAllyMitigation::AfterAllyDr,
            true,
        );
        assert!(matches!(bypass, Err(EngineError::RuleFailure(_))));

        // Ending Shield Ally ceases Table 3 clock, removes Table 4 mark, and clears ClassPlay mirror.
        draft.class_play = sa.play.state;
        let ended = match engine.end_shield_ally_with_ledger(&draft, &sa.ledger) {
            Ok(out) => out,
            Err(err) => panic!("end_shield_ally_with_ledger failed: {err}"),
        };
        assert!(!is_shield_ally_active(&ended.ledger, &self_actor));
        assert!(!ended
            .ledger
            .relational_marks
            .contains_key(&RelationalMarkKey::new(
                self_actor,
                SHIELD_ALLY_MARK_KIND,
                "ally"
            )));
        assert!(ended.play.state.combat.tactics.shield_ally.is_none());
    }

    #[test]
    fn challenge_attack_with_ledger_ends_mettle_and_preserves_daily_lockout() {
        let engine = knight_test_engine();
        let self_actor = ActorId::new("self");
        // Seed Test of Mettle on foe_a in ledger (clock + mark + daily lockout), then clear ClassPlay mettle mirror.
        let mut mettle_draft = knight_draft(16);
        mettle_draft.class_play.scene.encounter.seconds = 12;
        mettle_draft
            .class_play
            .combat
            .tactics
            .mettle
            .insert("foe_a".to_string(), 60);
        mettle_draft
            .class_play
            .combat
            .tactics
            .mettle_used
            .insert("foe_a".to_string());
        let mettle_ledger = match engine.sync_tactics_encounter_ledger(&mettle_draft) {
            Ok(l) => l,
            Err(err) => panic!("sync mettle ledger failed: {err}"),
        };
        mettle_draft.class_play.combat.tactics.mettle.clear();

        let attacked = match engine.record_challenge_attack_with_ledger(
            &mettle_draft,
            &mettle_ledger,
            "ally",
            "foe_a",
        ) {
            Ok(out) => out,
            Err(err) => panic!("record_challenge_attack_with_ledger failed: {err}"),
        };
        assert!(!attacked
            .ledger
            .relational_marks
            .contains_key(&RelationalMarkKey::new(
                self_actor.clone(),
                TEST_OF_METTLE_MARK_KIND,
                "foe_a"
            )));
        assert!(!is_sustained_clock_active(
            &attacked.ledger,
            &self_actor,
            &test_of_mettle_clock_id("foe_a")
        ));
        assert!(is_challenge_target_locked_out(
            &attacked.ledger,
            &self_actor,
            METTLE_TARGET_LOCKOUT_KIND,
            &ActorId::new("foe_a")
        ));
        assert!(attacked
            .play
            .facts
            .iter()
            .any(|fact| fact.contains("Test of Mettle ended")));
    }

    #[test]
    fn bond_of_loyalty_with_ledger_enforces_pool_and_lockout_over_cleared_mirrors() {
        let engine = knight_test_engine();
        let mut draft = knight_draft(16);
        draft.class_play.scene.encounter.seconds = 12;
        draft.class_play.combat.tactics.loyalty_effects.insert(
            "charm-1".to_string(),
            LoyaltyEffect {
                source: "Vampire Dominate".to_string(),
                save: SaveKind::Will,
                dc: 35,
                expires: 300,
                ended: false,
            },
        );

        let first = match engine.bond_of_loyalty_with_ledger(
            &draft,
            &EncounterLedger::new(),
            "charm-1",
            false,
            10,
        ) {
            Ok(out) => out,
            Err(err) => panic!("first bond_of_loyalty_with_ledger failed: {err}"),
        };
        let self_actor = ActorId::new("self");
        assert_eq!(first.challenge_pool.capacity, 10);
        assert_eq!(first.challenge_pool.spent, 1);
        assert_eq!(
            first
                .play
                .state
                .scene
                .resources
                .daily
                .get(KNIGHTS_CHALLENGE_DAILY_KEY),
            Some(&1)
        );
        assert!(is_bond_of_loyalty_locked_out(&first.ledger, &self_actor));

        // Clearing ClassPlay mirror cooldown and daily usage cannot bypass the ledger lockout.
        let mut cleared = draft.clone();
        cleared.class_play.combat.tactics.loyalty_next_use = 0;
        cleared.class_play.combat.tactics.loyalty_action_turn = None;
        cleared.class_play.scene.resources.daily.clear();
        let same_round =
            engine.bond_of_loyalty_with_ledger(&cleared, &first.ledger, "charm-1", false, 10);
        assert!(matches!(same_round, Err(EngineError::RuleFailure(_))));

        // Advance one round (+6s) so lockout expires, keep ClassPlay daily mirror cleared (0),
        // and verify ledger still remembers spent = 1 -> increments to 2 and mirrors 2 back.
        cleared.class_play.scene.encounter.seconds = 18;
        let second =
            match engine.bond_of_loyalty_with_ledger(&cleared, &first.ledger, "charm-1", false, 10)
            {
                Ok(out) => out,
                Err(err) => panic!("second bond_of_loyalty_with_ledger failed: {err}"),
            };
        assert_eq!(second.challenge_pool.spent, 2);
        assert_eq!(
            second
                .play
                .state
                .scene
                .resources
                .daily
                .get(KNIGHTS_CHALLENGE_DAILY_KEY),
            Some(&2)
        );

        // Saturate the ledger pool (10/10) while ClassPlay daily mirror is 0 -> ledger blocks spend.
        let mut exhausted_ledger = second.ledger.clone();
        sync_ledger_pool(
            &mut exhausted_ledger,
            &self_actor,
            &knights_challenge_pool_id(),
            DailyCounter {
                spent: 10,
                capacity: 10,
            },
            PoolResetCadence::Daily,
        );
        cleared.class_play.scene.encounter.seconds = 30;
        cleared.class_play.scene.resources.daily.clear();
        let blocked =
            engine.bond_of_loyalty_with_ledger(&cleared, &exhausted_ledger, "charm-1", false, 10);
        assert!(matches!(blocked, Err(EngineError::RuleFailure(_))));
    }

    #[test]
    fn external_attack_wards_with_ledger_sync_and_enforce_authority() {
        let engine = knight_test_engine();
        let mut draft = knight_draft(16);
        draft.class_play.scene.encounter.seconds = 12;
        let req = ExternalAttackWardRequest {
            id: "ward-unluck-1",
            target: "foe_a",
            kind: AttackWardKind::AuraOfUnluck,
            remaining_seconds: 30,
            source: "Enemy hexblade",
            actual_effect: true,
        };

        let recorded = match engine.record_external_attack_ward_with_ledger(
            &draft,
            &EncounterLedger::new(),
            req,
        ) {
            Ok(out) => out,
            Err(err) => panic!("record_external_attack_ward_with_ledger failed: {err}"),
        };
        let foe_a = ActorId::new("foe_a");
        assert!(is_external_attack_ward_active(
            &recorded.ledger,
            &foe_a,
            "ward-unluck-1"
        ));
        assert_eq!(recorded.play.state.combat.external_attack_wards.len(), 1);

        // Clearing ClassPlay external_attack_wards cannot permit duplicate active ward ID in ledger.
        let dup = engine.record_external_attack_ward_with_ledger(&draft, &recorded.ledger, req);
        assert!(matches!(dup, Err(EngineError::InvalidInput(_))));

        // Ending ward works even when ClassPlay mirror was cleared, ceasing the ledger clock.
        let ended_from_ledger = match engine.end_external_attack_ward_with_ledger(
            &draft,
            &recorded.ledger,
            "ward-unluck-1",
            "Dispel Magic",
        ) {
            Ok(out) => out,
            Err(err) => panic!("end_external_attack_ward_with_ledger failed: {err}"),
        };
        assert!(!is_external_attack_ward_active(
            &ended_from_ledger.ledger,
            &foe_a,
            "ward-unluck-1"
        ));

        // Ending again once ceased fails cleanly.
        let missing = engine.end_external_attack_ward_with_ledger(
            &draft,
            &ended_from_ledger.ledger,
            "ward-unluck-1",
            "Second dispel",
        );
        assert!(matches!(missing, Err(EngineError::RuleFailure(_))));

        // Normal end path mirrors ended timestamp into ClassPlay and ceases ledger clock.
        draft.class_play = recorded.play.state;
        let ended_normal = match engine.end_external_attack_ward_with_ledger(
            &draft,
            &recorded.ledger,
            "ward-unluck-1",
            "Suppression field",
        ) {
            Ok(out) => out,
            Err(err) => panic!("normal end_external_attack_ward_with_ledger failed: {err}"),
        };
        assert!(!is_external_attack_ward_active(
            &ended_normal.ledger,
            &foe_a,
            "ward-unluck-1"
        ));
        assert!(ended_normal
            .play
            .state
            .combat
            .external_attack_wards
            .iter()
            .all(|ward| ward.ended == Some(12)));
    }
}
