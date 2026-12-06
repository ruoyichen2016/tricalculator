//! CW p.116: concentration and duration-tail state, separate from bonus types.
use crate::{
    animal_companion::subordinates::bond_lifecycle::{self as bond, LegacyResultExt, OptionErrExt},
    class_play::PlayResult,
    CharacterDraft, Engine, EngineError, EngineResult,
};
use pcgen_core::{class_play::ClassPlay, combat::SpellCondition};

#[derive(Debug, Clone, Copy)]
struct AugmentFamiliarDistractionCheck<'a> {
    casting: &'a str,
    event: &'a str,
    kind: pcgen_core::tactics::DetectionEnvironment,
    source: &'a str,
    die: u32,
    base: i64,
}

pub(crate) fn require_duration_metamagic(
    spell: &str,
    metamagic: &[pcgen_core::magic::SpellRule],
) -> EngineResult<()> {
    if spell.eq_ignore_ascii_case("Augment Familiar") {
        bond::reject_rule(
            metamagic.contains(&pcgen_core::magic::SpellRule::Extend),
            "Augment Familiar has a concentration duration; its post-concentration tail does not establish an exception to Extend Spell's exclusion",
        )?;
        bond::reject_rule(
            metamagic.contains(&pcgen_core::magic::SpellRule::Persistent),
            "Augment Familiar has close range, not the personal or fixed range required by Persistent Spell",
        )?;
    }
    Ok(())
}

fn concentration_level(d: &CharacterDraft, casting: &str) -> EngineResult<u32> {
    let cast = d
        .class_play
        .scene
        .cast_effects
        .get(casting)
        .ok_evidence("Original casting unavailable")?;
    match cast.original_effective_spell_level {
        Some(level) => Ok(level),
        None if !cast
            .prepared_metamagic
            .contains(&pcgen_core::magic::SpellRule::Heighten) =>
        {
            cast.original_base_spell_level
                .ok_evidence("Original source spell level is unavailable")
        }
        None => Err(EngineError::missing_evidence(
            "Heightened concentration requires a frozen effective spell-level record; base level or metamagic slot cost cannot replace it",
        )),
    }
}

fn set_augment_effect_expiry(state: &mut ClassPlay, casting: &str, expires: u64, clamp: bool) {
    for effect in state
        .combat
        .combat_state
        .effects
        .values_mut()
        .filter(|effect| {
            effect.casting == casting && matches!(effect.condition, SpellCondition::AugmentFamiliar)
        })
    {
        effect.expires = if clamp {
            effect.expires.min(expires)
        } else {
            expires
        };
    }
}

pub(crate) fn enhancement_delta(
    state: &ClassPlay,
    target: &str,
    ability: &str,
) -> EngineResult<i32> {
    let index = match ability {
        "STR" => 0,
        "DEX" => 1,
        "CON" => 2,
        _ => return Ok(0),
    };
    if !state
        .companions
        .augment_familiar_sessions
        .keys()
        .any(|casting| active(state, casting, target))
    {
        return Ok(0);
    }
    let baseline = state
        .companions
        .familiar_enhancement_baselines
        .get(target)
        .ok_evidence(
            "Record included STR/DEX/CON enhancement components before using Augment Familiar ability scores",
        )?;
    let actor = state
        .divine
        .necromancy
        .actors
        .get(target)
        .ok_evidence("Familiar ability scores unavailable")?;
    for (index, key) in ["STR", "DEX", "CON"].iter().enumerate() {
        bond::reject_missing(
            actor.scores.get(*key) != Some(&baseline.scores[index]),
            "Familiar enhancement baseline is stale after a score change; record current typed components",
        )?;
    }
    bond::reject_missing(
        baseline.source.trim().is_empty(),
        "Familiar enhancement baseline requires a source",
    )?;
    Ok(bond::typed_bonus_delta(4, baseline.included[index]))
}

