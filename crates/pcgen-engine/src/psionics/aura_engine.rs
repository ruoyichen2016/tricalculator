//! Unified `EngineResult`-native mantle & psychic aura runtime core backed by
//! [`EncounterLedger`].
//!
//! Centralizes shared lifecycle mechanics across `psionics/`:
//! - [`MantleGate`]: dual-class (Ardent / Divine Mind) mantle source discovery,
//!   psionic focus & action expenditure, reserve capacity derivation,
//!   source-evidence bounds, and immutable history edit guards;
//! - [`AuraContext`] & [`AuraEligibilitySpec`]: Divine Mind aura capacity
//!   (`cap = 1 -> 2 -> 3`), radius, active-aura projections & recipient consent
//!   backed by [`EncounterLedger`] (`sustained_clocks`, `concurrency_caps`,
//!   `active_auras`, `aura_consents`, `pools`), target/actor geometry &
//!   condition eligibility, campaign-day tracking, attempt-ID uniqueness, and
//!   timed suppression transitions;
//! - [`QueuedTriggerLedger`]: shared queue / clear / cancel / consume state
//!   machine for one-shot reactions, keyed pending declarations, and
//!   single-unresolved activation logs;
//! - [`MantleAuraEngine`]: zero-overhead coordinator binding the primitives
//!   together with `EngineResult`-native play finalization and
//!   [`EncounterLedger`] synchronization.

use crate::{
    class_play::PlayResult,
    mechanism_vm::{
        evaluate_mechanism_card, InvocationParams, MechanismCard, MechanismEvalContext,
        MechanismVm, VmInvokeRequest, VmOutcome, VmStep,
    },
    CharacterDraft, CharacterSnapshot, Engine, EngineError, EngineResult,
};
use pcgen_core::{
    class_play::{ClassPlay, SceneActor, TargetBody, TargetPath},
    coords::AuraSourceKey,
    encounter_ledger::{
        ClockInstanceKey, EncounterLedger, LedgerError, PoolKey, StartClockRequest,
    },
    magic::{DivineMindAura, DivineMindAuraState},
    mechanisms::{
        ActionEconomyCost, ActorId, AuraConsent, AuraProjectionSpec, ChannelDelta, ClockSpec,
        ConcurrencyGroupId, ConcurrencySlot, MechanismAtom, MechanismId, MechanismSpec, ParamSpec,
        PoolId, PoolResetCadence, ReplacePolicy,
    },
    SkillDefinition, SpellDefinition,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Canonical concurrency group for Divine Mind Psychic Auras (`cap = 1 -> 2 -> 3`).
pub const DIVINE_MIND_AURA_GROUP: &str = "divine_mind_psychic_aura";
/// Canonical concurrency group for Psionic Mantle stance/focus slots.
pub const PSIONIC_MANTLE_GROUP: &str = "psionic_mantle_stance";
/// Clock ID tracking active psionic focus inside [`EncounterLedger`].
pub const PSIONIC_FOCUS_CLOCK_ID: &str = "psionic_focus";
/// Pool ID tracking shared psionic power points inside [`EncounterLedger`].
pub const PSIONIC_RESERVE_POOL: &str = "psionic_power_points";

const ALL_DIVINE_MIND_AURAS: &[DivineMindAura] = &[
    DivineMindAura::Attack,
    DivineMindAura::Defense,
    DivineMindAura::Perception,
    DivineMindAura::Conflict,
    DivineMindAura::Time,
    DivineMindAura::Good,
    DivineMindAura::Evil,
    DivineMindAura::Magic,
    DivineMindAura::Law,
    DivineMindAura::Chaos,
    DivineMindAura::Guardian,
    DivineMindAura::Knowledge,
    DivineMindAura::Deception,
    DivineMindAura::PainAndSuffering,
    DivineMindAura::PhysicalPower,
    DivineMindAura::Freedom,
    DivineMindAura::Life,
    DivineMindAura::MentalPower,
    DivineMindAura::Communication,
    DivineMindAura::Death,
    DivineMindAura::ThePlanes,
    DivineMindAura::Justice,
    DivineMindAura::Energy,
    DivineMindAura::Creation,
    DivineMindAura::NaturalWorld,
    DivineMindAura::Repose,
    DivineMindAura::Force,
    DivineMindAura::Elements,
    DivineMindAura::LightAndDarkness,
    DivineMindAura::CorruptionAndMadness,
    DivineMindAura::Destruction,
    DivineMindAura::Fate,
    DivineMindAura::Consumption,
];

/// Map a structured [`LedgerError`] into a typed [`EngineError`].
pub(crate) fn map_ledger_error(err: LedgerError) -> EngineError {
    match err {
        LedgerError::Overflow(msg) => EngineError::overflow(msg),
        LedgerError::InvalidEvictionTarget { .. } => EngineError::invalid_input(err.to_string()),
        LedgerError::InsufficientPool { .. }
        | LedgerError::ConcurrencyEvictionRequired { .. }
        | LedgerError::LockedOut { .. }
        | LedgerError::DailyChoiceLocked { .. }
        | LedgerError::ConsentOverrideDisallowed { .. }
        | LedgerError::MarkNotFound { .. }
        | LedgerError::MarkTargetCapExceeded { .. } => EngineError::rule_failure(err.to_string()),
    }
}

/// Run a non-rolling weighted-concurrency [`MechanismSpec`] through [`MechanismVm::start`].
pub(crate) fn invoke_concurrency_vm(
    ledger: &EncounterLedger,
    actor: &ActorId,
    spec: MechanismSpec,
    evict_ids: &[String],
    context: &str,
) -> EngineResult<VmOutcome> {
    let step = MechanismVm::start(
        ledger,
        VmInvokeRequest {
            actor: actor.clone(),
            spec,
            open_riders: Vec::new(),
            owned_features: BTreeSet::new(),
            flex_catalog: Vec::new(),
            params: InvocationParams {
                evict_ids: evict_ids.to_vec(),
                ..InvocationParams::default()
            },
        },
    )?;
    match step {
        VmStep::Complete(done) => Ok(*done),
        VmStep::AwaitRoll { request, .. } => Err(EngineError::rule_failure(format!(
            "Unexpected roll pause '{}' during {context}",
            request.request_id
        ))),
    }
}

/// Return all active clock IDs occupying `(actor, group)` inside `ledger`.
pub(crate) fn group_clock_ids(
    ledger: &EncounterLedger,
    actor: &ActorId,
    group: &str,
) -> Vec<String> {
    let group_id = ConcurrencyGroupId::new(group);
    ledger
        .group_occupants(actor, &group_id)
        .into_iter()
        .filter_map(|occ| occ.occupant_id.strip_prefix("clock:").map(str::to_string))
        .collect()
}

/// Ergonomic `Option` -> typed [`EngineResult`] combinators.
pub(crate) trait OptionExt<T> {
    fn or_missing(self, msg: &str) -> EngineResult<T>;
    fn or_rule(self, msg: &str) -> EngineResult<T>;
    fn or_input(self, msg: &str) -> EngineResult<T>;
    fn or_overflow(self, msg: &str) -> EngineResult<T>;
    fn or_data(self, msg: &str) -> EngineResult<T>;
    fn or_unimpl(self, msg: &str) -> EngineResult<T>;
}

impl<T> OptionExt<T> for Option<T> {
    fn or_missing(self, msg: &str) -> EngineResult<T> {
        self.ok_or_else(|| EngineError::missing_evidence(msg))
    }
    fn or_rule(self, msg: &str) -> EngineResult<T> {
        self.ok_or_else(|| EngineError::rule_failure(msg))
    }
    fn or_input(self, msg: &str) -> EngineResult<T> {
        self.ok_or_else(|| EngineError::invalid_input(msg))
    }
    fn or_overflow(self, msg: &str) -> EngineResult<T> {
        self.ok_or_else(|| EngineError::overflow(msg))
    }
    fn or_data(self, msg: &str) -> EngineResult<T> {
        self.ok_or_else(|| EngineError::rule_data(msg))
    }
    fn or_unimpl(self, msg: &str) -> EngineResult<T> {
        self.ok_or_else(|| EngineError::not_implemented(msg))
    }
}

/// Bridge for calling unmigrated `Result<T, String>` helpers inside `EngineResult` cores.
pub(crate) trait LegacyExt<T> {
    fn engine(self) -> EngineResult<T>;
}

impl<T> LegacyExt<T> for Result<T, String> {
    fn engine(self) -> EngineResult<T> {
        self.map_err(EngineError::from_legacy)
    }
}

impl<T> LegacyExt<T> for EngineResult<T> {
    fn engine(self) -> EngineResult<T> {
        self
    }
}

pub(crate) fn reject_rule(bad: bool, msg: &str) -> EngineResult<()> {
    if bad {
        return Err(EngineError::rule_failure(msg));
    }
    Ok(())
}

pub(crate) fn reject_input(bad: bool, msg: &str) -> EngineResult<()> {
    if bad {
        return Err(EngineError::invalid_input(msg));
    }
    Ok(())
}

pub(crate) fn reject_missing(bad: bool, msg: &str) -> EngineResult<()> {
    if bad {
        return Err(EngineError::missing_evidence(msg));
    }
    Ok(())
}

pub(crate) fn reject_ruling(bad: bool, msg: &str) -> EngineResult<()> {
    if bad {
        return Err(EngineError::needs_ruling(msg));
    }
    Ok(())
}

pub(crate) fn reject_unimpl(bad: bool, msg: &str) -> EngineResult<()> {
    if bad {
        return Err(EngineError::not_implemented(msg));
    }
    Ok(())
}

/// Native action cost spent alongside psionic focus or mantle activations.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ActionCost {
    FullRound,
    Standard,
    Move,
    Swift,
    Immediate,
}

