//! Native Heal dependency for core divine casting and Favored of the Spirits.
use crate::{
    primitives::{
        pool::{
            clear_condition_timers, close_poison_exposures, has_blocked_disease,
            spell_condition_matches_name, ConditionTimerCleanup,
        },
        sla::validate_target_present,
    },
    EngineError, EngineResult,
};
use pcgen_core::class_play::{ClassPlay, TargetBody};

const HEAL_SPELL_CONDITIONS: &[&str] =
    &["blinded", "confused", "fatigued", "nauseated", "sickened"];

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

pub(crate) fn apply_checked(
    state: &mut ClassPlay,
    target: &str,
    caster_level: u32,
    facts: &mut Vec<String>,
) -> EngineResult<()> {
    let actor = validate_target_present(state, target, "Register actual Heal recipient")?;
    if actor.dead
        || actor.body != TargetBody::Living
        || actor.creature_type.eq_ignore_ascii_case("undead")
    {
        return Err(EngineError::not_implemented(
            "This Heal path requires a surviving living-body recipient; undead Harm inversion, LivingConstruct half-effect and other exceptional bodies remain unimplemented",
        ));
    }
    if caster_level == 0 {
        return Err(EngineError::invalid_input(
            "Heal requires a positive original caster level",
        ));
    }
    if state.scene.encounter.conditions.iter().any(|condition| {
        condition.target == target
            && matches!(
                condition.name.as_str(),
                "feebleminded" | "feeblemind" | "insanity" | "insane"
            )
    }) {
        return Err(EngineError::missing_evidence(
            "Heal's Feeblemind/Insanity restoration needs source-bound mental-score/control data; do not erase a condition flag while leaving its source modifications",
        ));
    }
    if has_blocked_disease(state, target) {
        return Err(EngineError::rule_failure(
            "Resolve the disease's specific cure restriction before Heal; no partial cure/HP commit is allowed",
        ));
    }
    let ability = state.divine.necromancy.actors.get(target).ok_or_else(|| {
        EngineError::missing_evidence(
            "Record recipient ability scores/damage/drain before resolving Heal's ability-damage cure",
        )
    })?;
    let damage = ability
        .damage
        .iter()
        .filter(|(_, amount)| **amount > 0)
        .map(|(key, amount)| (key.clone(), *amount))
        .collect::<std::collections::BTreeMap<_, _>>();
    if !damage.is_empty() {
        crate::ability_damage::restore(state, target, &damage, facts)
            .map_err(EngineError::from_legacy)?;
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
    let (poisons, poison_conditions) = close_poison_exposures(state, target);
    let sensory_conditions = crate::sensory_ambush::end_conditions(
        state,
        target,
        &["dazzled", "deaf", "deafened"],
        "Heal",
    );
    facts.push(format!(
        "Heal ended {sensory_conditions} active source-bound sensory ambush effects."
    ));
    facts.push(format!(
        "Heal ended {poison_conditions} source-bound temporary poison conditions, including effects outside its ordinary named-condition list."
    ));
    state
        .scene
        .encounter
        .conditions
        .retain(|condition| condition.target != target || !cured_condition(&condition.name));
    state.combat.combat_state.effects.retain(|_, effect| {
        effect.target != target
            || !HEAL_SPELL_CONDITIONS
                .iter()
                .any(|name| spell_condition_matches_name(&effect.condition, name))
    });
    clear_condition_timers(
        state,
        target,
        ConditionTimerCleanup {
            clear_stunned: true,
            clear_dazed: true,
            clear_fatigued: true,
            stunned_reason: "Native Heal removed stunned",
            dazed_reason: "Native Heal removed dazed",
        },
    );
    let healing = i64::from(caster_level.min(15)) * 10;
    crate::encounter_health::apply_magical_healing(state, target, healing, false, facts)
        .map_err(EngineError::from_legacy)?;
    facts.push(format!(
        "Heal at CL {caster_level}: {healing} potential HP healing (cap 150), temporary ability damage restored, recognized conditions ended, current diseases {diseases:?} cured and {poisons} poison exposures closed. Poison indices/history retained; no future poison immunity, permanent ability/level drain recovery, negative-level removal, resurrection or lost spell recovery."
    ));
    Ok(())
}

pub(crate) fn apply(
    state: &mut ClassPlay,
    target: &str,
    caster_level: u32,
    facts: &mut Vec<String>,
) -> Result<(), String> {
    apply_checked(state, target, caster_level, facts).map_err(Into::into)
}

#[cfg(test)]
mod tests {
    use super::*;
    use pcgen_core::{
        class_play::{HitPoints, SceneActor},
        necromancy::AfflictedActor,
    };

    #[test]
    fn heal_apply_checked_validates_recipient_blocks_and_heals_living() {
        let mut state = ClassPlay::default();
        let mut facts = Vec::new();
        assert!(matches!(
            apply_checked(&mut state, "ally", 11, &mut facts),
            Err(EngineError::MissingEvidence(_))
        ));

        state.scene.actors.insert(
            "ally".into(),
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
        state.scene.health.insert(
            "ally".into(),
            HitPoints {
                current: 15,
                maximum: 200,
                temporary: 0,
                stable: true,
            },
        );
        state.divine.necromancy.actors.insert(
            "ally".into(),
            AfflictedActor {
                scores: [("STR".into(), 14)].into(),
                ..AfflictedActor::default()
            },
        );
        assert!(matches!(
            apply_checked(&mut state, "ally", 0, &mut facts),
            Err(EngineError::InvalidInput(_))
        ));

        apply_checked(&mut state, "ally", 18, &mut facts).expect("living heal succeeds");
        // CL 18 capped at 15 -> 150 HP healed (15 -> 165).
        assert_eq!(state.scene.health["ally"].current, 165);
    }
}
