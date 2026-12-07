//! Encounter actions for the five non-Vancian subsystems:
//! - Pact Binding: `bind_vestige`, `expel_vestige`
//! - Shadow Magic: `cast_mystery`, `refresh_mysteries`
//! - Truenaming: `speak_utterance`, `refresh_utterances`
//! - Martial Adepts: `ready_maneuvers`, `initiate_maneuver`, `recover_maneuvers`, `switch_stance`
//! - Incarnum: `shape_soulmeld`, `bind_chakra`, `invest_essentia`, `unshape_soulmelds`

use super::evaluate::{
    find_maneuver, find_mystery, find_soulmeld, find_utterance, find_vestige, MartialAdeptSnapshot,
};
use crate::class_play::PlayResult;
use crate::{CharacterDraft, CharacterSnapshot, Engine, EngineError, EngineResult};
use pcgen_core::class_play::{BoundVestige, ClassPlay, PactQuality};
use pcgen_core::shadow_magic::MysteryGrade;
use std::collections::BTreeSet;

fn bump_revision(state: &mut ClassPlay) -> EngineResult<()> {
    state.revision = state
        .revision
        .checked_add(1)
        .ok_or_else(|| EngineError::overflow("Encounter revision overflow"))?;
    Ok(())
}

fn validate_d20(roll: u32) -> EngineResult<i32> {
    if !(1..=20).contains(&roll) {
        return Err(EngineError::invalid_input(format!(
            "Supply a d20 roll between 1 and 20 (got {roll})"
        )));
    }
    Ok(roll as i32)
}

fn require_available_snapshot(
    engine: &Engine,
    draft: &CharacterDraft,
) -> EngineResult<CharacterSnapshot> {
    let snap = engine.evaluate(draft);
    if !snap.is_available() {
        return Err(EngineError::missing_evidence(snap.diagnostics.join("; ")));
    }
    Ok(snap)
}

fn validate_martial_discipline_and_level(
    martial: &MartialAdeptSnapshot,
    maneuver_name: &str,
    discipline: &str,
    level: u32,
) -> EngineResult<()> {
    let matching_tracks: Vec<_> = martial
        .tracks
        .iter()
        .filter(|track| {
            track
                .disciplines
                .iter()
                .any(|d| d.eq_ignore_ascii_case(discipline))
        })
        .collect();
    if matching_tracks.is_empty() {
        return Err(EngineError::rule_failure(format!(
            "Discipline `{discipline}` (for `{maneuver_name}`) is not accessible to this martial adept"
        )));
    }
    let best_max_level = matching_tracks
        .iter()
        .map(|track| track.max_maneuver_level)
        .max()
        .unwrap_or(0);
    let best_il = matching_tracks
        .iter()
        .map(|track| track.initiator_level)
        .max()
        .unwrap_or(0);
    if level > best_max_level {
        let required_il = level.saturating_mul(2).saturating_sub(1);
        return Err(EngineError::rule_failure(format!(
            "`{maneuver_name}` (level {level} {discipline}) requires initiator level {required_il}; current initiator level is {best_il}"
        )));
    }
    Ok(())
}

fn soulmeld_class_allowed(
    draft: &CharacterDraft,
    meldshaping_classes: &[String],
    soulmeld_classes: &[String],
) -> bool {
    if soulmeld_classes.is_empty() {
        return true;
    }
    if draft
        .abilities
        .iter()
        .any(|(_, feat)| feat.eq_ignore_ascii_case("Shape Soulmeld"))
    {
        return true;
    }
    meldshaping_classes.iter().any(|class_id| {
        soulmeld_classes
            .iter()
            .any(|allowed| allowed.eq_ignore_ascii_case(class_id))
            || (class_id.eq_ignore_ascii_case("Spinemeld Warrior")
                && soulmeld_classes
                    .iter()
                    .any(|allowed| allowed.eq_ignore_ascii_case("Soulborn")))
    })
}

impl Engine {
    // =========================================================================
    // Pact Binding (Tome of Magic, Chapter 1)
    // =========================================================================