/// Lifecycle transition for a timed effect that may be temporarily suppressed
/// without pausing its original expiration clock.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TimedSuppressionStep {
    Expired,
    Suppress,
    Restore,
    NoChange,
}

/// One qualified class-level grant of a psionic mantle (Ardent or Divine Mind).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct GrantedMantleSource {
    pub(crate) class_id: &'static str,
    pub(crate) class_level: u32,
    pub(crate) manifester_level: u32,
    pub(crate) acquisition_source: String,
}

/// Caller-supplied error wording for single/selected mantle class resolution.
#[derive(Debug, Clone, Copy)]
pub(crate) struct MantleSourceSelection<'a> {
    pub(crate) missing_msg: &'a str,
    pub(crate) ambiguous_msg: &'a str,
    pub(crate) invalid_choice_msg: &'a str,
}

/// Declarative eligibility rules for an actor inspected by an aura or mantle.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct AuraEligibilitySpec {
    pub(crate) allow_self: bool,
    pub(crate) require_allied: bool,
    pub(crate) require_conscious: bool,
    pub(crate) reject_dead: bool,
    pub(crate) reject_object: bool,
    pub(crate) require_same_plane: bool,
    pub(crate) max_distance_feet: Option<u32>,
    pub(crate) require_line_of_effect: bool,
    pub(crate) forbidden_conditions: &'static [&'static str],
}

/// Coordinator facade exposing [`MantleGate`], [`AuraContext`], and
/// `EngineResult`-native play transitions.
pub(crate) struct MantleAuraEngine;

impl MantleAuraEngine {
    pub(crate) fn gate(d: &CharacterDraft) -> MantleGate<'_> {
        MantleGate { draft: d }
    }

    pub(crate) fn aura_context(d: &CharacterDraft) -> AuraContext<'_> {
        AuraContext { draft: d }
    }

    pub(crate) fn finish(
        state: ClassPlay,
        success: bool,
        facts: Vec<String>,
    ) -> EngineResult<PlayResult> {
        crate::feature_resolution::finish(state, success, facts).engine()
    }

    pub(crate) fn draft_with_state(d: &CharacterDraft, state: &ClassPlay) -> CharacterDraft {
        let mut context = d.clone();
        context.class_play = state.clone();
        context
    }

    /// Clear a single-slot pending trigger in a cloned [`ClassPlay`] and finalize.
    pub(crate) fn clear_slot_play<T, F>(
        d: &CharacterDraft,
        slot_of: F,
        require_present_msg: Option<&str>,
        fact: &str,
    ) -> EngineResult<PlayResult>
    where
        F: FnOnce(&mut ClassPlay) -> &mut Option<T>,
    {
        let mut state = d.class_play.clone();
        QueuedTriggerLedger::clear_slot(slot_of(&mut state), require_present_msg)?;
        Self::finish(state, true, vec![fact.into()])
    }
}

/// Shared gating checks for mantles, psionic focus, actions, and edit history.
pub(crate) struct MantleGate<'a> {
    draft: &'a CharacterDraft,
}

impl<'a> MantleGate<'a> {
    pub(crate) fn require_source<'s>(
        source: &'s str,
        actual: bool,
        max_len: usize,
        msg: &str,
    ) -> EngineResult<&'s str> {
        let trimmed = source.trim();
        reject_missing(!actual || trimmed.is_empty() || source.len() > max_len, msg)?;
        Ok(trimmed)
    }

    pub(crate) fn require_bounded_text<'s>(
        text: &'s str,
        max_len: usize,
        msg: &str,
    ) -> EngineResult<&'s str> {
        let trimmed = text.trim();
        reject_input(trimmed.is_empty() || text.len() > max_len, msg)?;
        Ok(trimmed)
    }

    pub(crate) fn require_d20(die: u32, msg: &str) -> EngineResult<u32> {
        reject_input(!(1..=20).contains(&die), msg)?;
        Ok(die)
    }

    pub(crate) fn require_unchanged<T: PartialEq>(
        before: &T,
        after: &T,
        msg: &str,
    ) -> EngineResult<()> {
        reject_rule(before != after, msg)
    }

    pub(crate) fn require_all(checks: &[(bool, &str)]) -> EngineResult<()> {
        for &(ok, msg) in checks {
            reject_rule(!ok, msg)?;
        }
        Ok(())
    }

    pub(crate) fn bump_revision(d: &mut CharacterDraft, msg: &str) -> EngineResult<()> {
        d.class_play.revision = d.class_play.revision.checked_add(1).or_overflow(msg)?;
        Ok(())
    }

    pub(crate) fn evaluate_available(
        engine: &Engine,
        d: &CharacterDraft,
        unavailable_msg: Option<&str>,
    ) -> EngineResult<CharacterSnapshot> {
        let snapshot = engine.evaluate(d);
        if !snapshot.is_available() {
            return Err(match unavailable_msg {
                Some(msg) => EngineError::missing_evidence(msg),
                None => EngineError::rule_failure(snapshot.diagnostics.join("; ")),
            });
        }
        Ok(snapshot)
    }

    pub(crate) fn spend_action(state: &mut ClassPlay, cost: ActionCost) -> EngineResult<()> {
        match cost {
            ActionCost::FullRound => crate::reactive_actions::spend_full_round_action(state),
            ActionCost::Standard => crate::reactive_actions::spend_standard_action(state),
            ActionCost::Move => crate::reactive_actions::spend_move_action(state),
            ActionCost::Swift => crate::reactive_actions::spend_swift(state),
            ActionCost::Immediate => crate::reactive_actions::spend_immediate(state),
        }
        .engine()
    }

    /// Derive checked total shared psionic power-point capacity across supported classes.
    pub(crate) fn total_psionic_capacity(snapshot: &CharacterSnapshot) -> EngineResult<u32> {
        snapshot
            .power_points
            .values()
            .try_fold(0u32, |sum, value| sum.checked_add((*value).max(0) as u32))
            .or_overflow("Psionic capacity overflow")
    }

    pub(crate) fn spend_focus_and_action(
        state: &mut ClassPlay,
        cost: ActionCost,
    ) -> EngineResult<()> {
        Self::spend_action(state, cost)?;
        state.psionics.psionic_focus = None;
        Ok(())
    }

    pub(crate) fn require_focused_state(state: &ClassPlay, msg: &str) -> EngineResult<()> {
        reject_rule(!crate::psionic_focus::focused(state), msg)
    }

    pub(crate) fn require_focused(&self, msg: &str) -> EngineResult<()> {
        Self::require_focused_state(&self.draft.class_play, msg)
    }

    pub(crate) fn require_acquired(&self, mantle: &str, msg: &str) -> EngineResult<()> {
        reject_rule(!crate::mantle_access::acquired(self.draft, mantle), msg)
    }

    pub(crate) fn require_supernatural_self(&self) -> EngineResult<()> {
        crate::spellthief::require_supernatural_use(self.draft, "self").engine()
    }

    pub(crate) fn require_action_available(&self) -> EngineResult<()> {
        crate::monk_actions::require_action_available(self.draft).engine()
    }

    pub(crate) fn require_attention(&self) -> EngineResult<()> {
        crate::combat::require_attention(self.draft).engine()
    }

    pub(crate) fn require_own_turn(&self, msg: &str) -> EngineResult<u64> {
        self.draft
            .class_play
            .combat
            .tactics
            .reactive_actions
            .as_ref()
            .filter(|ledger| ledger.own_turn_open)
            .map(|ledger| ledger.turn)
            .or_rule(msg)
    }

    pub(crate) fn require_not_magic_suppressed(&self, msg: &str) -> EngineResult<()> {
        reject_rule(
            crate::dragon_adaptation::magic_suppressed(&self.draft.class_play, "self"),
            msg,
        )
    }

    fn granted_source(&self, mantle: &str, class_id: &'static str) -> Option<GrantedMantleSource> {
        let (class_level, manifester_level, acquisition_source) = match class_id {
            "Ardent" => {
                let record = crate::ardent::granted_mantle(self.draft, mantle)?;
                let level = self.draft.level_in_class("Ardent");
                (level, level, record.source.clone())
            }
            "Divine Mind" => {
                let record = crate::divine_mind::granted_mantle(self.draft, mantle)?;
                let level = self.draft.level_in_class("Divine Mind");
                (level, level.saturating_sub(4), record.source.clone())
            }
            _ => return None,
        };
        Some(GrantedMantleSource {
            class_id,
            class_level,
            manifester_level,
            acquisition_source,
        })
    }

    pub(crate) fn granted_sources(&self, mantle: &str) -> Vec<GrantedMantleSource> {
        ["Ardent", "Divine Mind"]
            .into_iter()
            .filter_map(|class_id| self.granted_source(mantle, class_id))
            .collect()
    }

    pub(crate) fn source_pairs(&self, mantle: &str) -> Vec<(String, String)> {
        self.granted_sources(mantle)
            .into_iter()
            .map(|src| (src.class_id.into(), src.acquisition_source))
            .collect()
    }

    /// Collect all distinct mantle names recorded across Ardent and Divine Mind slots.
    pub(crate) fn acquired_mantle_names(&self) -> Vec<String> {
        let mut mantles = BTreeSet::new();
        for rec in self.draft.ardent_mantles.values() {
            mantles.insert(rec.mantle.clone());
        }
        for rec in self.draft.divine_mind_mantles.values() {
            mantles.insert(rec.mantle.clone());
        }
        mantles.into_iter().collect()
    }

    /// Concurrency capacity for the `"psionic_mantle_stance"` group (`2` Ardent, `1` other, `0` none).
    pub(crate) fn mantle_stance_cap(&self, acquired_mantles: &[String]) -> u32 {
        if self.draft.level_in_class("Ardent") > 0 {
            2
        } else if !acquired_mantles.is_empty() {
            1
        } else {
            0
        }
    }

    pub(crate) fn select_source(
        &self,
        mantle: &str,
        choice: Option<&str>,
        errors: &MantleSourceSelection<'_>,
    ) -> EngineResult<GrantedMantleSource> {
        let mut sources = self.granted_sources(mantle);
        if let Some(selected) = choice {
            return sources
                .into_iter()
                .find(|src| src.class_id.eq_ignore_ascii_case(selected))
                .or_input(errors.invalid_choice_msg);
        }
        reject_rule(sources.is_empty(), errors.missing_msg)?;
        reject_ruling(sources.len() != 1, errors.ambiguous_msg)?;
        sources.pop().or_rule(errors.missing_msg)
    }

    pub(crate) fn select_required_class(
        &self,
        mantle: &str,
        class: &str,
        ardent_missing: &str,
        divine_mind_missing: &str,
        unknown_class: &str,
    ) -> EngineResult<GrantedMantleSource> {
        if class.eq_ignore_ascii_case("Ardent") {
            self.granted_source(mantle, "Ardent")
                .or_rule(ardent_missing)
        } else if class.eq_ignore_ascii_case("Divine Mind") {
            self.granted_source(mantle, "Divine Mind")
                .or_rule(divine_mind_missing)
        } else {
            Err(EngineError::invalid_input(unknown_class))
        }
    }
}

