//! CAd Steal Spell Effect: source conditions move temporarily, never refresh duration.
use crate::{class_play::PlayResult, CharacterDraft, Engine, EngineError, EngineResult};
use pcgen_core::{
    class_play::{ClassPlay, EffectOrigin},
    spelltheft::StolenSpellEffect,
};

/// These sources require curse removal rather than ordinary Dispel Magic.
pub(crate) fn ordinary_dispel_immune(spell: &str) -> bool {
    [
        "Bestow Curse",
        "Mark of Justice",
        "Lesser Geas",
        "Geas (Lesser)",
        "Geas, Lesser",
        "Geas/Quest",
        "Geas",
        "Quest",
    ]
    .iter()
    .any(|name| spell.trim().eq_ignore_ascii_case(name))
}

/// Terminate one original recipient's effect, including any temporary theft.
/// Do not infer this from CastEffect::ended: that flag also marks an exhausted
/// held touch charge, whose delivered conditions may still have time remaining.
pub(crate) fn end_source_target_effects(state: &mut ClassPlay, casting: &str, target: &str) {
    crate::loyal_death::close_ended_spell_source(state, casting, target);
    crate::mantle_light_countering::end_source_target(
        state,
        casting,
        target,
        "The original source effect was dispelled or otherwise ended on this object",
    );
    crate::dragon_adaptation::end_delivery(state, casting, target);
    if let Some(link) = state
        .companions
        .companion_shared_spells
        .get_mut(casting)
        .filter(|link| link.companion == target)
    {
        link.ended = true;
        if let Some(event) = state.scene.cast_effects.get_mut(casting) {
            event.ended = true;
        }
    }
    let thefts: Vec<_> = state
        .combat
        .tactics
        .stolen_spell_effects
        .iter()
        .filter(|(_, effect)| effect.casting == casting && effect.target == target)
        .map(|(id, _)| id.clone())
        .collect();
    for id in thefts {
        if let Some(effect) = state.combat.tactics.stolen_spell_effects.remove(&id) {
            for borrowed in effect.borrowed_keys.values() {
                state.combat.combat_state.effects.remove(borrowed);
            }
            for key in effect.original_stench.keys() {
                state.combat.combat_state.stench.remove(key);
            }
        }
    }
    state
        .combat
        .combat_state
        .effects
        .retain(|_, effect| effect.casting != casting || effect.target != target);
    state
        .combat
        .combat_state
        .stench
        .retain(|_, aura| aura.casting != casting || aura.target != target);
}

pub(crate) fn return_expired_effects(state: &mut ClassPlay, facts: &mut Vec<String>) {
    let now = state.scene.encounter.seconds;
    let finished: Vec<_> = state
        .combat
        .tactics
        .stolen_spell_effects
        .iter()
        .filter(|(_, effect)| {
            effect.returns_at <= now
                || effect
                    .original
                    .values()
                    .all(|condition| condition.expires <= now)
        })
        .map(|(id, _)| id.clone())
        .collect();
    for id in finished {
        let Some(effect) = state.combat.tactics.stolen_spell_effects.remove(&id) else {
            continue;
        };
        for (key, original) in effect.original {
            let still_exists = if effect.gained {
                effect
                    .borrowed_keys
                    .get(&key)
                    .and_then(|borrowed| state.combat.combat_state.effects.remove(borrowed))
                    .is_some()
            } else {
                true
            };
            if still_exists && original.expires > now {
                state
                    .combat
                    .combat_state
                    .effects
                    .entry(key)
                    .or_insert(original);
            }
        }
        for (key, original) in effect.original_stench {
            let survived =
                !effect.gained || state.combat.combat_state.stench.remove(&key).is_some();
            let restored_condition = state.combat.combat_state.effects.values().any(|condition| {
                condition.casting == original.casting
                    && condition.target == original.target
                    && condition.expires > now
                    && matches!(
                        condition.condition,
                        pcgen_core::combat::SpellCondition::Paralyzed
                    )
            });
            if survived && original.expires > now && restored_condition {
                state
                    .combat
                    .combat_state
                    .stench
                    .entry(key)
                    .or_insert(original);
            }
        }
        for (key, exposure) in effect.stench_exposures {
            if state
                .combat
                .combat_state
                .stench
                .contains_key(&exposure.aura)
            {
                state
                    .combat
                    .combat_state
                    .exposures
                    .entry(key)
                    .or_insert(exposure);
            }
        }
        facts.push(format!("Spell-effect theft {id} ends: surviving unexpired conditions return; expired or removed borrowed conditions do not revive."));
    }
}

