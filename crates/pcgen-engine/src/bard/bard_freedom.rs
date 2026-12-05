//! Song of Freedom preparation.
//! Source: https://www.d20srd.org/srd/classes/bard.htm#songofFreedom
use crate::bard::performance::{
    advance_concentration_round_checked, bard_class_caster_level_checked, checked_time_add,
    commit_music_start_checked, find_spell, finish_checked, has_active_casting_effect,
    require_action_gates_checked, require_injuries_resolved_checked, spend_music_start_checked,
    suggestion_original_cl, BardPerformanceEngine, OptionErrExt, SONG_OF_FREEDOM_SPEC,
};
use crate::{class_play::PlayResult, CharacterDraft, Engine, EngineError, EngineResult};
use pcgen_core::{
    bard::{FreedomReleaseCheck, FreedomReleaseResult},
    class_play::{ClassPlay, TargetPath},
};
use std::collections::{BTreeMap, BTreeSet};

pub(crate) fn eligible(state: &ClassPlay, target: &str) -> bool {
    crate::monk_actions::require_same_plane(state, "self", target).is_ok()
        && !crate::bard::performer_incapacitated(state)
        && target != "self"
        && state
            .scene
            .actors
            .get("self")
            .zip(state.scene.actors.get(target))
            .is_some_and(|(bard, subject)| {
                !bard.dead
                    && !bard.unconscious
                    && !subject.dead
                    && crate::targeting::distance(bard, subject) <= 30
                    && matches!(subject.path, TargetPath::Clear | TargetPath::Obscured)
            })
}

pub(crate) fn refresh(state: &mut ClassPlay) {
    if state.bard.song_of_freedom.as_ref().is_some_and(|p| {
        !eligible(state, &p.target) || state.scene.encounter.seconds > p.concentration_until
    }) {
        state.bard.song_of_freedom = None;
    }
}

impl Engine {
    /// Release only registered ongoing conditions on this performance's target.
    /// Dispelling exceptions and curse provenance remain explicit source facts.
    pub fn release_song_of_freedom_effects_checked(
        &self,
        d: &CharacterDraft,
        requests: &BTreeMap<String, FreedomReleaseCheck>,
    ) -> EngineResult<PlayResult> {
        self.release_song_of_freedom_effects_with_suggestions_checked(d, requests, &BTreeMap::new())
    }

    pub fn release_song_of_freedom_effects(
        &self,
        d: &CharacterDraft,
        requests: &BTreeMap<String, FreedomReleaseCheck>,
    ) -> Result<PlayResult, String> {
        self.release_song_of_freedom_effects_checked(d, requests)
            .map_err(Into::into)
    }

