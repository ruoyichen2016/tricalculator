//! Native core Bard rules; requests contain rule facts, not imported tag syntax.
#[path = "concurrency_performance.rs"]
pub mod concurrency_performance;
#[path = "performance.rs"]
pub(crate) mod performance;
#[path = "skald_rage.rs"]
pub mod skald_rage;

use crate::bard::performance::{
    advance_concentration_round_checked, check_deafness_activation_checked,
    check_pending_injury_dc, check_target_limit_checked, checked_time_add,
    clear_concentrating_performances, commit_music_start_checked, consume_daily_music_use,
    find_skill, find_spell, finish_checked, has_active_casting_effect, is_concentrating,
    music_sla_caster_level_checked, refresh_linger_window, require_action_gates_checked,
    require_actor, require_injuries_resolved_checked, require_no_active_performance_checked,
    require_performer_eligible_checked, require_same_plane_checked, spend_music_start_checked,
    stamp_linger_checked, suggestion_original_cl, update_hearing_checked,
    validate_hearing_listener_checked, BardPerformanceEngine, HearingTransition, LegacyResultExt,
    ListenerFilter, OptionErrExt, PerformerRequirement, RefreshContext, COUNTERSONG_SPEC,
    FASCINATE_SPEC, INSPIRE_COMPETENCE_SPEC, INSPIRE_COURAGE_SPEC, MASS_SUGGESTION_SPEC,
    SUGGESTION_SPEC,
};
use crate::{class_play::PlayResult, CharacterDraft, Engine, EngineError, EngineResult};
use pcgen_core::{
    bard::{
        BardSuggestion, BardSuggestionRequest, BardSuggestionSource, BardicKnowledgeEvent,
        CompetencePerformance, CountersongPerformance, CouragePerformance, FascinatePerformance,
        FascinateRequest, SuggestionResistance, SuggestionTarget,
    },
    class_play::{BodyImmunity, ClassPlay, DefenseOutcome, EffectOrigin, SceneActor, TargetPath},
    magic::{FateAuraRoll, SaveEffect, SaveKind, SpellRule},
};
pub(crate) use pcgen_engine_core::play_queries::bard::fascinate_participants_eligible;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

const COURAGE_PERFORMER_REQ: PerformerRequirement = PerformerRequirement::Conscious {
    missing_err: "Register self first",
    incapacitated_err: "A conscious performer is required",
};

const COURAGE_LISTENER_FILTER: ListenerFilter = ListenerFilter {
    require_conscious: false,
    require_ally: true,
    max_distance_feet: None,
    unknown_err: "Unknown listener",
    ineligible_err: "Listeners must be living allies able to hear the performance",
};

const COUNTERSONG_PERFORMER_REQ: PerformerRequirement = PerformerRequirement::Conscious {
    missing_err: "Register self first",
    incapacitated_err: "Countersong requires a conscious performer",
};

const COUNTERSONG_LISTENER_FILTER: ListenerFilter = ListenerFilter {
    require_conscious: false,
    require_ally: false,
    max_distance_feet: Some(30),
    unknown_err: "Unknown listener",
    ineligible_err: "Listeners must hear the bard within 30 feet",
};

const FASCINATE_PERFORMER_REQ: PerformerRequirement = PerformerRequirement::ConsciousSighted {
    missing_err: "Register self",
    incapacitated_err: "Fascinate requires a conscious bard able to see the participants",
};

pub(crate) fn performer_incapacitated(state: &ClassPlay) -> bool {
    state
        .scene
        .actors
        .get("self")
        .is_none_or(|actor| actor.dead || actor.unconscious)
        || ["unconscious", "stunned", "dazed", "paralyzed"]
            .iter()
            .any(|condition| crate::combat::condition(state, "self", condition))
}

/// Another ordinary standard action gives up the concentrating performance.
/// Nonconcentrating songs and their listener persistence are independent.
pub(crate) fn end_concentrating_music(state: &mut ClassPlay) {
    clear_concentrating_performances(state);
}

