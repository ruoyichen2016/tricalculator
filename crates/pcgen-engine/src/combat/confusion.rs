//! Confusion source tracking, targeting and action legality gates, retaliation
//! ledgers, and encounter familiar grouping.

use crate::{class_play::PlayResult, CharacterDraft, Engine, EngineError, EngineResult};
use pcgen_core::{class_play::*, combat::*};
use std::collections::BTreeSet;

pub(crate) fn active_confusion_sources(d: &CharacterDraft, state: &ClassPlay) -> BTreeSet<String> {
    if crate::mantle_confusion::protected_in_state(d, state, "self")
        || d.encounter_ledger.is_condition_suppressed(
            &pcgen_core::mechanisms::ActorId::new("self"),
            &pcgen_core::mechanisms::ConditionId::new("confused"),
        )
    {
        return BTreeSet::new();
    }
    state
        .combat
        .combat_state
        .effects
        .iter()
        .filter(|(_, effect)| {
            effect.target == "self"
                && effect.expires > state.scene.encounter.seconds
                && crate::animal_companion::shared_delivery_active(state, &effect.casting)
                && matches!(effect.condition, SpellCondition::Confused)
        })
        .map(|(key, _)| key.clone())
        .collect()
}

pub(crate) fn confusion_behavior_current(d: &CharacterDraft) -> bool {
    let active = active_confusion_sources(d, &d.class_play);
    !active.is_empty()
        && d.class_play
            .combat
            .tactics
            .confusion_turn_sources
            .iter()
            .any(|source| active.contains(source))
}

pub(crate) fn note_confusion_attack(
    d: &CharacterDraft,
    state: &mut ClassPlay,
    attacker: &str,
    target: &str,
) {
    crate::divine_mind::consume_force_attack(state, attacker);
    if attacker != target
        && state.scene.actors.contains_key(attacker)
        && state.scene.actors.contains_key(target)
    {
        let target_was_ally = target == "self"
            || state
                .scene
                .actors
                .get(target)
                .is_some_and(|actor| actor.allied);
        state
            .psionics
            .justice_attacks
            .push(pcgen_core::magic::JusticeAttackRecord {
                attacker: attacker.into(),
                target: target.into(),
                seconds: state.scene.encounter.seconds,
                target_was_ally,
            });
    }
    if crate::mantle_confusion::protected_in_state(d, state, "self") {
        return;
    }
    if attacker == "self" && target != attacker {
        let sources = active_confusion_sources(d, state);
        if !sources.is_empty() {
            state.combat.tactics.confusion_last_attack = Some((target.into(), sources));
        }
    }
    if target != "self" || attacker == target {
        return;
    }
    let effects = active_confusion_sources(d, state);
    if !effects.is_empty() {
        state
            .combat
            .tactics
            .confusion_retaliation_pending
            .entry(attacker.into())
            .or_default()
            .extend(effects);
    }
}

fn confusion_devoted_to(d: &CharacterDraft, target: &str) -> bool {
    let active = active_confusion_sources(d, &d.class_play);
    d.class_play
        .combat
        .tactics
        .confusion_retaliation_pending
        .get(target)
        .is_some_and(|sources| sources.iter().any(|source| active.contains(source)))
        || d.class_play
            .combat
            .tactics
            .confusion_last_attack
            .as_ref()
            .is_some_and(|(last, sources)| {
                last == target && sources.iter().any(|source| active.contains(source))
            })
        || confusion_behavior_current(d)
            && d.class_play
                .combat
                .tactics
                .confusion_retaliation_targets
                .contains(target)
}

pub(crate) fn require_confused_opportunity(d: &CharacterDraft, target: &str) -> EngineResult<()> {
    if !crate::mantle_confusion::confused(d, "self") {
        return crate::monk_actions::require_action_available(d);
    }
    if !confusion_devoted_to(d, target) {
        return Err(EngineError::rule_failure(
            "Confusion permits opportunity attacks only against an already devoted target",
        ));
    }
    // Only this attack eligibility context omits confusion; all other action
    // restrictions remain and the authoritative character keeps the condition.
    let mut context = d.clone();
    context
        .class_play
        .combat
        .combat_state
        .effects
        .retain(|_, effect| {
            !(effect.target == "self" && matches!(effect.condition, SpellCondition::Confused))
        });
    context
        .class_play
        .scene
        .encounter
        .conditions
        .retain(|effect| !(effect.target == "self" && effect.name == "confused"));
    crate::monk_actions::require_action_available(&context)
}

