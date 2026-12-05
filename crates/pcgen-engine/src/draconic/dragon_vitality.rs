//! PHB II p.14: one Touch of Vitality may combine healing and condition cures.
use crate::{
    class_play::PlayResult,
    primitives::{
        pool::{
            clear_condition_timers, close_poison_exposures, cure_unblocked_diseases,
            has_blocked_disease, resolve_touch_healing_pool, spell_condition_matches_name,
            spend_daily_use, ConditionTimerCleanup, TouchHealingEffect, TouchHealingPoolSpec,
            TouchHealingRequest, UndeadPoolBehavior,
        },
        sla::{
            finish_checked, resolve_concentration_check, validate_d20, validate_target_present,
            validate_touch_geometry, ConcentrationCheckRequest, TouchWillingness,
        },
        timed::{checked_expiry, is_active_at, require_active_at, TimedWindow},
    },
    CharacterDraft, Engine, EngineError, EngineResult,
};
use pcgen_core::class_play::TargetBody;
pub(crate) use pcgen_engine_core::play_queries::dragon_vitality::flight_from_features;

const VITALITY_POOL_KEY: &str = "Dragon Shaman: Touch of Vitality";
const VITALITY_CONDITIONS: &[&str] = &[
    "dazed",
    "fatigued",
    "sickened",
    "exhausted",
    "nauseated",
    "stunned",
    "blinded",
    "deafened",
    "poisoned",
    "diseased",
];

pub(crate) fn end_commune(state: &mut pcgen_core::class_play::ClassPlay, reason: &str) {
    if let Some(session) = state
        .draconic
        .dragon_commune
        .as_mut()
        .filter(|session| !session.ended)
    {
        session.ended = true;
        session.end_reason = Some(reason.into());
    }
}

pub(crate) fn refresh_commune(state: &mut pcgen_core::class_play::ClassPlay) {
    let Some(session) = state
        .draconic
        .dragon_commune
        .as_ref()
        .filter(|session| !session.ended)
    else {
        return;
    };
    let now = state.scene.encounter.seconds;
    let reason = if !is_active_at(session.expires, now, session.ended, false) {
        Some("Commune duration expired")
    } else if session.casting_maintained_until < session.ready_at
        && now > session.casting_maintained_until
    {
        Some("Continuous casting round was not maintained")
    } else if state
        .scene
        .actors
        .get("self")
        .is_none_or(|actor| actor.dead || actor.unconscious)
        || ["dazed", "stunned", "paralyzed", "nauseated", "fascinated"]
            .iter()
            .any(|name| crate::combat::condition(state, "self", name))
    {
        Some("Caster incapacitated or unable to maintain the commune")
    } else {
        None
    };
    if let Some(reason) = reason {
        end_commune(state, reason);
    }
}

#[derive(Debug, Clone, Copy)]
pub struct TouchDragonVitalityRequest<'a> {
    pub target: &'a str,
    pub healing: u32,
    pub conditions: &'a [String],
    pub ability_recovery: &'a std::collections::BTreeMap<String, u32>,
    pub negative_levels: u32,
    pub selection: Option<(&'a [usize], &'a [usize])>,
}

struct ValidatedVitalityContext {
    daily_cap: u32,
    cure_values: Option<std::collections::BTreeMap<String, i32>>,
    living_construct: bool,
}

fn validate_negative_level_selection(
    d: &CharacterDraft,
    target: &str,
    negative_levels: u32,
    selection: Option<(&[usize], &[usize])>,
) -> EngineResult<()> {
    let Some((drain, timed)) = selection else {
        return Ok(());
    };
    if drain.len().checked_add(timed.len()) != Some(negative_levels as usize) {
        return Err(EngineError::invalid_input(
            "Selected negative-level records must match the requested count",
        ));
    }
    let mut unique = std::collections::BTreeSet::new();
    for index in drain {
        if !unique.insert(*index)
            || !d
                .class_play
                .divine
                .necromancy
                .negative_levels
                .get(*index)
                .is_some_and(|level| level.target == target)
        {
            return Err(EngineError::invalid_input(
                "Select unique current energy-drain records belonging to the recipient",
            ));
        }
    }
    unique.clear();
    let now = d.class_play.scene.encounter.seconds;
    for index in timed {
        if !unique.insert(*index)
            || !d
                .class_play
                .divine
                .necromancy
                .timed_negative_levels
                .get(*index)
                .is_some_and(|level| {
                    level.target == target && is_active_at(level.expires, now, false, false)
                })
        {
            return Err(EngineError::invalid_input(
                "Select unique unexpired timed negative-level records belonging to the recipient",
            ));
        }
    }
    Ok(())
}