pub(crate) fn concentrating(state: &ClassPlay) -> bool {
    is_concentrating(state)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BardicKnowledgeRequest {
    /// An actual rolled d20 is mandatory: taking 10 or 20 is not permitted.
    pub die: u32,
    /// Chosen by the GM for the information's obscurity (typical DCs 10/20/25/30).
    pub difficulty: u32,
}

#[derive(Debug, Clone, Serialize)]
pub struct BardicKnowledgeResult {
    pub bard_level: u32,
    pub intelligence_modifier: i32,
    pub history_synergy: i32,
    pub insight_bonus: i32,
    pub total: i64,
    pub success: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct BardicKnowledgeCheck<'a> {
    pub event: &'a str,
    pub question: &'a str,
    pub request: &'a BardicKnowledgeRequest,
    pub other_insight: i32,
    pub source: &'a str,
    pub fate_class: Option<&'a str>,
}

impl Engine {
    /// Commits an actual check once, including an applicable selected Fate die.
    /// Pure evaluation methods remain previews and do not change daily uses.
    pub fn resolve_bardic_knowledge_checked(
        &self,
        d: &CharacterDraft,
        event: &str,
        question: &str,
        request: &BardicKnowledgeRequest,
        other_insight: i32,
        source: &str,
    ) -> EngineResult<PlayResult> {
        self.resolve_bardic_knowledge_with_fate_mantle_checked(
            d,
            &BardicKnowledgeCheck {
                event,
                question,
                request,
                other_insight,
                source,
                fate_class: None,
            },
        )
    }

    pub fn resolve_bardic_knowledge(
        &self,
        d: &CharacterDraft,
        event: &str,
        question: &str,
        request: &BardicKnowledgeRequest,
        other_insight: i32,
        source: &str,
    ) -> Result<PlayResult, String> {
        self.resolve_bardic_knowledge_checked(d, event, question, request, other_insight, source)
            .map_err(Into::into)
    }

    pub fn resolve_bardic_knowledge_with_fate_mantle_checked(
        &self,
        d: &CharacterDraft,
        check: &BardicKnowledgeCheck<'_>,
    ) -> EngineResult<PlayResult> {
        let BardicKnowledgeCheck {
            event,
            question,
            request,
            other_insight,
            source,
            fate_class,
        } = *check;
        if event.trim().is_empty()
            || event.len() > 200
            || d.class_play
                .bard
                .bardic_knowledge_events
                .contains_key(event)
            || question.trim().is_empty()
            || question.len() > 4000
            || source.trim().is_empty()
            || source.len() > 4000
            || request.difficulty > 10000
        {
            return Err(EngineError::invalid_input(
                "Identify one new actual Bardic Knowledge check, its lore question, bounded GM difficulty and source",
            ));
        }
        let mut state = d.class_play.clone();
        let mut facts = Vec::new();
        let granted_fate = if let Some(class) = fate_class {
            crate::fate_granted::consume(d, &mut state, class, event, request.die, source)
                .into_engine()?
        } else {
            0
        };
        let mut context = d.clone();
        context.class_play = state.clone();
        let result =
            self.bardic_knowledge_with_insight_checked(&context, request, other_insight)?;
        if let Some(pending) =
            d.class_play
                .psionics
                .fate_aura_pending
                .get("self")
                .filter(|pending| {
                    pending.roll == FateAuraRoll::BardicKnowledge && pending.subject == event
                })
        {
            if pending.included_insight != Some(other_insight as u32) {
                return Err(EngineError::rule_failure(
                    "The applicable other insight bonus changed after Fate was declared; cancel and redeclare the actual check",
                ));
            }
        }
        let fate = self
            .consume_divine_mind_fate(
                &context,
                &mut state,
                crate::mantle_fate::DivineMindFateCheck {
                    recipient: "self",
                    roll: FateAuraRoll::BardicKnowledge,
                    subject: event,
                    die: request.die,
                    event: &format!("bardic-knowledge:{event}"),
                    save: None,
                },
                &mut facts,
            )
            .into_engine()?;
        let total = result
            .total
            .checked_add(i64::from(fate))
            .and_then(|value| value.checked_add(i64::from(granted_fate)))
            .ok_overflow("Bardic Knowledge Fate total overflow")?;
        let passed = total >= i64::from(request.difficulty);
        state.bard.bardic_knowledge_events.insert(
            event.into(),
            BardicKnowledgeEvent {
                question: question.trim().into(),
                die: request.die,
                difficulty: request.difficulty,
                bard_level: result.bard_level,
                intelligence_modifier: result.intelligence_modifier,
                history_synergy: result.history_synergy,
                other_insight,
                competing_insight: result.insight_bonus,
                fate_increase: fate,
                fate_mantle_increase: granted_fate,
                total,
                passed,
                seconds: state.scene.encounter.seconds,
                source: source.trim().into(),
            },
        );
        facts.push(format!("Bardic Knowledge {event}: d20 {} + Bard {} + Intelligence {} + history synergy {} + competing insight {} + Fate aura increase {fate} + Fate granted increase {granted_fate} = {total} vs DC {}, passed {passed}. Question: {question}. Source: {source}.", request.die, result.bard_level, result.intelligence_modifier, result.history_synergy, result.insight_bonus, request.difficulty));
        facts.push("No take 10/20 or automatic natural-1/20 result applies. This actual check identity cannot be replayed. The GM supplies the lore; success does not identify a magic item's powers or certify another check's availability.".into());
        if granted_fate > 0 {
            facts.push(format!("Fate granted ability adds a separate +{granted_fate} from the selected granting class after actual focus expenditure; final total {total}. Its daily use is separate from the aura's insight benefit."));
        }
        finish_checked(state, passed, facts)
    }

    pub fn resolve_bardic_knowledge_with_fate_mantle(
        &self,
        d: &CharacterDraft,
        check: &BardicKnowledgeCheck<'_>,
    ) -> Result<PlayResult, String> {
        self.resolve_bardic_knowledge_with_fate_mantle_checked(d, check)
            .map_err(Into::into)
    }

    /// Determines whether lore is known, not the actual lore or magic-item powers.
    pub fn bardic_knowledge_checked(
        &self,
        draft: &CharacterDraft,
        request: &BardicKnowledgeRequest,
    ) -> EngineResult<BardicKnowledgeResult> {
        self.bardic_knowledge_with_insight_checked(draft, request, 0)
    }

    pub fn bardic_knowledge(
        &self,
        draft: &CharacterDraft,
        request: &BardicKnowledgeRequest,
    ) -> Result<BardicKnowledgeResult, String> {
        self.bardic_knowledge_checked(draft, request)
            .map_err(Into::into)
    }

    /// Other insight is a separately adjudicated applicable source; it does not stack.
    pub fn bardic_knowledge_with_insight_checked(
        &self,
        draft: &CharacterDraft,
        request: &BardicKnowledgeRequest,
        other_insight: i32,
    ) -> EngineResult<BardicKnowledgeResult> {
        if draft.class_play.bard.bardic_knack_source.is_some() {
            return Err(EngineError::rule_failure(
                "Bardic Knack replaces Bardic Knowledge; an independent lore grant needs its own resolver",
            ));
        }
        if !(0..=1000).contains(&other_insight) {
            return Err(EngineError::invalid_input(
                "Supply a nonnegative bounded applicable insight bonus",
            ));
        }
        if !(1..=20).contains(&request.die) {
            return Err(EngineError::invalid_input(
                "Bardic knowledge requires an actual d20 roll from 1 to 20",
            ));
        }
        let level = crate::engine::effective_class_levels(self.pack(), draft)
            .iter()
            .find(|l| l.class_id.eq_ignore_ascii_case("Bard"))
            .map_or(0, |l| l.level);
        if level == 0 {
            return Err(EngineError::rule_failure(
                "Bardic knowledge requires a Bard level",
            ));
        }
        let snapshot = self.evaluate(draft);
        if !snapshot.is_available() {
            return Err(EngineError::rule_failure(snapshot.diagnostics.join("; ")));
        }
        let intelligence_modifier = (snapshot
            .stats
            .get("INT")
            .ok_data("Intelligence unavailable")?
            - 10)
            .div_euclid(2);
        // Rank synergy is not based on the skill's final check modifier.
        let history_ranks = if self
            .pack()
            .skills
            .values()
            .any(|skill| skill.name.eq_ignore_ascii_case("Knowledge (history)"))
        {
            self.actual_skill_ranks(draft, "Knowledge (history)")
                .into_engine()?
        } else {
            0.0
        };
        let history_synergy = if history_ranks >= 5.0 { 2 } else { 0 };
        let insight_bonus =
            other_insight.max(if self.selected_class_pair_feat(draft, "Obscure Lore") {
                4
            } else {
                0
            });
        let total = i64::from(request.die)
            + i64::from(level)
            + i64::from(intelligence_modifier)
            + i64::from(history_synergy)
            + i64::from(insight_bonus);
        Ok(BardicKnowledgeResult {
            bard_level: level,
            intelligence_modifier,
            history_synergy,
            insight_bonus,
            total,
            success: total >= i64::from(request.difficulty),
        })
    }

    pub fn bardic_knowledge_with_insight(
        &self,
        draft: &CharacterDraft,
        request: &BardicKnowledgeRequest,
        other_insight: i32,
    ) -> Result<BardicKnowledgeResult, String> {
        self.bardic_knowledge_with_insight_checked(draft, request, other_insight)
            .map_err(Into::into)
    }
}

impl Engine {
    /// Resolve one distraction using a GM-adjudicated DC, including any
    /// applicable equivalent spell level. Each separate distraction needs a
    /// separate check. Source: SRD Concentration, Check and Try Again.
    pub fn bard_concentration_check_checked(
        &self,
        d: &CharacterDraft,
        roll: u32,
        difficulty: u32,
        distraction: &str,
    ) -> EngineResult<PlayResult> {
        crate::combat::require_attention(d).into_engine()?;
        if !is_concentrating(&d.class_play) {
            return Err(EngineError::rule_failure(
                "No performance currently requires concentration",
            ));
        }
        if difficulty == 0 || distraction.trim().is_empty() || distraction.len() > 1000 {
            return Err(EngineError::invalid_input(
                "Record the distraction and its positive Concentration DC",
            ));
        }
        check_pending_injury_dc(&d.class_play, difficulty)?;
        let mut state = d.class_play.clone();
        let mut facts = Vec::new();
        let event_key = format!("performance-concentration:{}", d.class_play.revision);
        facts.extend(
            crate::weaken_heart::trigger_attempt(&mut state, "self", &event_key, distraction)
                .into_engine()?,
        );
        let repose = crate::repose::consume(d, &mut state, &event_key, &mut facts).into_engine()?;
        let granted_fate =
            crate::fate_granted::consume_concentration(d, &mut state, &event_key, roll, &mut facts)
                .into_engine()?;
        let mut context = d.clone();
        context.class_play = state.clone();
        let fate = self
            .consume_divine_mind_fate(
                &context,
                &mut state,
                crate::mantle_fate::DivineMindFateCheck {
                    recipient: "self",
                    roll: FateAuraRoll::PerformanceConcentration,
                    subject: "Performance Concentration",
                    die: roll,
                    event: &event_key,
                    save: None,
                },
                &mut facts,
            )
            .into_engine()?;
        let total = self
            .skill_check_total(&context, "Concentration", Some(roll), true)
            .into_engine()?
            + i64::from(fate)
            + i64::from(repose)
            + i64::from(granted_fate);
        let success = total >= i64::from(difficulty);
        if !state.bard.performance_injuries.is_empty() {
            state.bard.performance_injuries.remove(0);
        }
        if !success {
            clear_concentrating_performances(&mut state);
        }
        facts.extend([
            format!("Concentration {total} vs DC {difficulty}: {distraction}"),
            if success {
                "Concentration maintained; no extra performance action or bardic music use spent."
                    .into()
            } else {
                "Concentration broken; dependent performances end without refunding daily uses."
                    .into()
            },
        ]);
        finish_checked(state, success, facts)
    }

    pub fn bard_concentration_check(
        &self,
        d: &CharacterDraft,
        roll: u32,
        difficulty: u32,
        distraction: &str,
    ) -> Result<PlayResult, String> {
        self.bard_concentration_check_checked(d, roll, difficulty, distraction)
            .map_err(Into::into)
    }

    pub fn start_inspire_courage_checked(
        &self,
        d: &CharacterDraft,
        listeners: &[String],
        deaf_roll: Option<u32>,
    ) -> EngineResult<PlayResult> {
        let started = BardPerformanceEngine::new(self).start_performance_checked(
            d,
            &INSPIRE_COURAGE_SPEC,
            None,
            Some(COURAGE_PERFORMER_REQ),
            deaf_roll,
        )?;
        let mut heard = BTreeMap::new();
        for id in listeners {
            validate_hearing_listener_checked(&d.class_play, None, id, COURAGE_LISTENER_FILTER)?;
            heard.insert(id.clone(), None);
        }
        let mut state = d.class_play.clone();
        commit_music_start_checked(d, &mut state, &started, true)?;
        if !started.deafness_spoiled {
            if let Some(previous) = state.bard.courage.take() {
                state.bard.lingering_courage.push(previous);
            }
            state.bard.courage = Some(CouragePerformance {
                linger_seconds: started.linger_seconds,
                bonus: if started.level >= 20 {
                    4
                } else if started.level >= 14 {
                    3
                } else if started.level >= 8 {
                    2
                } else {
                    1
                },
                performing: true,
                listeners: heard,
            });
        }
        finish_checked(
            state,
            !started.deafness_spoiled,
            vec![if started.deafness_spoiled {
                "Deafness spoiled the performance; its daily use is spent.".into()
            } else {
                "Inspire Courage begun. Selected allies are confirmed to hear it; update listening when circumstances change.".into()
            }],
        )
    }

    pub fn start_inspire_courage(
        &self,
        d: &CharacterDraft,
        listeners: &[String],
        deaf_roll: Option<u32>,
    ) -> Result<PlayResult, String> {
        self.start_inspire_courage_checked(d, listeners, deaf_roll)
            .map_err(Into::into)
    }

    pub fn stop_inspire_courage_checked(&self, d: &CharacterDraft) -> EngineResult<PlayResult> {
        let mut state = d.class_play.clone();
        let now = state.scene.encounter.seconds;
        let p = state
            .bard
            .courage
            .as_mut()
            .ok_rule("No courage performance")?;
        if !p.performing {
            return Err(EngineError::rule_failure(
                "The performance has already stopped",
            ));
        }
        p.performing = false;
        let linger_seconds = p.linger_seconds;
        checked_time_add(now, linger_seconds, "Time overflow")?;
        for expiry in p.listeners.values_mut() {
            stamp_linger_checked(expiry, now, linger_seconds)?;
        }
        finish_checked(
            state,
            true,
            vec![
                "Performance stopped; current listeners retain courage for the performance's recorded lingering duration.".into(),
            ],
        )
    }

    pub fn stop_inspire_courage(&self, d: &CharacterDraft) -> Result<PlayResult, String> {
        self.stop_inspire_courage_checked(d).map_err(Into::into)
    }
}

/// Stop performances when their performer can no longer act. Preserve listener
/// deadlines already established by an earlier loss of hearing.
pub(crate) fn refresh_performances(state: &mut ClassPlay) {
    let ctx = RefreshContext::capture(state);
    crate::bard_greatness::refresh_with_context(state, &ctx);
    crate::bard_freedom::refresh(state);
    crate::bard_heroics::refresh_with_context(state, &ctx);
    let now = ctx.now;
    if let Some(performance) = &mut state.bard.courage {
        refresh_linger_window(
            &ctx,
            &mut performance.performing,
            performance.linger_seconds,
            &mut performance.listeners,
            false,
        );
    }
    if ctx.performer_incapacitated {
        clear_concentrating_performances(state);
        state.bard.countersong = None;
    }
    for performance in &mut state.bard.lingering_courage {
        performance
            .listeners
            .retain(|_, deadline| deadline.is_some_and(|until| until > now));
    }
    state
        .bard
        .lingering_courage
        .retain(|performance| !performance.listeners.is_empty());
    // Keep the exact round boundary available for an explicit continuation.
    // Effect queries still use strict deadlines, so this grants no extra round.
    if state.bard.competence.as_ref().is_some_and(|p| {
        p.maximum_until <= now
            || p.concentration_until < now
            || !competence_participants_eligible(state, &p.target)
    }) {
        state.bard.competence = None;
    }
    if state
        .bard
        .countersong
        .as_ref()
        .is_some_and(|p| p.maximum_until <= now || p.round_until < now)
    {
        state.bard.countersong = None;
    }
    if state
        .bard
        .fascinate
        .as_ref()
        .is_some_and(|p| p.maximum_until <= now || p.concentration_until < now)
    {
        state.bard.fascinate = None;
    }
    if let Some(mut performance) = state.bard.fascinate.take() {
        performance
            .targets
            .retain(|target| fascinate_participants_eligible(state, target));
        if !performance.targets.is_empty() {
            state.bard.fascinate = Some(performance);
        }
    }
    if !is_concentrating(state) {
        state.bard.performance_injuries.clear();
    }
}

fn competence_participants_eligible(state: &ClassPlay, target: &str) -> bool {
    crate::monk_actions::require_same_plane(state, "self", target).is_ok()
        && !crate::combat::condition(state, "self", "unconscious")
        && !crate::combat::condition(state, target, "unconscious")
        && state
            .scene
            .actors
            .get("self")
            .zip(state.scene.actors.get(target))
            .is_some_and(|(bard, ally)| {
                !bard.dead
                    && !bard.unconscious
                    && !ally.dead
                    && !ally.unconscious
                    && ally.allied
                    && target != "self"
                    && crate::targeting::distance(bard, ally) <= 30
                    && ally.path == TargetPath::Clear
            })
        && !crate::combat::deafened(state, target)
        && !crate::combat::condition(state, target, "blinded")
        && !crate::combat::condition(state, "self", "blinded")
        && !crate::combat::immune(state, target, BodyImmunity::MindAffecting)
}

/// An obvious threat ends fascination without granting successful-save immunity.
/// Other listeners require their own perception or threat adjudication.
pub(crate) fn break_fascination(state: &mut ClassPlay, target: &str, facts: &mut Vec<String>) {
    if let Some(performance) = &mut state.bard.fascinate {
        let previous = performance.targets.len();
        performance.targets.retain(|id| id != target);
        if performance.targets.len() != previous {
            facts.push(format!("{target}: fascination ended by an obvious threat"));
        }
        if performance.targets.is_empty() {
            state.bard.fascinate = None;
        }
    }
}

pub(crate) fn courage_bonus(d: &CharacterDraft, target: &str) -> i32 {
    if d.class_play.scene.actors.get(target).is_none_or(|a| a.dead)
        || crate::combat::immune(&d.class_play, target, BodyImmunity::MindAffecting)
    {
        return 0;
    }
    d.class_play
        .bard
        .courage
        .iter()
        .chain(d.class_play.bard.lingering_courage.iter())
        .filter(|p| {
            p.listeners.get(target).is_some_and(|until| {
                until.is_none() && p.performing
                    || until.is_some_and(|n| n > d.class_play.scene.encounter.seconds)
            })
        })
        .map(|p| p.bonus)
        .max()
        .unwrap_or(0)
}

impl Engine {
    pub fn update_courage_listener_checked(
        &self,
        d: &CharacterDraft,
        target: &str,
        hearing: bool,
    ) -> EngineResult<PlayResult> {
        if !d.class_play.scene.actors.contains_key(target) {
            return Err(EngineError::invalid_input("Unknown listener"));
        }
        let mut state = d.class_play.clone();
        let p = state
            .bard
            .courage
            .as_mut()
            .ok_rule("No courage performance")?;
        update_hearing_checked(
            &d.class_play,
            p.performing,
            p.linger_seconds,
            &mut p.listeners,
            target,
            if hearing {
                HearingTransition::StartOrResume
            } else {
                HearingTransition::Stop
            },
        )?;
        finish_checked(
            state,
            true,
            vec![
                "Listener updated; repeated loss-of-hearing updates do not extend the lingering effect.".into(),
            ],
        )
    }

    pub fn update_courage_listener(
        &self,
        d: &CharacterDraft,
        target: &str,
        hearing: bool,
    ) -> Result<PlayResult, String> {
        self.update_courage_listener_checked(d, target, hearing)
            .map_err(Into::into)
    }

    /// Only the increase over a morale bonus already included in the saved
    /// defense total is added; different morale sources do not stack.
    pub fn courage_spell_save_bonus_checked(
        &self,
        d: &CharacterDraft,
        target: &str,
        spell: &str,
        save: SaveKind,
    ) -> EngineResult<i32> {
        if save == SaveKind::None {
            return Ok(0);
        }
        let definition = find_spell(self, spell).ok_input("Unknown spell")?;
        if !definition
            .subschool
            .as_deref()
            .is_some_and(|s| s.eq_ignore_ascii_case("Charm"))
            && !definition
                .descriptors
                .iter()
                .any(|s| s.eq_ignore_ascii_case("Fear"))
        {
            return Ok(0);
        }
        let included = crate::feature_resolution::save_morale_component(d, target, save);
        let fear = definition
            .descriptors
            .iter()
            .any(|descriptor| descriptor.eq_ignore_ascii_case("Fear"));
        let bonus = courage_bonus(d, target).max(if fear {
            crate::paladin::courage_ally_bonus(d, target)
        } else {
            0
        });
        Ok((bonus - included).max(0))
    }

    pub fn courage_spell_save_bonus(
        &self,
        d: &CharacterDraft,
        target: &str,
        spell: &str,
        save: SaveKind,
    ) -> Result<i32, String> {
        self.courage_spell_save_bonus_checked(d, target, spell, save)
            .map_err(Into::into)
    }
}

impl Engine {
    pub fn start_inspire_competence_checked(
        &self,
        d: &CharacterDraft,
        target: &str,
        skill: &str,
        mutual_sight_and_hearing: bool,
    ) -> EngineResult<PlayResult> {
        self.start_inspire_competence_with_deafness_checked(
            d,
            target,
            skill,
            mutual_sight_and_hearing,
            None,
        )
    }

    pub fn start_inspire_competence(
        &self,
        d: &CharacterDraft,
        target: &str,
        skill: &str,
        mutual_sight_and_hearing: bool,
    ) -> Result<PlayResult, String> {
        self.start_inspire_competence_checked(d, target, skill, mutual_sight_and_hearing)
            .map_err(Into::into)
    }

    pub fn start_inspire_competence_with_deafness_checked(
        &self,
        d: &CharacterDraft,
        target: &str,
        skill: &str,
        mutual_sight_and_hearing: bool,
        deaf_roll: Option<u32>,
    ) -> EngineResult<PlayResult> {
        let started = BardPerformanceEngine::new(self).start_performance_checked(
            d,
            &INSPIRE_COMPETENCE_SPEC,
            None,
            None,
            deaf_roll,
        )?;
        if target == "self" || !mutual_sight_and_hearing {
            return Err(EngineError::rule_failure(
                "Choose another ally who sees and hears the bard and is visible to the bard",
            ));
        }
        let source = require_actor(&d.class_play, "self", "Register self first")?;
        let ally = d
            .class_play
            .scene
            .actors
            .get(target)
            .ok_input("Unknown ally")?;
        if !competence_participants_eligible(&d.class_play, target) {
            return Err(EngineError::rule_failure(
                "This ally cannot receive the mind-affecting performance or see and hear the bard",
            ));
        }
        if source.dead
            || source.unconscious
            || ally.dead
            || !ally.allied
            || crate::targeting::distance(source, ally) > 30
            || ally.path != TargetPath::Clear
        {
            return Err(EngineError::rule_failure(
                "A conscious bard and visible ally within 30 feet are required",
            ));
        }
        let definition = find_skill(self, skill).ok_input("Unknown skill")?;
        let mut state = d.class_play.clone();
        commit_music_start_checked(d, &mut state, &started, true)?;
        if started.deafness_spoiled {
            return finish_checked(
                state,
                false,
                vec![format!(
                    "Deafness spoiled Inspire Competence activation (percentile {:?}, failure on 1-20); standard action and daily bardic music use spent. No competence performance or ally skill bonus was created.",
                    deaf_roll
                )],
            );
        }
        state.bard.competence = Some(CompetencePerformance {
            target: target.into(),
            skill: definition.name.clone(),
            maximum_until: checked_time_add(started.now, 120, "Time overflow")?,
            concentration_until: checked_time_add(started.now, 6, "Time overflow")?,
        });
        finish_checked(
            state,
            true,
            vec![format!(
                "Inspire Competence started; deafness activation percentile {:?}. Maintain concentration each round, up to two minutes. The GM must confirm the chosen task can benefit from encouragement. The ally must see and hear the bard; the bard must see the ally. No hearing ability is granted to the performer.",
                deaf_roll
            )],
        )
    }

    pub fn start_inspire_competence_with_deafness(
        &self,
        d: &CharacterDraft,
        target: &str,
        skill: &str,
        mutual_sight_and_hearing: bool,
        deaf_roll: Option<u32>,
    ) -> Result<PlayResult, String> {
        self.start_inspire_competence_with_deafness_checked(
            d,
            target,
            skill,
            mutual_sight_and_hearing,
            deaf_roll,
        )
        .map_err(Into::into)
    }

    pub fn maintain_inspire_competence_checked(
        &self,
        d: &CharacterDraft,
        continue_performance: bool,
        mutual_sight_and_hearing: bool,
    ) -> EngineResult<PlayResult> {
        if continue_performance {
            require_action_gates_checked(d, true, true)?;
        }
        let mut state = d.class_play.clone();
        if !continue_performance {
            state.bard.competence = None;
            return finish_checked(state, true, vec!["Inspire Competence stopped.".into()]);
        }
        spend_music_start_checked(d, &mut state)?;
        let p = state
            .bard
            .competence
            .as_mut()
            .ok_rule("No Inspire Competence performance")?;
        if !mutual_sight_and_hearing {
            return Err(EngineError::rule_failure(
                "Performance expired or participants cannot see and hear each other",
            ));
        }
        let next_until = advance_concentration_round_checked(
            d.class_play.scene.encounter.seconds,
            p.concentration_until,
            p.maximum_until,
            false,
            "Performance expired or participants cannot see and hear each other",
        )?;
        let bard = require_actor(&d.class_play, "self", "Register self")?;
        let ally = d
            .class_play
            .scene
            .actors
            .get(&p.target)
            .ok_input("Unknown ally")?;
        if !competence_participants_eligible(&d.class_play, &p.target) {
            return Err(EngineError::rule_failure(
                "The ally can no longer receive this performance",
            ));
        }
        if bard.dead
            || bard.unconscious
            || ally.dead
            || crate::targeting::distance(bard, ally) > 30
            || ally.path != TargetPath::Clear
        {
            return Err(EngineError::rule_failure(
                "Performance requirements are not met",
            ));
        }
        p.concentration_until = next_until;
        finish_checked(
            state,
            true,
            vec!["Standard action spent maintaining Inspire Competence for this round.".into()],
        )
    }

    pub fn maintain_inspire_competence(
        &self,
        d: &CharacterDraft,
        continue_performance: bool,
        mutual_sight_and_hearing: bool,
    ) -> Result<PlayResult, String> {
        self.maintain_inspire_competence_checked(d, continue_performance, mutual_sight_and_hearing)
            .map_err(Into::into)
    }

    pub fn inspired_ally_skill_total_checked(
        &self,
        d: &CharacterDraft,
        target: &str,
        skill: &str,
        roll: u32,
        base_bonus: i32,
        included_competence: u32,
    ) -> EngineResult<i64> {
        require_injuries_resolved_checked(&d.class_play)?;
        if !(1..=20).contains(&roll) || included_competence > 100 {
            return Err(EngineError::invalid_input(
                "Invalid skill roll or competence component",
            ));
        }
        let p = d
            .class_play
            .bard
            .competence
            .as_ref()
            .ok_rule("No Inspire Competence performance")?;
        let now = d.class_play.scene.encounter.seconds;
        if p.target != target
            || !p.skill.eq_ignore_ascii_case(skill)
            || now >= p.concentration_until
            || now >= p.maximum_until
        {
            return Err(EngineError::rule_failure(
                "This target and skill have no active inspiration",
            ));
        }
        if !competence_participants_eligible(&d.class_play, target) {
            return Err(EngineError::rule_failure(
                "The ally can no longer receive this performance",
            ));
        }
        Ok(i64::from(roll)
            + i64::from(base_bonus)
            + i64::from((2 - included_competence as i32).max(0))
            - i64::from(
                crate::spellthief::cursed_blow_penalty(&d.class_play, target)
                    + crate::hexblade::curse_penalty(&d.class_play, target),
            ))
    }

    pub fn inspired_ally_skill_total(
        &self,
        d: &CharacterDraft,
        target: &str,
        skill: &str,
        roll: u32,
        base_bonus: i32,
        included_competence: u32,
    ) -> Result<i64, String> {
        self.inspired_ally_skill_total_checked(
            d,
            target,
            skill,
            roll,
            base_bonus,
            included_competence,
        )
        .map_err(Into::into)
    }
}

pub(crate) fn music_performing(d: &CharacterDraft) -> bool {
    if d.class_play.bard.greatness.iter().any(|p| p.performing)
        || d.class_play.bard.song_of_freedom.is_some()
        || d.class_play.bard.heroics.iter().any(|p| p.performing)
    {
        return true;
    }
    let now = d.class_play.scene.encounter.seconds;
    // At a continuation boundary the performer must either maintain or stop.
    // Effect durations remain strict; this does not grant an extra round.
    d.class_play
        .bard
        .fascinate
        .as_ref()
        .is_some_and(|p| p.concentration_until >= now && p.maximum_until > now)
        || d.class_play
            .bard
            .countersong
            .as_ref()
            .is_some_and(|p| p.round_until >= now && p.maximum_until > now)
        || d.class_play
            .bard
            .courage
            .as_ref()
            .is_some_and(|p| p.performing)
        || d.class_play
            .bard
            .competence
            .as_ref()
            .is_some_and(|p| p.concentration_until >= now && p.maximum_until > now)
}

impl Engine {
    pub fn countersong_round_checked(
        &self,
        d: &CharacterDraft,
        skill: &str,
        roll: u32,
        listeners: &[String],
        start: bool,
    ) -> EngineResult<PlayResult> {
        self.countersong_round_with_deafness_checked(d, skill, roll, listeners, start, None)
    }

    pub fn countersong_round(
        &self,
        d: &CharacterDraft,
        skill: &str,
        roll: u32,
        listeners: &[String],
        start: bool,
    ) -> Result<PlayResult, String> {
        self.countersong_round_checked(d, skill, roll, listeners, start)
            .map_err(Into::into)
    }

    pub fn countersong_round_with_deafness_checked(
        &self,
        d: &CharacterDraft,
        skill: &str,
        roll: u32,
        listeners: &[String],
        start: bool,
        deaf_roll: Option<u32>,
    ) -> EngineResult<PlayResult> {
        let perf = BardPerformanceEngine::new(self);
        require_action_gates_checked(d, false, true)?;
        perf.require_qualification_checked(d, &COUNTERSONG_SPEC, Some(skill))?;
        let source = require_performer_eligible_checked(&d.class_play, COUNTERSONG_PERFORMER_REQ)?;
        if listeners.len() > 100
            || listeners.iter().collect::<BTreeSet<_>>().len() != listeners.len()
        {
            return Err(EngineError::invalid_input(
                "Supply at most 100 distinct actual listeners",
            ));
        }
        let failed = if start {
            check_deafness_activation_checked(&d.class_play, COUNTERSONG_SPEC.deafness, deaf_roll)?
        } else if deaf_roll.is_some() {
            return Err(EngineError::invalid_input(
                "Supply a deafness percentile only when starting a new Countersong while deaf; continuing a performance does not reroll its original activation",
            ));
        } else {
            false
        };
        for target in listeners {
            validate_hearing_listener_checked(
                &d.class_play,
                Some(source),
                target,
                COUNTERSONG_LISTENER_FILTER,
            )?;
        }
        let total = self
            .skill_check_total(d, skill, Some(roll), false)
            .into_engine()?;
        let now = d.class_play.scene.encounter.seconds;
        let mut state = d.class_play.clone();
        let maximum = if start {
            spend_music_start_checked(d, &mut state)?;
            require_no_active_performance_checked(d, &COUNTERSONG_SPEC)?;
            let spent = perf.check_daily_music_use_checked(d, &COUNTERSONG_SPEC)?;
            consume_daily_music_use(&mut state, spent);
            checked_time_add(now, 60, "Time overflow")?
        } else {
            let p = state
                .bard
                .countersong
                .as_ref()
                .ok_rule("No countersong to continue")?;
            if now >= p.maximum_until || now != p.round_until {
                return Err(EngineError::rule_failure(
                    "Continue once at the next round boundary, before expiration",
                ));
            }
            p.maximum_until
        };
        if failed {
            state.bard.countersong = None;
            return finish_checked(
                state,
                false,
                vec![format!(
                    "Deafness spoiled this Countersong activation (percentile {:?}, failure on 1-20). Its standard action and one daily bardic music use remain spent. No performance, replacement saving throw or listener benefit was created.",
                    deaf_roll
                )],
            );
        }
        state.bard.countersong = Some(CountersongPerformance {
            perform_skill: skill.into(),
            check_total: total,
            round_until: checked_time_add(now, 6, "Time overflow")?.min(maximum),
            maximum_until: maximum,
            listeners: listeners.to_vec(),
        });
        finish_checked(
            state,
            true,
            vec![format!(
                "Countersong Perform total {total}; use this round against sonic or language-dependent magical effects that allow saves. Deafness activation percentile {:?}; a successful deaf performer can benefit actual hearing listeners, but does not gain hearing or benefit while personally deaf.",
                deaf_roll
            )],
        )
    }

    pub fn countersong_round_with_deafness(
        &self,
        d: &CharacterDraft,
        skill: &str,
        roll: u32,
        listeners: &[String],
        start: bool,
        deaf_roll: Option<u32>,
    ) -> Result<PlayResult, String> {
        self.countersong_round_with_deafness_checked(d, skill, roll, listeners, start, deaf_roll)
            .map_err(Into::into)
    }

    pub fn countersong_save_total(
        &self,
        d: &CharacterDraft,
        target: &str,
        spell: &str,
    ) -> Option<i64> {
        crate::monk_actions::require_same_plane(&d.class_play, "self", target).ok()?;
        let p = d.class_play.bard.countersong.as_ref()?;
        let now = d.class_play.scene.encounter.seconds;
        if now >= p.round_until
            || now >= p.maximum_until
            || !p.listeners.iter().any(|id| id == target)
        {
            return None;
        }
        let source = d.class_play.scene.actors.get("self")?;
        let actor = d.class_play.scene.actors.get(target)?;
        if performer_incapacitated(&d.class_play)
            || actor.dead
            || crate::targeting::distance(source, actor) > 30
            || crate::combat::deafened(&d.class_play, target)
        {
            return None;
        }
        find_spell(self, spell)?
            .descriptors
            .iter()
            .any(|s| {
                s.eq_ignore_ascii_case("Sonic")
                    || s.eq_ignore_ascii_case("Language-Dependent")
                    || s.eq_ignore_ascii_case("Language Dependent")
            })
            .then_some(p.check_total)
    }

    /// An already affected listener uses the Perform total, without a new die
    /// or their saving throw modifiers, for this additional saving throw.
    pub fn countersong_retry_effect_checked(
        &self,
        d: &CharacterDraft,
        target: &str,
        casting: &str,
    ) -> EngineResult<PlayResult> {
        let cast = d
            .class_play
            .scene
            .cast_effects
            .get(casting)
            .ok_input("Unknown original casting")?;
        let defense = cast
            .defense
            .as_ref()
            .ok_evidence("Original saving throw unavailable")?;
        if defense.save == SaveKind::None {
            return Err(EngineError::rule_failure(
                "Countersong cannot counter an effect that allows no saving throw",
            ));
        }
        let mettle = crate::hexblade::mettle_active(d, target)
            && matches!(defense.save, SaveKind::Fortitude | SaveKind::Will)
            && matches!(defense.on_save, SaveEffect::Half | SaveEffect::Partial);
        if defense.on_save != SaveEffect::Negates && !mettle {
            return Err(EngineError::needs_ruling(
                "Countersong retry for a partial or half-save ongoing effect needs its original successful-save effect resolver; it cannot erase the whole effect",
            ));
        }
        if !has_active_casting_effect(&d.class_play, casting, target) {
            return Err(EngineError::rule_failure(
                "No ongoing effect from this casting affects this listener",
            ));
        }
        let total = self
            .countersong_save_total(d, target, &cast.spell)
            .ok_rule(
                "This ongoing effect or listener does not qualify for the current countersong",
            )?;
        let round_until = d
            .class_play
            .bard
            .countersong
            .as_ref()
            .ok_rule("No countersong")?
            .round_until;
        if d.class_play
            .bard
            .countersong_retries
            .get(casting)
            .and_then(|m| m.get(target))
            .copied()
            == Some(round_until)
        {
            return Err(EngineError::rule_failure(
                "This listener already retried this effect during the current countersong round",
            ));
        }
        let saved = total >= i64::from(cast.save_dc);
        let mut state = d.class_play.clone();
        state
            .bard
            .countersong_retries
            .entry(casting.into())
            .or_default()
            .insert(target.into(), round_until);
        if saved {
            crate::spellthief_effect::end_source_target_effects(&mut state, casting, target);
        }
        let mut facts = vec![format!(
            "Countersong ongoing-effect save: Perform {total} vs original DC {}; saved {saved}. No new d20 or recipient save modifiers; only this recipient's negated source ends.",
            cast.save_dc
        )];
        if saved && mettle {
            facts.push("Hexblade Mettle negates the lesser ongoing Fortitude/Will effect after this successful Countersong-granted saving throw. The Perform total replaces the save total; it does not replace the listener's Mettle eligibility.".into());
        }
        state
            .scene
            .cast_effects
            .get_mut(casting)
            .ok_rule("Original countersong target casting disappeared")?
            .resolved
            .insert(
                format!("countersong:{round_until}:{target}"),
                DefenseOutcome {
                    resisted: false,
                    saved: Some(saved),
                    damage: None,
                    effect: if saved {
                        "negated".into()
                    } else {
                        "full".into()
                    },
                    facts: facts.clone(),
                },
            );
        finish_checked(state, saved, facts)
    }

    pub fn countersong_retry_effect(
        &self,
        d: &CharacterDraft,
        target: &str,
        casting: &str,
    ) -> Result<PlayResult, String> {
        self.countersong_retry_effect_checked(d, target, casting)
            .map_err(Into::into)
    }

    pub fn stop_countersong_checked(&self, d: &CharacterDraft) -> EngineResult<PlayResult> {
        if d.class_play.bard.countersong.is_none() {
            return Err(EngineError::rule_failure("No countersong"));
        }
        let mut state = d.class_play.clone();
        state.bard.countersong = None;
        finish_checked(
            state,
            true,
            vec!["Countersong stopped; it has no lingering protection.".into()],
        )
    }

    pub fn stop_countersong(&self, d: &CharacterDraft) -> Result<PlayResult, String> {
        self.stop_countersong_checked(d).map_err(Into::into)
    }
}

struct FascinateResolveContext<'a> {
    draft: &'a CharacterDraft,
    request: &'a FascinateRequest,
    caster_level: u32,
    perform_dc: i64,
    now: u64,
}

