//! Native Heal dependency for core divine casting and Favored of the Spirits.
use crate::{
    primitives::{
        pool::{
            clear_condition_timers, close_poison_exposures, has_blocked_disease,
            spell_condition_matches_name, ConditionTimerCleanup,
        },
        sla::validate_target_present,
    },
    Engine, EngineError, EngineResult,
};
use pcgen_core::{
    class_play::{ClassPlay, TargetBody},
    encounter_ledger::{EncounterLedger, LedgerError},
    mechanisms::{
        ActionEconomyCost, ActorId, ConditionEffectSpec, ConditionId, ConditionOperation,
        MechanismAtom, MechanismSpec,
    },
};
use std::collections::BTreeSet;

const HEAL_SPELL_CONDITIONS: &[&str] =
    &["blinded", "confused", "fatigued", "nauseated", "sickened"];

pub(crate) const HEAL_CURED_LEDGER_CONDITIONS: &[&str] = &[
    "blind",
    "blinded",
    "confused",
    "dazed",
    "dazzled",
    "deaf",
    "deafened",
    "diseased",
    "exhausted",
    "fatigued",
    "nauseated",
    "poisoned",
    "sickened",
    "stunned",
];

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

fn map_heal_ledger_err(err: LedgerError) -> EngineError {
    match err {
        LedgerError::Overflow(msg) => EngineError::overflow(msg),
        LedgerError::InvalidEvictionTarget { .. } => EngineError::invalid_input(err.to_string()),
        LedgerError::InsufficientPool { .. }
        | LedgerError::ConcurrencyEvictionRequired { .. }
        | LedgerError::LockedOut { .. }
        | LedgerError::DailyChoiceLocked { .. }
        | LedgerError::ConsentOverrideDisallowed { .. }
        | LedgerError::MarkNotFound { .. }
        | LedgerError::MarkTargetCapExceeded { .. } => EngineError::rule_failure(err.to_string()),
    }
}

/// Apply positive-energy or magical healing directly to an actor's Table 8 HP state in
/// [`EncounterLedger`], clamping at `max_hp` when `max_hp > 0`.
pub(crate) fn apply_ledger_healing(
    ledger: &mut EncounterLedger,
    target: &ActorId,
    amount: i64,
) -> i64 {
    if amount <= 0 {
        return 0;
    }
    let state = ledger.conditions.entry(target.clone()).or_default();
    let next_hp = if state.max_hp > 0 {
        state.current_hp.saturating_add(amount).min(state.max_hp)
    } else {
        state.current_hp.saturating_add(amount)
    };
    let healed = next_hp.saturating_sub(state.current_hp).max(0);
    state.current_hp = next_hp;
    healed
}

/// Apply the HP and temporary-HP delta from a resolved [`DamagePipelineReport`] onto an
/// actor's Table 8 entry in [`EncounterLedger`].
pub(crate) fn apply_ledger_damage_report(
    ledger: &mut EncounterLedger,
    target: &ActorId,
    report: &crate::mechanism_vm::DamagePipelineReport,
) {
    let entry = ledger.conditions.entry(target.clone()).or_default();
    entry.max_hp = report.resulting_hp.max_hp;
    entry.current_hp = report.resulting_hp.current_hp;
    let mut absorbed = report.temp_hp_absorbed.max(0);
    if absorbed > 0 {
        for pool in entry.temp_hp_pools.values_mut() {
            if absorbed <= 0 {
                break;
            }
            let take = pool.remaining.max(0).min(absorbed);
            pool.remaining = pool.remaining.saturating_sub(take);
            absorbed = absorbed.saturating_sub(take);
        }
        entry.temp_hp_pools.retain(|_, pool| pool.remaining > 0);
    }
}

/// Clear all matching [`ConditionId`] entries from `target` in [`EncounterLedger`], returning
/// the subset that were actually present and removed.
pub(crate) fn clear_ledger_conditions(
    ledger: &mut EncounterLedger,
    target: &ActorId,
    conditions: &[ConditionId],
) -> Vec<ConditionId> {
    let mut removed = Vec::new();
    for cond in conditions {
        if ledger.remove_condition(target, cond) > 0 {
            removed.push(cond.clone());
        }
    }
    removed
}

/// Apply a non-destructive condition suppression mask in [`EncounterLedger`] (e.g.
/// *Unbreakable Heart*, *Remove Fear*, or a suppression-style Mercy / divine ward).
pub(crate) fn suppress_ledger_conditions(
    ledger: &mut EncounterLedger,
    target: &ActorId,
    mask_id: &str,
    conditions: BTreeSet<ConditionId>,
    source: &str,
    duration_rounds: Option<u32>,
) -> EngineResult<()> {
    if mask_id.trim().is_empty() || source.trim().is_empty() || conditions.is_empty() {
        return Err(EngineError::invalid_input(
            "Condition suppression mask requires a non-empty mask_id, source, and condition set",
        ));
    }
    ledger
        .add_suppression_mask(
            target.clone(),
            mask_id.trim().to_string(),
            conditions,
            source.trim().to_string(),
            duration_rounds,
        )
        .map_err(map_heal_ledger_err)
}

/// Build a declarative `MechanismIR` spec that installs a non-destructive condition
/// suppression mask on the target via [`MechanismAtom::ConditionEffect`].
pub(crate) fn build_condition_suppression_spec(
    spec_id: &str,
    name: &str,
    mask_id: &str,
    conditions: BTreeSet<ConditionId>,
    duration_rounds: Option<u32>,
) -> MechanismSpec {
    let mut spec = MechanismSpec::new(spec_id, name, ActionEconomyCost::Standard);
    spec.atoms
        .push(MechanismAtom::ConditionEffect(ConditionEffectSpec {
            operation: ConditionOperation::SuppressMask {
                mask_id: mask_id.to_string(),
                suppressed_conditions: conditions,
                duration_rounds,
                source: name.to_string(),
            },
            applies_to_target: true,
        }));
    spec
}

