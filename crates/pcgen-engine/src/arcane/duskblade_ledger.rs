//! Canonical `EncounterLedger` pool and sustained-clock adapters for Duskblade
//! *Arcane Attunement*, *Quick Cast*, *Arcane Channeling*, and active attunement SLAs
//! (*Read Magic*, *Dancing Lights*, *Ghost Sound*).

use crate::{
    class_play::PlayResult,
    duskblade_attunement::DuskbladeAttunementContext,
    primitives::{
        ledger_error_to_engine_error,
        pool::{ledger_pool_counter, sync_ledger_pool, DailyCounter},
        timed::{is_sustained_clock_active, sync_ledger_clock_from_seconds, SECONDS_PER_ROUND},
    },
    CharacterDraft, Engine, EngineError, EngineResult,
};
use pcgen_core::{
    class_play::ClassPlay,
    encounter_ledger::{EncounterLedger, PoolKey, StartClockRequest},
    mechanisms::{ActorId, MechanismId, PoolId, PoolResetCadence},
};

/// Canonical `ClassPlay.scene.resources.daily` key for Duskblade *Arcane Attunement*.
pub const ARCANE_ATTUNEMENT_DAILY_KEY: &str = "Duskblade: Arcane Attunement";
/// Canonical `EncounterLedger` Table 2 daily pool ID for Duskblade *Arcane Attunement*.
pub const ARCANE_ATTUNEMENT_POOL_ID: &str = "duskblade:arcane_attunement";
/// Canonical `ClassPlay.scene.resources.daily` key for Duskblade *Quick Cast*.
pub const QUICK_CAST_DAILY_KEY: &str = "Duskblade: Quick Cast";
/// Canonical `EncounterLedger` Table 2 daily pool ID for Duskblade *Quick Cast*.
pub const QUICK_CAST_POOL_ID: &str = "duskblade:quick_cast";
/// Canonical `EncounterLedger` Table 3 sustained clock ID for an active *Arcane Channeling* window.
pub const ARCANE_CHANNELING_CLOCK_ID: &str = "duskblade:arcane_channeling";
/// Prefix for active *Read Magic* SLA clocks in Table 3 (`sustained_clocks`).
pub const READ_MAGIC_CLOCK_PREFIX: &str = "duskblade:read_magic:";
/// Prefix for active *Dancing Lights* SLA clocks in Table 3 (`sustained_clocks`).
pub const DANCING_LIGHTS_CLOCK_PREFIX: &str = "duskblade:dancing_lights:";
/// Prefix for active *Ghost Sound* SLA clocks in Table 3 (`sustained_clocks`).
pub const GHOST_SOUND_CLOCK_PREFIX: &str = "duskblade:ghost_sound:";

/// Daily capacity for Duskblade *Arcane Attunement* (`3 + Int modifier`, minimum `0`).
pub fn arcane_attunement_capacity(int_score: i32) -> u32 {
    (3 + (int_score - 10).div_euclid(2)).max(0) as u32
}

/// Daily capacity for Duskblade *Quick Cast* (`1/day` at level 5, scaling every 5 levels to `4/day` at 20).
pub const fn quick_cast_daily_capacity(duskblade_level: u32) -> u32 {
    if duskblade_level < 5 {
        0
    } else if duskblade_level >= 20 {
        4
    } else {
        duskblade_level / 5
    }
}

/// Stable Table 3 `clock_id` for a Duskblade *Read Magic* session.
pub fn read_magic_clock_id(session: &str) -> String {
    format!("{READ_MAGIC_CLOCK_PREFIX}{session}")
}

/// Stable Table 3 `clock_id` for a Duskblade *Dancing Lights* casting.
pub fn dancing_lights_clock_id(casting: &str) -> String {
    format!("{DANCING_LIGHTS_CLOCK_PREFIX}{casting}")
}

/// Stable Table 3 `clock_id` for a Duskblade *Ghost Sound* casting.
pub fn ghost_sound_clock_id(casting: &str) -> String {
    format!("{GHOST_SOUND_CLOCK_PREFIX}{casting}")
}

/// Start a 1-round *Arcane Channeling* delivery window in `EncounterLedger` Table 3 (`sustained_clocks`).
pub fn start_arcane_channeling_window(
    ledger: &mut EncounterLedger,
    actor: &ActorId,
    spell_name: &str,
    full_attack: bool,
) -> EngineResult<()> {
    let trimmed = spell_name.trim();
    if trimmed.is_empty() {
        return Err(EngineError::invalid_input(
            "Name the touch spell channeled into Arcane Channeling",
        ));
    }
    let label = if full_attack {
        format!("Arcane Channeling (Full Attack): {trimmed}")
    } else {
        format!("Arcane Channeling: {trimmed}")
    };
    ledger
        .start_clock(StartClockRequest {
            actor: actor.clone(),
            clock_id: ARCANE_CHANNELING_CLOCK_ID.to_string(),
            mechanism_id: MechanismId::new("duskblade:arcane_channeling"),
            display_name: label,
            concurrency: None,
            max_duration_rounds: Some(1),
            linger_rounds: 0,
            on_cease_conditions: Vec::new(),
            evict_ids: Vec::new(),
        })
        .map_err(ledger_error_to_engine_error)?;
    Ok(())
}