impl Engine {
    fn validate_fascinate_targets_checked(
        d: &CharacterDraft,
        source: &SceneActor,
        will_rolls: &BTreeMap<String, u32>,
        now: u64,
    ) -> EngineResult<()> {
        for (id, roll) in will_rolls {
            require_same_plane_checked(&d.class_play, "self", id)?;
            let actor = d
                .class_play
                .scene
                .actors
                .get(id)
                .ok_input("Unknown Fascinate target")?;
            if id == "self"
                || actor.dead
                || actor.unconscious
                || crate::targeting::distance(source, actor) > 90
                || actor.path != TargetPath::Clear
                || crate::combat::blinded(&d.class_play, id)
                || crate::combat::deafened(&d.class_play, id)
                || !(1..=20).contains(roll)
            {
                return Err(EngineError::rule_failure(
                    "Fascinate targets must actually see and hear the bard within 90 feet and have valid save inputs",
                ));
            }
            if d.class_play
                .bard
                .fascinate_immunity
                .get(id)
                .is_some_and(|until| *until > now)
            {
                return Err(EngineError::rule_failure(
                    "A selected target has successful-save Fascinate immunity",
                ));
            }
        }
        Ok(())
    }

    fn resolve_fascinate_target_checked(
        &self,
        ctx: &FascinateResolveContext<'_>,
        state: &mut ClassPlay,
        id: &str,
        roll: u32,
        targets: &mut Vec<String>,
        facts: &mut Vec<String>,
    ) -> EngineResult<()> {
        if crate::combat::immune(state, id, BodyImmunity::MindAffecting) {
            facts.push(format!("{id}: immune to mind-affecting effects"));
            return Ok(());
        }
        let resistance = ctx
            .draft
            .class_play
            .scene
            .defenses
            .get(id)
            .ok_evidence("Record target defenses")?
            .spell_resistance;
        if resistance > 0 {
            let penetration = ctx
                .request
                .penetration_rolls
                .get(id)
                .copied()
                .filter(|n| (1..=20).contains(n))
                .ok_input("Supply a caster-level d20 for each target with spell resistance")?;
            let check = u64::from(penetration) + u64::from(ctx.caster_level);
            facts.push(format!(
                "{id}: caster-level check {check} vs spell resistance {resistance}"
            ));
            if check < u64::from(resistance) {
                facts.push(format!("{id}: spell resistance prevented Fascinate"));
                return Ok(());
            }
        }
        let bonus = self
            .effective_save_bonus(ctx.draft, id, SaveKind::Will)
            .into_engine()?;
        let saved = crate::feature_resolution::saving_throw_succeeds(
            ctx.draft,
            id,
            roll,
            bonus,
            ctx.perform_dc,
        );
        if saved {
            state.bard.fascinate_immunity.insert(
                id.into(),
                checked_time_add(ctx.now, 86400, "Time overflow")?,
            );
        } else {
            targets.push(id.into());
        }
        facts.push(format!(
            "{id}: Will {roll} + {bonus} vs Perform DC {}; saved {saved}",
            ctx.perform_dc
        ));
        Ok(())
    }

