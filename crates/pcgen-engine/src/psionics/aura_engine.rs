//! Unified `EngineResult`-native mantle & psychic aura runtime primitives.
//!
//! Centralizes shared lifecycle mechanics across `psionics/`:
//! - [`MantleGate`]: dual-class (Ardent / Divine Mind) mantle source discovery,
//!   psionic focus & action expenditure, source-evidence bounds, and immutable
//!   history edit guards;
//! - [`AuraContext`] & [`AuraEligibilitySpec`]: Divine Mind aura capacity,
//!   radius, target/actor geometry & condition eligibility, campaign-day
//!   tracking, attempt-ID uniqueness, and timed suppression transitions;
//! - [`QueuedTriggerLedger`]: shared queue / clear / cancel / consume state
//!   machine for one-shot reactions, keyed pending declarations, and
//!   single-unresolved activation logs;
//! - [`MantleAuraEngine`]: zero-overhead coordinator binding the primitives
//!   together with `EngineResult`-native play finalization.

use crate::{
    class_play::PlayResult, CharacterDraft, CharacterSnapshot, Engine, EngineError, EngineResult,
};
use pcgen_core::{
    class_play::{ClassPlay, SceneActor, TargetBody, TargetPath},
    magic::{DivineMindAura, DivineMindAuraState},
    SkillDefinition, SpellDefinition,
};
use std::collections::{BTreeMap, BTreeSet};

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
            ActionCost::Standard => crate::reactive_actions::spend_standard_action(state),
            ActionCost::Move => crate::reactive_actions::spend_move_action(state),
            ActionCost::Swift => crate::reactive_actions::spend_swift(state),
            ActionCost::Immediate => crate::reactive_actions::spend_immediate(state),
        }
        .engine()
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
        let bad = !crate::divine_mind::active(self.draft)
            || auras.is_empty()
            || auras.len() > self.capacity()
            || distinct.len() != auras.len()
            || auras.iter().any(|aura| {
                !pcgen_engine_core::play_queries::divine_mind::aura_known(self.draft, *aura)
            })
            || !engine.divine_mind_patron_diagnostics(self.draft).is_empty();
        reject_rule(bad, msg)?;
        Ok(distinct)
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
}
