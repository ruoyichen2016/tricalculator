//! Combat immunities, condition queries, attention gates, condition AC/attack
//! modifiers, modified ability scores, and standing up from prone.

use crate::{class_play::PlayResult, CharacterDraft, Engine};
use pcgen_core::{class_play::*, combat::*};

pub(crate) fn immune(s: &ClassPlay, target: &str, kind: BodyImmunity) -> bool {
    if kind == BodyImmunity::CriticalHits && target == "self" && crate::spirit_form::active(s) {
        return true;
    }
    s.scene.actors.get(target).is_some_and(|a| {
        a.body.immunities().contains(&kind)
            || a.body == TargetBody::Construct
            || matches!(kind, BodyImmunity::CriticalHits)
                && (["elemental", "ooze", "plant", "undead"]
                    .iter()
                    .any(|creature_type| a.creature_type.eq_ignore_ascii_case(creature_type))
                    || a.creature_type.eq_ignore_ascii_case("construct")
                        && a.body != TargetBody::LivingConstruct)
    }) || s
        .combat
        .combat_state
        .immunities
        .get(target)
        .is_some_and(|a| a.contains(&kind))
}

/// Precision damage treats an active Ghost Strike target as corporeal, but
/// retains independent body/type/registered critical-hit immunity.
pub(crate) fn precision_damage_immune(state: &ClassPlay, target: &str) -> bool {
    state
        .scene
        .actors
        .get(target)
        .is_none_or(|actor| !actor.living())
        || immune(state, target, BodyImmunity::CriticalHits)
        || immune(state, target, BodyImmunity::PrecisionDamage)
        || !crate::ninja_ghost::strike_active(state)
            && crate::spirit_form::incorporeal(state, target)
}

pub(crate) fn deafened(s: &ClassPlay, target: &str) -> bool {
    condition(s, target, "deaf") || condition(s, target, "deafened")
}

pub(crate) fn condition(s: &ClassPlay, target: &str, name: &str) -> bool {
    if crate::sensory_ambush::condition(s, target, name) {
        return true;
    }
    if matches!(name, "grappling" | "grappled" | "pinned")
        && crate::spirit_form::incorporeal(s, target)
    {
        return false;
    }
    if matches!(name, "shaken" | "frightened" | "panicked") {
        return crate::fear::effective_severity(s, target)
            == match name {
                "shaken" => 1,
                "frightened" => 2,
                _ => 3,
            };
    }
    if matches!(name, "unconscious" | "helpless" | "staggered")
        && s.scene.nonlethal_wounds.get(target).is_some_and(|wounds| {
            wounds.amount > 0
                && s.scene.health.get(target).is_some_and(|hp| {
                    if name == "staggered" {
                        i64::from(wounds.amount) == hp.current
                    } else {
                        i64::from(wounds.amount) > hp.current
                    }
                })
        })
    {
        return true;
    }
    if target == "self" && name == "invisible" && crate::ninja_ghost::invisible(s) {
        return true;
    }
    if name == "dazed"
        && s.combat
            .tactics
            .dazed_until
            .get(target)
            .is_some_and(|until| *until > s.scene.encounter.seconds)
    {
        return true;
    }
    if name == "dazed" && crate::class_actions::devoted_dazed(s, target) {
        return true;
    }
    if name == "stunned"
        && s.combat
            .tactics
            .stunned_until
            .get(target)
            .is_some_and(|until| *until > s.scene.encounter.seconds)
    {
        return true;
    }
    if name == "stunned" && crate::monk_actions::stunning_fist_stunned(s, target) {
        return true;
    }
    if name == "fascinated"
        && s.bard.fascinate.as_ref().is_some_and(|p| {
            p.concentration_until > s.scene.encounter.seconds
                && p.maximum_until > s.scene.encounter.seconds
                && p.targets.iter().any(|id| id == target)
        })
        && crate::bard::fascinate_participants_eligible(s, target)
    {
        return true;
    }

    s.scene
        .encounter
        .conditions
        .iter()
        .any(|c| c.target == target && c.name == name)
        || s.combat.combat_state.effects.values().any(|e| {
            e.target == target
                && e.expires > s.scene.encounter.seconds
                && crate::animal_companion::shared_delivery_active(s, &e.casting)
                && matches!(
                    (&e.condition, name),
                    (SpellCondition::Nauseated, "nauseated")
                        | (SpellCondition::Confused, "confused")
                        | (SpellCondition::Blinded, "blind" | "blinded")
                        | (SpellCondition::Fatigued, "fatigued")
                        | (SpellCondition::Paralyzed, "paralyzed")
                        | (SpellCondition::Panicked, "panicked")
                        | (SpellCondition::Sickened, "sickened")
                        | (SpellCondition::Shaken, "shaken")
                )
        })
        || target == "self" && name == "fatigued" && s.scene.encounter.fatigued
}

pub(crate) fn blinded(state: &ClassPlay, target: &str) -> bool {
    condition(state, target, "blind") || condition(state, target, "blinded")
}