    pub fn start_fascinate_checked(
        &self,
        d: &CharacterDraft,
        r: &FascinateRequest,
    ) -> EngineResult<PlayResult> {
        self.start_fascinate_with_deafness_checked(d, r, None)
    }

    pub fn start_fascinate(
        &self,
        d: &CharacterDraft,
        r: &FascinateRequest,
    ) -> Result<PlayResult, String> {
        self.start_fascinate_checked(d, r).map_err(Into::into)
    }

    pub fn start_fascinate_with_deafness_checked(
        &self,
        d: &CharacterDraft,
        r: &FascinateRequest,
        deaf_roll: Option<u32>,
    ) -> EngineResult<PlayResult> {
        let started = BardPerformanceEngine::new(self).start_performance_checked(
            d,
            &FASCINATE_SPEC,
            Some(&r.perform_skill),
            Some(FASCINATE_PERFORMER_REQ),
            deaf_roll,
        )?;
        if !r.peaceful_and_mutually_visible {
            return Err(EngineError::rule_failure(
                "Choose eligible attentive targets in a peaceful scene, within the level-based limit",
            ));
        }
        check_target_limit_checked(
            &FASCINATE_SPEC,
            started.level,
            r.will_rolls.len(),
            "Choose eligible attentive targets in a peaceful scene, within the level-based limit",
        )?;
        let source = require_actor(&d.class_play, "self", "Register self")?;
        let total = self
            .skill_check_total(d, &r.perform_skill, Some(r.perform_roll), false)
            .into_engine()?;
        let (base_cl, caster_level) = music_sla_caster_level_checked(
            d,
            "Fascinate caster level overflow",
            "Negative Fascinate caster level",
        )?;
        Self::validate_fascinate_targets_checked(d, source, &r.will_rolls, started.now)?;
        let mut state = d.class_play.clone();
        commit_music_start_checked(d, &mut state, &started, true)?;
        if started.deafness_spoiled {
            return finish_checked(
                state,
                false,
                vec![format!(
                    "Deafness spoiled Fascinate activation (percentile {:?}, failure on 1-20). Standard action and one daily music use spent; no target SR/save resolved, fascination or successful-save immunity created.",
                    deaf_roll
                )],
            );
        }
        let mut targets = Vec::new();
        let mut facts = vec![format!(
            "Fascinate deafness activation percentile {:?}; target hearing and sight remain required. Native caster-level baseline after negative levels {base_cl}; current Hamper Magic applied once, effective CL {caster_level}. Perform DC and the printed Bard-level duration are unchanged.",
            deaf_roll
        )];
        let ctx = FascinateResolveContext {
            draft: d,
            request: r,
            caster_level,
            perform_dc: total,
            now: started.now,
        };
        for (id, roll) in &r.will_rolls {
            self.resolve_fascinate_target_checked(
                &ctx,
                &mut state,
                id,
                *roll,
                &mut targets,
                &mut facts,
            )?;
        }
        state.bard.fascinate = Some(FascinatePerformance {
            targets,
            maximum_until: checked_time_add(
                started.now,
                u64::from(started.level) * 6,
                "Time overflow",
            )?,
            concentration_until: checked_time_add(started.now, 6, "Time overflow")?,
        });
        finish_checked(state, true, facts)
    }

