//! Social checks update attitudes without granting command or changing allegiance.
use crate::{class_play::PlayResult, CharacterDraft, Engine, EngineError, EngineResult};
use pcgen_core::{class_play::TargetPath, social::*};

/// SRD Diplomacy, Influencing NPC Attitudes. Low checks can worsen attitudes.
fn attitude_after(initial: Attitude, total: i64) -> Attitude {
    use Attitude::*;
    let (fallback, thresholds): (Attitude, &[(i64, Attitude)]) = match initial {
        Hostile => (
            Hostile,
            &[
                (20, Unfriendly),
                (25, Indifferent),
                (35, Friendly),
                (50, Helpful),
            ],
        ),
        Unfriendly => (
            Hostile,
            &[
                (5, Unfriendly),
                (15, Indifferent),
                (25, Friendly),
                (40, Helpful),
            ],
        ),
        Indifferent => (
            Unfriendly,
            &[(1, Indifferent), (15, Friendly), (30, Helpful)],
        ),
        Friendly => (Indifferent, &[(1, Friendly), (20, Helpful)]),
        Helpful => (Friendly, &[(1, Helpful)]),
    };
    thresholds
        .iter()
        .rev()
        .find(|(dc, _)| total >= *dc)
        .map_or(fallback, |(_, a)| *a)
}