    pub fn release_song_of_freedom_effects_with_suggestions_checked(
        &self,
        d: &CharacterDraft,
        requests: &BTreeMap<String, FreedomReleaseCheck>,
        suggestions: &BTreeMap<String, u32>,
    ) -> EngineResult<PlayResult> {
        require_injuries_resolved_checked(&d.class_play)?;
        let target = d
            .class_play
            .bard
            .song_of_freedom
            .as_ref()
            .ok_rule("No Song of Freedom performance")?
            .target
            .clone();
        let mut checks = Vec::new();
        for (casting, request) in requests {
            let original = d
                .class_play
                .scene
                .cast_effects
                .get(casting)
                .ok_input("Unknown casting")?;
            if !has_active_casting_effect(&d.class_play, casting, &target) {
                return Err(EngineError::rule_failure(
                    "Selected casting has no active condition on the Song of Freedom target",
                ));
            }
            let definition = find_spell(self, &original.spell)
                .ok_data("Original spell definition unavailable")?;
            let mut check = request.clone();
            check.effect_name = casting.clone();
            check.caster_level = u32::try_from(original.caster_level)
                .map_err(|_| EngineError::invalid_input("Invalid original caster level"))?;
            check.spell_level = original
                .original_effective_spell_level
                .or(original.original_base_spell_level)
                .ok_evidence("Original spell level is not captured; use the externally sourced effect-check operation instead of supplying a guessed level for native removal")?;
            check.enchantment_transmutation_or_curse =
                definition.school.eq_ignore_ascii_case("Enchantment")
                    || definition.school.eq_ignore_ascii_case("Transmutation")
                    || request.enchantment_transmutation_or_curse;
            checks.push(check);
        }
        let mut suggestion_names = BTreeMap::new();
        for (key, roll) in suggestions {
            let effect = d
                .class_play
                .bard
                .bard_suggestions
                .get(key)
                .ok_input("Select an actual Bard Suggestion task")?;
            if effect.target != target || !self.bard_suggestion_active(d, key) {
                return Err(EngineError::rule_failure(
                    "Selected Suggestion must currently influence this Song of Freedom recipient; resolve suppression or other source interactions separately",
                ));
            }
            let caster_level = suggestion_original_cl(&d.class_play, key, effect).ok_evidence(
                "Original Suggestion caster level is not captured; externally sourced checks cannot silently delete this native task",
            )?;
            let name = format!("bard-task:{key}");
            if requests.contains_key(&name) {
                return Err(EngineError::invalid_input(
                    "A native casting and Suggestion task cannot share one release-check identity",
                ));
            }
            suggestion_names.insert(name.clone(), key.clone());
            checks.push(FreedomReleaseCheck {
                effect_name: name,
                enchantment_transmutation_or_curse: true,
                caster_level,
                spell_level: 2,
                dispellable: true,
                cursed_item: false,
                roll: *roll,
            });
        }
        let (mut result, releases) = self.resolve_song_of_freedom_checks_checked(d, &checks)?;
        for release in releases.into_iter().filter(|release| release.released) {
            if let Some(key) = suggestion_names.get(&release.effect_name) {
                result
                    .state
                    .bard
                    .bard_suggestions
                    .get_mut(key)
                    .ok_rule("Suggestion task disappeared during release")?
                    .completed = true;
                result.facts.push(format!("{target}: Song of Freedom ended Bard Suggestion task {key}; original parameters retained, no new save or task execution inferred. Other recipients and unrelated tasks remain."));
                continue;
            }
            result
                .state
                .combat
                .combat_state
                .effects
                .retain(|_, effect| {
                    effect.casting != release.effect_name || effect.target != target
                });
            result.facts.push(format!(
                "{target}: removed ongoing conditions from casting {}",
                release.effect_name
            ));
        }
        crate::feature_resolution::refresh_aura_conditions(&mut result.state);
        Ok(result)
    }

    pub fn release_song_of_freedom_effects_with_suggestions(
        &self,
        d: &CharacterDraft,
        requests: &BTreeMap<String, FreedomReleaseCheck>,
        suggestions: &BTreeMap<String, u32>,
    ) -> Result<PlayResult, String> {
        self.release_song_of_freedom_effects_with_suggestions_checked(d, requests, suggestions)
            .map_err(Into::into)
    }

    /// Adjudicate externally recorded effects without deleting unrelated scene
    /// state. Persistent-effect adapters must apply the returned releases.
    pub fn resolve_song_of_freedom_checks_checked(
        &self,
        d: &CharacterDraft,
        checks: &[FreedomReleaseCheck],
    ) -> EngineResult<(PlayResult, Vec<FreedomReleaseResult>)> {
        require_injuries_resolved_checked(&d.class_play)?;
        let performance = d
            .class_play
            .bard
            .song_of_freedom
            .as_ref()
            .ok_rule("No Song of Freedom performance")?;
        if d.class_play.scene.encounter.seconds != performance.completes_at
            || performance.concentration_until < performance.completes_at
            || !eligible(&d.class_play, &performance.target)
        {
            return Err(EngineError::rule_failure(
                "Complete one uninterrupted minute with an eligible target first",
            ));
        }
        if checks.is_empty() {
            return Err(EngineError::invalid_input(
                "Supply at least one effect to resolve",
            ));
        }
        let mut results = Vec::new();
        let mut names = BTreeSet::new();
        for check in checks {
            if !(1..=20).contains(&check.roll)
                || check.effect_name.trim().is_empty()
                || !names.insert(&check.effect_name)
            {
                return Err(EngineError::invalid_input(
                    "Each distinct effect needs a name and a d20 roll",
                ));
            }
            let difficulty = if check.cursed_item {
                25
            } else {
                11u32
                    .checked_add(check.caster_level)
                    .ok_overflow("Effect caster level overflow")?
            };
            let total = check.roll + performance.caster_level.min(15);
            let eligible_effect = (check.enchantment_transmutation_or_curse || check.cursed_item)
                && (check.cursed_item || check.dispellable || check.spell_level <= 5);
            results.push(FreedomReleaseResult {
                effect_name: check.effect_name.clone(),
                total,
                difficulty,
                eligible: eligible_effect,
                released: eligible_effect && total >= difficulty,
            });
        }
        let mut state = d.class_play.clone();
        state.bard.song_of_freedom = None;
        let facts = results
            .iter()
            .map(|r| {
                format!(
                    "{}: caster-level check {} vs {}; eligible {}; victim released {}. Item curses themselves remain.",
                    r.effect_name, r.total, r.difficulty, r.eligible, r.released
                )
            })
            .collect();
        let play = finish_checked(state, results.iter().any(|r| r.released), facts)?;
        Ok((play, results))
    }