/// Shared psychic-aura context: capacity, radius, active-aura gating,
/// actor/geometry eligibility, campaign-day clock, and catalog lookups.
pub(crate) struct AuraContext<'a> {
    draft: &'a CharacterDraft,
}

impl<'a> AuraContext<'a> {
    pub(crate) fn divine_mind_level(&self) -> u32 {
        self.draft.level_in_class("Divine Mind")
    }

    pub(crate) fn capacity(&self) -> usize {
        Self::capacity_for_level(self.divine_mind_level())
    }

    pub(crate) fn capacity_for_level(level: u32) -> usize {
        if level >= 20 {
            3
        } else if level >= 10 {
            2
        } else {
            1
        }
    }

    /// `EncounterLedger` concurrency capacity for Divine Mind Psychic Auras (`0` when level 0).
    pub(crate) fn ledger_capacity_for_level(level: u32) -> u32 {
        if level == 0 {
            0
        } else {
            Self::capacity_for_level(level) as u32
        }
    }

    /// Basic psychic aura morale bonus (`+1` at L1, scaling by `+1` every 5 levels up to `+5`).
    pub(crate) fn basic_bonus_for_level(level: u32) -> i32 {
        if level == 0 {
            0
        } else {
            1 + (level.min(20) / 5) as i32
        }
    }

    /// Fastest action economy available to switch Divine Mind auras at `level`.
    pub(crate) fn switch_action_cost_for_level(level: u32) -> ActionEconomyCost {
        if level >= 18 {
            ActionEconomyCost::Swift
        } else if level >= 14 {
            ActionEconomyCost::Move
        } else {
            ActionEconomyCost::Standard
        }
    }

    /// Validate an explicit non-meditation aura-switch method against Divine Mind class level.
    pub(crate) fn switch_action_cost_for_method(level: u32, method: &str) -> Option<ActionCost> {
        match method {
            "standard" if level >= 8 => Some(ActionCost::Standard),
            "move" if level >= 14 => Some(ActionCost::Move),
            "swift" if level >= 18 => Some(ActionCost::Swift),
            _ => None,
        }
    }

    pub(crate) fn radius_feet(&self) -> u32 {
        Self::radius_for_level(self.divine_mind_level())
    }

    pub(crate) fn radius_for_level(level: u32) -> u32 {
        if level == 0 {
            0
        } else {
            (5 + 5 * ((level.min(20) - 1) / 2)).min(50)
        }
    }

    pub(crate) fn require_active_aura(
        &self,
        target: &str,
        aura: DivineMindAura,
        msg: &str,
    ) -> EngineResult<i32> {
        let bonus = crate::divine_mind::basic_aura_bonus(self.draft, target, aura);
        reject_rule(bonus == 0, msg)?;
        Ok(bonus)
    }

    pub(crate) fn active_state(&self, msg: &str) -> EngineResult<&'a DivineMindAuraState> {
        self.draft
            .class_play
            .psionics
            .divine_mind_auras
            .as_ref()
            .or_rule(msg)
    }

    pub(crate) fn validate_aura_selection(
        &self,
        engine: &Engine,
        auras: &[DivineMindAura],
        msg: &str,
    ) -> EngineResult<BTreeSet<DivineMindAura>> {
        let distinct: BTreeSet<DivineMindAura> = auras.iter().copied().collect();
        let cap = Self::ledger_capacity_for_level(self.divine_mind_level()) as usize;
        let bad = !crate::divine_mind::active(self.draft)
            || auras.is_empty()
            || auras.len() > cap
            || distinct.len() != auras.len()
            || auras.iter().any(|aura| {
                !pcgen_engine_core::play_queries::divine_mind::aura_known(self.draft, *aura)
            })
            || !engine.divine_mind_patron_diagnostics(self.draft).is_empty();
        reject_rule(bad, msg)?;
        self.stage_aura_selection_in_ledger(auras)
            .map_err(|_| EngineError::rule_failure(msg))?;
        Ok(distinct)
    }

    /// Validate and stage `auras` against [`EncounterLedger`]'s `"divine_mind_psychic_aura"`
    /// weighted concurrency group (`cap = 1 -> 2 -> 3`), returning the staged ledger.
    pub(crate) fn stage_aura_selection_in_ledger(
        &self,
        auras: &[DivineMindAura],
    ) -> EngineResult<EncounterLedger> {
        let level = self.divine_mind_level();
        let actor = ActorId::new("self");
        let mut ledger = self.draft.encounter_ledger.clone();
        cease_all_divine_mind_auras_in_ledger(&mut ledger, &actor)?;
        let action = Self::switch_action_cost_for_level(level);
        for &aura in auras {
            let outcome =
                activate_divine_mind_aura_in_ledger(&ledger, &actor, aura, level, action, &[])?;
            ledger = outcome.ledger;
        }
        Ok(ledger)
    }

    pub(crate) fn actor(&self, id: &str, missing_msg: &str) -> EngineResult<&'a SceneActor> {
        self.draft
            .class_play
            .scene
            .actors
            .get(id)
            .or_missing(missing_msg)
    }

    pub(crate) fn require_same_plane(&self, a: &str, b: &str) -> EngineResult<()> {
        crate::monk_actions::require_same_plane(&self.draft.class_play, a, b)
    }

    pub(crate) fn require_actor_eligible(
        &self,
        target: &str,
        spec: &AuraEligibilitySpec,
        missing_msg: &str,
        ineligible_msg: &str,
    ) -> EngineResult<&'a SceneActor> {
        let actor = self.actor(target, missing_msg)?;
        let ineligible = (!spec.allow_self && target == "self")
            || (spec.require_allied && target != "self" && !actor.allied)
            || (spec.reject_dead && actor.dead)
            || (spec.require_conscious && actor.unconscious)
            || (spec.reject_object && actor.body == TargetBody::Object)
            || (!spec.forbidden_conditions.is_empty()
                && Self::has_any_condition(
                    &self.draft.class_play,
                    target,
                    spec.forbidden_conditions,
                ))
            || (spec.require_same_plane && self.require_same_plane("self", target).is_err())
            || (spec.require_line_of_effect && !Self::has_line_of_effect(actor.path));
        reject_rule(ineligible, ineligible_msg)?;
        if let Some(max_dist) = spec.max_distance_feet {
            let origin = self.actor("self", missing_msg)?;
            reject_rule(
                crate::targeting::distance(origin, actor) > max_dist,
                ineligible_msg,
            )?;
        }
        Ok(actor)
    }

    pub(crate) fn has_line_of_effect(path: TargetPath) -> bool {
        matches!(path, TargetPath::Clear | TargetPath::Obscured)
    }

    pub(crate) fn has_any_condition(state: &ClassPlay, actor: &str, conditions: &[&str]) -> bool {
        conditions
            .iter()
            .any(|name| crate::combat::condition(state, actor, name))
    }

    pub(crate) fn is_incapacitated(state: &ClassPlay, actor: &str, conditions: &[&str]) -> bool {
        state
            .scene
            .actors
            .get(actor)
            .is_none_or(|entry| entry.dead || entry.unconscious)
            || Self::has_any_condition(state, actor, conditions)
    }

    pub(crate) fn current_campaign_day<'s>(
        state: &'s ClassPlay,
        missing_msg: &str,
        future_msg: &str,
    ) -> EngineResult<&'s str> {
        let day = state
            .psionics
            .fate_aura_days
            .last()
            .or_missing(missing_msg)?;
        reject_rule(day.seconds > state.scene.encounter.seconds, future_msg)?;
        Ok(day.id.as_str())
    }

    pub(crate) fn has_shared_attempt_collision(state: &ClassPlay, attempt: &str) -> bool {
        state.psionics.paid_power_attempts.contains_key(attempt)
            || state
                .psionics
                .corruption_aura_outcomes
                .contains_key(attempt)
            || state
                .combat
                .tactics
                .spelltheft_external_casts
                .contains_key(attempt)
            || state.combat.tactics.source_sla_attempts.contains(attempt)
    }

    pub(crate) fn checked_expiry(now: u64, duration_seconds: u64, msg: &str) -> EngineResult<u64> {
        now.checked_add(duration_seconds).or_overflow(msg)
    }

    pub(crate) fn evaluate_timed_suppression(
        expires: u64,
        now: u64,
        suppressed: bool,
        has_suppressed_state: bool,
    ) -> TimedSuppressionStep {
        if expires <= now {
            TimedSuppressionStep::Expired
        } else if suppressed && !has_suppressed_state {
            TimedSuppressionStep::Suppress
        } else if !suppressed && has_suppressed_state {
            TimedSuppressionStep::Restore
        } else {
            TimedSuppressionStep::NoChange
        }
    }

    pub(crate) fn find_spell<'e>(
        engine: &'e Engine,
        name: &str,
        missing_msg: &str,
    ) -> EngineResult<&'e SpellDefinition> {
        engine
            .pack()
            .spells
            .values()
            .find(|e| e.name.eq_ignore_ascii_case(name) || e.id.eq_ignore_ascii_case(name))
            .or_input(missing_msg)
    }

    pub(crate) fn find_skill<'e>(
        engine: &'e Engine,
        name: &str,
        missing_msg: &str,
    ) -> EngineResult<&'e SkillDefinition> {
        engine
            .pack()
            .skills
            .values()
            .find(|e| e.name.eq_ignore_ascii_case(name) || e.id.eq_ignore_ascii_case(name))
            .or_input(missing_msg)
    }

    pub(crate) fn is_knowledge_skill(skill: &SkillDefinition) -> bool {
        skill
            .type_tags
            .iter()
            .any(|tag| tag.eq_ignore_ascii_case("Knowledge"))
            || skill.name.to_ascii_lowercase().starts_with("knowledge (")
    }
}

