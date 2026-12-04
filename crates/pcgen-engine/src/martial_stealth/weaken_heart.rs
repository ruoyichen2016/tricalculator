//! Dragon 344 p.103: a paid melee ambush and actual later physical checks.
use crate::{class_play::PlayResult, CharacterDraft, Engine};
use pcgen_core::{
    ambush::AmbushPrecisionPool,
    class_play::{BodyImmunity, ClassPlay, EncounterCondition},
    weaken_heart::*,
};
fn sourced(value: &str) -> bool {
    !value.trim().is_empty() && value.len() <= 4000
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
) -> Result<Vec<String>, String> {
    if !active(state, target) {
        return Ok(Vec::new());
    }
    if event.trim().is_empty()
        || event.len() > 400
        || !sourced(source)
        || state
            .martial_stealth
            .weaken_heart_attempts
            .iter()
            .any(|attempt| attempt.event == event)
    {
        return Err("Identify each actual physical check once with its source; previews and repeated submissions cannot trigger fatigue".into());
    }
    let actor = state
        .scene
        .actors
        .get(target)
        .ok_or("Register the actual physical-check actor")?;
    if actor.dead || actor.unconscious {
        return Err("The creature must be capable of this actual check attempt".into());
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
    Ok(vec![format!("Weaken the Heart physical attempt {event}: {target}, applied {condition:?}, immunity {immune}, already exhausted {exhausted}. Fatigue/exhaustion has its ordinary recovery lifecycle; the susceptibility deadline does not cure it. Source: {source}")])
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
            && self.pack().entities.iter().any(|entity| {
                entity.category == pcgen_core::EntityCategory::Feat
                    && entity.id.source == "dragon344_spellthief"
                    && entity.id.key == "weaken_the_heart_(dragon_344)"
                    && crate::effects::ability_matches_draft(self.pack(), d, entity)
            })
    }
    pub fn queue_weaken_heart_attack(
        &self,
        d: &CharacterDraft,
        req: WeakenHeartAttackRequest<'_>,
    ) -> Result<PlayResult, String> {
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
            || !(1..=20).contains(&fortitude_die)
            || d.level_in_class(dc_class) == 0
            || target == "self"
            || !d.class_play.scene.actors.contains_key(target)
            || d.class_play.martial_stealth.weaken_heart_attack.is_some()
        {
            return Err("Require the original Weaken the Heart feat, a current target, unused pre-roll declaration, Fortitude d20 and explicitly sourced actual DC class".into());
        }
        let (count, damage) = match precision {
            AmbushPrecisionPool::SneakAttack => {
                let attack = d
                    .class_play
                    .combat
                    .tactics
                    .rogue_sneak_attack
                    .as_ref()
                    .filter(|a| a.target == target)
                    .ok_or("Queue this target's Sneak Attack first")?;
                (
                    attack.dice.len(),
                    crate::rogue_strike::sneak_damage(d, attack)?,
                )
            }
            AmbushPrecisionPool::SuddenStrike => {
                let attack = d
                    .class_play
                    .combat
                    .tactics
                    .sudden_strike
                    .as_ref()
                    .filter(|a| a.target == target)
                    .ok_or("Queue this target's Sudden Strike first")?;
                (
                    attack.dice.len(),
                    crate::ninja::sudden_strike_damage(d, attack)?,
                )
            }
            AmbushPrecisionPool::Skirmish => {
                let attack = d
                    .class_play
                    .combat
                    .tactics
                    .skirmish_strike
                    .as_ref()
                    .filter(|a| a.target == target)
                    .ok_or("Queue this target's Skirmish first")?;
                let snapshot = self.evaluate(d);
                (
                    attack.dice.len(),
                    crate::scout::skirmish_damage(d, &snapshot.equipment, attack)?,
                )
            }
        };
        if damage <= 0
            || count
                < 3 + crate::sensory_ambush::pending_precision_cost(
                    &d.class_play,
                    target,
                    precision,
                )
        {
            return Err("Pay two distinct qualified dice and retain one after all declared costs in the same precision pool".into());
        }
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
        crate::feature_resolution::finish(state,true,vec!["Weaken the Heart declared before the next melee attempt. The attack consumes the declaration even on a miss; no immediate fatigue is granted.".into()])
    }
    pub fn clear_weaken_heart_attack(&self, d: &CharacterDraft) -> Result<PlayResult, String> {
        let mut state = d.class_play.clone();
        state.martial_stealth.weaken_heart_attack = None;
        crate::feature_resolution::finish(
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
    ) -> Result<i64, String> {
        let crate::ambush::AmbushPrecisionContext {
            target,
            remaining_dice: dice,
            qualified_damage,
        } = ctx;
        if attack.target != target
            || qualified_damage <= 0
            || crate::combat::precision_damage_immune(state, target)
        {
            return Ok(0);
        }
        let level = d.level_in_class(&attack.dc_class);
        if !self.weaken_heart_available(d)
            || level == 0
            || attack.declared > state.scene.encounter.seconds
            || dice.len() < 3
            || dice.iter().any(|n| !(1..=6).contains(n))
        {
            return Err("Weaken the Heart requires current prerequisites and two remaining qualified dice plus one retained die".into());
        }
        let mut context = d.clone();
        context.class_play = state.clone();
        let snapshot = self.evaluate(&context);
        if !snapshot.is_available() {
            return Err(snapshot.diagnostics.join("; "));
        }
        let intelligence = (*snapshot
            .stats
            .get("INT")
            .ok_or("Intelligence unavailable")?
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
        let expires = state
            .scene
            .encounter
            .seconds
            .checked_add(600)
            .ok_or("Weaken the Heart time overflow")?;
        state
            .martial_stealth
            .weaken_heart_effects
            .push(WeakenHeartEffect {
                attack: attack.clone(),
                forgone_dice: [dice[0], dice[1]],
                started: state.scene.encounter.seconds,
                expires,
                class_level: level,
                intelligence_modifier: intelligence,
                save_bonus: bonus,
                dc,
                saved,
            });
        facts.push(format!("Weaken the Heart paid two {:?} dice; Fortitude {}+{bonus} vs {dc}, saved or immune {saved}. Failed-save susceptibility lasts until {expires}; physical check attempts trigger fatigue later. DC class {} {level}, ruling: {}.",attack.precision,attack.fortitude_die,attack.dc_class,attack.dc_class_source));
        Ok(i64::from(dice[0]) + i64::from(dice[1]))
    }
    /// Resolve a real self physical check with its task/action context already
    /// established. The check itself grants no movement or free task action.
    pub fn resolve_weaken_heart_physical_check(
        &self,
        d: &CharacterDraft,
        req: PhysicalCheckRequest<'_>,
    ) -> Result<PlayResult, String> {
        self.resolve_physical_check_with_fate(d, req, None)
    }
    pub fn resolve_physical_check_with_fate(
        &self,
        d: &CharacterDraft,
        req: PhysicalCheckRequest<'_>,
        fate_class: Option<&str>,
    ) -> Result<PlayResult, String> {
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
            || event.trim().is_empty()
            || event.len() > 200
            || !(1..=20).contains(&die)
            || difficulty > 10000
            || d.class_play
                .martial_stealth
                .weaken_heart_checks
                .iter()
                .any(|check| check.event == event)
        {
            return Err("Identify an actual physical check with its resolved task/action circumstances and one d20; repeated results cannot be rerolled".into());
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
                    .ok_or("Unknown native skill")?;
                (
                    definition.name.clone(),
                    definition
                        .key_stat
                        .clone()
                        .ok_or("Skill has no native ability")?,
                )
            }
            (None, Some(ability)) => (ability.to_ascii_uppercase(), ability.to_ascii_uppercase()),
            _ => return Err("Choose exactly one physical skill or ability check".into()),
        };
        if !["STR", "DEX", "CON"].contains(&key.as_str()) {
            return Err("This workflow requires a Strength-, Dexterity- or Constitution-based check; attacks and saves are not ability checks".into());
        }
        if target != "self" && skill.is_some() {
            return Err("External skill modifiers require their own source-aware consumer; this generic external path supports physical ability checks only".into());
        }
        if d.class_play
            .scene
            .actors
            .get(target)
            .is_none_or(|actor| actor.dead || actor.unconscious)
        {
            return Err("Register a capable actual check participant".into());
        }
        if target == "self" {
            crate::monk_actions::require_action_available(d)?;
        }
        let mut state = d.class_play.clone();
        let fate = if let Some(class) = fate_class {
            if name.eq_ignore_ascii_case("Concentration")
                && state.psionics.fate_mantle_concentration.is_some()
            {
                return Err("Choose either the queued Fate Concentration declaration or this direct Fate option, not both".into());
            }
            if target != "self" {
                return Err("This Fate granted-ability workflow resolves the actual mantle owner's check only".into());
            }
            if name.eq_ignore_ascii_case("Concentration")
                && state.psionics.repose_declaration.is_some()
            {
                return Err("Clear the unused Repose declaration before choosing Fate for this Concentration check; the same actual focus cannot pay both abilities".into());
            }
            crate::fate_granted::consume(d, &mut state, class, event, die, source)?
        } else {
            0
        };
        let mut fate_facts = Vec::new();
        let queued_fate = if target == "self" && name.eq_ignore_ascii_case("Concentration") {
            crate::fate_granted::consume_concentration(d, &mut state, event, die, &mut fate_facts)?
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
                let snapshot = self.evaluate(&context);
                if !snapshot.is_available() {
                    return Err(snapshot.diagnostics.join("; "));
                }
                *snapshot
                    .stats
                    .get(&key)
                    .ok_or("Ability score unavailable")?
            } else {
                crate::necromancy::score_for_character(&context, target, &key)?
            };
            if score <= 0 {
                return Err("A missing or zero ability cannot make this check".into());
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
            .ok_or("Fate check total overflow")?;
        if fate > 0 {
            facts.push(format!("Fate granted ability: actual focus and today's one use spent for +{fate} from the explicitly selected granting class. Modifiers were derived after focus expenditure; this is not the psychic aura's insight bonus."));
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
        facts.push(format!("Actual {name} check {event}: {total} vs {difficulty}, passed {passed}. Task eligibility, action payment and consequences remain in the sourced task context; this transaction grants no movement or free action."));
        crate::feature_resolution::finish(state, passed, facts)
    }
}