#[derive(Debug, Clone, Copy)]
pub struct StealWillingSpellEffect<'a> {
    pub target: &'a str,
    pub requested: &'a str,
    pub random_roll: Option<u32>,
    pub can_affect_self: bool,
    pub dispelable: bool,
    pub standard_available: bool,
}

impl Engine {
    pub fn steal_willing_spell_effect(
        &self,
        d: &CharacterDraft,
        req: StealWillingSpellEffect<'_>,
    ) -> EngineResult<PlayResult> {
        crate::native_charge::require_ordinary_action(d).map_err(EngineError::from_legacy)?;
        let mut result = self.transfer_spell_effect(d, req, false)?;
        crate::reactive_actions::spend_standard_action(&mut result.state)
            .map_err(EngineError::from_legacy)?;
        result.facts.push("Willing spell-effect theft spends one standard action even when the executed attempt transfers no effect; actual own-turn tracking records the expenditure.".into());
        Ok(result)
    }

    pub(crate) fn steal_hostile_spell_effect(
        &self,
        d: &CharacterDraft,
        request: &pcgen_core::spelltheft::StealSpellEffectAttack,
    ) -> EngineResult<PlayResult> {
        self.transfer_spell_effect(
            d,
            StealWillingSpellEffect {
                target: &request.target,
                requested: &request.casting,
                random_roll: request.random_roll,
                can_affect_self: request.can_affect_self,
                dispelable: request.dispelable,
                standard_available: false,
            },
            true,
        )
    }

    pub fn queue_steal_effect_attack(
        &self,
        d: &CharacterDraft,
        request: pcgen_core::spelltheft::StealSpellEffectAttack,
    ) -> EngineResult<PlayResult> {
        crate::spellthief::require_supernatural_use(d, "self")?;
        if d.level_in_class("Spellthief") < 2
            || d.class_play
                .combat
                .tactics
                .spellthief_supernatural_suppressed
            || d.class_play.combat.tactics.steal_effect_attack.is_some()
        {
            return Err(EngineError::rule_failure(
                "Require unsuppressed Spellthief 2 and no pending effect theft",
            ));
        }
        let sneak = d
            .class_play
            .combat
            .tactics
            .rogue_sneak_attack
            .as_ref()
            .filter(|sneak| sneak.target == request.target)
            .ok_or_else(|| {
                EngineError::rule_failure(
                    "Queue a qualified Sneak Attack against this target first",
                )
            })?;
        let required =
            1 + usize::from(
                d.class_play
                    .combat
                    .tactics
                    .steal_spell_attack
                    .as_ref()
                    .is_some_and(|effect| effect.target == request.target),
            ) + usize::from(
                d.class_play
                    .combat
                    .tactics
                    .steal_energy_attack
                    .as_ref()
                    .is_some_and(|effect| effect.target == request.target),
            ) + 3 * usize::from(
                d.class_play
                    .combat
                    .tactics
                    .steal_sr_attack
                    .as_ref()
                    .is_some_and(|effect| effect.target == request.target),
            ) + usize::from(
                d.class_play
                    .combat
                    .tactics
                    .steal_sla_attack
                    .as_ref()
                    .is_some_and(|effect| effect.target == request.target),
            );
        if sneak.dice.len() < required || crate::rogue_strike::sneak_damage(d, sneak)? <= 0 {
            return Err(EngineError::rule_failure(
                "Not enough independent Sneak Attack d6 remain for this effect-theft substitution",
            ));
        }
        let mut state = d.class_play.clone();
        state.combat.tactics.steal_effect_attack = Some(request);
        crate::primitives::sla::finish_checked(
            state,
            true,
            vec!["Spell-effect theft declared for the next native melee Sneak Attack; one distinct d6 is forgone on a qualified hit, with source-level and dispel/target legality checks at resolution.".into()],
        )
    }

    pub fn clear_steal_effect_attack(&self, d: &CharacterDraft) -> EngineResult<PlayResult> {
        let mut state = d.class_play.clone();
        state.combat.tactics.steal_effect_attack = None;
        crate::primitives::sla::finish_checked(
            state,
            true,
            vec!["Spell-effect theft declaration cleared.".into()],
        )
    }

