//! SRD Spell Resistance: voluntary lowering costs a standard action, not a reaction.
use crate::{class_play::PlayResult, CharacterDraft, Engine, EngineError, EngineResult};

/// Work only on a recipient-specific copy; the original casting retains its
/// captured qualification for later recipients and restoration checks.
pub(crate) fn scope_cloaked_casting(cast: &mut pcgen_core::class_play::CastEffect, target: &str) {
    if let Some(context) = &cast.cloaked_casting {
        if context.target != target && !context.targets.contains_key(target) {
            cast.penetration_bonus -= context.penetration_bonus;
            if context.bypass_sr {
                cast.bypass_sr = false;
            }
        }
    }
}
pub(crate) fn penetration_power(
    engine: &Engine,
    d: &CharacterDraft,
    cast: &pcgen_core::class_play::CastEffect,
    target: &str,
) -> EngineResult<i32> {
    let source = cast.caster_actor.as_deref().unwrap_or(match &cast.origin {
        pcgen_core::class_play::EffectOrigin::Spell => "self",
        pcgen_core::class_play::EffectOrigin::SpellLike { actor_id, .. } => actor_id.as_str(),
    });
    if source != "self"
        || cast.source_class.is_none()
        || !d
            .class_play
            .combat
            .tactics
            .wounded_in_melee
            .contains(target)
    {
        return Ok(0);
    }
    engine
        .class_feature_values(d)?
        .into_iter()
        .find(|feature| feature.class_id == "Duskblade" && feature.name == "Spell Power")
        .map(|feature| {
            feature
                .values
                .get("penetration_bonus")
                .copied()
                .ok_or_else(|| EngineError::rule_data("Spell Power bonus unavailable"))
        })
        .transpose()
        .map(|bonus| bonus.unwrap_or(0))
}

pub(crate) fn lowered(d: &CharacterDraft, target: &str, external_fact: bool) -> EngineResult<bool> {
    if target != "self" {
        return Ok(external_fact);
    }
    let active = d
        .class_play
        .combat
        .tactics
        .lowered_spell_resistance_turn
        .is_some_and(|turn| {
            d.class_play
                .combat
                .tactics
                .reactive_actions
                .as_ref()
                .is_some_and(|ledger| ledger.turn == turn)
        });
    if external_fact && !active {
        return Err(EngineError::rule_failure(
            "Self must lower spell resistance through its actual standard-action operation first",
        ));
    }
    Ok(active)
}

pub(crate) fn prune_restored_queue(state: &mut pcgen_core::class_play::ClassPlay) {
    let valid = state
        .combat
        .tactics
        .pending_restored_sr
        .iter()
        .filter(|(casting, target)| {
            state
                .combat
                .tactics
                .lowered_sr_exposures
                .contains(&(casting.clone(), target.clone()))
                && state
                    .scene
                    .cast_effects
                    .get(casting)
                    .is_some_and(|cast| !cast.sr_results.contains_key(target))
                && state.combat.combat_state.effects.values().any(|effect| {
                    effect.casting == *casting
                        && effect.target == *target
                        && effect.expires > state.scene.encounter.seconds
                })
                && !(target == "self"
                    && state
                        .combat
                        .tactics
                        .lowered_spell_resistance_turn
                        .is_some_and(|turn| {
                            state
                                .combat
                                .tactics
                                .reactive_actions
                                .as_ref()
                                .is_some_and(|ledger| ledger.turn == turn)
                        }))
        })
        .cloned()
        .collect();
    state.combat.tactics.pending_restored_sr = valid;
}