pub(crate) fn resistance_delta(
    d: &CharacterDraft,
    target: &str,
    kind: pcgen_core::magic::SaveKind,
) -> EngineResult<i32> {
    let index = match kind {
        pcgen_core::magic::SaveKind::Fortitude => 0,
        pcgen_core::magic::SaveKind::Reflex => 1,
        pcgen_core::magic::SaveKind::Will => 2,
        pcgen_core::magic::SaveKind::None => return Ok(0),
    };
    if !d
        .class_play
        .companions
        .augment_familiar_sessions
        .keys()
        .any(|casting| active(&d.class_play, casting, target))
    {
        return Ok(0);
    }
    let baseline = d
        .class_play
        .companions
        .familiar_resistance_baselines
        .get(target)
        .ok_evidence(
            "Record the familiar's included resistance save components before using Augment Familiar save bonuses",
        )?;
    let saves = d
        .class_play
        .scene
        .defenses
        .get(target)
        .ok_evidence("Familiar save totals unavailable")?;
    bond::reject_missing(
        baseline.save_totals != [saves.fortitude, saves.reflex, saves.will]
            || baseline.source.trim().is_empty(),
        "Familiar resistance baseline is stale after a save-total change; record its current typed components",
    )?;
    Ok(bond::typed_bonus_delta(2, baseline.included[index]))
}

pub(crate) fn active(state: &ClassPlay, casting: &str, target: &str) -> bool {
    let now = state.scene.encounter.seconds;
    state
        .companions
        .augment_familiar_sessions
        .get(casting)
        .is_some_and(|session| {
            session.target == target
                && session.tail_until.unwrap_or_else(|| {
                    session
                        .concentration_until
                        .saturating_add(session.tail_seconds)
                }) > now
        })
        && state.combat.combat_state.effects.values().any(|effect| {
            effect.casting == casting
                && effect.target == target
                && effect.expires > now
                && matches!(effect.condition, SpellCondition::AugmentFamiliar)
        })
        && crate::animal_companion::shared_delivery_active(state, casting)
}

fn tail(state: &mut ClassPlay, casting: &str, at: u64) {
    if let Some(session) = state.companions.augment_familiar_sessions.get_mut(casting) {
        if session.tail_until.is_none() {
            session.tail_until = Some(at.saturating_add(session.tail_seconds));
        }
        let until = session.tail_until.unwrap_or(at);
        set_augment_effect_expiry(state, casting, until, true);
    }
}

pub(crate) fn end_self_concentration(state: &mut ClassPlay) {
    let now = state.scene.encounter.seconds;
    let keys = state
        .companions
        .augment_familiar_sessions
        .iter()
        .filter(|(_, session)| {
            session.caster == "self"
                && session.guide_source.is_none()
                && session.tail_until.is_none()
        })
        .map(|(key, _)| key.clone())
        .collect::<Vec<_>>();
    for key in keys {
        let at = state
            .companions
            .augment_familiar_sessions
            .get(&key)
            .and_then(|session| {
                session
                    .injuries
                    .iter()
                    .filter(|injury| injury.passed.is_none())
                    .map(|injury| injury.seconds)
                    .min()
            })
            .unwrap_or(now)
            .min(now);
        tail(state, &key, at);
    }
}

pub(crate) fn end_guide_concentration(
    state: &mut ClassPlay,
) -> Vec<(String, pcgen_core::hexblade::AugmentFamiliarSession)> {
    let keys = state
        .companions
        .augment_familiar_sessions
        .iter()
        .filter(|(_, session)| session.guide_source.is_some() && session.tail_until.is_none())
        .map(|(key, _)| key.clone())
        .collect::<Vec<_>>();
    let mut interrupted = Vec::new();
    let now = state.scene.encounter.seconds;
    for key in keys {
        if let Some(session) = state.companions.augment_familiar_sessions.get(&key) {
            interrupted.push((key.clone(), session.clone()));
        }
        tail(state, &key, now);
    }
    interrupted
}

pub(crate) fn note_damage(
    state: &mut ClassPlay,
    target: &str,
    damage: i64,
    continuous: bool,
    facts: &mut Vec<String>,
) {
    if damage <= 0 {
        return;
    }
    let now = state.scene.encounter.seconds;
    for (casting, session) in state
        .companions
        .augment_familiar_sessions
        .iter_mut()
        .filter(|(_, session)| {
            session.caster == target
                && session.guide_source.is_none()
                && session.tail_until.is_none()
                && session.concentration_until >= now
        })
    {
        session
            .injuries
            .push(pcgen_core::hexblade::AugmentFamiliarInjury {
                seconds: now,
                damage,
                continuous,
                die: None,
                total: None,
                passed: None,
            });
        facts.push(format!(
            "Augment Familiar {casting}: injury {} requires Concentration before continuation; damage {damage}, continuous {continuous}.",
            session.injuries.len() - 1
        ));
    }
}