    /// Bind a vestige via a Soul Binding check (1d20 + effective binder level + CHA mod + misc).
    ///
    /// Meeting or beating `vestige.binding_dc` yields a Good pact (and suppresses the sign when
    /// `suppress_sign` is true and effective binder level >= 2); falling below yields a Poor pact
    /// (still bound, sign always shown, influence active).
    pub fn bind_vestige(
        &self,
        draft: &CharacterDraft,
        vestige_id: &str,
        d20_roll: u32,
        misc_bonus: i32,
        suppress_sign: bool,
    ) -> EngineResult<PlayResult> {
        let snap = require_available_snapshot(self, draft)?;
        let pact = snap.pact_binding.ok_or_else(|| {
            EngineError::rule_failure("Character has no Pact Binding class or progression")
        })?;
        let d20 = validate_d20(d20_roll)?;
        let vestige = find_vestige(self.pack(), vestige_id)
            .ok_or_else(|| EngineError::invalid_input(format!("Unknown vestige `{vestige_id}`")))?;

        if vestige.level > pact.max_vestige_level {
            return Err(EngineError::rule_failure(format!(
                "Vestige `{}` (level {}) exceeds maximum bindable vestige level {}",
                vestige.name, vestige.level, pact.max_vestige_level
            )));
        }

        let current = &draft.class_play.non_vancian.bound_vestiges;
        if current
            .iter()
            .any(|b| b.vestige_id.eq_ignore_ascii_case(&vestige.id))
        {
            return Err(EngineError::rule_failure(format!(
                "Vestige `{}` is already bound",
                vestige.name
            )));
        }
        if current.len() as u32 >= pact.max_simultaneous_vestiges {
            return Err(EngineError::rule_failure(format!(
                "Already bound to maximum {} simultaneous vestige(s); expel a vestige first",
                pact.max_simultaneous_vestiges
            )));
        }

        let binding_check = d20
            .checked_add(pact.binding_check_bonus)
            .and_then(|v| v.checked_add(misc_bonus))
            .ok_or_else(|| EngineError::overflow("Binding check total overflow"))?;
        let pact_quality = if binding_check >= vestige.binding_dc as i32 {
            PactQuality::Good
        } else {
            PactQuality::Poor
        };
        let can_suppress = pact.effective_binder_level >= 2;
        let sign_shown = match pact_quality {
            PactQuality::Good => !(suppress_sign && can_suppress),
            PactQuality::Poor => true,
        };

        let mut state = draft.class_play.clone();
        state.non_vancian.bound_vestiges.push(BoundVestige {
            vestige_id: vestige.id.clone(),
            binding_check,
            pact_quality,
            sign_shown,
            ability_cooldowns: Default::default(),
        });
        bump_revision(&mut state)?;

        let quality_label = match pact_quality {
            PactQuality::Good => "Good",
            PactQuality::Poor => "Poor",
        };
        let mut facts = vec![
            format!(
                "Binding check {binding_check} (d20 {d20} + bonus {:+} + misc {:+}) vs DC {}: {quality_label} pact with {}",
                pact.binding_check_bonus, misc_bonus, vestige.binding_dc, vestige.name
            ),
            if sign_shown {
                format!("Physical sign displayed: {}", vestige.sign)
            } else {
                "Physical sign suppressed (Suppress Sign)".to_string()
            },
        ];
        if pact_quality == PactQuality::Poor && !vestige.influence.is_empty() {
            facts.push(format!("Vestige influence active: {}", vestige.influence));
        }
        if !vestige.granted_abilities.is_empty() {
            facts.push(format!(
                "Granted abilities: {}",
                vestige.granted_abilities.join(", ")
            ));
        }

        Ok(PlayResult {
            state,
            ledger: None,
            success: pact_quality == PactQuality::Good,
            facts,
        })
    }

    /// Expel a currently bound vestige, freeing its simultaneous binding slot.
    pub fn expel_vestige(
        &self,
        draft: &CharacterDraft,
        vestige_id: &str,
    ) -> EngineResult<PlayResult> {
        let snap = require_available_snapshot(self, draft)?;
        if snap.pact_binding.is_none() {
            return Err(EngineError::rule_failure(
                "Character has no Pact Binding class or progression",
            ));
        }
        let target_id = find_vestige(self.pack(), vestige_id)
            .map(|v| v.id.as_str())
            .unwrap_or(vestige_id);
        let pos = draft
            .class_play
            .non_vancian
            .bound_vestiges
            .iter()
            .position(|b| {
                b.vestige_id.eq_ignore_ascii_case(target_id)
                    || b.vestige_id.eq_ignore_ascii_case(vestige_id)
            })
            .ok_or_else(|| {
                EngineError::rule_failure(format!("Vestige `{vestige_id}` is not currently bound"))
            })?;

        let mut state = draft.class_play.clone();
        let removed = state.non_vancian.bound_vestiges.remove(pos);
        bump_revision(&mut state)?;

        Ok(PlayResult {
            ledger: None,
            state,
            success: true,
            facts: vec![format!("Expelled bound vestige `{}`", removed.vestige_id)],
        })
    }

    // =========================================================================
    // Shadow Magic (Tome of Magic, Chapter 2)
    // =========================================================================