fn apply_vitality_condition_cures(
    state: &mut pcgen_core::class_play::ClassPlay,
    target: &str,
    selected: &std::collections::BTreeSet<&str>,
    living_construct: bool,
    facts: &mut Vec<String>,
) {
    let restricted_disease = has_blocked_disease(state, target);
    state.scene.encounter.conditions.retain(|condition| {
        condition.target != target
            || condition.name == "diseased" && restricted_disease
            || !selected.contains(condition.name.as_str())
                && !(condition.name == "blind" && selected.contains("blinded"))
    });
    state.combat.combat_state.effects.retain(|_, effect| {
        effect.target != target
            || !selected
                .iter()
                .any(|name| spell_condition_matches_name(&effect.condition, name))
    });
    clear_condition_timers(
        state,
        target,
        ConditionTimerCleanup {
            clear_stunned: selected.contains("stunned"),
            clear_dazed: selected.contains("dazed"),
            clear_fatigued: selected.contains("fatigued"),
            stunned_reason: "Touch of Vitality selected and removed stunned",
            dazed_reason: "Touch of Vitality selected and removed dazed",
        },
    );
    if selected.contains("deafened") {
        let ended = crate::sensory_ambush::end_conditions(
            state,
            target,
            &["deaf", "deafened"],
            "Touch of Vitality",
        );
        facts.push(format!(
            "Touch of Vitality ended {ended} active source-bound deafening ambush effects."
        ));
    }
    if living_construct {
        facts.push("Living construct: HP healing points have half effect, rounded down; selected actual ability damage recovery costs twice the ordinary points. Condition and negative-level removal costs are unchanged.".into());
    }
    if selected.contains("poisoned") {
        let (closed, ended) = close_poison_exposures(state, target);
        facts.push(format!(
            "{target}: removed poison from {closed} unresolved recorded exposures and ended {ended} exposure-bound temporary poison conditions. The selected poisoned cure costs its ordinary shared points even when only a temporary effect remains. Prior instantaneous damage, independent conditions and future exposures remain independent; no timed poison immunity is granted."
        ));
    }
    if selected.contains("diseased") {
        let (removed, remaining) = cure_unblocked_diseases(state, target, None);
        facts.push(format!(
            "{target}: removed {removed} recorded diseases; {remaining} special cure-restricted diseases remain. Existing damage and drain are not cured."
        ));
    }
}

fn apply_vitality_negative_level_recovery(
    state: &mut pcgen_core::class_play::ClassPlay,
    target: &str,
    negative_levels: u32,
    selection: Option<(&[usize], &[usize])>,
    facts: &mut Vec<String>,
) -> EngineResult<()> {
    // Preserve stable order: save-bearing energy drain first, then
    // unexpired timed levels. Removing one level does not end its source.
    let mut remaining = negative_levels;
    let mut index = 0;
    state.divine.necromancy.negative_levels.retain(|level| {
        let remove = selection.map_or(level.target == target && remaining > 0, |(drain, _)| {
            drain.contains(&index)
        });
        index += 1;
        if remove {
            remaining -= 1;
            false
        } else {
            true
        }
    });
    let mut index = 0;
    let now = state.scene.encounter.seconds;
    state
        .divine
        .necromancy
        .timed_negative_levels
        .retain(|level| {
            let remove = selection.map_or(
                level.target == target
                    && is_active_at(level.expires, now, false, false)
                    && remaining > 0,
                |(_, timed)| timed.contains(&index),
            );
            index += 1;
            if remove {
                remaining -= 1;
                false
            } else {
                true
            }
        });
    let restored = i64::from(negative_levels) * 5;
    let hp = state
        .scene
        .health
        .get_mut(target)
        .ok_or_else(|| EngineError::missing_evidence("Record negative-level recipient HP"))?;
    hp.current = hp
        .current
        .checked_add(restored)
        .ok_or_else(|| EngineError::overflow("Negative-level recovery HP overflow"))?;
    hp.maximum = hp
        .maximum
        .checked_add(restored)
        .ok_or_else(|| EngineError::overflow("Negative-level recovery HP overflow"))?;
    crate::necromancy::recover_timed_level_unconscious(state, target);
    facts.push(format!(
        "{target}: removed {negative_levels} current negative levels using {}; restored {restored} current/maximum HP. Permanent level loss and spells already expended remain unchanged.",
        if selection.is_some() {
            "explicit source-record selection"
        } else {
            "stored order, energy drain before timed levels"
        }
    ));
    Ok(())
}

