//! Native core Bard rules; requests contain rule facts, not imported tag syntax.
use crate::{CharacterDraft, Engine};
use serde::{Deserialize, Serialize};
pub(crate) fn performer_incapacitated(state: &pcgen_core::class_play::ClassPlay) -> bool {
    state
        .scene
        .actors
        .get("self")
        .is_none_or(|actor| actor.dead || actor.unconscious)
        || ["unconscious", "stunned", "dazed", "paralyzed"]
            .iter()
            .any(|condition| crate::combat::condition(state, "self", condition))
}
pub(crate) fn spend_music_start(
    d: &CharacterDraft,
    state: &mut pcgen_core::class_play::ClassPlay,
) -> Result<(), String> {
    require_injuries_resolved(&d.class_play)?;
    crate::monk_actions::require_action_available(d)?;
    crate::combat::require_attention(d)?;
    crate::native_charge::require_ordinary_action(d)?;
    crate::reactive_actions::spend_music_standard_action(state)
}

/// Another ordinary standard action gives up the concentrating performance.
/// Nonconcentrating songs and their listener persistence are independent.
pub(crate) fn end_concentrating_music(state: &mut pcgen_core::class_play::ClassPlay) {
    state.bard.song_of_freedom = None;
    state.bard.fascinate = None;
    state.bard.competence = None;
    state.bard.performance_injuries.clear();
}
pub(crate) fn concentrating(state: &pcgen_core::class_play::ClassPlay) -> bool {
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
pub(crate) fn require_injuries_resolved(
    state: &pcgen_core::class_play::ClassPlay,
) -> Result<(), String> {
    if concentrating(state) && !state.bard.performance_injuries.is_empty() {
        return Err("Resolve pending performance injury Concentration checks first".into());
    }
    Ok(())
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

impl Engine {
    /// Commits an actual check once, including an applicable selected Fate die.
    /// Pure evaluation methods remain previews and do not change daily uses.
    pub fn resolve_bardic_knowledge(
        &self,
        d: &CharacterDraft,
        event: &str,
        question: &str,
        request: &BardicKnowledgeRequest,
        other_insight: i32,
        source: &str,
    ) -> Result<crate::class_play::PlayResult, String> {
        self.resolve_bardic_knowledge_with_fate_mantle(
            d,
            event,
            question,
            request,
            other_insight,
            source,
            None,
        )
    }
    pub fn resolve_bardic_knowledge_with_fate_mantle(
        &self,
        d: &CharacterDraft,
        event: &str,
        question: &str,
        request: &BardicKnowledgeRequest,
        other_insight: i32,
        source: &str,
        fate_class: Option<&str>,
    ) -> Result<crate::class_play::PlayResult, String> {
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
            return Err("Identify one new actual Bardic Knowledge check, its lore question, bounded GM difficulty and source".into());
        }
        let mut state = d.class_play.clone();
        let mut facts = Vec::new();
        let granted_fate = if let Some(class) = fate_class {
            crate::fate_granted::consume(d, &mut state, class, event, request.die, source)?
        } else {
            0
        };
        let mut context = d.clone();
        context.class_play = state.clone();
        let result = self.bardic_knowledge_with_insight(&context, request, other_insight)?;
        if let Some(pending) =
            d.class_play
                .psionics
                .fate_aura_pending
                .get("self")
                .filter(|pending| {
                    pending.roll == pcgen_core::magic::FateAuraRoll::BardicKnowledge
                        && pending.subject == event
                })
        {
            if pending.included_insight != Some(other_insight as u32) {
                return Err("The applicable other insight bonus changed after Fate was declared; cancel and redeclare the actual check".into());
            }
        }
        let fate = self.consume_divine_mind_fate(
            &context,
            &mut state,
            "self",
            pcgen_core::magic::FateAuraRoll::BardicKnowledge,
            event,
            request.die,
            &format!("bardic-knowledge:{event}"),
            None,
            &mut facts,
        )?;
        let total = result
            .total
            .checked_add(i64::from(fate))
            .and_then(|value| value.checked_add(i64::from(granted_fate)))
            .ok_or("Bardic Knowledge Fate total overflow")?;
        let passed = total >= i64::from(request.difficulty);
        state.bard.bardic_knowledge_events.insert(
            event.into(),
            pcgen_core::bard::BardicKnowledgeEvent {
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
        facts.push(format!("Bardic Knowledge {event}: d20 {} + Bard {} + Intelligence {} + history synergy {} + competing insight {} + Fate aura increase {fate} + Fate granted increase {granted_fate} = {total} vs DC {}, passed {passed}. Question: {question}. Source: {source}.",request.die,result.bard_level,result.intelligence_modifier,result.history_synergy,result.insight_bonus,request.difficulty));
        facts.push("No take 10/20 or automatic natural-1/20 result applies. This actual check identity cannot be replayed. The GM supplies the lore; success does not identify a magic item's powers or certify another check's availability.".into());
        if granted_fate > 0 {
            facts.push(format!("Fate granted ability adds a separate +{granted_fate} from the selected granting class after actual focus expenditure; final total {total}. Its daily use is separate from the aura's insight benefit."));
        }
        crate::feature_resolution::finish(state, passed, facts)
    }

    /// Determines whether lore is known, not the actual lore or magic-item powers.
    pub fn bardic_knowledge(
        &self,
        draft: &CharacterDraft,
        request: &BardicKnowledgeRequest,
    ) -> Result<BardicKnowledgeResult, String> {
        self.bardic_knowledge_with_insight(draft, request, 0)
    }
    /// Other insight is a separately adjudicated applicable source; it does not stack.
    pub fn bardic_knowledge_with_insight(
        &self,
        draft: &CharacterDraft,
        request: &BardicKnowledgeRequest,
        other_insight: i32,
    ) -> Result<BardicKnowledgeResult, String> {
        if draft.class_play.bard.bardic_knack_source.is_some() {
            return Err("Bardic Knack replaces Bardic Knowledge; an independent lore grant needs its own resolver".into());
        }
        if !(0..=1000).contains(&other_insight) {
            return Err("Supply a nonnegative bounded applicable insight bonus".into());
        }
        if !(1..=20).contains(&request.die) {
            return Err("Bardic knowledge requires an actual d20 roll from 1 to 20".into());
        }
        let level = crate::engine::effective_class_levels(self.pack(), draft)
            .iter()
            .find(|l| l.class_id.eq_ignore_ascii_case("Bard"))
            .map_or(0, |l| l.level);
        if level == 0 {
            return Err("Bardic knowledge requires a Bard level".into());
        }
        let snapshot = self.evaluate(draft);
        if !snapshot.is_available() {
            return Err(snapshot.diagnostics.join("; "));
        }
        let intelligence_modifier = (snapshot
            .stats
            .get("INT")
            .ok_or("Intelligence unavailable")?
            - 10)
            .div_euclid(2);
        // Rank synergy is not based on the skill's final check modifier.
        let history_ranks = if self
            .pack()
            .skills
            .values()
            .any(|skill| skill.name.eq_ignore_ascii_case("Knowledge (history)"))
        {
            self.actual_skill_ranks(draft, "Knowledge (history)")?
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
}

impl Engine {
    /// Resolve one distraction using a GM-adjudicated DC, including any
    /// applicable equivalent spell level. Each separate distraction needs a
    /// separate check. Source: SRD Concentration, Check and Try Again.
    pub fn bard_concentration_check(
        &self,
        d: &CharacterDraft,
        roll: u32,
        difficulty: u32,
        distraction: &str,
    ) -> Result<crate::class_play::PlayResult, String> {
        crate::combat::require_attention(d)?;
        let now = d.class_play.scene.encounter.seconds;
        let concentrating = d
            .class_play
            .bard
            .song_of_freedom
            .as_ref()
            .is_some_and(|p| now <= p.concentration_until && now <= p.completes_at)
            || d.class_play
                .bard
                .fascinate
                .as_ref()
                .is_some_and(|p| now <= p.concentration_until && now < p.maximum_until)
            || d.class_play
                .bard
                .competence
                .as_ref()
                .is_some_and(|p| now <= p.concentration_until && now < p.maximum_until);
        if !concentrating {
            return Err("No performance currently requires concentration".into());
        }
        if difficulty == 0 || distraction.trim().is_empty() || distraction.len() > 1000 {
            return Err("Record the distraction and its positive Concentration DC".into());
        }
        if let Some(injury) = d.class_play.bard.performance_injuries.first() {
            let minimum = 10_i64.saturating_add(if injury.continuous {
                injury.damage / 2
            } else {
                injury.damage
            });
            if i64::from(difficulty) < minimum {
                return Err(format!("Pending injury requires DC at least {minimum}, plus any applicable equivalent spell level"));
            }
        }
        let mut state = d.class_play.clone();
        let mut facts = Vec::new();
        facts.extend(crate::weaken_heart::trigger_attempt(
            &mut state,
            "self",
            &format!("performance-concentration:{}", d.class_play.revision),
            distraction,
        )?);
        let repose = crate::repose::consume(
            d,
            &mut state,
            &format!("performance-concentration:{}", d.class_play.revision),
            &mut facts,
        )?;
        let granted_fate = crate::fate_granted::consume_concentration(
            d,
            &mut state,
            &format!("performance-concentration:{}", d.class_play.revision),
            roll,
            &mut facts,
        )?;
        let mut context = d.clone();
        context.class_play = state.clone();
        let fate = self.consume_divine_mind_fate(
            &context,
            &mut state,
            "self",
            pcgen_core::magic::FateAuraRoll::PerformanceConcentration,
            "Performance Concentration",
            roll,
            &format!("performance-concentration:{}", d.class_play.revision),
            None,
            &mut facts,
        )?;
        let total = self.skill_check_total(&context, "Concentration", Some(roll), true)?
            + i64::from(fate)
            + i64::from(repose)
            + i64::from(granted_fate);
        let success = total >= i64::from(difficulty);
        if !state.bard.performance_injuries.is_empty() {
            state.bard.performance_injuries.remove(0);
        }
        if !success {
            state.bard.performance_injuries.clear();
            state.bard.song_of_freedom = None;
            state.bard.fascinate = None;
            state.bard.competence = None;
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
        crate::feature_resolution::finish(state, success, facts)
    }

    pub fn start_inspire_courage(
        &self,
        d: &CharacterDraft,
        listeners: &[String],
        deaf_roll: Option<u32>,
    ) -> Result<crate::class_play::PlayResult, String> {
        crate::monk_actions::require_action_available(d)?;
        crate::combat::require_attention(d)?;
        let level = self.bardic_music_progression_level(d);
        if level == 0 || !self.bard_perform_qualification(d, None, 3.0)? {
            return Err(
                "Inspire Courage requires Bard level 1 and three ranks in a Perform skill".into(),
            );
        }
        if music_performing(d) {
            return Err("Stop the current performance first".into());
        }
        let actor = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or("Register self first")?;
        if actor.dead || actor.unconscious {
            return Err("A conscious performer is required".into());
        }
        let spent = d
            .class_play
            .scene
            .resources
            .daily
            .get("bardic_music")
            .copied()
            .unwrap_or(0);
        if spent >= self.bardic_music_daily_limit(d) {
            return Err("No bardic music uses remain today".into());
        }
        let mut heard = std::collections::BTreeMap::new();
        for id in listeners {
            crate::monk_actions::require_same_plane(&d.class_play, "self", id)?;
            let target = d
                .class_play
                .scene
                .actors
                .get(id)
                .ok_or("Unknown listener")?;
            if target.dead
                || (id != "self" && !target.allied)
                || crate::combat::deafened(&d.class_play, id)
            {
                return Err("Listeners must be living allies able to hear the performance".into());
            }
            heard.insert(id.clone(), None);
        }
        let failed = if crate::combat::deafened(&d.class_play, "self") {
            let die = deaf_roll
                .filter(|n| (1..=100).contains(n))
                .ok_or("Deaf performance requires a percentile roll")?;
            die <= 20
        } else {
            false
        };
        let mut state = d.class_play.clone();
        crate::bard::spend_music_start(d, &mut state)?;
        state
            .scene
            .resources
            .daily
            .insert("bardic_music".into(), spent + 1);
        if !failed {
            if let Some(previous) = state.bard.courage.take() {
                state.bard.lingering_courage.push(previous);
            }
            state.bard.courage = Some(pcgen_core::bard::CouragePerformance {
                linger_seconds: self.bardic_music_linger_seconds(d),
                bonus: if level >= 20 {
                    4
                } else if level >= 14 {
                    3
                } else if level >= 8 {
                    2
                } else {
                    1
                },
                performing: true,
                listeners: heard,
            });
        }
        crate::feature_resolution::finish(
            state,
            !failed,
            vec![if failed {
                "Deafness spoiled the performance; its daily use is spent.".into()
            } else {
                "Inspire Courage begun. Selected allies are confirmed to hear it; update listening when circumstances change.".into()
            }],
        )
    }
    pub fn stop_inspire_courage(
        &self,
        d: &CharacterDraft,
    ) -> Result<crate::class_play::PlayResult, String> {
        let mut state = d.class_play.clone();
        let until = state
            .scene
            .encounter
            .seconds
            .checked_add(state.bard.courage.as_ref().map_or(30, |p| p.linger_seconds))
            .ok_or("Time overflow")?;
        let p = state
            .bard
            .courage
            .as_mut()
            .ok_or("No courage performance")?;
        if !p.performing {
            return Err("The performance has already stopped".into());
        }
        p.performing = false;
        for expiry in p.listeners.values_mut() {
            if expiry.is_none() {
                *expiry = Some(until);
            }
        }
        crate::feature_resolution::finish(state,true,vec!["Performance stopped; current listeners retain courage for the performance's recorded lingering duration.".into()])
    }
}
/// Stop performances when their performer can no longer act. Preserve listener
/// deadlines already established by an earlier loss of hearing.
pub(crate) fn refresh_performances(state: &mut pcgen_core::class_play::ClassPlay) {
    crate::bard_greatness::refresh(state);
    crate::bard_freedom::refresh(state);
    crate::bard_heroics::refresh(state);
    let now = state.scene.encounter.seconds;
    let stopped_hearing: Vec<String> = state
        .bard
        .courage
        .as_ref()
        .into_iter()
        .flat_map(|p| p.listeners.keys())
        .filter(|id| {
            crate::combat::deafened(state, id)
                || crate::monk_actions::require_same_plane(state, "self", id).is_err()
        })
        .cloned()
        .collect();
    if let Some(performance) = &mut state.bard.courage {
        for listener in stopped_hearing {
            if let Some(deadline) = performance.listeners.get_mut(&listener) {
                if deadline.is_none() {
                    *deadline = Some(now.saturating_add(performance.linger_seconds));
                }
            }
        }
    }
    let incapacitated = performer_incapacitated(state);
    if incapacitated {
        if let Some(performance) = &mut state.bard.courage {
            if performance.performing {
                performance.performing = false;
                for deadline in performance.listeners.values_mut() {
                    if deadline.is_none() {
                        *deadline = Some(now.saturating_add(performance.linger_seconds));
                    }
                }
            }
        }
        state.bard.competence = None;
        state.bard.countersong = None;
        state.bard.fascinate = None;
        state.bard.song_of_freedom = None;
        state.bard.performance_injuries.clear();
    }
    if let Some(performance) = &mut state.bard.courage {
        performance
            .listeners
            .retain(|_, deadline| deadline.is_none_or(|until| until > now));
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
    if state
        .bard
        .competence
        .as_ref()
        .is_some_and(|p| p.maximum_until <= now || p.concentration_until < now)
    {
        state.bard.competence = None;
    }
    if state
        .bard
        .competence
        .as_ref()
        .is_some_and(|p| !competence_participants_eligible(state, &p.target))
    {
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
    if !concentrating(state) {
        state.bard.performance_injuries.clear();
    }
}

pub(crate) fn fascinate_participants_eligible(
    state: &pcgen_core::class_play::ClassPlay,
    target: &str,
) -> bool {
    crate::monk_actions::require_same_plane(state, "self", target).is_ok()
        && !crate::combat::condition(state, "self", "unconscious")
        && !crate::combat::condition(state, target, "unconscious")
        && state
            .scene
            .actors
            .get("self")
            .zip(state.scene.actors.get(target))
            .is_some_and(|(bard, listener)| {
                target != "self"
                    && !bard.dead
                    && !bard.unconscious
                    && !listener.dead
                    && !listener.unconscious
                    && crate::targeting::distance(bard, listener) <= 90
                    && listener.path == pcgen_core::class_play::TargetPath::Clear
            })
        && !["deaf", "deafened"]
            .iter()
            .any(|name| crate::combat::condition(state, target, name))
        && !crate::combat::condition(state, target, "blinded")
        && !crate::combat::condition(state, "self", "blinded")
        && !crate::combat::immune(
            state,
            target,
            pcgen_core::class_play::BodyImmunity::MindAffecting,
        )
}

fn competence_participants_eligible(
    state: &pcgen_core::class_play::ClassPlay,
    target: &str,
) -> bool {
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
                    && ally.path == pcgen_core::class_play::TargetPath::Clear
            })
        && !["deaf", "deafened"]
            .iter()
            .any(|name| crate::combat::condition(state, target, name))
        && !crate::combat::condition(state, target, "blinded")
        && !crate::combat::condition(state, "self", "blinded")
        && !crate::combat::immune(
            state,
            target,
            pcgen_core::class_play::BodyImmunity::MindAffecting,
        )
}

/// An obvious threat ends fascination without granting successful-save immunity.
/// Other listeners require their own perception or threat adjudication.
pub(crate) fn break_fascination(
    state: &mut pcgen_core::class_play::ClassPlay,
    target: &str,
    facts: &mut Vec<String>,
) {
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
    if d.class_play
        .scene
        .actors
        .get(target)
        .is_none_or(|actor| actor.dead)
        || crate::combat::immune(
            &d.class_play,
            target,
            pcgen_core::class_play::BodyImmunity::MindAffecting,
        )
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
    pub fn update_courage_listener(
        &self,
        d: &CharacterDraft,
        target: &str,
        hearing: bool,
    ) -> Result<crate::class_play::PlayResult, String> {
        let actor = d
            .class_play
            .scene
            .actors
            .get(target)
            .ok_or("Unknown listener")?;
        let mut state = d.class_play.clone();
        let until = state
            .scene
            .encounter
            .seconds
            .checked_add(state.bard.courage.as_ref().map_or(30, |p| p.linger_seconds))
            .ok_or("Time overflow")?;
        let p = state
            .bard
            .courage
            .as_mut()
            .ok_or("No courage performance")?;
        if hearing {
            crate::monk_actions::require_same_plane(&d.class_play, "self", target)?;
            if !p.performing
                || actor.dead
                || (target != "self" && !actor.allied)
                || crate::combat::deafened(&d.class_play, target)
            {
                return Err("This ally cannot currently hear the performance".into());
            }
            p.listeners.insert(target.into(), None);
        } else {
            let expiry = p
                .listeners
                .get_mut(target)
                .ok_or("This creature was not listening")?;
            if expiry.is_none() {
                *expiry = Some(until);
            }
        }
        crate::feature_resolution::finish(state,true,vec!["Listener updated; repeated loss-of-hearing updates do not extend the lingering effect.".into()])
    }
}

impl Engine {
    /// Only the increase over a morale bonus already included in the saved
    /// defense total is added; different morale sources do not stack.
    pub fn courage_spell_save_bonus(
        &self,
        d: &CharacterDraft,
        target: &str,
        spell: &str,
        save: pcgen_core::magic::SaveKind,
    ) -> Result<i32, String> {
        use pcgen_core::magic::SaveKind;
        if save == SaveKind::None {
            return Ok(0);
        }
        let definition = self
            .pack()
            .spells
            .values()
            .find(|s| s.name.eq_ignore_ascii_case(spell) || s.id.eq_ignore_ascii_case(spell))
            .ok_or("Unknown spell")?;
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
}

impl Engine {
    pub fn start_inspire_competence(
        &self,
        d: &CharacterDraft,
        target: &str,
        skill: &str,
        mutual_sight_and_hearing: bool,
    ) -> Result<crate::class_play::PlayResult, String> {
        self.start_inspire_competence_with_deafness(
            d,
            target,
            skill,
            mutual_sight_and_hearing,
            None,
        )
    }
    pub fn start_inspire_competence_with_deafness(
        &self,
        d: &CharacterDraft,
        target: &str,
        skill: &str,
        mutual_sight_and_hearing: bool,
        deaf_roll: Option<u32>,
    ) -> Result<crate::class_play::PlayResult, String> {
        crate::combat::require_patient_attention(d)?;
        crate::monk_actions::require_action_available(d)?;
        crate::combat::require_attention(d)?;
        let level = self.bardic_music_progression_level(d);
        if level < 3 || !self.bard_perform_qualification(d, None, 6.0)? {
            return Err("Inspire Competence requires Bard 3 and six Perform ranks".into());
        }
        if target == "self" || !mutual_sight_and_hearing {
            return Err(
                "Choose another ally who sees and hears the bard and is visible to the bard".into(),
            );
        }
        let source = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or("Register self first")?;
        let ally = d
            .class_play
            .scene
            .actors
            .get(target)
            .ok_or("Unknown ally")?;
        if !competence_participants_eligible(&d.class_play, target) {
            return Err(
                "This ally cannot receive the mind-affecting performance or see and hear the bard"
                    .into(),
            );
        }
        if source.dead
            || source.unconscious
            || ally.dead
            || !ally.allied
            || crate::targeting::distance(source, ally) > 30
            || ally.path != pcgen_core::class_play::TargetPath::Clear
        {
            return Err("A conscious bard and visible ally within 30 feet are required".into());
        }
        let deaf = ["deaf", "deafened"]
            .iter()
            .any(|name| crate::combat::condition(&d.class_play, "self", name));
        let failed = if deaf {
            let die = deaf_roll.filter(|die| (1..=100).contains(die)).ok_or(
                "Starting Inspire Competence while deaf requires an actual percentile roll",
            )?;
            die <= 20
        } else {
            if deaf_roll.is_some() {
                return Err("A hearing performer does not make a deafness activation roll".into());
            }
            false
        };
        if music_performing(d) {
            return Err("Stop the current performance first".into());
        }
        let definition = self
            .pack()
            .skills
            .values()
            .find(|s| s.name.eq_ignore_ascii_case(skill) || s.id.eq_ignore_ascii_case(skill))
            .ok_or("Unknown skill")?;
        let spent = d
            .class_play
            .scene
            .resources
            .daily
            .get("bardic_music")
            .copied()
            .unwrap_or(0);
        if spent >= self.bardic_music_daily_limit(d) {
            return Err("No bardic music uses remain".into());
        }
        let now = d.class_play.scene.encounter.seconds;
        let mut state = d.class_play.clone();
        crate::bard::spend_music_start(d, &mut state)?;
        state
            .scene
            .resources
            .daily
            .insert("bardic_music".into(), spent + 1);
        if failed {
            return crate::feature_resolution::finish(state,false,vec![format!("Deafness spoiled Inspire Competence activation (percentile {:?}, failure on 1-20); standard action and daily bardic music use spent. No competence performance or ally skill bonus was created.",deaf_roll)]);
        }
        state.bard.competence = Some(pcgen_core::bard::CompetencePerformance {
            target: target.into(),
            skill: definition.name.clone(),
            maximum_until: now.checked_add(120).ok_or("Time overflow")?,
            concentration_until: now.checked_add(6).ok_or("Time overflow")?,
        });
        crate::feature_resolution::finish(state,true,vec![format!("Inspire Competence started; deafness activation percentile {:?}. Maintain concentration each round, up to two minutes. The GM must confirm the chosen task can benefit from encouragement. The ally must see and hear the bard; the bard must see the ally. No hearing ability is granted to the performer.",deaf_roll)])
    }
    pub fn maintain_inspire_competence(
        &self,
        d: &CharacterDraft,
        continue_performance: bool,
        mutual_sight_and_hearing: bool,
    ) -> Result<crate::class_play::PlayResult, String> {
        if continue_performance {
            crate::combat::require_patient_attention(d)?;
        }
        if continue_performance {
            crate::monk_actions::require_action_available(d)?;
            crate::combat::require_attention(d)?;
        }
        let mut state = d.class_play.clone();
        if !continue_performance {
            state.bard.competence = None;
            return crate::feature_resolution::finish(
                state,
                true,
                vec!["Inspire Competence stopped.".into()],
            );
        }
        spend_music_start(d, &mut state)?;
        let p = state
            .bard
            .competence
            .as_mut()
            .ok_or("No Inspire Competence performance")?;
        let now = d.class_play.scene.encounter.seconds;
        if !mutual_sight_and_hearing || now > p.concentration_until || now >= p.maximum_until {
            return Err(
                "Performance expired or participants cannot see and hear each other".into(),
            );
        }
        let bard = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or("Register self")?;
        let ally = d
            .class_play
            .scene
            .actors
            .get(&p.target)
            .ok_or("Unknown ally")?;
        if !competence_participants_eligible(&d.class_play, &p.target) {
            return Err("The ally can no longer receive this performance".into());
        }
        if bard.dead
            || bard.unconscious
            || ally.dead
            || crate::targeting::distance(bard, ally) > 30
            || ally.path != pcgen_core::class_play::TargetPath::Clear
        {
            return Err("Performance requirements are not met".into());
        }
        p.concentration_until = now
            .checked_add(6)
            .ok_or("Time overflow")?
            .min(p.maximum_until);
        crate::feature_resolution::finish(
            state,
            true,
            vec!["Standard action spent maintaining Inspire Competence for this round.".into()],
        )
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
        require_injuries_resolved(&d.class_play)?;
        if !(1..=20).contains(&roll) || included_competence > 100 {
            return Err("Invalid skill roll or competence component".into());
        }
        let p = d
            .class_play
            .bard
            .competence
            .as_ref()
            .ok_or("No Inspire Competence performance")?;
        let now = d.class_play.scene.encounter.seconds;
        if p.target != target
            || !p.skill.eq_ignore_ascii_case(skill)
            || now >= p.concentration_until
            || now >= p.maximum_until
        {
            return Err("This target and skill have no active inspiration".into());
        }
        if !competence_participants_eligible(&d.class_play, target) {
            return Err("The ally can no longer receive this performance".into());
        }
        Ok(i64::from(roll)
            + i64::from(base_bonus)
            + i64::from((2 - included_competence as i32).max(0))
            - i64::from(
                crate::spellthief::cursed_blow_penalty(&d.class_play, target)
                    + crate::hexblade::curse_penalty(&d.class_play, target),
            ))
    }
}
pub(crate) fn music_performing(d: &CharacterDraft) -> bool {
    if d.class_play.bard.greatness.iter().any(|p| p.performing) {
        return true;
    }
    if d.class_play.bard.song_of_freedom.is_some() {
        return true;
    }
    if d.class_play.bard.heroics.iter().any(|p| p.performing) {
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
    pub fn countersong_round(
        &self,
        d: &CharacterDraft,
        skill: &str,
        roll: u32,
        listeners: &[String],
        start: bool,
    ) -> Result<crate::class_play::PlayResult, String> {
        self.countersong_round_with_deafness(d, skill, roll, listeners, start, None)
    }
    pub fn countersong_round_with_deafness(
        &self,
        d: &CharacterDraft,
        skill: &str,
        roll: u32,
        listeners: &[String],
        start: bool,
        deaf_roll: Option<u32>,
    ) -> Result<crate::class_play::PlayResult, String> {
        crate::monk_actions::require_action_available(d)?;
        crate::combat::require_attention(d)?;
        let level = self.bardic_music_progression_level(d);
        if level < 1 || !self.bard_perform_qualification(d, Some(skill), 3.0)? {
            return Err(
                "Countersong requires Bard 1 and three ranks in the chosen Perform skill".into(),
            );
        }
        let source = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or("Register self first")?;
        if source.dead || source.unconscious {
            return Err("Countersong requires a conscious performer".into());
        }
        if listeners.len() > 100
            || listeners
                .iter()
                .collect::<std::collections::BTreeSet<_>>()
                .len()
                != listeners.len()
        {
            return Err("Supply at most 100 distinct actual listeners".into());
        }
        let deaf = ["deaf", "deafened"]
            .iter()
            .any(|name| crate::combat::condition(&d.class_play, "self", name));
        let failed = if start && deaf {
            let die = deaf_roll.filter(|die| (1..=100).contains(die)).ok_or(
                "Starting Countersong while deaf requires its actual percentile failure roll",
            )?;
            die <= 20
        } else {
            if deaf_roll.is_some() {
                return Err("Supply a deafness percentile only when starting a new Countersong while deaf; continuing a performance does not reroll its original activation".into());
            }
            false
        };
        for target in listeners {
            crate::monk_actions::require_same_plane(&d.class_play, "self", target)?;
            let actor = d
                .class_play
                .scene
                .actors
                .get(target)
                .ok_or("Unknown listener")?;
            if actor.dead
                || crate::targeting::distance(source, actor) > 30
                || ["deaf", "deafened"]
                    .iter()
                    .any(|name| crate::combat::condition(&d.class_play, target, name))
            {
                return Err("Listeners must hear the bard within 30 feet".into());
            }
        }
        let total = self.skill_check_total(d, skill, Some(roll), false)?;
        let now = d.class_play.scene.encounter.seconds;
        let mut state = d.class_play.clone();
        if start {
            spend_music_start(d, &mut state)?;
        }
        let maximum = if start {
            if music_performing(d) {
                return Err("Stop the previous performance first".into());
            }
            let spent = state
                .scene
                .resources
                .daily
                .get("bardic_music")
                .copied()
                .unwrap_or(0);
            if spent >= self.bardic_music_daily_limit(d) {
                return Err("No bardic music uses remain".into());
            }
            state
                .scene
                .resources
                .daily
                .insert("bardic_music".into(), spent + 1);
            now.checked_add(60).ok_or("Time overflow")?
        } else {
            let p = state
                .bard
                .countersong
                .as_ref()
                .ok_or("No countersong to continue")?;
            if now >= p.maximum_until || now != p.round_until {
                return Err("Continue once at the next round boundary, before expiration".into());
            }
            p.maximum_until
        };
        if failed {
            state.bard.countersong = None;
            return crate::feature_resolution::finish(state,false,vec![format!("Deafness spoiled this Countersong activation (percentile {:?}, failure on 1-20). Its standard action and one daily bardic music use remain spent. No performance, replacement saving throw or listener benefit was created.",deaf_roll)]);
        }
        state.bard.countersong = Some(pcgen_core::bard::CountersongPerformance {
            perform_skill: skill.into(),
            check_total: total,
            round_until: now.checked_add(6).ok_or("Time overflow")?.min(maximum),
            maximum_until: maximum,
            listeners: listeners.to_vec(),
        });
        crate::feature_resolution::finish(state,true,vec![format!("Countersong Perform total {total}; use this round against sonic or language-dependent magical effects that allow saves. Deafness activation percentile {:?}; a successful deaf performer can benefit actual hearing listeners, but does not gain hearing or benefit while personally deaf.",deaf_roll)])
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
        if source.dead
            || source.unconscious
            || ["unconscious", "stunned", "dazed", "paralyzed"]
                .iter()
                .any(|name| crate::combat::condition(&d.class_play, "self", name))
            || actor.dead
            || crate::targeting::distance(source, actor) > 30
            || ["deaf", "deafened"]
                .iter()
                .any(|name| crate::combat::condition(&d.class_play, target, name))
        {
            return None;
        }
        let def = self
            .pack()
            .spells
            .values()
            .find(|s| s.name.eq_ignore_ascii_case(spell) || s.id.eq_ignore_ascii_case(spell))?;
        def.descriptors
            .iter()
            .any(|s| {
                s.eq_ignore_ascii_case("Sonic")
                    || s.eq_ignore_ascii_case("Language-Dependent")
                    || s.eq_ignore_ascii_case("Language Dependent")
            })
            .then_some(p.check_total)
    }
}

impl Engine {
    /// An already affected listener uses the Perform total, without a new die
    /// or their saving throw modifiers, for this additional saving throw.
    pub fn countersong_retry_effect(
        &self,
        d: &CharacterDraft,
        target: &str,
        casting: &str,
    ) -> Result<crate::class_play::PlayResult, String> {
        let cast = d
            .class_play
            .scene
            .cast_effects
            .get(casting)
            .ok_or("Unknown original casting")?;
        let defense = cast
            .defense
            .as_ref()
            .ok_or("Original saving throw unavailable")?;
        if defense.save == pcgen_core::magic::SaveKind::None {
            return Err("Countersong cannot counter an effect that allows no saving throw".into());
        }
        let mettle = crate::hexblade::mettle_active(d, target)
            && matches!(
                defense.save,
                pcgen_core::magic::SaveKind::Fortitude | pcgen_core::magic::SaveKind::Will
            )
            && matches!(
                defense.on_save,
                pcgen_core::magic::SaveEffect::Half | pcgen_core::magic::SaveEffect::Partial
            );
        if defense.on_save != pcgen_core::magic::SaveEffect::Negates && !mettle {
            return Err("Countersong retry for a partial or half-save ongoing effect needs its original successful-save effect resolver; it cannot erase the whole effect".into());
        }
        let now = d.class_play.scene.encounter.seconds;
        if !d
            .class_play
            .combat
            .combat_state
            .effects
            .values()
            .any(|e| e.casting == casting && e.target == target && e.expires > now)
        {
            return Err("No ongoing effect from this casting affects this listener".into());
        }
        let total = self.countersong_save_total(d, target, &cast.spell).ok_or(
            "This ongoing effect or listener does not qualify for the current countersong",
        )?;
        let round_until = d
            .class_play
            .bard
            .countersong
            .as_ref()
            .ok_or("No countersong")?
            .round_until;
        let attempts = d
            .class_play
            .bard
            .countersong_retries
            .get(casting)
            .and_then(|m| m.get(target))
            .copied();
        if attempts == Some(round_until) {
            return Err(
                "This listener already retried this effect during the current countersong round"
                    .into(),
            );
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
        let mut facts=vec![format!("Countersong ongoing-effect save: Perform {total} vs original DC {}; saved {saved}. No new d20 or recipient save modifiers; only this recipient's negated source ends.",cast.save_dc)];
        if saved && mettle {
            facts.push("Hexblade Mettle negates the lesser ongoing Fortitude/Will effect after this successful Countersong-granted saving throw. The Perform total replaces the save total; it does not replace the listener's Mettle eligibility.".into());
        }
        state
            .scene
            .cast_effects
            .get_mut(casting)
            .ok_or("Original countersong target casting disappeared")?
            .resolved
            .insert(
                format!("countersong:{round_until}:{target}"),
                pcgen_core::class_play::DefenseOutcome {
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
        crate::feature_resolution::finish(state, saved, facts)
    }
    pub fn stop_countersong(
        &self,
        d: &CharacterDraft,
    ) -> Result<crate::class_play::PlayResult, String> {
        if d.class_play.bard.countersong.is_none() {
            return Err("No countersong".into());
        }
        let mut state = d.class_play.clone();
        state.bard.countersong = None;
        crate::feature_resolution::finish(
            state,
            true,
            vec!["Countersong stopped; it has no lingering protection.".into()],
        )
    }
}

impl Engine {
    pub fn start_fascinate(
        &self,
        d: &CharacterDraft,
        r: &pcgen_core::bard::FascinateRequest,
    ) -> Result<crate::class_play::PlayResult, String> {
        self.start_fascinate_with_deafness(d, r, None)
    }
    pub fn start_fascinate_with_deafness(
        &self,
        d: &CharacterDraft,
        r: &pcgen_core::bard::FascinateRequest,
        deaf_roll: Option<u32>,
    ) -> Result<crate::class_play::PlayResult, String> {
        crate::combat::require_patient_attention(d)?;
        crate::monk_actions::require_action_available(d)?;
        crate::combat::require_attention(d)?;
        use pcgen_core::{class_play::BodyImmunity, magic::SaveKind};
        let level = self.bardic_music_progression_level(d);
        if level < 1 || !self.bard_perform_qualification(d, Some(&r.perform_skill), 3.0)? {
            return Err("Fascinate requires Bard 1 and three Perform ranks".into());
        }
        if !r.peaceful_and_mutually_visible
            || r.will_rolls.is_empty()
            || r.will_rolls.len() as u32 > 1 + (level - 1) / 3
        {
            return Err("Choose eligible attentive targets in a peaceful scene, within the level-based limit".into());
        }
        if music_performing(d) {
            return Err("Stop the existing performance first".into());
        }
        let source = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or("Register self")?;
        if source.dead || source.unconscious || crate::combat::blinded(&d.class_play, "self") {
            return Err("Fascinate requires a conscious bard able to see the participants".into());
        }
        let deaf = ["deaf", "deafened"]
            .iter()
            .any(|name| crate::combat::condition(&d.class_play, "self", name));
        let failed = if deaf {
            let die = deaf_roll
                .filter(|die| (1..=100).contains(die))
                .ok_or("Starting Fascinate while deaf requires an actual percentile roll")?;
            die <= 20
        } else {
            if deaf_roll.is_some() {
                return Err("A hearing performer does not make a deafness activation roll".into());
            }
            false
        };
        let total = self.skill_check_total(d, &r.perform_skill, Some(r.perform_roll), false)?;
        if d.class_play
            .scene
            .encounter
            .combat
            .get("self")
            .is_some_and(|profile| profile.hit_dice > d.total_level())
        {
            return Err("Bard music SLA caster levels with additional racial or external Hit Dice require source-aware reconciliation".into());
        }
        let base_cl = d.total_level().saturating_sub(
            crate::necromancy::negative_levels(&d.class_play, "self").max(0) as u32,
        );
        let caster_level = u32::try_from(crate::spellthief::hampered_caster_level(
            &d.class_play,
            "self",
            i32::try_from(base_cl).map_err(|_| "Fascinate caster level overflow")?,
        )?)
        .map_err(|_| "Negative Fascinate caster level")?;
        let now = d.class_play.scene.encounter.seconds;
        let spent = d
            .class_play
            .scene
            .resources
            .daily
            .get("bardic_music")
            .copied()
            .unwrap_or(0);
        if spent >= self.bardic_music_daily_limit(d) {
            return Err("No bardic music uses remain".into());
        }
        for (id, roll) in &r.will_rolls {
            crate::monk_actions::require_same_plane(&d.class_play, "self", id)?;
            let actor = d
                .class_play
                .scene
                .actors
                .get(id)
                .ok_or("Unknown Fascinate target")?;
            if id == "self"
                || actor.dead
                || actor.unconscious
                || crate::targeting::distance(source, actor) > 90
                || actor.path != pcgen_core::class_play::TargetPath::Clear
                || crate::combat::blinded(&d.class_play, id)
                || ["deaf", "deafened"]
                    .iter()
                    .any(|name| crate::combat::condition(&d.class_play, id, name))
                || !(1..=20).contains(roll)
            {
                return Err("Fascinate targets must actually see and hear the bard within 90 feet and have valid save inputs".into());
            }
            if d.class_play
                .bard
                .fascinate_immunity
                .get(id)
                .is_some_and(|until| *until > now)
            {
                return Err("A selected target has successful-save Fascinate immunity".into());
            }
        }
        let mut state = d.class_play.clone();
        crate::bard::spend_music_start(d, &mut state)?;
        let mut targets = Vec::new();
        let mut facts = Vec::new();
        if failed {
            state
                .scene
                .resources
                .daily
                .insert("bardic_music".into(), spent + 1);
            return crate::feature_resolution::finish(state,false,vec![format!("Deafness spoiled Fascinate activation (percentile {:?}, failure on 1-20). Standard action and one daily music use spent; no target SR/save resolved, fascination or successful-save immunity created.",deaf_roll)]);
        }
        facts.push(format!("Fascinate deafness activation percentile {:?}; target hearing and sight remain required. Native caster-level baseline after negative levels {base_cl}; current Hamper Magic applied once, effective CL {caster_level}. Perform DC and the printed Bard-level duration are unchanged.",deaf_roll));
        for (id, roll) in &r.will_rolls {
            crate::monk_actions::require_same_plane(&d.class_play, "self", id)?;
            let actor = d.class_play.scene.actors.get(id).ok_or("Unknown target")?;
            if id == "self"
                || actor.dead
                || actor.unconscious
                || crate::targeting::distance(source, actor) > 90
                || actor.path != pcgen_core::class_play::TargetPath::Clear
                || crate::combat::deafened(&d.class_play, id)
                || !(1..=20).contains(roll)
            {
                return Err("Fascinate target must see and hear the bard within 90 feet; supply a valid save die".into());
            }
            if d.class_play
                .bard
                .fascinate_immunity
                .get(id)
                .is_some_and(|until| *until > now)
            {
                return Err(
                    "A selected target is protected by a successful Fascinate save for 24 hours"
                        .into(),
                );
            }
            if crate::combat::immune(&state, id, BodyImmunity::MindAffecting) {
                facts.push(format!("{id}: immune to mind-affecting effects"));
                continue;
            }
            let resistance = d
                .class_play
                .scene
                .defenses
                .get(id)
                .ok_or("Record target defenses")?
                .spell_resistance;
            if resistance > 0 {
                let penetration = r
                    .penetration_rolls
                    .get(id)
                    .copied()
                    .filter(|n| (1..=20).contains(n))
                    .ok_or("Supply a caster-level d20 for each target with spell resistance")?;
                let check = u64::from(penetration) + u64::from(caster_level);
                facts.push(format!(
                    "{id}: caster-level check {check} vs spell resistance {resistance}"
                ));
                if check < u64::from(resistance) {
                    facts.push(format!("{id}: spell resistance prevented Fascinate"));
                    continue;
                }
            }
            let bonus = self.effective_save_bonus(d, id, SaveKind::Will)?;
            let saved =
                crate::feature_resolution::saving_throw_succeeds(d, id, *roll, bonus, total);
            if saved {
                state
                    .bard
                    .fascinate_immunity
                    .insert(id.clone(), now.checked_add(86400).ok_or("Time overflow")?);
            } else {
                targets.push(id.clone());
            }
            facts.push(format!(
                "{id}: Will {roll} + {bonus} vs Perform DC {total}; saved {saved}"
            ));
        }
        state
            .scene
            .resources
            .daily
            .insert("bardic_music".into(), spent + 1);
        state.bard.fascinate = Some(pcgen_core::bard::FascinatePerformance {
            targets,
            maximum_until: now
                .checked_add(u64::from(level) * 6)
                .ok_or("Time overflow")?,
            concentration_until: now.checked_add(6).ok_or("Time overflow")?,
        });
        crate::feature_resolution::finish(state, true, facts)
    }
}

impl Engine {
    pub fn maintain_fascinate(
        &self,
        d: &CharacterDraft,
        continue_performance: bool,
        obvious_threat: bool,
    ) -> Result<crate::class_play::PlayResult, String> {
        if continue_performance && !obvious_threat {
            crate::combat::require_patient_attention(d)?;
        }
        if continue_performance && !obvious_threat {
            crate::monk_actions::require_action_available(d)?;
            crate::combat::require_attention(d)?;
        }
        let mut state = d.class_play.clone();
        if !continue_performance || obvious_threat {
            state.bard.fascinate = None;
            return crate::feature_resolution::finish(
                state,
                true,
                vec!["Fascinate ended; obvious threats break the effect without a save.".into()],
            );
        }
        spend_music_start(d, &mut state)?;
        let now = state.scene.encounter.seconds;
        let p = state
            .bard
            .fascinate
            .as_mut()
            .ok_or("No Fascinate performance")?;
        if now > p.concentration_until || now >= p.maximum_until {
            return Err("Fascinate expired".into());
        }
        let bard = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or("Register self")?;
        if bard.dead || bard.unconscious {
            return Err("The bard cannot maintain concentration".into());
        }
        p.targets
            .retain(|id| fascinate_participants_eligible(&d.class_play, id));
        p.concentration_until = now
            .checked_add(6)
            .ok_or("Time overflow")?
            .min(p.maximum_until);
        crate::feature_resolution::finish(
            state,
            true,
            vec!["Fascinate concentration maintained for this round.".into()],
        )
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
    pub fn fascinate_potential_threat(
        &self,
        d: &CharacterDraft,
        skill: &str,
        roll: u32,
        saves: &std::collections::BTreeMap<String, u32>,
    ) -> Result<crate::class_play::PlayResult, String> {
        crate::combat::require_patient_attention(d)?;
        crate::combat::require_attention(d)?;
        require_injuries_resolved(&d.class_play)?;
        if performer_incapacitated(&d.class_play) || crate::combat::blinded(&d.class_play, "self") {
            return Err("A capable bard who can see the fascinated audience is required for a fresh threat-response Perform check".into());
        }
        let performer = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or("Register the actual performer")?;
        let p = d
            .class_play
            .bard
            .fascinate
            .as_ref()
            .ok_or("No Fascinate performance")?;
        let now = d.class_play.scene.encounter.seconds;
        if now >= p.concentration_until || now >= p.maximum_until {
            return Err("Fascinate expired".into());
        }
        if !self.bard_perform_qualification(d, Some(skill), 3.0)? {
            return Err("Choose a qualifying Perform skill".into());
        }
        if p.targets.len() != saves.len() || p.targets.iter().any(|id| !saves.contains_key(id)) {
            return Err("Supply a save for every currently fascinated target".into());
        }
        for target in &p.targets {
            crate::monk_actions::require_same_plane(&d.class_play, "self", target)?;
            let actor = d
                .class_play
                .scene
                .actors
                .get(target)
                .ok_or("Unknown fascinated audience member")?;
            if actor.dead
                || actor.unconscious
                || crate::targeting::distance(performer, actor) > 90
                || actor.path != pcgen_core::class_play::TargetPath::Clear
                || crate::combat::blinded(&d.class_play, target)
                || crate::combat::deafened(&d.class_play, target)
            {
                return Err("Reconcile the existing Fascinate audience: a fresh threat-response save requires actual mutual sight, hearing, attention and range".into());
            }
        }
        let dc = self.skill_check_total(d, skill, Some(roll), false)?;
        let mut state = d.class_play.clone();
        let mut freed = Vec::new();
        let mut facts = Vec::new();
        for (target, die) in saves {
            if !(1..=20).contains(die) {
                return Err("Supply a d20 roll from 1 to 20".into());
            }
            let bonus = self.effective_save_bonus(d, target, pcgen_core::magic::SaveKind::Will)?;
            let saved =
                crate::feature_resolution::saving_throw_succeeds(d, target, *die, bonus, dc);
            if saved {
                freed.push(target.clone());
                state.bard.fascinate_immunity.insert(
                    target.clone(),
                    now.checked_add(86400).ok_or("Time overflow")?,
                );
            }
            facts.push(format!("Potential threat: {target} Will {die} + {bonus} vs new Perform DC {dc}; saved {saved}"));
        }
        state
            .bard
            .fascinate
            .as_mut()
            .expect("performance exists")
            .targets
            .retain(|id| !freed.contains(id));
        crate::feature_resolution::finish(state, true, facts)
    }
}

impl Engine {
    pub fn bard_suggestion(
        &self,
        d: &CharacterDraft,
        r: &pcgen_core::bard::BardSuggestionRequest,
    ) -> Result<crate::class_play::PlayResult, String> {
        self.bard_suggestion_with_lowered_sr(d, r, &std::collections::BTreeSet::new())
    }
    pub fn require_bard_suggestion_history_edit(
        &self,
        before: &CharacterDraft,
        after: &CharacterDraft,
    ) -> Result<(), String> {
        if before.class_play.bard.bard_suggestion_suppressions
            != after.class_play.bard.bard_suggestion_suppressions
        {
            return Err("Use source-specific Bard Suggestion suppression operations instead of rewriting current suppression evidence".into());
        }
        if before.class_play.bard.bard_suggestion_sources
            != after.class_play.bard.bard_suggestion_sources
            || before.class_play.bard.bard_suggestions != after.class_play.bard.bard_suggestions
        {
            return Err("Use actual Bard Suggestion delivery, resistance and task-completion operations instead of rewriting original parameters or task state".into());
        }
        Ok(())
    }
    pub fn bard_suggestion_with_lowered_sr(
        &self,
        d: &CharacterDraft,
        r: &pcgen_core::bard::BardSuggestionRequest,
        lowered_targets: &std::collections::BTreeSet<String>,
    ) -> Result<crate::class_play::PlayResult, String> {
        self.bard_suggestion_with_context(d, r, lowered_targets, None)
    }
    pub fn bard_suggestion_with_context(
        &self,
        d: &CharacterDraft,
        r: &pcgen_core::bard::BardSuggestionRequest,
        lowered_targets: &std::collections::BTreeSet<String>,
        deaf_roll: Option<u32>,
    ) -> Result<crate::class_play::PlayResult, String> {
        crate::combat::require_patient_attention(d)?;
        if lowered_targets
            .iter()
            .any(|target| !r.targets.contains_key(target))
        {
            return Err("Lowered SR facts must belong to selected Suggestion recipients".into());
        }
        crate::monk_actions::require_action_available(d)?;
        crate::combat::require_attention(d)?;
        use pcgen_core::{class_play::BodyImmunity, magic::SaveKind};
        let level = self.bardic_music_progression_level(d);
        let required = if r.mass { 18 } else { 6 };
        let ranks = if r.mass { 21.0 } else { 9.0 };
        if level < required || !self.bard_perform_qualification(d, None, ranks)? {
            return Err(
                "Bard level and Perform ranks do not qualify for this suggestion ability".into(),
            );
        }
        if r.instruction.trim().is_empty()
            || r.instruction.len() > 2000
            || !r.reasonable_and_not_obviously_harmful
        {
            return Err(
                "Supply a reasonable, non-harmful suggestion of one or two sentences".into(),
            );
        }
        if r.targets.is_empty() || (!r.mass && r.targets.len() != 1) {
            return Err("Choose one fascinated target, or use Mass Suggestion".into());
        }
        for (target, input) in &r.targets {
            if !fascinated_for_suggestion(d, target)
                || !input.understands_language
                || !(1..=20).contains(&input.will_roll)
                || input.reasonable_save_penalty > 2
            {
                return Err("Targets must have current Fascinate or its exact tracked own-turn maintenance boundary, understand the language, and have valid save inputs".into());
            }
        }
        let deaf = ["deaf", "deafened"]
            .iter()
            .any(|name| crate::combat::condition(&d.class_play, "self", name));
        let failed = if deaf {
            deaf_roll.filter(|die| (1..=100).contains(die)).ok_or(
                "Suggestion while deaf requires the actual bardic music activation percentile",
            )? <= 20
        } else {
            if deaf_roll.is_some() {
                return Err("A hearing bard does not make a deafness activation roll".into());
            }
            false
        };
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(snapshot.diagnostics.join("; "));
        }
        let charisma = *snapshot.stats.get("CHA").ok_or("Charisma unavailable")?;
        let dc = 10 + (level / 2) as i32 + (charisma - 10).div_euclid(2);
        if d.class_play
            .scene
            .encounter
            .combat
            .get("self")
            .is_some_and(|profile| profile.hit_dice > d.total_level())
        {
            return Err("Bard music SLA caster levels with additional racial or external Hit Dice require source-aware reconciliation".into());
        }
        let base_cl = d.total_level().saturating_sub(
            crate::necromancy::negative_levels(&d.class_play, "self").max(0) as u32,
        );
        let caster_level = u32::try_from(crate::spellthief::hampered_caster_level(
            &d.class_play,
            "self",
            i32::try_from(base_cl).map_err(|_| "Suggestion caster level overflow")?,
        )?)
        .map_err(|_| "Negative Suggestion caster level")?;
        let mut state = d.class_play.clone();
        let mut facts = Vec::new();
        let duration = u64::from(caster_level)
            .checked_mul(3600)
            .ok_or("Suggestion duration overflow")?;
        let expires = state
            .scene
            .encounter
            .seconds
            .checked_add(duration)
            .ok_or("Suggestion expiration overflow")?;
        facts.push(format!("Suggestion native caster-level baseline after negative levels {base_cl}; current Hamper Magic applied once, effective CL {caster_level}. Printed Bard-level save DC remains {dc}; equivalent Suggestion duration {duration} seconds, expires at second {expires} or actual task completion. Successful effects retain captured parameters for later resistance and expiration."));
        spend_music_start(d, &mut state)?;
        if let Some(performance) = state.bard.fascinate.as_mut() {
            performance.concentration_until = state
                .scene
                .encounter
                .seconds
                .checked_add(6)
                .ok_or("Suggestion concentration time overflow")?
                .min(performance.maximum_until);
        }
        if failed {
            facts.push(format!("Deafness spoiled Suggestion/Mass Suggestion (percentile {:?}, failure on 1-20). Its standard action is spent; the class ability's no-additional-music-use exception remains. Existing Fascinate concentration is preserved for this combined action. No new task, source record, target SR/save or Fascinate immunity is created.",deaf_roll));
            return crate::feature_resolution::finish(state, false, facts);
        }
        facts.push(format!("Suggestion deafness activation percentile {:?}; no additional bardic music use is charged.",deaf_roll));
        for (target, input) in &r.targets {
            if !fascinated_for_suggestion(d, target)
                || !input.understands_language
                || !(1..=20).contains(&input.will_roll)
                || input.reasonable_save_penalty > 2
            {
                return Err("Targets must have current Fascinate or its exact tracked own-turn maintenance boundary, understand the language, and have valid save inputs".into());
            }
            if crate::combat::immune(&state, target, BodyImmunity::MindAffecting) {
                facts.push(format!("{target}: immune"));
                continue;
            }
            let sr = self.encounter_spell_defenses(d, target)?.spell_resistance;
            let protection = self.encounter_protections(d, target)?;
            let lowered =
                crate::spell_resistance::lowered(d, target, lowered_targets.contains(target))?;
            if protection.spell_immunity && !lowered {
                facts.push(format!(
                    "{target}: SR-style spell immunity stopped Suggestion"
                ));
                continue;
            }
            if sr > 0 && !lowered {
                let die = input
                    .penetration_roll
                    .filter(|n| (1..=20).contains(n))
                    .ok_or("Supply a caster-level penetration d20")?;
                if u64::from(die) + u64::from(caster_level) < u64::from(sr) {
                    facts.push(format!("{target}: spell resistance stopped Suggestion (caster level {caster_level})"));
                    continue;
                }
            }
            if lowered {
                facts.push(format!("{target}: supplied actual lowered-resistance fact bypasses the initial SR check; resolve the one pending restored-SR check when resistance returns against the ongoing suggestion."));
            }
            let bonus = self.effective_save_bonus(d, target, SaveKind::Will)?
                - input.reasonable_save_penalty as i32;
            let saved = crate::feature_resolution::saving_throw_succeeds(
                d,
                target,
                input.will_roll,
                bonus,
                i64::from(dc),
            );
            if !saved {
                let key = format!(
                    "suggestion-{}-{}",
                    state.revision,
                    state.bard.bard_suggestions.len()
                );
                state.bard.bard_suggestion_sources.insert(
                    key.clone(),
                    pcgen_core::bard::BardSuggestionSource {
                        target: target.clone(),
                        started: state.scene.encounter.seconds,
                        bard_level: level,
                        native_hit_dice: d.total_level(),
                        baseline_caster_level: base_cl,
                        caster_level,
                        save_dc: dc,
                        mass: r.mass,
                        duration_seconds: duration,
                        expires,
                        hamper: d
                            .class_play
                            .martial_stealth
                            .hampered_magic
                            .get("self")
                            .filter(|effect| effect.expires > d.class_play.scene.encounter.seconds)
                            .cloned(),
                    },
                );
                state.bard.bard_suggestions.insert(
                    key,
                    pcgen_core::bard::BardSuggestion {
                        resistance: Some(pcgen_core::bard::SuggestionResistance {
                            caster_level,
                            lowered_on_delivery: lowered,
                            resisted: if lowered { None } else { Some(false) },
                            die: if sr > 0 && !lowered {
                                input.penetration_roll
                            } else {
                                None
                            },
                        }),
                        target: target.clone(),
                        instruction: r.instruction.clone(),
                        expires,
                        completed: false,
                    },
                );
            }
            facts.push(format!(
                "{target}: Suggestion Will {} + {bonus} vs DC {dc}; saved {saved}",
                input.will_roll
            ));
        }
        facts.push("One standard action spent on Suggestion/Mass Suggestion; no additional bardic music use spent. This permitted combined use preserves Fascinate concentration for this round without a second maintenance action. End each suggestion when its task is completed.".into());
        crate::feature_resolution::finish(state, true, facts)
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
    pub fn record_bard_suggestion_suppression(
        &self,
        d: &CharacterDraft,
        key: &str,
        source: &str,
        present: bool,
    ) -> Result<crate::class_play::PlayResult, String> {
        let source = source.trim();
        if source.is_empty() || source.len() > 1000 {
            return Err(
                "Identify the actual magic-suppression source affecting this Suggestion recipient"
                    .into(),
            );
        }
        let effect = d
            .class_play
            .bard
            .bard_suggestions
            .get(key)
            .ok_or("Select an existing native Bard Suggestion task")?;
        if present && (effect.completed || effect.expires <= d.class_play.scene.encounter.seconds) {
            return Err(
                "Only an unended, unexpired Suggestion can acquire a new suppression source".into(),
            );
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
                .ok_or("No suppression source is recorded for this task")?;
            if !sources.remove(source) {
                return Err("No matching actual suppression source on this task".into());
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
        crate::feature_resolution::finish(state,true,vec![format!("Bard Suggestion {key}, recipient {}: suppression source {source}, present {present}; {remaining} independent sources remain, task influence currently active {active}. Original expiry {} and spent actions/resources remain. Suppression pauses influence, not duration; removing a source cannot revive a completed, resisted or expired task. Area geometry and actual arrival/departure were adjudicated externally.",effect.target,effect.expires)])
    }
    pub fn resolve_suggestion_restored_sr(
        &self,
        d: &CharacterDraft,
        key: &str,
        roll: Option<u32>,
        resistance_restored: bool,
    ) -> Result<crate::class_play::PlayResult, String> {
        let effect = d
            .class_play
            .bard
            .bard_suggestions
            .get(key)
            .filter(|effect| {
                !effect.completed && effect.expires > d.class_play.scene.encounter.seconds
            })
            .ok_or("Select an ongoing Suggestion")?;
        let original = effect
            .resistance
            .as_ref()
            .filter(|resistance| resistance.lowered_on_delivery && resistance.resisted.is_none())
            .ok_or("This Suggestion has no pending first resistance check")?;
        if !resistance_restored || crate::spell_resistance::lowered(d, &effect.target, false)? {
            return Err(
                "Confirm that this recipient's resistance returned on its actual next turn",
            )?;
        }
        let sr = self
            .encounter_spell_defenses(d, &effect.target)?
            .spell_resistance;
        let immunity = self
            .encounter_protections(d, &effect.target)?
            .spell_immunity;
        let die = if sr > 0 && !immunity {
            Some(
                roll.filter(|die| (1..=20).contains(die))
                    .ok_or("Supply the original caster's penetration d20")?,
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
            .ok_or("Suggestion unavailable")?;
        let resistance = effect
            .resistance
            .as_mut()
            .ok_or("Original resistance state unavailable")?;
        resistance.resisted = Some(resisted);
        resistance.die = die;
        if resisted {
            effect.completed = true;
        }
        crate::feature_resolution::finish(state,!resisted,vec![format!("Suggestion {key}: first restored-SR check, frozen caster level {}, current SR {sr}, die {die:?}, SR-style immunity {immunity}; resisted {resisted}. A resisted effect ends only for this recipient; this result cannot be rerolled by restoring resistance again.",original.caster_level)])
    }
    pub fn dispel_bard_suggestion(
        &self,
        d: &CharacterDraft,
        key: &str,
        dispel_id: &str,
        die: Option<u32>,
        legal_effect_path: bool,
    ) -> Result<crate::class_play::PlayResult, String> {
        if !legal_effect_path || !self.bard_suggestion_active(d, key) {
            return Err("Select one actual active Suggestion effect and confirm the legal targeted-effect path; suppression interactions require separate resolution".into());
        }
        let effect = d
            .class_play
            .bard
            .bard_suggestions
            .get(key)
            .ok_or("Unknown Suggestion")?;
        let original_cl = d
            .class_play
            .bard
            .bard_suggestion_sources
            .get(key)
            .map(|source| source.caster_level)
            .or_else(|| effect.resistance.as_ref().map(|source| source.caster_level))
            .ok_or("Original Suggestion caster level unavailable")?;
        let dispel = d
            .class_play
            .scene
            .cast_effects
            .get(dispel_id)
            .ok_or("Cast and record the actual Dispel Magic first")?;
        if dispel.ended
            || dispel.round >= dispel.rounds
            || !dispel.resolved.is_empty()
            || dispel.requires_touch
            || dispel.native_ranged_attack_required
            || dispel.bound_target.is_some()
        {
            return Err("Use an unused completed non-touch Dispel Magic delivery targeted at this single effect, not a bound creature-wide delivery".into());
        }
        let definition = self
            .pack()
            .spells
            .values()
            .find(|spell| {
                spell.name.eq_ignore_ascii_case(&dispel.spell)
                    || spell.id.eq_ignore_ascii_case(&dispel.spell)
            })
            .ok_or("Dispel spell definition unavailable")?;
        if !matches!(
            definition.name.to_ascii_lowercase().as_str(),
            "dispel magic"
                | "greater dispel magic"
                | "dispel magic, greater"
                | "dispel magic (greater)"
        ) {
            return Err(
                "This operation supports Dispel Magic and Greater Dispel Magic only".into(),
            );
        }
        let maximum = match &dispel.impact {
            Some(pcgen_core::combat::TouchImpact::Dispel { maximum_bonus }) => {
                i32::try_from(*maximum_bonus).map_err(|_| "Dispel cap overflow")?
            }
            _ => return Err("Native structured dispel impact required".into()),
        };
        let caster = dispel
            .caster_actor
            .as_deref()
            .unwrap_or(match &dispel.origin {
                pcgen_core::class_play::EffectOrigin::Spell => "self",
                pcgen_core::class_play::EffectOrigin::SpellLike { actor_id, .. } => {
                    actor_id.as_str()
                }
            });
        let source = d
            .class_play
            .scene
            .actors
            .get(caster)
            .ok_or("Register the actual dispeller")?;
        let recipient = d
            .class_play
            .scene
            .actors
            .get(&effect.target)
            .ok_or("Register the actual Suggestion recipient")?;
        let source_plane = d
            .class_play
            .scene
            .casting_planes
            .get(dispel_id)
            .copied()
            .unwrap_or_else(|| crate::monk_actions::actor_plane(&d.class_play, caster));
        let target_plane = crate::monk_actions::actor_plane(&d.class_play, &effect.target);
        if !self.spell_reaches_between_planes(source_plane, target_plane, &dispel.spell)? {
            return Err("Dispel Magic cannot reach this effect across the actual planes".into());
        }
        let multiplier = if dispel
            .prepared_metamagic
            .contains(&pcgen_core::magic::SpellRule::Enlarge)
        {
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
        .ok_or("Dispel range unavailable")?;
        if crate::targeting::distance(source, recipient) > range {
            return Err("The actual Suggestion effect is outside Dispel Magic's range".into());
        }
        let own = caster == "self"; // Native Bard task delivery records originate from self.
        let dc = 11 + i64::from(original_cl);
        let passed = if own {
            true
        } else {
            let die = die
                .filter(|die| (1..=20).contains(die))
                .ok_or("Supply the actual dispel-check d20")?;
            i64::from(die) + i64::from(dispel.caster_level.min(maximum)) >= dc
        };
        let mut state = d.class_play.clone();
        if passed {
            state
                .bard
                .bard_suggestions
                .get_mut(key)
                .ok_or("Suggestion disappeared")?
                .completed = true;
        }
        let facts=vec![format!("Dispel delivery {dispel_id} against Bard Suggestion {key}: original CL {original_cl}, DC {dc}, dispeller {caster}, original-caster automatic success {own}, d20 {die:?}, capped CL {}, success {passed}. This one targeted effect delivery is consumed on success or failure. No additional action, slot, component, save or SR check is charged; no unrelated recipient/task is changed.",dispel.caster_level.min(maximum))];
        let delivery = state
            .scene
            .cast_effects
            .get_mut(dispel_id)
            .ok_or("Dispel delivery disappeared")?;
        delivery.ended = true;
        delivery.resolved.insert(
            format!("bard-suggestion:{key}"),
            pcgen_core::class_play::DefenseOutcome {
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
        crate::feature_resolution::finish(state, passed, facts)
    }
    pub fn complete_bard_suggestion(
        &self,
        d: &CharacterDraft,
        key: &str,
    ) -> Result<crate::class_play::PlayResult, String> {
        let mut state = d.class_play.clone();
        state
            .bard
            .bard_suggestions
            .get_mut(key)
            .ok_or("Unknown suggestion")?
            .completed = true;
        crate::feature_resolution::finish(
            state,
            true,
            vec!["Suggested task completed; its effect ended.".into()],
        )
    }
}

impl Engine {
    pub fn select_bardic_knack(
        &self,
        d: &CharacterDraft,
        source: &str,
        historical: bool,
    ) -> Result<crate::class_play::PlayResult, String> {
        if d.level_in_class("Bard") == 0
            || source.trim().is_empty()
            || source.len() > 1000
            || d.class_play.bard.bardic_knack_source.is_some()
            || !d.class_play.bard.bardic_knowledge_events.is_empty()
        {
            return Err("Select Bardic Knack at Bard 1 before using the replaced Bardic Knowledge; supply its actual acquisition source".into());
        }
        if d.level_in_class("Bard") > 1 && !historical {
            return Err(
                "Confirm actual selection at Bard 1; this operation does not retrain later levels"
                    .into(),
            );
        }
        let mut state = d.class_play.clone();
        state.bard.bardic_knack_source = Some(source.trim().into());
        crate::feature_resolution::finish(state,true,vec![format!("Bardic Knack replaces Bardic Knowledge. Rolled shared skill checks may substitute rounded-up half actual Bard level; actual ranks, training and take-10 totals remain unchanged. Source: {source}")])
    }
}

impl Engine {
    /// Each Perform specialty qualifies independently; ranks never pool together.
    pub(crate) fn bard_perform_qualification(
        &self,
        d: &CharacterDraft,
        selected: Option<&str>,
        minimum: f64,
    ) -> Result<bool, String> {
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
            qualifies |= self.actual_skill_ranks(d, &skill.id)? >= minimum;
        }
        Ok(qualifies)
    }
}