pub(crate) fn require_attention(d: &CharacterDraft) -> Result<(), String> {
    if condition(&d.class_play, "self", "nauseated") {
        return Err("Nauseated creatures cannot attack, cast, concentrate or perform actions requiring attention; only one move action is permitted".into());
    }
    Ok(())
}

/// Only callers whose actual task requires patience or concentration use this
/// stricter gate. Rage does not prohibit every ordinary action or ability check.
pub(crate) fn require_patient_attention(d: &CharacterDraft) -> Result<(), String> {
    require_attention(d)?;
    if d.class_play.scene.encounter.rage.is_some() {
        return Err("Rage prevents this activity requiring patience or concentration".into());
    }
    Ok(())
}

pub(crate) fn prone_melee_penalty(state: &ClassPlay, target: &str) -> i32 {
    if condition(state, target, "prone") {
        4
    } else {
        0
    }
}

pub(crate) fn prone_ac_delta(state: &ClassPlay, target: &str, melee: bool) -> i32 {
    if condition(state, target, "prone") {
        if melee {
            -4
        } else {
            4
        }
    } else {
        0
    }
}

pub(crate) fn attack_condition_penalty(state: &ClassPlay, target: &str) -> i32 {
    (if condition(state, target, "sickened") {
        2
    } else {
        0
    }) + i32::from(condition(state, target, "dazzled"))
        + if ["shaken", "frightened", "panicked"]
            .iter()
            .any(|name| condition(state, target, name))
        {
            2
        } else {
            0
        }
        + crate::spellthief::cursed_blow_penalty(state, target)
        + crate::hexblade::curse_penalty(state, target)
        + crate::painful_strike::penalty(state, target)
        + if target == "self" {
            state
                .combat
                .tactics
                .reactive_actions
                .as_ref()
                .and_then(|ledger| {
                    state
                        .martial_stealth
                        .throws_rounds
                        .iter()
                        .rev()
                        .find(|round| round.turn == ledger.turn)
                })
                .map_or(0, |round| round.penalty)
        } else {
            0
        }
}

pub(crate) fn ability_check_condition_penalty(state: &ClassPlay, target: &str) -> i32 {
    (if condition(state, target, "sickened") {
        2
    } else {
        0
    }) + if ["shaken", "frightened", "panicked"]
        .iter()
        .any(|name| condition(state, target, name))
    {
        2
    } else {
        0
    } + crate::hexblade::curse_penalty(state, target)
        + crate::painful_strike::penalty(state, target)
}

/// Apply to AC after ability-score deltas. Stun retains negative Dexterity
/// modifiers but removes a positive bonus and imposes a further -2 penalty.
pub(crate) fn stunned_ac_delta(s: &ClassPlay, target: &str) -> Result<i32, String> {
    if !condition(s, target, "stunned") {
        return Ok(0);
    }
    if helpless(s, target) {
        return Ok(-2);
    }
    let dexterity = crate::necromancy::score(s, target, "DEX")?;
    Ok(-2 - (dexterity - 10).div_euclid(2).max(0))
}

/// Blindness removes positive Dexterity once even when stun already denies it.
pub(crate) fn blinded_ac_delta(s: &ClassPlay, target: &str) -> Result<i32, String> {
    if !condition(s, target, "blind") && !condition(s, target, "blinded") {
        return Ok(0);
    }
    let dex = if condition(s, target, "stunned") || helpless(s, target) {
        0
    } else {
        (crate::necromancy::score(s, target, "DEX")? - 10)
            .div_euclid(2)
            .max(0)
    };
    Ok(-2 - dex)
}

pub(crate) fn helpless(state: &ClassPlay, target: &str) -> bool {
    state
        .scene
        .actors
        .get(target)
        .is_some_and(|actor| actor.unconscious)
        || ["helpless", "unconscious", "paralyzed"]
            .iter()
            .any(|name| condition(state, target, name))
}

/// Treat Dexterity as zero for AC without changing the actual ability score.
pub(crate) fn helpless_ac_delta(state: &ClassPlay, target: &str) -> Result<i32, String> {
    if !helpless(state, target) {
        return Ok(0);
    }
    Ok(-5 - (crate::necromancy::score(state, target, "DEX")? - 10).div_euclid(2))
}

pub(crate) fn helpless_melee_bonus(state: &ClassPlay, target: &str) -> i32 {
    if helpless(state, target) {
        4
    } else {
        0
    }
}

pub(crate) fn modified_score(s: &ClassPlay, target: &str, key: &str, base: i32) -> i32 {
    let fatigue = if condition(s, target, "exhausted") {
        2
    } else if condition(s, target, "fatigued") {
        1
    } else {
        0
    };
    modified_score_with_fatigue(s, target, key, base, fatigue)
}

pub(crate) fn modified_score_for_character(
    d: &CharacterDraft,
    target: &str,
    key: &str,
    base: i32,
) -> i32 {
    modified_score_with_fatigue(
        &d.class_play,
        target,
        key,
        base,
        crate::divine_mind::fatigue_severity(d, target),
    )
}