    pub fn start_fascinate_with_deafness(
        &self,
        d: &CharacterDraft,
        r: &FascinateRequest,
        deaf_roll: Option<u32>,
    ) -> Result<PlayResult, String> {
        self.start_fascinate_with_deafness_checked(d, r, deaf_roll)
            .map_err(Into::into)
    }

    pub fn maintain_fascinate_checked(
        &self,
        d: &CharacterDraft,
        continue_performance: bool,
        obvious_threat: bool,
    ) -> EngineResult<PlayResult> {
        if continue_performance && !obvious_threat {
            require_action_gates_checked(d, true, true)?;
        }
        let mut state = d.class_play.clone();
        if !continue_performance || obvious_threat {
            state.bard.fascinate = None;
            return finish_checked(
                state,
                true,
                vec!["Fascinate ended; obvious threats break the effect without a save.".into()],
            );
        }
        spend_music_start_checked(d, &mut state)?;
        let now = state.scene.encounter.seconds;
        let p = state
            .bard
            .fascinate
            .as_mut()
            .ok_rule("No Fascinate performance")?;
        let next_until = advance_concentration_round_checked(
            now,
            p.concentration_until,
            p.maximum_until,
            false,
            "Fascinate expired",
        )?;
        require_performer_eligible_checked(
            &d.class_play,
            PerformerRequirement::Conscious {
                missing_err: "Register self",
                incapacitated_err: "The bard cannot maintain concentration",
            },
        )?;
        p.targets
            .retain(|id| fascinate_participants_eligible(&d.class_play, id));
        p.concentration_until = next_until;
        finish_checked(
            state,
            true,
            vec!["Fascinate concentration maintained for this round.".into()],
        )
    }

