//! CAd Ninja Poison Use / Improved Poison Use and SRD weapon poison delivery.
//! Exposures are source-bearing events; full toxin effects remain separate.
use crate::{class_play::PlayResult, CharacterDraft, Engine, EngineError, EngineResult};
use pcgen_core::tactics::{PoisonExposure, WeaponPoison, WeaponPoisonKind};
pub(crate) fn temporary_effect_source(index: usize) -> String {
    format!("native-poison-exposure:{index}:")
}
pub(crate) fn has_temporary_effect(
    state: &pcgen_core::class_play::ClassPlay,
    index: usize,
) -> bool {
    let Some(exposure) = state.combat.tactics.poison_exposures.get(index) else {
        return false;
    };
    let source = temporary_effect_source(index);
    state.scene.encounter.conditions.iter().any(|condition| {
        condition.target == exposure.target
            && condition
                .remaining_seconds
                .is_some_and(|seconds| seconds > 0)
            && condition.source.starts_with(&source)
    })
}
/// End only temporary conditions explicitly bound to actual poison exposures.
/// Instantaneous HP/ability loss and unrelated conditions are not reversible here.
pub(crate) fn end_temporary_effects(
    state: &mut pcgen_core::class_play::ClassPlay,
    target: &str,
) -> usize {
    end_temporary_effects_by_origin(state, target, None)
}
pub(crate) fn end_temporary_effects_by_origin(
    state: &mut pcgen_core::class_play::ClassPlay,
    target: &str,
    origin: Option<pcgen_core::necromancy::AfflictionOrigin>,
) -> usize {
    let sources = state
        .combat
        .tactics
        .poison_exposures
        .iter()
        .enumerate()
        .filter(|(_, exposure)| {
            exposure.target == target && origin.is_none_or(|origin| exposure.origin == origin)
        })
        .map(|(index, _)| temporary_effect_source(index))
        .collect::<Vec<_>>();
    let before = state.scene.encounter.conditions.len();
    state.scene.encounter.conditions.retain(|condition| {
        condition.target != target
            || condition.remaining_seconds.is_none()
            || !sources
                .iter()
                .any(|source| condition.source.starts_with(source))
    });
    before - state.scene.encounter.conditions.len()
}
pub(crate) fn neutralized_at(
    state: &pcgen_core::class_play::ClassPlay,
    target: &str,
    seconds: u64,
) -> bool {
    state
        .combat
        .tactics
        .neutralized_poison_protections
        .iter()
        .any(|protection| {
            protection.target == target
                && protection.started <= seconds
                && seconds < protection.expires
        })
}
pub(crate) fn expose(
    state: &mut pcgen_core::class_play::ClassPlay,
    poison: WeaponPoison,
    target: &str,
    why: &str,
) {
    let index = state.combat.tactics.poison_exposures.len();
    let neutralized = neutralized_at(state, target, state.scene.encounter.seconds);
    state.combat.tactics.poison_exposures.push(PoisonExposure {
        origin: pcgen_core::necromancy::AfflictionOrigin::Unknown,
        origin_source: String::new(),
        poison,
        target: target.into(),
        seconds: state.scene.encounter.seconds,
        circumstance: why.into(),
    });
    if neutralized {
        state.combat.tactics.poison_progress.insert(
            index,
            pcgen_core::tactics::PoisonProgress {
                initial_resolved: true,
                secondary_resolved: true,
            },
        );
    }
}
impl Engine {
    /// Record a source-adjudicated temporary poison condition, not a new save
    /// resolver. Duration starts now; instantaneous damage uses its own ledger.
    pub fn record_poison_temporary_condition(
        &self,
        d: &CharacterDraft,
        index: usize,
        name: &str,
        seconds: u32,
        source: &str,
        actual_effect: bool,
    ) -> EngineResult<PlayResult> {
        let exposure = d
            .class_play
            .combat
            .tactics
            .poison_exposures
            .get(index)
            .ok_or_else(|| EngineError::missing_evidence("Select an actual poison exposure"))?;
        if !actual_effect
            || seconds == 0
            || source.trim().is_empty()
            || source.len() > 4000
            || !matches!(
                name,
                "blinded"
                    | "deafened"
                    | "confused"
                    | "dazed"
                    | "dazzled"
                    | "exhausted"
                    | "fatigued"
                    | "nauseated"
                    | "sickened"
                    | "stunned"
                    | "paralyzed"
            )
        {
            return Err(EngineError::invalid_input("Record an actual source-resolved temporary poison condition, positive remaining duration and source"));
        }
        let actor = d
            .class_play
            .scene
            .actors
            .get(&exposure.target)
            .ok_or_else(|| EngineError::missing_evidence("Register the poison recipient"))?;
        if actor.dead
            || exposure.seconds > d.class_play.scene.encounter.seconds
            || neutralized_at(&d.class_play, &exposure.target, exposure.seconds)
            || neutralized_at(
                &d.class_play,
                &exposure.target,
                d.class_play.scene.encounter.seconds,
            )
        {
            return Err(EngineError::rule_failure(
                "The poison exposure is no longer eligible for additional effects",
            ));
        }
        if name == "confused" && crate::mantle_confusion::protected(d, &exposure.target) {
            return Err(EngineError::rule_failure("Focused Corruption and Madness prevents this new confusion condition; resolve any independent poison effects separately"));
        }
        let bound_source = format!("{}{}", temporary_effect_source(index), source);
        if d.class_play
            .scene
            .encounter
            .conditions
            .iter()
            .any(|condition| {
                condition.target == exposure.target
                    && condition.name == name
                    && condition.source == bound_source
            })
        {
            return Err(EngineError::rule_failure(
                "This source-bound poison condition is already recorded",
            ));
        }
        let mut state = d.class_play.clone();
        state
            .scene
            .encounter
            .conditions
            .push(pcgen_core::class_play::EncounterCondition {
                target: exposure.target.clone(),
                source: bound_source,
                name: name.into(),
                remaining_seconds: Some(seconds),
                aura_radius_feet: None,
            });
        crate::spirit_shaman::refresh_blessing_rite(&mut state);
        let mut next_ledger = d.encounter_ledger.clone();
        crate::item_casting::ledger::sync_poison_effects_to_ledger(&state, &mut next_ledger)?;
        crate::primitives::sla::finish_ledger_checked(
            state,
            next_ledger,
            true,
            vec![format!(
                "Poison exposure {index}: recorded source-resolved {name} on {} for {seconds} remaining seconds. No save, stage resolution, damage or action is inferred. Source: {source}",
                exposure.target
            )],
        )
    }
    pub fn apply_weapon_poison(
        &self,
        d: &CharacterDraft,
        weapon: &str,
        poison: WeaponPoison,
        percentile: Option<u32>,
    ) -> EngineResult<PlayResult> {
        crate::monk_actions::require_action_available(d)?;
        crate::combat::require_attention(d)?;
        if !d
            .class_play
            .combat
            .tactics
            .reactive_actions
            .as_ref()
            .is_some_and(|turn| turn.own_turn_open)
        {
            return Err(EngineError::rule_failure(
                "Open the actual own turn before applying weapon poison",
            ));
        }
        if poison.dose_id.trim().is_empty()
            || poison.dose_id.len() > 200
            || poison.name.trim().is_empty()
            || poison.name.len() > 1000
            || poison.source.trim().is_empty()
            || poison.source.len() > 4000
            || d.class_play
                .combat
                .tactics
                .applied_poison_doses
                .contains(&poison.dose_id)
            || d.class_play
                .combat
                .tactics
                .weapon_poisons
                .contains_key(weapon)
        {
            return Err(EngineError::invalid_input(
                "Use a unique complete poison dose with a source and an uncoated owned weapon",
            ));
        }
        if !d
            .equipment
            .iter()
            .any(|item| item.eq_ignore_ascii_case(weapon))
            || crate::druid_actions::equipment_is_melded(d, weapon)
        {
            return Err(EngineError::rule_failure(
                "The weapon must be owned and physically available",
            ));
        }
        let definition = self
            .pack()
            .equipment
            .get(weapon)
            .ok_or_else(|| EngineError::rule_data("Weapon definition unavailable"))?;
        if !definition
            .type_tags
            .iter()
            .any(|tag| tag.eq_ignore_ascii_case("Weapon"))
        {
            return Err(EngineError::invalid_input("Choose an actual weapon"));
        }
        let actor = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or_else(|| EngineError::missing_evidence("Register self"))?;
        if actor.dead
            || actor.unconscious
            || crate::combat::condition(&d.class_play, "self", "paralyzed")
        {
            return Err(EngineError::rule_failure(
                "A capable poison applicator is required",
            ));
        }
        let safe = d.level_in_class("Ninja") >= 3;
        let accidental = if safe {
            false
        } else {
            percentile
                .filter(|roll| (1..=100).contains(roll))
                .ok_or_else(|| EngineError::invalid_input("Supply application percentile 1-100"))?
                <= 5
        };
        let action = if d.level_in_class("Ninja") >= 9 {
            "move"
        } else {
            "standard"
        };
        let mut state = d.class_play.clone();
        if d.level_in_class("Ninja") >= 9 {
            crate::reactive_actions::spend_move_action(&mut state, &d.encounter_ledger)?;
        } else {
            crate::reactive_actions::spend_standard_action(&mut state, &d.encounter_ledger)?;
        }
        state
            .combat
            .tactics
            .applied_poison_doses
            .insert(poison.dose_id.clone());
        if accidental {
            expose(
                &mut state,
                poison,
                "self",
                "Accidental exposure while applying poison; dose assigned to self",
            );
        } else {
            state
                .combat
                .tactics
                .weapon_poisons
                .insert(weapon.into(), poison);
        }
        crate::primitives::sla::finish_checked(state,!accidental,vec![format!("One full poison dose spent; {action} action; weapon {weapon} coated {}. Ninja Poison Use removes application accident risk: {safe}; accidental exposure {accidental}. This is not general poison immunity.",!accidental),
            "The coated dose is consumed on the first successful hit. Contact poison can expose through DR; injury poison requires damage. Exposure events still require source-specific initial/secondary toxin resolution.".into()])
    }
    pub fn queue_poison_attack_reflex(
        &self,
        d: &CharacterDraft,
        die: u32,
    ) -> EngineResult<PlayResult> {
        if !(1..=20).contains(&die) {
            return Err(EngineError::invalid_input(
                "Supply the next poisoned attack's Reflex d20",
            ));
        }
        let mut state = d.class_play.clone();
        state.combat.tactics.next_poison_attack_reflex = Some(die);
        crate::primitives::sla::finish_checked(state,true,vec!["Reflex die queued for the next native weapon attack only. A poisoned natural-1 attack requires DC 15 even with Ninja Poison Use.".into()])
    }
    pub(crate) fn resolve_poisoned_hit(
        &self,
        state: &mut pcgen_core::class_play::ClassPlay,
        weapon: &str,
        target: &str,
        damage: i64,
        facts: &mut Vec<String>,
    ) {
        if let Some(poison) = state.combat.tactics.weapon_poisons.remove(weapon) {
            if poison.kind == WeaponPoisonKind::Contact || damage > 0 {
                let protected = neutralized_at(state, target, state.scene.encounter.seconds);
                facts.push(format!("{target}: exposure to {} recorded; {}.",poison.name,if protected {"Neutralize Poison protection makes this exposure ineffective; both stages closed without saves"} else {"source-specific poison saves/effects remain required"}));
                expose(state, poison, target, "Successful poisoned weapon hit");
            } else {
                facts.push(
                    "Weapon poison dose expended on the hit; DR prevented injury-poison exposure."
                        .into(),
                );
            }
        }
    }
}