    fn transfer_spell_effect(
        &self,
        d: &CharacterDraft,
        req: StealWillingSpellEffect<'_>,
        hostile: bool,
    ) -> EngineResult<PlayResult> {
        let StealWillingSpellEffect {
            target,
            requested,
            random_roll,
            can_affect_self,
            dispelable,
            standard_available,
        } = req;
        crate::spellthief::require_supernatural_use(d, "self")?;
        crate::monk_actions::require_action_available(d).map_err(EngineError::from_legacy)?;
        let level = d.level_in_class("Spellthief");
        let now = d.class_play.scene.encounter.seconds;
        if level < 2
            || !hostile && !standard_available
            || d.class_play
                .combat
                .tactics
                .spellthief_supernatural_suppressed
        {
            return Err(EngineError::rule_failure(
                "Effect theft requires Spellthief 2, the appropriate action and unsuppressed power",
            ));
        }
        let thief = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or_else(|| EngineError::missing_evidence("Register self"))?;
        let actor = d
            .class_play
            .scene
            .actors
            .get(target)
            .ok_or_else(|| EngineError::missing_evidence("Register target"))?;
        if target == "self"
            || actor.dead
            || !hostile && !actor.willing()
            || thief.dead
            || thief.unconscious
            || crate::bard::fascinated(d, "self")
            || crate::combat::condition(&d.class_play, "self", "paralyzed")
            || !hostile && crate::targeting::distance(thief, actor) > thief.touch_reach_feet
            || !matches!(
                actor.path,
                pcgen_core::class_play::TargetPath::Clear
                    | pcgen_core::class_play::TargetPath::Obscured
            )
        {
            return Err(EngineError::rule_failure(
                "Require an accessible target while able to act; willing use requires touch",
            ));
        }
        if !hostile {
            crate::monk_actions::require_same_plane(&d.class_play, "self", target)?;
        }
        let candidates: std::collections::BTreeSet<_> = d
            .class_play
            .combat
            .combat_state
            .effects
            .values()
            .filter(|condition| {
                condition.target == target
                    && condition.expires > now
                    && d.class_play
                        .scene
                        .cast_effects
                        .get(&condition.casting)
                        .is_some_and(|cast| matches!(cast.origin, EffectOrigin::Spell))
            })
            .map(|condition| condition.casting.clone())
            .collect();
        if candidates.is_empty() {
            return crate::primitives::sla::finish_checked(
                d.class_play.clone(),
                false,
                vec!["Effect theft attempted; no registered ongoing source spell conditions affect this target.".into()],
            );
        }
        let casting = if candidates.contains(requested) {
            requested.to_owned()
        } else {
            random_roll
                .and_then(|die| die.checked_sub(1))
                .and_then(|index| candidates.iter().nth(index as usize))
                .cloned()
                .ok_or_else(|| {
                    EngineError::invalid_input(format!(
                        "Choose a present source casting or uniform GM roll 1-{}",
                        candidates.len()
                    ))
                })?
        };
        let cast = d
            .class_play
            .scene
            .cast_effects
            .get(&casting)
            .ok_or_else(|| EngineError::missing_evidence("Original source casting unavailable"))?;
        if !dispelable || ordinary_dispel_immune(&cast.spell) {
            return crate::primitives::sla::finish_checked(
                d.class_play.clone(),
                false,
                vec![format!(
                    "Steal Spell Effect attempted against {casting}: the source spell is immune to Dispel Magic. No effect transfers or is suppressed; the committed touch or Sneak Attack substitution remains spent."
                )],
            );
        }
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(EngineError::rule_failure(snapshot.diagnostics.join("; ")));
        }
        let cap = i64::from(level)
            + i64::from(
                (*snapshot
                    .stats
                    .get("CHA")
                    .ok_or_else(|| EngineError::missing_evidence("Charisma unavailable"))?
                    - 10)
                    .div_euclid(2),
            );
        if i64::from(cast.caster_level) > cap {
            return crate::primitives::sla::finish_checked(
                d.class_play.clone(),
                false,
                vec![format!(
                    "Steal Spell Effect attempted against {casting}: original caster level {} exceeds the current limit {cap}. No effect transfers or is suppressed; the committed touch or Sneak Attack substitution remains spent.",
                    cast.caster_level
                )],
            );
        }
        let definition = self
            .pack()
            .spells
            .values()
            .find(|spell| {
                spell.name.eq_ignore_ascii_case(&cast.spell)
                    || spell.id.eq_ignore_ascii_case(&cast.spell)
            })
            .ok_or_else(|| EngineError::rule_data("Source spell definition unavailable"))?;
        let personal = definition.profile.range == pcgen_core::magic::SpellRange::Personal;
        let magical_type = self
            .magical_creature_type(d, "self")
            .map_err(EngineError::from_legacy)?;
        let oversized =
            self.exceeds_spell_target_size(d, "self", definition.profile.targeting.as_ref())?;
        let incompatible = definition.profile.targeting.as_ref().is_some_and(|rule| {
            rule.living_only && !thief.living()
                || !rule.creature_types.is_empty()
                    && !rule
                        .creature_types
                        .iter()
                        .any(|kind| kind.eq_ignore_ascii_case(&magical_type))
        });
        let original_caster = cast.caster_actor.as_deref().unwrap_or(match &cast.origin {
            pcgen_core::class_play::EffectOrigin::Spell => "self",
            pcgen_core::class_play::EffectOrigin::SpellLike { actor_id, .. } => actor_id.as_str(),
        });
        let familiar_eligible =
            self.familiar_spell_target_eligible(d, &definition.name, original_caster, "self");
        let gained =
            can_affect_self && !personal && !incompatible && !oversized && familiar_eligible;
        apply_stolen_spell_effect_transfer(d, target, casting, level, gained)
    }
}

