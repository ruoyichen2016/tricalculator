//! Dragon 344 p.103: a paid melee ambush and actual later physical checks.
use crate::rogue_strike::precision_pipeline::{
    ambush_hit_eligible, checked_expiry, evaluate_available_checked, finish_play,
    has_dragon344_feat, registered_actor, validate_ambush_queue_budget, validate_d20,
    validate_source_text, AmbushDiceCost, OptionExt,
};
use crate::{class_play::PlayResult, CharacterDraft, Engine, EngineError, EngineResult};
use pcgen_core::{
    ambush::AmbushPrecisionPool,
    class_play::{BodyImmunity, ClassPlay, EncounterCondition},
    weaken_heart::*,
};

fn sourced(value: &str) -> bool {
    validate_source_text(value, 4000, "invalid source").is_ok()
}

pub(crate) fn active(state: &ClassPlay, target: &str) -> bool {
    state
        .martial_stealth
        .weaken_heart_effects
        .iter()
        .any(|effect| {
            effect.attack.target == target
                && !effect.saved
                && effect.started <= state.scene.encounter.seconds
                && effect.expires > state.scene.encounter.seconds
        })
}

/// Called once per actual physical skill/ability attempt, never by a preview.
/// Overlapping copies do not multiply the same event into immediate exhaustion.
pub(crate) fn trigger_attempt(
    state: &mut ClassPlay,
    target: &str,
    event: &str,
    source: &str,
) -> EngineResult<Vec<String>> {
    if !active(state, target) {
        return Ok(Vec::new());
    }
    if validate_source_text(event, 400, "invalid event").is_err()
        || !sourced(source)
        || state
            .martial_stealth
            .weaken_heart_attempts
            .iter()
            .any(|attempt| attempt.event == event)
    {
        return Err(EngineError::invalid_input(
            "Identify each actual physical check once with its source; previews and repeated submissions cannot trigger fatigue",
        ));
    }
    let actor = registered_actor(state, target, "Register the actual physical-check actor")?;
    if actor.dead || actor.unconscious {
        return Err(EngineError::rule_failure(
            "The creature must be capable of this actual check attempt",
        ));
    }
    let exhausted = crate::combat::condition(state, target, "exhausted");
    let fatigued = crate::combat::condition(state, target, "fatigued");
    let immunity = if exhausted || fatigued {
        BodyImmunity::Exhaustion
    } else {
        BodyImmunity::Fatigue
    };
    let immune = crate::combat::immune(state, target, immunity);
    let condition = if exhausted || immune {
        None
    } else {
        Some(if fatigued { "exhausted" } else { "fatigued" }.to_string())
    };
    if let Some(name) = &condition {
        state.scene.encounter.conditions.push(EncounterCondition {
            source: format!("weaken-heart:{event}"),
            target: target.into(),
            name: name.clone(),
            remaining_seconds: None,
            aura_radius_feet: None,
        });
    }
    state
        .martial_stealth
        .weaken_heart_attempts
        .push(WeakenHeartAttempt {
            event: event.into(),
            target: target.into(),
            seconds: state.scene.encounter.seconds,
            condition: condition.clone(),
            immune,
            source: source.into(),
        });
    Ok(vec![format!(
        "Weaken the Heart physical attempt {event}: {target}, applied {condition:?}, immunity {immune}, already exhausted {exhausted}. Fatigue/exhaustion has its ordinary recovery lifecycle; the susceptibility deadline does not cure it. Source: {source}"
    )])
}

#[derive(Debug, Clone, Copy)]
pub struct WeakenHeartAttackRequest<'a> {
    pub target: &'a str,
    pub precision: AmbushPrecisionPool,
    pub fortitude_die: u32,
    pub dc_class: &'a str,
    pub dc_class_source: &'a str,
    pub source: &'a str,
    pub before_roll: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct PhysicalCheckRequest<'a> {
    pub event: &'a str,
    pub target: &'a str,
    pub skill: Option<&'a str>,
    pub ability: Option<&'a str>,
    pub die: u32,
    pub difficulty: u32,
    pub source: &'a str,
    pub actual_context: bool,
}

impl Engine {
    pub fn weaken_heart_available(&self, d: &CharacterDraft) -> bool {
        let snapshot = self.evaluate(d);
        snapshot.is_available()
            && snapshot.base_attack_bonus >= 4
            && crate::ambush::native_precision_dice(d) >= 3
            && has_dragon344_feat(self, d, "weaken_the_heart_(dragon_344)")
    }