/// Shared queue / clear / cancel / consume state machine unifying pending
/// reactions and declarations across `psionics/`.
pub(crate) struct QueuedTriggerLedger;

impl QueuedTriggerLedger {
    pub(crate) fn queue_slot<T>(
        slot: &mut Option<T>,
        entry: T,
        occupied_msg: &str,
    ) -> EngineResult<()> {
        reject_rule(slot.is_some(), occupied_msg)?;
        *slot = Some(entry);
        Ok(())
    }

    pub(crate) fn clear_slot<T>(
        slot: &mut Option<T>,
        require_present_msg: Option<&str>,
    ) -> EngineResult<Option<T>> {
        match (slot.take(), require_present_msg) {
            (Some(removed), _) => Ok(Some(removed)),
            (None, Some(msg)) => Err(EngineError::rule_failure(msg)),
            (None, None) => Ok(None),
        }
    }

    pub(crate) fn take_slot_matching<T, F>(
        slot: &mut Option<T>,
        predicate: F,
        mismatch_msg: &str,
    ) -> EngineResult<T>
    where
        F: FnOnce(&T) -> bool,
    {
        if slot.as_ref().is_some_and(predicate) {
            slot.take().or_rule(mismatch_msg)
        } else {
            Err(EngineError::rule_failure(mismatch_msg))
        }
    }

    pub(crate) fn queue_keyed<T>(
        map: &mut BTreeMap<String, T>,
        key: impl Into<String>,
        entry: T,
        occupied_msg: &str,
    ) -> EngineResult<()> {
        let key = key.into();
        reject_rule(map.contains_key(&key), occupied_msg)?;
        map.insert(key, entry);
        Ok(())
    }

    pub(crate) fn cancel_keyed<T>(
        map: &mut BTreeMap<String, T>,
        key: &str,
        missing_msg: &str,
    ) -> EngineResult<T> {
        map.remove(key).or_rule(missing_msg)
    }

    pub(crate) fn peek_keyed_matching<'m, T, F>(
        map: &'m BTreeMap<String, T>,
        key: &str,
        predicate: F,
    ) -> Option<&'m T>
    where
        F: FnOnce(&T) -> bool,
    {
        map.get(key).filter(|entry| predicate(entry))
    }

    pub(crate) fn queue_unresolved<T, F>(
        log: &mut Vec<T>,
        entry: T,
        is_unresolved: F,
        occupied_msg: &str,
    ) -> EngineResult<()>
    where
        F: FnMut(&T) -> bool,
    {
        reject_rule(log.iter().any(is_unresolved), occupied_msg)?;
        log.push(entry);
        Ok(())
    }

    pub(crate) fn find_unresolved_index<T, F>(log: &[T], is_unresolved: F) -> Option<usize>
    where
        F: FnMut(&T) -> bool,
    {
        log.iter().position(is_unresolved)
    }

    pub(crate) fn last_unresolved_mut<T, F>(log: &mut [T], is_unresolved: F) -> Option<&mut T>
    where
        F: FnOnce(&T) -> bool,
    {
        log.last_mut().filter(|entry| is_unresolved(entry))
    }
}

/// Stable slug for each [`DivineMindAura`] variant used in [`EncounterLedger`] IDs.
pub const fn divine_mind_aura_slug(aura: DivineMindAura) -> &'static str {
    match aura {
        DivineMindAura::Attack => "attack",
        DivineMindAura::Defense => "defense",
        DivineMindAura::Perception => "perception",
        DivineMindAura::Conflict => "conflict",
        DivineMindAura::Time => "time",
        DivineMindAura::Good => "good",
        DivineMindAura::Evil => "evil",
        DivineMindAura::Magic => "magic",
        DivineMindAura::Law => "law",
        DivineMindAura::Chaos => "chaos",
        DivineMindAura::Guardian => "guardian",
        DivineMindAura::Knowledge => "knowledge",
        DivineMindAura::Deception => "deception",
        DivineMindAura::PainAndSuffering => "pain_and_suffering",
        DivineMindAura::PhysicalPower => "physical_power",
        DivineMindAura::Freedom => "freedom",
        DivineMindAura::Life => "life",
        DivineMindAura::MentalPower => "mental_power",
        DivineMindAura::Communication => "communication",
        DivineMindAura::Death => "death",
        DivineMindAura::ThePlanes => "the_planes",
        DivineMindAura::Justice => "justice",
        DivineMindAura::Energy => "energy",
        DivineMindAura::Creation => "creation",
        DivineMindAura::NaturalWorld => "natural_world",
        DivineMindAura::Repose => "repose",
        DivineMindAura::Force => "force",
        DivineMindAura::Elements => "elements",
        DivineMindAura::LightAndDarkness => "light_and_darkness",
        DivineMindAura::CorruptionAndMadness => "corruption_and_madness",
        DivineMindAura::Destruction => "destruction",
        DivineMindAura::Fate => "fate",
        DivineMindAura::Consumption => "consumption",
    }
}

/// Reverse-lookup a [`DivineMindAura`] from its [`EncounterLedger`] slug.
pub fn divine_mind_aura_from_slug(slug: &str) -> Option<DivineMindAura> {
    ALL_DIVINE_MIND_AURAS
        .iter()
        .copied()
        .find(|aura| divine_mind_aura_slug(*aura) == slug)
}

/// Stable `clock_id` for a Divine Mind Psychic Aura inside [`EncounterLedger`].
pub fn divine_mind_aura_clock_id(aura: DivineMindAura) -> String {
    format!("divine_mind_aura_{}", divine_mind_aura_slug(aura))
}

/// Stable [`AuraSourceKey`] for a Divine Mind Psychic Aura inside [`EncounterLedger`].
pub fn divine_mind_aura_source_key(aura: DivineMindAura) -> AuraSourceKey {
    AuraSourceKey::new(format!("divine_mind:{}", divine_mind_aura_slug(aura)))
}

fn deactivate_aura_projection(ledger: &mut EncounterLedger, clock_id: &str) {
    if let Some(slug) = clock_id.strip_prefix("divine_mind_aura_") {
        let source_key = AuraSourceKey::new(format!("divine_mind:{slug}"));
        if let Some(active_aura) = ledger.active_auras.get_mut(&source_key) {
            active_aura.active = false;
        }
    }
}

