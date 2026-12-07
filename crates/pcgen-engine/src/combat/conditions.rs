//! Combat immunities, condition queries, attention gates, condition AC/attack
//! modifiers, modified ability scores, and standing up from prone.

use crate::mechanism_vm::{InvocationParams, MechanismVm, VmInvokeRequest, VmStep};
use crate::{class_play::PlayResult, CharacterDraft, Engine, EngineError, EngineResult};
use pcgen_core::class_play::*;
use pcgen_core::encounter_ledger::EncounterLedger;
use pcgen_core::mechanisms::{
    ActionEconomyCost, ActorId, ConditionEffectSpec, ConditionId, ConditionOperation,
    MechanismAtom, MechanismSpec,
};
use pcgen_engine_core::play_queries::combat::modified_score_with_fatigue;
pub(crate) use pcgen_engine_core::play_queries::combat::{
    blinded, condition, immune, modified_score_for_character,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// Canonical tabletop non-destructive condition-suppression presets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConditionSuppressionPreset {
    /// *Unbreakable Heart*: suppresses fear, confusion, fascination, and charm without dispelling.
    UnbreakableHeart,
    /// *Remove Fear*: suppresses fear conditions (`shaken`, `frightened`, `panicked`, `cowering`).
    RemoveFear,
    /// *Death Ward*: suppresses negative levels and blocks energy drain without removing existing levels.
    DeathWard,
}

impl ConditionSuppressionPreset {
    pub const fn mask_id(self) -> &'static str {
        match self {
            Self::UnbreakableHeart => "suppression:unbreakable_heart",
            Self::RemoveFear => "suppression:remove_fear",
            Self::DeathWard => "suppression:death_ward",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::UnbreakableHeart => "Unbreakable Heart",
            Self::RemoveFear => "Remove Fear",
            Self::DeathWard => "Death Ward",
        }
    }

    pub fn suppressed_conditions(self) -> BTreeSet<ConditionId> {
        match self {
            Self::UnbreakableHeart => [
                "shaken",
                "frightened",
                "panicked",
                "cowering",
                "confused",
                "fascinated",
                "charmed",
            ]
            .into_iter()
            .map(ConditionId::new)
            .collect(),
            Self::RemoveFear => ["shaken", "frightened", "panicked", "cowering"]
                .into_iter()
                .map(ConditionId::new)
                .collect(),
            Self::DeathWard => [ConditionId::new("negative_level")].into_iter().collect(),
        }
    }
}

/// Apply a non-destructive suppression mask (*Unbreakable Heart*, *Remove Fear*, *Death Ward*)
/// to `target` in `ledger` via `MechanismVm`. Underlying active conditions keep their duration
/// countdown and automatically resume once the suppression mask expires.
pub fn apply_condition_suppression(
    ledger: &mut EncounterLedger,
    caster: &ActorId,
    target: &ActorId,
    preset: ConditionSuppressionPreset,
    duration_rounds: Option<u32>,
) -> EngineResult<BTreeSet<ConditionId>> {
    let suppressed = preset.suppressed_conditions();
    let mut spec = MechanismSpec::new(
        preset.mask_id(),
        preset.label(),
        ActionEconomyCost::Standard,
    );
    spec.atoms
        .push(MechanismAtom::ConditionEffect(ConditionEffectSpec {
            operation: ConditionOperation::SuppressMask {
                mask_id: preset.mask_id().to_string(),
                suppressed_conditions: suppressed.clone(),
                duration_rounds,
                source: preset.label().to_string(),
            },
            applies_to_target: true,
        }));
    let step = MechanismVm::start(
        ledger,
        VmInvokeRequest {
            actor: caster.clone(),
            spec,
            open_riders: Vec::new(),
            owned_features: BTreeSet::new(),
            flex_catalog: Vec::new(),
            params: InvocationParams {
                target: Some(target.clone()),
                ..InvocationParams::default()
            },
        },
    )?;
    match step {
        VmStep::Complete(out) => {
            *ledger = out.ledger;
            Ok(suppressed)
        }
        VmStep::AwaitRoll { .. } => Err(EngineError::rule_failure(
            "Condition suppression mask must complete without pending rolls",
        )),
    }
}

/// Check whether `condition_name` is effectively active on `target`, respecting
/// non-destructive `EncounterLedger` suppression masks (*Unbreakable Heart*,
/// *Remove Fear*, *Death Ward*) before checking Table 8 conditions and legacy `ClassPlay`.
pub fn effective_condition_active(
    draft: &CharacterDraft,
    target: &str,
    condition_name: &str,
) -> bool {
    let actor_id = ActorId::new(target);
    let cond_id = ConditionId::new(condition_name.trim().to_ascii_lowercase());
    if draft
        .encounter_ledger
        .is_condition_suppressed(&actor_id, &cond_id)
    {
        return false;
    }
    if draft
        .encounter_ledger
        .has_effective_condition(&actor_id, &cond_id)
    {
        return true;
    }
    condition(&draft.class_play, target, condition_name)
}