    pub fn queue_weaken_heart_attack(
        &self,
        d: &CharacterDraft,
        req: WeakenHeartAttackRequest<'_>,
    ) -> EngineResult<PlayResult> {
        let WeakenHeartAttackRequest {
            target,
            precision,
            fortitude_die,
            dc_class,
            dc_class_source,
            source,
            before_roll,
        } = req;
        if !self.weaken_heart_available(d)
            || !before_roll
            || !sourced(source)
            || !sourced(dc_class_source)
            || validate_d20(fortitude_die, "invalid d20").is_err()
            || d.level_in_class(dc_class) == 0
            || target == "self"
            || !d.class_play.scene.actors.contains_key(target)
            || d.class_play.martial_stealth.weaken_heart_attack.is_some()
        {
            return Err(EngineError::rule_failure(
                "Require the original Weaken the Heart feat, a current target, unused pre-roll declaration, Fortitude d20 and explicitly sourced actual DC class",
            ));
        }
        validate_ambush_queue_budget(
            self,
            d,
            target,
            precision,
            AmbushDiceCost::standard_ambush(2)?,
            "Pay two distinct qualified dice and retain one after all declared costs in the same precision pool",
        )?;
        let mut state = d.class_play.clone();
        state.martial_stealth.weaken_heart_attack = Some(WeakenHeartAttack {
            target: target.into(),
            precision,
            fortitude_die,
            dc_class: dc_class.into(),
            dc_class_source: dc_class_source.into(),
            declared: state.scene.encounter.seconds,
            source: source.into(),
        });
        finish_play(
            state,
            true,
            vec![
                "Weaken the Heart declared before the next melee attempt. The attack consumes the declaration even on a miss; no immediate fatigue is granted."
                    .into(),
            ],
        )
    }

    pub fn clear_weaken_heart_attack(&self, d: &CharacterDraft) -> EngineResult<PlayResult> {
        let mut state = d.class_play.clone();
        state.martial_stealth.weaken_heart_attack = None;
        finish_play(
            state,
            true,
            vec!["Unused Weaken the Heart declaration cleared; existing effects remain.".into()],
        )
    }

    pub(crate) fn resolve_weaken_heart(
        &self,
        d: &CharacterDraft,
        state: &mut ClassPlay,
        attack: &WeakenHeartAttack,
        ctx: crate::ambush::AmbushPrecisionContext<'_>,
        facts: &mut Vec<String>,
    ) -> EngineResult<i64> {
        if !ambush_hit_eligible(&attack.target, state, ctx) {
            return Ok(0);
        }
        let target = ctx.target;
        let level = d.level_in_class(&attack.dc_class);
        if !self.weaken_heart_available(d)
            || level == 0
            || attack.declared > state.scene.encounter.seconds
        {
            return Err(EngineError::rule_failure(
                "Weaken the Heart requires current prerequisites and two remaining qualified dice plus one retained die",
            ));
        }
        let payment = AmbushDiceCost::standard_ambush(2)?.pay_from_remaining(
            ctx.remaining_dice,
            "Weaken the Heart requires current prerequisites and two remaining qualified dice plus one retained die",
        )?;
        let mut context = d.clone();
        context.class_play = state.clone();
        let snapshot = evaluate_available_checked(self, &context)?;
        let intelligence = (*snapshot
            .stats
            .get("INT")
            .or_missing("Intelligence unavailable")?
            - 10)
            .div_euclid(2);
        let dc = 10 + i64::from(level / 2) + i64::from(intelligence);
        let bonus =
            self.effective_save_bonus(&context, target, pcgen_core::magic::SaveKind::Fortitude)?;
        let saved =
            crate::combat::immune(state, target, BodyImmunity::FortitudeUnlessObjectOrHarmless)
                || crate::feature_resolution::saving_throw_succeeds(
                    &context,
                    target,
                    attack.fortitude_die,
                    bonus,
                    dc,
                );
        let expires = checked_expiry(
            state.scene.encounter.seconds,
            600,
            "Weaken the Heart time overflow",
        )?;
        let forgone = [payment.forgone_dice[0], payment.forgone_dice[1]];
        state
            .martial_stealth
            .weaken_heart_effects
            .push(WeakenHeartEffect {
                attack: attack.clone(),
                forgone_dice: forgone,
                started: state.scene.encounter.seconds,
                expires,
                class_level: level,
                intelligence_modifier: intelligence,
                save_bonus: bonus,
                dc,
                saved,
            });
        facts.push(format!(
            "Weaken the Heart paid two {:?} dice; Fortitude {}+{bonus} vs {dc}, saved or immune {saved}. Failed-save susceptibility lasts until {expires}; physical check attempts trigger fatigue later. DC class {} {level}, ruling: {}.",
            attack.precision, attack.fortitude_die, attack.dc_class, attack.dc_class_source
        ));
        Ok(payment.forgone_damage)
    }

    /// Resolve a real self physical check with its task/action context already
    /// established. The check itself grants no movement or free task action.
    pub fn resolve_weaken_heart_physical_check(
        &self,
        d: &CharacterDraft,
        req: PhysicalCheckRequest<'_>,
    ) -> EngineResult<PlayResult> {
        self.resolve_physical_check_with_fate(d, req, None)
    }