impl Engine {
    pub fn check_dragon_commune_distraction_checked(
        &self,
        d: &CharacterDraft,
        kind: pcgen_core::class_play::DragonCommuneDistractionKind,
        source: &str,
        die: u32,
    ) -> EngineResult<PlayResult> {
        use pcgen_core::class_play::{
            DragonCommuneDistraction, DragonCommuneDistractionKind as Kind,
        };
        if !(1..=20).contains(&die) || source.trim().is_empty() || source.len() > 1000 {
            return Err(EngineError::invalid_input(
                "Supply a Concentration d20 and a unique distraction event source",
            ));
        }
        let now = d.class_play.scene.encounter.seconds;
        let session = d
            .class_play
            .draconic
            .dragon_commune
            .as_ref()
            .filter(|session| {
                is_active_at(session.ready_at, now, session.ended, false)
                    && now <= session.casting_maintained_until
            })
            .ok_or_else(|| {
                EngineError::rule_failure(
                    "A distraction check requires active continuous commune casting",
                )
            })?;
        if matches!(&kind, Kind::Grappling) {
            if !crate::concentration::grappled(&d.class_play) {
                return Err(EngineError::rule_failure(
                    "A grapple interruption requires an actual current grapple or pin",
                ));
            }
            let mut state = d.class_play.clone();
            end_commune(
                &mut state,
                "Grappling interrupted the ten-minute casting; a long spell cannot be cast in a grapple",
            );
            return finish_checked(
                state,
                false,
                vec!["The ten-minute commune casting ended through actual grappling. No Concentration roll can permit this longer casting; no Repose use or physical-check susceptibility is triggered by an unnecessary roll. Prior resources remain spent.".into()],
            );
        }
        if matches!(&kind, Kind::Entangled)
            && !crate::combat::condition(&d.class_play, "self", "entangled")
        {
            return Err(EngineError::rule_failure(
                "An entanglement casting check requires the actual current native condition",
            ));
        }
        if session
            .distractions
            .iter()
            .any(|event| event.source == source.trim())
        {
            return Err(EngineError::rule_failure(
                "This distraction event already has a resolved check",
            ));
        }
        let difficulty = match &kind {
            Kind::VigorousMotion | Kind::WindDebris | Kind::Entangled => 15,
            Kind::ViolentMotion => 20,
            Kind::WindRain => 10,
            Kind::Grappling => {
                return Err(EngineError::rule_failure(
                    "Grappling interrupts this long casting instead of permitting a Concentration check",
                ));
            }
            Kind::DistractingSpell { save_dc } => {
                if *save_dc == 0 || *save_dc > 1_000_000 {
                    return Err(EngineError::invalid_input(
                        "Supply the distracting spell's bounded actual or hypothetical save DC",
                    ));
                }
                i64::from(*save_dc) + 5
            }
        };
        let mut state = d.class_play.clone();
        let mut facts = Vec::new();
        let event = format!("dragon-commune-distraction:{}", d.class_play.revision);
        let check = resolve_concentration_check(
            self,
            d,
            &mut state,
            ConcentrationCheckRequest {
                die,
                dc: difficulty,
                event: &event,
                source,
                combat_casting: false,
            },
            &mut facts,
        )?;
        state
            .draconic
            .dragon_commune
            .as_mut()
            .ok_or_else(|| EngineError::rule_failure("Commune unavailable"))?
            .distractions
            .push(DragonCommuneDistraction {
                kind,
                source: source.trim().into(),
                seconds: now,
                die: check.die,
                total: check.total,
                difficulty: check.dc,
                passed: check.passed,
            });
        if !check.passed {
            end_commune(
                &mut state,
                "Noninjury casting distraction Concentration check failed",
            );
        }
        facts.push(format!(
            "Commune distraction {}: Concentration {} vs DC {}; maintained {}. No extra action is spent.",
            source.trim(),
            check.total,
            check.dc,
            check.passed
        ));
        finish_checked(state, check.passed, facts)
    }

    pub fn check_dragon_commune_distraction(
        &self,
        d: &CharacterDraft,
        kind: pcgen_core::class_play::DragonCommuneDistractionKind,
        source: &str,
        die: u32,
    ) -> Result<PlayResult, String> {
        self.check_dragon_commune_distraction_checked(d, kind, source, die)
            .map_err(Into::into)
    }