pub(crate) fn refresh(state: &mut ClassPlay) {
    let now = state.scene.encounter.seconds;
    let endings = state
        .companions
        .augment_familiar_sessions
        .iter()
        .filter(|(_, session)| session.tail_until.is_none())
        .filter_map(|(key, session)| {
            if session.guide_source.is_some() {
                return if active(state, key, &session.target) {
                    None
                } else {
                    Some((key.clone(), now))
                };
            }
            let incapable = state
                .scene
                .actors
                .get(&session.caster)
                .is_none_or(|actor| actor.dead || actor.unconscious)
                || [
                    "unconscious",
                    "sleeping",
                    "asleep",
                    "stunned",
                    "dazed",
                    "fascinated",
                    "nauseated",
                ]
                .iter()
                .any(|condition| crate::combat::condition(state, &session.caster, condition));
            if session.concentration_until < now {
                Some((key.clone(), session.concentration_until))
            } else if incapable || session.caster == "self" && state.scene.encounter.rage.is_some()
            {
                Some((key.clone(), now))
            } else {
                None
            }
        })
        .collect::<Vec<_>>();
    for (key, at) in endings {
        tail(state, &key, at);
    }
}

impl Engine {
    pub fn guide_augment_familiar(
        &self,
        d: &CharacterDraft,
        casting: &str,
        source: &str,
        suppressed: bool,
    ) -> EngineResult<PlayResult> {
        crate::spirit_detection::require_guide_assignment(d, suppressed)?;
        let trimmed = bond::require_bounded_text(
            source,
            1000,
            "Supply actual free-action Guide Magic assignment evidence",
        )?;
        let session = d
            .class_play
            .companions
            .augment_familiar_sessions
            .get(casting)
            .ok_rule("Resolve the actual Augment Familiar spell on its familiar first")?;
        bond::reject_rule(
            session.caster != "self"
                || session.guide_source.is_some()
                || session.tail_until.is_some()
                || session.concentration_until < d.class_play.scene.encounter.seconds
                || !active(&d.class_play, casting, &session.target)
                || session
                    .injuries
                    .iter()
                    .any(|injury| injury.passed != Some(true)),
            "Assign only an actual uninterrupted self-cast Augment Familiar after resolving existing injuries; its tail cannot restart concentration",
        )?;
        let mut state = d.class_play.clone();
        let session = state
            .companions
            .augment_familiar_sessions
            .get_mut(casting)
            .ok_rule("Session disappeared")?;
        session.guide_source = Some(trimmed.into());
        session.concentration_until = u64::MAX;
        set_augment_effect_expiry(&mut state, casting, u64::MAX, false);
        bond::finish_checked(state, true, vec![
            "Guide Magic assigned to Augment Familiar as a free action. This concentration duration has no printed maximum; the guide maintains it until the actual spell/source/concentration ends. Ordinary actions and shaman injuries do not end guide concentration. Stopping or suppressing the guide starts the original post-concentration tail, not a new spell or renewed slot. One guide cannot also maintain Detect Spirits.".into(),
        ])
    }

    pub fn resolve_augment_familiar_environment(
        &self,
        d: &CharacterDraft,
        casting: &str,
        event: &str,
        kind: pcgen_core::tactics::DetectionEnvironment,
        source: &str,
        die: u32,
    ) -> EngineResult<PlayResult> {
        use pcgen_core::tactics::DetectionEnvironment;
        let base = match kind {
            DetectionEnvironment::VigorousMotion | DetectionEnvironment::WindDrivenDebris => 10,
            DetectionEnvironment::ViolentMotion | DetectionEnvironment::Entangled => 15,
            DetectionEnvironment::ExtraordinaryMotion => 20,
            DetectionEnvironment::BlindingWindRain => 5,
            DetectionEnvironment::NondamagingSpell => {
                return Err(EngineError::invalid_input(
                    "Use the actual resolved nondamaging-spell distraction operation",
                ))
            }
        };
        self.augment_familiar_distraction(
            d,
            AugmentFamiliarDistractionCheck {
                casting,
                event,
                kind,
                source,
                die,
                base,
            },
        )
    }