impl Engine {
    pub fn rushed_communication_diplomacy(
        &self,
        d: &CharacterDraft,
        r: &RushedDiplomacyRequest,
    ) -> EngineResult<PlayResult> {
        crate::monk_actions::require_action_available(d).map_err(EngineError::from_legacy)?;
        crate::combat::require_attention(d).map_err(EngineError::from_legacy)?;
        if !crate::divine_mind::communication_rushed(d)
            || !r.actual_context
            || r.event.trim().is_empty()
            || r.event.len() > 200
            || d.class_play.scene.rushed_diplomacy.contains_key(&r.event)
            || r.source.trim().is_empty()
            || r.source.len() > 4000
            || !(1..=20).contains(&r.die)
            || r.target == "self"
            || r.target_languages.len() > 100
            || r.target_languages
                .iter()
                .any(|language| language.trim().is_empty() || language.len() > 100)
        {
            return Err(EngineError::invalid_input("Require focused Communication mantle and a unique actual rushed social interaction with valid dice/languages and source evidence"));
        }
        if !d
            .class_play
            .combat
            .tactics
            .reactive_actions
            .as_ref()
            .is_some_and(|turn| turn.own_turn_open)
        {
            return Err(EngineError::rule_failure(
                "Track the actual own turn for this full-round interaction",
            ));
        }
        crate::monk_actions::require_same_plane(&d.class_play, "self", &r.target)?;
        if crate::necromancy::score_for_character(d, &r.target, "INT")
            .map_err(EngineError::from_legacy)?
            < 3
            || !self
                .spoken_communication(d, &r.target, &r.target_languages, r.audible)
                .map_err(EngineError::from_legacy)?
                .can_converse
        {
            return Err(EngineError::rule_failure("Require an intelligent registered interlocutor and actual mutual spoken communication"));
        }
        if d.class_play
            .scene
            .social_attitudes
            .get(&r.target)
            .is_some_and(|initial| *initial != r.initial)
        {
            return Err(EngineError::rule_failure(
                "Initial attitude disagrees with the saved current attitude",
            ));
        }
        let total = self
            .skill_check_total(d, "Diplomacy", Some(r.die), true)
            .map_err(EngineError::from_legacy)?
            - 5;
        let result = attitude_after(r.initial, total);
        let mut state = d.class_play.clone();
        crate::reactive_actions::spend_full_round_action(&mut state)
            .map_err(EngineError::from_legacy)?;
        state
            .scene
            .social_attitudes
            .insert(r.target.clone(), result);
        let seconds = state.scene.encounter.seconds;
        state.scene.rushed_diplomacy.insert(
            r.event.clone(),
            RushedDiplomacyOutcome {
                event: r.event.clone(),
                target: r.target.clone(),
                die: r.die,
                total,
                initial: r.initial,
                result,
                seconds,
                source: r.source.trim().into(),
            },
        );
        crate::primitives::sla::finish_checked(state,result>r.initial,vec![format!("Communication mantle rushed Diplomacy: native skill total with focused competence bonus, then -5 rushed penalty = {total}; {:?} -> {result:?}. Full-round action spent; focus retained. Attitude is not control or alliance. The actual interaction and any renewed-attempt permission are sourced facts. Source: {}",r.initial,r.source)])
    }
    /// Perform new uninterrupted work; the legacy entry imports elapsed work.
    pub fn perform_wild_empathy(
        &self,
        draft: &CharacterDraft,
        r: &WildEmpathyRequest,
        uninterrupted: bool,
    ) -> EngineResult<PlayResult> {
        self.perform_wild_empathy_with_fate(draft, r, uninterrupted, None)
    }
    pub fn perform_wild_empathy_with_fate(
        &self,
        draft: &CharacterDraft,
        r: &WildEmpathyRequest,
        uninterrupted: bool,
        fate: Option<&pcgen_core::fate_granted::FateCheckChoice>,
    ) -> EngineResult<PlayResult> {
        crate::combat::require_patient_attention(draft).map_err(EngineError::from_legacy)?;
        validate_empathy_time(r)?;
        if !uninterrupted || r.interaction_seconds < 6 {
            return Err(EngineError::invalid_input("Confirm uninterrupted Wild Empathy work lasting at least the initial full-round action; shorter completed work needs the separately adjudicated completed-interaction API"));
        }
        if crate::mantle_confusion::confused(draft, "self")
            && !draft
                .class_play
                .combat
                .tactics
                .confusion_turn
                .is_some_and(|(_, behavior)| {
                    behavior == pcgen_core::combat::ConfusionBehavior::ActNormally
                })
        {
            return Err(EngineError::rule_failure("This deliberate interaction while confused requires Act Normally; intervening behavior remains externally resolved"));
        }
        let mut working = draft.clone();
        crate::monk_actions::require_action_available(draft).map_err(EngineError::from_legacy)?;
        crate::reactive_actions::spend_full_round_action(&mut working.class_play)
            .map_err(EngineError::from_legacy)?;
        let elapsed = self.advance_ability_time(&working, r.interaction_seconds)?;
        working.class_play = elapsed.state;
        let mut result = self.wild_empathy_with_fate(&working, r, fate)?;
        result.facts.splice(0..0, elapsed.facts);
        result.facts.push(format!("Completed {} seconds of uninterrupted Wild Empathy work; the initial full round was spent. Subsequent actual turns, maintained mutual observation and intervening behavior were explicitly adjudicated.",r.interaction_seconds));
        Ok(result)
    }
    /// Resolve an ordinary completed interaction. Rushed/specially timed attempts
    /// and campaign-specific retry rulings are not inferred by this entry point.
    pub fn wild_empathy(
        &self,
        draft: &CharacterDraft,
        r: &WildEmpathyRequest,
    ) -> EngineResult<PlayResult> {
        self.wild_empathy_with_fate(draft, r, None)
    }

