//! Unified `EngineResult`-native lifecycle, concurrency, and linger core for
//! Bardic Music / Bardic Performance / Skald Raging Song.
//!
//! Centralizes shared rules across `bard.rs`, `bard_freedom.rs`, `bard_greatness.rs`,
//! `bard_heroics.rs`, `concurrency_performance.rs`, and `skald_rage.rs`:
//! - `EncounterLedger` sustained-clock / `MechanismVm` execution, `SkipLinger` eviction,
//!   linger cancellation, projected aura deactivation, and `ClassPlay -> EncounterLedger` sync;
//! - Declarative [`PerformanceSpec`] descriptors linked to [`BardicPerformanceKind`];
//! - Performer/listener eligibility, daily-use, and deafness activation checks;
//! - Lingering deadlines, hearing transitions, and shared `refresh` sweeps;
//! - Concentration boundary maintenance, injury DC validation, and SLA caster level.

use crate::{
    bard::concurrency_performance::{
        active_or_lingering_performances, BardicPerformanceEdition, BardicPerformanceKind,
        BardicPerformanceStatus, BARDIC_PERFORMANCE_GROUP,
    },
    class_play::PlayResult,
    mechanism_vm::{MechanismVm, VmEvent, VmInvokeRequest, VmOutcome, VmStep},
    CharacterDraft, Engine, EngineError, EngineResult,
};
use pcgen_core::{
    bard::{BardSuggestion, HeroicsListener},
    class_play::{ClassPlay, SceneActor},
    domain::{SkillDefinition, SpellDefinition},
    encounter_ledger::{
        ClockInstanceKey, EncounterLedger, PoolKey, SustainedClockState, SECONDS_PER_ROUND,
    },
    mechanisms::{
        ActionEconomyCost, ActorId, ClockSpec, ConcurrencyGroupId, ConcurrencySlot, MechanismAtom,
        MechanismId, PoolId, PoolKind, PoolResetCadence, PoolSpec, ReplacePolicy,
    },
};
use std::collections::{BTreeMap, BTreeSet};

/// Ergonomic bridge from unmigrated `Result<T, String>` helpers into [`EngineResult`].
pub(crate) trait LegacyResultExt<T> {
    fn into_engine(self) -> EngineResult<T>;
}

impl<T> LegacyResultExt<T> for Result<T, String> {
    fn into_engine(self) -> EngineResult<T> {
        self.map_err(EngineError::from_legacy)
    }
}

impl<T> LegacyResultExt<T> for EngineResult<T> {
    fn into_engine(self) -> EngineResult<T> {
        self
    }
}