/// Execute native *Heal* against both `ClassPlay` and `EncounterLedger`, preserving all
/// 3.5e `apply_checked` validations while clearing cured conditions and mirroring HP on
/// the v8 ledger.
pub(crate) fn apply_with_ledger_checked(
    state: &mut ClassPlay,
    ledger: &mut EncounterLedger,
    target: &str,
    caster_level: u32,
    facts: &mut Vec<String>,
) -> EngineResult<Vec<ConditionId>> {
    apply_checked(state, target, caster_level, facts)?;
    let target_id = ActorId::new(target);
    let healing = i64::from(caster_level.min(15)) * 10;
    if let Some(hp) = state.scene.health.get(target) {
        let entry = ledger.conditions.entry(target_id.clone()).or_default();
        entry.max_hp = hp.maximum;
        entry.current_hp = hp.current;
    } else {
        apply_ledger_healing(ledger, &target_id, healing);
    }
    let cured_ids: Vec<ConditionId> = HEAL_CURED_LEDGER_CONDITIONS
        .iter()
        .map(|name| ConditionId::new(*name))
        .collect();
    Ok(clear_ledger_conditions(ledger, &target_id, &cured_ids))
}

impl Engine {
    /// Execute native *Heal* against both `ClassPlay` and `EncounterLedger`, preserving all
    /// 3.5e validations while mirroring HP and cleared conditions onto the v8 ledger.
    pub fn heal_with_ledger_checked(
        &self,
        state: &mut ClassPlay,
        ledger: &mut EncounterLedger,
        target: &str,
        caster_level: u32,
        facts: &mut Vec<String>,
    ) -> EngineResult<Vec<ConditionId>> {
        apply_with_ledger_checked(state, ledger, target, caster_level, facts)
    }

    /// Build a declarative `MechanismIR` spec installing a non-destructive condition
    /// suppression mask in `EncounterLedger`.
    pub fn condition_suppression_mechanism_spec(
        &self,
        spec_id: &str,
        name: &str,
        mask_id: &str,
        conditions: BTreeSet<ConditionId>,
        duration_rounds: Option<u32>,
    ) -> MechanismSpec {
        build_condition_suppression_spec(spec_id, name, mask_id, conditions, duration_rounds)
    }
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

    #[test]
    fn heal_with_ledger_clears_matching_conditions_and_supports_non_destructive_suppression() {
        use crate::mechanism_vm::{InvocationParams, MechanismVm, VmInvokeRequest, VmStep};

        let mut state = ClassPlay::default();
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
                current: 20,
                maximum: 180,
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

        let ally = ActorId::new("ally");
        let mut ledger = EncounterLedger::new();
        assert!(ledger
            .apply_condition(
                ally.clone(),
                "cond:blinded".to_string(),
                ConditionId::new("blinded"),
                "Blindness".to_string(),
                None,
            )
            .is_ok());
        assert!(ledger
            .apply_condition(
                ally.clone(),
                "cond:shaken".to_string(),
                ConditionId::new("shaken"),
                "Frightful Presence".to_string(),
                Some(5),
            )
            .is_ok());

        // Heal clears blinded (on Heal's list) while leaving shaken intact, and mirrors HP 20 -> 130 (CL 11).
        let mut facts = Vec::new();
        let cleared =
            match apply_with_ledger_checked(&mut state, &mut ledger, "ally", 11, &mut facts) {
                Ok(v) => v,
                Err(err) => panic!("apply_with_ledger_checked failed: {err}"),
            };
        assert_eq!(cleared, vec![ConditionId::new("blinded")]);
        assert!(!ledger.has_effective_condition(&ally, &ConditionId::new("blinded")));
        assert!(ledger.has_effective_condition(&ally, &ConditionId::new("shaken")));
        assert_eq!(
            ledger
                .conditions
                .get(&ally)
                .map(|s| (s.current_hp, s.max_hp)),
            Some((130, 180))
        );

        // Non-destructive suppression mask via MechanismVm suppresses shaken for 2 rounds without erasing it.
        let mask_spec = build_condition_suppression_spec(
            "remove_fear",
            "Remove Fear",
            "mask:remove_fear",
            BTreeSet::from([ConditionId::new("shaken")]),
            Some(2),
        );
        let outcome = match MechanismVm::start(
            &ledger,
            VmInvokeRequest {
                actor: ActorId::new("cleric"),
                spec: mask_spec,
                open_riders: Vec::new(),
                owned_features: BTreeSet::new(),
                flex_catalog: Vec::new(),
                params: InvocationParams {
                    target: Some(ally.clone()),
                    ..InvocationParams::default()
                },
            },
        ) {
            Ok(VmStep::Complete(o)) => *o,
            other => panic!("expected Complete for suppression mask, got {other:?}"),
        };
        let mut suppressed_ledger = outcome.ledger;
        assert!(suppressed_ledger.is_condition_suppressed(&ally, &ConditionId::new("shaken")));
        assert!(!suppressed_ledger.has_effective_condition(&ally, &ConditionId::new("shaken")));

        // After 2 rounds the suppression mask expires and shaken resurfaces (duration was 5 rounds).
        assert!(suppressed_ledger.advance_rounds(2).is_ok());
        assert!(!suppressed_ledger.is_condition_suppressed(&ally, &ConditionId::new("shaken")));
        assert!(suppressed_ledger.has_effective_condition(&ally, &ConditionId::new("shaken")));
    }
}