    pub fn maintain_dragon_commune_casting_checked(
        &self,
        d: &CharacterDraft,
    ) -> EngineResult<PlayResult> {
        crate::monk_actions::require_action_available(d).map_err(EngineError::from_legacy)?;
        crate::combat::require_attention(d).map_err(EngineError::from_legacy)?;
        let mut session = d
            .class_play
            .draconic
            .dragon_commune
            .clone()
            .filter(|session| !session.ended)
            .ok_or_else(|| EngineError::rule_failure("Begin an active commune first"))?;
        if crate::concentration::grappled(&d.class_play) {
            let mut state = d.class_play.clone();
            end_commune(&mut state, "Grappling interrupted the ten-minute casting");
            return finish_checked(
                state,
                false,
                vec!["The actual grapple/pin interrupts this long casting. No continuation action or ineligible Concentration check is performed.".into()],
            );
        }
        let now = d.class_play.scene.encounter.seconds;
        if session.casting_maintained_until >= session.ready_at
            || now != session.casting_maintained_until
        {
            return Err(EngineError::rule_failure(
                "Maintain casting at the next six-second boundary before completing the ten-minute interval",
            ));
        }
        if session
            .injuries
            .iter()
            .any(|injury| injury.passed != Some(true))
        {
            return Err(EngineError::rule_failure(
                "Resolve pending casting injury checks before continuing",
            ));
        }
        let actor = validate_target_present(&d.class_play, "self", "Register self")?;
        if actor.dead
            || actor.unconscious
            || ["dazed", "stunned", "paralyzed", "fascinated"]
                .iter()
                .any(|name| crate::combat::condition(&d.class_play, "self", name))
        {
            return Err(EngineError::rule_failure(
                "The shaman cannot continue casting",
            ));
        }
        let mut state = d.class_play.clone();
        crate::reactive_actions::spend_full_round_action(&mut state)
            .map_err(EngineError::from_legacy)?;
        // The shared action helper ends other casting. This is the same cast,
        // so restore the validated session after charging its continuation.
        session.casting_maintained_until =
            checked_expiry(now, 1, 6, "Casting time overflow")?.min(session.ready_at);
        let until = session.casting_maintained_until;
        state.draconic.dragon_commune = Some(session);
        finish_checked(
            state,
            true,
            vec![format!(
                "One full-round casting continuation recorded through time {until}; advance time and actual turns normally. No additional weekly use or cooldown is charged."
            )],
        )
    }

    pub fn maintain_dragon_commune_casting(
        &self,
        d: &CharacterDraft,
    ) -> Result<PlayResult, String> {
        self.maintain_dragon_commune_casting_checked(d)
            .map_err(Into::into)
    }

    pub fn resolve_dragon_commune_injury_checked(
        &self,
        d: &CharacterDraft,
        index: usize,
        die: u32,
    ) -> EngineResult<PlayResult> {
        validate_d20(die, "Supply a Concentration d20")?;
        let session = d
            .class_play
            .draconic
            .dragon_commune
            .as_ref()
            .ok_or_else(|| EngineError::rule_failure("No active dragon commune"))?;
        require_active_at(
            session.expires,
            d.class_play.scene.encounter.seconds,
            session.ended,
            false,
            "No active dragon commune",
        )?;
        let injury = session
            .injuries
            .get(index)
            .filter(|injury| injury.passed.is_none())
            .ok_or_else(|| EngineError::invalid_input("Choose an unresolved commune injury"))?;
        let dc = 15i64
            .checked_add(if injury.continuous {
                injury.damage / 2
            } else {
                injury.damage
            })
            .ok_or_else(|| EngineError::overflow("Commune Concentration DC overflow"))?;
        let mut state = d.class_play.clone();
        let mut facts = Vec::new();
        let event = format!("dragon-commune-injury:{}:{index}", d.class_play.revision);
        let check = resolve_concentration_check(
            self,
            d,
            &mut state,
            ConcentrationCheckRequest {
                die,
                dc,
                event: &event,
                source: "Actual dragon commune casting injury",
                combat_casting: false,
            },
            &mut facts,
        )?;
        let injury = state
            .draconic
            .dragon_commune
            .as_mut()
            .and_then(|session| session.injuries.get_mut(index))
            .ok_or_else(|| EngineError::rule_failure("Commune injury unavailable"))?;
        injury.die = Some(check.die);
        injury.total = Some(check.total);
        injury.passed = Some(check.passed);
        if !check.passed {
            end_commune(
                &mut state,
                "Injury Concentration check failed while casting",
            );
        }
        facts.push(format!(
            "Dragon commune injury: Concentration {} vs DC {}; maintained {}. No extra action or use is spent by this check.",
            check.total, check.dc, check.passed
        ));
        finish_checked(state, check.passed, facts)
    }

    pub fn resolve_dragon_commune_injury(
        &self,
        d: &CharacterDraft,
        index: usize,
        die: u32,
    ) -> Result<PlayResult, String> {
        self.resolve_dragon_commune_injury_checked(d, index, die)
            .map_err(Into::into)
    }