    pub fn maintain_fascinate(
        &self,
        d: &CharacterDraft,
        continue_performance: bool,
        obvious_threat: bool,
    ) -> Result<PlayResult, String> {
        self.maintain_fascinate_checked(d, continue_performance, obvious_threat)
            .map_err(Into::into)
    }
}

pub(crate) fn fascinated(d: &CharacterDraft, target: &str) -> bool {
    d.class_play.bard.fascinate.as_ref().is_some_and(|p| {
        p.concentration_until > d.class_play.scene.encounter.seconds
            && p.maximum_until > d.class_play.scene.encounter.seconds
            && p.targets.iter().any(|id| id == target)
    }) && fascinate_participants_eligible(&d.class_play, target)
}

/// The combined Suggestion action may renew the concentrating performance at
/// the exact maintenance boundary, just as the dedicated maintenance operation.
/// This does not extend passive fascination or permit a missed round to resume.
fn fascinated_for_suggestion(d: &CharacterDraft, target: &str) -> bool {
    fascinated(d, target)
        || d.class_play
            .combat
            .tactics
            .reactive_actions
            .as_ref()
            .is_some_and(|turn| turn.own_turn_open)
            && d.class_play
                .bard
                .fascinate
                .as_ref()
                .is_some_and(|performance| {
                    performance.concentration_until == d.class_play.scene.encounter.seconds
                        && performance.maximum_until > d.class_play.scene.encounter.seconds
                        && performance.targets.iter().any(|id| id == target)
                })
            && fascinate_participants_eligible(&d.class_play, target)
}

impl Engine {
    /// A potential threat permits a fresh save against a fresh Perform check;
    /// an obvious threat must instead end Fascinate without a roll.
    pub fn fascinate_potential_threat_checked(
        &self,
        d: &CharacterDraft,
        skill: &str,
        roll: u32,
        saves: &BTreeMap<String, u32>,
    ) -> EngineResult<PlayResult> {
        crate::combat::require_patient_attention(d).into_engine()?;
        crate::combat::require_attention(d).into_engine()?;
        require_injuries_resolved_checked(&d.class_play)?;
        if performer_incapacitated(&d.class_play) || crate::combat::blinded(&d.class_play, "self") {
            return Err(EngineError::rule_failure(
                "A capable bard who can see the fascinated audience is required for a fresh threat-response Perform check",
            ));
        }
        let performer = require_actor(&d.class_play, "self", "Register the actual performer")?;
        let p = d
            .class_play
            .bard
            .fascinate
            .as_ref()
            .ok_rule("No Fascinate performance")?;
        let now = d.class_play.scene.encounter.seconds;
        if now >= p.concentration_until || now >= p.maximum_until {
            return Err(EngineError::rule_failure("Fascinate expired"));
        }
        if !self.bard_perform_qualification_checked(d, Some(skill), 3.0)? {
            return Err(EngineError::rule_failure(
                "Choose a qualifying Perform skill",
            ));
        }
        if p.targets.len() != saves.len() || p.targets.iter().any(|id| !saves.contains_key(id)) {
            return Err(EngineError::invalid_input(
                "Supply a save for every currently fascinated target",
            ));
        }
        for target in &p.targets {
            require_same_plane_checked(&d.class_play, "self", target)?;
            let actor = d
                .class_play
                .scene
                .actors
                .get(target)
                .ok_input("Unknown fascinated audience member")?;
            if actor.dead
                || actor.unconscious
                || crate::targeting::distance(performer, actor) > 90
                || actor.path != TargetPath::Clear
                || crate::combat::blinded(&d.class_play, target)
                || crate::combat::deafened(&d.class_play, target)
            {
                return Err(EngineError::rule_failure(
                    "Reconcile the existing Fascinate audience: a fresh threat-response save requires actual mutual sight, hearing, attention and range",
                ));
            }
        }
        let dc = self
            .skill_check_total(d, skill, Some(roll), false)
            .into_engine()?;
        let mut state = d.class_play.clone();
        let mut freed = Vec::new();
        let mut facts = Vec::new();
        for (target, die) in saves {
            if !(1..=20).contains(die) {
                return Err(EngineError::invalid_input("Supply a d20 roll from 1 to 20"));
            }
            let bonus = self
                .effective_save_bonus(d, target, SaveKind::Will)
                .into_engine()?;
            let saved =
                crate::feature_resolution::saving_throw_succeeds(d, target, *die, bonus, dc);
            if saved {
                freed.push(target.clone());
                state.bard.fascinate_immunity.insert(
                    target.clone(),
                    checked_time_add(now, 86400, "Time overflow")?,
                );
            }
            facts.push(format!(
                "Potential threat: {target} Will {die} + {bonus} vs new Perform DC {dc}; saved {saved}"
            ));
        }
        state
            .bard
            .fascinate
            .as_mut()
            .ok_rule("No active Fascinate performance")?
            .targets
            .retain(|id| !freed.contains(id));
        finish_checked(state, true, facts)
    }

    pub fn fascinate_potential_threat(
        &self,
        d: &CharacterDraft,
        skill: &str,
        roll: u32,
        saves: &BTreeMap<String, u32>,
    ) -> Result<PlayResult, String> {
        self.fascinate_potential_threat_checked(d, skill, roll, saves)
            .map_err(Into::into)
    }
}

struct SuggestionDeliveryContext<'a> {
    draft: &'a CharacterDraft,
    request: &'a BardSuggestionRequest,
    lowered_targets: &'a BTreeSet<String>,
    level: u32,
    base_cl: u32,
    caster_level: u32,
    dc: i32,
    duration: u64,
    expires: u64,
}

struct DispelDeliveryCheck<'a> {
    caster: &'a str,
    maximum: i32,
    caster_level: i32,
    dc: i64,
    own: bool,
}

impl Engine {
    fn apply_suggestion_target_checked(
        &self,
        ctx: &SuggestionDeliveryContext<'_>,
        state: &mut ClassPlay,
        target: &str,
        input: &SuggestionTarget,
        facts: &mut Vec<String>,
    ) -> EngineResult<()> {
        if crate::combat::immune(state, target, BodyImmunity::MindAffecting) {
            facts.push(format!("{target}: immune"));
            return Ok(());
        }
        let sr = self
            .encounter_spell_defenses(ctx.draft, target)
            .into_engine()?
            .spell_resistance;
        let protection = self
            .encounter_protections(ctx.draft, target)
            .into_engine()?;
        let lowered = crate::spell_resistance::lowered(
            ctx.draft,
            target,
            ctx.lowered_targets.contains(target),
        )
        .into_engine()?;
        if protection.spell_immunity && !lowered {
            facts.push(format!(
                "{target}: SR-style spell immunity stopped Suggestion"
            ));
            return Ok(());
        }
        if sr > 0 && !lowered {
            let die = input
                .penetration_roll
                .filter(|n| (1..=20).contains(n))
                .ok_input("Supply a caster-level penetration d20")?;
            if u64::from(die) + u64::from(ctx.caster_level) < u64::from(sr) {
                facts.push(format!(
                    "{target}: spell resistance stopped Suggestion (caster level {})",
                    ctx.caster_level
                ));
                return Ok(());
            }
        }
        if lowered {
            facts.push(format!("{target}: supplied actual lowered-resistance fact bypasses the initial SR check; resolve the one pending restored-SR check when resistance returns against the ongoing suggestion."));
        }
        let bonus = self
            .effective_save_bonus(ctx.draft, target, SaveKind::Will)
            .into_engine()?
            - input.reasonable_save_penalty as i32;
        let saved = crate::feature_resolution::saving_throw_succeeds(
            ctx.draft,
            target,
            input.will_roll,
            bonus,
            i64::from(ctx.dc),
        );
        if !saved {
            let key = format!(
                "suggestion-{}-{}",
                state.revision,
                state.bard.bard_suggestions.len()
            );
            state.bard.bard_suggestion_sources.insert(
                key.clone(),
                BardSuggestionSource {
                    target: target.into(),
                    started: state.scene.encounter.seconds,
                    bard_level: ctx.level,
                    native_hit_dice: ctx.draft.total_level(),
                    baseline_caster_level: ctx.base_cl,
                    caster_level: ctx.caster_level,
                    save_dc: ctx.dc,
                    mass: ctx.request.mass,
                    duration_seconds: ctx.duration,
                    expires: ctx.expires,
                    hamper: ctx
                        .draft
                        .class_play
                        .martial_stealth
                        .hampered_magic
                        .get("self")
                        .filter(|effect| {
                            effect.expires > ctx.draft.class_play.scene.encounter.seconds
                        })
                        .cloned(),
                },
            );
            state.bard.bard_suggestions.insert(
                key,
                BardSuggestion {
                    resistance: Some(SuggestionResistance {
                        caster_level: ctx.caster_level,
                        lowered_on_delivery: lowered,
                        resisted: if lowered { None } else { Some(false) },
                        die: if sr > 0 && !lowered {
                            input.penetration_roll
                        } else {
                            None
                        },
                    }),
                    target: target.into(),
                    instruction: ctx.request.instruction.clone(),
                    expires: ctx.expires,
                    completed: false,
                },
            );
        }
        facts.push(format!(
            "{target}: Suggestion Will {} + {bonus} vs DC {}; saved {saved}",
            input.will_roll, ctx.dc
        ));
        Ok(())
    }

    pub fn bard_suggestion_checked(
        &self,
        d: &CharacterDraft,
        r: &BardSuggestionRequest,
    ) -> EngineResult<PlayResult> {
        self.bard_suggestion_with_lowered_sr_checked(d, r, &BTreeSet::new())
    }

    pub fn bard_suggestion(
        &self,
        d: &CharacterDraft,
        r: &BardSuggestionRequest,
    ) -> Result<PlayResult, String> {
        self.bard_suggestion_checked(d, r).map_err(Into::into)
    }

    pub fn require_bard_suggestion_history_edit_checked(
        &self,
        before: &CharacterDraft,
        after: &CharacterDraft,
    ) -> EngineResult<()> {
        if before.class_play.bard.bard_suggestion_suppressions
            != after.class_play.bard.bard_suggestion_suppressions
        {
            return Err(EngineError::rule_failure(
                "Use source-specific Bard Suggestion suppression operations instead of rewriting current suppression evidence",
            ));
        }
        if before.class_play.bard.bard_suggestion_sources
            != after.class_play.bard.bard_suggestion_sources
            || before.class_play.bard.bard_suggestions != after.class_play.bard.bard_suggestions
        {
            return Err(EngineError::rule_failure(
                "Use actual Bard Suggestion delivery, resistance and task-completion operations instead of rewriting original parameters or task state",
            ));
        }
        Ok(())
    }

