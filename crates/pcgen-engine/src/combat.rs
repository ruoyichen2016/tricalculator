//! Shared physical mitigation and source-tracked spell state. No caller-supplied final damage.
use crate::{class_play::PlayResult, CharacterDraft, Engine};
use pcgen_core::{class_play::*, combat::*};
use std::collections::BTreeSet;
pub(crate) fn ranged_concealment(
    engine: &Engine,
    d: &CharacterDraft,
    target: &str,
    visual: u32,
    nonvisual: u32,
    facts: &mut Vec<String>,
) -> Result<u32, String> {
    ranged_concealment_with_lurk(engine, d, target, visual, nonvisual, false, facts)
}
fn ranged_concealment_with_lurk(
    engine: &Engine,
    d: &CharacterDraft,
    target: &str,
    visual: u32,
    nonvisual: u32,
    ignore_visual: bool,
    facts: &mut Vec<String>,
) -> Result<u32, String> {
    if visual > 50 || nonvisual > 50 {
        return Err("Concealment components must be 0-50 percent".into());
    }
    let blindsight = engine.scout_attack_blindsight(d, target)?;
    let remaining_visual = if blindsight || ignore_visual {
        0
    } else {
        visual
    };
    let ward = crate::attack_wards::miss_chance(d, target, true);
    let mut chance = remaining_visual.max(nonvisual).max(ward);
    if blinded(&d.class_play, "self") && !blindsight && !ignore_visual {
        chance = chance.max(50);
    }
    if ignore_visual {
        facts.push("Lurk Ignore Concealment applies to this feat-qualified ranged weapon attack within 30 feet; visual concealment is ignored, nonvisual wards and incorporeal defense remain separate.".into());
    }
    facts.push(format!("Ranged miss chance: visual {visual}%, nonvisual/unclassified {nonvisual}%, source-bound ward {ward}%, Scout blindsight {blindsight}; final {chance}%. Highest remaining chance is used once; incorporeal defense remains separate. Blindsight does not remove the ward."));
    Ok(chance)
}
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
pub(crate) fn active_confusion_sources(d: &CharacterDraft, state: &ClassPlay) -> BTreeSet<String> {
    if crate::mantle_confusion::protected_in_state(d, state, "self") {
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
pub(crate) fn confusion_devoted_to(d: &CharacterDraft, target: &str) -> bool {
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
pub(crate) fn require_confused_opportunity(d: &CharacterDraft, target: &str) -> Result<(), String> {
    if !crate::mantle_confusion::confused(d, "self") {
        return crate::monk_actions::require_action_available(d);
    }
    if !confusion_devoted_to(d, target) {
        return Err(
            "Confusion permits opportunity attacks only against an already devoted target".into(),
        );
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
pub(crate) fn require_confusion_spell_allowed(d: &CharacterDraft) -> Result<(), String> {
    if !crate::mantle_confusion::confused(d, "self") {
        return Ok(());
    }
    if d.class_play
        .combat
        .tactics
        .confusion_turn
        .is_some_and(|(_, behavior)| {
            behavior == pcgen_core::combat::ConfusionBehavior::AttackCaster
        })
    {
        return Err("Confusion's Attack Caster result requires melee/ranged weapons or closing with the caster, not spellcasting or spell-like activation".into());
    }
    if d.class_play
        .combat
        .tactics
        .confusion_turn
        .is_some_and(|(_, behavior)| behavior == pcgen_core::combat::ConfusionBehavior::FleeCaster)
    {
        return Err("Confusion's Flee Caster result requires escape at top possible speed rather than spellcasting or spell-like activation".into());
    }
    Ok(())
}
/// A discretionary nonattack task cannot replace a confused attack or flight.
pub(crate) fn require_confusion_nonattack_action(d: &CharacterDraft) -> Result<(), String> {
    if !crate::mantle_confusion::confused(d, "self") {
        return Ok(());
    }
    crate::monk_actions::require_action_available(d)?;
    if d.class_play
        .combat
        .tactics
        .confusion_turn
        .is_some_and(|(_, behavior)| behavior == pcgen_core::combat::ConfusionBehavior::ActNormally)
    {
        Ok(())
    } else {
        Err(
            "The current confusion behavior does not permit a discretionary nonattack action"
                .into(),
        )
    }
}
/// A spell attack still obeys nearest-creature/retaliation targeting. The
/// Attack Caster result specifically requires weapons, so reject it first.
pub(crate) fn require_confused_spell_target(
    d: &CharacterDraft,
    target: &str,
) -> Result<(), String> {
    require_confusion_spell_allowed(d)?;
    require_confused_weapon_target(d, target)
}
pub(crate) fn confusion_caster(d: &CharacterDraft) -> Result<String, String> {
    if !crate::mantle_confusion::confused(d, "self") {
        return Err("No effective confusion source is controlling this actor".into());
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
                    "An active confusion effect has no attributable casting event".to_string()
                })
        })
        .collect::<Result<BTreeSet<_>, String>>()?;
    if sources.len() != 1 {
        return Err("Confusion requires one identified caster; missing or ambiguous sources need explicit resolution".into());
    }
    sources
        .into_iter()
        .next()
        .ok_or_else(|| "Confusion caster unavailable".into())
}
pub(crate) fn require_confused_weapon_target(
    d: &CharacterDraft,
    target: &str,
) -> Result<(), String> {
    use pcgen_core::combat::ConfusionBehavior;
    if !crate::mantle_confusion::confused(d, "self") {
        return Ok(());
    }
    if !confusion_behavior_current(d) {
        return Err("Record behavior for the current confusion source before attacking".into());
    }
    let turn = d
        .class_play
        .combat
        .tactics
        .reactive_actions
        .as_ref()
        .filter(|turn| turn.own_turn_open)
        .ok_or("Open the actual confused own turn")?;
    let behavior = d
        .class_play
        .combat
        .tactics
        .confusion_turn
        .filter(|(id, _)| *id == turn.turn)
        .map(|(_, behavior)| behavior)
        .ok_or("Record current confusion behavior")?;
    match behavior {
        ConfusionBehavior::ActNormally => Ok(()),
        ConfusionBehavior::AttackCaster => {
            if confusion_caster(d)? != target {
                return Err(
                    "Confusion requires a weapon attack against its identified caster".into(),
                );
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
                return Err("Confusion retaliation requires attacking an attacker from the preceding turn interval".into());
            }
            Ok(())
        }
        ConfusionBehavior::AttackNearest => {
            let origin = d
                .class_play
                .scene
                .actors
                .get("self")
                .ok_or("Register self")?;
            let victim = d
                .class_play
                .scene
                .actors
                .get(target)
                .ok_or("Register target")?;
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
                return Err(
                    "Confusion requires the nearest other creature; self includes its familiar"
                        .into(),
                );
            }
            let plane = crate::monk_actions::actor_plane(&d.class_play, "self");
            if crate::monk_actions::actor_plane(&d.class_play, target) != plane {
                return Err("Confusion attack target must be on the same plane".into());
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
                .ok_or("No nearest creature registered")?;
            if crate::targeting::distance(origin, victim) != nearest {
                return Err("Confusion forbids bypassing a nearer registered creature; if the required attack is impossible, babble".into());
            }
            Ok(())
        }
        ConfusionBehavior::Babble | ConfusionBehavior::FleeCaster => {
            Err("This confusion behavior does not permit a weapon attack".into())
        }
    }
}
pub(crate) fn blind_melee_missed(
    engine: &Engine,
    d: &CharacterDraft,
    state: &mut ClassPlay,
    target: &str,
    hit: bool,
    facts: &mut Vec<String>,
) -> Result<bool, String> {
    let queued = state.combat.tactics.next_blind_melee.take();
    if !hit {
        return Ok(false);
    }
    let ignore = crate::rogue_strike::lurk_ignore_concealment_active(&d.class_play);
    let visual = if !ignore
        && blinded(&d.class_play, "self")
        && !engine.scout_attack_blindsight(d, target)?
    {
        50
    } else {
        0
    };
    if ignore {
        facts.push("Lurk Ignore Concealment removes visual concealment miss chance for this attack only; nonvisual wards, incorporeal defense, actual target-square evidence and precision eligibility remain separate.".into());
    }
    let ward = crate::attack_wards::miss_chance(d, target, false);
    let chance = visual.max(ward);
    if chance == 0 {
        return Ok(false);
    }
    let (expected, at, die, retry) = queued.ok_or(
        "Queue current melee miss-chance percentiles for this target's blindness or Aura of Unluck",
    )?;
    if expected != target || at != state.scene.encounter.seconds {
        return Err(
            "Blind melee percentiles must match the target and current encounter second".into(),
        );
    }
    let blind_fight = engine.pack().entities.iter().any(|entity| {
        entity.name.eq_ignore_ascii_case("Blind-Fight")
            && crate::effects::ability_matches_draft(engine.pack(), d, entity)
    });
    let mut missed = die <= chance;
    if missed && blind_fight && visual > 0 && chance == visual {
        let retry = retry.ok_or("Blind-Fight concealment miss requires its second percentile")?;
        missed = retry <= chance;
        facts.push(format!(
            "Blind-Fight concealment reroll {retry}: missed {missed}"
        ));
    }
    facts.push(format!("Melee miss percentile {die}: visual {visual}%, source-bound nonvisual ward {ward}%, chance {chance}%, final miss {missed}. Blind-Fight cannot reroll a ward-only miss."));
    Ok(missed)
}
impl Engine {
    pub fn select_melee_nonlethal_mode(
        &self,
        d: &CharacterDraft,
        nonlethal: bool,
    ) -> Result<PlayResult, String> {
        let weapon = d
            .class_play
            .combat
            .combat_state
            .weapon
            .as_ref()
            .ok_or("Save the selected melee weapon first")?;
        if !self.pack().equipment.contains_key(&weapon.equipment) {
            return Err("Selected weapon definition unavailable".into());
        }
        let mut state = d.class_play.clone();
        state
            .combat
            .tactics
            .weapon_nonlethal_modes
            .insert(weapon.equipment.clone(), nonlethal);
        crate::feature_resolution::finish(state,true,vec![format!("Selected {} physical damage for {}. This records an attack choice, not a free attack or action refresh. The actual attack applies any conversion penalty; select again before a later attack to change mode.",if nonlethal {"nonlethal"} else {"lethal"},weapon.equipment)])
    }
    pub fn record_encounter_familiar(
        &self,
        d: &CharacterDraft,
        master: &str,
        familiar: &str,
        source: &str,
    ) -> Result<PlayResult, String> {
        if master == familiar || source.trim().is_empty() || source.len() > 500 {
            return Err(
                "Supply separate master/familiar actors and the relationship source".into(),
            );
        }
        for id in [master, familiar] {
            let actor = d
                .class_play
                .scene
                .actors
                .get(id)
                .ok_or("Register both familiar relationship actors")?;
            if actor.body == TargetBody::Object {
                return Err("A familiar relationship requires creatures".into());
            }
        }
        if d.class_play
            .combat
            .tactics
            .encounter_familiars
            .get(master)
            .is_some_and(|(owner, _)| owner == familiar)
        {
            return Err("A familiar relationship cannot form a cycle".into());
        }
        if d.class_play
            .combat
            .tactics
            .encounter_familiars
            .get(familiar)
            .is_some_and(|(owner, _)| owner != master)
        {
            return Err("This actor is already bound as another master's familiar".into());
        }
        let mut state = d.class_play.clone();
        state
            .combat
            .tactics
            .encounter_familiars
            .insert(familiar.into(), (master.into(), source.trim().into()));
        crate::feature_resolution::finish(state,true,vec![format!("Encounter familiar {familiar} belongs to {master}; source {source}. This relationship informs confusion grouping and does not grant familiar abilities.")])
    }
    pub fn queue_blind_melee(
        &self,
        d: &CharacterDraft,
        target: &str,
        die: u32,
        retry: Option<u32>,
    ) -> Result<PlayResult, String> {
        if !d.class_play.scene.actors.contains_key(target)
            || !(1..=100).contains(&die)
            || retry.is_some_and(|n| !(1..=100).contains(&n))
        {
            return Err("Supply a registered target and percentiles from 1 to 100".into());
        }
        let mut state = d.class_play.clone();
        state.combat.tactics.next_blind_melee =
            Some((target.into(), state.scene.encounter.seconds, die, retry));
        crate::feature_resolution::finish(state,true,vec!["Queued current blindness/ward miss-chance rolls for the next native melee weapon or unwilling touch attack; Blind-Fight applies only to eligible visual concealment".into()])
    }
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
pub(crate) fn apply_temporary(
    s: &mut ClassPlay,
    target: &str,
    source: &str,
    n: i64,
    expires: u64,
    facts: &mut Vec<String>,
) -> Result<(), String> {
    let hp = s
        .scene
        .health
        .get_mut(target)
        .ok_or("Temporary HP recipient HP unavailable")?;
    let entries = s
        .combat
        .combat_state
        .temporary
        .entry(target.into())
        .or_default();
    let old = entries.get(source).map_or(0, |e| e.remaining);
    if n > old {
        hp.temporary = hp
            .temporary
            .checked_add(n - old)
            .ok_or("Temporary HP overflow")?;
        entries.insert(
            source.into(),
            TemporaryHP {
                remaining: n,
                expires,
            },
        );
    }
    facts.push(format!(
        "{target}: {source} temporary HP {} (same-source amounts do not stack)",
        n.max(old)
    ));
    Ok(())
}
/// Keep the actual spell's proposed benefit distinct from the pool that wins
/// same-source overlap, so class riders can compare original spell values.
pub(crate) fn apply_spell_temporary(
    s: &mut ClassPlay,
    casting: &str,
    target: &str,
    source: &str,
    n: i64,
    expires: u64,
    facts: &mut Vec<String>,
) -> Result<(), String> {
    if n < 0 {
        return Err("Spell temporary HP cannot be negative".into());
    }
    let prior_remaining = s
        .combat
        .combat_state
        .temporary
        .get(target)
        .and_then(|entries| entries.get(source))
        .map_or(0, |pool| pool.remaining);
    apply_temporary(s, target, source, n, expires, facts)?;
    let resulting = s
        .combat
        .combat_state
        .temporary
        .get(target)
        .and_then(|entries| entries.get(source));
    let record = pcgen_core::combat::SpellTemporaryGrant {
        pool: source.into(),
        amount: n,
        expires,
        seconds: s.scene.encounter.seconds,
        prior_remaining,
        resulting_remaining: resulting.map_or(0, |pool| pool.remaining),
        resulting_expires: resulting.map_or(expires, |pool| pool.expires),
    };
    s.combat
        .combat_state
        .spell_temporary_grants
        .entry(casting.into())
        .or_default()
        .insert(target.into(), record);
    Ok(())
}
pub(crate) fn consume_temporary(s: &mut ClassPlay, target: &str, mut n: i64) {
    if let Some(entries) = s.combat.combat_state.temporary.get_mut(target) {
        let mut keys: Vec<_> = entries
            .iter()
            .map(|(key, e)| (e.expires, key.clone()))
            .collect();
        keys.sort();
        for (_, key) in keys {
            let e = entries.get_mut(&key).unwrap();
            let spent = n.min(e.remaining);
            e.remaining -= spent;
            n -= spent;
            if n == 0 {
                break;
            }
        }
    }
}
pub(crate) fn expire(s: &mut ClassPlay, facts: &mut Vec<String>) {
    crate::necromancy::expire_timed_negative_levels(s, facts);
    crate::spellthief_effect::return_expired_effects(s, facts);
    let now = s.scene.encounter.seconds;
    for (target, entries) in &mut s.combat.combat_state.temporary {
        entries.retain(|name, e| {
            if e.expires <= now {
                if let Some(h) = s.scene.health.get_mut(target) {
                    h.temporary = (h.temporary - e.remaining).max(0);
                }
                facts.push(format!("{target}: {name} temporary HP expired"));
                false
            } else {
                true
            }
        });
    }
    s.combat.combat_state.effects.retain(|_, e| e.expires > now);
    s.combat.combat_state.stench.retain(|_, e| e.expires > now);
    refresh_stench(s);
}
pub(crate) fn refresh_stench(s: &mut ClassPlay) {
    let mut present = BTreeSet::new();
    for (key, aura) in &s.combat.combat_state.stench {
        if aura.expires <= s.scene.encounter.seconds {
            continue;
        }
        let Some(origin) = s.scene.actors.get(&aura.target).filter(|a| !a.dead) else {
            continue;
        };
        if !s.combat.combat_state.effects.values().any(|e| {
            e.casting == aura.casting
                && e.target == aura.target
                && e.expires > s.scene.encounter.seconds
                && matches!(e.condition, SpellCondition::Paralyzed)
        }) {
            continue;
        }
        let caster = s
            .scene
            .cast_effects
            .get(&aura.casting)
            .and_then(|cast| cast.caster_actor.as_deref())
            .unwrap_or("self");
        for (target, a) in &s.scene.actors {
            if target == caster
                || s.scene
                    .cast_effects
                    .get(&aura.casting)
                    .is_some_and(|cast| cast.sr_results.get(target) == Some(&true))
                || !a.living()
                || immune(s, target, BodyImmunity::Poison)
                || immune(s, target, BodyImmunity::Sickened)
                || crate::poison_use::neutralized_at(s, target, s.scene.encounter.seconds)
                || crate::monk_actions::actor_plane(s, target)
                    != crate::monk_actions::actor_plane(s, &aura.target)
                || crate::targeting::distance(origin, a) > aura.radius_feet
            {
                continue;
            }
            let id = format!("{key}:{target}");
            present.insert(id);
        }
    }
    s.combat
        .combat_state
        .exposures
        .retain(|id, e| e.saved.is_some() || present.contains(id));
    for id in present {
        if !s.combat.combat_state.exposures.contains_key(&id) {
            if let Some((key, aura)) = s
                .combat
                .combat_state
                .stench
                .iter()
                .find(|(key, _)| id.starts_with(&format!("{key}:")))
            {
                let target = id[key.len() + 1..].to_string();
                s.combat.combat_state.exposures.insert(
                    id,
                    StenchExposure {
                        aura: key.clone(),
                        target,
                        saved: None,
                        class_poison_immune: false,
                    },
                );
                let _ = aura;
            }
        }
    }
    s.combat
        .combat_state
        .exposures
        .retain(|_, e| s.combat.combat_state.stench.contains_key(&e.aura));
}
/// Core I class DR is native typed rule data. No equipment, load or alignment
/// restriction applies to these retained class features.
pub(crate) fn native_class_reductions(d: &CharacterDraft) -> Vec<PhysicalReduction> {
    let mut rules = vec![];
    let barbarian = d.level_in_class("Barbarian");
    if barbarian >= 7 {
        rules.push(PhysicalReduction {
            amount: 1 + (barbarian.min(20) - 7) / 3,
            bypass: vec![],
        });
    }
    if d.level_in_class("Monk") >= 20 {
        rules.push(PhysicalReduction {
            amount: 10,
            bypass: vec![vec![WeaponTrait::Magic]],
        });
    }
    if d.level_in_class("Spirit Shaman") >= 20 {
        rules.push(PhysicalReduction {
            amount: 5,
            bypass: vec![vec![WeaponTrait::ColdIron]],
        });
    }
    let warlock = d.level_in_class("Warlock");
    if warlock >= 3 && !d.class_play.combat.tactics.warlock_supernatural_suppressed {
        rules.push(PhysicalReduction {
            amount: 1 + crate::warlock_skill_invocations::effective_invocation_level(d)
                .min(20)
                .saturating_sub(3)
                / 4,
            bypass: vec![vec![WeaponTrait::ColdIron]],
        });
    }
    rules
}
pub(crate) fn physical_after_dr(
    rules: &[PhysicalReduction],
    traits: &BTreeSet<WeaponTrait>,
    damage: i64,
    facts: &mut Vec<String>,
) -> i64 {
    let dr = rules
        .iter()
        .filter(|r| {
            !r.bypass.iter().any(|alternative| {
                !alternative.is_empty() && alternative.iter().all(|t| traits.contains(t))
            })
        })
        .map(|r| r.amount)
        .max()
        .unwrap_or(0);
    let result = (damage - i64::from(dr)).max(0);
    facts.push(format!(
        "Weapon damage {damage}; highest applicable DR {dr}; final weapon damage {result}"
    ));
    result
}
impl Engine {
    /// Add current character-sheet DR to explicit encounter facts; distinct
    /// reductions remain separate so the damage resolver takes the best one.
    pub fn encounter_physical_reductions(
        &self,
        d: &CharacterDraft,
        target: &str,
    ) -> Result<Vec<PhysicalReduction>, String> {
        let mut rules = d
            .class_play
            .combat
            .combat_state
            .reductions
            .get(target)
            .cloned()
            .or_else(|| (target == "self").then(Vec::new))
            .ok_or("Record target DR (an explicit empty list means no DR)")?;
        let guardian = crate::divine_mind::guardian_reduction(d, target);
        if guardian > 0 {
            rules.push(PhysicalReduction {
                amount: guardian,
                bypass: Vec::new(),
            });
        }
        let aura_dr = crate::dragon_aura::bonus(
            self.pack(),
            d,
            target,
            pcgen_core::dragon_aura::DraconicAura::Toughness,
        );
        if d.class_play
            .companions
            .augment_familiar_sessions
            .keys()
            .any(|casting| crate::augment_familiar::active(&d.class_play, casting, target))
        {
            rules.push(PhysicalReduction {
                amount: 5,
                bypass: vec![vec![WeaponTrait::Magic]],
            });
        }
        if aura_dr > 0 {
            rules.push(PhysicalReduction {
                amount: aura_dr,
                bypass: vec![vec![WeaponTrait::Magic]],
            });
        }
        if target == "self" {
            rules.extend(native_class_reductions(d));
            if let Some(rule) = crate::favored_soul::damage_reduction(d)? {
                rules.push(rule);
            }
            let snapshot = self.evaluate(d);
            if !snapshot.is_available() {
                return Err("Character DR unavailable".into());
            }
            for raw in &snapshot.damage_reduction {
                rules.push(parse_reduction(raw)?);
            }
        }
        if crate::spirit_shaman::weakened(&d.class_play, target) {
            rules.retain(|rule| !crate::spirit_shaman::weakening_removes_reduction(rule));
        }
        Ok(rules)
    }

    pub fn save_weapon_setup(
        &self,
        d: &CharacterDraft,
        setup: WeaponSetup,
    ) -> Result<PlayResult, String> {
        let setup = self.validated_melee_weapon_setup(d, setup)?;
        let mut s = d.class_play.clone();
        if let Some(binding) = s
            .spirit
            .ghost_warrior_weapon
            .as_mut()
            .filter(|binding| binding.equipment != setup.equipment)
        {
            binding.held = false;
            binding.source.push_str(
                "; selected weapon changed: refresh actual holding evidence before reuse",
            );
        }
        s.combat.combat_state.weapon = Some(setup);
        crate::feature_resolution::finish(s,true,vec!["Weapon setup saved; dice, damage type and critical profile come from RAW equipment".into()])
    }

    pub(crate) fn validated_melee_weapon_setup(
        &self,
        d: &CharacterDraft,
        mut setup: WeaponSetup,
    ) -> Result<WeaponSetup, String> {
        let eq = self
            .pack()
            .equipment
            .get(&setup.equipment)
            .ok_or("Choose a known RAW weapon")?;
        if eq.damage.is_none()
            || !eq.type_tags.iter().any(|t| t.eq_ignore_ascii_case("Melee"))
            || setup.enhancement > 10
            || setup.alignments.iter().any(|a| {
                !matches!(
                    a,
                    WeaponTrait::Good
                        | WeaponTrait::Evil
                        | WeaponTrait::Lawful
                        | WeaponTrait::Chaotic
                )
            })
        {
            return Err("Invalid melee weapon properties".into());
        }
        if eq
            .wield
            .as_deref()
            .is_some_and(|w| w.eq_ignore_ascii_case("TwoHanded"))
            && !crate::samurai::daisho_one_handed(d, eq)
        {
            setup.two_handed = true;
        }
        crate::painful_strike::require_lacerate_weapon(&d.class_play, eq, setup.two_handed)?;
        Ok(setup)
    }
    pub fn save_physical_reduction(
        &self,
        d: &CharacterDraft,
        target: &str,
        rules: Vec<PhysicalReduction>,
    ) -> Result<PlayResult, String> {
        if !d.class_play.scene.actors.contains_key(target)
            || rules.len() > 100
            || rules
                .iter()
                .any(|r| r.amount > 1000 || r.bypass.iter().any(|a| a.is_empty()))
        {
            return Err("Invalid DR facts".into());
        }
        let mut s = d.class_play.clone();
        s.combat
            .combat_state
            .reductions
            .insert(target.into(), rules);
        crate::feature_resolution::finish(s,true,vec![format!("{target}: physical DR facts saved; alternatives and combined requirements are distinct")])
    }
    /// Reopen immunity-only closures after a native class protection change.
    /// Rolled saves and existing sickened effects are never replayed here.
    pub(crate) fn reopen_class_immune_stench(
        &self,
        d: &CharacterDraft,
        state: &mut ClassPlay,
    ) -> Result<(), String> {
        if !state
            .combat
            .combat_state
            .exposures
            .values()
            .any(|e| e.target == "self" && e.class_poison_immune)
        {
            return Ok(());
        }
        let mut probe = d.clone();
        probe.class_play = state.clone();
        for exposure in probe.class_play.combat.combat_state.exposures.values_mut() {
            if exposure.target == "self" && exposure.saved.is_none() {
                exposure.saved = Some(false);
            }
        }
        if self.class_affliction_immunity(
            &probe,
            "self",
            BodyImmunity::Poison,
            pcgen_core::necromancy::DiseaseOrigin::Ordinary,
        )? {
            return Ok(());
        }
        for exposure in state.combat.combat_state.exposures.values_mut() {
            if exposure.target == "self" && exposure.class_poison_immune {
                exposure.class_poison_immune = false;
                exposure.saved = None;
            }
        }
        refresh_stench(state);
        Ok(())
    }
    pub fn resolve_stench_spell_resistance(
        &self,
        d: &CharacterDraft,
        id: &str,
        roll: Option<u32>,
    ) -> Result<PlayResult, String> {
        let mut input = d.clone();
        refresh_stench(&mut input.class_play);
        let exposure = input
            .class_play
            .combat
            .combat_state
            .exposures
            .get(id)
            .filter(|e| e.saved.is_none())
            .cloned()
            .ok_or("No current pending stench exposure")?;
        let aura = input
            .class_play
            .combat
            .combat_state
            .stench
            .get(&exposure.aura)
            .ok_or("Stench expired")?;
        let casting = aura.casting.clone();
        for e in input.class_play.combat.combat_state.exposures.values_mut() {
            if e.target == exposure.target && e.saved.is_none() {
                e.saved = Some(false);
            }
        }
        let cast = input
            .class_play
            .scene
            .cast_effects
            .get(&casting)
            .ok_or("Original stench casting missing")?;
        if cast.bypass_sr || cast.sr_results.contains_key(&exposure.target) {
            return Err(
                "Stench casting bypasses SR or already has this recipient's one SR result".into(),
            );
        }
        if crate::spell_resistance::lowered(&input, &exposure.target, false)? {
            return Err("Current lowered SR does not permit a penetration check; resolve the exposure instead".into());
        }
        let defense = self.encounter_spell_defenses(&input, &exposure.target)?;
        let immunity = self
            .encounter_protections(&input, &exposure.target)?
            .spell_immunity;
        if defense.spell_resistance == 0 && !immunity {
            return Err("No current stench recipient spell resistance".into());
        }
        let source = cast.caster_actor.as_deref().unwrap_or("self");
        if source == exposure.target {
            return Err("The original caster is excluded from its stench".into());
        }
        let mut facts = Vec::new();
        let resisted = if immunity {
            facts.push(
                "SR-style immunity prevents this Ghoul Touch stench; no penetration roll.".into(),
            );
            true
        } else {
            let die = roll
                .filter(|die| (1..=20).contains(die))
                .ok_or("Supply the original caster's SR-check d20")?;
            let power =
                crate::spell_resistance::penetration_power(self, &input, cast, &exposure.target)?;
            let planar = crate::divine_mind::planar_spell_penetration(
                self,
                &input,
                source,
                &exposure.target,
            )?;
            let total = i64::from(die)
                + i64::from(cast.caster_level)
                + i64::from(cast.penetration_bonus)
                + i64::from(power)
                + i64::from(planar);
            facts.push(format!("Stench SR: {die} + original CL {} + penetration {} + Spell Power {power} + Planes aura {planar} = {total} vs {}; no automatic natural 1/20 result.",cast.caster_level,cast.penetration_bonus,defense.spell_resistance));
            total < i64::from(defense.spell_resistance)
        };
        let mut state = d.class_play.clone();
        state
            .scene
            .cast_effects
            .get_mut(&casting)
            .ok_or("Original casting disappeared")?
            .sr_results
            .insert(exposure.target.clone(), resisted);
        facts.push(format!("Original casting {casting}: recipient {} resisted {resisted}; result retained for later encounters with this same casting, without rolling a Fortitude save.",exposure.target));
        crate::feature_resolution::finish(state, true, facts)
    }
    pub fn resolve_stench_exposure(
        &self,
        d: &CharacterDraft,
        id: &str,
        roll: u32,
    ) -> Result<PlayResult, String> {
        self.resolve_stench_exposure_optional(d, id, Some(roll))
    }
    pub fn resolve_stench_exposure_optional(
        &self,
        d: &CharacterDraft,
        id: &str,
        roll: Option<u32>,
    ) -> Result<PlayResult, String> {
        // Movement, source termination and effect theft can invalidate a pending
        // exposure. Commit that cleanup without demanding an obsolete save.
        let mut current = d.clone();
        refresh_stench(&mut current.class_play);
        if d.class_play
            .combat
            .combat_state
            .exposures
            .get(id)
            .is_some_and(|exposure| exposure.saved.is_none())
            && !current
                .class_play
                .combat
                .combat_state
                .exposures
                .contains_key(id)
        {
            return crate::feature_resolution::finish(current.class_play,false,vec![format!("{id}: pending stench exposure ended before resolution; no save or sickened condition is applied.")]);
        }
        let d = &current;
        let e = d
            .class_play
            .combat
            .combat_state
            .exposures
            .get(id)
            .ok_or("Unknown stench exposure")?;
        if e.saved.is_some() && !e.class_poison_immune {
            return Err("Exposure already resolved".into());
        }
        let aura = d
            .class_play
            .combat
            .combat_state
            .stench
            .get(&e.aura)
            .ok_or("Stench expired")?;
        if e.class_poison_immune {
            let origin = d
                .class_play
                .scene
                .actors
                .get(&aura.target)
                .ok_or("Stench source missing")?;
            let target = d
                .class_play
                .scene
                .actors
                .get(&e.target)
                .ok_or("Exposed actor missing")?;
            if aura.expires <= d.class_play.scene.encounter.seconds
                || origin.dead
                || !target.living()
                || crate::monk_actions::actor_plane(&d.class_play, &e.target)
                    != crate::monk_actions::actor_plane(&d.class_play, &aura.target)
                || crate::targeting::distance(origin, target) > aura.radius_feet
                || !d
                    .class_play
                    .combat
                    .combat_state
                    .effects
                    .values()
                    .any(|effect| {
                        effect.casting == aura.casting
                            && effect.target == aura.target
                            && effect.expires > d.class_play.scene.encounter.seconds
                            && matches!(effect.condition, SpellCondition::Paralyzed)
                    })
            {
                return Err(
                    "Class immunity recheck requires a current active stench exposure".into(),
                );
            }
        }
        let mut facts = vec![];
        // This save is the pending fact itself, so temporarily release the pending-actor guard.
        let mut input = d.clone();
        // All pending exposures of this actor must be released in this private
        // query draft; none of those other exposures is committed as resolved.
        for exposure in input.class_play.combat.combat_state.exposures.values_mut() {
            if exposure.target == e.target && exposure.saved.is_none() {
                exposure.saved = Some(false);
            }
        }
        if self.class_affliction_immunity(
            &input,
            &e.target,
            BodyImmunity::Poison,
            pcgen_core::necromancy::DiseaseOrigin::Ordinary,
        )? {
            let mut s = d.class_play.clone();
            let exposure = s.combat.combat_state.exposures.get_mut(id).unwrap();
            exposure.saved = Some(true);
            exposure.class_poison_immune = true;
            return crate::feature_resolution::finish(s, true, vec![format!(
                "{}: Ghoul Touch stench exposure closed by current class poison immunity; no saving throw rolled.", e.target
            )]);
        }
        let roll =
            roll.ok_or("Stench Fortitude d20 required without current class poison immunity")?;
        // This secondary saving throw belongs to the original casting. Do not
        // lose Spellgrace merely because it resolves through the aura workflow.
        let casting = input
            .class_play
            .scene
            .cast_effects
            .get(&aura.casting)
            .cloned()
            .ok_or("Stench saving throw requires its original casting origin")?;
        let lowered = crate::spell_resistance::lowered(&input, &e.target, false)?;
        let defense = self.encounter_spell_defenses(&input, &e.target)?;
        let sr_applies = !casting.bypass_sr;
        if sr_applies
            && !lowered
            && !casting.sr_results.contains_key(&e.target)
            && (defense.spell_resistance > 0
                || self
                    .encounter_protections(&input, &e.target)?
                    .spell_immunity)
        {
            return Err("Resolve this recipient's original stench casting SR check before its Fortitude save".into());
        }
        // Source traits belong to the original caster, never the paralyzed
        // creature emitting the odor or a later recipient of a stolen effect.
        let adj = self.spell_save_adjustments(
            &input,
            &e.target,
            &casting,
            pcgen_core::magic::SaveKind::Fortitude,
        )?;
        let source_actor = crate::spell_saves::spell_source_actor(&casting).to_string();
        let crate::spell_saves::SpellSaveAdjustments {
            spellgrace,
            arcane_resistance,
            natures_lure,
            elemental_mastery,
            spirit_resistance,
            alignment_resistance,
            familiar_resistance,
            psychic_aura,
            ..
        } = adj;
        let resistance = adj.resistance();
        // `effective_save` below already adds familiar resistance and the
        // unconditional morale component, so only the excess is added here.
        let conditional = adj.over_save_bonus()?;
        if conditional != 0 {
            let defense = input
                .class_play
                .scene
                .defenses
                .get_mut(&e.target)
                .ok_or("Stench recipient saving throws unavailable")?;
            defense.fortitude = defense
                .fortitude
                .checked_add(conditional)
                .ok_or("Stench conditional Fortitude overflow")?;
            facts.push(format!("Stench source-dependent class save adjustments: Spellgrace {spellgrace:+}, Arcane Resistance {arcane_resistance:+}, Resist Nature's Lure {natures_lure:+}, Elemental Mastery {elemental_mastery:+}. Competence deltas use the same original context before applying the combined adjustment."));
            facts.push(format!("Stench original-source defenses: caster {source_actor}; spirit resistance delta {spirit_resistance:+}, Law/Chaos resistance delta {alignment_resistance:+}, familiar resistance delta {familiar_resistance:+}; highest resistance delta {resistance:+} (familiar part already in the recorded save), classified psychic aura adjustment {psychic_aura:+}."));
            if adj.class_spell != 0 || adj.morale() != 0 {
                facts.push(format!(
                    "Stench conditional class/morale adjustments: class spell defense {:+}, additional morale {:+}.",
                    adj.class_spell,
                    adj.morale()
                ));
            }
        }
        let saved = self.effective_save(
            &input,
            &e.target,
            pcgen_core::magic::SaveKind::Fortitude,
            aura.dc,
            Some(roll),
            &mut facts,
        )?;
        let mut s = d.class_play.clone();
        if sr_applies && lowered && !casting.sr_results.contains_key(&e.target) {
            s.combat
                .tactics
                .lowered_sr_exposures
                .insert((aura.casting.clone(), e.target.clone()));
        }
        s.combat.combat_state.exposures.get_mut(id).unwrap().saved = Some(saved);
        s.combat
            .combat_state
            .exposures
            .get_mut(id)
            .unwrap()
            .class_poison_immune = false;
        if !saved {
            s.combat.combat_state.effects.insert(
                id.into(),
                ActiveSpell {
                    casting: aura.casting.clone(),
                    name: "Ghoul Touch stench".into(),
                    target: e.target.clone(),
                    caster_level: aura.caster_level,
                    expires: aura.expires,
                    condition: SpellCondition::Sickened,
                },
            );
        }
        crate::feature_resolution::finish(s, true, facts)
    }
}
impl Engine {
    pub(crate) fn weapon_hit(
        &self,
        d: &CharacterDraft,
        strike: &pcgen_core::tactics::MeleeStrike,
        iterative: i32,
    ) -> Result<(ClassPlay, bool, Vec<String>), String> {
        self.weapon_hit_in_routine(d, strike, iterative, false)
    }

    pub(crate) fn weapon_hit_in_routine(
        &self,
        d: &CharacterDraft,
        strike: &pcgen_core::tactics::MeleeStrike,
        iterative: i32,
        flurry_attack: bool,
    ) -> Result<(ClassPlay, bool, Vec<String>), String> {
        let setup = d
            .class_play
            .combat
            .combat_state
            .weapon
            .as_ref()
            .ok_or("Save a weapon setup before channeling")?;
        if crate::druid_actions::equipment_is_melded(d, &setup.equipment) {
            return Err(
                "The selected weapon is melded into the Wild Shape and cannot be used".into(),
            );
        }
        let eq = self
            .pack()
            .equipment
            .get(&setup.equipment)
            .ok_or("Weapon definition unavailable")?;
        self.weapon_hit_with_profile(d, strike, iterative, flurry_attack, setup, eq, false, None)
    }

    pub(crate) fn weapon_hit_with_profile(
        &self,
        d: &CharacterDraft,
        strike: &pcgen_core::tactics::MeleeStrike,
        iterative: i32,
        flurry_attack: bool,
        setup: &WeaponSetup,
        eq: &pcgen_core::EquipmentDefinition,
        manufactured_off_hand: bool,
        natural: Option<(bool, bool)>,
    ) -> Result<(ClassPlay, bool, Vec<String>), String> {
        self.weapon_hit_with_delivery(
            d,
            strike,
            iterative,
            flurry_attack,
            setup,
            eq,
            manufactured_off_hand,
            natural,
            None,
        )
    }
    pub(crate) fn weapon_hit_with_delivery(
        &self,
        d: &CharacterDraft,
        strike: &pcgen_core::tactics::MeleeStrike,
        iterative: i32,
        flurry_attack: bool,
        setup: &WeaponSetup,
        eq: &pcgen_core::EquipmentDefinition,
        manufactured_off_hand: bool,
        natural: Option<(bool, bool)>,
        ranged: Option<&RangedWeaponTerms>,
    ) -> Result<(ClassPlay, bool, Vec<String>), String> {
        if let Some(terms) = ranged {
            if terms.range_increment == 0
                || !(1..=10).contains(&terms.maximum_increments)
                || terms.cover_bonus > 100
                || terms.visual_concealment > 50
                || terms.nonvisual_concealment > 50
                || terms
                    .concealment_die
                    .is_some_and(|die| !(1..=100).contains(&die))
                || terms
                    .incorporeal_die
                    .is_some_and(|die| !(1..=100).contains(&die))
            {
                return Err("Supply bounded actual ranged weapon geometry, cover and independent percentile facts".into());
            }
        }
        let mut fate_context = d.clone();
        let granted_fate = if let Some(declaration) = d
            .class_play
            .psionics
            .fate_mantle_melee
            .as_ref()
            .filter(|declaration| ranged.is_none() && declaration.target == strike.target)
        {
            if declaration.seconds != d.class_play.scene.encounter.seconds {
                return Err("Renew or clear the stale Fate granted melee declaration after scene time changes".into());
            }
            if d.class_play
                .combat
                .tactics
                .next_lucky_attack
                .as_ref()
                .is_some_and(|queued| {
                    queued.target == strike.target
                        && queued.phase == pcgen_core::tactics::LuckyAttackPhase::Attack
                })
            {
                return Err("Fate granted melee plus a selected-die reroll needs explicit die-selection ordering; resolve these choices independently".into());
            }
            if !(1..=20).contains(&strike.roll) {
                return Err("Fate granted melee requires an actual attack d20".into());
            }
            let event = format!("fate-melee:{}:{}", d.class_play.revision, strike.target);
            let bonus = crate::fate_granted::consume(
                d,
                &mut fate_context.class_play,
                &declaration.class_id,
                &event,
                strike.roll,
                &declaration.source,
            )?;
            fate_context.class_play.psionics.fate_mantle_melee = None;
            bonus
        } else {
            0
        };
        let d = &fate_context;
        require_attention(d)?;
        let unarmed = eq.name.eq_ignore_ascii_case("Unarmed Strike")
            || eq
                .type_tags
                .iter()
                .any(|tag| tag.eq_ignore_ascii_case("Unarmed"));
        let monk_unarmed = unarmed && d.level_in_class("Monk") > 0;
        let default_nonlethal = eq
            .type_tags
            .iter()
            .any(|tag| tag.eq_ignore_ascii_case("Nonlethal"))
            || unarmed && !monk_unarmed;
        let nonlethal_weapon = if natural.is_none() {
            d.class_play
                .combat
                .tactics
                .weapon_nonlethal_modes
                .get(&setup.equipment)
                .copied()
                .unwrap_or(default_nonlethal)
        } else {
            default_nonlethal
        };
        let mode_penalty = if nonlethal_weapon != default_nonlethal && !monk_unarmed {
            4
        } else {
            0
        };
        if d.class_play
            .combat
            .tactics
            .confusion_opportunity_target
            .as_deref()
            == Some(strike.target.as_str())
        {
            require_confused_opportunity(d, &strike.target)?;
        } else {
            crate::monk_actions::require_action_available(d)?;
            require_confused_weapon_target(d, &strike.target)?;
        }
        if ranged.is_some() {
            crate::monk_actions::require_same_plane(&d.class_play, "self", &strike.target)?;
        } else {
            crate::ninja_ghost::require_attack_plane(&d.class_play, &strike.target)?;
        }
        let parse = |text: &str| -> Result<(i64, i64), String> {
            let (n, s) = text.split_once('d').ok_or("Weapon dice unavailable")?;
            let n = n.parse::<i64>().map_err(|_| "Invalid weapon dice")?;
            let s = s.parse::<i64>().map_err(|_| "Invalid weapon die")?;
            if n < 1 || s < 2 || n > 100 || s > 100 {
                return Err("Unsupported weapon dice".into());
            }
            Ok((n, s))
        };
        let unarmed = natural.is_none()
            && (eq.name.eq_ignore_ascii_case("Unarmed Strike")
                || eq
                    .type_tags
                    .iter()
                    .any(|tag| tag.eq_ignore_ascii_case("Unarmed")));
        if crate::monk_actions::stunning_fist_declaration_active(&d.class_play)
            && d.class_play
                .combat
                .tactics
                .stunning_fist
                .as_ref()
                .is_some_and(|pending| pending.target == strike.target)
            && !unarmed
        {
            return Err("The declared Stunning Fist attack must be unarmed".into());
        }
        let snap = self.evaluate(d);
        if !snap.is_available() {
            return Err(snap.diagnostics.join("; "));
        }
        let monk_dice = if unarmed {
            self.monk_unarmed_damage_dice(d, snap.size_rank)?
        } else {
            None
        };
        let (n, sides) = match monk_dice {
            Some(dice) => dice,
            None => parse(eq.damage.as_deref().ok_or("Weapon damage unavailable")?)?,
        };
        if !(n..=n * sides).contains(&strike.weapon_dice_roll) || !(1..=20).contains(&strike.roll) {
            return Err(format!(
                "Supply weapon dice total {n}–{} and d20 1–20",
                n * sides
            ));
        }
        let origin = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or("Register self")?;
        if condition(&d.class_play, "self", "fascinated")
            || condition(&d.class_play, "self", "paralyzed")
            || condition(&d.class_play, "self", "panicked")
        {
            return Err("This condition prevents channeling a melee attack".into());
        }
        let actor = d
            .class_play
            .scene
            .actors
            .get(&strike.target)
            .ok_or("Unknown weapon target")?;
        crate::necromancy::require_actor(&d.class_play, &strike.target)?;
        if actor.dead
            || match ranged {
                Some(terms) => {
                    crate::targeting::distance(origin, actor) / terms.range_increment
                        >= terms.maximum_increments
                }
                None => crate::targeting::distance(origin, actor) > origin.touch_reach_feet,
            }
            || !matches!(actor.path, TargetPath::Clear | TargetPath::Obscured)
        {
            return Err("Weapon target blocked, dead or beyond reach".into());
        }
        if condition(&d.class_play, &strike.target, "paralyzed") {
            crate::necromancy::score(&d.class_play, &strike.target, "DEX")?;
        }
        if crate::spirit_form::active(&d.class_play)
            && !crate::spirit_form::incorporeal(&d.class_play, &strike.target)
        {
            return Err("Spirit Form has no Strength against corporeal targets and cannot make this physical weapon attack; use its dedicated spirit touch when supported".into());
        }
        let (invisible_attack, invisible_ac, invisible_denied) = if ranged.is_some() {
            crate::ninja_ghost::invisible_ranged_terms(d, &strike.target)?
        } else {
            crate::ninja_ghost::invisible_melee_terms(d, &strike.target)?
        };
        let lurk_delivery = ranged.is_none() || self.lurk_ranged_delivery(d, &strike.target);
        if ranged.is_some()
            && !lurk_delivery
            && crate::rogue_strike::extra_sneak_dice(&d.class_play) > 0
            && d.class_play.combat.tactics.rogue_sneak_attack.is_some()
        {
            return Err("A pending Additional Sneak Attack declaration cannot be reassigned to ranged delivery without its feat/range eligibility. Clear the precision declaration or explicitly end and redeclare the augment before this attack; no attack committed".into());
        }
        let deceptive_denied =
            lurk_delivery && crate::rogue_strike::lurk_deceptive_denies(d, &strike.target)?;
        let deceptive_ac = if lurk_delivery {
            crate::rogue_strike::lurk_deceptive_ac_delta(
                d,
                &strike.target,
                invisible_denied
                    || ranged.is_none()
                        && crate::feature_resolution::feint_applies(d, &strike.target),
            )?
        } else {
            0
        };
        let ac = d
            .class_play
            .combat
            .tactics
            .actors
            .get(&strike.target)
            .ok_or("Record target normal AC")?
            .armor_class
            - crate::dark_companion::penalty(d, &strike.target)
            + invisible_ac
            + deceptive_ac
            + if ranged.is_none() {
                crate::feature_resolution::feint_ac_delta(d, &strike.target, invisible_denied)?
            } else {
                0
            }
            + ranged.map_or(0, |terms| terms.cover_bonus as i32)
            + self.spirit_circle_recipient_ac_delta(
                d,
                &strike.target,
                self.spirit_shaman_target_eligibility(d, "self", None).ok(),
            )?
            + stunned_ac_delta(&d.class_play, &strike.target)?
            + helpless_ac_delta(&d.class_play, &strike.target)?
            + blinded_ac_delta(&d.class_play, &strike.target)?
            + prone_ac_delta(&d.class_play, &strike.target, ranged.is_none())
            + crate::necromancy::ability_delta(&d.class_play, &strike.target, "DEX")?
            + self.inspire_heroics_ac_bonus(
                d,
                &strike.target,
                if ranged.is_some() {
                    deceptive_denied || invisible_denied
                } else {
                    deceptive_denied
                        || invisible_denied
                        || crate::feature_resolution::feint_applies(d, &strike.target)
                },
            );
        let masterwork = setup.masterwork || matches!(setup.material, WeaponMaterial::Adamantine);
        let effects = self.apply_effects(d);
        let normalized = |s: &str| s.trim().to_ascii_lowercase().replace(' ', "_");
        let proficient = ranged.is_some()
            && d.level_in_class("Ninja") > 0
            && eq.name.eq_ignore_ascii_case("Shuriken")
            || natural.is_some()
            || effects
                .weapon_proficiencies
                .contains(&normalized(eq.proficiency.as_deref().unwrap_or(&eq.name)))
            || effects.weapon_proficiencies.contains(&normalized(&eq.name));
        let global_attack: [&str; 5] = [
            "ALL",
            "COMBAT.TOHIT",
            if ranged.is_some() {
                "COMBAT.TOHIT.RANGED"
            } else {
                "COMBAT.TOHIT.MELEE"
            },
            "TOHIT",
            if ranged.is_some() {
                "TOHIT.RANGED"
            } else {
                "TOHIT.MELEE"
            },
        ];
        let attack_bonus: i32 = global_attack
            .iter()
            .map(|key| snap.attack_bonuses.get(*key).copied().unwrap_or(0))
            .sum();
        let point_blank = if ranged.is_some()
            && crate::targeting::distance(origin, actor) <= 30
            && self.pack().entities.iter().any(|entity| {
                entity.name.eq_ignore_ascii_case("Point Blank Shot")
                    && crate::effects::ability_matches_draft(self.pack(), d, entity)
            }) {
            1
        } else {
            0
        };
        let native_focus_matches = self.favored_soul_weapon_focus_levels().iter().any(|slot| {
            d.class_play
                .divine
                .favored_soul_weapon_feats
                .get(slot)
                .is_some_and(|record| {
                    record.weapon.eq_ignore_ascii_case(&eq.name)
                        || eq
                            .proficiency
                            .as_ref()
                            .is_some_and(|name| name.eq_ignore_ascii_case(&record.weapon))
                })
        });
        let ranged_weapon_focus = if ranged.is_some() && native_focus_matches {
            self.favored_soul_weapon_focus_bonus(d, eq, snap.base_attack_bonus)
        } else if ranged.is_some() {
            snap.attack_bonuses
                .get(&format!("WEAPONPROF={}.TOHIT", eq.name))
                .copied()
                .unwrap_or_else(|| {
                    i32::from(
                        snap.choice_bindings
                            .get("weapon_focus")
                            .is_some_and(|choices| {
                                choices
                                    .iter()
                                    .any(|choice| choice.trim().eq_ignore_ascii_case(&eq.name))
                            })
                            && self.pack().entities.iter().any(|entity| {
                                entity.name.eq_ignore_ascii_case("Weapon Focus")
                                    && crate::effects::ability_matches_draft(self.pack(), d, entity)
                            }),
                    )
                })
        } else {
            0
        };
        let courage =
            crate::bard::courage_bonus(d, "self").max(crate::divine_mind::basic_aura_bonus(
                d,
                "self",
                pcgen_core::magic::DivineMindAura::Attack,
            ));
        let target_attack = snap
            .attack_bonuses
            .get(&format!("TARGET.{}.TOHIT.MORALE", strike.target))
            .copied()
            .unwrap_or(0)
            .max(courage);
        let target_damage = snap
            .attack_bonuses
            .get(&format!("TARGET.{}.DAMAGE.MORALE", strike.target))
            .copied()
            .unwrap_or(0)
            .max(courage);
        let smiting = ranged.is_none()
            && d.class_play.divine.pending_smite_target.as_deref() == Some(strike.target.as_str());
        let paladin_level = d.level_in_class("Paladin");
        let smite_effective = if smiting {
            crate::spellthief::require_supernatural_use(d, "self")?;
            if paladin_level == 0 || !crate::paladin::active(d) {
                return Err("Smite Evil is no longer available".into());
            }
            if d.class_play
                .scene
                .resources
                .daily
                .get("paladin_smite_evil")
                .copied()
                .unwrap_or(0)
                >= (1 + paladin_level / 5).min(5)
            {
                return Err("No Smite Evil uses remain".into());
            }
            *d.class_play
                .scene
                .actor_evil
                .get(&strike.target)
                .ok_or("Target evil alignment is unknown")?
        } else {
            false
        };
        let smite_attack = if smite_effective {
            ((*snap.stats.get("CHA").ok_or("Charisma unavailable")? - 10).div_euclid(2)).max(0)
        } else {
            0
        };
        let smite_damage = if smite_effective {
            self.devoted_smite_damage_level(d)
        } else {
            0
        };
        let flank_delta = if ranged.is_none() {
            crate::swashbuckler::melee_flank_delta(d, &strike.target)?
        } else {
            0
        };
        let ascetic_bonus = if unarmed {
            self.ascetic_mage_strike_bonus(d)
        } else {
            0
        };
        let kiai_bonus = crate::samurai::kiai_bonus(d);
        let finesse_delta = if ranged.is_none() {
            crate::weapon_finesse::attack_delta(d, &snap, eq, natural.is_some())?
        } else {
            0
        };
        let (power_penalty, power_damage) = if ranged.is_none() {
            crate::object_sunder::power_attack_modifiers(
                self,
                d,
                &snap,
                eq,
                setup.two_handed && !manufactured_off_hand,
                natural.is_some(),
            )
        } else {
            (0, 0)
        };
        let ranged_penalty = if let Some(terms) = ranged {
            let precise = self.pack().entities.iter().any(|entity| {
                entity.name.eq_ignore_ascii_case("Precise Shot")
                    && crate::effects::ability_matches_draft(self.pack(), d, entity)
            });
            (crate::targeting::distance(origin, actor) / terms.range_increment * 2) as i32
                + if terms.target_in_melee && !precise {
                    4
                } else {
                    0
                }
        } else {
            0
        };
        let bonus = crate::divine_mind::justice_attack_bonus(d, "self", &strike.target)
            + finesse_delta
            + kiai_bonus
            + ascetic_bonus
            + invisible_attack
            + smite_attack
            + if ranged.is_some() {
                snap.ranged_attack
            } else {
                snap.melee_attack
            }
            + attack_bonus
            + target_attack
            + flank_delta
            + point_blank
            + ranged_weapon_focus
            - mode_penalty
            - power_penalty
            - ranged_penalty
            + crate::native_charge::attack_bonus(d, &strike.target)
            + crate::feature_resolution::knight_code_delta(d, "self")
            + crate::paladin::mount_death_penalty(d)
            + if natural.is_none() {
                self.knight_lance_focus_bonus(d, &eq.name)
                    .max(if ranged.is_none() {
                        self.favored_soul_weapon_focus_bonus(d, eq, snap.base_attack_bonus)
                    } else {
                        0
                    })
            } else {
                0
            }
            - d.class_play
                .combat
                .tactics
                .flurry
                .as_ref()
                .filter(|round| round.expires > d.class_play.scene.encounter.seconds)
                .map_or(0, |round| round.penalty)
            + crate::bard_greatness::attack_delta(&d.class_play, "self")
            - if proficient { 0 } else { 4 }
            + setup.enhancement.max(u32::from(masterwork)) as i32
            - iterative
            - crate::combat::attack_condition_penalty(&d.class_play, "self")
            - if ranged.is_none() {
                prone_melee_penalty(&d.class_play, "self")
            } else {
                0
            }
            + if ranged.is_none() {
                helpless_melee_bonus(&d.class_play, &strike.target)
            } else {
                0
            };
        let mut facts = vec![format!(
            "{}: {} d20 {} + {bonus} vs normal AC {ac}",
            strike.target, eq.name, strike.roll
        )];
        facts.push(format!("Current Power Attack choice: melee attack -{power_penalty}, eligible physical damage +{power_damage}; no separate action or repeated declaration payment."));
        facts.push(format!("Physical damage mode: {}; conversion attack penalty -{mode_penalty}; Monk unarmed exception {monk_unarmed}.",if nonlethal_weapon {"nonlethal"} else {"lethal"}));
        let force_aura = crate::divine_mind::force_attack_available(d, "self");
        let event = self.record_challenge_attack(d, "self", &strike.target)?;
        let mut state = event.state;
        if lurk_delivery && crate::rogue_strike::lurk_deceptive_active(&d.class_play) {
            facts.push(format!("Deceptive Strike on this attack: Dexterity denied {deceptive_denied}, additional AC adjustment {deceptive_ac}. Current sourced Uncanny Dodge/effective Rogue level applied; other denial sources are not charged twice. The next-attack activation is consumed even on a miss."));
        }
        let fate_attack = if ranged.is_none() {
            self.consume_divine_mind_fate(
                d,
                &mut state,
                "self",
                pcgen_core::magic::FateAuraRoll::MeleeAttack,
                &strike.target,
                strike.roll,
                &format!("melee:{}:{}", d.class_play.revision, strike.target),
                None,
                &mut facts,
            )?
        } else {
            0
        };
        let bonus = bonus + fate_attack + granted_fate;
        if granted_fate > 0 {
            facts.push(format!("Fate granted ability: +{granted_fate} on this attack d20 only. Focus and today's use spent before deriving attack modifiers; confirmation does not inherit this bonus. A miss still spends the use."));
        }
        if ranged.is_none() {
            crate::feature_resolution::consume_feint(&mut state, &strike.target, &mut facts);
        }
        if let Some(sequence) = state
            .combat
            .tactics
            .weapon_finesse_sequences
            .get_mut(&eq.id)
            .filter(|sequence| !sequence.is_empty())
        {
            let choice = sequence.remove(0);
            let remaining = sequence.len();
            facts.push(format!("Ordered weapon ability choice consumed: {}, attack/confirmation delta {finesse_delta}, {remaining} matching attacks remain. Strength-based damage is unchanged.",if choice.is_some() {"DEX"} else {"STR"}));
            if let Some(choice) = choice {
                facts.push(format!(
                    "Actual finesse shield penalty -{}; source: {}",
                    choice.shield_check_penalty, choice.source
                ));
            }
            if remaining == 0 {
                state.combat.tactics.weapon_finesse_sequences.remove(&eq.id);
            }
        } else if let Some(choice) = state.combat.tactics.next_weapon_finesse.remove(&eq.id) {
            facts.push(format!("Weapon Finesse declaration consumed: attack and confirmation delta {finesse_delta}, actual shield check penalty -{}. Strength-based damage remains unchanged. Source: {}",choice.shield_check_penalty,choice.source));
        }
        if state.combat.samurai_kiai_bonus.take().is_some() {
            facts.push(format!("Kiai Smite next attack consumed: +{kiai_bonus} attack and damage; miss also consumes the benefit."));
        }
        state.combat.tactics.pending_charge_attack = None;
        let lucky = state.combat.tactics.next_lucky_attack.take();
        let attack_roll = crate::swashbuckler::lucky_attack_roll(
            d,
            &mut state,
            lucky.as_ref(),
            &strike.target,
            pcgen_core::tactics::LuckyAttackPhase::Attack,
            strike.roll,
            bonus,
            ac,
            &mut facts,
        )?;
        let lurk_extra_sneak = if lurk_delivery && crate::rogue_strike::extra_sneak_dice(&state) > 0
        {
            state.psionics.lurk_extra_sneak.clone()
        } else {
            None
        };
        let lurk_stygian = if ranged.is_none()
            && actor.body != TargetBody::Object
            && crate::lurk_drain::stygian_active(&state)
        {
            state.psionics.lurk_stygian.clone()
        } else {
            None
        };
        let lurk_drain = if ranged.is_none()
            && actor.body != TargetBody::Object
            && crate::lurk_drain::active(&state)
        {
            state.psionics.lurk_power_drain.clone()
        } else {
            None
        };
        let lurk_synaptic = if lurk_delivery
            && actor.body != TargetBody::Object
            && crate::rogue_strike::lurk_synaptic_active(&state)
        {
            state.psionics.lurk_synaptic.clone()
        } else {
            None
        };
        let lurk_stunning = if ranged.is_none()
            && actor.body != TargetBody::Object
            && crate::rogue_strike::lurk_stunning_active(&state)
        {
            state.psionics.lurk_stunning.clone()
        } else {
            None
        };
        let lurk_unfocusing = if ranged.is_none()
            && actor.body != TargetBody::Object
            && crate::rogue_strike::lurk_unfocusing_active(&state)
        {
            state.psionics.lurk_unfocusing.clone()
        } else {
            None
        };
        let lurk_planar = if lurk_delivery
            && actor.body != TargetBody::Object
            && crate::rogue_strike::lurk_planar_active(&state)
        {
            state.psionics.lurk_planar_attack.clone()
        } else {
            None
        };
        let lurk_solid_active = crate::rogue_strike::solid_strike_active(&state);
        let lurk_deceptive = if lurk_delivery {
            state.psionics.lurk_deceptive_strike.clone()
        } else {
            None
        };
        let lurk_sneak_constructs =
            if lurk_delivery && crate::rogue_strike::lurk_sneak_constructs_active(&state) {
                state.psionics.lurk_sneak_constructs.clone()
            } else {
                None
            };
        let lurk_sneak_undead =
            if lurk_delivery && crate::rogue_strike::lurk_sneak_undead_active(&state) {
                state.psionics.lurk_sneak_undead.clone()
            } else {
                None
            };
        let lurk_ghost_touch =
            lurk_delivery && crate::rogue_strike::lurk_ghost_touch_active(&state);
        let lurk_aligned =
            if lurk_delivery && crate::rogue_strike::lurk_aligned_attack_active(&state) {
                state.psionics.lurk_aligned_attack.clone()
            } else {
                None
            };
        let mental_assault = if lurk_delivery && crate::rogue_strike::mental_assault_active(&state)
        {
            state.psionics.lurk_mental_assault.clone()
        } else {
            None
        };
        let lurk_solid = state.psionics.lurk_solid_strike.take();
        crate::object_sunder::note_attack_roll(&mut state);
        if let Some(flank) = if ranged.is_none() {
            state.combat.tactics.next_melee_flank.take()
        } else {
            None
        } {
            facts.push(format!("Queued melee flank {} consumed; attack adjustment {flank_delta}, previously included {}. This same adjustment applies to critical confirmation.",flank.target,flank.included_bonus));
        }
        state.combat.tactics.confusion_opportunity_target = None;
        if ranged.is_none() {
            state.combat.tactics.last_other_melee_damage = None;
        }
        facts.extend(event.facts);
        if ranged.is_none() {
            crate::ninja_ghost::consume_strike(&mut state, &mut facts);
        }
        if actor.body != TargetBody::Object {
            crate::warlock_skill_invocations::break_walk_unseen(&mut state, &mut facts);
        }
        let queued_skirmish = state.combat.tactics.skirmish_strike.take();
        let lurk_solid_damage = lurk_solid
            .as_ref()
            .filter(|_| lurk_delivery && lurk_solid_active)
            .map_or(0, |augment| augment.damage);
        if let Some(augment) = lurk_solid {
            facts.push(format!("Solid Strike's next weapon attack consumed its activation: eligible flat damage {lurk_solid_damage}; originally spent {} PP. An ineligible ranged delivery, expired effect or miss grants no damage and no refund.",augment.power_points));
        }
        let incorporeal_percentile = if ranged.is_none() {
            state.spirit.next_incorporeal_melee.take()
        } else {
            None
        };
        let mut queued_sudden_strike = state.combat.tactics.sudden_strike.take();
        if deceptive_denied {
            if let Some(queued) = queued_sudden_strike
                .as_mut()
                .filter(|q| q.target == strike.target)
            {
                queued.denied_dexterity = true;
            }
        }
        let mut queued_sneak_attack = state.combat.tactics.rogue_sneak_attack.take();
        let queued_eldritch_erosion = state.martial_stealth.eldritch_erosion_attack.take();
        let queued_hinder = state.martial_stealth.hinder_attack.take();
        let queued_dazzling = state.martial_stealth.dazzling_strike_attack.take();
        let queued_ring = state.martial_stealth.ring_the_ear_attack.take();
        let queued_painful = state.martial_stealth.painful_strike_attack.take();
        let queued_weaken = state.martial_stealth.weaken_heart_attack.take();
        let queued_lacerate = state.martial_stealth.lacerate_attack.take();
        let queued_burning_link = state.martial_stealth.burning_link_attack.take();
        let queued_spell_theft = state.combat.tactics.steal_spell_attack.take();
        let queued_energy_theft = state.combat.tactics.steal_energy_attack.take();
        let queued_sr_theft = state.combat.tactics.steal_sr_attack.take();
        let queued_sla_theft = state.combat.tactics.steal_sla_attack.take();
        let queued_effect_theft = state.combat.tactics.steal_effect_attack.take();
        state.martial_stealth.cursed_blow_opportunity = None;
        let queued_hamper_magic = state.martial_stealth.hamper_magic_attack.take();
        let poison_reflex = state.combat.tactics.next_poison_attack_reflex.take();
        if attack_roll == 1
            && natural.is_none()
            && state
                .combat
                .tactics
                .weapon_poisons
                .contains_key(&setup.equipment)
        {
            let roll = poison_reflex.filter(|roll| (1..=20).contains(roll)).ok_or(
                "Queue the poisoned natural-1 attack's Reflex d20 before resolving this attack",
            )?;
            let bonus =
                self.effective_save_bonus(d, "self", pcgen_core::magic::SaveKind::Reflex)?;
            let avoided =
                crate::feature_resolution::saving_throw_succeeds(d, "self", roll, bonus, 15);
            facts.push(format!("Poisoned natural-1 attack: Reflex {roll} + {bonus} vs DC 15; self-exposure avoided {avoided}. Ninja application safety does not waive this check."));
            if !avoided {
                let poison = state
                    .combat
                    .tactics
                    .weapon_poisons
                    .remove(&setup.equipment)
                    .ok_or("Weapon poison unavailable")?;
                crate::poison_use::expose(
                    &mut state,
                    poison,
                    "self",
                    "Accidental exposure on a natural-1 poisoned weapon attack",
                );
            }
        }
        crate::bard::break_fascination(&mut state, &strike.target, &mut facts);
        let inquisitor_save = if smiting {
            state.combat.tactics.devoted_inquisitor_save.take()
        } else {
            None
        };
        if smiting {
            *state
                .scene
                .resources
                .daily
                .entry("paladin_smite_evil".into())
                .or_default() += 1;
            state.divine.pending_smite_target = None;
            facts.push(format!(
                "Smite Evil consumed: attack +{smite_attack}, damage +{smite_damage}"
            ));
        }

        let attack_hit = attack_roll != 1
            && (attack_roll == 20 || attack_roll as i64 + i64::from(bonus) >= i64::from(ac));
        let blind_miss = if let Some(terms) = ranged {
            let ignore_visual =
                lurk_delivery && crate::rogue_strike::lurk_ignore_concealment_active(&d.class_play);
            let chance = ranged_concealment_with_lurk(
                self,
                d,
                &strike.target,
                terms.visual_concealment,
                terms.nonvisual_concealment,
                ignore_visual,
                &mut facts,
            )?;
            attack_hit
                && chance > 0
                && terms
                    .concealment_die
                    .ok_or("Supply an independent ranged concealment percentile")?
                    <= chance
        } else {
            blind_melee_missed(self, d, &mut state, &strike.target, attack_hit, &mut facts)?
        };
        let target_incorporeal = crate::spirit_form::incorporeal(&d.class_play, &strike.target);
        let ghost_strike = ranged.is_none() && crate::ninja_ghost::strike_active(&d.class_play);
        let ghost_touch = lurk_ghost_touch
            || ranged.is_none()
                && natural.is_none()
                && crate::spirit_shaman::ghost_touch_weapon(d, &setup.equipment);
        let source_incorporeal = crate::spirit_form::incorporeal(&d.class_play, "self");
        let magical_weapon = setup.enhancement > 0;
        let incorporeal_miss = if attack_hit
            && !blind_miss
            && target_incorporeal
            && !source_incorporeal
            && !ghost_strike
            && !ghost_touch
            && !crate::spirit_shaman::weakened(&d.class_play, &strike.target)
        {
            if !magical_weapon {
                facts.push("Incorporeal target is immune to this nonmagical physical weapon; no weapon/spell contact is delivered.".into());
                true
            } else if force_aura {
                facts.push("Force aura next-attack grant negates this hit's incorporeal 50% damage-ignore; normal concealment remains separate.".into());
                false
            } else {
                let die = if let Some(terms) = ranged {
                    terms
                        .incorporeal_die
                        .ok_or("Supply a separate ranged incorporeal percentile")?
                } else {
                    incorporeal_percentile
                        .filter(|(target, seconds, _)| {
                            target == &strike.target
                                && *seconds == d.class_play.scene.encounter.seconds
                        })
                        .ok_or(
                            "Queue a separate current melee incorporeal damage-ignore percentile",
                        )?
                        .2
                };
                let ignored = die <= 50;
                facts.push(format!("Separate incorporeal damage-ignore percentile {die}: ignored {ignored}. Concealment and Blind-Fight are independent."));
                ignored
            }
        } else {
            false
        };
        if target_incorporeal && ghost_touch {
            facts.push("Source-qualified ghost touch applies to this eligible weapon attack; ordinary incorporeal weapon immunity/damage-ignore do not apply. No magic enhancement or unrelated DR bypass is added.".into());
        }
        if !attack_hit || blind_miss || incorporeal_miss {
            self.resolve_stunning_fist(
                d,
                &mut state,
                &strike.target,
                false,
                unarmed,
                false,
                &mut facts,
            )?;
            crate::monk_actions::resolve_declared_blow(
                &mut state,
                d.level_in_class("Monk"),
                &strike.target,
                false,
                &mut facts,
            )?;
            facts.push("Weapon missed; no spell delivery".into());
            return Ok((state, false, facts));
        }
        let threat = 21 - eq.crit_range.ok_or("Weapon critical range unavailable")?;
        let mult = eq
            .crit_mult
            .as_deref()
            .ok_or("Critical multiplier unavailable")?
            .trim_start_matches('x')
            .parse::<i64>()
            .map_err(|_| "Invalid critical multiplier")?;
        let critical = if attack_roll as i32 >= threat
            && !immune(&state, &strike.target, BodyImmunity::CriticalHits)
            && (!target_incorporeal || ghost_strike)
        {
            let die = strike
                .confirmation_roll
                .filter(|n| (1..=20).contains(n))
                .ok_or("Weapon threat requires confirmation d20")?;
            let fate_confirmation = if ranged.is_none() {
                self.consume_divine_mind_fate(
                    d,
                    &mut state,
                    "self",
                    pcgen_core::magic::FateAuraRoll::MeleeConfirmation,
                    &strike.target,
                    die,
                    &format!(
                        "melee-confirmation:{}:{}",
                        d.class_play.revision, strike.target
                    ),
                    None,
                    &mut facts,
                )?
            } else {
                0
            };
            let confirmation_bonus = bonus - fate_attack - granted_fate
                + fate_confirmation
                + crate::divine_mind::critical_confirmation_bonus(d, "self", &mut facts);
            let die = crate::swashbuckler::lucky_attack_roll(
                d,
                &mut state,
                lucky.as_ref(),
                &strike.target,
                pcgen_core::tactics::LuckyAttackPhase::Confirmation,
                die,
                confirmation_bonus,
                ac,
                &mut facts,
            )?;
            die == 20 || die != 1 && die as i64 + i64::from(confirmation_bonus) >= i64::from(ac)
        } else {
            false
        };
        let rolled = if critical {
            strike
                .critical_dice_roll
                .filter(|r| (n * mult..=n * sides * mult).contains(r))
                .ok_or("Confirmed critical requires the full multiplied weapon dice total")?
        } else {
            strike.weapon_dice_roll
        };
        let strength = (*snap.stats.get("STR").ok_or("STR unavailable")? - 10).div_euclid(2);
        let str_damage = if let Some((primary, sole_weapon)) = natural {
            if strength <= 0 {
                strength
            } else if !primary {
                strength / 2
            } else if sole_weapon {
                strength * 3 / 2
            } else {
                strength
            }
        } else if manufactured_off_hand && strength > 0 {
            strength / 2
        } else if setup.two_handed
            && !unarmed
            && !flurry_attack
            && strength > 0
            && !eq
                .wield
                .as_deref()
                .is_some_and(|w| w.eq_ignore_ascii_case("Light"))
        {
            strength * 3 / 2
        } else {
            strength
        };
        let mut traits = BTreeSet::new();
        if let Some(augment) = lurk_aligned {
            let alignment = match augment.alignment.as_str() {
                "good" => WeaponTrait::Good,
                "evil" => WeaponTrait::Evil,
                _ => return Err("Invalid imported Lurk Aligned Attack choice".into()),
            };
            traits.insert(alignment);
            facts.push(format!("Lurk Aligned Attack: {:?} for this attack's damage reduction only; activation alignment {}, source {}.",alignment,augment.owner_alignment,augment.source));
        }
        for (tag, kind) in [
            ("Bludgeoning", WeaponTrait::Bludgeoning),
            ("Piercing", WeaponTrait::Piercing),
            ("Slashing", WeaponTrait::Slashing),
        ] {
            if eq.type_tags.iter().any(|t| t.eq_ignore_ascii_case(tag)) {
                traits.insert(kind);
            }
        }
        if traits.is_empty() {
            return Err("RAW physical weapon damage types unavailable".into());
        }
        let aura_traits = crate::divine_mind::weapon_aura_traits(d, "self");
        if !aura_traits.is_empty() {
            facts.push(format!("Divine Mind weapon aura: DR bypass traits {aura_traits:?}; no item enhancement, attack bonus or extra damage granted."));
            traits.extend(aura_traits);
        }
        if setup.enhancement >= 1 {
            traits.insert(WeaponTrait::Magic);
        }
        if setup.enhancement >= 6 {
            traits.insert(WeaponTrait::Epic);
        }
        if unarmed {
            if monk_dice.is_some() {
                facts.push(format!(
                    "Monk unarmed damage: {n}d{sides}, full Strength modifier"
                ));
            }
            let ki = self.monk_ki_strike_traits(d);
            if !ki.is_empty() {
                traits.extend(ki);
                facts.push(
                    "Ki Strike applies to this unarmed attack's damage-reduction bypass.".into(),
                );
            }
        }
        traits.extend(setup.alignments.iter().copied());
        match setup.material {
            WeaponMaterial::Silver => {
                traits.insert(WeaponTrait::Silver);
            }
            WeaponMaterial::ColdIron => {
                traits.insert(WeaponTrait::ColdIron);
            }
            WeaponMaterial::Adamantine => {
                traits.insert(WeaponTrait::Adamantine);
            }
            _ => {}
        }
        let silver = i64::from(
            setup.material == WeaponMaterial::Silver
                && (traits.contains(&WeaponTrait::Slashing)
                    || traits.contains(&WeaponTrait::Piercing)),
        );
        let favored_enemy = self.favored_enemy_weapon_damage_bonus(
            d,
            &pcgen_core::favored_enemy::EnemyIdentity {
                creature_type: actor.creature_type.clone(),
                subtypes: d
                    .class_play
                    .scene
                    .actor_subtypes
                    .get(&strike.target)
                    .cloned()
                    .unwrap_or_default(),
            },
        )?;
        if favored_enemy != 0 {
            facts.push(format!("Favored enemy weapon damage +{favored_enemy}"));
        }
        let multiplier = if critical { mult } else { 1 };
        let skirmish = if let Some(queued) = queued_skirmish
            .as_ref()
            .filter(|queued| queued.target == strike.target)
        {
            crate::scout::skirmish_damage(d, &snap.equipment, queued)?
        } else {
            0
        };
        if queued_skirmish.is_some() {
            facts.push(format!("Skirmish extra damage {skirmish}; queued attack consumed. Extra dice are not multiplied by critical hits."));
        }
        let sudden_strike = if let Some(queued) = queued_sudden_strike
            .as_ref()
            .filter(|queued| queued.target == strike.target)
        {
            if nonlethal_weapon {
                0
            } else if let Some(terms) = ranged {
                let total = crate::ninja::ranged_sudden_strike_damage(d, queued)?;
                if terms.sudden_strike_cost == 0 {
                    total
                } else if !(1..=3).contains(&terms.sudden_strike_cost)
                    || terms.sudden_strike_cost as usize >= queued.dice.len()
                {
                    return Err("Invalid distinct Sudden Strike dice payment".into());
                } else if total == 0 {
                    0
                } else {
                    total
                        - queued
                            .dice
                            .iter()
                            .take(terms.sudden_strike_cost as usize)
                            .map(|die| i64::from(*die))
                            .sum::<i64>()
                }
            } else {
                crate::ninja::sudden_strike_damage(d, queued)?
            }
        } else {
            0
        };
        if queued_sudden_strike.is_some() {
            facts.push(format!("Sudden Strike extra damage {sudden_strike}; one queued attack consumed. Flanking alone never qualifies; extra dice do not multiply on a critical."));
        }
        let mut precision_context = d.clone();
        precision_context.class_play = state.clone();
        precision_context.class_play.psionics.lurk_deceptive_strike = lurk_deceptive;
        precision_context.class_play.psionics.lurk_sneak_constructs = lurk_sneak_constructs;
        precision_context.class_play.psionics.lurk_sneak_undead = lurk_sneak_undead;
        precision_context.class_play.psionics.lurk_extra_sneak = lurk_extra_sneak;
        if !crate::psionic_focus::focused(&state) {
            if let Some(queued) = queued_sneak_attack.as_mut() {
                queued
                    .dice
                    .truncate(crate::rogue_strike::native_sneak_dice(&precision_context) as usize);
            }
        }
        if let Some(terms) = ranged {
            if let Some(queued) = queued_sneak_attack.as_mut() {
                queued.target_has_concealment |= terms.visual_concealment > 0;
            }
        }
        let sneak_attack = if let Some(queued) = queued_sneak_attack
            .as_ref()
            .filter(|queued| queued.target == strike.target)
        {
            let supported_nonlethal = eq.name.eq_ignore_ascii_case("Sap")
                || eq.name.eq_ignore_ascii_case("Sap (Blackjack)")
                || eq.name.eq_ignore_ascii_case("Unarmed Strike")
                || eq
                    .type_tags
                    .iter()
                    .any(|tag| tag.eq_ignore_ascii_case("Unarmed"));
            if nonlethal_weapon
                && (!supported_nonlethal
                    || !default_nonlethal && !monk_unarmed
                    || immune(&state, &strike.target, BodyImmunity::NonlethalDamage))
            {
                0
            } else {
                crate::rogue_strike::sneak_damage_for_delivery(
                    &precision_context,
                    queued,
                    ranged.is_some(),
                )?
            }
        } else {
            0
        };
        if queued_sneak_attack.is_some() {
            facts.push(format!("Rogue Sneak Attack extra damage {sneak_attack}; one queued attack consumed. Dice stack with qualifying Sudden Strike and do not multiply on criticals. Native nonlethal Sap/Unarmed attacks apply their eligible Sneak Attack dice to nonlethal damage; other weapon conversions require separate rules."));
        }
        let qualified_sneak_attack = sneak_attack;
        let mut sneak_dice_forgone = 0usize;
        let sneak_attack = if let Some(theft) = queued_spell_theft.as_ref().filter(|theft| {
            theft.target == strike.target
                && sneak_attack > 0
                && !d
                    .class_play
                    .combat
                    .tactics
                    .spellthief_supernatural_suppressed
        }) {
            let forgone = queued_sneak_attack
                .as_ref()
                .and_then(|sneak| sneak.dice.first())
                .copied()
                .ok_or("Steal Spell requires a Sneak Attack die to forgo")?;
            let mut working = d.clone();
            working.class_play = state.clone();
            let transfer = self.steal_hostile_spell(&working, theft)?;
            state = transfer.state;
            facts.extend(transfer.facts);
            sneak_dice_forgone += 1;
            facts.push(format!("Steal Spell forgoes the first Sneak Attack d6 result {forgone}; theft itself adds no action or save. Any elected Spelleater consumption spends its separate swift action. Resource theft resolves from the qualifying hit, independently of physical DR."));
            sneak_attack - i64::from(forgone)
        } else {
            sneak_attack
        };
        let sneak_attack = if let Some(theft) = queued_energy_theft.as_ref().filter(|theft| {
            theft.target == strike.target
                && qualified_sneak_attack > 0
                && !d
                    .class_play
                    .combat
                    .tactics
                    .spellthief_supernatural_suppressed
        }) {
            let forgone=queued_sneak_attack.as_ref().and_then(|sneak|sneak.dice.get(sneak_dice_forgone)).copied().ok_or("Each declared theft requires a separate Sneak Attack d6; not enough dice remain")?;
            let mut working = d.clone();
            working.class_play = state.clone();
            let transfer = self.steal_hostile_energy_resistance(&working, theft)?;
            state = transfer.state;
            facts.extend(transfer.facts);
            facts.push(format!("Energy theft forgoes Sneak Attack d6 #{} result {forgone}; no additional action or save, and no additional physical damage requirement.",sneak_dice_forgone+1));
            sneak_dice_forgone += 1;
            sneak_attack - i64::from(forgone)
        } else {
            sneak_attack
        };
        let sneak_attack = if let Some(theft) = queued_sr_theft.as_ref().filter(|theft| {
            theft.target == strike.target
                && qualified_sneak_attack > 0
                && !d
                    .class_play
                    .combat
                    .tactics
                    .spellthief_supernatural_suppressed
        }) {
            let dice=queued_sneak_attack.as_ref().and_then(|sneak|sneak.dice.get(sneak_dice_forgone..sneak_dice_forgone+3)).ok_or("SR theft needs three separate Sneak Attack dice after other theft substitutions")?;
            let forgone = dice.iter().map(|die| i64::from(*die)).sum::<i64>();
            let mut working = d.clone();
            working.class_play = state.clone();
            let transfer = self.steal_hostile_spell_resistance(&working, theft)?;
            state = transfer.state;
            facts.extend(transfer.facts);
            facts.push(format!("SR theft forgoes three Sneak Attack d6, total {forgone}; no extra action or save. Other substitutions use different dice."));
            sneak_dice_forgone += 3;
            sneak_attack - forgone
        } else {
            sneak_attack
        };
        let sneak_attack = if let Some(theft) = queued_sla_theft.as_ref().filter(|theft| {
            theft.target == strike.target
                && qualified_sneak_attack > 0
                && !d
                    .class_play
                    .combat
                    .tactics
                    .spellthief_supernatural_suppressed
        }) {
            let forgone = queued_sneak_attack
                .as_ref()
                .and_then(|sneak| sneak.dice.get(sneak_dice_forgone))
                .copied()
                .ok_or("SLA theft needs a separate Sneak Attack d6 after other substitutions")?;
            let mut working = d.clone();
            working.class_play = state.clone();
            let transfer = self.steal_hostile_spell_like(&working, theft)?;
            state = transfer.state;
            facts.extend(transfer.facts);
            facts.push(format!("SLA theft forgoes Sneak Attack d6 #{} result {forgone}; theft itself adds no action or save, and no additional physical damage requirement. Any elected Spelleater consumption spends its separate swift action.",sneak_dice_forgone+1));
            sneak_dice_forgone += 1;
            sneak_attack - i64::from(forgone)
        } else {
            sneak_attack
        };
        let sneak_attack = if let Some(theft) = queued_effect_theft.as_ref().filter(|theft| {
            theft.target == strike.target
                && qualified_sneak_attack > 0
                && !d
                    .class_play
                    .combat
                    .tactics
                    .spellthief_supernatural_suppressed
        }) {
            let forgone = queued_sneak_attack
                .as_ref()
                .and_then(|sneak| sneak.dice.get(sneak_dice_forgone))
                .copied()
                .ok_or(
                    "Spell-effect theft needs a distinct Sneak Attack d6 after other substitutions",
                )?;
            let mut working = d.clone();
            working.class_play = state.clone();
            let transfer = self.steal_hostile_spell_effect(&working, theft)?;
            state = transfer.state;
            facts.extend(transfer.facts);
            facts.push(format!("Spell-effect theft forgoes Sneak Attack d6 #{} result {forgone}; successful-hit substitution with no additional action or save.",sneak_dice_forgone+1));
            sneak_dice_forgone += 1;
            sneak_attack - i64::from(forgone)
        } else {
            sneak_attack
        };
        let sneak_attack = if let Some(hamper) = queued_hamper_magic
            .as_ref()
            .filter(|request| request.target == strike.target && qualified_sneak_attack > 0)
        {
            let level = d.level_in_class("Spellthief");
            if level < 3
                || !d
                    .spellthief_substitutions
                    .contains(&pcgen_core::spelltheft::SpellthiefSubstitution::HamperMagic)
            {
                return Err("Hamper Magic replacement is no longer available".into());
            }
            if state
                .martial_stealth
                .hampered_magic
                .get(&strike.target)
                .is_some_and(|effect| effect.expires > state.scene.encounter.seconds)
            {
                return Err("Resolve overlapping Hamper Magic externally before applying another native effect".into());
            }
            let end = sneak_dice_forgone
                .checked_add(hamper.dice_forgone as usize)
                .ok_or("Forgone dice overflow")?;
            let dice = queued_sneak_attack
                .as_ref()
                .and_then(|sneak| sneak.dice.get(sneak_dice_forgone..end))
                .ok_or("Hamper Magic needs distinct Sneak Attack dice after other substitutions")?;
            let forgone = dice.iter().map(|die| i64::from(*die)).sum::<i64>();
            let charisma =
                (*snap.stats.get("CHA").ok_or("Charisma unavailable")? - 10).div_euclid(2);
            let dc = 10i64 + i64::from(charisma) + i64::from(level / 2);
            let mut saving_context = d.clone();
            saving_context.class_play = state.clone();
            let will_bonus = self.effective_save_bonus(
                &saving_context,
                &strike.target,
                pcgen_core::magic::SaveKind::Will,
            )?;
            let saved = crate::feature_resolution::saving_throw_succeeds(
                &saving_context,
                &strike.target,
                hamper.will_die,
                will_bonus,
                dc,
            );
            let expires = state
                .scene
                .encounter
                .seconds
                .checked_add(u64::from(level) * 6)
                .ok_or("Hamper Magic duration overflow")?;
            state.martial_stealth.hampered_magic.insert(
                strike.target.clone(),
                pcgen_core::spelltheft::HamperMagicEffect {
                    caster_level_reduction: level / 3,
                    supernatural_blocked: !saved,
                    expires,
                    adjudication: hamper.adjudication.clone(),
                },
            );
            self.reopen_class_immune_stench(d, &mut state)?;
            facts.push(format!("Hamper Magic forgoes {}d6 ({forgone} damage): spell/SLA caster level -{} until second {expires}; Will {}+{will_bonus} vs DC {dc}, saved {saved}; supernatural use blocked {}. Type/SR adjudication: {}.",hamper.dice_forgone,level/3,hamper.will_die,!saved,hamper.adjudication));
            sneak_dice_forgone = end;
            sneak_attack - forgone
        } else {
            sneak_attack
        };
        use pcgen_core::ambush::AmbushPrecisionPool;
        let mut spent_precision = [sneak_dice_forgone, 0usize, 0usize];
        let (mut sneak_attack, mut sudden_strike, mut skirmish) =
            if let Some(declaration) = queued_eldritch_erosion.as_ref() {
                let (remaining, qualified) = match declaration.precision {
                    AmbushPrecisionPool::SneakAttack => (
                        queued_sneak_attack
                            .as_ref()
                            .and_then(|sneak| sneak.dice.get(spent_precision[0]..))
                            .unwrap_or(&[]),
                        qualified_sneak_attack,
                    ),
                    AmbushPrecisionPool::SuddenStrike => (
                        queued_sudden_strike
                            .as_ref()
                            .map(|strike| strike.dice.as_slice())
                            .unwrap_or(&[]),
                        sudden_strike,
                    ),
                    AmbushPrecisionPool::Skirmish => (
                        queued_skirmish
                            .as_ref()
                            .map(|strike| strike.dice.as_slice())
                            .unwrap_or(&[]),
                        skirmish,
                    ),
                };
                let forgone = self.resolve_eldritch_erosion(
                    d,
                    &mut state,
                    declaration,
                    &strike.target,
                    remaining,
                    qualified,
                    &mut facts,
                )?;
                let paid = if forgone > 0 { 2 } else { 0 };
                match declaration.precision {
                    AmbushPrecisionPool::SneakAttack => {
                        spent_precision[0] += paid;
                        (sneak_attack - forgone, sudden_strike, skirmish)
                    }
                    AmbushPrecisionPool::SuddenStrike => {
                        spent_precision[1] += paid;
                        (sneak_attack, sudden_strike - forgone, skirmish)
                    }
                    AmbushPrecisionPool::Skirmish => {
                        spent_precision[2] += paid;
                        (sneak_attack, sudden_strike, skirmish - forgone)
                    }
                }
            } else {
                (sneak_attack, sudden_strike, skirmish)
            };
        if let Some(declaration) = queued_hinder.as_ref() {
            let remaining = queued_skirmish
                .as_ref()
                .and_then(|strike| strike.dice.get(spent_precision[2]..))
                .unwrap_or(&[]);
            let forgone = self.resolve_hinder(
                d,
                &mut state,
                declaration,
                &strike.target,
                remaining,
                skirmish,
                &mut facts,
            )?;
            if forgone > 0 {
                spent_precision[2] += 1;
            }
            skirmish -= forgone;
        }
        if let Some(declaration) = queued_dazzling.as_ref() {
            let (remaining, qualified) = match declaration.precision {
                AmbushPrecisionPool::SneakAttack => (
                    queued_sneak_attack
                        .as_ref()
                        .and_then(|strike| strike.dice.get(spent_precision[0]..))
                        .unwrap_or(&[]),
                    sneak_attack,
                ),
                AmbushPrecisionPool::SuddenStrike => (
                    queued_sudden_strike
                        .as_ref()
                        .and_then(|strike| strike.dice.get(spent_precision[1]..))
                        .unwrap_or(&[]),
                    sudden_strike,
                ),
                AmbushPrecisionPool::Skirmish => (
                    queued_skirmish
                        .as_ref()
                        .and_then(|strike| strike.dice.get(spent_precision[2]..))
                        .unwrap_or(&[]),
                    skirmish,
                ),
            };
            let forgone = self.resolve_dazzling_strike(
                d,
                &mut state,
                declaration,
                &strike.target,
                remaining,
                qualified,
                &mut facts,
            )?;
            let paid = if forgone > 0 {
                declaration.dice_forgone as usize
            } else {
                0
            };
            match declaration.precision {
                AmbushPrecisionPool::SneakAttack => {
                    spent_precision[0] += paid;
                    sneak_attack -= forgone;
                }
                AmbushPrecisionPool::SuddenStrike => {
                    spent_precision[1] += paid;
                    sudden_strike -= forgone;
                }
                AmbushPrecisionPool::Skirmish => {
                    spent_precision[2] += paid;
                    skirmish -= forgone;
                }
            }
        }
        if let Some(declaration) = queued_ring.as_ref() {
            let (remaining, qualified) = match declaration.precision {
                AmbushPrecisionPool::SneakAttack => (
                    queued_sneak_attack
                        .as_ref()
                        .and_then(|strike| strike.dice.get(spent_precision[0]..))
                        .unwrap_or(&[]),
                    sneak_attack,
                ),
                AmbushPrecisionPool::SuddenStrike => (
                    queued_sudden_strike
                        .as_ref()
                        .and_then(|strike| strike.dice.get(spent_precision[1]..))
                        .unwrap_or(&[]),
                    sudden_strike,
                ),
                AmbushPrecisionPool::Skirmish => (
                    queued_skirmish
                        .as_ref()
                        .and_then(|strike| strike.dice.get(spent_precision[2]..))
                        .unwrap_or(&[]),
                    skirmish,
                ),
            };
            let forgone = self.resolve_ring_the_ear(
                d,
                &mut state,
                declaration,
                &strike.target,
                remaining,
                qualified,
                unarmed,
                &mut facts,
            )?;
            let paid = usize::from(forgone > 0);
            match declaration.precision {
                AmbushPrecisionPool::SneakAttack => {
                    spent_precision[0] += paid;
                    sneak_attack -= forgone;
                }
                AmbushPrecisionPool::SuddenStrike => {
                    spent_precision[1] += paid;
                    sudden_strike -= forgone;
                }
                AmbushPrecisionPool::Skirmish => {
                    spent_precision[2] += paid;
                    skirmish -= forgone;
                }
            }
        }
        if let Some(declaration) = queued_painful.as_ref() {
            let (remaining, qualified) = match declaration.precision {
                AmbushPrecisionPool::SneakAttack => (
                    queued_sneak_attack
                        .as_ref()
                        .and_then(|strike| strike.dice.get(spent_precision[0]..))
                        .unwrap_or(&[]),
                    sneak_attack,
                ),
                AmbushPrecisionPool::SuddenStrike => (
                    queued_sudden_strike
                        .as_ref()
                        .and_then(|strike| strike.dice.get(spent_precision[1]..))
                        .unwrap_or(&[]),
                    sudden_strike,
                ),
                AmbushPrecisionPool::Skirmish => (
                    queued_skirmish
                        .as_ref()
                        .and_then(|strike| strike.dice.get(spent_precision[2]..))
                        .unwrap_or(&[]),
                    skirmish,
                ),
            };
            let forgone = self.resolve_painful_strike(
                d,
                &mut state,
                declaration,
                &strike.target,
                remaining,
                qualified,
                &mut facts,
            )?;
            let paid = if forgone > 0 { 2 } else { 0 };
            match declaration.precision {
                AmbushPrecisionPool::SneakAttack => {
                    spent_precision[0] += paid;
                    sneak_attack -= forgone;
                }
                AmbushPrecisionPool::SuddenStrike => {
                    spent_precision[1] += paid;
                    sudden_strike -= forgone;
                }
                AmbushPrecisionPool::Skirmish => {
                    spent_precision[2] += paid;
                    skirmish -= forgone;
                }
            }
        }
        let mut lacerate_paid = None;
        if let Some(declaration) = queued_lacerate.as_ref() {
            let (remaining, qualified) = match declaration.precision {
                AmbushPrecisionPool::SneakAttack => (
                    queued_sneak_attack
                        .as_ref()
                        .and_then(|strike| strike.dice.get(spent_precision[0]..))
                        .unwrap_or(&[]),
                    sneak_attack,
                ),
                AmbushPrecisionPool::SuddenStrike => (
                    queued_sudden_strike
                        .as_ref()
                        .and_then(|strike| strike.dice.get(spent_precision[1]..))
                        .unwrap_or(&[]),
                    sudden_strike,
                ),
                AmbushPrecisionPool::Skirmish => (
                    queued_skirmish
                        .as_ref()
                        .and_then(|strike| strike.dice.get(spent_precision[2]..))
                        .unwrap_or(&[]),
                    skirmish,
                ),
            };
            lacerate_paid =
                self.pay_lacerate(d, declaration, &strike.target, remaining, qualified)?;
            if let Some(dice) = lacerate_paid {
                let cost = dice.iter().map(|die| i64::from(*die)).sum::<i64>();
                match declaration.precision {
                    AmbushPrecisionPool::SneakAttack => {
                        spent_precision[0] += 3;
                        sneak_attack -= cost;
                    }
                    AmbushPrecisionPool::SuddenStrike => {
                        spent_precision[1] += 3;
                        sudden_strike -= cost;
                    }
                    AmbushPrecisionPool::Skirmish => {
                        spent_precision[2] += 3;
                        skirmish -= cost;
                    }
                }
                facts.push(format!("Lacerate pays three distinct precision dice {dice:?}; their {cost} damage is removed before target damage and its DC."));
            }
        }
        if let Some(declaration) = queued_weaken.as_ref() {
            let (remaining, qualified) = match declaration.precision {
                AmbushPrecisionPool::SneakAttack => (
                    queued_sneak_attack
                        .as_ref()
                        .and_then(|strike| strike.dice.get(spent_precision[0]..))
                        .unwrap_or(&[]),
                    sneak_attack,
                ),
                AmbushPrecisionPool::SuddenStrike => (
                    queued_sudden_strike
                        .as_ref()
                        .and_then(|strike| strike.dice.get(spent_precision[1]..))
                        .unwrap_or(&[]),
                    sudden_strike,
                ),
                AmbushPrecisionPool::Skirmish => (
                    queued_skirmish
                        .as_ref()
                        .and_then(|strike| strike.dice.get(spent_precision[2]..))
                        .unwrap_or(&[]),
                    skirmish,
                ),
            };
            let forgone = self.resolve_weaken_heart(
                d,
                &mut state,
                declaration,
                &strike.target,
                remaining,
                qualified,
                &mut facts,
            )?;
            let paid = if forgone > 0 { 2 } else { 0 };
            match declaration.precision {
                AmbushPrecisionPool::SneakAttack => {
                    spent_precision[0] += paid;
                    sneak_attack -= forgone;
                }
                AmbushPrecisionPool::SuddenStrike => {
                    spent_precision[1] += paid;
                    sudden_strike -= forgone;
                }
                AmbushPrecisionPool::Skirmish => {
                    spent_precision[2] += paid;
                    skirmish -= forgone;
                }
            }
        }
        let mut burning_link_packet = None;
        if let Some(declaration) = queued_burning_link.as_ref() {
            let (remaining, qualified) = match declaration.precision {
                AmbushPrecisionPool::SneakAttack => (
                    queued_sneak_attack
                        .as_ref()
                        .and_then(|strike| strike.dice.get(spent_precision[0]..))
                        .unwrap_or(&[]),
                    sneak_attack,
                ),
                AmbushPrecisionPool::SuddenStrike => (
                    queued_sudden_strike
                        .as_ref()
                        .and_then(|strike| strike.dice.get(spent_precision[1]..))
                        .unwrap_or(&[]),
                    sudden_strike,
                ),
                AmbushPrecisionPool::Skirmish => (
                    queued_skirmish
                        .as_ref()
                        .and_then(|strike| strike.dice.get(spent_precision[2]..))
                        .unwrap_or(&[]),
                    skirmish,
                ),
            };
            burning_link_packet =
                self.burning_link_packet(d, declaration, &strike.target, remaining, qualified)?;
            if burning_link_packet.is_some() {
                match declaration.precision {
                    AmbushPrecisionPool::SneakAttack => sneak_attack = 0,
                    AmbushPrecisionPool::SuddenStrike => sudden_strike = 0,
                    AmbushPrecisionPool::Skirmish => skirmish = 0,
                }
            }
        }
        let qualified_sneak_attack = if burning_link_packet.is_some()
            && queued_burning_link
                .as_ref()
                .is_some_and(|attack| attack.precision == AmbushPrecisionPool::SneakAttack)
        {
            0
        } else {
            qualified_sneak_attack
        };
        let insightful = crate::swashbuckler::insightful_strike(
            d,
            &snap,
            eq,
            natural.is_some(),
            &strike.target,
        )?;
        let draconic_power = if ranged.is_none() {
            i64::from(crate::dragon_aura::bonus(
                self.pack(),
                d,
                "self",
                pcgen_core::dragon_aura::DraconicAura::Power,
            ))
        } else {
            0
        };
        if insightful > 0 {
            facts.push(format!("Insightful Strike: +{insightful} Intelligence damage with this finesse-eligible weapon, in addition to Strength; ordinary flat-damage critical multiplication applies"));
        }
        let pain_bonus = crate::divine_mind::wounded_weapon_bonus(d, "self", &strike.target)?;
        if pain_bonus > 0 {
            facts.push("Pain and Suffering aura: +1 weapon damage against a foe already below maximum HP before this hit; ordinary flat critical multiplication applies.".into());
        }
        let planar_damage = if let Some(augment) = lurk_planar {
            let roll=augment.roll.as_ref().ok_or("Record Planar Attack target alignment and actual dice before resolving a qualifying hit")?;
            if roll.target != strike.target
                || roll.seconds != state.scene.encounter.seconds
                || roll.source.trim().is_empty()
                || !matches!(roll.alignment.as_str(), "good" | "evil" | "neutral")
            {
                return Err(
                    "Planar Attack target/alignment evidence is stale or belongs to another target"
                        .into(),
                );
            }
            if state
                .scene
                .actor_evil
                .get(&strike.target)
                .is_some_and(|evil| *evil != (roll.alignment == "evil"))
            {
                return Err("Reconcile changed Planar Attack target alignment".into());
            }
            let count = if augment.alignment == roll.alignment {
                2 + augment.power_points
            } else {
                0
            };
            if roll.dice.len() != count as usize
                || roll.dice.iter().any(|die| !(1..=6).contains(die))
            {
                return Err("Planar Attack requires its actual source-allocated d6 results".into());
            }
            let amount = roll.dice.iter().map(|die| i64::from(*die)).sum::<i64>();
            facts.push(format!("Planar Attack: selected {} creatures, actual target {}; {count}d6 totals {amount}. Extra dice do not multiply on a critical; physical DR still applies. Source: {}",augment.alignment,roll.alignment,roll.source));
            amount
        } else {
            0
        };
        let damage = (rolled
            + (i64::from(str_damage)
                + i64::from(power_damage)
                + i64::from(setup.enhancement)
                + i64::from(target_damage)
                + i64::from(point_blank)
                + i64::from(favored_enemy)
                + i64::from(smite_damage)
                + i64::from(ascetic_bonus)
                + i64::from(if natural.is_none() {
                    self.favored_soul_weapon_specialization_bonus(d, eq, snap.base_attack_bonus)
                } else {
                    0
                })
                + i64::from(lurk_solid_damage)
                + i64::from(pain_bonus)
                + draconic_power
                + i64::from(insightful)
                + i64::from(kiai_bonus)
                - i64::from(crate::hexblade::curse_penalty(&d.class_play, "self"))
                + i64::from(crate::paladin::mount_death_penalty(d))
                - silver)
                * multiplier
            - if condition(&state, "self", "sickened") {
                2 * multiplier
            } else {
                0
            })
        .saturating_add(skirmish)
        .saturating_add(sudden_strike)
        .saturating_add(sneak_attack)
        .saturating_add(planar_damage)
        .max(1);
        let mut rules = self.encounter_physical_reductions(d, &strike.target)?;
        let elements = crate::mantle_elements_aura::capture(d, "self", &strike.target)?;
        crate::mantle_elements_aura::apply(
            elements.as_ref(),
            &strike.target,
            &mut rules,
            &mut facts,
        )?;
        let amount = physical_after_dr(&rules, &traits, damage, &mut facts);
        let amount = if nonlethal_weapon
            && immune(&state, &strike.target, BodyImmunity::NonlethalDamage)
        {
            facts.push("Target nonlethal immunity prevents the physical damage event and damage-dependent riders; the weapon hit itself remains a hit.".into());
            0
        } else {
            amount
        };
        if natural.is_none() {
            self.resolve_poisoned_hit(
                &mut state,
                &setup.equipment,
                &strike.target,
                amount,
                &mut facts,
            );
        }
        let mut energy_packets = std::collections::BTreeMap::new();
        if natural.is_none() && !unarmed {
            if let Some((energy, extra)) = crate::divine_mind::weapon_energy(d, "self")? {
                energy_packets.insert(energy, extra);
            }
        }
        if crate::divine_mind::focused_mantle_element(d)
            == Some(pcgen_core::magic::MantleElement::Fire)
        {
            *energy_packets
                .entry(pcgen_core::magic::Energy::Fire)
                .or_insert(0) += 1;
        }
        let mut amount = amount;
        for (energy, extra) in energy_packets {
            if nonlethal_weapon {
                return Err("Lethal mantle energy on a nonlethal weapon strike still requires mixed-damage event integration".into());
            }
            let protections = self.encounter_protections(d, &strike.target)?;
            let extra = crate::encounter_health::energy_after_resistance(
                &protections,
                energy,
                extra,
                &mut facts,
            );
            facts.push(format!("Native mantle {energy:?} packet after resistance {extra}, added after physical DR without critical multiplication; same-type mantle contributions aggregated before resistance"));
            amount = amount
                .checked_add(extra)
                .ok_or("Combined weapon and mantle energy damage overflow")?;
        }
        if amount > 0 {
            if ranged.is_none() {
                state
                    .combat
                    .tactics
                    .wounded_in_melee
                    .insert(strike.target.clone());
            }
            if nonlethal_weapon {
                crate::encounter_health::apply_nonlethal_damage(
                    &mut state,
                    &strike.target,
                    u32::try_from(amount).map_err(|_| "Nonlethal weapon damage overflow")?,
                    &setup.equipment,
                    &mut facts,
                )?;
            } else {
                let fort = self.effective_save_bonus(
                    d,
                    &strike.target,
                    pcgen_core::magic::SaveKind::Fortitude,
                )?;
                crate::encounter_health::apply_damage(
                    self,
                    d,
                    &mut state,
                    &strike.target,
                    amount,
                    strike.spell.massive_roll,
                    fort,
                    &mut facts,
                )?;
            }
        }
        if let (Some(attack), Some((recipient, dice, precision))) =
            (queued_burning_link.as_ref(), burning_link_packet)
        {
            self.apply_burning_link_packet(
                d,
                &mut state,
                attack,
                &recipient,
                dice,
                precision,
                &traits,
                nonlethal_weapon,
                &mut facts,
            )?;
        }
        if smite_effective && qualified_sneak_attack > 0 && self.devoted_inquisitor_available(d) {
            self.resolve_devoted_inquisitor(
                d,
                &mut state,
                &strike.target,
                inquisitor_save.as_ref(),
                &mut facts,
            )?;
        }
        if let (Some(attack), Some(dice)) = (queued_lacerate.as_ref(), lacerate_paid) {
            self.resolve_lacerate_hit(d, &mut state, attack, dice, amount, &mut facts)?;
        }
        self.resolve_crippling_strike(
            d,
            &mut state,
            &strike.target,
            qualified_sneak_attack,
            amount,
            &mut facts,
        )?;
        if let Some(augment) = mental_assault {
            if state
                .scene
                .actors
                .get(&strike.target)
                .is_some_and(|actor| !actor.dead)
            {
                let mental_damage = augment
                    .damage
                    .checked_mul(if critical { 2 } else { 1 })
                    .ok_or("Mental Assault critical ability damage overflow")?;
                crate::ability_damage::apply(
                    d,
                    &mut state,
                    &strike.target,
                    &augment.ability,
                    mental_damage,
                    &mut facts,
                )?;
                facts.push(format!("Mental Assault applied {mental_damage} {} ability damage on the melee hit, critical doubled {critical}, independently of physical DR; {} PP were paid at activation. Source: {}",augment.ability,augment.power_points,augment.source));
            }
        }
        if let Some(augment) = lurk_stygian {
            crate::lurk_drain::resolve_stygian(
                self,
                d,
                &mut state,
                &strike.target,
                &augment,
                &mut facts,
            )?;
        }
        if let Some(augment) = lurk_drain {
            crate::lurk_drain::resolve_hit(
                &mut state,
                &strike.target,
                amount,
                &augment,
                &mut facts,
            )?;
        }
        if let Some(augment) = lurk_synaptic {
            if state
                .scene
                .actors
                .get(&strike.target)
                .is_some_and(|actor| !actor.dead)
            {
                let save = augment.save.ok_or(
                    "Prepare current target Will d20 for Synaptic Disconnect before this hit",
                )?;
                if save.target != strike.target
                    || save.seconds != state.scene.encounter.seconds
                    || !(1..=20).contains(&save.die)
                    || save.source.trim().is_empty()
                {
                    return Err(
                        "Synaptic Disconnect save evidence is stale or belongs to another target"
                            .into(),
                    );
                }
                let dc = 10
                    + (snap
                        .stats
                        .get("INT")
                        .copied()
                        .ok_or("Lurk Intelligence unavailable")?
                        - 10)
                        .div_euclid(2)
                    + i32::try_from(augment.power_points / 2)
                        .map_err(|_| "Synaptic DC overflow")?;
                let mut context = d.clone();
                context.class_play = state.clone();
                let bonus = self.effective_save_bonus(
                    &context,
                    &strike.target,
                    pcgen_core::magic::SaveKind::Will,
                )?;
                let saved = crate::feature_resolution::saving_throw_succeeds(
                    &context,
                    &strike.target,
                    save.die,
                    bonus,
                    i64::from(dc),
                );
                facts.push(format!(
                    "Synaptic Disconnect Will {} + {bonus} vs DC {dc}: saved {saved}. Source: {}",
                    save.die, save.source
                ));
                if !saved {
                    let ends_on_turn = state
                        .combat
                        .tactics
                        .reactive_actions
                        .as_ref()
                        .map(|turn| turn.turn.checked_add(1).ok_or("Synaptic turn overflow"))
                        .transpose()?;
                    state
                        .psionics
                        .synaptic_blocks
                        .push(pcgen_core::class_play::SynapticBlock {
                            target: strike.target.clone(),
                            expires: state
                                .scene
                                .encounter
                                .seconds
                                .checked_add(6)
                                .ok_or("Synaptic expiry overflow")?,
                            ends_on_turn,
                            source: augment.source,
                        });
                }
            }
        }
        if let Some(augment) = lurk_stunning {
            if state
                .scene
                .actors
                .get(&strike.target)
                .is_some_and(|actor| !actor.dead)
            {
                if immune(&state, &strike.target, BodyImmunity::Stunning) {
                    facts.push(
                        "Stunning Attack: target is immune to stunning; activation remains spent."
                            .into(),
                    );
                } else {
                    let save = augment.save.ok_or(
                        "Prepare current target Fortitude d20 for Stunning Attack before this hit",
                    )?;
                    if save.target != strike.target
                        || save.seconds != state.scene.encounter.seconds
                        || !(1..=20).contains(&save.die)
                        || save.source.trim().is_empty()
                    {
                        return Err(
                            "Stunning Attack save evidence is stale or belongs to another target"
                                .into(),
                        );
                    }
                    let dire_stun = self.lurk_dire_stun(d);
                    let rounds = if dire_stun { 2u64 } else { 1u64 };
                    let dc = 10
                        + (snap
                            .stats
                            .get("INT")
                            .copied()
                            .ok_or("Lurk Intelligence unavailable")?
                            - 10)
                            .div_euclid(2)
                        + i32::try_from(augment.power_points / 2)
                            .map_err(|_| "Stunning Attack DC overflow")?
                        + if dire_stun { 2 } else { 0 };
                    let mut context = d.clone();
                    context.class_play = state.clone();
                    let bonus = self.effective_save_bonus(
                        &context,
                        &strike.target,
                        pcgen_core::magic::SaveKind::Fortitude,
                    )?;
                    let saved = crate::feature_resolution::saving_throw_succeeds(
                        &context,
                        &strike.target,
                        save.die,
                        bonus,
                        i64::from(dc),
                    );
                    facts.push(format!("Stunning Attack Fortitude {} + {bonus} vs DC {dc}: saved {saved}; Dire Stun {dire_stun}, duration {rounds} rounds. Source: {}",save.die,save.source));
                    if !saved {
                        let turn = state
                            .combat
                            .tactics
                            .reactive_actions
                            .as_ref()
                            .ok_or("Restore actual turns for Stunning Attack duration")?
                            .turn;
                        state.psionics.lurk_stuns.push(pcgen_core::class_play::StunningFistStun {target:strike.target.clone(),applied_turn:turn,ends_on_turn:turn.checked_add(rounds).ok_or("Stun duration overflow")?,started:state.scene.encounter.seconds,ended:None,source:format!("Lurk Stunning Attack, DC {dc}, Dire Stun {dire_stun}, duration {rounds} rounds: {}",augment.source)});
                        crate::monk_actions::drop_stunned_objects(
                            &mut state,
                            &strike.target,
                            &augment.source,
                            true,
                            &mut facts,
                        );
                    }
                }
            }
        }
        crate::psionic_focus::refresh(&mut state);
        if let Some(augment) = lurk_unfocusing {
            if state
                .scene
                .actors
                .get(&strike.target)
                .is_some_and(|actor| !actor.dead)
            {
                let save=augment.save.ok_or("Record current target focus and Will d20 for Unfocusing Strike before resolving this hit")?;
                if save.target != strike.target
                    || save.seconds != state.scene.encounter.seconds
                    || !(1..=20).contains(&save.die)
                    || save.source.trim().is_empty()
                {
                    return Err(
                        "Unfocusing Strike save evidence is stale or belongs to a different target"
                            .into(),
                    );
                }
                let focused = if strike.target == "self" {
                    crate::psionic_focus::focused(&state)
                } else {
                    let evidence = state
                        .psionics
                        .external_psionic_focus
                        .get(&strike.target)
                        .ok_or("Record actual target focus")?;
                    if evidence.seconds != state.scene.encounter.seconds
                        || evidence.source.trim().is_empty()
                    {
                        return Err("Refresh actual target focus evidence".into());
                    }
                    evidence.focused
                };
                let dc = 10
                    + (snap
                        .stats
                        .get("INT")
                        .copied()
                        .ok_or("Lurk Intelligence unavailable")?
                        - 10)
                        .div_euclid(2)
                    + i32::try_from(augment.power_points / 2)
                        .map_err(|_| "Unfocusing DC overflow")?;
                let mut context = d.clone();
                context.class_play = state.clone();
                let bonus = self.effective_save_bonus(
                    &context,
                    &strike.target,
                    pcgen_core::magic::SaveKind::Will,
                )?;
                let saved = crate::feature_resolution::saving_throw_succeeds(
                    &context,
                    &strike.target,
                    save.die,
                    bonus,
                    i64::from(dc),
                );
                if !saved {
                    if strike.target == "self" {
                        state.psionics.psionic_focus = None;
                    } else if let Some(evidence) = state
                        .psionics
                        .external_psionic_focus
                        .get_mut(&strike.target)
                    {
                        evidence.focused = false;
                        evidence.seconds = state.scene.encounter.seconds;
                        evidence.source = format!("Unfocusing Strike: {}", augment.source);
                    }
                }
                facts.push(format!("Unfocusing Strike Will {} + {bonus} vs DC {dc}: saved {saved}; actual prior focus {focused}, focus lost {}. No PP drained or recovery granted. Source: {}",save.die,!saved && focused,save.source));
            }
        }
        crate::swashbuckler::critical_abilities(
            d,
            &mut state,
            &strike.target,
            critical,
            &mut facts,
        )?;
        crate::monk_actions::resolve_declared_blow(
            &mut state,
            d.level_in_class("Monk"),
            &strike.target,
            amount > 0,
            &mut facts,
        )?;
        self.resolve_stunning_fist(
            d,
            &mut state,
            &strike.target,
            amount > 0,
            unarmed,
            qualified_sneak_attack > 0,
            &mut facts,
        )?;
        if amount > 0
            && sneak_attack > 0
            && d.level_in_class("Spellthief") >= 5
            && d.spellthief_substitutions
                .contains(&pcgen_core::spelltheft::SpellthiefSubstitution::CursedBlow)
        {
            state.martial_stealth.cursed_blow_opportunity =
                Some(pcgen_core::spelltheft::CursedBlowOpportunity {
                    target: strike.target.clone(),
                    seconds: state.scene.encounter.seconds,
                    sneak_damage: sneak_attack,
                    physical_damage: amount,
                    available_revision: state
                        .revision
                        .checked_add(1)
                        .ok_or("Cursed Blow event revision overflow")?,
                });
            facts.push("A native damaging Sneak Attack provides a Cursed Blow follow-up opportunity. No slot has been spent and no curse applied; complete its free-action rider before another committed transition.".into());
        }
        facts.push("Weapon hit; touch-spell resolution is independent of physical DR".into());
        Ok((state, true, facts))
    }
}

fn parse_reduction(raw: &str) -> Result<PhysicalReduction, String> {
    let (amount, bypass) = raw.split_once('/').ok_or("DR must contain amount/bypass")?;
    let amount = amount
        .trim()
        .parse::<u32>()
        .map_err(|_| "Invalid DR amount")?;
    let bypass = bypass.trim().to_ascii_lowercase();
    let mut alternatives = Vec::new();
    if !["-", "—"].contains(&bypass.as_str()) {
        for alternative in bypass.split(" or ") {
            let mut requirements = Vec::new();
            for kind in alternative.split(" and ") {
                requirements.push(match kind.trim() {
                    "magic" => WeaponTrait::Magic,
                    "epic" => WeaponTrait::Epic,
                    "silver" => WeaponTrait::Silver,
                    "cold iron" => WeaponTrait::ColdIron,
                    "adamantine" => WeaponTrait::Adamantine,
                    "good" => WeaponTrait::Good,
                    "evil" => WeaponTrait::Evil,
                    "lawful" => WeaponTrait::Lawful,
                    "chaotic" => WeaponTrait::Chaotic,
                    "bludgeoning" => WeaponTrait::Bludgeoning,
                    "piercing" => WeaponTrait::Piercing,
                    "slashing" => WeaponTrait::Slashing,
                    other => return Err(format!("Unsupported DR bypass: {other}")),
                });
            }
            alternatives.push(requirements);
        }
    }
    Ok(PhysicalReduction {
        amount,
        bypass: alternatives,
    })
}

#[cfg(test)]
mod reduction_tests {
    use super::*;
    #[test]
    fn reductions_use_best_applicable_rule_and_never_negative_damage() {
        let rules = vec![
            parse_reduction("5/-").unwrap(),
            parse_reduction("10/magic").unwrap(),
        ];
        let mut facts = Vec::new();
        assert_eq!(
            physical_after_dr(&rules, &BTreeSet::new(), 12, &mut facts),
            2
        );
        assert_eq!(
            physical_after_dr(&rules, &[WeaponTrait::Magic].into(), 12, &mut facts),
            7
        );
        assert_eq!(
            physical_after_dr(&rules, &BTreeSet::new(), 2, &mut facts),
            0
        );
        let both = vec![parse_reduction("10/silver and good or adamantine").unwrap()];
        assert_eq!(
            physical_after_dr(&both, &[WeaponTrait::Silver].into(), 12, &mut facts),
            2
        );
        assert_eq!(
            physical_after_dr(
                &both,
                &[WeaponTrait::Silver, WeaponTrait::Good].into(),
                12,
                &mut facts
            ),
            12
        );
        assert_eq!(
            physical_after_dr(&both, &[WeaponTrait::Adamantine].into(), 12, &mut facts),
            12
        );
        assert!(parse_reduction("5/unknown").is_err());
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

impl Engine {
    /// One ordinary melee weapon attack. No spell is cast or delivered by this
    /// action; attack modifiers and weapon damage share the combat resolver.
    pub fn melee_weapon_attack(
        &self,
        d: &CharacterDraft,
        strike: &pcgen_core::tactics::MeleeStrike,
    ) -> Result<crate::class_play::PlayResult, String> {
        crate::native_charge::require_attack_action(d)?;
        let mut working = d.clone();
        crate::reactive_actions::spend_standard_action(&mut working.class_play)?;
        let mut result = self.resolve_melee_attack_without_action(&working, strike)?;
        result.facts.push("One standard attack action recorded when actual-turn tracking is active, including a miss.".into());
        Ok(result)
    }
    /// Caller supplies the action/reaction budget. Do not expose this as an
    /// ordinary attack entry point: opportunity attacks spend their own ledger.
    pub(crate) fn resolve_melee_attack_without_action(
        &self,
        d: &CharacterDraft,
        strike: &pcgen_core::tactics::MeleeStrike,
    ) -> Result<crate::class_play::PlayResult, String> {
        let actor = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or("Register self first")?;
        if actor.dead || actor.unconscious || crate::bard::fascinated(d, "self") {
            return Err("A conscious, unfascinated attacker is required".into());
        }
        let (state, hit, mut facts) = self.weapon_hit(d, strike, 0)?;
        facts.push("One melee attack resolved; no spell delivered.".into());
        crate::feature_resolution::finish(state, hit, facts)
    }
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
        crate::feature_resolution::finish(state,true,vec![format!("{target} stood up using its own move action after provoking opportunity reactions were resolved while prone; position unchanged. External actor action availability is a scene fact.")])
    }
}