/// Compile a declarative [`MechanismSpec`] for a Divine Mind Psychic Aura bridged onto
/// `ConcurrencySlot { group: "divine_mind_psychic_aura", weight: 1 }` (`cap = 1 -> 2 -> 3`).
pub fn build_divine_mind_aura_spec(
    aura: DivineMindAura,
    divine_mind_level: u32,
    action_cost: ActionEconomyCost,
) -> MechanismSpec {
    let cap = AuraContext::ledger_capacity_for_level(divine_mind_level);
    let radius = AuraContext::radius_for_level(divine_mind_level);
    let slug = divine_mind_aura_slug(aura);
    let clock_id = divine_mind_aura_clock_id(aura);
    let hostile = aura == DivineMindAura::CorruptionAndMadness;
    let basic_bonus = AuraContext::basic_bonus_for_level(divine_mind_level);

    let granted_deltas = match aura {
        DivineMindAura::Attack => vec![
            ChannelDelta::new("combat.attack", "morale", basic_bonus),
            ChannelDelta::new("combat.damage", "morale", basic_bonus),
        ],
        DivineMindAura::Defense => vec![ChannelDelta::new("ac.total", "morale", basic_bonus)],
        DivineMindAura::Perception => vec![
            ChannelDelta::new("initiative", "morale", basic_bonus),
            ChannelDelta::new("skill.perception", "morale", basic_bonus),
        ],
        DivineMindAura::Time => vec![
            ChannelDelta::new("initiative", "untyped", 1),
            ChannelDelta::new("save.reflex", "untyped", 1),
        ],
        _ => Vec::new(),
    };

    let mut spec = MechanismSpec::new(
        format!("divine_mind:{slug}"),
        format!("Psychic Aura: {aura:?}"),
        action_cost,
    );
    spec.description =
        format!("Divine Mind Psychic Aura ({aura:?}, radius {radius} ft, concurrency cap {cap})");
    if cap >= 2 {
        spec.params.push(ParamSpec::EvictFromGroup {
            name: "evict_occupants".to_string(),
            label: format!("Evict active Psychic Aura (cap {cap})"),
            group: ConcurrencyGroupId::new(DIVINE_MIND_AURA_GROUP),
            required_weight: 1,
        });
    }
    spec.atoms.push(MechanismAtom::Clock(ClockSpec {
        clock_id: clock_id.clone(),
        display_name: format!("Psychic Aura: {aura:?}"),
        max_duration_rounds: None,
        upkeep_pool: None,
        upkeep_cost_per_round: 0,
        linger_rounds: 0,
        concurrency: Some(ConcurrencySlot::new(
            DIVINE_MIND_AURA_GROUP,
            1,
            ReplacePolicy::NormalCease,
        )),
        on_cease_conditions: Vec::new(),
    }));
    spec.atoms
        .push(MechanismAtom::AuraProjection(AuraProjectionSpec {
            source_key: divine_mind_aura_source_key(aura),
            radius_feet: radius,
            affects_self: !hostile,
            affects_allies: !hostile,
            affects_enemies: hostile,
            requires_consent: false,
            own_rage_override_allowed: false,
            shared_clock_id: Some(clock_id),
            granted_deltas,
            shared_rider_clocks: Vec::new(),
        }));
    spec
}

/// Outcome of activating a Divine Mind Psychic Aura inside [`EncounterLedger`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DivineMindAuraLedgerOutcome {
    pub ledger: EncounterLedger,
    pub clock_id: String,
    pub evicted_occupants: Vec<String>,
    pub occupied_weight: u32,
    pub capacity: u32,
}

/// Activate a Divine Mind Psychic Aura through [`MechanismVm::start`], enforcing `cap = 1 -> 2 -> 3`
/// (`1` L1–9, `2` L10–19, `3` L20+) and deactivating evicted auras in Table 6 (`active_auras`).
pub fn activate_divine_mind_aura_in_ledger(
    ledger: &EncounterLedger,
    actor: &ActorId,
    aura: DivineMindAura,
    divine_mind_level: u32,
    action_cost: ActionEconomyCost,
    evict_ids: &[String],
) -> EngineResult<DivineMindAuraLedgerOutcome> {
    let cap = AuraContext::ledger_capacity_for_level(divine_mind_level);
    reject_rule(
        cap == 0,
        "Divine Mind Psychic Aura requires at least 1 Divine Mind level",
    )?;
    let clock_id = divine_mind_aura_clock_id(aura);
    let existing_key = ClockInstanceKey::new(actor.clone(), clock_id.clone());
    if ledger
        .sustained_clocks
        .get(&existing_key)
        .is_some_and(|state| state.active)
    {
        return Err(EngineError::rule_failure(format!(
            "Psychic Aura {aura:?} is already active"
        )));
    }

    let group = ConcurrencyGroupId::new(DIVINE_MIND_AURA_GROUP);
    let mut staged = ledger.clone();
    staged.set_concurrency_cap(actor.clone(), group.clone(), cap);
    let spec = build_divine_mind_aura_spec(aura, divine_mind_level, action_cost);
    let mut outcome =
        invoke_concurrency_vm(&staged, actor, spec, evict_ids, "Psychic Aura activation")?;

    for evicted in &outcome.evicted_occupants {
        if let Some(evicted_clock) = evicted.strip_prefix("clock:") {
            deactivate_aura_projection(&mut outcome.ledger, evicted_clock);
        }
    }

    let occupied_weight = outcome.ledger.group_occupancy(actor, &group);
    Ok(DivineMindAuraLedgerOutcome {
        ledger: outcome.ledger,
        clock_id,
        evicted_occupants: outcome.evicted_occupants,
        occupied_weight,
        capacity: cap,
    })
}

/// Cease all active Divine Mind Psychic Aura clocks for `actor` and mark their
/// Table 6 (`active_auras`) projections inactive.
pub fn cease_all_divine_mind_auras_in_ledger(
    ledger: &mut EncounterLedger,
    actor: &ActorId,
) -> EngineResult<Vec<DivineMindAura>> {
    let clock_ids = group_clock_ids(ledger, actor, DIVINE_MIND_AURA_GROUP);
    let mut ceased = Vec::new();
    for cid in clock_ids {
        ledger.cease_clock(actor, &cid).map_err(map_ledger_error)?;
        deactivate_aura_projection(ledger, &cid);
        if let Some(aura) = cid
            .strip_prefix("divine_mind_aura_")
            .and_then(divine_mind_aura_from_slug)
        {
            ceased.push(aura);
        }
    }
    Ok(ceased)
}

/// List all currently active [`DivineMindAura`]s occupying `actor`'s concurrency group.
pub fn collect_active_divine_mind_auras(
    ledger: &EncounterLedger,
    actor: &ActorId,
) -> Vec<DivineMindAura> {
    group_clock_ids(ledger, actor, DIVINE_MIND_AURA_GROUP)
        .into_iter()
        .filter_map(|cid| {
            cid.strip_prefix("divine_mind_aura_")
                .and_then(divine_mind_aura_from_slug)
        })
        .collect()
}

/// Toggle suppression for all currently selected Divine Mind Psychic Auras in `ledger`
/// without discarding their sustained clocks (so lifting suppression restores them).
pub fn set_divine_mind_aura_suppression_in_ledger(
    ledger: &mut EncounterLedger,
    actor: &ActorId,
    suppressed: bool,
) -> usize {
    let active_auras = collect_active_divine_mind_auras(ledger, actor);
    let mut updated = 0;
    for aura in active_auras {
        let source_key = divine_mind_aura_source_key(aura);
        if let Some(projection) = ledger.active_auras.get_mut(&source_key) {
            if projection.projector == *actor {
                projection.active = !suppressed;
                updated += 1;
            }
        }
    }
    updated
}

/// Check whether `aura` is currently active for `target` in `ledger`'s Table 6
/// (`active_auras` + `aura_consents`) alongside `draft`'s scene geometry, plane, and LoE.
pub fn is_ledger_aura_active_for(
    draft: &CharacterDraft,
    ledger: &EncounterLedger,
    aura: DivineMindAura,
    target: &str,
) -> bool {
    let source_key = divine_mind_aura_source_key(aura);
    let Some(projected) = ledger.active_auras.get(&source_key) else {
        return false;
    };
    if !projected.active {
        return false;
    }
    if projected.requires_consent
        && ledger.aura_consent(&ActorId::new(target), &source_key) == AuraConsent::Decline
    {
        return false;
    }
    if target == projected.projector.as_str() {
        return true;
    }
    let Some(origin) = draft
        .class_play
        .scene
        .actors
        .get(projected.projector.as_str())
    else {
        return false;
    };
    let Some(recipient) = draft.class_play.scene.actors.get(target) else {
        return false;
    };
    let ctx = MantleAuraEngine::aura_context(draft);
    !recipient.dead
        && AuraContext::has_line_of_effect(recipient.path)
        && ctx
            .require_same_plane(projected.projector.as_str(), target)
            .is_ok()
        && crate::targeting::distance(origin, recipient) <= projected.radius_feet
}

