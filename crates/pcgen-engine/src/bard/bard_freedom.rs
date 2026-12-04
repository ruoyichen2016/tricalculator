//! Song of Freedom preparation.
//! Source: https://www.d20srd.org/srd/classes/bard.htm#songofFreedom
use crate::{CharacterDraft, Engine};
use pcgen_core::class_play::ClassPlay;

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
                    && matches!(
                        subject.path,
                        pcgen_core::class_play::TargetPath::Clear
                            | pcgen_core::class_play::TargetPath::Obscured
                    )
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
    pub fn release_song_of_freedom_effects(
        &self,
        d: &CharacterDraft,
        requests: &std::collections::BTreeMap<String, pcgen_core::bard::FreedomReleaseCheck>,
    ) -> Result<crate::class_play::PlayResult, String> {
        self.release_song_of_freedom_effects_with_suggestions(
            d,
            requests,
            &std::collections::BTreeMap::new(),
        )
    }
    pub fn release_song_of_freedom_effects_with_suggestions(
        &self,
        d: &CharacterDraft,
        requests: &std::collections::BTreeMap<String, pcgen_core::bard::FreedomReleaseCheck>,
        suggestions: &std::collections::BTreeMap<String, u32>,
    ) -> Result<crate::class_play::PlayResult, String> {
        crate::bard::require_injuries_resolved(&d.class_play)?;
        let target = d
            .class_play
            .bard
            .song_of_freedom
            .as_ref()
            .ok_or("No Song of Freedom performance")?
            .target
            .clone();
        let mut checks = Vec::new();
        for (casting, request) in requests {
            let original = d
                .class_play
                .scene
                .cast_effects
                .get(casting)
                .ok_or("Unknown casting")?;
            if !d
                .class_play
                .combat
                .combat_state
                .effects
                .values()
                .any(|effect| {
                    effect.casting == *casting
                        && effect.target == target
                        && effect.expires > d.class_play.scene.encounter.seconds
                })
            {
                return Err(
                    "Selected casting has no active condition on the Song of Freedom target".into(),
                );
            }
            let definition = self
                .pack()
                .spells
                .values()
                .find(|spell| {
                    spell.name.eq_ignore_ascii_case(&original.spell)
                        || spell.id.eq_ignore_ascii_case(&original.spell)
                })
                .ok_or("Original spell definition unavailable")?;
            let mut check = request.clone();
            check.effect_name = casting.clone();
            check.caster_level = u32::try_from(original.caster_level)
                .map_err(|_| "Invalid original caster level")?;
            check.spell_level=original.original_effective_spell_level.or(original.original_base_spell_level)
                .ok_or("Original spell level is not captured; use the externally sourced effect-check operation instead of supplying a guessed level for native removal")?;
            check.enchantment_transmutation_or_curse =
                definition.school.eq_ignore_ascii_case("Enchantment")
                    || definition.school.eq_ignore_ascii_case("Transmutation")
                    || request.enchantment_transmutation_or_curse;
            checks.push(check);
        }
        let mut suggestion_names = std::collections::BTreeMap::new();
        for (key, roll) in suggestions {
            let effect = d
                .class_play
                .bard
                .bard_suggestions
                .get(key)
                .ok_or("Select an actual Bard Suggestion task")?;
            if effect.target != target || !self.bard_suggestion_active(d, key) {
                return Err("Selected Suggestion must currently influence this Song of Freedom recipient; resolve suppression or other source interactions separately".into());
            }
            let caster_level=d.class_play.bard.bard_suggestion_sources.get(key).map(|source|source.caster_level)
                .or_else(||effect.resistance.as_ref().map(|source|source.caster_level))
                .ok_or("Original Suggestion caster level is not captured; externally sourced checks cannot silently delete this native task")?;
            let name = format!("bard-task:{key}");
            if requests.contains_key(&name) {
                return Err(
                    "A native casting and Suggestion task cannot share one release-check identity"
                        .into(),
                );
            }
            suggestion_names.insert(name.clone(), key.clone());
            checks.push(pcgen_core::bard::FreedomReleaseCheck {
                effect_name: name,
                enchantment_transmutation_or_curse: true,
                caster_level,
                spell_level: 2,
                dispellable: true,
                cursed_item: false,
                roll: *roll,
            });
        }
        let (mut result, releases) = self.resolve_song_of_freedom_checks(d, &checks)?;
        for release in releases.into_iter().filter(|release| release.released) {
            if let Some(key) = suggestion_names.get(&release.effect_name) {
                result
                    .state
                    .bard
                    .bard_suggestions
                    .get_mut(key)
                    .ok_or("Suggestion task disappeared during release")?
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

    /// Adjudicate externally recorded effects without deleting unrelated scene
    /// state. Persistent-effect adapters must apply the returned releases.
    pub fn resolve_song_of_freedom_checks(
        &self,
        d: &CharacterDraft,
        checks: &[pcgen_core::bard::FreedomReleaseCheck],
    ) -> Result<
        (
            crate::class_play::PlayResult,
            Vec<pcgen_core::bard::FreedomReleaseResult>,
        ),
        String,
    > {
        crate::bard::require_injuries_resolved(&d.class_play)?;
        let performance = d
            .class_play
            .bard
            .song_of_freedom
            .as_ref()
            .ok_or("No Song of Freedom performance")?;
        if d.class_play.scene.encounter.seconds != performance.completes_at
            || performance.concentration_until < performance.completes_at
            || !eligible(&d.class_play, &performance.target)
        {
            return Err("Complete one uninterrupted minute with an eligible target first".into());
        }
        if checks.is_empty() {
            return Err("Supply at least one effect to resolve".into());
        }
        let mut results = Vec::new();
        let mut names = std::collections::BTreeSet::new();
        for check in checks {
            if !(1..=20).contains(&check.roll)
                || check.effect_name.trim().is_empty()
                || !names.insert(&check.effect_name)
            {
                return Err("Each distinct effect needs a name and a d20 roll".into());
            }
            let difficulty = if check.cursed_item {
                25
            } else {
                11u32
                    .checked_add(check.caster_level)
                    .ok_or("Effect caster level overflow")?
            };
            let total = check.roll + performance.caster_level.min(15);
            let eligible = (check.enchantment_transmutation_or_curse || check.cursed_item)
                && (check.cursed_item || check.dispellable || check.spell_level <= 5);
            results.push(pcgen_core::bard::FreedomReleaseResult {
                effect_name: check.effect_name.clone(),
                total,
                difficulty,
                eligible,
                released: eligible && total >= difficulty,
            });
        }
        let mut state = d.class_play.clone();
        state.bard.song_of_freedom = None;
        let facts=results.iter().map(|r|format!(
            "{}: caster-level check {} vs {}; eligible {}; victim released {}. Item curses themselves remain.",
            r.effect_name,r.total,r.difficulty,r.eligible,r.released)).collect();
        let play =
            crate::feature_resolution::finish(state, results.iter().any(|r| r.released), facts)?;
        Ok((play, results))
    }

    pub fn start_song_of_freedom(
        &self,
        d: &CharacterDraft,
        target: &str,
        deaf_roll: Option<u32>,
    ) -> Result<crate::class_play::PlayResult, String> {
        crate::combat::require_patient_attention(d)?;
        crate::monk_actions::require_action_available(d)?;
        let level = self.bardic_music_progression_level(d);
        if level < 12 || !self.bard_perform_qualification(d, None, 15.0)? {
            return Err("Song of Freedom requires Bard 12 and fifteen Perform ranks".into());
        }
        if crate::bard::music_performing(d) {
            return Err("Stop the current performance first".into());
        }
        if !eligible(&d.class_play, target) {
            return Err("Choose another living target within 30 feet of a conscious bard".into());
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
            return Err("No bardic music uses remain".into());
        }
        let baseline = level.saturating_sub(
            crate::necromancy::negative_levels(&d.class_play, "self").max(0) as u32,
        );
        let caster_level = u32::try_from(crate::spellthief::hampered_caster_level(
            &d.class_play,
            "self",
            i32::try_from(baseline).map_err(|_| "Song of Freedom caster level overflow")?,
        )?)
        .map_err(|_| "Negative Song of Freedom caster level")?;
        let failed = if ["deaf", "deafened"]
            .iter()
            .any(|name| crate::combat::condition(&d.class_play, "self", name))
        {
            deaf_roll
                .filter(|n| (1..=100).contains(n))
                .ok_or("Supply a percentile roll for deaf performance")?
                <= 20
        } else {
            false
        };
        let now = d.class_play.scene.encounter.seconds;
        let mut state = d.class_play.clone();
        crate::bard::spend_music_start(d, &mut state)?;
        state
            .scene
            .resources
            .daily
            .insert("bardic_music".into(), spent + 1);
        if !failed {
            state.bard.song_of_freedom = Some(pcgen_core::bard::FreedomPerformance {
                target: target.into(),
                caster_level,
                completes_at: now.checked_add(60).ok_or("Time overflow")?,
                concentration_until: now.checked_add(6).ok_or("Time overflow")?,
            });
        }
        let mut facts=vec![format!("Song of Freedom explicit Bard-class CL {level}; negative-level adjusted baseline {baseline}; current Hamper Magic applied once, captured effective CL {caster_level}. The one-minute work duration and class/rank eligibility do not change. Original CL is used for the later capped release checks, without recomputing current modifiers.")];
        facts.push(if failed {
            "Deafness spoiled Song of Freedom; the daily use is spent.".into()
        } else {
            "Song of Freedom begun; maintain uninterrupted concentration for one minute.".into()
        });
        crate::feature_resolution::finish(state, !failed, facts)
    }

    pub fn maintain_song_of_freedom(
        &self,
        d: &CharacterDraft,
        continue_performance: bool,
    ) -> Result<crate::class_play::PlayResult, String> {
        if continue_performance {
            crate::combat::require_patient_attention(d)?;
        }
        if continue_performance {
            crate::monk_actions::require_action_available(d)?;
        }
        let mut state = d.class_play.clone();
        if !continue_performance {
            state.bard.song_of_freedom = None;
            return crate::feature_resolution::finish(
                state,
                true,
                vec!["Song of Freedom interrupted; the daily use is not refunded.".into()],
            );
        }
        crate::bard::spend_music_start(d, &mut state)?;
        let p = state
            .bard
            .song_of_freedom
            .as_mut()
            .ok_or("No Song of Freedom performance")?;
        let now = d.class_play.scene.encounter.seconds;
        if !eligible(&d.class_play, &p.target) {
            return Err("Target or performer is no longer eligible".into());
        }
        if now != p.concentration_until || now >= p.completes_at {
            return Err(
                "Continue at the next round boundary, before the minute is complete".into(),
            );
        }
        p.concentration_until = now
            .checked_add(6)
            .ok_or("Time overflow")?
            .min(p.completes_at);
        crate::feature_resolution::finish(
            state,
            true,
            vec!["Song of Freedom concentration maintained for another round.".into()],
        )
    }
}