    pub fn require_bard_suggestion_history_edit(
        &self,
        before: &CharacterDraft,
        after: &CharacterDraft,
    ) -> Result<(), String> {
        self.require_bard_suggestion_history_edit_checked(before, after)
            .map_err(Into::into)
    }

    pub fn bard_suggestion_with_lowered_sr_checked(
        &self,
        d: &CharacterDraft,
        r: &BardSuggestionRequest,
        lowered_targets: &BTreeSet<String>,
    ) -> EngineResult<PlayResult> {
        self.bard_suggestion_with_context_checked(d, r, lowered_targets, None)
    }

    pub fn bard_suggestion_with_lowered_sr(
        &self,
        d: &CharacterDraft,
        r: &BardSuggestionRequest,
        lowered_targets: &BTreeSet<String>,
    ) -> Result<PlayResult, String> {
        self.bard_suggestion_with_lowered_sr_checked(d, r, lowered_targets)
            .map_err(Into::into)
    }

    pub fn bard_suggestion_with_context_checked(
        &self,
        d: &CharacterDraft,
        r: &BardSuggestionRequest,
        lowered_targets: &BTreeSet<String>,
        deaf_roll: Option<u32>,
    ) -> EngineResult<PlayResult> {
        if lowered_targets
            .iter()
            .any(|target| !r.targets.contains_key(target))
        {
            return Err(EngineError::invalid_input(
                "Lowered SR facts must belong to selected Suggestion recipients",
            ));
        }
        let spec = if r.mass {
            &MASS_SUGGESTION_SPEC
        } else {
            &SUGGESTION_SPEC
        };
        let started = BardPerformanceEngine::new(self)
            .start_performance_checked(d, spec, None, None, deaf_roll)?;
        if r.instruction.trim().is_empty()
            || r.instruction.len() > 2000
            || !r.reasonable_and_not_obviously_harmful
        {
            return Err(EngineError::invalid_input(
                "Supply a reasonable, non-harmful suggestion of one or two sentences",
            ));
        }
        if r.targets.is_empty() || (!r.mass && r.targets.len() != 1) {
            return Err(EngineError::invalid_input(
                "Choose one fascinated target, or use Mass Suggestion",
            ));
        }
        for (target, input) in &r.targets {
            if !fascinated_for_suggestion(d, target)
                || !input.understands_language
                || !(1..=20).contains(&input.will_roll)
                || input.reasonable_save_penalty > 2
            {
                return Err(EngineError::rule_failure(
                    "Targets must have current Fascinate or its exact tracked own-turn maintenance boundary, understand the language, and have valid save inputs",
                ));
            }
        }
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(EngineError::rule_failure(snapshot.diagnostics.join("; ")));
        }
        let charisma = *snapshot.stats.get("CHA").ok_data("Charisma unavailable")?;
        let dc = 10 + (started.level / 2) as i32 + (charisma - 10).div_euclid(2);
        let (base_cl, caster_level) = music_sla_caster_level_checked(
            d,
            "Suggestion caster level overflow",
            "Negative Suggestion caster level",
        )?;
        let mut state = d.class_play.clone();
        let duration = u64::from(caster_level)
            .checked_mul(3600)
            .ok_overflow("Suggestion duration overflow")?;
        let expires = checked_time_add(
            state.scene.encounter.seconds,
            duration,
            "Suggestion expiration overflow",
        )?;
        let mut facts = vec![format!(
            "Suggestion native caster-level baseline after negative levels {base_cl}; current Hamper Magic applied once, effective CL {caster_level}. Printed Bard-level save DC remains {dc}; equivalent Suggestion duration {duration} seconds, expires at second {expires} or actual task completion. Successful effects retain captured parameters for later resistance and expiration."
        )];
        spend_music_start_checked(d, &mut state)?;
        if let Some(performance) = state.bard.fascinate.as_mut() {
            performance.concentration_until = checked_time_add(
                state.scene.encounter.seconds,
                6,
                "Suggestion concentration time overflow",
            )?
            .min(performance.maximum_until);
        }
        if started.deafness_spoiled {
            facts.push(format!(
                "Deafness spoiled Suggestion/Mass Suggestion (percentile {:?}, failure on 1-20). Its standard action is spent; the class ability's no-additional-music-use exception remains. Existing Fascinate concentration is preserved for this combined action. No new task, source record, target SR/save or Fascinate immunity is created.",
                deaf_roll
            ));
            return finish_checked(state, false, facts);
        }
        facts.push(format!(
            "Suggestion deafness activation percentile {:?}; no additional bardic music use is charged.",
            deaf_roll
        ));
        let ctx = SuggestionDeliveryContext {
            draft: d,
            request: r,
            lowered_targets,
            level: started.level,
            base_cl,
            caster_level,
            dc,
            duration,
            expires,
        };
        for (target, input) in &r.targets {
            self.apply_suggestion_target_checked(&ctx, &mut state, target, input, &mut facts)?;
        }
        facts.push("One standard action spent on Suggestion/Mass Suggestion; no additional bardic music use spent. This permitted combined use preserves Fascinate concentration for this round without a second maintenance action. End each suggestion when its task is completed.".into());
        finish_checked(state, true, facts)
    }

    pub fn bard_suggestion_with_context(
        &self,
        d: &CharacterDraft,
        r: &BardSuggestionRequest,
        lowered_targets: &BTreeSet<String>,
        deaf_roll: Option<u32>,
    ) -> Result<PlayResult, String> {
        self.bard_suggestion_with_context_checked(d, r, lowered_targets, deaf_roll)
            .map_err(Into::into)
    }

    pub fn bard_suggestion_active(&self, d: &CharacterDraft, key: &str) -> bool {
        d.class_play
            .bard
            .bard_suggestions
            .get(key)
            .is_some_and(|effect| {
                !effect.completed
                    && effect.expires > d.class_play.scene.encounter.seconds
                    && effect
                        .resistance
                        .as_ref()
                        .is_none_or(|resistance| resistance.resisted != Some(true))
                    && d.class_play
                        .scene
                        .actors
                        .get(&effect.target)
                        .is_some_and(|actor| !actor.dead)
                    && d.class_play
                        .bard
                        .bard_suggestion_suppressions
                        .get(key)
                        .is_none_or(|sources| sources.is_empty())
            })
    }

    pub fn record_bard_suggestion_suppression_checked(
        &self,
        d: &CharacterDraft,
        key: &str,
        source: &str,
        present: bool,
    ) -> EngineResult<PlayResult> {
        let source = source.trim();
        if source.is_empty() || source.len() > 1000 {
            return Err(EngineError::invalid_input(
                "Identify the actual magic-suppression source affecting this Suggestion recipient",
            ));
        }
        let effect = d
            .class_play
            .bard
            .bard_suggestions
            .get(key)
            .ok_input("Select an existing native Bard Suggestion task")?;
        if present && (effect.completed || effect.expires <= d.class_play.scene.encounter.seconds) {
            return Err(EngineError::rule_failure(
                "Only an unended, unexpired Suggestion can acquire a new suppression source",
            ));
        }
        let mut state = d.class_play.clone();
        if present {
            state
                .bard
                .bard_suggestion_suppressions
                .entry(key.into())
                .or_default()
                .insert(source.into());
        } else {
            let sources = state
                .bard
                .bard_suggestion_suppressions
                .get_mut(key)
                .ok_rule("No suppression source is recorded for this task")?;
            if !sources.remove(source) {
                return Err(EngineError::invalid_input(
                    "No matching actual suppression source on this task",
                ));
            }
            if sources.is_empty() {
                state.bard.bard_suggestion_suppressions.remove(key);
            }
        }
        let remaining = state
            .bard
            .bard_suggestion_suppressions
            .get(key)
            .map_or(0, |sources| sources.len());
        let mut context = d.clone();
        context.class_play = state.clone();
        let active = self.bard_suggestion_active(&context, key);
        finish_checked(
            state,
            true,
            vec![format!(
                "Bard Suggestion {key}, recipient {}: suppression source {source}, present {present}; {remaining} independent sources remain, task influence currently active {active}. Original expiry {} and spent actions/resources remain. Suppression pauses influence, not duration; removing a source cannot revive a completed, resisted or expired task. Area geometry and actual arrival/departure were adjudicated externally.",
                effect.target, effect.expires
            )],
        )
    }

    pub fn record_bard_suggestion_suppression(
        &self,
        d: &CharacterDraft,
        key: &str,
        source: &str,
        present: bool,
    ) -> Result<PlayResult, String> {
        self.record_bard_suggestion_suppression_checked(d, key, source, present)
            .map_err(Into::into)
    }

    pub fn resolve_suggestion_restored_sr_checked(
        &self,
        d: &CharacterDraft,
        key: &str,
        roll: Option<u32>,
        resistance_restored: bool,
    ) -> EngineResult<PlayResult> {
        let effect = d
            .class_play
            .bard
            .bard_suggestions
            .get(key)
            .filter(|effect| {
                !effect.completed && effect.expires > d.class_play.scene.encounter.seconds
            })
            .ok_rule("Select an ongoing Suggestion")?;
        let original = effect
            .resistance
            .as_ref()
            .filter(|resistance| resistance.lowered_on_delivery && resistance.resisted.is_none())
            .ok_rule("This Suggestion has no pending first resistance check")?;
        if !resistance_restored
            || crate::spell_resistance::lowered(d, &effect.target, false).into_engine()?
        {
            return Err(EngineError::rule_failure(
                "Confirm that this recipient's resistance returned on its actual next turn",
            ));
        }
        let sr = self
            .encounter_spell_defenses(d, &effect.target)
            .into_engine()?
            .spell_resistance;
        let immunity = self
            .encounter_protections(d, &effect.target)
            .into_engine()?
            .spell_immunity;
        let die = if sr > 0 && !immunity {
            Some(
                roll.filter(|die| (1..=20).contains(die))
                    .ok_input("Supply the original caster's penetration d20")?,
            )
        } else {
            None
        };
        let resisted = immunity
            || die.is_some_and(|die| {
                u64::from(die) + u64::from(original.caster_level) < u64::from(sr)
            });
        let mut state = d.class_play.clone();
        let effect = state
            .bard
            .bard_suggestions
            .get_mut(key)
            .ok_rule("Suggestion unavailable")?;
        let resistance = effect
            .resistance
            .as_mut()
            .ok_rule("Original resistance state unavailable")?;
        resistance.resisted = Some(resisted);
        resistance.die = die;
        if resisted {
            effect.completed = true;
        }
        finish_checked(
            state,
            !resisted,
            vec![format!(
                "Suggestion {key}: first restored-SR check, frozen caster level {}, current SR {sr}, die {die:?}, SR-style immunity {immunity}; resisted {resisted}. A resisted effect ends only for this recipient; this result cannot be rerolled by restoring resistance again.",
                original.caster_level
            )],
        )
    }

    pub fn resolve_suggestion_restored_sr(
        &self,
        d: &CharacterDraft,
        key: &str,
        roll: Option<u32>,
        resistance_restored: bool,
    ) -> Result<PlayResult, String> {
        self.resolve_suggestion_restored_sr_checked(d, key, roll, resistance_restored)
            .map_err(Into::into)
    }

    fn validate_dispel_delivery_checked<'a>(
        &self,
        d: &'a CharacterDraft,
        effect: &BardSuggestion,
        original_cl: u32,
        dispel_id: &str,
    ) -> EngineResult<DispelDeliveryCheck<'a>> {
        let dispel = d
            .class_play
            .scene
            .cast_effects
            .get(dispel_id)
            .ok_evidence("Cast and record the actual Dispel Magic first")?;
        if dispel.ended
            || dispel.round >= dispel.rounds
            || !dispel.resolved.is_empty()
            || dispel.requires_touch
            || dispel.native_ranged_attack_required
            || dispel.bound_target.is_some()
        {
            return Err(EngineError::rule_failure(
                "Use an unused completed non-touch Dispel Magic delivery targeted at this single effect, not a bound creature-wide delivery",
            ));
        }
        let definition =
            find_spell(self, &dispel.spell).ok_data("Dispel spell definition unavailable")?;
        if !matches!(
            definition.name.to_ascii_lowercase().as_str(),
            "dispel magic"
                | "greater dispel magic"
                | "dispel magic, greater"
                | "dispel magic (greater)"
        ) {
            return Err(EngineError::rule_failure(
                "This operation supports Dispel Magic and Greater Dispel Magic only",
            ));
        }
        let maximum = match &dispel.impact {
            Some(pcgen_core::combat::TouchImpact::Dispel { maximum_bonus }) => {
                i32::try_from(*maximum_bonus)
                    .map_err(|_| EngineError::overflow("Dispel cap overflow"))?
            }
            _ => {
                return Err(EngineError::rule_failure(
                    "Native structured dispel impact required",
                ));
            }
        };
        let caster = dispel
            .caster_actor
            .as_deref()
            .unwrap_or(match &dispel.origin {
                EffectOrigin::Spell => "self",
                EffectOrigin::SpellLike { actor_id, .. } => actor_id.as_str(),
            });
        let source = require_actor(&d.class_play, caster, "Register the actual dispeller")?;
        let recipient = require_actor(
            &d.class_play,
            &effect.target,
            "Register the actual Suggestion recipient",
        )?;
        let source_plane = d
            .class_play
            .scene
            .casting_planes
            .get(dispel_id)
            .copied()
            .unwrap_or_else(|| crate::monk_actions::actor_plane(&d.class_play, caster));
        let target_plane = crate::monk_actions::actor_plane(&d.class_play, &effect.target);
        if !self
            .spell_reaches_between_planes(source_plane, target_plane, &dispel.spell)
            .into_engine()?
        {
            return Err(EngineError::rule_failure(
                "Dispel Magic cannot reach this effect across the actual planes",
            ));
        }
        let multiplier = if dispel.prepared_metamagic.contains(&SpellRule::Enlarge) {
            2
        } else {
            1
        };
        let range = crate::targeting::range_feet(
            definition.profile.range,
            dispel.caster_level,
            multiplier,
            definition.profile.fixed_range_feet,
        )?
        .ok_data("Dispel range unavailable")?;
        if crate::targeting::distance(source, recipient) > range {
            return Err(EngineError::rule_failure(
                "The actual Suggestion effect is outside Dispel Magic's range",
            ));
        }
        Ok(DispelDeliveryCheck {
            caster,
            maximum,
            caster_level: dispel.caster_level,
            dc: 11 + i64::from(original_cl),
            own: caster == "self",
        })
    }

    pub fn dispel_bard_suggestion_checked(
        &self,
        d: &CharacterDraft,
        key: &str,
        dispel_id: &str,
        die: Option<u32>,
        legal_effect_path: bool,
    ) -> EngineResult<PlayResult> {
        if !legal_effect_path || !self.bard_suggestion_active(d, key) {
            return Err(EngineError::rule_failure(
                "Select one actual active Suggestion effect and confirm the legal targeted-effect path; suppression interactions require separate resolution",
            ));
        }
        let effect = d
            .class_play
            .bard
            .bard_suggestions
            .get(key)
            .ok_input("Unknown Suggestion")?;
        let original_cl = suggestion_original_cl(&d.class_play, key, effect)
            .ok_evidence("Original Suggestion caster level unavailable")?;
        let check = self.validate_dispel_delivery_checked(d, effect, original_cl, dispel_id)?;
        let capped_cl = check.caster_level.min(check.maximum);
        let passed = if check.own {
            true
        } else {
            let roll = die
                .filter(|die| (1..=20).contains(die))
                .ok_input("Supply the actual dispel-check d20")?;
            i64::from(roll) + i64::from(capped_cl) >= check.dc
        };
        let mut state = d.class_play.clone();
        if passed {
            state
                .bard
                .bard_suggestions
                .get_mut(key)
                .ok_rule("Suggestion disappeared")?
                .completed = true;
        }
        let facts = vec![format!(
            "Dispel delivery {dispel_id} against Bard Suggestion {key}: original CL {original_cl}, DC {}, dispeller {}, original-caster automatic success {}, d20 {die:?}, capped CL {capped_cl}, success {passed}. This one targeted effect delivery is consumed on success or failure. No additional action, slot, component, save or SR check is charged; no unrelated recipient/task is changed.",
            check.dc, check.caster, check.own
        )];
        let delivery = state
            .scene
            .cast_effects
            .get_mut(dispel_id)
            .ok_rule("Dispel delivery disappeared")?;
        delivery.ended = true;
        delivery.resolved.insert(
            format!("bard-suggestion:{key}"),
            DefenseOutcome {
                resisted: false,
                saved: None,
                damage: None,
                effect: if passed {
                    "dispelled".into()
                } else {
                    "dispel_failed".into()
                },
                facts: facts.clone(),
            },
        );
        finish_checked(state, passed, facts)
    }

    pub fn dispel_bard_suggestion(
        &self,
        d: &CharacterDraft,
        key: &str,
        dispel_id: &str,
        die: Option<u32>,
        legal_effect_path: bool,
    ) -> Result<PlayResult, String> {
        self.dispel_bard_suggestion_checked(d, key, dispel_id, die, legal_effect_path)
            .map_err(Into::into)
    }

    pub fn complete_bard_suggestion_checked(
        &self,
        d: &CharacterDraft,
        key: &str,
    ) -> EngineResult<PlayResult> {
        let mut state = d.class_play.clone();
        state
            .bard
            .bard_suggestions
            .get_mut(key)
            .ok_input("Unknown suggestion")?
            .completed = true;
        finish_checked(
            state,
            true,
            vec!["Suggested task completed; its effect ended.".into()],
        )
    }

    pub fn complete_bard_suggestion(
        &self,
        d: &CharacterDraft,
        key: &str,
    ) -> Result<PlayResult, String> {
        self.complete_bard_suggestion_checked(d, key)
            .map_err(Into::into)
    }
}