/// Concise typed-error conversions for `Option<T>` inside the `bard` domain.
pub(crate) trait OptionErrExt<T> {
    fn ok_rule(self, msg: &'static str) -> EngineResult<T>;
    fn ok_input(self, msg: &'static str) -> EngineResult<T>;
    fn ok_evidence(self, msg: &'static str) -> EngineResult<T>;
    fn ok_data(self, msg: &'static str) -> EngineResult<T>;
    fn ok_overflow(self, msg: &'static str) -> EngineResult<T>;
}

impl<T> OptionErrExt<T> for Option<T> {
    fn ok_rule(self, msg: &'static str) -> EngineResult<T> {
        self.ok_or_else(|| EngineError::rule_failure(msg))
    }
    fn ok_input(self, msg: &'static str) -> EngineResult<T> {
        self.ok_or_else(|| EngineError::invalid_input(msg))
    }
    fn ok_evidence(self, msg: &'static str) -> EngineResult<T> {
        self.ok_or_else(|| EngineError::missing_evidence(msg))
    }
    fn ok_data(self, msg: &'static str) -> EngineResult<T> {
        self.ok_or_else(|| EngineError::rule_data(msg))
    }
    fn ok_overflow(self, msg: &'static str) -> EngineResult<T> {
        self.ok_or_else(|| EngineError::overflow(msg))
    }
}

/// Performer readiness requirement checked when starting a performance.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PerformerRequirement {
    Conscious {
        missing_err: &'static str,
        incapacitated_err: &'static str,
    },
    CapablePhysical {
        missing_err: &'static str,
        incapacitated_err: &'static str,
    },
    ConsciousSighted {
        missing_err: &'static str,
        incapacitated_err: &'static str,
    },
}

/// How a performance validates an optional deafness percentile activation roll.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DeafnessPolicy {
    /// When deaf, requires `1..=100` (spoiled on `<= 20`); ignored when hearing.
    Permissive { missing_roll_err: &'static str },
    /// When deaf, requires `1..=100` (spoiled on `<= 20`); rejected when hearing.
    Strict {
        missing_roll_err: &'static str,
        unexpected_roll_err: &'static str,
    },
}

/// Declarative descriptor for a Bardic Music performance or music-gated ability.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct PerformanceSpec {
    pub kind: Option<BardicPerformanceKind>,
    pub min_bard_level: u32,
    pub min_perform_ranks: f64,
    pub requires_patient_attention: bool,
    pub requires_attention_upfront: bool,
    pub consumes_daily_use: bool,
    pub max_targets_base_level: Option<u32>,
    pub qualification_err: &'static str,
    pub active_conflict_err: &'static str,
    pub no_uses_err: &'static str,
    pub deafness: DeafnessPolicy,
}

impl PerformanceSpec {
    const fn base(
        min_bard_level: u32,
        min_perform_ranks: f64,
        qualification_err: &'static str,
        deafness: DeafnessPolicy,
    ) -> Self {
        Self {
            kind: None,
            min_bard_level,
            min_perform_ranks,
            requires_patient_attention: false,
            requires_attention_upfront: false,
            consumes_daily_use: true,
            max_targets_base_level: None,
            qualification_err,
            active_conflict_err: "Stop the current performance first",
            no_uses_err: "No bardic music uses remain",
            deafness,
        }
    }

    const fn for_kind(
        kind: BardicPerformanceKind,
        min_perform_ranks: f64,
        qualification_err: &'static str,
        deafness: DeafnessPolicy,
    ) -> Self {
        let mut spec = Self::base(
            kind.min_level(),
            min_perform_ranks,
            qualification_err,
            deafness,
        );
        spec.kind = Some(kind);
        spec
    }

    const fn patient(mut self) -> Self {
        self.requires_patient_attention = true;
        self
    }

    const fn attention_upfront(mut self) -> Self {
        self.requires_attention_upfront = true;
        self
    }

    const fn no_daily_use(mut self) -> Self {
        self.consumes_daily_use = false;
        self
    }

    const fn scaled_targets(mut self, base_level: u32) -> Self {
        self.max_targets_base_level = Some(base_level);
        self
    }

    const fn conflict_err(mut self, err: &'static str) -> Self {
        self.active_conflict_err = err;
        self
    }

    const fn no_uses(mut self, err: &'static str) -> Self {
        self.no_uses_err = err;
        self
    }

    /// Level-scaled maximum target count (`1 + (level - base) / 3`), if applicable.
    pub(crate) fn max_targets(&self, bard_level: u32) -> Option<u32> {
        self.max_targets_base_level
            .map(|base| 1 + bard_level.saturating_sub(base) / 3)
    }
}

const DEAF_PERCENTILE_DEFAULT: DeafnessPolicy = DeafnessPolicy::Permissive {
    missing_roll_err: "Supply a percentile roll for deaf performance",
};

const SUGGESTION_DEAF_POLICY: DeafnessPolicy = DeafnessPolicy::Strict {
    missing_roll_err:
        "Suggestion while deaf requires the actual bardic music activation percentile",
    unexpected_roll_err: "A hearing bard does not make a deafness activation roll",
};

pub(crate) const INSPIRE_COURAGE_SPEC: PerformanceSpec = PerformanceSpec::for_kind(
    BardicPerformanceKind::InspireCourage,
    3.0,
    "Inspire Courage requires Bard level 1 and three ranks in a Perform skill",
    DeafnessPolicy::Permissive {
        missing_roll_err: "Deaf performance requires a percentile roll",
    },
)
.attention_upfront()
.no_uses("No bardic music uses remain today");

pub(crate) const INSPIRE_COMPETENCE_SPEC: PerformanceSpec = PerformanceSpec::for_kind(
    BardicPerformanceKind::InspireCompetence,
    6.0,
    "Inspire Competence requires Bard 3 and six Perform ranks",
    DeafnessPolicy::Strict {
        missing_roll_err:
            "Starting Inspire Competence while deaf requires an actual percentile roll",
        unexpected_roll_err: "A hearing performer does not make a deafness activation roll",
    },
)
.patient()
.attention_upfront();

pub(crate) const COUNTERSONG_SPEC: PerformanceSpec = PerformanceSpec::for_kind(
    BardicPerformanceKind::Countersong,
    3.0,
    "Countersong requires Bard 1 and three ranks in the chosen Perform skill",
    DeafnessPolicy::Strict {
        missing_roll_err: "Starting Countersong while deaf requires its actual percentile failure roll",
        unexpected_roll_err: "Supply a deafness percentile only when starting a new Countersong while deaf; continuing a performance does not reroll its original activation",
    },
)
.attention_upfront()
.conflict_err("Stop the previous performance first");

pub(crate) const FASCINATE_SPEC: PerformanceSpec = PerformanceSpec::for_kind(
    BardicPerformanceKind::Fascinate,
    3.0,
    "Fascinate requires Bard 1 and three Perform ranks",
    DeafnessPolicy::Strict {
        missing_roll_err: "Starting Fascinate while deaf requires an actual percentile roll",
        unexpected_roll_err: "A hearing performer does not make a deafness activation roll",
    },
)
.patient()
.attention_upfront()
.scaled_targets(1)
.conflict_err("Stop the existing performance first");

pub(crate) const SUGGESTION_SPEC: PerformanceSpec = PerformanceSpec::base(
    6,
    9.0,
    "Bard level and Perform ranks do not qualify for this suggestion ability",
    SUGGESTION_DEAF_POLICY,
)
.patient()
.attention_upfront()
.no_daily_use();

pub(crate) const MASS_SUGGESTION_SPEC: PerformanceSpec = PerformanceSpec::base(
    18,
    21.0,
    "Bard level and Perform ranks do not qualify for this suggestion ability",
    SUGGESTION_DEAF_POLICY,
)
.patient()
.attention_upfront()
.no_daily_use();

pub(crate) const INSPIRE_GREATNESS_SPEC: PerformanceSpec = PerformanceSpec::for_kind(
    BardicPerformanceKind::InspireGreatness,
    12.0,
    "Inspire Greatness requires Bard 9 and twelve Perform ranks",
    DEAF_PERCENTILE_DEFAULT,
)
.scaled_targets(9);

pub(crate) const SONG_OF_FREEDOM_SPEC: PerformanceSpec = PerformanceSpec::base(
    12,
    15.0,
    "Song of Freedom requires Bard 12 and fifteen Perform ranks",
    DEAF_PERCENTILE_DEFAULT,
)
.patient();

pub(crate) const INSPIRE_HEROICS_SPEC: PerformanceSpec = PerformanceSpec::for_kind(
    BardicPerformanceKind::InspireHeroics,
    18.0,
    "Inspire Heroics requires Bard 15 and eighteen Perform ranks",
    DEAF_PERCENTILE_DEFAULT,
)
.scaled_targets(15);

/// Verified precondition snapshot produced by [`BardPerformanceEngine::start_performance_checked`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct StartedPerformance {
    pub level: u32,
    pub spent: u32,
    pub now: u64,
    pub linger_seconds: u64,
    pub deafness_spoiled: bool,
}

/// Listener eligibility filter shared across hearing-based performances.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ListenerFilter {
    pub require_conscious: bool,
    pub require_ally: bool,
    pub max_distance_feet: Option<u32>,
    pub unknown_err: &'static str,
    pub ineligible_err: &'static str,
}

/// Precomputed scene snapshot shared across a full performance refresh sweep.
#[derive(Debug, Clone)]
pub(crate) struct RefreshContext {
    pub now: u64,
    pub performer_incapacitated: bool,
    pub unable_to_hear: BTreeSet<String>,
}

impl RefreshContext {
    pub(crate) fn capture(state: &ClassPlay) -> Self {
        let unable_to_hear = state
            .scene
            .actors
            .keys()
            .filter(|id| {
                crate::combat::deafened(state, id)
                    || crate::monk_actions::require_same_plane(state, "self", id).is_err()
            })
            .cloned()
            .collect();
        Self {
            now: state.scene.encounter.seconds,
            performer_incapacitated: crate::bard::performer_incapacitated(state),
            unable_to_hear,
        }
    }
}

/// Uniform interface over lingering listener entries (`Option<u64>` and [`HeroicsListener`]).
pub(crate) trait LingerEntry {
    fn expires(&self) -> Option<u64>;
    fn set_expires(&mut self, value: Option<u64>);
    fn ready_at(&self) -> u64 {
        0
    }
}

impl LingerEntry for Option<u64> {
    fn expires(&self) -> Option<u64> {
        *self
    }
    fn set_expires(&mut self, value: Option<u64>) {
        *self = value;
    }
}

impl LingerEntry for HeroicsListener {
    fn expires(&self) -> Option<u64> {
        self.expires
    }
    fn set_expires(&mut self, value: Option<u64>) {
        self.expires = value;
    }
    fn ready_at(&self) -> u64 {
        self.ready_at
    }
}

/// Hearing-membership transition applied by [`update_hearing_checked`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum HearingTransition {
    StartOrResume,
    Stop,
}

/// Shared coordinator for Bardic Music start, stop, hearing, and maintenance lifecycles.
pub(crate) struct BardPerformanceEngine<'a> {
    engine: &'a Engine,
}

impl<'a> BardPerformanceEngine<'a> {
    pub(crate) fn new(engine: &'a Engine) -> Self {
        Self { engine }
    }

    pub(crate) fn require_qualification_checked(
        &self,
        d: &CharacterDraft,
        spec: &PerformanceSpec,
        selected_skill: Option<&str>,
    ) -> EngineResult<u32> {
        let level = self.engine.bardic_music_progression_level(d);
        if level < spec.min_bard_level
            || !self.engine.bard_perform_qualification_checked(
                d,
                selected_skill,
                spec.min_perform_ranks,
            )?
        {
            return Err(EngineError::rule_failure(spec.qualification_err));
        }
        Ok(level)
    }

    pub(crate) fn check_daily_music_use_checked(
        &self,
        d: &CharacterDraft,
        spec: &PerformanceSpec,
    ) -> EngineResult<u32> {
        let spent = d
            .class_play
            .scene
            .resources
            .daily
            .get("bardic_music")
            .copied()
            .unwrap_or(0);
        if spent >= self.engine.bardic_music_daily_limit(d) {
            return Err(EngineError::rule_failure(spec.no_uses_err));
        }
        Ok(spent)
    }

    pub(crate) fn start_performance_checked(
        &self,
        d: &CharacterDraft,
        spec: &PerformanceSpec,
        selected_skill: Option<&str>,
        performer_req: Option<PerformerRequirement>,
        deaf_roll: Option<u32>,
    ) -> EngineResult<StartedPerformance> {
        require_action_gates_checked(
            d,
            spec.requires_patient_attention,
            spec.requires_attention_upfront,
        )?;
        let level = self.require_qualification_checked(d, spec, selected_skill)?;
        if spec.consumes_daily_use {
            require_no_active_performance_checked(d, spec)?;
        }
        if let Some(req) = performer_req {
            require_performer_eligible_checked(&d.class_play, req)?;
        }
        let spent = if spec.consumes_daily_use {
            self.check_daily_music_use_checked(d, spec)?
        } else {
            0
        };
        let deafness_spoiled =
            check_deafness_activation_checked(&d.class_play, spec.deafness, deaf_roll)?;
        Ok(StartedPerformance {
            level,
            spent,
            now: d.class_play.scene.encounter.seconds,
            linger_seconds: self.engine.bardic_music_linger_seconds(d),
            deafness_spoiled,
        })
    }