pub(crate) fn require_confusion_spell_allowed(d: &CharacterDraft) -> EngineResult<()> {
    if !crate::mantle_confusion::confused(d, "self") {
        return Ok(());
    }
    if d.class_play
        .combat
        .tactics
        .confusion_turn
        .is_some_and(|(_, behavior)| behavior == ConfusionBehavior::AttackCaster)
    {
        return Err(EngineError::rule_failure("Confusion's Attack Caster result requires melee/ranged weapons or closing with the caster, not spellcasting or spell-like activation"));
    }
    if d.class_play
        .combat
        .tactics
        .confusion_turn
        .is_some_and(|(_, behavior)| behavior == ConfusionBehavior::FleeCaster)
    {
        return Err(EngineError::rule_failure("Confusion's Flee Caster result requires escape at top possible speed rather than spellcasting or spell-like activation"));
    }
    Ok(())
}

/// A discretionary nonattack task cannot replace a confused attack or flight.
pub(crate) fn require_confusion_nonattack_action(d: &CharacterDraft) -> EngineResult<()> {
    if !crate::mantle_confusion::confused(d, "self") {
        return Ok(());
    }
    crate::monk_actions::require_action_available(d)?;
    if d.class_play
        .combat
        .tactics
        .confusion_turn
        .is_some_and(|(_, behavior)| behavior == ConfusionBehavior::ActNormally)
    {
        Ok(())
    } else {
        Err(EngineError::rule_failure(
            "The current confusion behavior does not permit a discretionary nonattack action",
        ))
    }
}

/// A spell attack still obeys nearest-creature/retaliation targeting. The
/// Attack Caster result specifically requires weapons, so reject it first.
pub(crate) fn require_confused_spell_target(d: &CharacterDraft, target: &str) -> EngineResult<()> {
    require_confusion_spell_allowed(d)?;
    require_confused_weapon_target(d, target)
}

pub(crate) fn confusion_caster(d: &CharacterDraft) -> EngineResult<String> {
    if !crate::mantle_confusion::confused(d, "self") {
        return Err(EngineError::rule_failure(
            "No effective confusion source is controlling this actor",
        ));
    }
    let sources = d
        .class_play
        .combat
        .combat_state
        .effects
        .values()
        .filter(|effect| {
            effect.target == "self"
                && effect.expires > d.class_play.scene.encounter.seconds
                && matches!(effect.condition, SpellCondition::Confused)
        })
        .map(|effect| {
            d.class_play
                .scene
                .cast_effects
                .get(&effect.casting)
                .map(|event| event.caster_actor.clone().unwrap_or_else(|| "self".into()))
                .ok_or_else(|| {
                    EngineError::missing_evidence(
                        "An active confusion effect has no attributable casting event",
                    )
                })
        })
        .collect::<EngineResult<BTreeSet<_>>>()?;
    if sources.len() != 1 {
        return Err(EngineError::needs_ruling("Confusion requires one identified caster; missing or ambiguous sources need explicit resolution"));
    }
    sources
        .into_iter()
        .next()
        .ok_or_else(|| EngineError::missing_evidence("Confusion caster unavailable"))
}

fn require_nearest_confusion_target(d: &CharacterDraft, target: &str) -> EngineResult<()> {
    let origin = d
        .class_play
        .scene
        .actors
        .get("self")
        .ok_or_else(|| EngineError::missing_evidence("Register self"))?;
    let victim = d
        .class_play
        .scene
        .actors
        .get(target)
        .ok_or_else(|| EngineError::missing_evidence("Register target"))?;
    if victim.dead
        || victim.body == TargetBody::Object
        || target == "self"
        || d.class_play
            .combat
            .tactics
            .encounter_familiars
            .get(target)
            .is_some_and(|(master, _)| master == "self")
    {
        return Err(EngineError::rule_failure(
            "Confusion requires the nearest other creature; self includes its familiar",
        ));
    }
    let plane = crate::monk_actions::actor_plane(&d.class_play, "self");
    if crate::monk_actions::actor_plane(&d.class_play, target) != plane {
        return Err(EngineError::rule_failure(
            "Confusion attack target must be on the same plane",
        ));
    }
    let nearest = d
        .class_play
        .scene
        .actors
        .iter()
        .filter(|(id, actor)| {
            id.as_str() != "self"
                && !d
                    .class_play
                    .combat
                    .tactics
                    .encounter_familiars
                    .get(*id)
                    .is_some_and(|(master, _)| master == "self")
                && !actor.dead
                && actor.body != TargetBody::Object
                && crate::monk_actions::actor_plane(&d.class_play, id) == plane
        })
        .map(|(_, actor)| crate::targeting::distance(origin, actor))
        .min()
        .ok_or_else(|| EngineError::missing_evidence("No nearest creature registered"))?;
    if crate::targeting::distance(origin, victim) != nearest {
        return Err(EngineError::rule_failure(
            "Confusion forbids bypassing a nearer registered creature; if the required attack is impossible, babble",
        ));
    }
    Ok(())
}

