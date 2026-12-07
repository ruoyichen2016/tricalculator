//! CAd p.17: successful-save absorption before impact; no post-damage rollback.
use crate::{CharacterDraft, Engine, EngineError, EngineResult};
use pcgen_core::{
    class_play::{CastEffect, ClassPlay, EffectOrigin},
    spelltheft::{AbsorbSpellRequest, StolenSpell, TheftSpell},
};

fn store_absorbed_spell(
    d: &CharacterDraft,
    casting: &str,
    cast: &CastEffect,
    request: &AbsorbSpellRequest,
    level: u32,
    facts: &mut Vec<String>,
) -> EngineResult<ClassPlay> {
    let now = d.class_play.scene.encounter.seconds;
    let mut state = d.class_play.clone();
    state
        .combat
        .tactics
        .stolen_spells
        .retain(|_, spell| spell.expires > now);
    let mut discarded = std::collections::BTreeSet::new();
    for id in &request.discard {
        if !discarded.insert(id) || state.combat.tactics.stolen_spells.remove(id).is_none() {
            return Err(EngineError::invalid_input(
                "Discard each existing stored spell at most once",
            ));
        }
    }
    let cost = |spell_level: u32| {
        if spell_level == 0 {
            1u64
        } else {
            u64::from(spell_level) * 2
        }
    };
    let total = state
        .combat
        .tactics
        .stolen_spells
        .values()
        .map(|spell| cost(spell.spell.level))
        .sum::<u64>()
        + cost(request.spell_level);
    if total > u64::from(level) * 2 {
        return Err(EngineError::rule_failure(
            "Choose enough stored spells to lose before absorbing; normal half-level storage capacity applies",
        ));
    }
    let prepared_metamagic = cast
        .prepared_metamagic
        .iter()
        .map(|rule| {
            serde_json::to_value(rule)
                .ok()
                .and_then(|value| value.as_str().map(str::to_owned))
                .ok_or_else(|| EngineError::rule_data("Original metamagic identity unavailable"))
        })
        .collect::<EngineResult<Vec<_>>>()?;
    let id = format!("absorbed-{casting}-{}", cast.round);
    if state.combat.tactics.stolen_spells.contains_key(&id) {
        return Err(EngineError::rule_failure(
            "This source event has already been absorbed",
        ));
    }
    state.combat.tactics.stolen_spells.insert(
        id.clone(),
        StolenSpell {
            owner: format!("casting:{casting}"),
            stolen_at: now,
            expires: now
                .checked_add(3600)
                .ok_or_else(|| EngineError::overflow("Time overflow"))?,
            spell: TheftSpell {
                source_class: cast
                    .donor_source_class
                    .clone()
                    .or_else(|| cast.source_class.clone()),
                spell: cast.spell.clone(),
                level: request.spell_level,
                caster_level: u32::try_from(cast.caster_level)
                    .map_err(|_| EngineError::rule_failure("Negative original caster level"))?,
                save_dc: cast.save_dc,
                arcane: request.arcane,
                prepared_metamagic,
            },
        },
    );
    if level >= 20 {
        state.combat.tactics.immediate_absorption =
            Some(pcgen_core::spelltheft::ImmediateAbsorption {
                spell_id: id.clone(),
                available_revision: state
                    .revision
                    .checked_add(1)
                    .ok_or_else(|| EngineError::overflow("Revision overflow"))?,
            });
        facts.push(
            "Spellthief 20: this just-absorbed energy can be used immediately before another committed transition, with an available immediate action.".into(),
        );
    }
    facts.push(format!(
        "Absorbed source spell stored as {id}; no self effect, one-hour storage and ordinary stolen-energy capacity. Original CL/DC and declared source arcane/divine classification preserved."
    ));
    Ok(state)
}

impl Engine {
    pub(crate) fn absorb_spell_before_impact(
        &self,
        d: &CharacterDraft,
        casting: &str,
        request: &AbsorbSpellRequest,
        facts: &mut Vec<String>,
    ) -> EngineResult<Option<ClassPlay>> {
        crate::spellthief::require_supernatural_use(d, "self")?;
        if d.spellthief_substitutions
            .contains(&pcgen_core::spelltheft::SpellthiefSubstitution::Spelleater)
        {
            return Err(EngineError::rule_failure(
                "Spelleater replaces Absorb Spell, including its improved immediate-reuse path",
            ));
        }
        let level = d.level_in_class("Spellthief");
        if level < 7
            || d.class_play
                .combat
                .tactics
                .spellthief_supernatural_suppressed
            || !request.targeted_not_area
            || !(1..=20).contains(&request.die)
        {
            return Err(EngineError::invalid_input(
                "Absorb Spell requires Spellthief 7, unsuppressed power, an actual targeted spell and a class-level-check d20",
            ));
        }
        let cast = d
            .class_play
            .scene
            .cast_effects
            .get(casting)
            .ok_or_else(|| EngineError::missing_evidence("Original casting unavailable"))?;
        if !matches!(cast.origin, EffectOrigin::Spell) || cast.shared_damage {
            return Err(EngineError::rule_failure(
                "Absorb Spell cannot absorb spell-like, area or effect spells",
            ));
        }
        let definition = self
            .pack()
            .spells
            .values()
            .find(|spell| {
                spell.name.eq_ignore_ascii_case(&cast.spell)
                    || spell.id.eq_ignore_ascii_case(&cast.spell)
            })
            .ok_or_else(|| EngineError::rule_data("Original spell definition unavailable"))?;
        if definition.is_psionic {
            return Err(EngineError::rule_failure(
                "Absorb Spell does not absorb psionic powers through the ordinary spell path",
            ));
        }
        if cast
            .original_resource_spell_level
            .is_some_and(|actual| actual != request.spell_level)
        {
            return Err(EngineError::rule_failure(
                "Absorption level must match the recorded original spell resource, including its prepared metamagic level",
            ));
        }
        if cast
            .original_arcane
            .is_some_and(|arcane| arcane != request.arcane)
        {
            return Err(EngineError::rule_failure(
                "Absorption classification conflicts with the recorded original casting",
            ));
        }
        if cast
            .original_base_spell_level
            .is_some_and(|minimum| request.spell_level < minimum)
        {
            return Err(EngineError::rule_failure(
                "Absorption cannot declare a level below the recorded original spell level",
            ));
        }
        if definition
            .profile
            .damage
            .as_ref()
            .is_some_and(|damage| damage.area)
        {
            return Err(EngineError::rule_failure("Area spell cannot be absorbed"));
        }
        if request.spell_level > (level / 2).clamp(1, 9) {
            return Err(EngineError::rule_failure(
                "Spell level exceeds Steal Spell's current maximum",
            ));
        }
        let total = i64::from(request.die) + i64::from(level);
        let dc = 10 + i64::from(cast.caster_level);
        let passed = total >= dc;
        facts.push(format!(
            "Absorb Spell: class-level check {} + {level} = {total} vs DC {dc}; passed {passed}. Natural 1/20 have no automatic result; failed absorption leaves the normal successful-save result.",
            request.die
        ));
        if !passed {
            return Ok(None);
        }
        let state = store_absorbed_spell(d, casting, cast, request, level, facts)?;
        Ok(Some(state))
    }
}