impl Engine {
    pub fn select_bardic_knack_checked(
        &self,
        d: &CharacterDraft,
        source: &str,
        historical: bool,
    ) -> EngineResult<PlayResult> {
        if d.level_in_class("Bard") == 0
            || source.trim().is_empty()
            || source.len() > 1000
            || d.class_play.bard.bardic_knack_source.is_some()
            || !d.class_play.bard.bardic_knowledge_events.is_empty()
        {
            return Err(EngineError::rule_failure(
                "Select Bardic Knack at Bard 1 before using the replaced Bardic Knowledge; supply its actual acquisition source",
            ));
        }
        if d.level_in_class("Bard") > 1 && !historical {
            return Err(EngineError::rule_failure(
                "Confirm actual selection at Bard 1; this operation does not retrain later levels",
            ));
        }
        let mut state = d.class_play.clone();
        state.bard.bardic_knack_source = Some(source.trim().into());
        finish_checked(
            state,
            true,
            vec![format!(
                "Bardic Knack replaces Bardic Knowledge. Rolled shared skill checks may substitute rounded-up half actual Bard level; actual ranks, training and take-10 totals remain unchanged. Source: {source}"
            )],
        )
    }

    pub fn select_bardic_knack(
        &self,
        d: &CharacterDraft,
        source: &str,
        historical: bool,
    ) -> Result<PlayResult, String> {
        self.select_bardic_knack_checked(d, source, historical)
            .map_err(Into::into)
    }

    /// Each Perform specialty qualifies independently; ranks never pool together.
    pub(crate) fn bard_perform_qualification_checked(
        &self,
        d: &CharacterDraft,
        selected: Option<&str>,
        minimum: f64,
    ) -> EngineResult<bool> {
        let mut qualifies = false;
        for skill in self.pack().skills.values().filter(|skill| {
            skill.name.eq_ignore_ascii_case("Perform")
                || skill.name.to_ascii_lowercase().starts_with("perform (")
                || skill
                    .type_tags
                    .iter()
                    .any(|tag| tag.eq_ignore_ascii_case("Perform"))
        }) {
            if selected.is_some_and(|name| {
                !name.eq_ignore_ascii_case(&skill.name) && !name.eq_ignore_ascii_case(&skill.id)
            }) {
                continue;
            }
            qualifies |= self.actual_skill_ranks(d, &skill.id).into_engine()? >= minimum;
        }
        Ok(qualifies)
    }
}