    pub fn end_dragon_commune_checked(
        &self,
        d: &CharacterDraft,
        reason: &str,
    ) -> EngineResult<PlayResult> {
        if reason.trim().is_empty() || reason.len() > 1000 {
            return Err(EngineError::invalid_input(
                "Record a bounded commune interruption or ending reason",
            ));
        }
        if d.class_play
            .draconic
            .dragon_commune
            .as_ref()
            .is_none_or(|session| session.ended)
        {
            return Err(EngineError::rule_failure("No active commune to end"));
        }
        let mut state = d.class_play.clone();
        end_commune(&mut state, reason.trim());
        finish_checked(
            state,
            true,
            vec![format!(
                "Dragon commune ended: {}. Recorded answers and the seven-day cooldown remain.",
                reason.trim()
            )],
        )
    }

    pub fn end_dragon_commune(
        &self,
        d: &CharacterDraft,
        reason: &str,
    ) -> Result<PlayResult, String> {
        self.end_dragon_commune_checked(d, reason)
            .map_err(Into::into)
    }

    pub fn begin_dragon_commune_checked(&self, d: &CharacterDraft) -> EngineResult<PlayResult> {
        crate::rogue_strike::require_synaptic_access(&d.class_play, "self")
            .map_err(EngineError::from_legacy)?;
        crate::dragon_aura::require_power(self.pack(), d).map_err(EngineError::from_legacy)?;
        crate::monk_actions::require_action_available(d).map_err(EngineError::from_legacy)?;
        crate::combat::require_attention(d).map_err(EngineError::from_legacy)?;
        crate::native_charge::require_ordinary_action(d).map_err(EngineError::from_legacy)?;
        let features = self
            .class_feature_values(d)
            .map_err(EngineError::from_legacy)?;
        let feature = features
            .iter()
            .find(|feature| {
                feature.class_id == "Dragon Shaman" && feature.name == "Commune with Dragon Spirit"
            })
            .ok_or_else(|| EngineError::rule_failure("Acquire Commune with Dragon Spirit first"))?;
        let actor = validate_target_present(&d.class_play, "self", "Register self")?;
        if actor.dead || actor.unconscious || crate::bard::fascinated(d, "self") {
            return Err(EngineError::rule_failure(
                "A capable conscious shaman is required",
            ));
        }
        let now = d.class_play.scene.encounter.seconds;
        let key = "Dragon Shaman: Commune with Dragon Spirit";
        if d.class_play
            .scene
            .encounter
            .cooldowns
            .get(key)
            .is_some_and(|until| is_active_at(*until, now, false, false))
        {
            return Err(EngineError::rule_failure(
                "Seven-day commune recovery has not elapsed",
            ));
        }
        let questions = u32::try_from(
            *feature
                .values
                .get("questions")
                .ok_or_else(|| EngineError::rule_data("Commune question count unavailable"))?,
        )
        .map_err(|_| EngineError::rule_data("Invalid question count"))?;
        let days = u64::try_from(
            *feature
                .values
                .get("recovery_days")
                .ok_or_else(|| EngineError::rule_data("Commune recovery unavailable"))?,
        )
        .map_err(|_| EngineError::rule_data("Invalid recovery"))?;
        let hd = d
            .class_play
            .scene
            .encounter
            .combat
            .get("self")
            .ok_or_else(|| EngineError::missing_evidence("Record caster Hit Dice"))?
            .hit_dice;
        let ready = checked_expiry(now, 1, 600, "Commune time overflow")?;
        let expires = checked_expiry(ready, u64::from(hd), 6, "Commune duration overflow")?;
        let recovery = checked_expiry(now, days, 86400, "Commune recovery overflow")?;
        let mut state = d.class_play.clone();
        crate::reactive_actions::spend_full_round_action(&mut state)
            .map_err(EngineError::from_legacy)?;
        state.scene.encounter.cooldowns.insert(key.into(), recovery);
        state.draconic.dragon_commune = Some(pcgen_core::class_play::DragonCommune {
            distractions: vec![],
            casting_maintained_until: now + 6,
            injuries: vec![],
            end_reason: None,
            ready_at: ready,
            expires,
            question_limit: questions,
            ended: false,
            answers: vec![],
        });
        finish_checked(
            state,
            true,
            vec![format!(
                "Commune begun: maintain uninterrupted casting for 600 seconds, then ask up to {questions} questions before time {expires}. Recovery ends at {recovery}; no material, focus or XP cost. Continue with a full-round casting action at each six-second boundary; other distractions still require source-specific adjudication."
            )],
        )
    }

    pub fn begin_dragon_commune(&self, d: &CharacterDraft) -> Result<PlayResult, String> {
        self.begin_dragon_commune_checked(d).map_err(Into::into)
    }

