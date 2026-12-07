//! Canonical `EncounterLedger` pool, sustained-clock, relational-mark, timed-overlay,
//! and cooldown-lockout adapters for Spellthief stolen spells, stolen SLAs, stolen energy
//! resistances, stolen SR, stolen spell effects, Absorb Spell energy/capacity, Arcane Sight,
//! Hamper Magic, and Cursed Blow.

use crate::{
    class_play::PlayResult,
    primitives::{
        ledger_error_to_engine_error,
        pool::{ledger_pool_counter, sync_ledger_pool, DailyCounter},
        timed::{
            is_sustained_clock_active, record_lockout_seconds, sync_ledger_clock_from_seconds,
            SECONDS_PER_ROUND,
        },
    },
    spellthief_effect::StealWillingSpellEffect,
    spellthief_resistance::StealWillingEnergyResistance,
    spellthief_sla::StolenSpellLikeUse,
    spellthief_theft::StealWillingSpell,
    CharacterDraft, Engine, EngineError, EngineResult,
};
use pcgen_core::{
    class_play::ClassPlay,
    encounter_ledger::{
        AcquireLeaseRequest, ApplyMarkRequest, EncounterLedger, LockoutKey, PoolKey,
        StartClockRequest,
    },
    magic::{Energy, SpellCastingTime},
    mechanisms::{ActionEconomyCost, ActorId, ChannelDelta, MechanismId, PoolId, PoolResetCadence},
    spelltheft::{SpellResources, SpelleaterConsumption, StolenSpellCast},
};
use std::collections::BTreeMap;

/// Canonical Table 2 pool ID for combined Steal Spell + Absorb Spell storage (in half-level units).
pub const STOLEN_SPELL_STORAGE_POOL_ID: &str = "spellthief:stolen_spell_half_levels";
/// Canonical Table 2 pool ID tracking specifically Absorb Spell held energy (in half-level units).
pub const ABSORB_SPELL_HELD_POOL_ID: &str = "spellthief:absorbed_spell_half_levels";
/// Canonical `ClassPlay.scene.resources.daily` key for Spellthief *Arcane Sight*.
pub const ARCANE_SIGHT_DAILY_KEY: &str = "spellthief_arcane_sight";
/// Canonical Table 2 daily pool ID for Spellthief *Arcane Sight*.
pub const ARCANE_SIGHT_POOL_ID: &str = "spellthief:arcane_sight";

/// Canonical Table 3 clock ID for Spellthief *Arcane Sight*.
pub const ARCANE_SIGHT_CLOCK_ID: &str = "spellthief:arcane_sight";
/// Canonical Table 3 clock ID for Spellthief 20 *Improved Absorb Spell* immediate reuse window.
pub const IMMEDIATE_ABSORPTION_CLOCK_ID: &str = "spellthief:immediate_absorption";
/// Prefix for stolen energy resistance clocks in Table 3 (`sustained_clocks`).
pub const STOLEN_RESISTANCE_CLOCK_PREFIX: &str = "spellthief:stolen_resistance:";
/// Prefix for stolen SR clocks in Table 3 (`sustained_clocks`).
pub const STOLEN_SR_CLOCK_PREFIX: &str = "spellthief:stolen_sr:";
/// Prefix for stolen spell effect clocks in Table 3 (`sustained_clocks`).
pub const STOLEN_EFFECT_CLOCK_PREFIX: &str = "spellthief:stolen_effect:";

/// Canonical Table 4 relational mark kind for active stolen energy resistance reductions.
pub const STOLEN_RESISTANCE_MARK_KIND: &str = "spellthief_stolen_resistance";
/// Canonical Table 4 relational mark kind for active stolen SR reductions (`-5 SR`).
pub const STOLEN_SR_MARK_KIND: &str = "spellthief_stolen_sr";
/// Canonical Table 4 relational mark kind for active stolen spell effect suppressions.
pub const STOLEN_EFFECT_MARK_KIND: &str = "spellthief_stolen_effect";
/// Canonical Table 4 relational mark kind for active *Hamper Magic* debuffs.
pub const HAMPER_MAGIC_MARK_KIND: &str = "spellthief_hamper_magic";

/// Canonical Table 5 timed overlay kind for held stolen/absorbed spells.
pub const STOLEN_SPELL_OVERLAY_KIND: &str = "spellthief_stolen_spell";
/// Canonical Table 5 timed overlay kind for held stolen SLAs.
pub const STOLEN_SLA_OVERLAY_KIND: &str = "spellthief_stolen_sla";