    /// Synchronize active and lingering `ClassPlay` bard performances onto `ledger`'s
    /// `"bardic_performance"` sustained clocks and daily resource pool.
    pub(crate) fn sync_class_play_to_ledger(
        &self,
        d: &CharacterDraft,
        ledger: &mut EncounterLedger,
    ) -> EngineResult<Vec<BardicPerformanceStatus>> {
        let actor = ActorId::new("self");
        let profile = self.engine.bardic_performance_profile(d)?;
        let now_sec = d.class_play.scene.encounter.seconds;
        let now_round = round_for_seconds(now_sec);
        if now_sec > ledger.clock.elapsed_seconds {
            ledger.clock.elapsed_seconds = now_sec;
            ledger.clock.round = ledger.clock.round.max(now_round);
        }

        let max_charges = profile.max_daily_charges();
        if max_charges > 0 {
            let pool_id = profile.pool_id();
            ledger.register_pool(
                actor.clone(),
                pool_id.clone(),
                max_charges,
                PoolResetCadence::Daily,
            );
            if profile.edition == BardicPerformanceEdition::Dnd35UsesPerDay {
                let spent = d
                    .class_play
                    .scene
                    .resources
                    .daily
                    .get("bardic_music")
                    .copied()
                    .unwrap_or(0)
                    .min(max_charges);
                if let Some(pool) = ledger.pools.get_mut(&PoolKey::new(actor.clone(), pool_id)) {
                    pool.spent = spent;
                }
            }
        }

        clear_performance_clocks_in_group(ledger, &actor);
        project_class_play_clocks(&d.class_play, ledger, &actor, now_sec);

        Ok(active_or_lingering_performances(ledger, &actor, &profile))
    }
}

pub(crate) use crate::primitives::ledger_error_to_engine_error as map_ledger_error;

/// Execute a non-roll [`MechanismVm::start`] invocation and extract its completed [`VmOutcome`].
pub(crate) fn run_vm_complete(
    ledger: &EncounterLedger,
    request: VmInvokeRequest,
    context: &str,
) -> EngineResult<VmOutcome> {
    match MechanismVm::start(ledger, request)? {
        VmStep::Complete(done) => Ok(*done),
        VmStep::AwaitRoll { request, .. } => Err(EngineError::rule_failure(format!(
            "Unexpected roll pause '{}' while {context}",
            request.request_id
        ))),
    }
}

/// PF1 rounds/day capacity shared by Bardic Performance and Skald Raging Song:
/// `4 + CHA + 2 * (level - 1) + 6 * extra_feats` (clamped at 0).
pub(crate) fn pf1_performance_rounds_per_day(level: u32, cha_mod: i32, extra_feats: u32) -> u32 {
    if level == 0 {
        return 0;
    }
    let rounds = 4i64
        .saturating_add(i64::from(cha_mod))
        .saturating_add(i64::from(level.saturating_sub(1)).saturating_mul(2))
        .saturating_add(i64::from(extra_feats).saturating_mul(6));
    u32::try_from(rounds.max(0)).unwrap_or(u32::MAX)
}

/// PF1 performance initiation action economy (`Standard` L1-6, `Move` L7-12, `Swift` L13+).
pub(crate) const fn pf1_performance_start_action(level: u32) -> ActionEconomyCost {
    if level >= 13 {
        ActionEconomyCost::Swift
    } else if level >= 7 {
        ActionEconomyCost::Move
    } else {
        ActionEconomyCost::Standard
    }
}

/// PF1 Skald *Inspired Rage* morale STR/CON bonus (`+2` L1, `+4` L8, `+6` L16).
pub(crate) const fn inspired_rage_stat_bonus(level: u32) -> i32 {
    if level >= 16 {
        6
    } else if level >= 8 {
        4
    } else if level >= 1 {
        2
    } else {
        0
    }
}

/// Build the daily pool [`MechanismAtom`] shared by Bardic Performances and Skald Raging Songs.
pub(crate) fn build_performance_pool_atom(
    pool_id: PoolId,
    max_charges: u32,
    kind: PoolKind,
) -> MechanismAtom {
    MechanismAtom::Pool(PoolSpec {
        pool_id,
        max_charges,
        spend_cost: 1,
        cadence: PoolResetCadence::Daily,
        kind,
        clamp_to_remaining: false,
    })
}

/// Build the `"bardic_performance"` sustained-clock [`MechanismAtom`] (`ReplacePolicy::SkipLinger`).
pub(crate) fn build_performance_clock_atom(
    clock_id: &str,
    display_name: &str,
    upkeep_pool: Option<PoolId>,
    upkeep_cost_per_round: u32,
    linger_rounds: u32,
) -> MechanismAtom {
    MechanismAtom::Clock(ClockSpec {
        clock_id: clock_id.to_string(),
        display_name: display_name.to_string(),
        max_duration_rounds: None,
        upkeep_pool,
        upkeep_cost_per_round,
        linger_rounds,
        concurrency: Some(ConcurrencySlot::new(
            BARDIC_PERFORMANCE_GROUP,
            1,
            ReplacePolicy::SkipLinger,
        )),
        on_cease_conditions: Vec::new(),
    })
}

/// Result of starting a performance clock inside `EncounterLedger` via [`MechanismVm`].
pub(crate) struct PerformanceClockStart {
    pub ledger: EncounterLedger,
    pub evicted_clocks: Vec<String>,
    pub cancelled_lingers: Vec<String>,
    pub triggered_riders: Vec<String>,
    pub pool_spent: u32,
}

/// Start a performance clock via [`MechanismVm::start`], cancelling any lingering song in
/// `"bardic_performance"` and deactivating any displaced projected performance auras.
pub(crate) fn start_performance_clock_in_ledger(
    ledger: &EncounterLedger,
    request: VmInvokeRequest,
    clock_id: &str,
    context: &str,
) -> EngineResult<PerformanceClockStart> {
    let actor = request.actor.clone();
    let mut outcome = run_vm_complete(ledger, request, context)?;

    let target_group = ConcurrencyGroupId::new(BARDIC_PERFORMANCE_GROUP);
    let mut cancelled_lingers = Vec::new();
    for (key, state) in &mut outcome.ledger.sustained_clocks {
        if key.actor == actor
            && key.clock_id != clock_id
            && state
                .concurrency
                .as_ref()
                .is_some_and(|slot| slot.group == target_group)
            && state.lingering_until_round.is_some()
        {
            state.lingering_until_round = None;
            cancelled_lingers.push(key.clock_id.clone());
        }
    }

    for displaced in outcome
        .evicted_occupants
        .iter()
        .filter_map(|id| id.strip_prefix("clock:"))
        .chain(cancelled_lingers.iter().map(String::as_str))
    {
        deactivate_performance_aura(&mut outcome.ledger, &actor, displaced);
    }

    let pool_spent = outcome
        .events
        .iter()
        .find_map(|ev| match ev {
            VmEvent::PoolSpent { amount, .. } => Some(*amount),
            _ => None,
        })
        .unwrap_or(0);

    Ok(PerformanceClockStart {
        ledger: outcome.ledger,
        evicted_clocks: outcome.evicted_occupants,
        cancelled_lingers,
        triggered_riders: outcome.triggered_riders,
        pool_spent,
    })
}

