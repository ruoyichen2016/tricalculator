//! Native Heal dependency for core divine casting and Favored of the Spirits.
use pcgen_core::{
    class_play::{ClassPlay, TargetBody},
    combat::SpellCondition,
};
fn cured_condition(name: &str) -> bool {
    matches!(
        name,
        "blind"
            | "blinded"
            | "confused"
            | "dazed"
            | "dazzled"
            | "deaf"
            | "deafened"
            | "diseased"
            | "exhausted"
            | "fatigued"
            | "nauseated"
            | "sickened"
            | "stunned"
            | "poisoned"
    )
}
pub(crate) fn apply(
    state: &mut ClassPlay,
    target: &str,
    caster_level: u32,
    facts: &mut Vec<String>,
) -> Result<(), String> {
    let actor = state
        .scene
        .actors
        .get(target)
        .ok_or("Register actual Heal recipient")?;
    if actor.dead
        || actor.body != TargetBody::Living
        || actor.creature_type.eq_ignore_ascii_case("undead")
    {
        return Err("This Heal path requires a surviving living-body recipient; undead Harm inversion, LivingConstruct half-effect and other exceptional bodies remain unimplemented".into());
    }
    if caster_level == 0 {
        return Err("Heal requires a positive original caster level".into());
    }
    if state.scene.encounter.conditions.iter().any(|condition| {
        condition.target == target
            && matches!(
                condition.name.as_str(),
                "feebleminded" | "feeblemind" | "insanity" | "insane"
            )
    }) {
        return Err("Heal's Feeblemind/Insanity restoration needs source-bound mental-score/control data; do not erase a condition flag while leaving its source modifications".into());
    }
    if state.divine.necromancy.diseases.iter().any(|case| {
        case.target == target
            && state
                .scene
                .disease_cure_blocks
                .get(target)
                .is_some_and(|blocks| {
                    blocks
                        .iter()
                        .any(|name| name.eq_ignore_ascii_case(&case.rule.name))
                })
    }) {
        return Err("Resolve the disease's specific cure restriction before Heal; no partial cure/HP commit is allowed".into());
    }
    let ability = state.divine.necromancy.actors.get(target).ok_or(
        "Record recipient ability scores/damage/drain before resolving Heal's ability-damage cure",
    )?;
    let damage = ability
        .damage
        .iter()
        .filter(|(_, amount)| **amount > 0)
        .map(|(key, amount)| (key.clone(), *amount))
        .collect::<std::collections::BTreeMap<_, _>>();
    if !damage.is_empty() {
        crate::ability_damage::restore(state, target, &damage, facts)?;
    }
    // Cure actual current cases/exposures, not future poison or disease immunity.
    let diseases = state
        .divine
        .necromancy
        .diseases
        .iter()
        .filter(|case| case.target == target)
        .map(|case| case.rule.name.clone())
        .collect::<Vec<_>>();
    state
        .divine
        .necromancy
        .diseases
        .retain(|case| case.target != target);
    let mut poisons = 0;
    for (index, exposure) in state.combat.tactics.poison_exposures.iter().enumerate() {
        if exposure.target != target {
            continue;
        }
        let progress = state
            .combat
            .tactics
            .poison_progress
            .entry(index)
            .or_default();
        if !progress.initial_resolved || !progress.secondary_resolved {
            poisons += 1;
        }
        progress.initial_resolved = true;
        progress.secondary_resolved = true;
    }
    let poison_conditions = crate::poison_use::end_temporary_effects(state, target);
    let sensory_conditions = crate::sensory_ambush::end_conditions(
        state,
        target,
        &["dazzled", "deaf", "deafened"],
        "Heal",
    );
    facts.push(format!(
        "Heal ended {sensory_conditions} active source-bound sensory ambush effects."
    ));
    facts.push(format!("Heal ended {poison_conditions} source-bound temporary poison conditions, including effects outside its ordinary named-condition list."));
    state
        .scene
        .encounter
        .conditions
        .retain(|condition| condition.target != target || !cured_condition(&condition.name));
    state.combat.combat_state.effects.retain(|_, effect| {
        effect.target != target
            || !matches!(
                effect.condition,
                SpellCondition::Blinded
                    | SpellCondition::Confused
                    | SpellCondition::Fatigued
                    | SpellCondition::Nauseated
                    | SpellCondition::Sickened
            )
    });
    state.combat.tactics.stunned_until.remove(target);
    state.combat.tactics.dazed_until.remove(target);
    crate::monk_actions::end_stunning_fist_stuns(state, target, "Native Heal removed stunned");
    crate::class_actions::end_devoted_dazes(state, target, "Native Heal removed dazed");
    if target == "self" {
        state.scene.encounter.fatigued = false;
    }
    let healing = i64::from(caster_level.min(15)) * 10;
    crate::encounter_health::apply_magical_healing(state, target, healing, false, facts)?;
    facts.push(format!("Heal at CL {caster_level}: {healing} potential HP healing (cap 150), temporary ability damage restored, recognized conditions ended, current diseases {:?} cured and {poisons} poison exposures closed. Poison indices/history retained; no future poison immunity, permanent ability/level drain recovery, negative-level removal, resurrection or lost spell recovery.",diseases));
    Ok(())
}