    fn resolve_wild_empathy_level(
        &self,
        draft: &CharacterDraft,
        class: &str,
    ) -> EngineResult<(u32, std::collections::BTreeMap<String, u32>)> {
        if class == "Divine Mind" && !crate::divine_mind::natural_world_empathy(draft) {
            return Err(EngineError::rule_failure("Divine Mind Wild Empathy requires an acquired, currently available Natural World mantle"));
        }
        if class == "Ardent" && !crate::ardent::mantle_granted(draft, "Natural World") {
            return Err(EngineError::rule_failure(
                "Ardent Wild Empathy requires its actually acquired Natural World mantle",
            ));
        }
        if ["Divine Mind", "Ardent"].contains(&class)
            && crate::necromancy::negative_levels(&draft.class_play, "self") > 0
        {
            return Err(EngineError::needs_ruling("Natural World Wild Empathy with negative levels requires source-aware manifester-level reconciliation; current class level alone cannot stand in for it"));
        }
        if class == "Druid" && !crate::druid_actions::druid_abilities_available(draft) {
            return Err(EngineError::rule_failure("The current alignment or unresolved Druid loss prevents Druid Wild Empathy; independently acquired Ranger Wild Empathy remains separate"));
        }
        let effective = crate::engine::effective_class_levels(self.pack(), draft)
            .iter()
            .find(|l| l.class_id.eq_ignore_ascii_case(class))
            .map_or(0, |l| l.level);
        if effective == 0 {
            return Err(EngineError::rule_failure(format!(
                "No {class} wild empathy acquired"
            )));
        }
        let mut level_components = std::collections::BTreeMap::new();
        let base_level = if class == "Ardent" {
            draft.level_in_class("Ardent")
        } else if class == "Divine Mind" {
            draft.level_in_class("Divine Mind").saturating_sub(4)
        } else {
            effective
        };
        level_components.insert(class.to_string(), base_level);
        if class == "Ranger" && self.selected_class_pair_feat(draft, "Devoted Tracker") {
            level_components.insert(
                "Paladin (Devoted Tracker)".into(),
                draft.level_in_class("Paladin"),
            );
        }
        let level = level_components.values().try_fold(0u32, |sum, part| {
            sum.checked_add(*part)
                .ok_or_else(|| EngineError::overflow("Wild Empathy level contribution overflow"))
        })?;
        Ok((level, level_components))
    }

    fn resolve_wild_empathy_target_penalty(
        &self,
        draft: &CharacterDraft,
        r: &WildEmpathyRequest,
        class: &str,
    ) -> EngineResult<i32> {
        let origin = draft
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or_else(|| EngineError::missing_evidence("Register self first"))?;
        let target = draft
            .class_play
            .scene
            .actors
            .get(&r.target)
            .ok_or_else(|| EngineError::missing_evidence("Unknown target"))?;
        if origin.dead
            || origin.unconscious
            || !target.living()
            || target.unconscious
            || crate::combat::condition(&draft.class_play, &r.target, "unconscious")
            || crate::targeting::distance(origin, target) > 30
            || !matches!(
                target.path,
                TargetPath::Clear | TargetPath::TransparentSolid
            )
        {
            return Err(EngineError::rule_failure(
                "Participants must be conscious, within 30 feet, and able to study each other",
            ));
        }
        let creature_type = target
            .creature_type
            .trim()
            .to_ascii_lowercase()
            .replace(' ', "_");
        match creature_type.as_str() {
            "animal" => Ok(0),
            "magical_beast" => {
                if class == "Spirit Shaman" {
                    return Err(EngineError::rule_failure("Spirit Shaman Wild Empathy affects animals only; it cannot influence a magical beast, even one with Intelligence 1 or 2"));
                }
                let intelligence = draft
                    .class_play
                    .scene
                    .encounter
                    .combat
                    .get(&r.target)
                    .ok_or_else(|| {
                        EngineError::missing_evidence("Record the magical beast's Intelligence")
                    })?
                    .intelligence;
                if !(1..=2).contains(&intelligence) {
                    return Err(EngineError::rule_failure(
                        "Magical beast Intelligence must be 1 or 2",
                    ));
                }
                Ok(-4)
            }
            _ => Err(EngineError::rule_failure(
                "Wild empathy affects animals or eligible magical beasts",
            )),
        }
    }