/// Cease an active performance clock normally, triggering linger or deactivating its aura.
pub(crate) fn cease_performance_clock_in_ledger(
    ledger: &mut EncounterLedger,
    actor: &ActorId,
    clock_id: &str,
) -> EngineResult<Option<u64>> {
    ledger
        .cease_clock(actor, clock_id)
        .map_err(map_ledger_error)?;
    let key = ClockInstanceKey::new(actor.clone(), clock_id);
    let lingering_until_round = ledger
        .sustained_clocks
        .get(&key)
        .and_then(|state| state.lingering_until_round);
    if lingering_until_round.is_none() {
        deactivate_performance_aura(ledger, actor, clock_id);
    }
    Ok(lingering_until_round)
}

/// Deactivate any `EncounterLedger.active_auras` entry owned by `(actor, clock_id)`.
pub(crate) fn deactivate_performance_aura(
    ledger: &mut EncounterLedger,
    actor: &ActorId,
    clock_id: &str,
) {
    let suffix = format!(":{clock_id}");
    for aura in ledger.active_auras.values_mut() {
        if &aura.projector == actor
            && (aura.source_key.as_str().ends_with(&suffix)
                || aura.mechanism_id.as_str().ends_with(&suffix))
        {
            aura.active = false;
        }
    }
}

/// Return `Some(until_round)` when `state` is actively lingering past `now_round`.
pub(crate) fn clock_lingering_until(state: &SustainedClockState, now_round: u64) -> Option<u64> {
    state
        .lingering_until_round
        .filter(|&until| until > now_round)
}

/// True if `(actor, clock_id)` is currently active or lingering at `ledger.clock.round`.
pub(crate) fn is_performance_clock_live(
    ledger: &EncounterLedger,
    actor: &ActorId,
    clock_id: &str,
) -> bool {
    let key = ClockInstanceKey::new(actor.clone(), clock_id);
    ledger.sustained_clocks.get(&key).is_some_and(|state| {
        state.active || clock_lingering_until(state, ledger.clock.round).is_some()
    })
}

/// True if `actor` currently occupies the `"bardic_performance"` concurrency group in `ledger`.
pub(crate) fn has_active_performance_in_ledger(ledger: &EncounterLedger, actor: &ActorId) -> bool {
    let group = ConcurrencyGroupId::new(BARDIC_PERFORMANCE_GROUP);
    ledger.group_occupancy(actor, &group) > 0
}

pub(crate) fn round_for_seconds(seconds: u64) -> u64 {
    1u64.saturating_add(seconds / SECONDS_PER_ROUND)
}

fn linger_rounds_from_seconds(seconds: u64) -> u32 {
    u32::try_from(seconds / SECONDS_PER_ROUND).unwrap_or(u32::MAX)
}

fn clear_performance_clocks_in_group(ledger: &mut EncounterLedger, actor: &ActorId) {
    let group = ConcurrencyGroupId::new(BARDIC_PERFORMANCE_GROUP);
    ledger.sustained_clocks.retain(|key, state| {
        &key.actor != actor
            || state
                .concurrency
                .as_ref()
                .is_none_or(|slot| slot.group != group)
    });
}

struct SyncedClockEntry {
    kind: BardicPerformanceKind,
    active: bool,
    linger_rounds: u32,
    lingering_until_round: Option<u64>,
    expires_round: Option<u64>,
}

fn upsert_synced_performance_clock(
    ledger: &mut EncounterLedger,
    actor: &ActorId,
    entry: SyncedClockEntry,
) {
    let clock_round = ledger.clock.round;
    let key = ClockInstanceKey::new(actor.clone(), entry.kind.clock_id());
    ledger.sustained_clocks.insert(
        key,
        SustainedClockState {
            mechanism_id: MechanismId::new(entry.kind.mechanism_id()),
            display_name: entry.kind.display_name().to_string(),
            concurrency: Some(ConcurrencySlot::new(
                BARDIC_PERFORMANCE_GROUP,
                1,
                ReplacePolicy::SkipLinger,
            )),
            started_round: clock_round,
            expires_round: entry.expires_round,
            linger_rounds: entry.linger_rounds,
            lingering_until_round: entry.lingering_until_round,
            active: entry.active,
            on_cease_conditions: Vec::new(),
        },
    );
}

fn max_listener_lingering_round<E: LingerEntry>(
    listeners: &BTreeMap<String, E>,
    now_sec: u64,
    clock_round: u64,
) -> Option<u64> {
    listeners
        .values()
        .filter_map(LingerEntry::expires)
        .filter(|&until| until > now_sec)
        .map(|until| {
            let remaining_rounds = until.saturating_sub(now_sec).div_ceil(SECONDS_PER_ROUND);
            clock_round.saturating_add(remaining_rounds)
        })
        .max()
}

fn project_lingering_group<'a, P, E, I, F>(
    ledger: &mut EncounterLedger,
    actor: &ActorId,
    kind: BardicPerformanceKind,
    now_sec: u64,
    items: I,
    parts: F,
) where
    P: 'a,
    E: LingerEntry + 'a,
    I: IntoIterator<Item = &'a P>,
    F: Fn(&'a P) -> (bool, u64, &'a BTreeMap<String, E>),
{
    let clock_round = ledger.clock.round;
    let mut any_active = false;
    let mut linger_rounds = 0u32;
    let mut max_linger_until: Option<u64> = None;
    for item in items {
        let (performing, linger_secs, listeners) = parts(item);
        any_active |= performing;
        linger_rounds = linger_rounds_from_seconds(linger_secs);
        if let Some(until) = max_listener_lingering_round(listeners, now_sec, clock_round) {
            max_linger_until = Some(max_linger_until.map_or(until, |prev| prev.max(until)));
        }
    }
    if any_active || max_linger_until.is_some() {
        upsert_synced_performance_clock(
            ledger,
            actor,
            SyncedClockEntry {
                kind,
                active: any_active,
                linger_rounds,
                lingering_until_round: if any_active { None } else { max_linger_until },
                expires_round: None,
            },
        );
    }
}

fn project_class_play_clocks(
    state: &ClassPlay,
    ledger: &mut EncounterLedger,
    actor: &ActorId,
    now_sec: u64,
) {
    project_lingering_group(
        ledger,
        actor,
        BardicPerformanceKind::InspireCourage,
        now_sec,
        state
            .bard
            .courage
            .iter()
            .chain(state.bard.lingering_courage.iter()),
        |p| (p.performing, p.linger_seconds, &p.listeners),
    );
    project_lingering_group(
        ledger,
        actor,
        BardicPerformanceKind::InspireGreatness,
        now_sec,
        state.bard.greatness.iter(),
        |p| (p.performing, p.linger_seconds, &p.listeners),
    );
    project_lingering_group(
        ledger,
        actor,
        BardicPerformanceKind::InspireHeroics,
        now_sec,
        state.bard.heroics.iter(),
        |p| (p.performing, p.linger_seconds, &p.listeners),
    );

    let timed_windows = [
        (
            BardicPerformanceKind::InspireCompetence,
            state
                .bard
                .competence
                .as_ref()
                .map(|p| (p.concentration_until, p.maximum_until)),
        ),
        (
            BardicPerformanceKind::Countersong,
            state
                .bard
                .countersong
                .as_ref()
                .map(|p| (p.round_until, p.maximum_until)),
        ),
        (
            BardicPerformanceKind::Fascinate,
            state
                .bard
                .fascinate
                .as_ref()
                .map(|p| (p.concentration_until, p.maximum_until)),
        ),
    ];
    for (kind, window) in timed_windows {
        if let Some((boundary_until, maximum_until)) = window {
            if boundary_until >= now_sec && maximum_until > now_sec {
                upsert_synced_performance_clock(
                    ledger,
                    actor,
                    SyncedClockEntry {
                        kind,
                        active: true,
                        linger_rounds: 0,
                        lingering_until_round: None,
                        expires_round: Some(round_for_seconds(maximum_until)),
                    },
                );
            }
        }
    }
}

pub(crate) fn find_spell<'a>(engine: &'a Engine, spell: &str) -> Option<&'a SpellDefinition> {
    engine
        .pack()
        .spells
        .values()
        .find(|s| s.name.eq_ignore_ascii_case(spell) || s.id.eq_ignore_ascii_case(spell))
}