/// Attack condition penalty honoring `EncounterLedger` suppression masks (e.g. *Remove Fear*
/// or *Unbreakable Heart* suppressing fear penalties without erasing underlying fear duration).
pub fn effective_attack_condition_penalty(draft: &CharacterDraft, target: &str) -> i32 {
    let base = attack_condition_penalty(&draft.class_play, target);
    let legacy_fear = ["shaken", "frightened", "panicked"]
        .iter()
        .any(|name| condition(&draft.class_play, target, name));
    let effective_fear = ["shaken", "frightened", "panicked"]
        .iter()
        .any(|name| effective_condition_active(draft, target, name));
    let fear_adjustment = match (legacy_fear, effective_fear) {
        (true, false) => -2,
        (false, true) => 2,
        _ => 0,
    };
    let legacy_sickened = condition(&draft.class_play, target, "sickened");
    let effective_sickened = effective_condition_active(draft, target, "sickened");
    let sickened_adjustment = match (legacy_sickened, effective_sickened) {
        (true, false) => -2,
        (false, true) => 2,
        _ => 0,
    };
    let legacy_dazzled = condition(&draft.class_play, target, "dazzled");
    let effective_dazzled = effective_condition_active(draft, target, "dazzled");
    let dazzled_adjustment = match (legacy_dazzled, effective_dazzled) {
        (true, false) => -1,
        (false, true) => 1,
        _ => 0,
    };
    base.saturating_add(fear_adjustment)
        .saturating_add(sickened_adjustment)
        .saturating_add(dazzled_adjustment)
}