    /// Cast a Shadow Magic mystery or fundamental, validating access, ability score, and daily budget.
    pub fn cast_mystery(
        &self,
        draft: &CharacterDraft,
        mystery_id: &str,
    ) -> EngineResult<PlayResult> {
        let snap = require_available_snapshot(self, draft)?;
        let shadow = snap.shadow_magic.ok_or_else(|| {
            EngineError::rule_failure("Character has no Shadow Magic class or progression")
        })?;
        let mystery = find_mystery(self.pack(), mystery_id)
            .ok_or_else(|| EngineError::invalid_input(format!("Unknown mystery `{mystery_id}`")))?;

        if !mystery.classes.is_empty()
            && !shadow.casting_classes.iter().any(|c| {
                mystery
                    .classes
                    .iter()
                    .any(|allowed| allowed.eq_ignore_ascii_case(c))
            })
        {
            return Err(EngineError::rule_failure(format!(
                "Mystery `{}` is not on this character's Shadow Magic list",
                mystery.name
            )));
        }
        if mystery.level > shadow.max_mystery_level || mystery.grade > shadow.max_mystery_grade {
            return Err(EngineError::rule_failure(format!(
                "Mystery `{}` (level {}, {:?}) exceeds maximum accessible mystery level {} ({:?})",
                mystery.name,
                mystery.level,
                mystery.grade,
                shadow.max_mystery_level,
                shadow.max_mystery_grade
            )));
        }
        if mystery.level > 0 {
            let ability_score = snap
                .stats
                .get(&shadow.casting_ability)
                .copied()
                .unwrap_or(10);
            let required_score = 10i32
                .checked_add(mystery.level as i32)
                .ok_or_else(|| EngineError::overflow("Mystery ability threshold overflow"))?;
            if ability_score < required_score {
                return Err(EngineError::rule_failure(format!(
                    "Casting `{}` (level {}) requires {} {required_score}; current {} is {ability_score}",
                    mystery.name,
                    mystery.level,
                    shadow.casting_ability,
                    shadow.casting_ability
                )));
            }
        }

        let spent = draft
            .class_play
            .non_vancian
            .mysteries_cast_today
            .get(&mystery.id)
            .copied()
            .unwrap_or(0);
        let at_will = mystery.grade == MysteryGrade::Fundamental && shadow.fundamentals_at_will;
        let cap = shadow
            .uses_per_mystery_by_grade
            .get(&mystery.grade)
            .copied()
            .unwrap_or(0);
        if !at_will {
            if cap == 0 {
                return Err(EngineError::rule_failure(format!(
                    "Mystery grade {:?} has no daily uses at effective shadowcaster level {}",
                    mystery.grade, shadow.effective_shadowcaster_level
                )));
            }
            if spent >= cap {
                return Err(EngineError::rule_failure(format!(
                    "No daily uses remaining for mystery `{}` ({spent}/{cap} spent today)",
                    mystery.name
                )));
            }
        }

        let new_spent = spent
            .checked_add(1)
            .ok_or_else(|| EngineError::overflow("Mystery daily use count overflow"))?;
        let mut state = draft.class_play.clone();
        state
            .non_vancian
            .mysteries_cast_today
            .insert(mystery.id.clone(), new_spent);
        bump_revision(&mut state)?;

        let cast_mode = shadow
            .cast_mode_by_grade
            .get(&mystery.grade)
            .map(String::as_str)
            .unwrap_or("arcane_spell");
        let save_dc = shadow.save_dc_base + mystery.level as i32;
        let budget_note = if at_will {
            format!("Cast as {cast_mode} (at-will fundamental; {new_spent} cast today)")
        } else {
            format!(
                "Cast as {cast_mode} ({} of {cap} daily uses remaining)",
                cap.saturating_sub(new_spent)
            )
        };

        Ok(PlayResult {
            ledger: None,
            state,
            success: true,
            facts: vec![
                format!(
                    "Cast mystery `{}` (level {}, {:?}, path: {}); save DC {save_dc}",
                    mystery.name, mystery.level, mystery.grade, mystery.path
                ),
                budget_note,
            ],
        })
    }

    /// Reset all daily Shadow Magic mystery uses after rest.
    pub fn refresh_mysteries(&self, draft: &CharacterDraft) -> EngineResult<PlayResult> {
        let snap = require_available_snapshot(self, draft)?;
        if snap.shadow_magic.is_none() {
            return Err(EngineError::rule_failure(
                "Character has no Shadow Magic class or progression",
            ));
        }

        let mut state = draft.class_play.clone();
        let cleared = state.non_vancian.mysteries_cast_today.len();
        if cleared > 0 {
            state.non_vancian.mysteries_cast_today.clear();
        }
        bump_revision(&mut state)?;

        Ok(PlayResult {
            ledger: None,
            state,
            success: true,
            facts: vec![format!(
                "Refreshed daily Shadow Magic uses ({cleared} tracked mystery counter(s) reset)"
            )],
        })
    }

    // =========================================================================
    // Truenaming (Tome of Magic, Chapter 3)
    // =========================================================================