pub(crate) fn find_skill<'a>(engine: &'a Engine, skill: &str) -> Option<&'a SkillDefinition> {
    engine
        .pack()
        .skills
        .values()
        .find(|s| s.name.eq_ignore_ascii_case(skill) || s.id.eq_ignore_ascii_case(skill))
}

pub(crate) fn has_active_casting_effect(state: &ClassPlay, casting: &str, target: &str) -> bool {
    let now = state.scene.encounter.seconds;
    state
        .combat
        .combat_state
        .effects
        .values()
        .any(|e| e.casting == casting && e.target == target && e.expires > now)
}

pub(crate) fn suggestion_original_cl(
    state: &ClassPlay,
    key: &str,
    effect: &BardSuggestion,
) -> Option<u32> {
    state
        .bard
        .bard_suggestion_sources
        .get(key)
        .map(|source| source.caster_level)
        .or_else(|| effect.resistance.as_ref().map(|source| source.caster_level))
}

pub(crate) fn finish_checked(
    state: ClassPlay,
    success: bool,
    facts: Vec<String>,
) -> EngineResult<PlayResult> {
    crate::feature_resolution::finish(state, success, facts).into_engine()
}

pub(crate) fn checked_time_add(base: u64, delta: u64, context: &'static str) -> EngineResult<u64> {
    base.checked_add(delta).ok_overflow(context)
}

pub(crate) fn require_same_plane_checked(
    state: &ClassPlay,
    actor_a: &str,
    actor_b: &str,
) -> EngineResult<()> {
    crate::monk_actions::require_same_plane(state, actor_a, actor_b).into_engine()
}

pub(crate) fn require_actor<'a>(
    state: &'a ClassPlay,
    id: &str,
    err: &'static str,
) -> EngineResult<&'a SceneActor> {
    state.scene.actors.get(id).ok_evidence(err)
}

pub(crate) fn require_action_gates_checked(
    d: &CharacterDraft,
    requires_patient_attention: bool,
    requires_attention_upfront: bool,
) -> EngineResult<()> {
    if requires_patient_attention {
        crate::combat::require_patient_attention(d).into_engine()?;
    }
    crate::monk_actions::require_action_available(d).into_engine()?;
    if requires_attention_upfront {
        crate::combat::require_attention(d).into_engine()?;
    }
    Ok(())
}

pub(crate) fn require_no_active_performance_checked(
    d: &CharacterDraft,
    spec: &PerformanceSpec,
) -> EngineResult<()> {
    if crate::bard::music_performing(d) {
        return Err(EngineError::rule_failure(spec.active_conflict_err));
    }
    Ok(())
}

pub(crate) fn require_performer_eligible_checked(
    state: &ClassPlay,
    req: PerformerRequirement,
) -> EngineResult<&SceneActor> {
    let (missing_err, incapacitated_err) = match req {
        PerformerRequirement::Conscious {
            missing_err,
            incapacitated_err,
        }
        | PerformerRequirement::CapablePhysical {
            missing_err,
            incapacitated_err,
        }
        | PerformerRequirement::ConsciousSighted {
            missing_err,
            incapacitated_err,
        } => (missing_err, incapacitated_err),
    };
    let bard = require_actor(state, "self", missing_err)?;
    let blocked = match req {
        PerformerRequirement::Conscious { .. } => bard.dead || bard.unconscious,
        PerformerRequirement::CapablePhysical { .. } => crate::bard::performer_incapacitated(state),
        PerformerRequirement::ConsciousSighted { .. } => {
            bard.dead || bard.unconscious || crate::combat::blinded(state, "self")
        }
    };
    if blocked {
        return Err(EngineError::rule_failure(incapacitated_err));
    }
    Ok(bard)
}

pub(crate) fn check_target_limit_checked(
    spec: &PerformanceSpec,
    bard_level: u32,
    count: usize,
    err: &'static str,
) -> EngineResult<()> {
    let limit = spec.max_targets(bard_level).unwrap_or(u32::MAX);
    if count == 0 || count as u32 > limit {
        return Err(EngineError::invalid_input(err));
    }
    Ok(())
}

pub(crate) fn check_deafness_activation_checked(
    state: &ClassPlay,
    policy: DeafnessPolicy,
    deaf_roll: Option<u32>,
) -> EngineResult<bool> {
    if crate::combat::deafened(state, "self") {
        let missing_err = match policy {
            DeafnessPolicy::Permissive { missing_roll_err }
            | DeafnessPolicy::Strict {
                missing_roll_err, ..
            } => missing_roll_err,
        };
        let die = deaf_roll
            .filter(|n| (1..=100).contains(n))
            .ok_input(missing_err)?;
        Ok(die <= 20)
    } else if let DeafnessPolicy::Strict {
        unexpected_roll_err,
        ..
    } = policy
    {
        if deaf_roll.is_some() {
            return Err(EngineError::invalid_input(unexpected_roll_err));
        }
        Ok(false)
    } else {
        Ok(false)
    }
}

pub(crate) fn require_injuries_resolved_checked(state: &ClassPlay) -> EngineResult<()> {
    if is_concentrating(state) && !state.bard.performance_injuries.is_empty() {
        return Err(EngineError::rule_failure(
            "Resolve pending performance injury Concentration checks first",
        ));
    }
    Ok(())
}

pub(crate) fn spend_music_start_checked(
    d: &CharacterDraft,
    state: &mut ClassPlay,
) -> EngineResult<()> {
    require_injuries_resolved_checked(&d.class_play)?;
    crate::monk_actions::require_action_available(d).into_engine()?;
    crate::combat::require_attention(d).into_engine()?;
    crate::native_charge::require_ordinary_action(d).into_engine()?;
    crate::reactive_actions::spend_music_standard_action(state).into_engine()
}

pub(crate) fn consume_daily_music_use(state: &mut ClassPlay, spent: u32) {
    state
        .scene
        .resources
        .daily
        .insert("bardic_music".into(), spent + 1);
}

pub(crate) fn commit_music_start_checked(
    d: &CharacterDraft,
    state: &mut ClassPlay,
    started: &StartedPerformance,
    consume_daily: bool,
) -> EngineResult<()> {
    spend_music_start_checked(d, state)?;
    if consume_daily {
        consume_daily_music_use(state, started.spent);
    }
    Ok(())
}

pub(crate) fn validate_hearing_listener_checked<'a>(
    state: &'a ClassPlay,
    bard: Option<&SceneActor>,
    target: &str,
    filter: ListenerFilter,
) -> EngineResult<&'a SceneActor> {
    require_same_plane_checked(state, "self", target)?;
    let actor = state
        .scene
        .actors
        .get(target)
        .ok_input(filter.unknown_err)?;
    let out_of_range = match (bard, filter.max_distance_feet) {
        (Some(source), Some(max_feet)) => crate::targeting::distance(source, actor) > max_feet,
        _ => false,
    };
    if actor.dead
        || (filter.require_conscious && actor.unconscious)
        || (filter.require_ally && target != "self" && !actor.allied)
        || out_of_range
        || crate::combat::deafened(state, target)
    {
        return Err(EngineError::rule_failure(filter.ineligible_err));
    }
    Ok(actor)
}

pub(crate) fn compute_linger_deadline_checked(
    now: u64,
    ready_at: u64,
    linger_seconds: u64,
) -> EngineResult<u64> {
    if now < ready_at {
        Ok(now)
    } else {
        checked_time_add(now, linger_seconds, "Time overflow")
    }
}

pub(crate) fn compute_linger_deadline_saturating(
    now: u64,
    ready_at: u64,
    linger_seconds: u64,
) -> u64 {
    if now < ready_at {
        now
    } else {
        now.saturating_add(linger_seconds)
    }
}