    pub fn resolve_physical_check_with_fate(
        &self,
        d: &CharacterDraft,
        req: PhysicalCheckRequest<'_>,
        fate_class: Option<&str>,
    ) -> EngineResult<PlayResult> {
        let PhysicalCheckRequest {
            event,
            target,
            skill,
            ability,
            die,
            difficulty,
            source,
            actual_context,
        } = req;
        if !actual_context
            || !sourced(source)
            || validate_source_text(event, 200, "invalid event").is_err()
            || validate_d20(die, "invalid d20").is_err()
            || difficulty > 10000
            || d.class_play
                .martial_stealth
                .weaken_heart_checks
                .iter()
                .any(|check| check.event == event)
        {
            return Err(EngineError::invalid_input(
                "Identify an actual physical check with its resolved task/action circumstances and one d20; repeated results cannot be rerolled",
            ));
        }
        let (name, key) = match (skill, ability) {
            (Some(skill), None) => {
                let definition = self
                    .pack()
                    .skills
                    .values()
                    .find(|entry| {
                        entry.name.eq_ignore_ascii_case(skill)
                            || entry.id.eq_ignore_ascii_case(skill)
                    })
                    .or_input("Unknown native skill")?;
                (
                    definition.name.clone(),
                    definition
                        .key_stat
                        .clone()
                        .or_missing("Skill has no native ability")?,
                )
            }
            (None, Some(ability)) => (ability.to_ascii_uppercase(), ability.to_ascii_uppercase()),
            _ => {
                return Err(EngineError::invalid_input(
                    "Choose exactly one physical skill or ability check",
                ))
            }
        };
        if !["STR", "DEX", "CON"].contains(&key.as_str()) {
            return Err(EngineError::rule_failure(
                "This workflow requires a Strength-, Dexterity- or Constitution-based check; attacks and saves are not ability checks",
            ));
        }
        if target != "self" && skill.is_some() {
            return Err(EngineError::rule_failure(
                "External skill modifiers require their own source-aware consumer; this generic external path supports physical ability checks only",
            ));
        }
        if d.class_play
            .scene
            .actors
            .get(target)
            .is_none_or(|actor| actor.dead || actor.unconscious)
        {
            return Err(EngineError::rule_failure(
                "Register a capable actual check participant",
            ));
        }
        if target == "self" {
            crate::monk_actions::require_action_available(d)?;
        }
        let mut state = d.class_play.clone();
        let mut ledger = d.encounter_ledger.clone();
        let fate = if let Some(class) = fate_class {
            if name.eq_ignore_ascii_case("Concentration")
                && ledger.fate_mantle_concentration().is_some()
            {
                return Err(EngineError::rule_failure(
                    "Choose either the queued Fate Concentration declaration or this direct Fate option, not both",
                ));
            }
            if target != "self" {
                return Err(EngineError::rule_failure(
                    "This Fate granted-ability workflow resolves the actual mantle owner's check only",
                ));
            }
            if name.eq_ignore_ascii_case("Concentration") && ledger.repose_declaration().is_some() {
                return Err(EngineError::rule_failure(
                    "Clear the unused Repose declaration before choosing Fate for this Concentration check; the same actual focus cannot pay both abilities",
                ));
            }
            crate::fate_granted::consume(d, &mut state, class, event, die, source)?
        } else {
            0
        };
        let mut fate_facts = Vec::new();
        let queued_fate = if target == "self" && name.eq_ignore_ascii_case("Concentration") {
            crate::fate_granted::consume_concentration(
                d,
                &mut state,
                &mut ledger,
                event,
                die,
                &mut fate_facts,
            )?
        } else {
            0
        };
        let mut facts = trigger_attempt(&mut state, target, event, source)?;
        facts.extend(fate_facts);
        let mut context = d.clone();
        context.class_play = state.clone();
        let total = if skill.is_some() {
            self.skill_check_total(&context, &name, Some(die), true)?
        } else {
            let score = if target == "self" {
                let snapshot = evaluate_available_checked(self, &context)?;
                *snapshot
                    .stats
                    .get(&key)
                    .or_missing("Ability score unavailable")?
            } else {
                crate::necromancy::score_for_character(&context, target, &key)?
            };
            if score <= 0 {
                return Err(EngineError::rule_failure(
                    "A missing or zero ability cannot make this check",
                ));
            }
            i64::from(die) + i64::from((score - 10).div_euclid(2))
                - i64::from(crate::combat::ability_check_condition_penalty(
                    &state, target,
                ))
                - i64::from(crate::necromancy::negative_levels(&state, target))
        };
        let total = total
            .checked_add(i64::from(fate))
            .and_then(|value| value.checked_add(i64::from(queued_fate)))
            .or_overflow("Fate check total overflow")?;
        if fate > 0 {
            facts.push(format!(
                "Fate granted ability: actual focus and today's one use spent for +{fate} from the explicitly selected granting class. Modifiers were derived after focus expenditure; this is not the psychic aura's insight bonus."
            ));
        }
        let passed = total >= i64::from(difficulty);
        state
            .martial_stealth
            .weaken_heart_checks
            .push(WeakenHeartCheck {
                event: event.into(),
                target: target.into(),
                check: name.clone(),
                ability: key,
                die,
                total,
                difficulty,
                passed,
                seconds: state.scene.encounter.seconds,
                source: source.into(),
            });
        facts.push(format!(
            "Actual {name} check {event}: {total} vs {difficulty}, passed {passed}. Task eligibility, action payment and consequences remain in the sourced task context; this transaction grants no movement or free action."
        ));
        crate::feature_resolution::finish_ledger(state, ledger, passed, facts)
    }
}