    pub fn wild_empathy_with_fate(
        &self,
        draft: &CharacterDraft,
        r: &WildEmpathyRequest,
        fate: Option<&pcgen_core::fate_granted::FateCheckChoice>,
    ) -> EngineResult<PlayResult> {
        crate::combat::require_patient_attention(draft).map_err(EngineError::from_legacy)?;
        let mut context = draft.clone();
        let fate_bonus = if let Some(choice) = fate {
            if !choice.before_roll || choice.event.trim().is_empty() || choice.event.len() > 200 {
                return Err(EngineError::invalid_input(
                    "Choose Fate before the actual Wild Empathy roll and identify its unique event",
                ));
            }
            crate::fate_granted::consume(
                draft,
                &mut context.class_play,
                &choice.class_id,
                &format!("wild-empathy:{}", choice.event),
                r.die,
                &choice.source,
            )?
        } else {
            0
        };
        let draft = &context;
        crate::monk_actions::require_action_available(draft).map_err(EngineError::from_legacy)?;
        crate::combat::require_attention(draft).map_err(EngineError::from_legacy)?;
        if ["dazed", "fascinated", "panicked"]
            .iter()
            .any(|name| crate::combat::condition(&draft.class_play, "self", name))
        {
            return Err(EngineError::rule_failure(
                "The current condition prevents a deliberate Wild Empathy interaction",
            ));
        }
        crate::monk_actions::require_same_plane(&draft.class_play, "self", &r.target)?;
        validate_empathy_time(r)?;
        if !(1..=20).contains(&r.die) {
            return Err(EngineError::invalid_input(
                "Supply an actual Wild Empathy d20 roll from 1 to 20",
            ));
        }
        if !r.mutual_observation || r.target == "self" {
            return Err(EngineError::rule_failure(
                "Wild empathy requires mutual observation of a separate creature",
            ));
        }
        let class = match r.class {
            WildEmpathyClass::Druid => "Druid",
            WildEmpathyClass::Ranger => "Ranger",
            WildEmpathyClass::SpiritShaman => "Spirit Shaman",
            WildEmpathyClass::DivineMind => "Divine Mind",
            WildEmpathyClass::Ardent => "Ardent",
        };
        let (level, level_components) = self.resolve_wild_empathy_level(draft, class)?;
        let penalty = self.resolve_wild_empathy_target_penalty(draft, r, class)?;
        if draft
            .class_play
            .scene
            .social_attitudes
            .get(&r.target)
            .is_some_and(|a| *a != r.initial_attitude)
        {
            return Err(EngineError::rule_failure(
                "Initial attitude disagrees with the saved encounter attitude",
            ));
        }
        let snapshot = self.evaluate(draft);
        if !snapshot.is_available() {
            return Err(EngineError::rule_failure(snapshot.diagnostics.join("; ")));
        }
        let charisma = (snapshot
            .stats
            .get("CHA")
            .ok_or_else(|| EngineError::rule_data("Charisma unavailable"))?
            - 10)
            .div_euclid(2);
        let handle_ranks = if self
            .pack()
            .skills
            .values()
            .any(|skill| skill.name.eq_ignore_ascii_case("Handle Animal"))
        {
            self.actual_skill_ranks(draft, "Handle Animal")
                .map_err(EngineError::from_legacy)?
        } else {
            0.0
        };
        let synergy = if handle_ranks >= 5.0 { 2 } else { 0 };
        let link = if self.bound_companion_growth(draft, &r.target)?.is_some() {
            4
        } else {
            0
        };
        let condition_penalty =
            crate::combat::ability_check_condition_penalty(&draft.class_play, "self")
                + crate::necromancy::negative_levels(&draft.class_play, "self");
        let total = i64::from(synergy)
            + i64::from(link)
            + i64::from(r.die)
            + i64::from(level)
            + i64::from(charisma)
            + i64::from(penalty)
            - i64::from(condition_penalty)
            + i64::from(fate_bonus);
        let attitude = attitude_after(r.initial_attitude, total);
        let mut state = draft.class_play.clone();
        state
            .scene
            .social_attitudes
            .insert(r.target.clone(), attitude);
        let acquisition_source = if class == "Ardent" {
            crate::ardent::granted_mantle(draft, "Natural World")
                .map(|record| record.source.clone())
        } else if class == "Divine Mind" {
            crate::divine_mind::granted_mantle(draft, "Natural World")
                .map(|record| record.source.clone())
        } else {
            None
        };
        let seconds = state.scene.encounter.seconds;
        state
            .scene
            .wild_empathy_outcomes
            .push(pcgen_core::social::WildEmpathyOutcome {
                fate_bonus,
                class_id: class.into(),
                target: r.target.clone(),
                level_contribution: level,
                die: r.die,
                charisma,
                target_adjustment: penalty,
                synergy,
                companion_link: link,
                condition_penalty,
                total,
                initial: r.initial_attitude,
                result: attitude,
                seconds,
                interaction_seconds: r.interaction_seconds,
                timing_source: r.timing_source.clone(),
                level_components,
                acquisition_source,
            });
        state.revision = state
            .revision
            .checked_add(1)
            .ok_or_else(|| EngineError::overflow("Revision overflow"))?;
        Ok(PlayResult { state, success: attitude > r.initial_attitude, facts: vec![
            format!("Wild empathy: {} + effective {class} Wild Empathy contribution {level} + Charisma {charisma} + target adjustment {penalty} + Handle Animal synergy {synergy} + companion Link {link} - condition/negative-level check penalty {condition_penalty} + Fate granted bonus {fate_bonus} = {total}", r.die),
            format!("{}: {:?} -> {:?}; attitude changes do not grant control or change allegiance", r.target, r.initial_attitude, attitude),
        ] })
    }
}

