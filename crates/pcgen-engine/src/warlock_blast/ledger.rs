//! Canonical `EncounterLedger` adapters for Warlock Eldritch Blast essence states,
//! ongoing Brimstone/Vitriolic clocks, active invocation states, and per-target lockouts.

use crate::{
    class_play::PlayResult,
    primitives::{
        ledger_error_to_engine_error,
        pool::{sync_ledger_hp_from_play, sync_ledger_pool, DailyCounter},
        timed::{
            is_lockout_active, is_sustained_clock_active, record_lockout_seconds,
            sync_ledger_clock_from_seconds, SECONDS_PER_ROUND,
        },
    },
    warlock_blast::apply_blast_essence_condition_to_ledger,
    CharacterDraft, Engine, EngineError, EngineResult,
};
use pcgen_core::{
    class_play::ClassPlay,
    encounter_ledger::{EncounterLedger, LockoutKey, StartClockRequest},
    mechanisms::{ActorId, ConditionId, MechanismId, PoolId, PoolResetCadence},
    warlock::EldritchBlastDelivery,
};
use std::collections::BTreeSet;

/// Canonical Table 7 lockout kind enforcing Brimstone Blast's once-per-6-second burn cap.
pub const BRIMSTONE_LOCKOUT_KIND: &str = "warlock_blast:brimstone_burn_tick";
/// Canonical Table 2 daily pool id for Warlock Fiendish Resilience.
pub const WARLOCK_RESILIENCE_POOL_ID: &str = "warlock:fiendish_resilience";
const INVOCATION_CLOCK_PREFIX: &str = "warlock_invocation:";
const RESILIENCE_CLOCK_ID: &str = "warlock:fiendish_resilience_active";
const BRIMSTONE_CLOCK_PREFIX: &str = "warlock_blast:brimstone:";
const VITRIOLIC_CLOCK_PREFIX: &str = "warlock_blast:vitriolic:";

pub(crate) fn invocation_slug(name: &str) -> String {
    name.trim().to_ascii_lowercase().replace([' ', '\''], "_")
}

fn invocation_clock_id(slug: &str) -> String {
    format!("{INVOCATION_CLOCK_PREFIX}{slug}")
}

fn brimstone_clock_id(casting: &str) -> String {
    format!("{BRIMSTONE_CLOCK_PREFIX}{casting}")
}

fn vitriolic_clock_id(casting: &str) -> String {
    format!("{VITRIOLIC_CLOCK_PREFIX}{casting}")
}

/// Record an active Warlock invocation state in `EncounterLedger` Table 3 (`sustained_clocks`).
pub fn record_warlock_invocation_in_ledger(
    ledger: &mut EncounterLedger,
    actor: &ActorId,
    slug: &str,
    label: &str,
    duration_rounds: Option<u32>,
) -> EngineResult<()> {
    let clock_id = invocation_clock_id(slug);
    ledger
        .start_clock(StartClockRequest {
            actor: actor.clone(),
            clock_id,
            mechanism_id: MechanismId::new(format!("warlock_invocation:{slug}")),
            display_name: label.to_string(),
            concurrency: None,
            max_duration_rounds: duration_rounds,
            linger_rounds: 0,
            on_cease_conditions: Vec::new(),
            evict_ids: Vec::new(),
        })
        .map_err(ledger_error_to_engine_error)?;
    Ok(())
}

/// Cease an active Warlock invocation clock in `EncounterLedger` Table 3 (`sustained_clocks`).
pub fn cease_warlock_invocation_in_ledger(
    ledger: &mut EncounterLedger,
    actor: &ActorId,
    slug: &str,
) -> EngineResult<()> {
    ledger
        .cease_clock(actor, &invocation_clock_id(slug))
        .map_err(ledger_error_to_engine_error)?;
    Ok(())
}

/// Return `true` when Warlock invocation `slug` is currently active in `EncounterLedger`.
pub fn is_warlock_invocation_active_in_ledger(
    ledger: &EncounterLedger,
    actor: &ActorId,
    slug: &str,
) -> bool {
    is_sustained_clock_active(ledger, actor, &invocation_clock_id(slug))
}