    /// Speak a Truenaming utterance with Law of Resistance DC escalation
    /// (`DC = 15 + 2 * target_cr_or_level + 2 * prior_successes`).
    ///
    /// On a successful Truespeak check, increments the Law of Resistance counter for that
    /// utterance today; on a failed check, the counter is unchanged.
    pub fn speak_utterance(
        &self,
        draft: &CharacterDraft,
        utterance_id: &str,
        target_cr_or_level: u32,
        d20_roll: u32,
        misc_bonus: i32,
    ) -> EngineResult<PlayResult> {
        let snap = require_available_snapshot(self, draft)?;
        let tn = snap.truenaming.ok_or_else(|| {
            EngineError::rule_failure("Character has no Truenaming class or progression")
        })?;
        let d20 = validate_d20(d20_roll)?;
        let utterance = find_utterance(self.pack(), utterance_id).ok_or_else(|| {
            EngineError::invalid_input(format!("Unknown utterance `{utterance_id}`"))
        })?;

        let max_level = tn
            .max_level_by_lexicon
            .get(&utterance.lexicon)
            .copied()
            .unwrap_or(0);
        if max_level == 0 || utterance.level > max_level {
            return Err(EngineError::rule_failure(format!(
                "Utterance `{}` ({:?} level {}) exceeds accessible lexicon max level {max_level}",
                utterance.name, utterance.lexicon, utterance.level
            )));
        }

        let prior_successes = draft
            .class_play
            .non_vancian
            .utterances_spoken_today
            .get(&utterance.id)
            .copied()
            .unwrap_or(0);
        let resistance_mod = if tn.law_of_resistance {
            prior_successes
                .checked_mul(2)
                .ok_or_else(|| EngineError::overflow("Law of Resistance DC overflow"))?
        } else {
            0
        };
        let target_term = target_cr_or_level
            .checked_mul(2)
            .ok_or_else(|| EngineError::overflow("Truespeak target DC overflow"))?;
        let dc = 15u32
            .checked_add(target_term)
            .and_then(|v| v.checked_add(resistance_mod))
            .ok_or_else(|| EngineError::overflow("Truespeak DC overflow"))?;

        let check_total = d20
            .checked_add(tn.truespeak_bonus)
            .and_then(|v| v.checked_add(misc_bonus))
            .ok_or_else(|| EngineError::overflow("Truespeak check total overflow"))?;
        let succeeded = check_total >= dc as i32;

        let mut state = draft.class_play.clone();
        let next_successes = if succeeded {
            let incremented = prior_successes
                .checked_add(1)
                .ok_or_else(|| EngineError::overflow("Utterance daily counter overflow"))?;
            state
                .non_vancian
                .utterances_spoken_today
                .insert(utterance.id.clone(), incremented);
            incremented
        } else {
            prior_successes
        };
        bump_revision(&mut state)?;

        let save_dc = tn.save_dc_base + utterance.level as i32;
        let mut facts = vec![format!(
            "Truespeak check {check_total} (d20 {d20} + Truespeak {:+} + misc {:+}) vs DC {dc} (15 + 2*{target_cr_or_level} + {resistance_mod} Law of Resistance)",
            tn.truespeak_bonus, misc_bonus
        )];
        if succeeded {
            let next_mod = if tn.law_of_resistance {
                next_successes.saturating_mul(2)
            } else {
                0
            };
            facts.push(format!(
                "Utterance `{}` succeeded (save DC {save_dc}); Law of Resistance is now +{next_mod} DC for subsequent uses today",
                utterance.name
            ));
        } else {
            facts.push(format!(
                "Utterance `{}` failed; Law of Resistance remains +{resistance_mod} DC",
                utterance.name
            ));
        }

        Ok(PlayResult {
            state,
            ledger: None,
            success: succeeded,
            facts,
        })
    }

    /// Reset all daily Truenaming Law of Resistance utterance counters after rest.
    pub fn refresh_utterances(&self, draft: &CharacterDraft) -> EngineResult<PlayResult> {
        let snap = require_available_snapshot(self, draft)?;
        if snap.truenaming.is_none() {
            return Err(EngineError::rule_failure(
                "Character has no Truenaming class or progression",
            ));
        }

        let mut state = draft.class_play.clone();
        let cleared = state.non_vancian.utterances_spoken_today.len();
        if cleared > 0 {
            state.non_vancian.utterances_spoken_today.clear();
        }
        bump_revision(&mut state)?;

        Ok(PlayResult {
            ledger: None,
            state,
            success: true,
            facts: vec![format!(
                "Reset Law of Resistance counters ({cleared} tracked utterance(s) cleared)"
            )],
        })
    }

    // =========================================================================
    // Martial Adepts (Tome of Battle)
    // =========================================================================

    /// Ready a set of martial maneuvers for the encounter, clearing prior expended state.
    pub fn ready_maneuvers(
        &self,
        draft: &CharacterDraft,
        maneuvers: &[String],
    ) -> EngineResult<PlayResult> {
        let snap = require_available_snapshot(self, draft)?;
        let martial = snap.martial_adept.ok_or_else(|| {
            EngineError::rule_failure("Character has no Martial Adept class or progression")
        })?;

        if maneuvers.len() as u32 > martial.total_readied_limit {
            return Err(EngineError::rule_failure(format!(
                "Cannot ready {} maneuvers: readied limit is {}",
                maneuvers.len(),
                martial.total_readied_limit
            )));
        }

        let mut canonical = Vec::with_capacity(maneuvers.len());
        let mut seen = BTreeSet::new();
        for name in maneuvers {
            let def = find_maneuver(self.pack(), name)
                .ok_or_else(|| EngineError::invalid_input(format!("Unknown maneuver `{name}`")))?;
            if def.stance {
                return Err(EngineError::rule_failure(format!(
                    "`{}` is a stance and cannot be readied as a maneuver",
                    def.name
                )));
            }
            if !seen.insert(def.name.to_ascii_lowercase()) {
                return Err(EngineError::invalid_input(format!(
                    "Duplicate readied maneuver `{}`",
                    def.name
                )));
            }
            validate_martial_discipline_and_level(&martial, &def.name, &def.discipline, def.level)?;
            canonical.push(def.name.clone());
        }

        let mut state = draft.class_play.clone();
        state.non_vancian.martial_readied_maneuvers = canonical.clone();
        state.non_vancian.martial_expended_maneuvers.clear();
        bump_revision(&mut state)?;

        Ok(PlayResult {
            ledger: None,
            state,
            success: true,
            facts: vec![format!(
                "Readied {} of {} maneuvers: {}",
                canonical.len(),
                martial.total_readied_limit,
                if canonical.is_empty() {
                    "(none)".to_string()
                } else {
                    canonical.join(", ")
                }
            )],
        })
    }