    pub fn resolve_augment_familiar_spell_distraction(
        &self,
        d: &CharacterDraft,
        casting: &str,
        source_casting: &str,
        round: u32,
        die: u32,
    ) -> EngineResult<PlayResult> {
        bond::reject_rule(
            casting == source_casting,
            "The maintained spell cannot serve as its own distraction",
        )?;
        let source = d
            .class_play
            .scene
            .cast_effects
            .get(source_casting)
            .ok_rule("Resolve the distracting spell on the caster first")?;
        let key = format!("{round}:self");
        let outcome = source
            .resolved
            .get(&key)
            .ok_evidence("Distracting spell outcome on self unavailable")?;
        let when = d
            .class_play
            .scene
            .spell_defense_times
            .get(source_casting)
            .and_then(|events| events.get(&key))
            .copied();
        bond::reject_rule(
            source.hit_point_damage != Some(false)
                || outcome.resisted
                || outcome.effect != "full"
                || when != Some(d.class_play.scene.encounter.seconds),
            "Use a current resolved nondamaging spell that actually affected the concentrating caster; resisted, negated, untimed or partial-only outcomes do not establish this distraction",
        )?;
        self.augment_familiar_distraction(
            d,
            AugmentFamiliarDistractionCheck {
                casting,
                event: &format!("spell:{source_casting}:{round}"),
                kind: pcgen_core::tactics::DetectionEnvironment::NondamagingSpell,
                source: &format!("Resolved {source_casting} round {round} on self"),
                die,
                base: i64::from(source.save_dc),
            },
        )
    }

    fn augment_familiar_distraction(
        &self,
        d: &CharacterDraft,
        check: AugmentFamiliarDistractionCheck<'_>,
    ) -> EngineResult<PlayResult> {
        let AugmentFamiliarDistractionCheck {
            casting,
            event,
            kind,
            source,
            die,
            base,
        } = check;
        let session = d
            .class_play
            .companions
            .augment_familiar_sessions
            .get(casting)
            .ok_rule("Unknown Augment Familiar concentration session")?;
        let now = d.class_play.scene.encounter.seconds;
        bond::reject_rule(
            session.guide_source.is_some(),
            "The spirit guide is not exposed to the shaman's environment/spell distraction; no caster distraction check is required",
        )?;
        bond::reject_rule(
            session.caster != "self"
                || session.tail_until.is_some()
                || session.concentration_until < now
                || !active(&d.class_play, casting, &session.target),
            "A current unbroken self concentration session is required",
        )?;
        bond::reject_input(
            event.trim().is_empty()
                || event.len() > 200
                || source.trim().is_empty()
                || source.len() > 1000
                || !(1..=20).contains(&die)
                || session.distractions.contains_key(event.trim()),
            "Supply a new actual distraction event, its source and a valid Concentration d20; resolved events cannot be rerolled",
        )?;
        bond::reject_rule(
            session
                .injuries
                .iter()
                .any(|injury| injury.passed.is_none()),
            "Resolve pending native injuries before the later distraction",
        )?;
        let dc = base
            .checked_add(i64::from(concentration_level(d, casting)?))
            .ok_overflow("Distraction DC overflow")?;
        let total = self
            .skill_check_total(d, "Concentration", Some(die), true)
            .into_engine()?;
        let passed = total >= dc;
        let mut state = d.class_play.clone();
        state
            .companions
            .augment_familiar_sessions
            .get_mut(casting)
            .ok_rule("Session disappeared")?
            .distractions
            .insert(
                event.trim().into(),
                pcgen_core::hexblade::AugmentFamiliarDistraction {
                    kind,
                    source: source.trim().into(),
                    seconds: now,
                    die,
                    total,
                    dc,
                    passed,
                },
            );
        if !passed {
            tail(&mut state, casting, now);
        }
        bond::finish_checked(state, passed, vec![format!(
            "Augment Familiar distraction {event}: Concentration {total} vs DC {dc}; maintained {passed}. Spell level included; no defensive Combat Casting bonus, automatic natural-1/20 result, extra action or resource refund."
        )])
    }

    pub fn record_familiar_enhancement_baseline(
        &self,
        d: &CharacterDraft,
        target: &str,
        included: [u32; 3],
        source: &str,
        native_bonus_excluded: bool,
    ) -> EngineResult<PlayResult> {
        bond::require_augment_baseline_inputs(
            &d.class_play,
            target,
            included,
            source,
            native_bonus_excluded,
            "Supply a registered familiar, enhancement components 0–100, a source and recorded ability scores excluding native Augment Familiar bonuses",
        )?;
        let actor = d
            .class_play
            .divine
            .necromancy
            .actors
            .get(target)
            .ok_evidence("Record the familiar's actual ability scores first")?;
        let mut scores = [0; 3];
        for (index, key) in ["STR", "DEX", "CON"].iter().enumerate() {
            scores[index] = *actor
                .scores
                .get(*key)
                .ok_evidence("Record all three physical ability scores")?;
        }
        let mut state = d.class_play.clone();
        state.companions.familiar_enhancement_baselines.insert(
            target.into(),
            pcgen_core::hexblade::FamiliarEnhancementBaseline {
                included,
                scores,
                source: source.trim().into(),
            },
        );
        bond::finish_checked(state, true, vec![
            "Included physical enhancement components recorded; Augment Familiar contributes only the difference up to +4. Recorded base scores and damage/drain ledgers are unchanged.".into(),
        ])
    }

