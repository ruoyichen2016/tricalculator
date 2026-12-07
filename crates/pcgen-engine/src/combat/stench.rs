//! Ghoul Touch stench aura exposure tracking, class poison-immunity rechecks,
//! spell resistance resolution, and Fortitude saving throws.

use super::conditions::immune;
use crate::{class_play::PlayResult, CharacterDraft, Engine, EngineError, EngineResult};
use pcgen_core::{class_play::*, combat::*};
use std::collections::BTreeSet;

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
    let combat_state = &mut s.combat.combat_state;
    combat_state
        .exposures
        .retain(|id, e| e.saved.is_some() || present.contains(id));
    for id in present {
        if !combat_state.exposures.contains_key(&id) {
            if let Some((key, aura)) = combat_state
                .stench
                .iter()
                .find(|(key, _)| id.starts_with(&format!("{key}:")))
            {
                let target = id[key.len() + 1..].to_string();
                combat_state.exposures.insert(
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
    combat_state
        .exposures
        .retain(|_, e| combat_state.stench.contains_key(&e.aura));
}

fn validate_class_immune_stench_recheck(
    d: &CharacterDraft,
    aura: &StenchAura,
    target_id: &str,
) -> EngineResult<()> {
    let origin = d
        .class_play
        .scene
        .actors
        .get(&aura.target)
        .ok_or_else(|| EngineError::missing_evidence("Stench source missing"))?;
    let target = d
        .class_play
        .scene
        .actors
        .get(target_id)
        .ok_or_else(|| EngineError::missing_evidence("Exposed actor missing"))?;
    let paralyzed_active = d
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
        });
    if aura.expires <= d.class_play.scene.encounter.seconds
        || origin.dead
        || !target.living()
        || crate::monk_actions::actor_plane(&d.class_play, target_id)
            != crate::monk_actions::actor_plane(&d.class_play, &aura.target)
        || crate::targeting::distance(origin, target) > aura.radius_feet
        || !paralyzed_active
    {
        return Err(EngineError::rule_failure(
            "Class immunity recheck requires a current active stench exposure",
        ));
    }
    Ok(())
}

impl Engine {
    /// Reopen immunity-only closures after a native class protection change.
    /// Rolled saves and existing sickened effects are never replayed here.
    pub(crate) fn reopen_class_immune_stench(
        &self,
        d: &CharacterDraft,
        state: &mut ClassPlay,
    ) -> EngineResult<()> {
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
    ) -> EngineResult<PlayResult> {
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
            .ok_or_else(|| EngineError::missing_evidence("No current pending stench exposure"))?;
        let aura = input
            .class_play
            .combat
            .combat_state
            .stench
            .get(&exposure.aura)
            .ok_or_else(|| EngineError::rule_failure("Stench expired"))?;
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
            .ok_or_else(|| EngineError::missing_evidence("Original stench casting missing"))?;
        if cast.bypass_sr || cast.sr_results.contains_key(&exposure.target) {
            return Err(EngineError::rule_failure(
                "Stench casting bypasses SR or already has this recipient's one SR result",
            ));
        }
        if crate::spell_resistance::lowered(&input, &exposure.target, false)? {
            return Err(EngineError::rule_failure("Current lowered SR does not permit a penetration check; resolve the exposure instead"));
        }
        let defense = self.encounter_spell_defenses(&input, &exposure.target)?;
        let immunity = self
            .encounter_protections(&input, &exposure.target)?
            .spell_immunity;
        if defense.spell_resistance == 0 && !immunity {
            return Err(EngineError::rule_failure(
                "No current stench recipient spell resistance",
            ));
        }
        let source = cast.caster_actor.as_deref().unwrap_or("self");
        if source == exposure.target {
            return Err(EngineError::rule_failure(
                "The original caster is excluded from its stench",
            ));
        }
        let mut facts = Vec::new();
        let resisted = if immunity {
            facts.push(
                "SR-style immunity prevents this Ghoul Touch stench; no penetration roll.".into(),
            );
            true
        } else {
            let die = roll.filter(|die| (1..=20).contains(die)).ok_or_else(|| {
                EngineError::invalid_input("Supply the original caster's SR-check d20")
            })?;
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
            facts.push(format!(
                "Stench SR: {die} + original CL {} + penetration {} + Spell Power {power} + Planes aura {planar} = {total} vs {}; no automatic natural 1/20 result.",
                cast.caster_level, cast.penetration_bonus, defense.spell_resistance
            ));
            total < i64::from(defense.spell_resistance)
        };
        let mut state = d.class_play.clone();
        state
            .scene
            .cast_effects
            .get_mut(&casting)
            .ok_or_else(|| EngineError::missing_evidence("Original casting disappeared"))?
            .sr_results
            .insert(exposure.target.clone(), resisted);
        facts.push(format!(
            "Original casting {casting}: recipient {} resisted {resisted}; result retained for later encounters with this same casting, without rolling a Fortitude save.",
            exposure.target
        ));
        crate::feature_resolution::finish(state, true, facts)
    }

    pub fn resolve_stench_exposure(
        &self,
        d: &CharacterDraft,
        id: &str,
        roll: u32,
    ) -> EngineResult<PlayResult> {
        self.resolve_stench_exposure_optional(d, id, Some(roll))
    }

    fn apply_stench_conditional_save_adjustments(
        &self,
        input: &mut CharacterDraft,
        target: &str,
        casting: &CastEffect,
        facts: &mut Vec<String>,
    ) -> EngineResult<()> {
        // Source traits belong to the original caster, never the paralyzed
        // creature emitting the odor or a later recipient of a stolen effect.
        let adj = self.spell_save_adjustments(
            input,
            target,
            casting,
            pcgen_core::magic::SaveKind::Fortitude,
        )?;
        let source_actor = crate::spell_saves::spell_source_actor(casting).to_string();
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
        // `effective_save` already adds familiar resistance and the
        // unconditional morale component, so only the excess is added here.
        let conditional = adj.over_save_bonus()?;
        if conditional != 0 {
            let defense = input
                .class_play
                .scene
                .defenses
                .get_mut(target)
                .ok_or_else(|| {
                    EngineError::missing_evidence("Stench recipient saving throws unavailable")
                })?;
            defense.fortitude = defense
                .fortitude
                .checked_add(conditional)
                .ok_or_else(|| EngineError::overflow("Stench conditional Fortitude overflow"))?;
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
        Ok(())
    }

    pub fn resolve_stench_exposure_optional(
        &self,
        d: &CharacterDraft,
        id: &str,
        roll: Option<u32>,
    ) -> EngineResult<PlayResult> {
        let next_ledger = super::ledger::check_stench_lockout_and_stage(d, id)?;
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
            let play = crate::feature_resolution::finish(
                current.class_play,
                false,
                vec![format!(
                    "{id}: pending stench exposure ended before resolution; no save or sickened condition is applied."
                )],
            )?;
            return super::ledger::finalize_stench_exposure_ledger(next_ledger, id, play);
        }
        let d = &current;
        let e = d
            .class_play
            .combat
            .combat_state
            .exposures
            .get(id)
            .ok_or_else(|| EngineError::missing_evidence("Unknown stench exposure"))?;
        if e.saved.is_some() && !e.class_poison_immune {
            return Err(EngineError::rule_failure("Exposure already resolved"));
        }
        let aura = d
            .class_play
            .combat
            .combat_state
            .stench
            .get(&e.aura)
            .ok_or_else(|| EngineError::rule_failure("Stench expired"))?;
        if e.class_poison_immune {
            validate_class_immune_stench_recheck(d, aura, &e.target)?;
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
            let exposure = s
                .combat
                .combat_state
                .exposures
                .get_mut(id)
                .ok_or_else(|| EngineError::missing_evidence("Unknown stench exposure"))?;
            exposure.saved = Some(true);
            exposure.class_poison_immune = true;
            let play = crate::feature_resolution::finish(
                s,
                true,
                vec![format!(
                    "{}: Ghoul Touch stench exposure closed by current class poison immunity; no saving throw rolled.",
                    e.target
                )],
            )?;
            return super::ledger::finalize_stench_exposure_ledger(next_ledger, id, play);
        }
        let roll = roll.ok_or_else(|| {
            EngineError::missing_evidence(
                "Stench Fortitude d20 required without current class poison immunity",
            )
        })?;
        // This secondary saving throw belongs to the original casting. Do not
        // lose Spellgrace merely because it resolves through the aura workflow.
        let casting = input
            .class_play
            .scene
            .cast_effects
            .get(&aura.casting)
            .cloned()
            .ok_or_else(|| {
                EngineError::missing_evidence(
                    "Stench saving throw requires its original casting origin",
                )
            })?;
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
            return Err(EngineError::rule_failure("Resolve this recipient's original stench casting SR check before its Fortitude save"));
        }
        self.apply_stench_conditional_save_adjustments(
            &mut input, &e.target, &casting, &mut facts,
        )?;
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
        let exposure = s
            .combat
            .combat_state
            .exposures
            .get_mut(id)
            .ok_or_else(|| EngineError::missing_evidence("Unknown stench exposure"))?;
        exposure.saved = Some(saved);
        exposure.class_poison_immune = false;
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
        let play = crate::feature_resolution::finish(s, true, facts)?;
        super::ledger::finalize_stench_exposure_ledger(next_ledger, id, play)
    }
}