fn validate_empathy_time(r: &WildEmpathyRequest) -> EngineResult<()> {
    if !(1..=86400).contains(&r.interaction_seconds) {
        return Err(EngineError::invalid_input(
            "Record actual completed interaction from 1 to 86400 seconds",
        ));
    }
    if r.timing_source
        .as_ref()
        .is_some_and(|source| source.trim().is_empty() || source.len() > 1000)
    {
        return Err(EngineError::invalid_input(
            "Timing adjudication needs a bounded nonempty actual source",
        ));
    }
    if r.interaction_seconds < 60 && r.timing_source.is_none() {
        return Err(EngineError::needs_ruling("Wild Empathy normally takes one minute; a shorter actual interaction needs an explicit source-supported timing adjudication"));
    }
    Ok(())
}

impl Engine {
    pub fn require_wild_empathy_history_edit(
        &self,
        before: &CharacterDraft,
        after: &CharacterDraft,
    ) -> EngineResult<()> {
        if before.class_play.scene.wild_empathy_outcomes
            != after.class_play.scene.wild_empathy_outcomes
        {
            return Err(EngineError::rule_failure("Ordinary editing cannot create, erase or rewrite actual Wild Empathy outcomes, timing sources or spent benefits; use the native interaction operation"));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn attitude_table_boundaries() {
        use Attitude::*;
        for (initial, die, expected) in [
            (Hostile, 19, Hostile),
            (Hostile, 20, Unfriendly),
            (Hostile, 25, Indifferent),
            (Hostile, 35, Friendly),
            (Hostile, 50, Helpful),
            (Unfriendly, 4, Hostile),
            (Unfriendly, 5, Unfriendly),
            (Unfriendly, 15, Indifferent),
            (Unfriendly, 25, Friendly),
            (Unfriendly, 40, Helpful),
            (Indifferent, 0, Unfriendly),
            (Indifferent, 1, Indifferent),
            (Indifferent, 15, Friendly),
            (Indifferent, 30, Helpful),
            (Friendly, 0, Indifferent),
            (Friendly, 1, Friendly),
            (Friendly, 20, Helpful),
            (Helpful, 0, Friendly),
            (Helpful, 1, Helpful),
        ] {
            assert_eq!(attitude_after(initial, die), expected);
        }
    }
}