/// Effective negative-level penalty count on `target`, suppressed to `0` while *Death Ward*
/// masks `negative_level` in `draft.encounter_ledger` (while preserving underlying stacks).
pub fn effective_negative_level_penalty(draft: &CharacterDraft, target: &str) -> i32 {
    let actor_id = ActorId::new(target);
    let neg_id = ConditionId::new("negative_level");
    if draft
        .encounter_ledger
        .is_condition_suppressed(&actor_id, &neg_id)
    {
        return 0;
    }
    let ledger_count = draft
        .encounter_ledger
        .effective_conditions(&actor_id)
        .into_iter()
        .filter(|entry| entry.condition == neg_id)
        .count() as i32;
    let legacy_count = crate::necromancy::negative_levels(&draft.class_play, target);
    ledger_count.max(legacy_count)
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

pub(crate) fn require_attention(d: &CharacterDraft) -> EngineResult<()> {
    if condition(&d.class_play, "self", "nauseated") {
        return Err(EngineError::rule_failure("Nauseated creatures cannot attack, cast, concentrate or perform actions requiring attention; only one move action is permitted"));
    }
    Ok(())
}

/// Only callers whose actual task requires patience or concentration use this
/// stricter gate. Rage does not prohibit every ordinary action or ability check.
pub(crate) fn require_patient_attention(d: &CharacterDraft) -> EngineResult<()> {
    require_attention(d)?;
    if d.class_play.scene.encounter.rage.is_some() {
        return Err(EngineError::rule_failure(
            "Rage prevents this activity requiring patience or concentration",
        ));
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
pub(crate) fn stunned_ac_delta(s: &ClassPlay, target: &str) -> EngineResult<i32> {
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
pub(crate) fn blinded_ac_delta(s: &ClassPlay, target: &str) -> EngineResult<i32> {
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
pub(crate) fn helpless_ac_delta(state: &ClassPlay, target: &str) -> EngineResult<i32> {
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

impl Engine {
    pub fn stand_up_from_prone(
        &self,
        d: &CharacterDraft,
        move_available: bool,
        opportunities_resolved: bool,
    ) -> EngineResult<PlayResult> {
        self.stand_actor_from_prone(d, "self", move_available, opportunities_resolved)
    }

    pub fn stand_actor_from_prone(
        &self,
        d: &CharacterDraft,
        target: &str,
        move_available: bool,
        opportunities_resolved: bool,
    ) -> EngineResult<PlayResult> {
        let mut next_ledger = d.encounter_ledger.clone();
        crate::primitives::timed::sync_ledger_clock_from_seconds(
            &mut next_ledger,
            d.class_play.scene.encounter.seconds,
        )?;
        let actor_id = ActorId::new(target);
        super::ledger::require_not_incapacitated_in_ledger(&next_ledger, &actor_id)?;
        if target == "self" {
            crate::monk_actions::require_action_available(d)?;
        }
        let actor = d
            .class_play
            .scene
            .actors
            .get(target)
            .ok_or_else(|| EngineError::missing_evidence("Register the standing actor"))?;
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
            return Err(EngineError::rule_failure("Require an available move action and completed standing-up opportunity reactions while still prone"));
        }
        let ledger_has_prone =
            next_ledger.has_effective_condition(&actor_id, &ConditionId::new("prone"));
        if !ledger_has_prone && !condition(&d.class_play, target, "prone") {
            return Err(EngineError::rule_failure("The actor is not prone"));
        }
        let mut state = d.class_play.clone();
        if target == "self" {
            crate::reactive_actions::spend_move_action(&mut state, &d.encounter_ledger)?;
        }
        state
            .scene
            .encounter
            .conditions
            .retain(|effect| !(effect.target == target && effect.name == "prone"));
        next_ledger.remove_condition(&actor_id, &ConditionId::new("prone"));
        crate::feature_resolution::finish_ledger(
            state,
            next_ledger,
            true,
            vec![format!(
                "{target} stood up using its own move action after provoking opportunity reactions were resolved while prone; position unchanged. External actor action availability is a scene fact."
            )],
        )
    }

    /// Apply a non-destructive suppression mask (*Unbreakable Heart*, *Remove Fear*, *Death Ward*)
    /// to `target` inside `ledger`.
    pub fn apply_condition_suppression(
        &self,
        ledger: &mut EncounterLedger,
        caster: &ActorId,
        target: &ActorId,
        preset: ConditionSuppressionPreset,
        duration_rounds: Option<u32>,
    ) -> EngineResult<BTreeSet<ConditionId>> {
        apply_condition_suppression(ledger, caster, target, preset, duration_rounds)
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

    #[test]
    fn non_destructive_suppression_masks_suppress_and_resume_for_unbreakable_heart_remove_fear_death_ward(
    ) {
        let mut draft = CharacterDraft::default();
        let caster = ActorId::new("cleric");
        let target = ActorId::new("self");

        // Underlying long-duration conditions: frightened (10r), confused (8r), 2x negative_level (permanent).
        assert!(draft
            .encounter_ledger
            .apply_condition(
                target.clone(),
                "fear:dragon_presence".to_string(),
                ConditionId::new("frightened"),
                "Frightful Presence".to_string(),
                Some(10),
            )
            .is_ok());
        assert!(draft
            .encounter_ledger
            .apply_condition(
                target.clone(),
                "conf:insanity_mist".to_string(),
                ConditionId::new("confused"),
                "Confusion".to_string(),
                Some(8),
            )
            .is_ok());
        assert!(draft
            .encounter_ledger
            .apply_condition(
                target.clone(),
                "neg:enervation_1".to_string(),
                ConditionId::new("negative_level"),
                "Enervation".to_string(),
                None,
            )
            .is_ok());
        assert!(draft
            .encounter_ledger
            .apply_condition(
                target.clone(),
                "neg:enervation_2".to_string(),
                ConditionId::new("negative_level"),
                "Enervation".to_string(),
                None,
            )
            .is_ok());

        assert!(effective_condition_active(&draft, "self", "frightened"));
        assert!(effective_condition_active(&draft, "self", "confused"));
        assert_eq!(effective_attack_condition_penalty(&draft, "self"), 2);
        assert_eq!(effective_negative_level_penalty(&draft, "self"), 2);

        // 1. Remove Fear (duration 2r): suppresses frightened (attack penalty -> 0), leaves confused & negative levels active!
        assert!(apply_condition_suppression(
            &mut draft.encounter_ledger,
            &caster,
            &target,
            ConditionSuppressionPreset::RemoveFear,
            Some(2),
        )
        .is_ok());
        assert!(!effective_condition_active(&draft, "self", "frightened"));
        assert_eq!(effective_attack_condition_penalty(&draft, "self"), 0);
        assert!(effective_condition_active(&draft, "self", "confused"));
        assert_eq!(effective_negative_level_penalty(&draft, "self"), 2);

        // 2. Unbreakable Heart (duration 3r): suppresses BOTH frightened AND confused without deleting them!
        assert!(apply_condition_suppression(
            &mut draft.encounter_ledger,
            &caster,
            &target,
            ConditionSuppressionPreset::UnbreakableHeart,
            Some(3),
        )
        .is_ok());
        assert!(!effective_condition_active(&draft, "self", "confused"));
        assert!(!effective_condition_active(&draft, "self", "frightened"));

        // 3. Death Ward (duration 4r): suppresses both negative levels without erasing them!
        assert!(apply_condition_suppression(
            &mut draft.encounter_ledger,
            &caster,
            &target,
            ConditionSuppressionPreset::DeathWard,
            Some(4),
        )
        .is_ok());
        assert_eq!(effective_negative_level_penalty(&draft, "self"), 0);

        // Advance 3 rounds (round 1 -> 4): Remove Fear (exp 3) and Unbreakable Heart (exp 4) both expired;
        // Death Ward (exp 5) still active -> frightened & confused resume, negative levels remain suppressed!
        assert!(draft.encounter_ledger.advance_rounds(3).is_ok());
        assert!(effective_condition_active(&draft, "self", "frightened"));
        assert!(effective_condition_active(&draft, "self", "confused"));
        assert_eq!(effective_attack_condition_penalty(&draft, "self"), 2);
        assert_eq!(effective_negative_level_penalty(&draft, "self"), 0);

        // Advance 1 more round (round 4 -> 5): Death Ward expires -> both negative levels resume intact!
        assert!(draft.encounter_ledger.advance_rounds(1).is_ok());
        assert_eq!(effective_negative_level_penalty(&draft, "self"), 2);
    }
}