    /// Initiate and expend one currently readied, unexpended martial maneuver.
    pub fn initiate_maneuver(
        &self,
        draft: &CharacterDraft,
        maneuver_name: &str,
    ) -> EngineResult<PlayResult> {
        let snap = require_available_snapshot(self, draft)?;
        if snap.martial_adept.is_none() {
            return Err(EngineError::rule_failure(
                "Character has no Martial Adept class or progression",
            ));
        }
        let def = find_maneuver(self.pack(), maneuver_name).ok_or_else(|| {
            EngineError::invalid_input(format!("Unknown maneuver `{maneuver_name}`"))
        })?;
        if def.stance {
            return Err(EngineError::rule_failure(format!(
                "`{}` is a stance; use switch_stance instead of initiate_maneuver",
                def.name
            )));
        }

        let nv = &draft.class_play.non_vancian;
        let readied = nv
            .martial_readied_maneuvers
            .iter()
            .find(|m| m.eq_ignore_ascii_case(&def.name))
            .ok_or_else(|| {
                EngineError::rule_failure(format!(
                    "Maneuver `{}` is not currently readied",
                    def.name
                ))
            })?;
        if nv
            .martial_expended_maneuvers
            .iter()
            .any(|m| m.eq_ignore_ascii_case(readied))
        {
            return Err(EngineError::rule_failure(format!(
                "Maneuver `{}` is already expended; recover maneuvers first",
                def.name
            )));
        }

        let canonical_name = readied.clone();
        let mut state = draft.class_play.clone();
        state
            .non_vancian
            .martial_expended_maneuvers
            .insert(canonical_name.clone());
        bump_revision(&mut state)?;

        Ok(PlayResult {
            ledger: None,
            state,
            success: true,
            facts: vec![format!(
                "Initiated `{canonical_name}` ({} level {}, action: {}); maneuver is now expended",
                def.discipline, def.level, def.action
            )],
        })
    }

    /// Recover either a single expended maneuver (`Some(name)`) or all expended maneuvers (`None`).
    pub fn recover_maneuvers(
        &self,
        draft: &CharacterDraft,
        maneuver_name: Option<&str>,
    ) -> EngineResult<PlayResult> {
        let snap = require_available_snapshot(self, draft)?;
        if snap.martial_adept.is_none() {
            return Err(EngineError::rule_failure(
                "Character has no Martial Adept class or progression",
            ));
        }

        let mut state = draft.class_play.clone();
        let fact = if let Some(name) = maneuver_name {
            let canonical = find_maneuver(self.pack(), name)
                .map(|m| m.name.as_str())
                .unwrap_or(name);
            let existing = state
                .non_vancian
                .martial_expended_maneuvers
                .iter()
                .find(|m| m.eq_ignore_ascii_case(canonical) || m.eq_ignore_ascii_case(name))
                .cloned()
                .ok_or_else(|| {
                    EngineError::rule_failure(format!(
                        "Maneuver `{name}` is not currently expended"
                    ))
                })?;
            state
                .non_vancian
                .martial_expended_maneuvers
                .remove(&existing);
            format!("Recovered expended maneuver `{existing}`")
        } else {
            let count = state.non_vancian.martial_expended_maneuvers.len();
            if count > 0 {
                state.non_vancian.martial_expended_maneuvers.clear();
            }
            format!("Recovered {count} expended maneuver(s); all readied maneuvers are available")
        };
        bump_revision(&mut state)?;

        Ok(PlayResult {
            state,
            ledger: None,
            success: true,
            facts: vec![fact],
        })
    }

    /// Switch the character's active martial stance, validating discipline and initiator level.
    pub fn switch_stance(
        &self,
        draft: &CharacterDraft,
        stance_name: &str,
    ) -> EngineResult<PlayResult> {
        let snap = require_available_snapshot(self, draft)?;
        let martial = snap.martial_adept.ok_or_else(|| {
            EngineError::rule_failure("Character has no Martial Adept class or progression")
        })?;
        let def = find_maneuver(self.pack(), stance_name)
            .ok_or_else(|| EngineError::invalid_input(format!("Unknown stance `{stance_name}`")))?;
        if !def.stance {
            return Err(EngineError::rule_failure(format!(
                "`{}` is a maneuver, not a stance",
                def.name
            )));
        }
        validate_martial_discipline_and_level(&martial, &def.name, &def.discipline, def.level)?;

        let mut state = draft.class_play.clone();
        state.non_vancian.martial_active_stance = Some(def.name.clone());
        bump_revision(&mut state)?;

        Ok(PlayResult {
            ledger: None,
            state,
            success: true,
            facts: vec![format!(
                "Switched active stance to `{}` ({} level {})",
                def.name, def.discipline, def.level
            )],
        })
    }