pub(crate) fn stamp_linger_checked<E: LingerEntry>(
    entry: &mut E,
    now: u64,
    linger_seconds: u64,
) -> EngineResult<()> {
    if entry.expires().is_none() {
        entry.set_expires(Some(compute_linger_deadline_checked(
            now,
            entry.ready_at(),
            linger_seconds,
        )?));
    }
    Ok(())
}

pub(crate) fn stop_performance_checked<P, E, F>(
    performances: &mut [P],
    now: u64,
    empty_err: &'static str,
    mut parts: F,
) -> EngineResult<()>
where
    E: LingerEntry,
    F: FnMut(&mut P) -> (&mut bool, u64, &mut BTreeMap<String, E>),
{
    let mut stopped_any = false;
    for performance in performances.iter_mut() {
        let (performing, linger_seconds, listeners) = parts(performance);
        if *performing {
            stopped_any = true;
            *performing = false;
            for entry in listeners.values_mut() {
                stamp_linger_checked(entry, now, linger_seconds)?;
            }
        }
    }
    if !stopped_any {
        return Err(EngineError::rule_failure(empty_err));
    }
    Ok(())
}

pub(crate) fn stop_hearing_in_group_checked<P, E, F>(
    performances: &mut [P],
    target: &str,
    now: u64,
    missing_err: &'static str,
    mut parts: F,
) -> EngineResult<()>
where
    E: LingerEntry,
    F: FnMut(&mut P) -> (u64, &mut BTreeMap<String, E>),
{
    let mut found = false;
    for performance in performances.iter_mut() {
        let (linger_seconds, listeners) = parts(performance);
        if let Some(entry) = listeners.get_mut(target) {
            found = true;
            stamp_linger_checked(entry, now, linger_seconds)?;
        }
    }
    if !found {
        return Err(EngineError::rule_failure(missing_err));
    }
    Ok(())
}

pub(crate) fn update_hearing_checked(
    state: &ClassPlay,
    performing: bool,
    linger_seconds: u64,
    listeners: &mut BTreeMap<String, Option<u64>>,
    target: &str,
    transition: HearingTransition,
) -> EngineResult<()> {
    match transition {
        HearingTransition::StartOrResume => {
            require_same_plane_checked(state, "self", target)?;
            let actor = state
                .scene
                .actors
                .get(target)
                .ok_input("Unknown listener")?;
            if !performing
                || actor.dead
                || (target != "self" && !actor.allied)
                || crate::combat::deafened(state, target)
            {
                return Err(EngineError::rule_failure(
                    "This ally cannot currently hear the performance",
                ));
            }
            listeners.insert(target.into(), None);
        }
        HearingTransition::Stop => {
            let expiry = listeners
                .get_mut(target)
                .ok_rule("This creature was not listening")?;
            stamp_linger_checked(expiry, state.scene.encounter.seconds, linger_seconds)?;
        }
    }
    Ok(())
}

pub(crate) fn refresh_linger_window<E: LingerEntry>(
    ctx: &RefreshContext,
    performing: &mut bool,
    linger_seconds: u64,
    listeners: &mut BTreeMap<String, E>,
    retain_while_performing: bool,
) {
    if ctx.performer_incapacitated {
        *performing = false;
    }
    for (target, entry) in listeners.iter_mut() {
        if entry.expires().is_none() && (!*performing || ctx.unable_to_hear.contains(target)) {
            entry.set_expires(Some(compute_linger_deadline_saturating(
                ctx.now,
                entry.ready_at(),
                linger_seconds,
            )));
        }
    }
    if !retain_while_performing || !*performing {
        listeners.retain(|_, entry| entry.expires().is_none_or(|until| until > ctx.now));
    }
}

pub(crate) fn refresh_lingering_performances<P, E, F>(
    ctx: &RefreshContext,
    performances: &mut Vec<P>,
    retain_while_performing: bool,
    mut parts: F,
) where
    E: LingerEntry,
    F: FnMut(&mut P) -> (&mut bool, u64, &mut BTreeMap<String, E>),
{
    for performance in performances.iter_mut() {
        let (performing, linger_seconds, listeners) = parts(performance);
        refresh_linger_window(
            ctx,
            performing,
            linger_seconds,
            listeners,
            retain_while_performing,
        );
    }
    performances.retain_mut(|performance| {
        let (performing, _, listeners) = parts(performance);
        *performing || !listeners.is_empty()
    });
}

pub(crate) fn is_concentrating(state: &ClassPlay) -> bool {
    let now = state.scene.encounter.seconds;
    state
        .bard
        .song_of_freedom
        .as_ref()
        .is_some_and(|p| now <= p.concentration_until && now <= p.completes_at)
        || state
            .bard
            .fascinate
            .as_ref()
            .is_some_and(|p| now <= p.concentration_until && now < p.maximum_until)
        || state
            .bard
            .competence
            .as_ref()
            .is_some_and(|p| now <= p.concentration_until && now < p.maximum_until)
}

pub(crate) fn clear_concentrating_performances(state: &mut ClassPlay) {
    state.bard.song_of_freedom = None;
    state.bard.fascinate = None;
    state.bard.competence = None;
    state.bard.performance_injuries.clear();
}

pub(crate) fn check_pending_injury_dc(state: &ClassPlay, difficulty: u32) -> EngineResult<()> {
    if let Some(injury) = state.bard.performance_injuries.first() {
        let minimum = 10_i64.saturating_add(if injury.continuous {
            injury.damage / 2
        } else {
            injury.damage
        });
        if i64::from(difficulty) < minimum {
            return Err(EngineError::rule_failure(format!(
                "Pending injury requires DC at least {minimum}, plus any applicable equivalent spell level"
            )));
        }
    }
    Ok(())
}

pub(crate) fn advance_concentration_round_checked(
    now: u64,
    concentration_until: u64,
    max_until: u64,
    exact_boundary: bool,
    boundary_err: &'static str,
) -> EngineResult<u64> {
    let valid_boundary = if exact_boundary {
        now == concentration_until && now < max_until
    } else {
        now <= concentration_until && now < max_until
    };
    if !valid_boundary {
        return Err(EngineError::rule_failure(boundary_err));
    }
    Ok(checked_time_add(now, SECONDS_PER_ROUND, "Time overflow")?.min(max_until))
}

pub(crate) fn music_sla_caster_level_checked(
    d: &CharacterDraft,
    overflow_err: &'static str,
    negative_err: &'static str,
) -> EngineResult<(u32, u32)> {
    if d.class_play
        .scene
        .encounter
        .combat
        .get("self")
        .is_some_and(|profile| profile.hit_dice > d.total_level())
    {
        return Err(EngineError::needs_ruling(
            "Bard music SLA caster levels with additional racial or external Hit Dice require source-aware reconciliation",
        ));
    }
    bard_class_caster_level_checked(d, d.total_level(), overflow_err, negative_err)
}

pub(crate) fn bard_class_caster_level_checked(
    d: &CharacterDraft,
    base_level: u32,
    overflow_err: &'static str,
    negative_err: &'static str,
) -> EngineResult<(u32, u32)> {
    let baseline = base_level
        .saturating_sub(crate::necromancy::negative_levels(&d.class_play, "self").max(0) as u32);
    let signed = i32::try_from(baseline).map_err(|_| EngineError::overflow(overflow_err))?;
    let hampered =
        crate::spellthief::hampered_caster_level(&d.class_play, "self", signed).into_engine()?;
    let effective = u32::try_from(hampered).map_err(|_| EngineError::rule_failure(negative_err))?;
    Ok((baseline, effective))
}

#[cfg(test)]
mod tests {
    use super::*;
    use pcgen_core::{
        bard::{
            CompetencePerformance, CouragePerformance, GreatnessPerformance, HeroicsPerformance,
            PerformanceInjury,
        },
        class_play::{CombatFacts, EncounterCondition, EncounterPlane, TargetBody, TargetPath},
        domain::SkillDefinition,
        AdvancementFrame, CompiledRulePack,
    };