    pub fn answer_dragon_commune_checked(
        &self,
        d: &CharacterDraft,
        question: &str,
        answer: &str,
        source: &str,
        uninterrupted: bool,
    ) -> EngineResult<PlayResult> {
        crate::monk_actions::require_action_available(d).map_err(EngineError::from_legacy)?;
        crate::combat::require_attention(d).map_err(EngineError::from_legacy)?;
        let session = d
            .class_play
            .draconic
            .dragon_commune
            .as_ref()
            .ok_or_else(|| EngineError::rule_failure("Begin a dragon commune first"))?;
        let now = d.class_play.scene.encounter.seconds;
        if session.casting_maintained_until < session.ready_at {
            return Err(EngineError::rule_failure(
                "Complete every full-round casting continuation before receiving answers",
            ));
        }
        if session
            .injuries
            .iter()
            .any(|injury| injury.passed != Some(true))
        {
            return Err(EngineError::rule_failure(
                "Resolve all casting injury Concentration checks before receiving commune answers",
            ));
        }
        let window = TimedWindow::new(session.ready_at, session.expires, session.ended, false);
        if !window.is_active_at(now) || session.answers.len() >= session.question_limit as usize {
            return Err(EngineError::rule_failure(
                "Commune is not ready, expired, ended or has no questions remaining",
            ));
        }
        let actor = validate_target_present(&d.class_play, "self", "Register self")?;
        if !uninterrupted || actor.dead || actor.unconscious || crate::bard::fascinated(d, "self") {
            return Err(EngineError::rule_failure(
                "Confirm uninterrupted casting and questioning by a capable shaman",
            ));
        }
        if question.trim().is_empty()
            || question.len() > 2000
            || answer.trim().is_empty()
            || answer.split_whitespace().count() > 5
            || answer.len() > 300
            || source.trim().is_empty()
            || source.len() > 1000
        {
            return Err(EngineError::invalid_input(
                "Supply a bounded yes/no question, an adjudicated answer of at most five words and its source",
            ));
        }
        let mut state = d.class_play.clone();
        let session = state
            .draconic
            .dragon_commune
            .as_mut()
            .ok_or_else(|| EngineError::rule_failure("Commune unavailable"))?;
        session
            .answers
            .push(pcgen_core::class_play::DragonCommuneAnswer {
                question: question.trim().into(),
                answer: answer.trim().into(),
                source: source.trim().into(),
            });
        if session.answers.len() == session.question_limit as usize {
            session.ended = true;
            session.end_reason = Some("Question limit reached".into());
        }
        finish_checked(
            state,
            true,
            vec!["Dragon commune answer recorded from the supplied adjudication; the engine does not invent the dragon spirit's knowledge or answers.".into()],
        )
    }

    pub fn answer_dragon_commune(
        &self,
        d: &CharacterDraft,
        question: &str,
        answer: &str,
        source: &str,
        uninterrupted: bool,
    ) -> Result<PlayResult, String> {
        self.answer_dragon_commune_checked(d, question, answer, source, uninterrupted)
            .map_err(Into::into)
    }

    /// PHB II p.14; this queries the acquired wings, not other flight sources.
    pub fn dragon_shaman_flight_checked(
        &self,
        d: &CharacterDraft,
    ) -> EngineResult<pcgen_core::movement::DraconicFlight> {
        crate::dragon_aura::require_power(self.pack(), d).map_err(EngineError::from_legacy)?;
        let features = self
            .class_feature_values(d)
            .map_err(EngineError::from_legacy)?;
        flight_from_features(d, &features).map_err(EngineError::from_legacy)
    }

    /// PHB II p.14; this queries the acquired wings, not other flight sources.
    pub fn dragon_shaman_flight(
        &self,
        d: &CharacterDraft,
    ) -> Result<pcgen_core::movement::DraconicFlight, String> {
        self.dragon_shaman_flight_checked(d).map_err(Into::into)
    }

    pub fn touch_dragon_vitality(
        &self,
        d: &CharacterDraft,
        target: &str,
        healing: u32,
        conditions: &[String],
    ) -> Result<PlayResult, String> {
        self.touch_dragon_vitality_with_ability_recovery(
            d,
            target,
            healing,
            conditions,
            &std::collections::BTreeMap::new(),
        )
    }

    pub fn touch_dragon_vitality_with_ability_recovery(
        &self,
        d: &CharacterDraft,
        target: &str,
        healing: u32,
        conditions: &[String],
        ability_recovery: &std::collections::BTreeMap<String, u32>,
    ) -> Result<PlayResult, String> {
        self.touch_dragon_vitality_cures(d, target, healing, conditions, ability_recovery, 0)
    }