impl Engine {
    pub(crate) fn queue_restored_self_sr(
        &self,
        d: &CharacterDraft,
        state: &mut pcgen_core::class_play::ClassPlay,
        facts: &mut Vec<String>,
    ) -> EngineResult<()> {
        prune_restored_queue(state);
        if !state
            .combat
            .tactics
            .lowered_sr_exposures
            .iter()
            .any(|(_, target)| target == "self")
        {
            return Ok(());
        }
        let mut context = d.clone();
        context.class_play = state.clone();
        if lowered(&context, "self", false)? || !state.scene.defenses.contains_key("self") {
            return Ok(());
        }
        if self
            .encounter_spell_defenses(&context, "self")?
            .spell_resistance
            == 0
            && !self.encounter_protections(&context, "self")?.spell_immunity
        {
            return Ok(());
        }
        let combat = &mut *state.combat;
        for (casting, target) in &combat.tactics.lowered_sr_exposures {
            if target != "self" {
                continue;
            }
            let Some(cast) = state.scene.cast_effects.get(casting) else {
                continue;
            };
            let source = cast.caster_actor.as_deref().unwrap_or(match &cast.origin {
                pcgen_core::class_play::EffectOrigin::Spell => "self",
                pcgen_core::class_play::EffectOrigin::SpellLike { actor_id, .. } => {
                    actor_id.as_str()
                }
            });
            let mut scoped = cast.clone();
            scope_cloaked_casting(&mut scoped, target);
            if source == "self"
                || scoped.bypass_sr
                || cast.sr_results.contains_key(target)
                || !cast
                    .defense
                    .as_ref()
                    .is_some_and(|rule| rule.spell_resistance)
                || !self.pack().spells.values().any(|spell| {
                    spell.name.eq_ignore_ascii_case(&cast.spell)
                        && spell.profile.instantaneous == Some(false)
                })
                || !combat.combat_state.effects.values().any(|effect| {
                    effect.casting == *casting
                        && effect.target == *target
                        && effect.expires > state.scene.encounter.seconds
                })
                || combat
                    .tactics
                    .stolen_spell_effects
                    .values()
                    .any(|effect| effect.casting == *casting && effect.gained)
            {
                continue;
            }
            if combat
                .tactics
                .pending_restored_sr
                .insert((casting.clone(), target.clone()))
            {
                facts.push(format!("Restored spell resistance: one later caster-level check is pending for {casting} ({}) on {target}; use the restored-SR form",cast.spell));
            }
        }
        Ok(())
    }
    /// Passive SR restoration check; this does not spend an action or undo damage.
    pub fn resolve_restored_spell_resistance(
        &self,
        d: &CharacterDraft,
        casting: &str,
        target: &str,
        roll: Option<u32>,
        external_resistance_up: bool,
    ) -> EngineResult<PlayResult> {
        let key = (casting.to_string(), target.to_string());
        if !d
            .class_play
            .combat
            .tactics
            .lowered_sr_exposures
            .contains(&key)
        {
            return Err(EngineError::rule_failure(
                "No native first exposure while resistance was lowered is recorded for this casting and target",
            ));
        }
        if target == "self" {
            if lowered(d, target, false)? {
                return Err(EngineError::rule_failure(
                    "Spell resistance has not returned yet",
                ));
            }
        } else if !external_resistance_up {
            return Err(EngineError::missing_evidence(
                "Confirm the external actor's resistance has returned on its actual next turn",
            ));
        }
        let mut cast = d
            .class_play
            .scene
            .cast_effects
            .get(casting)
            .ok_or_else(|| EngineError::invalid_input("Unknown ongoing casting"))?
            .clone();
        scope_cloaked_casting(&mut cast, target);
        if cast.sr_results.contains_key(target)
            || cast.bypass_sr
            || !cast
                .defense
                .as_ref()
                .is_some_and(|rule| rule.spell_resistance)
        {
            return Err(EngineError::rule_failure(
                "This casting already has its one SR result or ignores SR",
            ));
        }
        let source = cast.caster_actor.as_deref().unwrap_or(match &cast.origin {
            pcgen_core::class_play::EffectOrigin::Spell => "self",
            pcgen_core::class_play::EffectOrigin::SpellLike { actor_id, .. } => actor_id.as_str(),
        });
        if source == target {
            return Err(EngineError::rule_failure(
                "A creature's own spell or ability does not check against its SR",
            ));
        }
        let definition = self
            .pack()
            .spells
            .values()
            .find(|spell| spell.name.eq_ignore_ascii_case(&cast.spell))
            .ok_or_else(|| EngineError::rule_data("Native spell profile unavailable"))?;
        if definition.profile.instantaneous != Some(false) {
            return Err(EngineError::rule_failure(
                "Late SR checks require an explicitly noninstantaneous spell; lasting results of instantaneous spells are excluded",
            ));
        }
        if !d
            .class_play
            .combat
            .combat_state
            .effects
            .values()
            .any(|effect| {
                effect.casting == casting
                    && effect.target == target
                    && effect.expires > d.class_play.scene.encounter.seconds
            })
        {
            return Err(EngineError::rule_failure(
                "This target has no remaining native ongoing condition from that casting",
            ));
        }
        if target == "self"
            && d.class_play
                .combat
                .tactics
                .stolen_spell_effects
                .values()
                .any(|effect| effect.casting == casting && effect.gained)
        {
            return Err(EngineError::not_implemented(
                "Borrowed spell effects need their own SR attribution before using this restoration check",
            ));
        }
        let defense = self.encounter_spell_defenses(d, target)?;
        let immune = self.encounter_protections(d, target)?.spell_immunity;
        if defense.spell_resistance == 0 && !immune {
            return Err(EngineError::rule_failure(
                "No current spell resistance has returned",
            ));
        }
        let mut facts = vec![format!(
            "Restored SR: {casting} on {target}; one passive later chance after a recorded lowered first exposure"
        )];
        let resisted = if immune {
            facts.push("Restored SR-style immunity cannot be overcome".into());
            true
        } else {
            let die = roll.filter(|die| (1..=20).contains(die)).ok_or_else(|| {
                EngineError::invalid_input("Supply the original caster's SR-check d20")
            })?;
            let power = penetration_power(self, d, &cast, target)?;
            let planar = crate::divine_mind::planar_spell_penetration(self, d, source, target)?;
            let total = i64::from(die)
                + i64::from(cast.caster_level)
                + i64::from(cast.penetration_bonus)
                + i64::from(power)
                + i64::from(planar);
            facts.push(format!(
                "SR check {die} + frozen CL {} + penetration {} + Spell Power {power} + current Planes aura {planar} = {total} vs {}; natural 1/20 have no automatic result",
                cast.caster_level, cast.penetration_bonus, defense.spell_resistance
            ));
            total < i64::from(defense.spell_resistance)
        };
        let mut state = d.class_play.clone();
        if resisted {
            crate::spellthief_effect::end_source_target_effects(&mut state, casting, target);
            facts.push("Remaining native conditions on this recipient ended; prior damage and other recipients remain unchanged".into());
        } else {
            facts.push(
                "The original casting continues; this target receives no further SR rerolls for it"
                    .into(),
            );
        }
        let event = state
            .scene
            .cast_effects
            .get_mut(casting)
            .ok_or_else(|| EngineError::rule_failure("Casting disappeared"))?;
        event.sr_results.insert(target.into(), resisted);
        event.resolved.insert(
            format!("late-sr:{target}"),
            pcgen_core::class_play::DefenseOutcome {
                resisted,
                saved: None,
                damage: None,
                effect: if resisted {
                    "resisted".into()
                } else {
                    "penetrated".into()
                },
                facts: facts.clone(),
            },
        );
        state.combat.tactics.lowered_sr_exposures.remove(&key);
        state.combat.tactics.pending_restored_sr.remove(&key);
        crate::primitives::sla::finish_checked(state, resisted, facts)
    }