    fn actor(allied: bool, x: i32) -> SceneActor {
        SceneActor {
            body: TargetBody::Living,
            creature_type: "humanoid".into(),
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

    fn bard_engine_and_draft(level: u32, perform_ranks: f64) -> (Engine, CharacterDraft) {
        let mut pack = CompiledRulePack::default();
        let mut perform = SkillDefinition::new("perform_sing", "Perform (Sing)");
        perform.type_tags.push("Perform".into());
        pack.skills.insert("perform_sing".into(), perform);
        let engine = Engine::new(pack);

        let mut draft = CharacterDraft::default();
        for lvl in 1..=level {
            draft
                .advancement
                .push(AdvancementFrame::single(lvl, "Bard", lvl, 6, 0));
        }
        draft.skills.insert("perform_sing".into(), perform_ranks);
        draft
            .class_play
            .scene
            .actors
            .insert("self".into(), actor(true, 0));
        draft
            .class_play
            .scene
            .actors
            .insert("ally".into(), actor(true, 2));
        (engine, draft)
    }

    fn add_condition(state: &mut ClassPlay, target: &str, name: &str, remaining_seconds: u32) {
        state.scene.encounter.conditions.push(EncounterCondition {
            aura_radius_feet: None,
            source: "test".into(),
            target: target.into(),
            name: name.into(),
            remaining_seconds: Some(remaining_seconds),
        });
    }

    #[test]
    fn performance_specs_expose_expected_prerequisites_and_target_scaling() {
        assert_eq!(FASCINATE_SPEC.min_bard_level, 1);
        assert_eq!(FASCINATE_SPEC.min_perform_ranks, 3.0);
        assert_eq!(FASCINATE_SPEC.max_targets(1), Some(1));
        assert_eq!(FASCINATE_SPEC.max_targets(4), Some(2));
        assert_eq!(INSPIRE_GREATNESS_SPEC.max_targets(9), Some(1));
        assert_eq!(INSPIRE_GREATNESS_SPEC.max_targets(12), Some(2));
        assert_eq!(INSPIRE_HEROICS_SPEC.max_targets(15), Some(1));
        assert_eq!(INSPIRE_HEROICS_SPEC.max_targets(18), Some(2));
        assert_eq!(INSPIRE_COURAGE_SPEC.max_targets(10), None);
        for spec in [&SUGGESTION_SPEC, &MASS_SUGGESTION_SPEC] {
            assert!(!spec.consumes_daily_use);
        }
    }

    #[test]
    fn performer_eligibility_returns_missing_evidence_and_rule_failure() {
        let mut state = ClassPlay::default();
        let req = PerformerRequirement::CapablePhysical {
            missing_err: "Register self",
            incapacitated_err: "Incapacitated",
        };
        assert_eq!(
            require_performer_eligible_checked(&state, req),
            Err(EngineError::missing_evidence("Register self"))
        );

        state.scene.actors.insert("self".into(), actor(true, 0));
        assert!(require_performer_eligible_checked(&state, req).is_ok());

        add_condition(&mut state, "self", "stunned", 60);
        assert_eq!(
            require_performer_eligible_checked(&state, req),
            Err(EngineError::rule_failure("Incapacitated"))
        );

        state.scene.encounter.conditions.clear();
        add_condition(&mut state, "self", "blinded", 60);
        let sighted = PerformerRequirement::ConsciousSighted {
            missing_err: "Register self",
            incapacitated_err: "Must see",
        };
        assert_eq!(
            require_performer_eligible_checked(&state, sighted),
            Err(EngineError::rule_failure("Must see"))
        );
    }

    #[test]
    fn deafness_policy_handles_permissive_and_strict_modes() {
        let mut state = ClassPlay::default();
        assert_eq!(
            check_deafness_activation_checked(&state, INSPIRE_COURAGE_SPEC.deafness, Some(10)),
            Ok(false)
        );
        assert!(matches!(
            check_deafness_activation_checked(&state, INSPIRE_COMPETENCE_SPEC.deafness, Some(50)),
            Err(EngineError::InvalidInput(_))
        ));

        add_condition(&mut state, "self", "deafened", 60);
        assert!(matches!(
            check_deafness_activation_checked(&state, INSPIRE_COURAGE_SPEC.deafness, None),
            Err(EngineError::InvalidInput(_))
        ));
        assert!(matches!(
            check_deafness_activation_checked(&state, INSPIRE_COURAGE_SPEC.deafness, Some(101)),
            Err(EngineError::InvalidInput(_))
        ));
        assert_eq!(
            check_deafness_activation_checked(&state, INSPIRE_COURAGE_SPEC.deafness, Some(20)),
            Ok(true)
        );
        assert_eq!(
            check_deafness_activation_checked(&state, INSPIRE_COURAGE_SPEC.deafness, Some(21)),
            Ok(false)
        );
    }

    #[test]
    fn start_performance_checked_enforces_level_ranks_conflict_and_daily_limit() {
        let (engine, mut draft) = bard_engine_and_draft(1, 2.0);
        let perf = BardPerformanceEngine::new(&engine);
        assert!(matches!(
            perf.start_performance_checked(&draft, &INSPIRE_COURAGE_SPEC, None, None, None),
            Err(EngineError::RuleFailure(_))
        ));

        draft.skills.insert("perform_sing".into(), 3.0);
        let started =
            perf.start_performance_checked(&draft, &INSPIRE_COURAGE_SPEC, None, None, None);
        assert_eq!(
            started,
            Ok(StartedPerformance {
                level: 1,
                spent: 0,
                now: 0,
                linger_seconds: 30,
                deafness_spoiled: false,
            })
        );

        // Exhaust daily limit (Bard 1 has 1 use/day).
        draft
            .class_play
            .scene
            .resources
            .daily
            .insert("bardic_music".into(), 1);
        assert_eq!(
            perf.start_performance_checked(&draft, &INSPIRE_COURAGE_SPEC, None, None, None),
            Err(EngineError::rule_failure(
                "No bardic music uses remain today"
            ))
        );

        // Active conflict blocks starting another performance.
        draft
            .class_play
            .scene
            .resources
            .daily
            .insert("bardic_music".into(), 0);
        draft.class_play.bard.courage = Some(CouragePerformance {
            linger_seconds: 30,
            bonus: 1,
            performing: true,
            listeners: BTreeMap::new(),
        });
        assert_eq!(
            perf.start_performance_checked(&draft, &INSPIRE_COURAGE_SPEC, None, None, None),
            Err(EngineError::rule_failure(
                "Stop the current performance first"
            ))
        );
    }

    #[test]
    fn linger_stop_hearing_and_refresh_preserve_deadlines_and_warmup_semantics() {
        let mut heroics = vec![HeroicsPerformance {
            linger_seconds: 30,
            performing: true,
            listeners: BTreeMap::from([
                (
                    "early".into(),
                    HeroicsListener {
                        ready_at: 18,
                        expires: None,
                    },
                ),
                (
                    "established".into(),
                    HeroicsListener {
                        ready_at: 6,
                        expires: None,
                    },
                ),
            ]),
        }];

        // At t=12: "early" has not heard a full round -> expires immediately at 12;
        // "established" lingers until 12 + 30 = 42.
        assert_eq!(
            stop_hearing_in_group_checked(&mut heroics, "early", 12, "missing", |p| (
                p.linger_seconds,
                &mut p.listeners
            )),
            Ok(())
        );
        assert_eq!(heroics[0].listeners["early"].expires, Some(12));

        assert_eq!(
            stop_hearing_in_group_checked(&mut heroics, "established", 12, "missing", |p| (
                p.linger_seconds,
                &mut p.listeners
            )),
            Ok(())
        );
        assert_eq!(heroics[0].listeners["established"].expires, Some(42));

        // Repeated stop_hearing at t=24 must NEVER extend the 42s deadline.
        assert_eq!(
            stop_hearing_in_group_checked(&mut heroics, "established", 24, "missing", |p| (
                p.linger_seconds,
                &mut p.listeners
            )),
            Ok(())
        );
        assert_eq!(heroics[0].listeners["established"].expires, Some(42));

        // Unknown listener returns RuleFailure; overflow returns ArithmeticOverflow.
        assert_eq!(
            stop_hearing_in_group_checked(&mut heroics, "nobody", 12, "missing", |p| (
                p.linger_seconds,
                &mut p.listeners
            )),
            Err(EngineError::rule_failure("missing"))
        );
        assert!(matches!(
            compute_linger_deadline_checked(u64::MAX, 0, 30),
            Err(EngineError::ArithmeticOverflow(_))
        ));

        // Stopping an empty/stopped slice fails with RuleFailure.
        assert_eq!(
            stop_performance_checked(&mut heroics, 24, "none", |p| (
                &mut p.performing,
                p.linger_seconds,
                &mut p.listeners
            )),
            Ok(())
        );
        assert_eq!(
            stop_performance_checked(&mut heroics, 24, "none", |p| (
                &mut p.performing,
                p.linger_seconds,
                &mut p.listeners
            )),
            Err(EngineError::rule_failure("none"))
        );
    }

    #[test]
    fn update_hearing_and_refresh_sweep_handle_deafness_planes_and_incapacitation() {
        let mut state = ClassPlay::default();
        state.scene.encounter.seconds = 10;
        state.scene.actors.insert("self".into(), actor(true, 0));
        state.scene.actors.insert("ally".into(), actor(true, 1));
        state.scene.actors.insert("foe".into(), actor(false, 1));

        let mut listeners = BTreeMap::new();
        assert_eq!(
            update_hearing_checked(
                &state,
                true,
                30,
                &mut listeners,
                "ally",
                HearingTransition::StartOrResume
            ),
            Ok(())
        );
        assert_eq!(listeners.get("ally"), Some(&None));
        assert!(matches!(
            update_hearing_checked(
                &state,
                true,
                30,
                &mut listeners,
                "foe",
                HearingTransition::StartOrResume
            ),
            Err(EngineError::RuleFailure(_))
        ));
        assert_eq!(
            update_hearing_checked(
                &state,
                true,
                30,
                &mut listeners,
                "ally",
                HearingTransition::Stop
            ),
            Ok(())
        );
        assert_eq!(listeners.get("ally"), Some(&Some(40)));

        // Off-plane ally loses hearing on refresh sweep; performer incapacitation stops greatness.
        state
            .scene
            .actor_planes
            .insert("ally".into(), EncounterPlane::Ethereal);
        state.bard.greatness.push(GreatnessPerformance {
            linger_seconds: 30,
            performing: true,
            listeners: BTreeMap::from([("ally".into(), None), ("self".into(), None)]),
        });
        let ctx = RefreshContext::capture(&state);
        refresh_lingering_performances(&ctx, &mut state.bard.greatness, false, |p| {
            (&mut p.performing, p.linger_seconds, &mut p.listeners)
        });
        assert!(state.bard.greatness[0].performing);
        assert_eq!(
            state.bard.greatness[0].listeners.get("ally"),
            Some(&Some(40))
        );
        assert_eq!(state.bard.greatness[0].listeners.get("self"), Some(&None));

        add_condition(&mut state, "self", "paralyzed", 60);
        let ctx_incap = RefreshContext::capture(&state);
        refresh_lingering_performances(&ctx_incap, &mut state.bard.greatness, false, |p| {
            (&mut p.performing, p.linger_seconds, &mut p.listeners)
        });
        assert!(!state.bard.greatness[0].performing);
        assert_eq!(
            state.bard.greatness[0].listeners.get("self"),
            Some(&Some(40))
        );
    }

    #[test]
    fn concentration_boundaries_injury_dcs_and_sla_cl_return_typed_errors() {
        let mut state = ClassPlay::default();
        state.scene.encounter.seconds = 6;
        state.bard.competence = Some(CompetencePerformance {
            target: "ally".into(),
            skill: "Diplomacy".into(),
            maximum_until: 120,
            concentration_until: 6,
        });
        state.bard.performance_injuries.push(PerformanceInjury {
            damage: 14,
            continuous: true,
        });

        assert!(is_concentrating(&state));
        assert!(matches!(
            require_injuries_resolved_checked(&state),
            Err(EngineError::RuleFailure(_))
        ));
        assert!(matches!(
            check_pending_injury_dc(&state, 16),
            Err(EngineError::RuleFailure(_))
        ));
        assert_eq!(check_pending_injury_dc(&state, 17), Ok(()));

        assert_eq!(
            advance_concentration_round_checked(6, 6, 120, true, "boundary"),
            Ok(12)
        );
        assert_eq!(
            advance_concentration_round_checked(6, 6, 10, true, "boundary"),
            Ok(10)
        );
        assert_eq!(
            advance_concentration_round_checked(5, 6, 120, true, "boundary"),
            Err(EngineError::rule_failure("boundary"))
        );
        assert_eq!(
            advance_concentration_round_checked(5, 6, 120, false, "boundary"),
            Ok(11)
        );

        clear_concentrating_performances(&mut state);
        assert!(!is_concentrating(&state));
        assert!(state.bard.performance_injuries.is_empty());

        // External racial HD exceeding class levels triggers NeedsRuling for music SLAs.
        let (_, mut draft) = bard_engine_and_draft(6, 9.0);
        draft.class_play.scene.encounter.combat.insert(
            "self".into(),
            CombatFacts {
                fear_immune: false,
                touch_ac: 10,
                hit_dice: 8,
                intelligence: 10,
                sense_motive: 0,
                base_attack_bonus: 0,
            },
        );
        assert!(matches!(
            music_sla_caster_level_checked(&draft, "overflow", "negative"),
            Err(EngineError::NeedsRuling(_))
        ));
    }

    #[test]
    fn class_play_sync_and_cross_engine_concurrency_converge_onto_encounter_ledger() {
        let (engine, mut draft) = bard_engine_and_draft(10, 12.0);
        draft.class_play.scene.encounter.seconds = 12;
        draft
            .class_play
            .scene
            .resources
            .daily
            .insert("bardic_music".into(), 2);
        draft.class_play.bard.courage = Some(CouragePerformance {
            linger_seconds: 30,
            bonus: 2,
            performing: false,
            listeners: BTreeMap::from([("ally".into(), Some(36))]),
        });
        draft.class_play.bard.greatness.push(GreatnessPerformance {
            linger_seconds: 30,
            performing: true,
            listeners: BTreeMap::from([("ally".into(), None)]),
        });

        let (synced, statuses) = match engine.sync_bardic_performance_encounter_ledger(&draft) {
            Ok(v) => v,
            Err(err) => panic!("sync_bardic_performance_encounter_ledger failed: {err}"),
        };
        assert_eq!(synced.clock.round, 3);
        assert_eq!(statuses.len(), 2);
        assert!(statuses.iter().any(|s| {
            s.kind == BardicPerformanceKind::InspireCourage
                && !s.active
                && s.lingering_until_round == Some(7)
        }));
        assert!(statuses.iter().any(|s| {
            s.kind == BardicPerformanceKind::InspireGreatness
                && s.active
                && s.lingering_until_round.is_none()
        }));

        // Cross-engine concurrency: an active EncounterLedger performance blocks starting
        // a second overlapping ClassPlay song even when ClassPlay slots are cleared.
        draft.class_play.bard.courage = None;
        draft.class_play.bard.greatness.clear();
        draft.encounter_ledger = synced;
        assert!(crate::bard::music_performing(&draft));
        let err = BardPerformanceEngine::new(&engine).start_performance_checked(
            &draft,
            &INSPIRE_COURAGE_SPEC,
            None,
            None,
            None,
        );
        assert_eq!(
            err,
            Err(EngineError::rule_failure(
                "Stop the current performance first"
            ))
        );
    }
}