fn apply_stolen_spell_effect_transfer(
    d: &CharacterDraft,
    target: &str,
    casting: String,
    level: u32,
    gained: bool,
) -> EngineResult<PlayResult> {
    let now = d.class_play.scene.encounter.seconds;
    let mut state = d.class_play.clone();
    let id = format!(
        "effect-theft-{}-{}",
        state.revision,
        state.combat.tactics.stolen_spell_effects.len()
    );
    let original: std::collections::BTreeMap<_, _> = state
        .combat
        .combat_state
        .effects
        .iter()
        .filter(|(_, condition)| {
            condition.casting == casting && condition.target == target && condition.expires > now
        })
        .map(|(key, condition)| (key.clone(), condition.clone()))
        .collect();
    let returns_at = now
        .checked_add(u64::from(level) * 60)
        .ok_or_else(|| EngineError::overflow("Time overflow"))?;
    let mut borrowed_keys = std::collections::BTreeMap::new();
    let original_stench: std::collections::BTreeMap<_, _> = state
        .combat
        .combat_state
        .stench
        .iter()
        .filter(|(_, aura)| aura.casting == casting && aura.target == target && aura.expires > now)
        .map(|(key, aura)| (key.clone(), aura.clone()))
        .collect();
    let stench_exposures = state
        .combat
        .combat_state
        .exposures
        .iter()
        .filter(|(_, exposure)| original_stench.contains_key(&exposure.aura))
        .map(|(key, exposure)| (key.clone(), exposure.clone()))
        .collect();
    for (key, condition) in &original {
        state.combat.combat_state.effects.remove(key);
        if gained {
            let borrowed = format!("{id}:{key}");
            let mut condition = condition.clone();
            condition.target = "self".into();
            condition.expires = condition.expires.min(returns_at);
            state
                .combat
                .combat_state
                .effects
                .insert(borrowed.clone(), condition);
            borrowed_keys.insert(key.clone(), borrowed);
        }
    }
    for (key, aura) in &original_stench {
        state.combat.combat_state.stench.remove(key);
        if gained {
            let mut borrowed = aura.clone();
            borrowed.target = "self".into();
            borrowed.expires = borrowed.expires.min(returns_at);
            state
                .combat
                .combat_state
                .stench
                .insert(key.clone(), borrowed);
        }
    }
    state.combat.tactics.stolen_spell_effects.insert(
        id.clone(),
        StolenSpellEffect {
            target: target.into(),
            casting: casting.clone(),
            returns_at,
            gained,
            original,
            borrowed_keys,
            original_stench,
            stench_exposures,
        },
    );
    crate::feature_resolution::refresh_aura_conditions(&mut state);
    crate::primitives::sla::finish_checked(
        state,
        true,
        vec![format!(
            "Steal Spell Effect {id}: source {casting} suppressed on {target} until {returns_at} or original expiry; gained on self {gained}. Original caster level and source expiration are preserved. Ineligible/personal spells still lose their effect on the original target during this interval."
        )],
    )
}