    pub fn touch_dragon_vitality_cures(
        &self,
        d: &CharacterDraft,
        target: &str,
        healing: u32,
        conditions: &[String],
        ability_recovery: &std::collections::BTreeMap<String, u32>,
        negative_levels: u32,
    ) -> Result<PlayResult, String> {
        self.touch_dragon_vitality_selected(
            d,
            TouchDragonVitalityRequest {
                target,
                healing,
                conditions,
                ability_recovery,
                negative_levels,
                selection: None,
            },
        )
    }

    fn validate_vitality_access_and_recipient(
        &self,
        d: &CharacterDraft,
        request: TouchDragonVitalityRequest<'_>,
    ) -> EngineResult<ValidatedVitalityContext> {
        let target = request.target;
        crate::dragon_aura::require_power(self.pack(), d).map_err(EngineError::from_legacy)?;
        crate::spellthief::require_supernatural_use(d, "self").map_err(EngineError::from_legacy)?;
        validate_negative_level_selection(d, target, request.negative_levels, request.selection)?;
        crate::monk_actions::require_action_available(d).map_err(EngineError::from_legacy)?;
        crate::combat::require_attention(d).map_err(EngineError::from_legacy)?;
        crate::native_charge::require_ordinary_action(d).map_err(EngineError::from_legacy)?;
        let features = self
            .class_feature_values(d)
            .map_err(EngineError::from_legacy)?;
        let feature = features
            .iter()
            .find(|feature| {
                feature.class_id == "Dragon Shaman" && feature.name == "Touch of Vitality"
            })
            .ok_or_else(|| EngineError::rule_failure("Acquire Touch of Vitality first"))?;
        let cures = features.iter().find(|feature| {
            feature.class_id == "Dragon Shaman"
                && feature.name == "Touch of Vitality (Remove Conditions)"
        });
        if (!request.conditions.is_empty()
            || !request.ability_recovery.is_empty()
            || request.negative_levels > 0)
            && cures.is_none()
        {
            return Err(EngineError::rule_failure(
                "Condition, ability damage and negative-level removal require Dragon Shaman 11",
            ));
        }
        if request.conditions.len() > 10
            || request.ability_recovery.len() > 6
            || request.healing > 1_000_000
            || request.healing == 0
                && request.conditions.is_empty()
                && request.ability_recovery.is_empty()
                && request.negative_levels == 0
        {
            return Err(EngineError::invalid_input(
                "Choose positive healing and/or bounded cures",
            ));
        }
        let caster = validate_target_present(&d.class_play, "self", "Register self")?;
        let recipient = validate_target_present(&d.class_play, target, "Register recipient")?;
        let msg = "Require a capable shaman and a supported living willing touch recipient";
        if caster.dead
            || caster.unconscious
            || crate::bard::fascinated(d, "self")
            || recipient.dead
            || !matches!(
                recipient.body,
                TargetBody::Living | TargetBody::LivingConstruct
            )
        {
            return Err(EngineError::rule_failure(msg));
        }
        if target != "self" {
            validate_touch_geometry(
                caster,
                recipient,
                TouchWillingness::WillingOrUnconscious,
                msg,
            )?;
        }
        crate::monk_actions::require_same_plane(&d.class_play, "self", target)
            .map_err(EngineError::from_legacy)?;
        Ok(ValidatedVitalityContext {
            daily_cap: feature.daily_uses.unwrap_or(0),
            cure_values: cures.map(|feature| feature.values.clone()),
            living_construct: recipient.body == TargetBody::LivingConstruct,
        })
    }