    pub fn resolve_song_of_freedom_checks(
        &self,
        d: &CharacterDraft,
        checks: &[FreedomReleaseCheck],
    ) -> Result<(PlayResult, Vec<FreedomReleaseResult>), String> {
        self.resolve_song_of_freedom_checks_checked(d, checks)
            .map_err(Into::into)
    }

    pub fn start_song_of_freedom_checked(
        &self,
        d: &CharacterDraft,
        target: &str,
        deaf_roll: Option<u32>,
    ) -> EngineResult<PlayResult> {
        let started = BardPerformanceEngine::new(self).start_performance_checked(
            d,
            &SONG_OF_FREEDOM_SPEC,
            None,
            None,
            deaf_roll,
        )?;
        if !eligible(&d.class_play, target) {
            return Err(EngineError::rule_failure(
                "Choose another living target within 30 feet of a conscious bard",
            ));
        }
        let (baseline, caster_level) = bard_class_caster_level_checked(
            d,
            started.level,
            "Song of Freedom caster level overflow",
            "Negative Song of Freedom caster level",
        )?;
        let mut state = d.class_play.clone();
        commit_music_start_checked(d, &mut state, &started, true)?;
        if !started.deafness_spoiled {
            state.bard.song_of_freedom = Some(pcgen_core::bard::FreedomPerformance {
                target: target.into(),
                caster_level,
                completes_at: checked_time_add(started.now, 60, "Time overflow")?,
                concentration_until: checked_time_add(started.now, 6, "Time overflow")?,
            });
        }
        let mut facts = vec![format!(
            "Song of Freedom explicit Bard-class CL {}; negative-level adjusted baseline {baseline}; current Hamper Magic applied once, captured effective CL {caster_level}. The one-minute work duration and class/rank eligibility do not change. Original CL is used for the later capped release checks, without recomputing current modifiers.",
            started.level
        )];
        facts.push(if started.deafness_spoiled {
            "Deafness spoiled Song of Freedom; the daily use is spent.".into()
        } else {
            "Song of Freedom begun; maintain uninterrupted concentration for one minute.".into()
        });
        finish_checked(state, !started.deafness_spoiled, facts)
    }

    pub fn start_song_of_freedom(
        &self,
        d: &CharacterDraft,
        target: &str,
        deaf_roll: Option<u32>,
    ) -> Result<PlayResult, String> {
        self.start_song_of_freedom_checked(d, target, deaf_roll)
            .map_err(Into::into)
    }

    pub fn maintain_song_of_freedom_checked(
        &self,
        d: &CharacterDraft,
        continue_performance: bool,
    ) -> EngineResult<PlayResult> {
        if continue_performance {
            require_action_gates_checked(d, true, false)?;
        }
        let mut state = d.class_play.clone();
        if !continue_performance {
            state.bard.song_of_freedom = None;
            return finish_checked(
                state,
                true,
                vec!["Song of Freedom interrupted; the daily use is not refunded.".into()],
            );
        }
        spend_music_start_checked(d, &mut state)?;
        let p = state
            .bard
            .song_of_freedom
            .as_mut()
            .ok_rule("No Song of Freedom performance")?;
        if !eligible(&d.class_play, &p.target) {
            return Err(EngineError::rule_failure(
                "Target or performer is no longer eligible",
            ));
        }
        p.concentration_until = advance_concentration_round_checked(
            d.class_play.scene.encounter.seconds,
            p.concentration_until,
            p.completes_at,
            true,
            "Continue at the next round boundary, before the minute is complete",
        )?;
        finish_checked(
            state,
            true,
            vec!["Song of Freedom concentration maintained for another round.".into()],
        )
    }

    pub fn maintain_song_of_freedom(
        &self,
        d: &CharacterDraft,
        continue_performance: bool,
    ) -> Result<PlayResult, String> {
        self.maintain_song_of_freedom_checked(d, continue_performance)
            .map_err(Into::into)
    }
}