/// Evaluate static [`MechanismCard`]s for a slice of compiled [`MechanismSpec`]s against `ledger`.
pub(crate) fn evaluate_concurrency_cards(
    ledger: &EncounterLedger,
    actor: &ActorId,
    specs: &[MechanismSpec],
) -> Vec<MechanismCard> {
    let known_actors = vec![actor.clone()];
    let owned = BTreeSet::new();
    let catalogs = BTreeMap::new();
    let ctx = MechanismEvalContext {
        actor,
        mechanisms: specs,
        ledger,
        known_actors: &known_actors,
        owned_features: &owned,
        flex_catalogs: &catalogs,
    };
    specs
        .iter()
        .map(|spec| evaluate_mechanism_card(&ctx, spec))
        .collect()
}

/// Evaluate static [`MechanismCard`]s for Divine Mind Psychic Auras against `ledger`,
/// exposing explicit `EvictFromGroup` parameters when `cap >= 2`.
pub fn evaluate_divine_mind_aura_cards(
    ledger: &EncounterLedger,
    actor: &ActorId,
    divine_mind_level: u32,
    auras: &[DivineMindAura],
) -> Vec<MechanismCard> {
    let action = AuraContext::switch_action_cost_for_level(divine_mind_level);
    let specs: Vec<MechanismSpec> = auras
        .iter()
        .map(|&aura| build_divine_mind_aura_spec(aura, divine_mind_level, action))
        .collect();
    evaluate_concurrency_cards(ledger, actor, &specs)
}

/// Summary produced when bridging `CharacterDraft`'s legacy psionic mantle & aura state onto
/// [`EncounterLedger`] concurrency groups, active auras, and resource pools.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PsionicLedgerSyncSummary {
    pub divine_mind_cap: u32,
    pub active_divine_mind_auras: Vec<DivineMindAura>,
    pub mantle_stance_cap: u32,
    pub acquired_mantles: Vec<String>,
    pub psionic_focus_active: bool,
}

/// Bridge `draft`'s Psionic Mantles, Divine Mind Psychic Auras, Psionic Focus, and
/// shared Psionic Reserve onto `ledger`.
pub fn sync_psionics_to_ledger(
    draft: &CharacterDraft,
    ledger: &mut EncounterLedger,
) -> EngineResult<PsionicLedgerSyncSummary> {
    let actor = ActorId::new("self");
    let gate = MantleAuraEngine::gate(draft);
    let ctx = MantleAuraEngine::aura_context(draft);
    let dm_level = ctx.divine_mind_level();
    let dm_cap = AuraContext::ledger_capacity_for_level(dm_level);

    // 1) Bridge Divine Mind Psychic Auras (cap = 1 -> 2 -> 3)
    let dm_group = ConcurrencyGroupId::new(DIVINE_MIND_AURA_GROUP);
    if dm_cap > 0 {
        ledger.set_concurrency_cap(actor.clone(), dm_group, dm_cap);
    }
    cease_all_divine_mind_auras_in_ledger(ledger, &actor)?;

    let suppressed = draft
        .class_play
        .psionics
        .divine_mind_aura_suppression
        .is_some();
    let mut synced_auras = Vec::new();
    if dm_cap > 0 && !suppressed {
        if let Some(state) = &draft.class_play.psionics.divine_mind_auras {
            let action = AuraContext::switch_action_cost_for_level(dm_level);
            for &aura in &state.active {
                let res = activate_divine_mind_aura_in_ledger(
                    ledger,
                    &actor,
                    aura,
                    dm_level,
                    action,
                    &[],
                )?;
                *ledger = res.ledger;
                synced_auras.push(aura);
            }
        }
    }

    // 2) Bridge Psionic Mantles (Ardent + Divine Mind), Psionic Focus clock, and PP reserve pool
    let acquired_mantles = gate.acquired_mantle_names();
    let mantle_cap = gate.mantle_stance_cap(&acquired_mantles);
    if mantle_cap > 0 {
        ledger.set_concurrency_cap(
            actor.clone(),
            ConcurrencyGroupId::new(PSIONIC_MANTLE_GROUP),
            mantle_cap,
        );
    }

    let psionic_focus_active = crate::psionic_focus::focused(&draft.class_play);
    if psionic_focus_active {
        ledger
            .start_clock(StartClockRequest {
                actor: actor.clone(),
                clock_id: PSIONIC_FOCUS_CLOCK_ID.to_string(),
                mechanism_id: MechanismId::new("psionics:focus"),
                display_name: "Psionic Focus".to_string(),
                concurrency: None,
                max_duration_rounds: None,
                linger_rounds: 0,
                on_cease_conditions: Vec::new(),
                evict_ids: Vec::new(),
            })
            .map_err(map_ledger_error)?;
    } else {
        ledger
            .cease_clock(&actor, PSIONIC_FOCUS_CLOCK_ID)
            .map_err(map_ledger_error)?;
    }

    if let Some(reserve) = &draft.class_play.psionics.psionic_reserve {
        let pool_id = PoolId::new(PSIONIC_RESERVE_POOL);
        let pool_key = PoolKey::new(actor.clone(), pool_id.clone());
        let capacity = ledger
            .pools
            .get(&pool_key)
            .map_or(reserve.available, |existing| {
                existing.capacity.max(reserve.available)
            });
        ledger.register_pool(actor, pool_id, capacity, PoolResetCadence::Daily);
        if let Some(pool) = ledger.pools.get_mut(&pool_key) {
            pool.spent = capacity.saturating_sub(reserve.available);
        }
    }

    Ok(PsionicLedgerSyncSummary {
        divine_mind_cap: dm_cap,
        active_divine_mind_auras: synced_auras,
        mantle_stance_cap: mantle_cap,
        acquired_mantles,
        psionic_focus_active,
    })
}

impl Engine {
    /// Bridge `draft`'s Psionic Mantles, Divine Mind Psychic Auras, Psionic Focus, and
    /// Power-Point Reserve into a cloned [`EncounterLedger`].
    pub fn sync_psionics_encounter_ledger(
        &self,
        draft: &CharacterDraft,
    ) -> EngineResult<(EncounterLedger, PsionicLedgerSyncSummary)> {
        let mut ledger = draft.encounter_ledger.clone();
        let summary = sync_psionics_to_ledger(draft, &mut ledger)?;
        Ok((ledger, summary))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pcgen_core::{
        advancement::AdvancementFrame,
        ardent::{ArdentLearningLevel, ArdentMantle},
        build::DecisionStatus,
        character::{DivineMindMantle, DivineMindPatron},
        class_play::EncounterCondition,
        magic::FateAuraDay,
    };

    fn actor_at(x: i32, y: i32, allied: bool, path: TargetPath) -> SceneActor {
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
            path,
        }
    }

    fn dual_mantle_draft(mantle: &str) -> CharacterDraft {
        let mut d = CharacterDraft {
            alignment: "LG".into(),
            ..Default::default()
        };
        for level in 1..=6 {
            d.advancement
                .push(AdvancementFrame::single(level, "Divine Mind", level, 6, 0));
        }
        for level in 1..=3 {
            d.advancement
                .push(AdvancementFrame::single(6 + level, "Ardent", level, 6, 0));
        }
        d.divine_mind_patron = Some(DivineMindPatron {
            deity: "Pelor".into(),
            deity_alignment: "NG".into(),
            character_alignment: "LG".into(),
            character_level: 1,
            source: "DM patron".into(),
        });
        d.divine_mind_mantles.insert(
            1,
            DivineMindMantle {
                mantle: mantle.into(),
                deity: "Pelor".into(),
                character_level: 1,
                source: "DM slot 1".into(),
            },
        );
        d.ardent_learning.insert(
            1,
            ArdentLearningLevel {
                class_level: 1,
                character_level: 7,
                wisdom: 16,
                manifester_level: 1,
                historical: false,
                source: "Ardent 1".into(),
            },
        );
        d.ardent_mantles.insert(
            1,
            ArdentMantle {
                mantle: mantle.into(),
                acquisition_class_level: 1,
                character_level: 7,
                source: "Ardent slot 1".into(),
            },
        );
        d
    }

    #[test]
    fn queued_trigger_ledger_slot_lifecycle_and_errors() {
        let mut slot: Option<&str> = None;
        assert_eq!(QueuedTriggerLedger::clear_slot(&mut slot, None), Ok(None));
        let missing = QueuedTriggerLedger::clear_slot(&mut slot, Some("empty"));
        assert_eq!(missing, Err(EngineError::rule_failure("empty")));

        assert_eq!(
            QueuedTriggerLedger::queue_slot(&mut slot, "atk-1", "busy"),
            Ok(())
        );
        assert_eq!(
            QueuedTriggerLedger::queue_slot(&mut slot, "atk-2", "busy"),
            Err(EngineError::rule_failure("busy"))
        );
        let wrong =
            QueuedTriggerLedger::take_slot_matching(&mut slot, |v| *v == "atk-2", "mismatch");
        assert_eq!(wrong, Err(EngineError::rule_failure("mismatch")));
        assert_eq!(slot, Some("atk-1"));

        let taken =
            QueuedTriggerLedger::take_slot_matching(&mut slot, |v| *v == "atk-1", "mismatch");
        assert_eq!(taken, Ok("atk-1"));
        assert_eq!(slot, None);
    }

