//! Encounter spell-defense profiles, recurring damage advancement, and
//! damage-induced concentration resolution.

use crate::{class_play::PlayResult, CharacterDraft, Engine, EngineError, EngineResult};
use pcgen_core::class_play::*;

pub(super) fn validate_defense_bounds(defense: &SpellDefenses) -> EngineResult<()> {
    if [defense.fortitude, defense.reflex, defense.will]
        .iter()
        .any(|v| v.unsigned_abs() > 10000)
        || defense.spell_resistance > 10000
    {
        return Err(EngineError::invalid_input(
            "Defense values outside supported range",
        ));
    }
    Ok(())
}

impl Engine {
    /// Preserve explicit save totals while deriving the active character's SR.
    /// SR from independent sources uses the highest value, never their sum.
    pub fn encounter_spell_defenses(
        &self,
        d: &CharacterDraft,
        target: &str,
    ) -> EngineResult<SpellDefenses> {
        let mut defense = d
            .class_play
            .scene
            .defenses
            .get(target)
            .cloned()
            .ok_or_else(|| {
                EngineError::missing_evidence("Target defenses unavailable; enter known values")
            })?;
        if target == "self" {
            let battle = self.scout_battle_save_context(d)?;
            let input = battle.as_ref().unwrap_or(d);
            if let Some(effective) = self.warlock_luck_save_context(input, target)? {
                let adjusted = effective
                    .class_play
                    .scene
                    .defenses
                    .get(target)
                    .ok_or_else(|| EngineError::rule_failure("Adjusted self saves unavailable"))?;
                defense.fortitude = adjusted.fortitude;
                defense.reflex = adjusted.reflex;
                defense.will = adjusted.will;
            }
            defense.fortitude = defense
                .fortitude
                .checked_add(
                    input
                        .class_play
                        .martial_stealth
                        .scout_battle_save_adjustment,
                )
                .ok_or_else(|| {
                    EngineError::overflow("Scout spell-defense Fortitude adjustment overflow")
                })?;
            defense.fortitude = defense
                .fortitude
                .checked_add(crate::bard_greatness::fortitude_delta(
                    &input.class_play,
                    target,
                ))
                .ok_or_else(|| {
                    EngineError::overflow("Inspire Greatness Fortitude adjustment overflow")
                })?;
            let snapshot = self.evaluate(d);
            if !snapshot.is_available() {
                return Err(EngineError::rule_failure(
                    "Character spell resistance unavailable",
                ));
            }
            if let Some(sr) = snapshot.spell_resistance {
                let sr = u32::try_from(sr).map_err(|_| {
                    EngineError::invalid_input("Negative character spell resistance")
                })?;
                defense.spell_resistance = defense.spell_resistance.max(sr);
            }
        }
        if target != "self" {
            defense.fortitude = defense
                .fortitude
                .checked_add(crate::bard_greatness::fortitude_delta(
                    &d.class_play,
                    target,
                ))
                .ok_or_else(|| {
                    EngineError::overflow(
                        "Recipient Inspire Greatness Fortitude adjustment overflow",
                    )
                })?;
        }
        defense.spell_resistance = defense
            .spell_resistance
            .max(crate::paladin::mount_spell_resistance(d, target));
        defense.spell_resistance = defense
            .spell_resistance
            .max(self.familiar_spell_resistance(d, target)?);
        if let Some(delta) = self.mount_save_adjustments(d, target)? {
            defense.fortitude += delta[0];
            defense.reflex += delta[1];
            defense.will += delta[2];
        }
        defense.spell_resistance =
            crate::spellthief_sr::spell_resistance(d, target, defense.spell_resistance);
        defense.spell_resistance =
            crate::ambush::eldritch_erosion_sr(d, target, defense.spell_resistance)?;
        if crate::spirit_shaman::weakened(&d.class_play, target) {
            defense.spell_resistance = 0;
        }
        Ok(defense)
    }

    pub fn save_spell_defenses(
        &self,
        d: &CharacterDraft,
        id: &str,
        defense: SpellDefenses,
    ) -> EngineResult<PlayResult> {
        if !d.class_play.scene.actors.contains_key(id) {
            return Err(EngineError::missing_evidence(
                "Register this scene actor first",
            ));
        }
        validate_defense_bounds(&defense)?;
        let mut state = d.class_play.clone();
        state.scene.defenses.insert(id.into(), defense);
        if id == "self" {
            state.combat.tactics.warlock_luck_saves_included = None;
        }
        state.revision = state
            .revision
            .checked_add(1)
            .ok_or_else(|| EngineError::overflow("Revision overflow"))?;
        Ok(PlayResult {
            state,
            success: true,
            facts: vec![format!("Saved defenses for {id}")],
        })
    }