    pub fn record_familiar_resistance_baseline(
        &self,
        d: &CharacterDraft,
        target: &str,
        included: [u32; 3],
        source: &str,
        native_bonus_excluded: bool,
    ) -> EngineResult<PlayResult> {
        bond::require_augment_baseline_inputs(
            &d.class_play,
            target,
            included,
            source,
            native_bonus_excluded,
            "Supply a registered familiar, resistance components 0–100, a source and actual save totals excluding native Augment Familiar bonuses",
        )?;
        let saves = d
            .class_play
            .scene
            .defenses
            .get(target)
            .ok_evidence("Record the familiar's actual save totals first")?;
        let mut state = d.class_play.clone();
        state.companions.familiar_resistance_baselines.insert(
            target.into(),
            pcgen_core::hexblade::FamiliarResistanceBaseline {
                included,
                save_totals: [saves.fortitude, saves.reflex, saves.will],
                source: source.trim().into(),
            },
        );
        bond::finish_checked(state, true, vec![
            "Included resistance save components recorded. Augment Familiar contributes only the difference above each existing resistance bonus; native totals must exclude that contribution. No save totals or resources were changed.".into(),
        ])
    }

    pub fn resolve_augment_familiar_injury(
        &self,
        d: &CharacterDraft,
        casting: &str,
        index: usize,
        die: u32,
    ) -> EngineResult<PlayResult> {
        bond::require_d20(die, "Concentration requires a d20 from 1 to 20")?;
        let session = d
            .class_play
            .companions
            .augment_familiar_sessions
            .get(casting)
            .ok_rule("Unknown Augment Familiar session")?;
        bond::reject_rule(
            session.caster != "self" || session.tail_until.is_some(),
            "Resolve injury only during ongoing self concentration",
        )?;
        let injury = session
            .injuries
            .get(index)
            .ok_input("Unknown native injury event")?;
        bond::reject_rule(
            injury.passed.is_some() || injury.seconds != d.class_play.scene.encounter.seconds,
            "Resolve this current injury once before advancing time; later ability/skill changes cannot reconstruct its check",
        )?;
        bond::reject_rule(
            session
                .injuries
                .iter()
                .take(index)
                .any(|injury| injury.passed.is_none()),
            "Resolve native injuries in their actual order",
        )?;
        let level = concentration_level(d, casting)?;
        let damage = if injury.continuous {
            injury.damage / 2
        } else {
            injury.damage
        };
        let dc = 10i64
            .checked_add(damage)
            .and_then(|value| value.checked_add(i64::from(level)))
            .ok_overflow("Injury DC overflow")?;
        let total = self
            .skill_check_total(d, "Concentration", Some(die), true)
            .into_engine()?;
        let passed = total >= dc;
        let mut state = d.class_play.clone();
        let record = state
            .companions
            .augment_familiar_sessions
            .get_mut(casting)
            .and_then(|session| session.injuries.get_mut(index))
            .ok_rule("Injury disappeared")?;
        record.die = Some(die);
        record.total = Some(total);
        record.passed = Some(passed);
        if !passed {
            tail(&mut state, casting, injury.seconds);
        }
        bond::finish_checked(state, passed, vec![format!(
            "Augment Familiar injury {index}: Concentration {total} vs DC {dc}; maintained {passed}. No automatic natural 1/20 result or defensive-only Combat Casting bonus. Failure starts the original duration tail at the injury time."
        )])
    }

    pub fn maintain_augment_familiar(
        &self,
        d: &CharacterDraft,
        casting: &str,
    ) -> EngineResult<PlayResult> {
        self.maintain_augment_familiar_with_grapple(d, casting, None)
    }

    pub fn maintain_grappled_augment_familiar(
        &self,
        d: &CharacterDraft,
        casting: &str,
        die: u32,
    ) -> EngineResult<PlayResult> {
        self.maintain_augment_familiar_with_grapple(d, casting, Some(die))
    }