pub(crate) fn require_confused_weapon_target(d: &CharacterDraft, target: &str) -> EngineResult<()> {
    if !crate::mantle_confusion::confused(d, "self") {
        return Ok(());
    }
    if !confusion_behavior_current(d) {
        return Err(EngineError::missing_evidence(
            "Record behavior for the current confusion source before attacking",
        ));
    }
    let turn = d
        .class_play
        .combat
        .tactics
        .reactive_actions
        .as_ref()
        .filter(|turn| turn.own_turn_open)
        .ok_or_else(|| EngineError::rule_failure("Open the actual confused own turn"))?;
    let behavior = d
        .class_play
        .combat
        .tactics
        .confusion_turn
        .filter(|(id, _)| *id == turn.turn)
        .map(|(_, behavior)| behavior)
        .ok_or_else(|| EngineError::missing_evidence("Record current confusion behavior"))?;
    match behavior {
        ConfusionBehavior::ActNormally => Ok(()),
        ConfusionBehavior::AttackCaster => {
            if confusion_caster(d)? != target {
                return Err(EngineError::rule_failure(
                    "Confusion requires a weapon attack against its identified caster",
                ));
            }
            Ok(())
        }
        ConfusionBehavior::AttackAttackers => {
            if !d
                .class_play
                .combat
                .tactics
                .confusion_retaliation_targets
                .contains(target)
            {
                return Err(EngineError::rule_failure("Confusion retaliation requires attacking an attacker from the preceding turn interval"));
            }
            Ok(())
        }
        ConfusionBehavior::AttackNearest => require_nearest_confusion_target(d, target),
        ConfusionBehavior::Babble | ConfusionBehavior::FleeCaster => Err(
            EngineError::rule_failure("This confusion behavior does not permit a weapon attack"),
        ),
    }
}

impl Engine {
    pub fn record_encounter_familiar(
        &self,
        d: &CharacterDraft,
        master: &str,
        familiar: &str,
        source: &str,
    ) -> EngineResult<PlayResult> {
        if master == familiar || source.trim().is_empty() || source.len() > 500 {
            return Err(EngineError::invalid_input(
                "Supply separate master/familiar actors and the relationship source",
            ));
        }
        for id in [master, familiar] {
            let actor = d.class_play.scene.actors.get(id).ok_or_else(|| {
                EngineError::missing_evidence("Register both familiar relationship actors")
            })?;
            if actor.body == TargetBody::Object {
                return Err(EngineError::rule_failure(
                    "A familiar relationship requires creatures",
                ));
            }
        }
        if d.class_play
            .combat
            .tactics
            .encounter_familiars
            .get(master)
            .is_some_and(|(owner, _)| owner == familiar)
        {
            return Err(EngineError::rule_failure(
                "A familiar relationship cannot form a cycle",
            ));
        }
        if d.class_play
            .combat
            .tactics
            .encounter_familiars
            .get(familiar)
            .is_some_and(|(owner, _)| owner != master)
        {
            return Err(EngineError::rule_failure(
                "This actor is already bound as another master's familiar",
            ));
        }
        let mut state = d.class_play.clone();
        state
            .combat
            .tactics
            .encounter_familiars
            .insert(familiar.into(), (master.into(), source.trim().into()));
        crate::feature_resolution::finish(
            state,
            true,
            vec![format!(
                "Encounter familiar {familiar} belongs to {master}; source {source}. This relationship informs confusion grouping and does not grant familiar abilities."
            )],
        )
    }
}