    pub fn advance_damage_effect(
        &self,
        d: &CharacterDraft,
        casting: &str,
        end: bool,
    ) -> EngineResult<PlayResult> {
        let mut state = d.class_play.clone();
        let seconds = state.scene.encounter.seconds;
        let c = state
            .scene
            .cast_effects
            .get_mut(casting)
            .ok_or_else(|| EngineError::invalid_input("Unknown casting"))?;
        if c.ended || c.rounds <= 1 {
            return Err(EngineError::rule_failure("No active recurring effect"));
        }
        if !end && c.recurring_damage && seconds > 0 {
            let prefix = format!("{}:", c.round);
            let resolved_at = d
                .class_play
                .scene
                .spell_defense_times
                .get(casting)
                .and_then(|times| {
                    times
                        .iter()
                        .filter(|(key, _)| key.starts_with(&prefix))
                        .map(|(_, seconds)| *seconds)
                        .min()
                })
                .ok_or_else(|| {
                    EngineError::missing_evidence(
                        "Resolve the current recurring damage round with an actual timestamp before advancing it",
                    )
                })?;
            let due = resolved_at
                .checked_add(6)
                .ok_or_else(|| EngineError::overflow("Recurring damage round time overflow"))?;
            if seconds < due {
                return Err(EngineError::rule_failure(format!(
                    "The next recurring damage round is not due until encounter second {due}; advancing it cannot repeat damage or Warmage Edge in the same round"
                )));
            }
        }
        if !end
            && !c
                .resolved
                .keys()
                .any(|key| key.starts_with(&format!("{}:", c.round)))
        {
            return Err(EngineError::rule_failure(
                "Resolve this round before advancing the damage effect",
            ));
        }
        if end {
            c.ended = true;
        } else {
            c.round += 1;
            c.shared_damage_roll = None;
            c.ended = c.round >= c.rounds;
        }
        let facts = vec![format!(
            "{}: round {}/{}; {}",
            c.spell,
            c.round + 1,
            c.rounds,
            if c.ended { "ended" } else { "active" }
        )];
        crate::primitives::sla::finish_checked(state, true, facts)
    }

    pub fn resolve_damage_concentration(
        &self,
        d: &CharacterDraft,
        id: &str,
        roll: u32,
    ) -> EngineResult<PlayResult> {
        if !(1..=20).contains(&roll) {
            return Err(EngineError::invalid_input("Concentration d20 must be 1-20"));
        }
        let check = d
            .class_play
            .scene
            .concentration_checks
            .get(id)
            .ok_or_else(|| EngineError::invalid_input("Unknown concentration check"))?;
        if check.success.is_some() {
            return Err(EngineError::rule_failure(
                "Concentration check already resolved",
            ));
        }
        let spell = d
            .class_play
            .arcane
            .spells
            .get(&check.spell)
            .ok_or_else(|| EngineError::rule_failure("Controlled spell unavailable"))?;
        if spell.ended.is_some() || spell.controller != SpellController::Incantatrix {
            return Err(EngineError::rule_failure("Concentration already ended"));
        }
        let total = self
            .skill_check_total(d, "Concentration", Some(roll), true)
            .map_err(EngineError::from_legacy)?;
        let bonus = total - i64::from(roll);
        let success = total >= check.dc;
        let mut state = if success {
            d.class_play.clone()
        } else {
            self.spell_control(d, &check.spell, &ControlEvent::Lapse)?
                .state
        };
        let fact = format!(
            "{}; d20 {roll} + {bonus}: {} (no automatic natural 1/20 result)",
            check.fact,
            if success {
                "maintained"
            } else {
                "concentration lapsed"
            }
        );
        let c = state
            .scene
            .concentration_checks
            .get_mut(id)
            .ok_or_else(|| EngineError::invalid_input("Unknown concentration check"))?;
        c.success = Some(success);
        c.fact = fact.clone();
        if success {
            state.revision = state
                .revision
                .checked_add(1)
                .ok_or_else(|| EngineError::overflow("Revision overflow"))?;
        }
        Ok(PlayResult {
            state,
            success,
            facts: vec![fact],
        })
    }
}