    fn maintain_augment_familiar_with_grapple(
        &self,
        d: &CharacterDraft,
        casting: &str,
        grapple_die: Option<u32>,
    ) -> EngineResult<PlayResult> {
        crate::monk_actions::require_action_available(d).into_engine()?;
        crate::combat::require_attention(d).into_engine()?;
        let session = d
            .class_play
            .companions
            .augment_familiar_sessions
            .get(casting)
            .ok_rule("Resolve Augment Familiar on the actual familiar first")?;
        let now = d.class_play.scene.encounter.seconds;
        bond::reject_rule(
            session.caster != "self"
                || session.tail_until.is_some()
                || session.concentration_until < now
                || !active(&d.class_play, casting, &session.target),
            "Only current unbroken self concentration may be maintained; a duration tail cannot restart concentration",
        )?;
        bond::reject_rule(
            session
                .injuries
                .iter()
                .any(|injury| injury.passed.is_none()),
            "Resolve all native injury Concentration checks before maintaining this spell",
        )?;
        let turn = d
            .class_play
            .combat
            .tactics
            .reactive_actions
            .as_ref()
            .ok_evidence(
                "Track actual own turns before spending the concentration standard action",
            )?
            .turn;
        let grappled = crate::concentration::grappled(&d.class_play);
        bond::reject_rule(
            grappled != grapple_die.is_some(),
            "Use the grappled maintenance check only while actually grappling, grappled or pinned; that state requires its own Concentration d20",
        )?;
        let grapple = if let Some(die) = grapple_die {
            bond::require_d20(die, "Grappled concentration requires a d20 from 1 to 20")?;
            let total = self
                .skill_check_total(d, "Concentration", Some(die), true)
                .into_engine()?;
            let dc = 20 + i64::from(concentration_level(d, casting)?);
            Some(pcgen_core::hexblade::AugmentFamiliarGrappleMaintenance {
                turn,
                seconds: now,
                pinned: crate::combat::condition(&d.class_play, "self", "pinned"),
                die,
                total,
                dc,
                passed: total >= dc,
            })
        } else {
            None
        };
        let until = bond::checked_time_add(now, 6, "Concentration time overflow")?;
        let expires =
            bond::checked_time_add(until, session.tail_seconds, "Duration tail overflow")?;
        let mut state = d.class_play.clone();
        crate::reactive_actions::spend_standard_action(&mut state).into_engine()?;
        let session = state
            .companions
            .augment_familiar_sessions
            .get_mut(casting)
            .ok_rule("Concentration session disappeared")?;
        if let Some(check) = grapple {
            let passed = check.passed;
            let fact = format!(
                "Grappled Augment Familiar maintenance: Concentration {} vs DC {}; maintained {}. Standard action spent on either result; no defensive-casting Combat Casting bonus or automatic natural 1/20 result.",
                check.total, check.dc, passed
            );
            session.grapple_maintenance.push(check);
            if !passed {
                tail(&mut state, casting, now);
                return bond::finish_checked(state, false, vec![fact]);
            }
        }
        session.guide_source = None;
        session.concentration_until = until;
        session.tail_until = None;
        set_augment_effect_expiry(&mut state, casting, expires, false);
        bond::finish_checked(state, true, vec![format!(
            "Augment Familiar concentration maintained through second {until}; standard action spent. Duration tail is frozen from the original casting."
        )])
    }

    pub fn stop_augment_familiar_concentration(
        &self,
        d: &CharacterDraft,
        casting: &str,
    ) -> EngineResult<PlayResult> {
        let session = d
            .class_play
            .companions
            .augment_familiar_sessions
            .get(casting)
            .ok_rule("Unknown Augment Familiar session")?;
        bond::reject_rule(
            session.caster != "self" || session.tail_until.is_some(),
            "Choose a self-controlled concentration session that has not ended",
        )?;
        let at = session
            .injuries
            .iter()
            .filter(|injury| injury.passed.is_none())
            .map(|injury| injury.seconds)
            .min()
            .unwrap_or(d.class_play.scene.encounter.seconds);
        let mut state = d.class_play.clone();
        tail(&mut state, casting, at);
        bond::finish_checked(state, true, vec![
            "Augment Familiar concentration stopped; its original caster-level duration tail remains. No slot or action is refunded.".into(),
        ])
    }
}