fn modified_score_with_fatigue(
    s: &ClassPlay,
    target: &str,
    key: &str,
    base: i32,
    fatigue: u8,
) -> i32 {
    if condition(s, target, "paralyzed") && ["STR", "DEX"].contains(&key) {
        return 0;
    }
    let mut n = base.saturating_add(crate::physical_power::ability_bonus(s, target, key));
    if ["STR", "DEX"].contains(&key) {
        if fatigue == 2 {
            n -= 6;
        } else if fatigue == 1 {
            n -= 2;
        }
    }
    let mut penalty = 0;
    let mut floor = 0;
    for e in s.combat.combat_state.effects.values().filter(|e| {
        e.target == target
            && e.expires > s.scene.encounter.seconds
            && crate::animal_companion::shared_delivery_active(s, &e.casting)
    }) {
        if let SpellCondition::AbilityPenalty {
            abilities,
            amount,
            floor: f,
        } = &e.condition
        {
            if abilities.iter().any(|a| a == key) {
                penalty = penalty.max(*amount as i32);
                floor = floor.max(*f);
            }
        }
    }
    if penalty > 0 {
        n = (n - penalty).max(floor.min(n));
    }
    if key == "STR" {
        let ray_penalty = s
            .combat
            .combat_state
            .effects
            .values()
            .filter(|effect| {
                effect.target == target
                    && effect.expires > s.scene.encounter.seconds
                    && crate::animal_companion::shared_delivery_active(s, &effect.casting)
            })
            .filter_map(|effect| {
                if let SpellCondition::RayStrengthPenalty { amount } = effect.condition {
                    Some(amount)
                } else {
                    None
                }
            })
            .max()
            .unwrap_or(0);
        if ray_penalty > 0 {
            n = (n - ray_penalty as i32).max(1.min(n));
        }
    }
    if key == "DEX"
        && s.combat.combat_state.effects.values().any(|effect| {
            effect.target == target
                && effect.expires > s.scene.encounter.seconds
                && crate::animal_companion::shared_delivery_active(s, &effect.casting)
                && matches!(effect.condition, SpellCondition::HellrimeDexterity)
        })
    {
        // Hellrime copies do not stack with each other; unrelated penalties
        // remain independent and retain their own sources and durations.
        n -= 4;
    }
    n.max(0)
}

impl Engine {
    pub fn stand_up_from_prone(
        &self,
        d: &CharacterDraft,
        move_available: bool,
        opportunities_resolved: bool,
    ) -> Result<PlayResult, String> {
        self.stand_actor_from_prone(d, "self", move_available, opportunities_resolved)
    }

    pub fn stand_actor_from_prone(
        &self,
        d: &CharacterDraft,
        target: &str,
        move_available: bool,
        opportunities_resolved: bool,
    ) -> Result<PlayResult, String> {
        if target == "self" {
            crate::monk_actions::require_action_available(d)?;
        }
        let actor = d
            .class_play
            .scene
            .actors
            .get(target)
            .ok_or("Register the standing actor")?;
        if !move_available
            || !opportunities_resolved
            || actor.dead
            || actor.unconscious
            || [
                "paralyzed",
                "bound",
                "immobilized",
                "dazed",
                "fascinated",
                "stunned",
            ]
            .iter()
            .any(|name| condition(&d.class_play, target, name))
        {
            return Err("Require an available move action and completed standing-up opportunity reactions while still prone".into());
        }
        if !condition(&d.class_play, target, "prone") {
            return Err("The actor is not prone".into());
        }
        let mut state = d.class_play.clone();
        if target == "self" {
            crate::reactive_actions::spend_move_action(&mut state)?;
        }
        state
            .scene
            .encounter
            .conditions
            .retain(|effect| !(effect.target == target && effect.name == "prone"));
        crate::feature_resolution::finish(
            state,
            true,
            vec![format!(
                "{target} stood up using its own move action after provoking opportunity reactions were resolved while prone; position unchanged. External actor action availability is a scene fact."
            )],
        )
    }
}

#[cfg(test)]
mod exhaustion_tests {
    use super::*;

    #[test]
    fn exhaustion_replaces_rather_than_stacks_fatigue_score_penalties() {
        let mut state = ClassPlay::default();
        state.scene.encounter.fatigued = true;
        assert_eq!(modified_score(&state, "self", "STR", 16), 14);
        state.scene.encounter.conditions.push(EncounterCondition {
            source: "Sleep in armor".into(),
            target: "self".into(),
            name: "exhausted".into(),
            remaining_seconds: None,
            aura_radius_feet: None,
        });
        assert_eq!(modified_score(&state, "self", "STR", 16), 10);
        assert_eq!(modified_score(&state, "self", "DEX", 16), 10);
        assert_eq!(modified_score(&state, "self", "INT", 16), 16);
        assert_eq!(modified_score(&state, "other", "STR", 16), 16);
    }
}