/// End an active *Arcane Channeling* window in `EncounterLedger` Table 3.
pub fn end_arcane_channeling_window(
    ledger: &mut EncounterLedger,
    actor: &ActorId,
) -> EngineResult<()> {
    ledger
        .cease_clock(actor, ARCANE_CHANNELING_CLOCK_ID)
        .map_err(ledger_error_to_engine_error)?;
    Ok(())
}

/// Return `true` when `actor` has an active, unexpired *Arcane Channeling* window in `EncounterLedger`.
pub fn is_arcane_channeling_active(ledger: &EncounterLedger, actor: &ActorId) -> bool {
    is_sustained_clock_active(ledger, actor, ARCANE_CHANNELING_CLOCK_ID)
}

fn cease_duskblade_prefixed_clocks(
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

/// Synchronize Duskblade Arcane Attunement & Quick Cast daily pools (Table 2) and active
/// Read Magic / Dancing Lights / Ghost Sound SLA clocks (Table 3) onto `EncounterLedger`.
pub fn sync_duskblade_to_ledger(
    engine: &Engine,
    d: &CharacterDraft,
    state: &ClassPlay,
    ledger: &mut EncounterLedger,
) -> EngineResult<()> {
    let now = state.scene.encounter.seconds;
    sync_ledger_clock_from_seconds(ledger, now)?;
    let self_actor = ActorId::new("self");
    let duskblade_level = d.level_in_class("Duskblade");

    if duskblade_level > 0 {
        let snapshot = engine.evaluate(d);
        let int_score = snapshot
            .stats
            .get("INT")
            .copied()
            .or_else(|| d.stats.get("INT").copied())
            .unwrap_or(10);
        let cap = arcane_attunement_capacity(int_score);
        sync_ledger_pool(
            ledger,
            &self_actor,
            &PoolId::new(ARCANE_ATTUNEMENT_POOL_ID),
            DailyCounter::from_map(
                &state.scene.resources.daily,
                ARCANE_ATTUNEMENT_DAILY_KEY,
                cap,
            ),
            PoolResetCadence::Daily,
        );

        let quick_cap = quick_cast_daily_capacity(duskblade_level);
        if quick_cap > 0 {
            sync_ledger_pool(
                ledger,
                &self_actor,
                &PoolId::new(QUICK_CAST_POOL_ID),
                DailyCounter::from_map(
                    &state.scene.resources.daily,
                    QUICK_CAST_DAILY_KEY,
                    quick_cap,
                ),
                PoolResetCadence::Daily,
            );
        }
    }

    cease_duskblade_prefixed_clocks(ledger, &self_actor, READ_MAGIC_CLOCK_PREFIX)?;
    for (id, session) in &state.arcane.read_magic_sessions {
        if session.ended.is_none() && session.expires > now {
            let rem_rounds = u32::try_from(
                session
                    .expires
                    .saturating_sub(now)
                    .div_ceil(SECONDS_PER_ROUND),
            )
            .unwrap_or(u32::MAX)
            .max(1);
            ledger
                .start_clock(StartClockRequest {
                    actor: self_actor.clone(),
                    clock_id: read_magic_clock_id(id),
                    mechanism_id: MechanismId::new("duskblade:read_magic"),
                    display_name: format!("Read Magic ({id})"),
                    concurrency: None,
                    max_duration_rounds: Some(rem_rounds),
                    linger_rounds: 0,
                    on_cease_conditions: Vec::new(),
                    evict_ids: Vec::new(),
                })
                .map_err(ledger_error_to_engine_error)?;
        }
    }

    cease_duskblade_prefixed_clocks(ledger, &self_actor, DANCING_LIGHTS_CLOCK_PREFIX)?;
    for (id, lights) in &state.arcane.dancing_lights {
        if lights.ended.is_none() && lights.expires > now {
            let rem_rounds = u32::try_from(
                lights
                    .expires
                    .saturating_sub(now)
                    .div_ceil(SECONDS_PER_ROUND),
            )
            .unwrap_or(u32::MAX)
            .max(1);
            ledger
                .start_clock(StartClockRequest {
                    actor: self_actor.clone(),
                    clock_id: dancing_lights_clock_id(id),
                    mechanism_id: MechanismId::new("duskblade:dancing_lights"),
                    display_name: format!("Dancing Lights ({id})"),
                    concurrency: None,
                    max_duration_rounds: Some(rem_rounds),
                    linger_rounds: 0,
                    on_cease_conditions: Vec::new(),
                    evict_ids: Vec::new(),
                })
                .map_err(ledger_error_to_engine_error)?;
        }
    }

    cease_duskblade_prefixed_clocks(ledger, &self_actor, GHOST_SOUND_CLOCK_PREFIX)?;
    for (id, sound) in &state.arcane.ghost_sounds {
        if sound.ended.is_none() && sound.expires > now {
            let rem_rounds = u32::try_from(
                sound
                    .expires
                    .saturating_sub(now)
                    .div_ceil(SECONDS_PER_ROUND),
            )
            .unwrap_or(u32::MAX)
            .max(1);
            ledger
                .start_clock(StartClockRequest {
                    actor: self_actor.clone(),
                    clock_id: ghost_sound_clock_id(id),
                    mechanism_id: MechanismId::new("duskblade:ghost_sound"),
                    display_name: format!("Ghost Sound ({id})"),
                    concurrency: None,
                    max_duration_rounds: Some(rem_rounds),
                    linger_rounds: 0,
                    on_cease_conditions: Vec::new(),
                    evict_ids: Vec::new(),
                })
                .map_err(ledger_error_to_engine_error)?;
        }
    }

    Ok(())
}

/// Paired `ClassPlay` + canonical `EncounterLedger` result for Duskblade Arcane Attunement flows.
#[derive(Debug)]
pub struct DuskbladeLedgerOutcome {
    pub play: PlayResult,
    pub ledger: EncounterLedger,
    pub attunement_pool: DailyCounter,
}

fn require_ledger_attunement_available(ledger: &EncounterLedger) -> EngineResult<()> {
    let key = PoolKey::new(ActorId::new("self"), PoolId::new(ARCANE_ATTUNEMENT_POOL_ID));
    if ledger
        .pools
        .get(&key)
        .is_some_and(|pool| pool.remaining() == 0)
    {
        return Err(EngineError::rule_failure(
            "No shared Arcane Attunement uses remain",
        ));
    }
    Ok(())
}

fn finalize_attunement_ledger(
    engine: &Engine,
    d: &CharacterDraft,
    base_ledger: &EncounterLedger,
    play: PlayResult,
) -> EngineResult<DuskbladeLedgerOutcome> {
    let mut next_ledger = base_ledger.clone();
    sync_duskblade_to_ledger(engine, d, &play.state, &mut next_ledger)?;
    let attunement_pool = ledger_pool_counter(
        &next_ledger,
        &ActorId::new("self"),
        &PoolId::new(ARCANE_ATTUNEMENT_POOL_ID),
        0,
    );
    Ok(DuskbladeLedgerOutcome {
        play,
        ledger: next_ledger,
        attunement_pool,
    })
}

impl Engine {
    /// Project Duskblade Arcane Attunement & Quick Cast pools and active attunement SLA clocks
    /// from `d.class_play` onto `d.encounter_ledger`.
    pub fn sync_duskblade_encounter_ledger(
        &self,
        d: &CharacterDraft,
    ) -> EngineResult<EncounterLedger> {
        let mut ledger = d.encounter_ledger.clone();
        sync_duskblade_to_ledger(self, d, &d.class_play, &mut ledger)?;
        Ok(ledger)
    }

    /// Open a 1-round Duskblade *Arcane Channeling* delivery window in `EncounterLedger` Table 3
    /// (`sustained_clocks`), validating Duskblade 3+ (or 13+ for full-attack channeling).
    pub fn begin_duskblade_arcane_channeling_with_ledger(
        &self,
        d: &CharacterDraft,
        ledger: &EncounterLedger,
        spell_name: &str,
        full_attack: bool,
    ) -> EngineResult<EncounterLedger> {
        let adapter = self.duskblade_channel_adapter(d).ok_or_else(|| {
            EngineError::rule_failure("Arcane Channeling requires at least Duskblade level 3")
        })?;
        if full_attack && !adapter.allows_full_attack_channel {
            return Err(EngineError::rule_failure(
                "Full-attack Arcane Channeling requires Duskblade level 13",
            ));
        }
        let mut next_ledger = ledger.clone();
        sync_duskblade_to_ledger(self, d, &d.class_play, &mut next_ledger)?;
        start_arcane_channeling_window(
            &mut next_ledger,
            &ActorId::new("self"),
            spell_name,
            full_attack,
        )?;
        Ok(next_ledger)
    }

    /// Activate Duskblade *Flare* while enforcing and syncing Table 2 Arcane Attunement charges.
    pub fn activate_duskblade_flare_with_ledger(
        &self,
        d: &CharacterDraft,
        ledger: &EncounterLedger,
        target: &str,
        sightless: bool,
        ctx: DuskbladeAttunementContext<'_>,
    ) -> EngineResult<DuskbladeLedgerOutcome> {
        require_ledger_attunement_available(ledger)?;
        let play = self.activate_duskblade_flare(d, target, sightless, ctx)?;
        finalize_attunement_ledger(self, d, ledger, play)
    }

    /// Activate Duskblade *Read Magic* while syncing Table 2 daily pool and Table 3 session clock.
    pub fn activate_duskblade_read_magic_with_ledger(
        &self,
        d: &CharacterDraft,
        ledger: &EncounterLedger,
        ctx: DuskbladeAttunementContext<'_>,
    ) -> EngineResult<DuskbladeLedgerOutcome> {
        require_ledger_attunement_available(ledger)?;
        let play = self.activate_duskblade_read_magic(
            d,
            ctx.source,
            ctx.activation,
            ctx.suppressed,
            ctx.actual_context,
        )?;
        finalize_attunement_ledger(self, d, ledger, play)
    }

    /// Activate Duskblade *Dancing Lights* while syncing Table 2 daily pool and Table 3 clock.
    pub fn activate_duskblade_dancing_lights_with_ledger(
        &self,
        d: &CharacterDraft,
        ledger: &EncounterLedger,
        center: [i32; 2],
        positions: Vec<[i32; 2]>,
        ctx: DuskbladeAttunementContext<'_>,
    ) -> EngineResult<DuskbladeLedgerOutcome> {
        require_ledger_attunement_available(ledger)?;
        let play = self.activate_duskblade_dancing_lights(d, center, positions, ctx)?;
        finalize_attunement_ledger(self, d, ledger, play)
    }

    /// Activate Duskblade *Ghost Sound* while syncing Table 2 daily pool and Table 3 clock.
    pub fn activate_duskblade_ghost_sound_with_ledger(
        &self,
        d: &CharacterDraft,
        ledger: &EncounterLedger,
        position: [i32; 2],
        character: &str,
        human_volume: u32,
        ctx: DuskbladeAttunementContext<'_>,
    ) -> EngineResult<DuskbladeLedgerOutcome> {
        require_ledger_attunement_available(ledger)?;
        let play =
            self.activate_duskblade_ghost_sound(d, position, character, human_volume, ctx)?;
        finalize_attunement_ledger(self, d, ledger, play)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::primitives::timed::advance_ledger_rounds;
    use pcgen_core::advancement::{AdvancementFrame, AdvancementLane};
    use pcgen_core::CompiledRulePack;

    #[test]
    fn duskblade_ledger_tracks_attunement_pool_and_channeling_clock_expiry() {
        let engine = Engine::new(CompiledRulePack::default());
        let mut draft = CharacterDraft::default();
        draft.stats.insert("INT".into(), 16);
        for lvl in 1..=5 {
            draft.advancement.push(AdvancementFrame::new(
                lvl,
                vec![AdvancementLane::primary("Duskblade", lvl, 8, 0)],
            ));
        }
        draft
            .class_play
            .scene
            .resources
            .daily
            .insert(ARCANE_ATTUNEMENT_DAILY_KEY.into(), 2);

        let ledger = match engine.sync_duskblade_encounter_ledger(&draft) {
            Ok(l) => l,
            Err(err) => panic!("sync_duskblade_encounter_ledger failed: {err}"),
        };
        let self_actor = ActorId::new("self");
        let attune = ledger_pool_counter(
            &ledger,
            &self_actor,
            &PoolId::new(ARCANE_ATTUNEMENT_POOL_ID),
            0,
        );
        assert_eq!(attune.capacity, 6);
        assert_eq!(attune.spent, 2);
        assert_eq!(attune.remaining(), 4);

        let quick = ledger_pool_counter(&ledger, &self_actor, &PoolId::new(QUICK_CAST_POOL_ID), 0);
        assert_eq!(quick.capacity, 1);
        assert_eq!(quick.remaining(), 1);

        let full_denied = engine.begin_duskblade_arcane_channeling_with_ledger(
            &draft,
            &ledger,
            "Shocking Grasp",
            true,
        );
        assert!(matches!(full_denied, Err(EngineError::RuleFailure(_))));

        let mut channeling = match engine.begin_duskblade_arcane_channeling_with_ledger(
            &draft,
            &ledger,
            "Shocking Grasp",
            false,
        ) {
            Ok(l) => l,
            Err(err) => panic!("single-attack channeling failed: {err}"),
        };
        assert!(is_arcane_channeling_active(&channeling, &self_actor));

        if let Err(err) = advance_ledger_rounds(&mut channeling, 1) {
            panic!("advance_ledger_rounds failed: {err}");
        }
        assert!(!is_arcane_channeling_active(&channeling, &self_actor));
    }
}