    // =========================================================================
    // Magic of Incarnum
    // =========================================================================

    /// Shape an Incarnum soulmeld, validating meldshaper class list and max shaped soulmeld cap.
    pub fn shape_soulmeld(
        &self,
        draft: &CharacterDraft,
        soulmeld_id: &str,
    ) -> EngineResult<PlayResult> {
        let snap = require_available_snapshot(self, draft)?;
        let inc = snap.incarnum.ok_or_else(|| {
            EngineError::rule_failure("Character has no Incarnum meldshaping progression")
        })?;
        if inc.max_soulmelds == 0 {
            return Err(EngineError::rule_failure(
                "Character cannot shape soulmelds (class progression or CON score too low)",
            ));
        }
        let soulmeld = find_soulmeld(self.pack(), soulmeld_id).ok_or_else(|| {
            EngineError::invalid_input(format!("Unknown soulmeld `{soulmeld_id}`"))
        })?;
        if !soulmeld_class_allowed(draft, &inc.meldshaping_classes, &soulmeld.classes) {
            return Err(EngineError::rule_failure(format!(
                "Soulmeld `{}` is not on this character's meldshaping class list",
                soulmeld.name
            )));
        }
        let current = &draft.class_play.non_vancian.incarnum_shaped_soulmelds;
        if current.iter().any(|s| s.eq_ignore_ascii_case(&soulmeld.id)) {
            return Err(EngineError::rule_failure(format!(
                "Soulmeld `{}` is already shaped",
                soulmeld.name
            )));
        }
        if current.len() as u32 >= inc.max_soulmelds {
            return Err(EngineError::rule_failure(format!(
                "Cannot shape `{}`: already at maximum {} shaped soulmeld(s)",
                soulmeld.name, inc.max_soulmelds
            )));
        }

        let mut state = draft.class_play.clone();
        state
            .non_vancian
            .incarnum_shaped_soulmelds
            .push(soulmeld.id.clone());
        bump_revision(&mut state)?;

        Ok(PlayResult {
            ledger: None,
            state,
            success: true,
            facts: vec![format!(
                "Shaped soulmeld `{}` ({}/{} shaped)",
                soulmeld.name,
                current.len() + 1,
                inc.max_soulmelds
            )],
        })
    }

    /// Bind an already-shaped soulmeld to an unlocked chakra slot.
    pub fn bind_chakra(
        &self,
        draft: &CharacterDraft,
        soulmeld_id: &str,
        chakra: &str,
    ) -> EngineResult<PlayResult> {
        let snap = require_available_snapshot(self, draft)?;
        let inc = snap.incarnum.ok_or_else(|| {
            EngineError::rule_failure("Character has no Incarnum meldshaping progression")
        })?;
        if inc.max_chakra_binds == 0 {
            return Err(EngineError::rule_failure(
                "Character has no chakra binds unlocked",
            ));
        }
        let soulmeld = find_soulmeld(self.pack(), soulmeld_id).ok_or_else(|| {
            EngineError::invalid_input(format!("Unknown soulmeld `{soulmeld_id}`"))
        })?;

        let nv = &draft.class_play.non_vancian;
        if !nv
            .incarnum_shaped_soulmelds
            .iter()
            .any(|s| s.eq_ignore_ascii_case(&soulmeld.id))
        {
            return Err(EngineError::rule_failure(format!(
                "Soulmeld `{}` must be shaped before binding to a chakra",
                soulmeld.name
            )));
        }

        let canonical_chakra = inc
            .unlocked_chakras
            .iter()
            .find(|c| c.eq_ignore_ascii_case(chakra))
            .cloned()
            .ok_or_else(|| {
                EngineError::rule_failure(format!(
                    "Chakra `{chakra}` is not unlocked for this character"
                ))
            })?;
        if !soulmeld
            .chakras
            .iter()
            .any(|c| c.eq_ignore_ascii_case(&canonical_chakra))
        {
            return Err(EngineError::rule_failure(format!(
                "Soulmeld `{}` cannot be bound to the `{canonical_chakra}` chakra",
                soulmeld.name
            )));
        }

        if let Some((existing_chakra, existing_meld)) = nv
            .incarnum_chakra_binds
            .iter()
            .find(|(c, _)| c.eq_ignore_ascii_case(&canonical_chakra))
        {
            return Err(EngineError::rule_failure(format!(
                "Chakra `{existing_chakra}` already has `{existing_meld}` bound"
            )));
        }
        if nv.incarnum_chakra_binds.len() as u32 >= inc.max_chakra_binds {
            return Err(EngineError::rule_failure(format!(
                "Cannot bind `{}` to `{canonical_chakra}`: already at maximum {} active chakra bind(s)",
                soulmeld.name, inc.max_chakra_binds
            )));
        }

        // One soulmeld per chakra bind unless Totemist 11+ double-binding to Totem + 1 body chakra.
        let existing_binds_for_meld: Vec<&str> = nv
            .incarnum_chakra_binds
            .iter()
            .filter(|(_, m)| m.eq_ignore_ascii_case(&soulmeld.id))
            .map(|(c, _)| c.as_str())
            .collect();
        if !existing_binds_for_meld.is_empty() {
            let totemist_level = draft.level_in_class("Totemist");
            let involves_totem = canonical_chakra.eq_ignore_ascii_case("Totem")
                || existing_binds_for_meld
                    .iter()
                    .any(|c| c.eq_ignore_ascii_case("Totem"));
            if !(totemist_level >= 11 && involves_totem && existing_binds_for_meld.len() == 1) {
                return Err(EngineError::rule_failure(format!(
                    "Soulmeld `{}` is already bound to another chakra",
                    soulmeld.name
                )));
            }
        }

        let mut state = draft.class_play.clone();
        state
            .non_vancian
            .incarnum_chakra_binds
            .insert(canonical_chakra.clone(), soulmeld.id.clone());
        bump_revision(&mut state)?;

        let mut facts = vec![format!(
            "Bound soulmeld `{}` to `{canonical_chakra}` chakra ({}/{} binds active)",
            soulmeld.name,
            nv.incarnum_chakra_binds.len() + 1,
            inc.max_chakra_binds
        )];
        if let Some(effect) = soulmeld
            .chakra_effects
            .iter()
            .find(|(c, _)| c.eq_ignore_ascii_case(&canonical_chakra))
            .map(|(_, desc)| desc)
        {
            facts.push(format!("{canonical_chakra} bind effect: {effect}"));
        }

        Ok(PlayResult {
            state,
            ledger: None,
            success: true,
            facts,
        })
    }