    #[test]
    fn queued_trigger_ledger_keyed_and_unresolved_logs() {
        let mut map = BTreeMap::new();
        assert_eq!(
            QueuedTriggerLedger::queue_keyed(&mut map, "ally", 7u32, "dup"),
            Ok(())
        );
        assert_eq!(
            QueuedTriggerLedger::queue_keyed(&mut map, "ally", 8u32, "dup"),
            Err(EngineError::rule_failure("dup"))
        );
        assert_eq!(
            QueuedTriggerLedger::peek_keyed_matching(&map, "ally", |v| *v == 7),
            Some(&7)
        );
        assert_eq!(
            QueuedTriggerLedger::peek_keyed_matching(&map, "ally", |v| *v == 9),
            None
        );
        assert_eq!(
            QueuedTriggerLedger::cancel_keyed(&mut map, "ally", "none"),
            Ok(7)
        );
        assert_eq!(
            QueuedTriggerLedger::cancel_keyed(&mut map, "ally", "none"),
            Err(EngineError::rule_failure("none"))
        );

        let mut log: Vec<(u32, Option<u64>)> = Vec::new();
        assert_eq!(
            QueuedTriggerLedger::queue_unresolved(&mut log, (1, None), |e| e.1.is_none(), "open"),
            Ok(())
        );
        assert_eq!(
            QueuedTriggerLedger::queue_unresolved(&mut log, (2, None), |e| e.1.is_none(), "open"),
            Err(EngineError::rule_failure("open"))
        );
        assert_eq!(
            QueuedTriggerLedger::find_unresolved_index(&log, |e| e.1.is_none()),
            Some(0)
        );
        if let Some(entry) = QueuedTriggerLedger::last_unresolved_mut(&mut log, |e| e.1.is_none()) {
            entry.1 = Some(12);
        }
        assert_eq!(
            QueuedTriggerLedger::find_unresolved_index(&log, |e| e.1.is_none()),
            None
        );
        assert_eq!(
            QueuedTriggerLedger::queue_unresolved(&mut log, (2, None), |e| e.1.is_none(), "open"),
            Ok(())
        );
    }

    #[test]
    fn aura_context_scaling_suppression_campaign_day_and_collisions() {
        assert_eq!(AuraContext::capacity_for_level(1), 1);
        assert_eq!(AuraContext::capacity_for_level(9), 1);
        assert_eq!(AuraContext::capacity_for_level(10), 2);
        assert_eq!(AuraContext::capacity_for_level(19), 2);
        assert_eq!(AuraContext::capacity_for_level(20), 3);

        assert_eq!(AuraContext::radius_for_level(0), 0);
        assert_eq!(AuraContext::radius_for_level(1), 5);
        assert_eq!(AuraContext::radius_for_level(2), 5);
        assert_eq!(AuraContext::radius_for_level(3), 10);
        assert_eq!(AuraContext::radius_for_level(19), 50);
        assert_eq!(AuraContext::radius_for_level(25), 50);

        assert_eq!(
            AuraContext::evaluate_timed_suppression(60, 60, true, false),
            TimedSuppressionStep::Expired
        );
        assert_eq!(
            AuraContext::evaluate_timed_suppression(60, 30, true, false),
            TimedSuppressionStep::Suppress
        );
        assert_eq!(
            AuraContext::evaluate_timed_suppression(60, 36, true, true),
            TimedSuppressionStep::NoChange
        );
        assert_eq!(
            AuraContext::evaluate_timed_suppression(60, 42, false, true),
            TimedSuppressionStep::Restore
        );
        assert_eq!(
            AuraContext::evaluate_timed_suppression(60, 48, false, false),
            TimedSuppressionStep::NoChange
        );

        let mut state = ClassPlay::default();
        assert_eq!(
            AuraContext::current_campaign_day(&state, "no day", "future"),
            Err(EngineError::missing_evidence("no day"))
        );
        state.psionics.fate_aura_days.push(FateAuraDay {
            id: "day-1".into(),
            seconds: 120,
            source: "dawn".into(),
        });
        assert_eq!(
            AuraContext::current_campaign_day(&state, "no day", "future"),
            Err(EngineError::rule_failure("future"))
        );
        state.scene.encounter.seconds = 120;
        assert_eq!(
            AuraContext::current_campaign_day(&state, "no day", "future"),
            Ok("day-1")
        );

        assert!(!AuraContext::has_shared_attempt_collision(&state, "cast-1"));
        state
            .combat
            .tactics
            .source_sla_attempts
            .insert("cast-1".into());
        assert!(AuraContext::has_shared_attempt_collision(&state, "cast-1"));
    }

    #[test]
    fn aura_eligibility_spec_enforces_geometry_conditions_and_body() {
        let mut d = CharacterDraft::default();
        d.class_play
            .scene
            .actors
            .insert("self".into(), actor_at(0, 0, true, TargetPath::Clear));
        d.class_play
            .scene
            .actors
            .insert("ally".into(), actor_at(2, 0, true, TargetPath::Clear));
        d.class_play
            .scene
            .actors
            .insert("far".into(), actor_at(4, 0, true, TargetPath::Clear));
        d.class_play
            .scene
            .actors
            .insert("wall".into(), actor_at(1, 0, true, TargetPath::Solid));

        let spec = AuraEligibilitySpec {
            allow_self: false,
            require_allied: true,
            require_conscious: true,
            reject_dead: true,
            reject_object: true,
            require_same_plane: true,
            max_distance_feet: Some(15),
            require_line_of_effect: true,
            forbidden_conditions: &["stunned"],
        };
        let ctx = MantleAuraEngine::aura_context(&d);
        assert!(ctx
            .require_actor_eligible("ally", &spec, "missing", "bad")
            .is_ok());
        assert_eq!(
            ctx.require_actor_eligible("ghost", &spec, "missing", "bad"),
            Err(EngineError::missing_evidence("missing"))
        );
        assert_eq!(
            ctx.require_actor_eligible("self", &spec, "missing", "bad"),
            Err(EngineError::rule_failure("bad"))
        );
        assert_eq!(
            ctx.require_actor_eligible("far", &spec, "missing", "bad"),
            Err(EngineError::rule_failure("bad"))
        );
        assert_eq!(
            ctx.require_actor_eligible("wall", &spec, "missing", "bad"),
            Err(EngineError::rule_failure("bad"))
        );

        d.class_play
            .scene
            .encounter
            .conditions
            .push(EncounterCondition {
                aura_radius_feet: None,
                source: "foe".into(),
                target: "ally".into(),
                name: "stunned".into(),
                remaining_seconds: Some(6),
            });
        assert_eq!(
            MantleAuraEngine::aura_context(&d)
                .require_actor_eligible("ally", &spec, "missing", "bad"),
            Err(EngineError::rule_failure("bad"))
        );
    }

    #[test]
    fn mantle_gate_dual_class_selection_and_error_mapping() {
        let d = dual_mantle_draft("Freedom");
        let gate = MantleAuraEngine::gate(&d);
        let sources = gate.granted_sources("Freedom");
        assert_eq!(sources.len(), 2);
        assert_eq!(sources[0].class_id, "Ardent");
        assert_eq!(sources[0].manifester_level, 3);
        assert_eq!(sources[1].class_id, "Divine Mind");
        assert_eq!(sources[1].manifester_level, 2);
        assert_eq!(gate.source_pairs("Freedom").len(), 2);

        let msgs = MantleSourceSelection {
            missing_msg: "missing",
            ambiguous_msg: "ambiguous",
            invalid_choice_msg: "invalid",
        };
        let ambig = gate.select_source("Freedom", None, &msgs);
        assert_eq!(ambig, Err(EngineError::needs_ruling("ambiguous")));
        if let Err(err) = ambig {
            assert_eq!(err.decision_status(), DecisionStatus::NeedsRuling);
        }
        assert_eq!(
            gate.select_source("Freedom", Some("Psion"), &msgs),
            Err(EngineError::invalid_input("invalid"))
        );
        assert_eq!(
            gate.select_source("Freedom", Some("Divine Mind"), &msgs)
                .map(|s| (s.class_id, s.manifester_level)),
            Ok(("Divine Mind", 2))
        );
        assert_eq!(
            gate.select_source("Energy", None, &msgs),
            Err(EngineError::rule_failure("missing"))
        );

        assert_eq!(
            MantleGate::require_source("   ", true, 4000, "src"),
            Err(EngineError::missing_evidence("src"))
        );
        assert_eq!(
            MantleGate::require_d20(21, "bad die"),
            Err(EngineError::invalid_input("bad die"))
        );
        assert_eq!(
            AuraContext::checked_expiry(u64::MAX, 60, "overflow"),
            Err(EngineError::overflow("overflow"))
        );

        let mut maxed = CharacterDraft::default();
        maxed.class_play.revision = u64::MAX;
        assert_eq!(
            MantleGate::bump_revision(&mut maxed, "rev overflow"),
            Err(EngineError::overflow("rev overflow"))
        );
    }