    pub fn lower_own_spell_resistance(
        &self,
        d: &CharacterDraft,
        standard_available: bool,
    ) -> EngineResult<PlayResult> {
        let state = self.lower_own_spell_resistance_state(d, standard_available)?;
        crate::primitives::sla::finish_checked(
            state,
            true,
            vec!["Spell resistance voluntarily lowered using a standard action, without provoking an opportunity attack. It stays down through this turn and intervening turns, returning automatically at the beginning of the next tracked own turn. Keeping it down then requires another standard action. Energy and creature-type immunities are unchanged.".into()],
        )
    }

    pub(crate) fn lower_own_spell_resistance_state(
        &self,
        d: &CharacterDraft,
        standard_available: bool,
    ) -> EngineResult<pcgen_core::class_play::ClassPlay> {
        crate::native_charge::require_ordinary_action(d).map_err(EngineError::from_legacy)?;
        crate::monk_actions::require_action_available(d).map_err(EngineError::from_legacy)?;
        crate::combat::require_attention(d).map_err(EngineError::from_legacy)?;
        crate::combat::require_confusion_spell_allowed(d).map_err(EngineError::from_legacy)?;
        let turn = d
            .class_play
            .combat
            .tactics
            .reactive_actions
            .as_ref()
            .filter(|turn| turn.own_turn_open)
            .ok_or_else(|| {
                EngineError::rule_failure(
                    "Open the actual own turn before lowering spell resistance",
                )
            })?;
        let actor = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or_else(|| EngineError::missing_evidence("Register self"))?;
        if !standard_available
            || actor.dead
            || actor.unconscious
            || ["paralyzed", "panicked", "dazed", "fascinated"]
                .iter()
                .any(|name| crate::combat::condition(&d.class_play, "self", name))
            || d.class_play
                .combat
                .tactics
                .running_defense
                .is_some_and(|(id, _)| id == turn.turn)
            || crate::native_charge::active(&d.class_play)
        {
            return Err(EngineError::rule_failure(
                "Lowering spell resistance requires a capable actor and an available standard action",
            ));
        }
        if d.class_play
            .combat
            .tactics
            .own_move_actions
            .is_some_and(|(id, count)| id == turn.turn && count >= 2)
        {
            return Err(EngineError::rule_failure(
                "Two recorded move actions already used the standard-action replacement this turn",
            ));
        }
        if lowered(d, "self", false)? {
            return Err(EngineError::rule_failure(
                "Spell resistance is already lowered through this own turn; it cannot be raised early",
            ));
        }
        let defenses = self.encounter_spell_defenses(d, "self")?;
        if defenses.spell_resistance == 0 && !self.encounter_protections(d, "self")?.spell_immunity
        {
            return Err(EngineError::rule_failure(
                "No current numeric or SR-style spell resistance is available to lower",
            ));
        }
        let mut state = d.class_play.clone();
        crate::reactive_actions::spend_standard_action(&mut state)
            .map_err(EngineError::from_legacy)?;
        state.combat.tactics.lowered_spell_resistance_turn = Some(turn.turn);
        Ok(state)
    }
}