/// Prefix for Table 7 spontaneous stolen-spell 1-minute victim lockouts.
pub const SPONTANEOUS_LOCKOUT_PREFIX: &str = "spellthief_spontaneous_lockout:";
/// Prefix for Table 7 stolen-SLA 1-minute owner lockouts.
pub const SLA_LOCKOUT_PREFIX: &str = "spellthief_sla_lockout:";

/// Half-level storage cost of one stolen or absorbed spell (`0`-level = `1`, level `k` = `2 * k`).
pub const fn spell_storage_half_level_cost(spell_level: u32) -> u32 {
    if spell_level == 0 {
        1
    } else {
        spell_level.saturating_mul(2)
    }
}

/// Total half-level storage budget for a Spellthief of class level `spellthief_level` (`2 * level`).
pub const fn spell_storage_half_level_capacity(spellthief_level: u32) -> u32 {
    spellthief_level.saturating_mul(2)
}

/// Daily capacity for Spellthief 9+ *Arcane Sight* (`max(1, Cha modifier)`).
pub fn arcane_sight_daily_capacity(charisma_score: i32) -> u32 {
    ((charisma_score - 10).div_euclid(2)).max(1) as u32
}

/// Stable lowercase slug for [`Energy`].
pub const fn energy_slug(energy: Energy) -> &'static str {
    match energy {
        Energy::Acid => "acid",
        Energy::Cold => "cold",
        Energy::Electricity => "electricity",
        Energy::Fire => "fire",
        Energy::Sonic => "sonic",
    }
}

/// Stable Table 3 `clock_id` for a stolen energy resistance window.
pub fn stolen_resistance_clock_id(energy: Energy) -> String {
    format!("{STOLEN_RESISTANCE_CLOCK_PREFIX}{}", energy_slug(energy))
}

/// Stable Table 3 `clock_id` for a stolen Spell Resistance window from `target`.
pub fn stolen_sr_clock_id(target: &str) -> String {
    format!("{STOLEN_SR_CLOCK_PREFIX}{target}")
}

/// Stable Table 3 `clock_id` for a stolen spell effect window `theft_id`.
pub fn stolen_effect_clock_id(theft_id: &str) -> String {
    format!("{STOLEN_EFFECT_CLOCK_PREFIX}{theft_id}")
}

/// Return `true` when `energy` resistance theft is currently active on `actor` in `EncounterLedger`.
pub fn is_stolen_resistance_active(
    ledger: &EncounterLedger,
    actor: &ActorId,
    energy: Energy,
) -> bool {
    is_sustained_clock_active(ledger, actor, &stolen_resistance_clock_id(energy))
}

/// Return `true` when Spell Resistance theft from `target` is active on `actor` in `EncounterLedger`.
pub fn is_stolen_sr_active(ledger: &EncounterLedger, actor: &ActorId, target: &str) -> bool {
    is_sustained_clock_active(ledger, actor, &stolen_sr_clock_id(target))
}