    #[test]
    fn ledger_aura_slugs_eviction_suppression_consent_and_reserve_pool_sync() {
        use crate::mechanism_vm::ConcurrencyResolutionMode;
        use pcgen_core::magic::{PsionicFocus, PsionicReserve};

        // All 33 Divine Mind auras round-trip deterministically between enum and slug.
        assert_eq!(ALL_DIVINE_MIND_AURAS.len(), 33);
        for &aura in ALL_DIVINE_MIND_AURAS {
            let slug = divine_mind_aura_slug(aura);
            assert_eq!(divine_mind_aura_from_slug(slug), Some(aura));
        }
        assert_eq!(divine_mind_aura_from_slug("nonexistent"), None);

        // Action switching scaling matches Divine Mind 8/14/18 thresholds.
        assert_eq!(
            AuraContext::switch_action_cost_for_method(7, "standard"),
            None
        );
        assert_eq!(
            AuraContext::switch_action_cost_for_method(8, "standard"),
            Some(ActionCost::Standard)
        );
        assert_eq!(AuraContext::switch_action_cost_for_method(13, "move"), None);
        assert_eq!(
            AuraContext::switch_action_cost_for_method(14, "move"),
            Some(ActionCost::Move)
        );
        assert_eq!(
            AuraContext::switch_action_cost_for_method(17, "swift"),
            None
        );
        assert_eq!(
            AuraContext::switch_action_cost_for_method(18, "swift"),
            Some(ActionCost::Swift)
        );

        // Level 10 Divine Mind (cap == 2) evaluates EvictFromGroup cards and toggles suppression.
        let actor = ActorId::new("self");
        let r1 = match activate_divine_mind_aura_in_ledger(
            &EncounterLedger::new(),
            &actor,
            DivineMindAura::Attack,
            10,
            ActionEconomyCost::Standard,
            &[],
        ) {
            Ok(v) => v,
            Err(err) => panic!("aura 1 failed: {err}"),
        };
        let r2 = match activate_divine_mind_aura_in_ledger(
            &r1.ledger,
            &actor,
            DivineMindAura::Defense,
            10,
            ActionEconomyCost::Standard,
            &[],
        ) {
            Ok(v) => v,
            Err(err) => panic!("aura 2 failed: {err}"),
        };
        assert_eq!(
            collect_active_divine_mind_auras(&r2.ledger, &actor),
            vec![DivineMindAura::Attack, DivineMindAura::Defense]
        );
        let cards =
            evaluate_divine_mind_aura_cards(&r2.ledger, &actor, 10, &[DivineMindAura::Perception]);
        assert_eq!(
            cards[0].concurrency_status.as_ref().map(|c| &c.resolution),
            Some(&ConcurrencyResolutionMode::RequiresExplicitEviction { weight_to_free: 1 })
        );

        // Non-destructive suppression hides active_auras while keeping sustained clocks intact.
        let mut ledger = r2.ledger.clone();
        assert_eq!(
            set_divine_mind_aura_suppression_in_ledger(&mut ledger, &actor, true),
            2
        );
        assert_eq!(
            ledger
                .active_auras
                .get(&divine_mind_aura_source_key(DivineMindAura::Attack))
                .map(|a| a.active),
            Some(false)
        );
        assert_eq!(
            collect_active_divine_mind_auras(&ledger, &actor),
            vec![DivineMindAura::Attack, DivineMindAura::Defense]
        );
        assert_eq!(
            set_divine_mind_aura_suppression_in_ledger(&mut ledger, &actor, false),
            2
        );
        assert_eq!(
            ledger
                .active_auras
                .get(&divine_mind_aura_source_key(DivineMindAura::Attack))
                .map(|a| a.active),
            Some(true)
        );

        // Scene geometry + aura_consents gate recipient visibility in Table 6.
        let mut d = dual_mantle_draft("Freedom");
        d.class_play
            .scene
            .actors
            .insert("self".into(), actor_at(0, 0, true, TargetPath::Clear));
        d.class_play
            .scene
            .actors
            .insert("near".into(), actor_at(3, 0, true, TargetPath::Clear));
        d.class_play
            .scene
            .actors
            .insert("far".into(), actor_at(10, 0, true, TargetPath::Clear));
        d.class_play
            .scene
            .actors
            .insert("blocked".into(), actor_at(1, 0, true, TargetPath::Solid));

        assert!(is_ledger_aura_active_for(
            &d,
            &ledger,
            DivineMindAura::Attack,
            "self"
        ));
        assert!(is_ledger_aura_active_for(
            &d,
            &ledger,
            DivineMindAura::Attack,
            "near"
        ));
        assert!(!is_ledger_aura_active_for(
            &d,
            &ledger,
            DivineMindAura::Attack,
            "far"
        ));
        assert!(!is_ledger_aura_active_for(
            &d,
            &ledger,
            DivineMindAura::Attack,
            "blocked"
        ));

        let atk_key = divine_mind_aura_source_key(DivineMindAura::Attack);
        if let Some(proj) = ledger.active_auras.get_mut(&atk_key) {
            proj.requires_consent = true;
        }
        assert!(!is_ledger_aura_active_for(
            &d,
            &ledger,
            DivineMindAura::Attack,
            "near"
        ));
        assert!(ledger
            .set_aura_consent(ActorId::new("near"), atk_key, AuraConsent::AcceptExternal)
            .is_ok());
        assert!(is_ledger_aura_active_for(
            &d,
            &ledger,
            DivineMindAura::Attack,
            "near"
        ));

        // Ceasing all auras empties concurrency occupancy and marks projections inactive.
        let ceased = match cease_all_divine_mind_auras_in_ledger(&mut ledger, &actor) {
            Ok(v) => v,
            Err(err) => panic!("cease_all failed: {err}"),
        };
        assert_eq!(ceased.len(), 2);
        assert!(collect_active_divine_mind_auras(&ledger, &actor).is_empty());

        // sync_psionics_to_ledger also synchronizes Table 2 psionic reserve pool remaining charges.
        d.class_play.psionics.psionic_reserve = Some(PsionicReserve {
            available: 12,
            seconds: 0,
            source: "Daily PP".into(),
        });
        d.class_play.psionics.psionic_focus = Some(PsionicFocus {
            element: None,
            seconds: 0,
            source: "Meditation".into(),
        });
        d.class_play.psionics.divine_mind_auras = Some(DivineMindAuraState {
            element: None,
            element_source: None,
            energy: None,
            energy_source: None,
            active: vec![DivineMindAura::Attack],
            seconds: 0,
            source: "Meditation".into(),
            meditation_started: None,
        });
        let mut synced = EncounterLedger::new();
        assert!(sync_psionics_to_ledger(&d, &mut synced).is_ok());
        let pool_key = PoolKey::new(actor.clone(), PoolId::new(PSIONIC_RESERVE_POOL));
        assert_eq!(synced.pools.get(&pool_key).map(|p| p.remaining()), Some(12));

        // Subsequent spend reflected monotonically in pool.spent without lowering capacity.
        d.class_play.psionics.psionic_reserve = Some(PsionicReserve {
            available: 7,
            seconds: 6,
            source: "Spent 5 PP".into(),
        });
        assert!(sync_psionics_to_ledger(&d, &mut synced).is_ok());
        assert_eq!(
            synced
                .pools
                .get(&pool_key)
                .map(|p| (p.capacity, p.spent, p.remaining())),
            Some((12, 5, 7))
        );
    }

    #[test]
    fn migrated_psionics_checked_apis_return_typed_engine_errors() {
        use pcgen_core::magic::MantlePhysicalAbility;

        let engine = Engine::new(pcgen_core::CompiledRulePack::default());
        let d = CharacterDraft::default();

        // repose.rs
        assert!(engine.clear_repose_check(&d).is_ok());
        assert!(matches!(
            engine.declare_repose_check(&d, " ", true, true),
            Err(EngineError::RuleFailure(_))
        ));

        // physical_power.rs
        assert!(matches!(
            engine.activate_physical_power_mantle(&d, MantlePhysicalAbility::Strength, " ", false,),
            Err(EngineError::MissingEvidence(_))
        ));

        // psionic_focus.rs
        assert!(matches!(
            engine.record_actual_psionic_reserve(&d, 5, " ", false),
            Err(EngineError::MissingEvidence(_))
        ));
        assert!(matches!(
            engine.record_external_psionic_focus(&d, "self", 5, true, true, "src"),
            Err(EngineError::InvalidInput(_))
        ));

        // lurk_drain.rs
        assert!(matches!(
            engine.activate_lurk_stygian(&d, 3, "src"),
            Err(EngineError::InvalidInput(_))
        ));
        assert!(matches!(
            engine.end_lurk_power_drain(&d, "spent"),
            Err(EngineError::RuleFailure(_))
        ));

        // psionic_drain.rs
        assert!(matches!(
            engine.record_psionic_drain_choices(&d, "self", Vec::new(), "src"),
            Err(EngineError::InvalidInput(_))
        ));

        // time_mantle.rs
        assert!(matches!(
            engine.resolve_time_mantle_delayed_damage(&d, "unknown-hit"),
            Err(EngineError::InvalidInput(_))
        ));

        // native_powers.rs
        assert!(matches!(
            engine.dismiss_native_power(&d, "native-power:1", " "),
            Err(EngineError::MissingEvidence(_))
        ));
        let sup = match engine.record_native_power_suppression(&d, "field-1", true, "amf", true) {
            Ok(res) => res,
            Err(err) => panic!("record_native_power_suppression failed: {err}"),
        };
        let d_sup = MantleAuraEngine::draft_with_state(&d, &sup.state);
        assert!(matches!(
            engine.record_native_power_suppression(&d_sup, "field-1", true, "amf", true),
            Err(EngineError::RuleFailure(_))
        ));
    }
}