    /// Invest (or reclaim, when `points == 0`) essentia in a shaped soulmeld or class receptacle,
    /// enforcing both per-receptacle capacity and the total essentia pool budget.
    pub fn invest_essentia(
        &self,
        draft: &CharacterDraft,
        target: &str,
        points: u32,
    ) -> EngineResult<PlayResult> {
        let snap = require_available_snapshot(self, draft)?;
        let inc = snap
            .incarnum
            .ok_or_else(|| EngineError::rule_failure("Character has no Incarnum essentia pool"))?;

        let (canonical_target, capacity) = inc
            .receptacle_capacities
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(target))
            .map(|(k, &cap)| (k.clone(), cap))
            .ok_or_else(|| {
                EngineError::rule_failure(format!(
                    "`{target}` is not an active shaped soulmeld or unlocked essentia receptacle"
                ))
            })?;

        if points > capacity {
            return Err(EngineError::rule_failure(format!(
                "Cannot invest {points} essentia in `{canonical_target}`: exceeds per-receptacle capacity {capacity}"
            )));
        }

        let other_invested: u64 = draft
            .class_play
            .non_vancian
            .incarnum_invested_essentia
            .iter()
            .filter(|(k, _)| !k.eq_ignore_ascii_case(&canonical_target))
            .map(|(_, &v)| u64::from(v))
            .sum();
        let new_total = other_invested
            .checked_add(u64::from(points))
            .ok_or_else(|| EngineError::overflow("Invested essentia total overflow"))?;
        if new_total > u64::from(inc.essentia_pool) {
            return Err(EngineError::rule_failure(format!(
                "Cannot invest {points} essentia in `{canonical_target}`: total invested ({new_total}) exceeds essentia pool ({})",
                inc.essentia_pool
            )));
        }

        let mut state = draft.class_play.clone();
        // Remove any differently-cased key before writing canonical key.
        let existing_keys: Vec<String> = state
            .non_vancian
            .incarnum_invested_essentia
            .keys()
            .filter(|k| k.eq_ignore_ascii_case(&canonical_target))
            .cloned()
            .collect();
        for key in existing_keys {
            state.non_vancian.incarnum_invested_essentia.remove(&key);
        }
        if points > 0 {
            state
                .non_vancian
                .incarnum_invested_essentia
                .insert(canonical_target.clone(), points);
        }
        bump_revision(&mut state)?;