fn remaining_rounds(expires: u64, now: u64) -> u32 {
    u32::try_from(expires.saturating_sub(now).div_ceil(SECONDS_PER_ROUND))
        .unwrap_or(u32::MAX)
        .max(1)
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

fn sync_spellthief_pools(
    engine: &Engine,
    d: &CharacterDraft,
    state: &ClassPlay,
    ledger: &mut EncounterLedger,
    self_actor: &ActorId,
) {
    let now = state.scene.encounter.seconds;
    let level = d.level_in_class("Spellthief");
    let capacity = spell_storage_half_level_capacity(level);

    let mut total_half_levels = 0u32;
    let mut absorbed_half_levels = 0u32;
    for (id, spell) in &state.combat.tactics.stolen_spells {
        if spell.expires <= now {
            continue;
        }
        let cost = spell_storage_half_level_cost(spell.spell.level);
        total_half_levels = total_half_levels.saturating_add(cost);
        if id.starts_with("absorbed-") {
            absorbed_half_levels = absorbed_half_levels.saturating_add(cost);
        }
    }

    if capacity > 0 || total_half_levels > 0 {
        sync_ledger_pool(
            ledger,
            self_actor,
            &PoolId::new(STOLEN_SPELL_STORAGE_POOL_ID),
            DailyCounter {
                spent: total_half_levels,
                capacity: capacity.max(total_half_levels),
            },
            PoolResetCadence::Encounter,
        );
    }

    if level >= 7 || absorbed_half_levels > 0 {
        sync_ledger_pool(
            ledger,
            self_actor,
            &PoolId::new(ABSORB_SPELL_HELD_POOL_ID),
            DailyCounter {
                spent: absorbed_half_levels,
                capacity: capacity.max(absorbed_half_levels),
            },
            PoolResetCadence::Encounter,
        );
    }

    if level >= 9 {
        let snapshot = engine.evaluate(d);
        let cha = snapshot
            .stats
            .get("CHA")
            .copied()
            .or_else(|| d.stats.get("CHA").copied())
            .unwrap_or(10);
        let sight_cap = arcane_sight_daily_capacity(cha);
        sync_ledger_pool(
            ledger,
            self_actor,
            &PoolId::new(ARCANE_SIGHT_POOL_ID),
            DailyCounter::from_map(
                &state.scene.resources.daily,
                ARCANE_SIGHT_DAILY_KEY,
                sight_cap,
            ),
            PoolResetCadence::Daily,
        );
    }
}

fn sync_spellthief_resistance_and_sr(
    state: &ClassPlay,
    ledger: &mut EncounterLedger,
    self_actor: &ActorId,
    now: u64,
) -> EngineResult<()> {
    let suppressed = state.combat.tactics.spellthief_supernatural_suppressed;
    cease_prefixed_clocks(ledger, self_actor, STOLEN_RESISTANCE_CLOCK_PREFIX)?;
    cease_prefixed_clocks(ledger, self_actor, STOLEN_SR_CLOCK_PREFIX)?;
    ledger.relational_marks.retain(|k, _| {
        !(k.source == *self_actor
            && (k.kind == STOLEN_RESISTANCE_MARK_KIND || k.kind == STOLEN_SR_MARK_KIND))
    });

    if suppressed {
        return Ok(());
    }

    let mut resistance_by_energy: BTreeMap<Energy, (u32, u64)> = BTreeMap::new();
    let mut resistance_loss_by_target: BTreeMap<String, (u32, u64)> = BTreeMap::new();
    for theft in &state.combat.tactics.stolen_energy_resistance {
        if theft.expires <= now {
            continue;
        }
        resistance_by_energy
            .entry(theft.energy)
            .and_modify(|(amt, exp)| {
                *amt = (*amt).max(theft.amount);
                *exp = (*exp).max(theft.expires);
            })
            .or_insert((theft.amount, theft.expires));
        resistance_loss_by_target
            .entry(theft.target.clone())
            .and_modify(|(amt, exp)| {
                *amt = (*amt).max(theft.amount);
                *exp = (*exp).max(theft.expires);
            })
            .or_insert((theft.amount, theft.expires));
    }

    for (energy, (amount, expires)) in resistance_by_energy {
        let slug = energy_slug(energy);
        ledger
            .start_clock(StartClockRequest {
                actor: self_actor.clone(),
                clock_id: stolen_resistance_clock_id(energy),
                mechanism_id: MechanismId::new(format!("spellthief:stolen_resistance:{slug}")),
                display_name: format!("Stolen {energy:?} Resistance {amount}"),
                concurrency: None,
                max_duration_rounds: Some(remaining_rounds(expires, now)),
                linger_rounds: 0,
                on_cease_conditions: Vec::new(),
                evict_ids: Vec::new(),
            })
            .map_err(ledger_error_to_engine_error)?;
    }

    for (target, (amount, expires)) in resistance_loss_by_target {
        let delta = -i32::try_from(amount)
            .map_err(|_| EngineError::overflow("Stolen resistance penalty overflow"))?;
        ledger
            .apply_relational_mark(ApplyMarkRequest {
                source: self_actor.clone(),
                kind: STOLEN_RESISTANCE_MARK_KIND.to_string(),
                target: ActorId::new(target.as_str()),
                mechanism_id: MechanismId::new("spellthief:steal_energy_resistance"),
                duration_rounds: Some(remaining_rounds(expires, now)),
                max_targets_per_source: 0,
                replace_oldest_on_exceed: false,
                bypass_dr: false,
                channel_deltas: vec![ChannelDelta::new(
                    "defense.energy_resistance",
                    "untyped",
                    delta,
                )],
                target_cooldown_hours: None,
            })
            .map_err(ledger_error_to_engine_error)?;
    }

    for sr in &state.combat.tactics.stolen_spell_resistance {
        if sr.expires <= now {
            continue;
        }
        let rem = remaining_rounds(sr.expires, now);
        ledger
            .start_clock(StartClockRequest {
                actor: self_actor.clone(),
                clock_id: stolen_sr_clock_id(&sr.target),
                mechanism_id: MechanismId::new("spellthief:steal_sr"),
                display_name: format!("Stolen SR {} (from {})", sr.gained, sr.target),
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
                kind: STOLEN_SR_MARK_KIND.to_string(),
                target: ActorId::new(sr.target.as_str()),
                mechanism_id: MechanismId::new("spellthief:steal_sr"),
                duration_rounds: Some(rem),
                max_targets_per_source: 0,
                replace_oldest_on_exceed: false,
                bypass_dr: false,
                channel_deltas: vec![ChannelDelta::new("defense.sr", "untyped", -5)],
                target_cooldown_hours: None,
            })
            .map_err(ledger_error_to_engine_error)?;
    }
    Ok(())
}

fn sync_spellthief_effects_sight_and_hamper(
    state: &ClassPlay,
    ledger: &mut EncounterLedger,
    self_actor: &ActorId,
    now: u64,
) -> EngineResult<()> {
    cease_prefixed_clocks(ledger, self_actor, STOLEN_EFFECT_CLOCK_PREFIX)?;
    ledger.relational_marks.retain(|k, _| {
        !(k.source == *self_actor
            && (k.kind == STOLEN_EFFECT_MARK_KIND || k.kind == HAMPER_MAGIC_MARK_KIND))
    });

    for (id, effect) in &state.combat.tactics.stolen_spell_effects {
        if effect.returns_at <= now {
            continue;
        }
        let rem = remaining_rounds(effect.returns_at, now);
        ledger
            .start_clock(StartClockRequest {
                actor: self_actor.clone(),
                clock_id: stolen_effect_clock_id(id),
                mechanism_id: MechanismId::new("spellthief:steal_spell_effect"),
                display_name: format!(
                    "Stolen Effect {} ({})",
                    effect.casting,
                    if effect.gained {
                        "active"
                    } else {
                        "suppressed"
                    }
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
                kind: STOLEN_EFFECT_MARK_KIND.to_string(),
                target: ActorId::new(effect.target.as_str()),
                mechanism_id: MechanismId::new("spellthief:steal_spell_effect"),
                duration_rounds: Some(rem),
                max_targets_per_source: 0,
                replace_oldest_on_exceed: false,
                bypass_dr: false,
                channel_deltas: Vec::new(),
                target_cooldown_hours: None,
            })
            .map_err(ledger_error_to_engine_error)?;
    }

    if let Some(sight) = &state.combat.tactics.spellthief_arcane_sight {
        if sight.expires > now {
            ledger
                .start_clock(StartClockRequest {
                    actor: self_actor.clone(),
                    clock_id: ARCANE_SIGHT_CLOCK_ID.to_string(),
                    mechanism_id: MechanismId::new("spellthief:arcane_sight"),
                    display_name: format!("Arcane Sight (CL {})", sight.caster_level),
                    concurrency: None,
                    max_duration_rounds: Some(remaining_rounds(sight.expires, now)),
                    linger_rounds: 0,
                    on_cease_conditions: Vec::new(),
                    evict_ids: Vec::new(),
                })
                .map_err(ledger_error_to_engine_error)?;
        } else {
            ledger
                .cease_clock(self_actor, ARCANE_SIGHT_CLOCK_ID)
                .map_err(ledger_error_to_engine_error)?;
        }
    } else {
        ledger
            .cease_clock(self_actor, ARCANE_SIGHT_CLOCK_ID)
            .map_err(ledger_error_to_engine_error)?;
    }

    if let Some(window) = &state.combat.tactics.immediate_absorption {
        ledger
            .start_clock(StartClockRequest {
                actor: self_actor.clone(),
                clock_id: IMMEDIATE_ABSORPTION_CLOCK_ID.to_string(),
                mechanism_id: MechanismId::new("spellthief:improved_absorb_spell"),
                display_name: format!(
                    "Improved Absorb Spell Immediate Reuse ({})",
                    window.spell_id
                ),
                concurrency: None,
                max_duration_rounds: Some(1),
                linger_rounds: 0,
                on_cease_conditions: Vec::new(),
                evict_ids: Vec::new(),
            })
            .map_err(ledger_error_to_engine_error)?;
    } else {
        ledger
            .cease_clock(self_actor, IMMEDIATE_ABSORPTION_CLOCK_ID)
            .map_err(ledger_error_to_engine_error)?;
    }

    for (target, hamper) in &state.martial_stealth.hampered_magic {
        if hamper.expires <= now {
            continue;
        }
        let delta = -i32::try_from(hamper.caster_level_reduction)
            .map_err(|_| EngineError::overflow("Hamper Magic reduction overflow"))?;
        ledger
            .apply_relational_mark(ApplyMarkRequest {
                source: self_actor.clone(),
                kind: HAMPER_MAGIC_MARK_KIND.to_string(),
                target: ActorId::new(target.as_str()),
                mechanism_id: MechanismId::new("spellthief:hamper_magic"),
                duration_rounds: Some(remaining_rounds(hamper.expires, now)),
                max_targets_per_source: 0,
                replace_oldest_on_exceed: false,
                bypass_dr: false,
                channel_deltas: vec![ChannelDelta::new("magic.caster_level", "untyped", delta)],
                target_cooldown_hours: None,
            })
            .map_err(ledger_error_to_engine_error)?;
    }

    Ok(())
}

fn action_cost_for_casting_time(time: &SpellCastingTime) -> ActionEconomyCost {
    match time {
        SpellCastingTime::Swift => ActionEconomyCost::Swift,
        SpellCastingTime::Immediate => ActionEconomyCost::Immediate,
        SpellCastingTime::FullRound | SpellCastingTime::Longer => ActionEconomyCost::FullRound,
        SpellCastingTime::Standard => ActionEconomyCost::Standard,
    }
}

fn sync_spellthief_overlays_and_lockouts(
    state: &ClassPlay,
    ledger: &mut EncounterLedger,
    self_actor: &ActorId,
    now: u64,
) -> EngineResult<()> {
    ledger.timed_overlays.retain(|_, lease| {
        !(lease.actor == *self_actor
            && (lease.overlay_kind == STOLEN_SPELL_OVERLAY_KIND
                || lease.overlay_kind == STOLEN_SLA_OVERLAY_KIND))
    });
    ledger.cooldown_lockouts.retain(|key, _| {
        !(key.source == *self_actor
            && (key.kind.starts_with(SPONTANEOUS_LOCKOUT_PREFIX)
                || key.kind.starts_with(SLA_LOCKOUT_PREFIX)))
    });

    for (id, stolen) in &state.combat.tactics.stolen_spells {
        if stolen.expires <= now {
            continue;
        }
        let _ = ledger
            .acquire_timed_overlay(AcquireLeaseRequest {
                actor: self_actor.clone(),
                mechanism_id: MechanismId::new(if id.starts_with("absorbed-") {
                    "spellthief:absorb_spell"
                } else {
                    "spellthief:steal_spell"
                }),
                overlay_kind: STOLEN_SPELL_OVERLAY_KIND.to_string(),
                concurrency: None,
                granted_choices: vec![
                    id.clone(),
                    stolen.spell.spell.clone(),
                    format!("level:{}", stolen.spell.level),
                ],
                duration_rounds: remaining_rounds(stolen.expires, now),
                action_cost: ActionEconomyCost::Standard,
                daily_lock_key: None,
                evict_ids: Vec::new(),
            })
            .map_err(ledger_error_to_engine_error)?;
    }

    for (id, stolen) in &state.combat.tactics.stolen_spell_like {
        if stolen.expires <= now {
            continue;
        }
        let rem_secs = stolen.expires.saturating_sub(now);
        let _ = ledger
            .acquire_timed_overlay(AcquireLeaseRequest {
                actor: self_actor.clone(),
                mechanism_id: MechanismId::new("spellthief:steal_sla"),
                overlay_kind: STOLEN_SLA_OVERLAY_KIND.to_string(),
                concurrency: None,
                granted_choices: vec![
                    id.clone(),
                    stolen.ability.spell.clone(),
                    format!("owner:{}", stolen.owner),
                ],
                duration_rounds: remaining_rounds(stolen.expires, now),
                action_cost: action_cost_for_casting_time(&stolen.ability.action),
                daily_lock_key: None,
                evict_ids: Vec::new(),
            })
            .map_err(ledger_error_to_engine_error)?;
        let lockout_key = LockoutKey::per_target(
            self_actor.clone(),
            format!("{SLA_LOCKOUT_PREFIX}{}", stolen.ability_id),
            stolen.owner.as_str(),
        );
        let _ = record_lockout_seconds(
            ledger,
            lockout_key,
            rem_secs,
            format!("Stolen SLA {} owner lockout", stolen.ability_id),
        )?;
    }

    for (target, caster_ledger) in &state.combat.tactics.spelltheft_casters {
        if let SpellResources::Spontaneous { blocked_until, .. } = &caster_ledger.resources {
            for (resource, &until) in blocked_until {
                if until > now {
                    let lockout_key = LockoutKey::per_target(
                        self_actor.clone(),
                        format!("{SPONTANEOUS_LOCKOUT_PREFIX}{resource}"),
                        target.as_str(),
                    );
                    let _ = record_lockout_seconds(
                        ledger,
                        lockout_key,
                        until.saturating_sub(now),
                        format!("Stolen spontaneous spell {resource} 1-minute lockout"),
                    )?;
                }
            }
        }
    }

    Ok(())
}

/// Synchronize all Spellthief encounter resources (stolen/absorbed spell storage pools,
/// Arcane Sight daily pool & clock, stolen resistance/SR/effect clocks & marks, stolen
/// spell/SLA timed overlays & owner lockouts, Hamper Magic & Cursed Blow marks) onto
/// `EncounterLedger` without erasing unrelated ledger tables.
pub fn sync_spellthief_to_ledger(
    engine: &Engine,
    d: &CharacterDraft,
    state: &ClassPlay,
    ledger: &mut EncounterLedger,
) -> EngineResult<()> {
    let now = state.scene.encounter.seconds;
    sync_ledger_clock_from_seconds(ledger, now)?;
    let self_actor = ActorId::new("self");
    sync_spellthief_pools(engine, d, state, ledger, &self_actor);
    sync_spellthief_resistance_and_sr(state, ledger, &self_actor, now)?;
    sync_spellthief_effects_sight_and_hamper(state, ledger, &self_actor, now)?;
    sync_spellthief_overlays_and_lockouts(state, ledger, &self_actor, now)?;
    crate::cursed_blow::sync_cursed_blow_to_ledger(state, ledger)?;
    Ok(())
}

/// Paired `ClassPlay` + canonical `EncounterLedger` result for Spellthief flows.
#[derive(Debug)]
pub struct SpellthiefLedgerOutcome {
    pub play: PlayResult,
    pub ledger: EncounterLedger,
    pub spell_storage_pool: DailyCounter,
}

fn finalize_spellthief_ledger(
    engine: &Engine,
    d: &CharacterDraft,
    base_ledger: &EncounterLedger,
    play: PlayResult,
) -> EngineResult<SpellthiefLedgerOutcome> {
    let mut next_ledger = base_ledger.clone();
    sync_spellthief_to_ledger(engine, d, &play.state, &mut next_ledger)?;
    let spell_storage_pool = ledger_pool_counter(
        &next_ledger,
        &ActorId::new("self"),
        &PoolId::new(STOLEN_SPELL_STORAGE_POOL_ID),
        spell_storage_half_level_capacity(d.level_in_class("Spellthief")),
    );
    Ok(SpellthiefLedgerOutcome {
        play,
        ledger: next_ledger,
        spell_storage_pool,
    })
}

impl Engine {
    /// Project all Spellthief pools, clocks, marks, overlays, and lockouts from
    /// `d.class_play` onto `d.encounter_ledger`.
    pub fn sync_spellthief_encounter_ledger(
        &self,
        d: &CharacterDraft,
    ) -> EngineResult<EncounterLedger> {
        let mut ledger = d.encounter_ledger.clone();
        sync_spellthief_to_ledger(self, d, &d.class_play, &mut ledger)?;
        Ok(ledger)
    }

    /// Steal a willing caster's spell while synchronizing Table 2 half-level storage pool,
    /// Table 5 stolen-spell overlay, and Table 7 spontaneous victim lockout onto `EncounterLedger`.
    pub fn steal_willing_spell_with_ledger(
        &self,
        d: &CharacterDraft,
        ledger: &EncounterLedger,
        req: StealWillingSpell<'_>,
    ) -> EngineResult<SpellthiefLedgerOutcome> {
        let play = self.steal_willing_spell_with_consumption(d, req)?;
        finalize_spellthief_ledger(self, d, ledger, play)
    }

    /// Cast a stored stolen/absorbed spell while releasing its Table 2 storage budget and
    /// Table 5 overlay in `EncounterLedger`.
    pub fn cast_stolen_spell_with_ledger(
        &self,
        d: &CharacterDraft,
        ledger: &EncounterLedger,
        id: &str,
        request: &StolenSpellCast,
    ) -> EngineResult<SpellthiefLedgerOutcome> {
        let play = self.cast_stolen_spell(d, id, request)?;
        finalize_spellthief_ledger(self, d, ledger, play)
    }

    /// Steal a willing creature's spell-like ability while synchronizing its Table 5 timed
    /// overlay and Table 7 owner lockout onto `EncounterLedger`.
    pub fn steal_willing_spell_like_with_ledger(
        &self,
        d: &CharacterDraft,
        ledger: &EncounterLedger,
        target: &str,
        requested: &str,
        random_roll: Option<u32>,
        standard_available: bool,
    ) -> EngineResult<SpellthiefLedgerOutcome> {
        let play =
            self.steal_willing_spell_like(d, target, requested, random_roll, standard_available)?;
        finalize_spellthief_ledger(self, d, ledger, play)
    }

    /// Activate a stolen SLA while clearing its Table 5 timed overlay and Table 7 owner lockout.
    pub fn use_stolen_spell_like_with_ledger(
        &self,
        d: &CharacterDraft,
        ledger: &EncounterLedger,
        req: StolenSpellLikeUse<'_>,
    ) -> EngineResult<SpellthiefLedgerOutcome> {
        let play = self.use_stolen_spell_like_with_context(d, req)?;
        finalize_spellthief_ledger(self, d, ledger, play)
    }

    /// Steal a willing creature's energy resistance while syncing Table 3 clock and Table 4 mark.
    pub fn steal_willing_energy_resistance_with_ledger(
        &self,
        d: &CharacterDraft,
        ledger: &EncounterLedger,
        req: StealWillingEnergyResistance<'_>,
    ) -> EngineResult<SpellthiefLedgerOutcome> {
        let play = self.steal_willing_energy_resistance(d, req)?;
        finalize_spellthief_ledger(self, d, ledger, play)
    }

    /// Steal a willing creature's Spell Resistance while syncing Table 3 clock and Table 4 mark.
    pub fn steal_willing_spell_resistance_with_ledger(
        &self,
        d: &CharacterDraft,
        ledger: &EncounterLedger,
        target: &str,
        source: &str,
        source_expires: Option<u64>,
        standard_available: bool,
    ) -> EngineResult<SpellthiefLedgerOutcome> {
        let play = self.steal_willing_spell_resistance(
            d,
            target,
            source,
            source_expires,
            standard_available,
        )?;
        finalize_spellthief_ledger(self, d, ledger, play)
    }

    /// Steal a willing creature's active spell effect while syncing Table 3 clock and Table 4 mark.
    pub fn steal_willing_spell_effect_with_ledger(
        &self,
        d: &CharacterDraft,
        ledger: &EncounterLedger,
        req: StealWillingSpellEffect<'_>,
    ) -> EngineResult<SpellthiefLedgerOutcome> {
        let play = self.steal_willing_spell_effect(d, req)?;
        finalize_spellthief_ledger(self, d, ledger, play)
    }

    /// Start Spellthief *Arcane Sight* while enforcing and syncing Table 2 daily pool and Table 3 clock.
    pub fn start_spellthief_arcane_sight_with_ledger(
        &self,
        d: &CharacterDraft,
        ledger: &EncounterLedger,
        own_action: bool,
        swift_available: bool,
        suppressed: bool,
    ) -> EngineResult<SpellthiefLedgerOutcome> {
        let pool_key = PoolKey::new(ActorId::new("self"), PoolId::new(ARCANE_SIGHT_POOL_ID));
        if ledger
            .pools
            .get(&pool_key)
            .is_some_and(|pool| pool.remaining() == 0)
        {
            return Err(EngineError::rule_failure(
                "No daily Spellthief Arcane Sight uses remain",
            ));
        }
        let play =
            self.start_spellthief_arcane_sight(d, own_action, swift_available, suppressed)?;
        finalize_spellthief_ledger(self, d, ledger, play)
    }

    /// End Spellthief *Arcane Sight* while ceasing its Table 3 sustained clock.
    pub fn end_spellthief_arcane_sight_with_ledger(
        &self,
        d: &CharacterDraft,
        ledger: &EncounterLedger,
        standard_available: bool,
    ) -> EngineResult<SpellthiefLedgerOutcome> {
        let play = self.end_spellthief_arcane_sight(d, standard_available)?;
        finalize_spellthief_ledger(self, d, ledger, play)
    }

    /// Consume stored Spellthief energy via *Spelleater* while releasing its Table 2 budget
    /// and Table 5 overlay in `EncounterLedger`.
    pub fn consume_spelleater_with_ledger(
        &self,
        d: &CharacterDraft,
        ledger: &EncounterLedger,
        id: &str,
        spell_like: bool,
        mode: &SpelleaterConsumption,
    ) -> EngineResult<SpellthiefLedgerOutcome> {
        let play = self.consume_spelleater(d, id, spell_like, mode)?;
        finalize_spellthief_ledger(self, d, ledger, play)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pcgen_core::{
        advancement::{AdvancementFrame, AdvancementLane},
        encounter_ledger::RelationalMarkKey,
        spelltheft::{EnergyResistanceTheft, SpellResistanceTheft, StolenSpell, TheftSpell},
        CompiledRulePack,
    };

    #[test]
    fn spellthief_ledger_syncs_storage_pool_absorbed_pool_clocks_marks_and_overlays() {
        let engine = Engine::new(CompiledRulePack::default());
        let mut draft = CharacterDraft::default();
        draft.stats.insert("CHA".into(), 16);
        for lvl in 1..=15 {
            draft.advancement.push(AdvancementFrame::new(
                lvl,
                vec![AdvancementLane::primary("Spellthief", lvl, 6, 0)],
            ));
        }
        draft.class_play.scene.encounter.seconds = 60;
        draft.class_play.combat.tactics.stolen_spells.insert(
            "stolen-1-0".into(),
            StolenSpell {
                owner: "wizard".into(),
                stolen_at: 60,
                expires: 3660,
                spell: TheftSpell {
                    source_class: Some("Wizard".into()),
                    spell: "Fireball".into(),
                    level: 3,
                    caster_level: 10,
                    save_dc: 17,
                    arcane: true,
                    prepared_metamagic: Vec::new(),
                },
            },
        );
        draft.class_play.combat.tactics.stolen_spells.insert(
            "absorbed-cast1-1".into(),
            StolenSpell {
                owner: "casting:cast1".into(),
                stolen_at: 60,
                expires: 3660,
                spell: TheftSpell {
                    source_class: Some("Wizard".into()),
                    spell: "Ray of Frost".into(),
                    level: 0,
                    caster_level: 8,
                    save_dc: 13,
                    arcane: true,
                    prepared_metamagic: Vec::new(),
                },
            },
        );
        draft
            .class_play
            .combat
            .tactics
            .stolen_energy_resistance
            .push(EnergyResistanceTheft {
                target: "fiend".into(),
                energy: Energy::Fire,
                amount: 20,
                expires: 120,
                source: "Innate fire resistance".into(),
            });
        draft
            .class_play
            .combat
            .tactics
            .stolen_spell_resistance
            .push(SpellResistanceTheft {
                target: "fiend".into(),
                original: 25,
                gained: 20,
                expires: 78,
                source: "Innate SR".into(),
            });

        let ledger = match engine.sync_spellthief_encounter_ledger(&draft) {
            Ok(l) => l,
            Err(err) => panic!("sync_spellthief_encounter_ledger failed: {err}"),
        };
        let self_actor = ActorId::new("self");

        // Total storage: level 15 -> 30 half-levels; Fireball (6) + Ray of Frost (1) = 7 spent, 23 remaining.
        let storage = ledger_pool_counter(
            &ledger,
            &self_actor,
            &PoolId::new(STOLEN_SPELL_STORAGE_POOL_ID),
            0,
        );
        assert_eq!(storage.capacity, 30);
        assert_eq!(storage.spent, 7);
        assert_eq!(storage.remaining(), 23);

        // Absorbed pool tracks the 1 half-level specifically from absorbed-*.
        let absorbed = ledger_pool_counter(
            &ledger,
            &self_actor,
            &PoolId::new(ABSORB_SPELL_HELD_POOL_ID),
            0,
        );
        assert_eq!(absorbed.spent, 1);

        // Clocks and marks active for Fire resistance theft and SR theft.
        assert!(is_stolen_resistance_active(
            &ledger,
            &self_actor,
            Energy::Fire
        ));
        assert!(is_stolen_sr_active(&ledger, &self_actor, "fiend"));
        assert!(ledger
            .relational_marks
            .contains_key(&RelationalMarkKey::new(
                self_actor.clone(),
                STOLEN_SR_MARK_KIND,
                "fiend"
            )));

        // Timed overlays hold both active stolen/absorbed spells.
        let stolen_overlay_count = ledger
            .timed_overlays
            .values()
            .filter(|lease| lease.overlay_kind == STOLEN_SPELL_OVERLAY_KIND)
            .count();
        assert_eq!(stolen_overlay_count, 2);
    }
}