    /// Typed `EngineResult`-native Touch of Vitality resolver delegating
    /// pool-cost planning, condition exchange, and daily spend to `primitives::pool`.
    pub fn touch_dragon_vitality_selected_checked(
        &self,
        d: &CharacterDraft,
        request: TouchDragonVitalityRequest<'_>,
    ) -> EngineResult<PlayResult> {
        let ctx = self.validate_vitality_access_and_recipient(d, request)?;
        let spec = TouchHealingPoolSpec {
            pool_key: VITALITY_POOL_KEY,
            daily_capacity: ctx.daily_cap,
            max_single_touch: Some(1_000_000),
            clamp_to_remaining: false,
            cap_half_hp: false,
            undead_behavior: UndeadPoolBehavior::Unaffected,
            living_construct_half_effect: true,
            condition_costs: ctx.cure_values.as_ref(),
            supported_conditions: VITALITY_CONDITIONS,
            ability_damage_point_cost: ctx
                .cure_values
                .as_ref()
                .and_then(|values| values.get("ability_damage_point_cost").copied()),
            negative_level_cost: ctx
                .cure_values
                .as_ref()
                .and_then(|values| values.get("negative_level_cost").copied()),
            insufficient_points_message: "Insufficient Touch of Vitality points",
        };
        let pool_req = TouchHealingRequest {
            target: request.target,
            healing_points: request.healing,
            conditions: request.conditions,
            ability_recovery: request.ability_recovery,
            negative_levels: request.negative_levels,
        };
        let outcome = resolve_touch_healing_pool(&d.class_play, &spec, &pool_req)?;
        let mut state = d.class_play.clone();
        crate::reactive_actions::spend_standard_action(&mut state)
            .map_err(EngineError::from_legacy)?;
        let counter = spend_daily_use(
            &mut state.scene.resources.daily,
            VITALITY_POOL_KEY,
            ctx.daily_cap,
            outcome.total_points_spent,
            spec.insufficient_points_message,
        )?;
        crate::dragon_aura::refresh(&mut state);
        let mut facts = vec![format!(
            "Touch of Vitality: one standard action, {} shared daily points spent; selected condition cures {:?}. Existing daily expenditure {}.",
            outcome.total_points_spent, request.conditions, counter.spent
        )];
        apply_vitality_condition_cures(
            &mut state,
            request.target,
            &outcome.selected_conditions,
            ctx.living_construct,
            &mut facts,
        );
        crate::ability_damage::restore(
            &mut state,
            request.target,
            request.ability_recovery,
            &mut facts,
        )
        .map_err(EngineError::from_legacy)?;
        if request.negative_levels > 0 {
            apply_vitality_negative_level_recovery(
                &mut state,
                request.target,
                request.negative_levels,
                request.selection,
                &mut facts,
            )?;
        }
        if let TouchHealingEffect::HealedLiving { effective_hp, .. } = outcome.effect {
            crate::encounter_health::apply_magical_healing(
                &mut state,
                request.target,
                effective_hp,
                false,
                &mut facts,
            )
            .map_err(EngineError::from_legacy)?;
        }
        finish_checked(state, true, facts)
    }

    /// Selected indices refer to the current revision's energy-drain and timed
    /// level vectors respectively; both lists must be unique and target-local.
    pub fn touch_dragon_vitality_selected(
        &self,
        d: &CharacterDraft,
        request: TouchDragonVitalityRequest<'_>,
    ) -> Result<PlayResult, String> {
        self.touch_dragon_vitality_selected_checked(d, request)
            .map_err(Into::into)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pcgen_core::class_play::{DragonCommune, DragonCommuneInjury, SceneActor};

    #[test]
    fn dragon_commune_checked_enforces_timed_window_and_validation() {
        let engine = Engine::new(pcgen_core::CompiledRulePack::default());
        let mut d = CharacterDraft::default();
        d.class_play.scene.actors.insert(
            "self".into(),
            SceneActor {
                body: TargetBody::Living,
                creature_type: "humanoid".into(),
                dead: false,
                allied: true,
                willing: true,
                unconscious: false,
                x: 0,
                y: 0,
                space: 5,
                touch_reach_feet: 5,
                path: pcgen_core::class_play::TargetPath::Clear,
            },
        );
        assert!(matches!(
            engine.end_dragon_commune_checked(&d, "   "),
            Err(EngineError::InvalidInput(_))
        ));
        assert!(matches!(
            engine.end_dragon_commune_checked(&d, "Interrupted"),
            Err(EngineError::RuleFailure(_))
        ));
        assert!(matches!(
            engine.resolve_dragon_commune_injury_checked(&d, 0, 21),
            Err(EngineError::InvalidInput(_))
        ));

        d.class_play.draconic.dragon_commune = Some(DragonCommune {
            distractions: vec![],
            casting_maintained_until: 600,
            injuries: vec![DragonCommuneInjury {
                damage: 8,
                continuous: false,
                die: None,
                total: None,
                passed: Some(true),
            }],
            end_reason: None,
            ready_at: 600,
            expires: 660,
            question_limit: 2,
            ended: false,
            answers: vec![],
        });
        // Before ready_at (599) -> RuleFailure.
        d.class_play.scene.encounter.seconds = 599;
        assert!(matches!(
            engine.answer_dragon_commune_checked(&d, "Safe?", "Yes", "GM", true),
            Err(EngineError::RuleFailure(_))
        ));
        // Inside active window [600, 660) -> succeeds.
        d.class_play.scene.encounter.seconds = 600;
        let answered = engine
            .answer_dragon_commune_checked(&d, "Safe?", "Yes", "GM", true)
            .expect("answer inside window succeeds");
        assert!(answered.success);
        // At expiry (660) -> RuleFailure.
        d.class_play.scene.encounter.seconds = 660;
        assert!(matches!(
            engine.answer_dragon_commune_checked(&d, "Safe?", "Yes", "GM", true),
            Err(EngineError::RuleFailure(_))
        ));
    }
}