        let remaining = u64::from(inc.essentia_pool).saturating_sub(new_total);
        Ok(PlayResult {
            ledger: None,
            state,
            success: true,
            facts: vec![format!(
                "Invested {points}/{capacity} essentia in `{canonical_target}` ({new_total}/{} pool invested; {remaining} uninvested)",
                inc.essentia_pool
            )],
        })
    }

    /// Unshape all soulmelds, clearing active chakra binds and invested essentia.
    pub fn unshape_soulmelds(&self, draft: &CharacterDraft) -> EngineResult<PlayResult> {
        let snap = require_available_snapshot(self, draft)?;
        if snap.incarnum.is_none() {
            return Err(EngineError::rule_failure(
                "Character has no Incarnum meldshaping progression",
            ));
        }

        let mut state = draft.class_play.clone();
        let shaped_count = state.non_vancian.incarnum_shaped_soulmelds.len();
        let bind_count = state.non_vancian.incarnum_chakra_binds.len();
        if shaped_count > 0 {
            state.non_vancian.incarnum_shaped_soulmelds.clear();
        }
        if bind_count > 0 {
            state.non_vancian.incarnum_chakra_binds.clear();
        }
        if !state.non_vancian.incarnum_invested_essentia.is_empty() {
            state.non_vancian.incarnum_invested_essentia.clear();
        }
        bump_revision(&mut state)?;

        Ok(PlayResult {
            ledger: None,
            state,
            success: true,
            facts: vec![format!(
                "Unshaped {shaped_count} soulmeld(s), released {bind_count} chakra bind(s), and reclaimed all invested essentia"
            )],
        })
    }

    // =========================================================================
    // Unified `PrepModel::PointOrFocusPool` / Non-Vancian EncounterLedger Pools
    // =========================================================================

    /// Register a `PrepModel::PointOrFocusPool` (or non-Vancian mental focus /
    /// psychic / ki / power-point pool) in `EncounterLedger` Table 2.
    pub fn register_point_or_focus_pool(
        &self,
        ledger: &mut pcgen_core::encounter_ledger::EncounterLedger,
        actor: &pcgen_core::mechanisms::ActorId,
        prep_model: &pcgen_core::magic_track::PrepModel,
        capacity: u32,
        cadence: pcgen_core::mechanisms::PoolResetCadence,
    ) -> EngineResult<pcgen_core::mechanisms::PoolId> {
        let pcgen_core::magic_track::PrepModel::PointOrFocusPool { pool_id } = prep_model else {
            return Err(EngineError::invalid_input(
                "register_point_or_focus_pool requires PrepModel::PointOrFocusPool",
            ));
        };
        if pool_id.trim().is_empty() {
            return Err(EngineError::invalid_input("Pool ID cannot be empty"));
        }
        let pid = pcgen_core::mechanisms::PoolId::new(pool_id.clone());
        ledger.register_pool(actor.clone(), pid.clone(), capacity, cadence);
        Ok(pid)
    }

    /// Spend points from a `PrepModel::PointOrFocusPool` tracked in `EncounterLedger` Table 2,
    /// returning `(spent_now, remaining_after)`.
    pub fn spend_point_or_focus_pool(
        &self,
        ledger: &mut pcgen_core::encounter_ledger::EncounterLedger,
        actor: &pcgen_core::mechanisms::ActorId,
        prep_model: &pcgen_core::magic_track::PrepModel,
        cost: u32,
    ) -> EngineResult<(u32, u32)> {
        let pcgen_core::magic_track::PrepModel::PointOrFocusPool { pool_id } = prep_model else {
            return Err(EngineError::invalid_input(
                "spend_point_or_focus_pool requires PrepModel::PointOrFocusPool",
            ));
        };
        let pid = pcgen_core::mechanisms::PoolId::new(pool_id.clone());
        let spent = ledger
            .spend_pool(actor, &pid, cost, false)
            .map_err(|err| EngineError::rule_failure(err.to_string()))?;
        let key = pcgen_core::encounter_ledger::PoolKey::new(actor.clone(), pid);
        let remaining = ledger.pools.get(&key).map(|s| s.remaining()).unwrap_or(0);
        Ok((spent, remaining))
    }
}

#[cfg(test)]
mod point_pool_tests {
    use super::*;
    use pcgen_core::encounter_ledger::EncounterLedger;
    use pcgen_core::magic_track::PrepModel;
    use pcgen_core::mechanisms::{ActorId, PoolResetCadence};
    use pcgen_core::CompiledRulePack;

    #[test]
    fn point_or_focus_pool_registers_spends_and_resets_via_encounter_ledger() {
        let engine = Engine::new(CompiledRulePack::default());
        let mut ledger = EncounterLedger::new();
        let actor = ActorId::new("self");
        let model = PrepModel::PointOrFocusPool {
            pool_id: "occultist_mental_focus".to_string(),
        };

        let id = match engine.register_point_or_focus_pool(
            &mut ledger,
            &actor,
            &model,
            8,
            PoolResetCadence::Daily,
        ) {
            Ok(id) => id,
            Err(err) => panic!("register pool failed: {err}"),
        };
        assert_eq!(id.as_str(), "occultist_mental_focus");

        let (spent, rem) = match engine.spend_point_or_focus_pool(&mut ledger, &actor, &model, 3) {
            Ok(v) => v,
            Err(err) => panic!("spend 3 failed: {err}"),
        };
        assert_eq!((spent, rem), (3, 5));

        // Overspend fails cleanly.
        assert!(engine
            .spend_point_or_focus_pool(&mut ledger, &actor, &model, 6)
            .is_err());

        // Non-PointOrFocusPool models are rejected.
        assert!(engine
            .spend_point_or_focus_pool(&mut ledger, &actor, &PrepModel::SlotPrepared, 1)
            .is_err());

        // Daily reset restores full capacity.
        ledger.reset_cadence(PoolResetCadence::Daily);
        let (spent2, rem2) = match engine.spend_point_or_focus_pool(&mut ledger, &actor, &model, 8)
        {
            Ok(v) => v,
            Err(err) => panic!("post-reset spend failed: {err}"),
        };
        assert_eq!((spent2, rem2), (8, 0));
    }
}