/// Record a Warlock essence/invocation cooldown lockout in `EncounterLedger` Table 7.
pub fn record_warlock_lockout(
    ledger: &mut EncounterLedger,
    source: &ActorId,
    kind: &str,
    target: Option<&ActorId>,
    duration_seconds: u64,
    reason: &str,
) -> EngineResult<u64> {
    let key = match target {
        Some(target_id) => LockoutKey::per_target(source.clone(), kind, target_id.clone()),
        None => LockoutKey::self_only(source.clone(), kind),
    };
    record_lockout_seconds(ledger, key, duration_seconds, reason)
}

/// Return `true` when `(source, kind, target)` currently has an active lockout in `EncounterLedger`.
pub fn is_warlock_lockout_active(
    ledger: &EncounterLedger,
    source: &ActorId,
    kind: &str,
    target: Option<&ActorId>,
) -> bool {
    let key = match target {
        Some(target_id) => LockoutKey::per_target(source.clone(), kind, target_id.clone()),
        None => LockoutKey::self_only(source.clone(), kind),
    };
    is_lockout_active(ledger, &key)
}

/// Synchronize active Warlock blast burns, Vitriolic acid, Brimstone lockouts, and
/// active Warlock invocation states from `ClassPlay` onto `EncounterLedger`.
pub fn sync_warlock_blast_to_ledger(
    state: &ClassPlay,
    ledger: &mut EncounterLedger,
) -> EngineResult<()> {
    let now = state.scene.encounter.seconds;
    sync_ledger_clock_from_seconds(ledger, now)?;
    let self_actor = ActorId::new("self");

    for (casting, burn) in &state.combat.tactics.brimstone_burns {
        let target = ActorId::new(burn.target.as_str());
        let clock_id = brimstone_clock_id(casting);
        if burn.expires > now {
            let rem_rounds =
                u32::try_from(burn.expires.saturating_sub(now).div_ceil(SECONDS_PER_ROUND))
                    .unwrap_or(u32::MAX)
                    .max(1);
            ledger
                .start_clock(StartClockRequest {
                    actor: target.clone(),
                    clock_id,
                    mechanism_id: MechanismId::new("warlock_blast:brimstone"),
                    display_name: format!("Brimstone Burn ({casting})"),
                    concurrency: None,
                    max_duration_rounds: Some(rem_rounds),
                    linger_rounds: 0,
                    on_cease_conditions: Vec::new(),
                    evict_ids: Vec::new(),
                })
                .map_err(ledger_error_to_engine_error)?;
            if state.combat.tactics.suppressed_brimstone.contains(casting) {
                ledger
                    .add_suppression_mask(
                        target,
                        format!("brimstone_suppress:{casting}"),
                        BTreeSet::from([ConditionId::new("burning")]),
                        format!("Brimstone Suppression ({casting})"),
                        Some(rem_rounds),
                    )
                    .map_err(ledger_error_to_engine_error)?;
            }
        } else {
            ledger
                .cease_clock(&target, &clock_id)
                .map_err(ledger_error_to_engine_error)?;
        }
    }

    for (target_id, last_at) in &state.combat.tactics.brimstone_last_damage {
        let elapsed = now.saturating_sub(*last_at);
        if elapsed < SECONDS_PER_ROUND {
            let remaining = SECONDS_PER_ROUND - elapsed;
            record_warlock_lockout(
                ledger,
                &self_actor,
                BRIMSTONE_LOCKOUT_KIND,
                Some(&ActorId::new(target_id.as_str())),
                remaining,
                "Brimstone burning 2d6 per-round cap",
            )?;
        }
    }

    for (casting, acid) in &state.combat.tactics.vitriolic_acid {
        let target = ActorId::new(acid.target.as_str());
        let clock_id = vitriolic_clock_id(casting);
        if acid.expires > now {
            let rem_rounds =
                u32::try_from(acid.expires.saturating_sub(now).div_ceil(SECONDS_PER_ROUND))
                    .unwrap_or(u32::MAX)
                    .max(1);
            ledger
                .start_clock(StartClockRequest {
                    actor: target,
                    clock_id,
                    mechanism_id: MechanismId::new("warlock_blast:vitriolic"),
                    display_name: format!("Vitriolic Acid ({casting})"),
                    concurrency: None,
                    max_duration_rounds: Some(rem_rounds),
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

    for (name, effect) in &state.combat.tactics.warlock_skill_invocations {
        let slug = invocation_slug(name);
        if effect.expires > now {
            let rem_rounds = u32::try_from(
                effect
                    .expires
                    .saturating_sub(now)
                    .div_ceil(SECONDS_PER_ROUND),
            )
            .unwrap_or(u32::MAX)
            .max(1);
            record_warlock_invocation_in_ledger(
                ledger,
                &self_actor,
                &slug,
                name,
                Some(rem_rounds),
            )?;
        } else {
            cease_warlock_invocation_in_ledger(ledger, &self_actor, &slug)?;
        }
    }

    let resilience_used = state
        .scene
        .resources
        .daily
        .get("warlock_fiendish_resilience")
        .copied()
        .unwrap_or(0);
    sync_ledger_pool(
        ledger,
        &self_actor,
        &PoolId::new(WARLOCK_RESILIENCE_POOL_ID),
        DailyCounter {
            capacity: 1,
            spent: resilience_used,
        },
        PoolResetCadence::Daily,
    );
    if let Some(resilience) = state.combat.tactics.warlock_resilience.as_ref() {
        if resilience.expires > now {
            let rem_rounds = u32::try_from(
                resilience
                    .expires
                    .saturating_sub(now)
                    .div_ceil(SECONDS_PER_ROUND),
            )
            .unwrap_or(u32::MAX)
            .max(1);
            ledger
                .start_clock(StartClockRequest {
                    actor: self_actor.clone(),
                    clock_id: RESILIENCE_CLOCK_ID.to_string(),
                    mechanism_id: MechanismId::new("warlock:fiendish_resilience"),
                    display_name: "Fiendish Resilience".to_string(),
                    concurrency: None,
                    max_duration_rounds: Some(rem_rounds),
                    linger_rounds: 0,
                    on_cease_conditions: Vec::new(),
                    evict_ids: Vec::new(),
                })
                .map_err(ledger_error_to_engine_error)?;
        } else {
            ledger
                .cease_clock(&self_actor, RESILIENCE_CLOCK_ID)
                .map_err(ledger_error_to_engine_error)?;
        }
    }

    for target_id in state.scene.health.keys() {
        sync_ledger_hp_from_play(ledger, state, target_id);
    }

    Ok(())
}

/// Paired `ClassPlay` + canonical `EncounterLedger` result for Warlock blast flows.
#[derive(Debug)]
pub struct WarlockBlastLedgerOutcome {
    pub play: PlayResult,
    pub ledger: EncounterLedger,
}

impl Engine {
    /// Return `true` when Warlock invocation `name` is currently active in `ledger`.
    pub fn is_warlock_invocation_active_in_ledger(
        &self,
        ledger: &EncounterLedger,
        name: &str,
    ) -> bool {
        is_warlock_invocation_active_in_ledger(
            ledger,
            &ActorId::new("self"),
            &invocation_slug(name),
        )
    }

    /// Project active Warlock blast clocks and lockouts from `d.class_play` onto `d.encounter_ledger`.
    pub fn sync_warlock_blast_encounter_ledger(
        &self,
        d: &CharacterDraft,
    ) -> EngineResult<EncounterLedger> {
        let mut ledger = d.encounter_ledger.clone();
        sync_warlock_blast_to_ledger(&d.class_play, &mut ledger)?;
        Ok(ledger)
    }

    /// Deliver an Eldritch Blast and record its essence conditions, clocks, and HP onto
    /// `EncounterLedger` while keeping `ClassPlay` synchronized.
    pub fn deliver_eldritch_blast_with_ledger(
        &self,
        d: &CharacterDraft,
        ledger: &EncounterLedger,
        r: &EldritchBlastDelivery,
    ) -> EngineResult<WarlockBlastLedgerOutcome> {
        let essence = d
            .class_play
            .scene
            .cast_effects
            .get(&r.casting)
            .and_then(|cast| cast.native_blast.as_ref())
            .and_then(|blast| blast.essence);
        let play = self.deliver_eldritch_blast(d, r)?;
        let mut next_ledger = ledger.clone();
        sync_warlock_blast_to_ledger(&play.state, &mut next_ledger)?;
        if let Some(essence) = essence {
            let failed_save = play
                .state
                .scene
                .cast_effects
                .get(&r.casting)
                .and_then(|event| event.resolved.get(&format!("0:{}", r.defense.target)))
                .is_some_and(|outcome| outcome.saved == Some(false));
            if failed_save {
                let target_id = ActorId::new(r.defense.target.as_str());
                let _ = apply_blast_essence_condition_to_ledger(
                    &mut next_ledger,
                    &r.casting,
                    &target_id,
                    essence,
                )?;
            }
        }
        Ok(WarlockBlastLedgerOutcome {
            play,
            ledger: next_ledger,
        })
    }

    /// Resolve Brimstone burning damage while reading and enforcing the canonical 6-second
    /// per-target lockout in `EncounterLedger` Table 7 alongside `ClassPlay`.
    pub fn resolve_brimstone_burning_with_ledger(
        &self,
        d: &CharacterDraft,
        ledger: &EncounterLedger,
        target: &str,
        dice: [u32; 2],
        massive: Option<u32>,
    ) -> EngineResult<WarlockBlastLedgerOutcome> {
        let mut synced = ledger.clone();
        sync_ledger_clock_from_seconds(&mut synced, d.class_play.scene.encounter.seconds)?;
        let self_actor = ActorId::new("self");
        let target_actor = ActorId::new(target);
        if is_warlock_lockout_active(
            &synced,
            &self_actor,
            BRIMSTONE_LOCKOUT_KIND,
            Some(&target_actor),
        ) {
            return Err(EngineError::rule_failure(
                "This target already resolved Brimstone burning within the current six-second interval",
            ));
        }
        let play = self.resolve_brimstone_burning(d, target, dice, massive)?;
        sync_warlock_blast_to_ledger(&play.state, &mut synced)?;
        Ok(WarlockBlastLedgerOutcome {
            play,
            ledger: synced,
        })
    }

    /// Dismiss an active Warlock blast essence effect across both `ClassPlay` and `EncounterLedger`.
    pub fn dismiss_warlock_blast_effect_with_ledger(
        &self,
        d: &CharacterDraft,
        ledger: &EncounterLedger,
        casting: &str,
        standard_available: bool,
        gesture_available: bool,
    ) -> EngineResult<WarlockBlastLedgerOutcome> {
        let play =
            self.dismiss_warlock_blast_effect(d, casting, standard_available, gesture_available)?;
        let mut next_ledger = ledger.clone();
        sync_ledger_clock_from_seconds(&mut next_ledger, play.state.scene.encounter.seconds)?;
        let brim_id = brimstone_clock_id(casting);
        let vit_id = vitriolic_clock_id(casting);
        let prefix = format!("blast:{casting}:");
        for state in next_ledger.conditions.values_mut() {
            state
                .active_conditions
                .retain(|cond| !cond.instance_id.starts_with(&prefix));
            state
                .suppression_masks
                .retain(|mask| mask.mask_id != format!("brimstone_suppress:{casting}"));
        }
        let clock_targets: Vec<(ActorId, String)> = next_ledger
            .sustained_clocks
            .keys()
            .filter(|k| k.clock_id == brim_id || k.clock_id == vit_id)
            .map(|k| (k.actor.clone(), k.clock_id.clone()))
            .collect();
        for (actor, clock_id) in clock_targets {
            next_ledger
                .cease_clock(&actor, &clock_id)
                .map_err(ledger_error_to_engine_error)?;
        }
        Ok(WarlockBlastLedgerOutcome {
            play,
            ledger: next_ledger,
        })
    }
}
