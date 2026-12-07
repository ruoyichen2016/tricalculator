//! CAd p.17 Steal Spell Resistance: independent timed SR gain and fixed target loss.
use crate::{class_play::PlayResult, CharacterDraft, Engine, EngineError, EngineResult};

pub(crate) fn spell_resistance(d: &CharacterDraft, target: &str, base: u32) -> u32 {
    if d.class_play
        .combat
        .tactics
        .spellthief_supernatural_suppressed
    {
        return base;
    }
    let active = || {
        d.class_play
            .combat
            .tactics
            .stolen_spell_resistance
            .iter()
            .filter(|effect| effect.expires > d.class_play.scene.encounter.seconds)
    };
    let loss = if active().any(|effect| effect.target == target) {
        5
    } else {
        0
    };
    let gained = if target == "self" {
        active().map(|effect| effect.gained).max().unwrap_or(0)
    } else {
        0
    };
    base.saturating_sub(loss).max(gained)
}

impl Engine {
    pub fn steal_willing_spell_resistance(
        &self,
        d: &CharacterDraft,
        target: &str,
        source: &str,
        source_expires: Option<u64>,
        standard_available: bool,
    ) -> EngineResult<PlayResult> {
        crate::native_charge::require_ordinary_action(d).map_err(EngineError::from_legacy)?;
        let mut result = self.transfer_spell_resistance(
            d,
            target,
            source,
            source_expires,
            standard_available,
            false,
        )?;
        crate::reactive_actions::spend_standard_action(&mut result.state)
            .map_err(EngineError::from_legacy)?;
        result.facts.push("Willing spell-resistance theft spends one standard action even when the executed attempt finds no SR; actual own-turn tracking records the expenditure.".into());
        Ok(result)
    }

    pub(crate) fn steal_hostile_spell_resistance(
        &self,
        d: &CharacterDraft,
        request: &pcgen_core::spelltheft::StealSpellResistanceAttack,
    ) -> EngineResult<PlayResult> {
        self.transfer_spell_resistance(
            d,
            &request.target,
            &request.source,
            request.source_expires,
            false,
            true,
        )
    }

    pub fn queue_steal_sr_attack(
        &self,
        d: &CharacterDraft,
        request: pcgen_core::spelltheft::StealSpellResistanceAttack,
    ) -> EngineResult<PlayResult> {
        crate::ambush::require_sr_theft_compatible(d, &request.target)?;
        if d.class_play
            .martial_stealth
            .eldritch_erosion_attack
            .as_ref()
            .is_some_and(|attack| attack.target == request.target)
        {
            return Err(EngineError::not_implemented(
                "Resolve or clear Eldritch Erosion before declaring overlapping SR theft; their reduction-floor ordering is not implemented",
            ));
        }
        crate::spellthief::require_supernatural_use(d, "self")?;
        if d.level_in_class("Spellthief") < 15
            || d.class_play
                .combat
                .tactics
                .spellthief_supernatural_suppressed
            || d.class_play.combat.tactics.steal_sr_attack.is_some()
        {
            return Err(EngineError::rule_failure(
                "Require unsuppressed Spellthief 15 and no pending SR theft",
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
        let other = usize::from(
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
        );
        if sneak.dice.len() < 3 + other
            || crate::rogue_strike::sneak_damage(d, sneak)? <= 0
            || request.source.trim().is_empty()
            || !d.class_play.scene.defenses.contains_key(&request.target)
        {
            return Err(EngineError::rule_failure(
                "SR theft needs three distinct Sneak Attack d6 plus dice for other substitutions, registered target defenses and an SR source",
            ));
        }
        let mut state = d.class_play.clone();
        state.combat.tactics.steal_sr_attack = Some(request);
        crate::primitives::sla::finish_checked(
            state,
            true,
            vec!["Steal Spell Resistance declared for the next melee Sneak Attack; forgo three distinct d6 on a qualified hit. Misses and different targets consume the declaration.".into()],
        )
    }

    pub fn clear_steal_sr_attack(&self, d: &CharacterDraft) -> EngineResult<PlayResult> {
        let mut state = d.class_play.clone();
        state.combat.tactics.steal_sr_attack = None;
        crate::primitives::sla::finish_checked(
            state,
            true,
            vec!["Pending SR-theft attack cleared.".into()],
        )
    }

    fn transfer_spell_resistance(
        &self,
        d: &CharacterDraft,
        target: &str,
        source: &str,
        source_expires: Option<u64>,
        standard_available: bool,
        hostile: bool,
    ) -> EngineResult<PlayResult> {
        crate::ambush::require_sr_theft_compatible(d, target)?;
        crate::spellthief::require_supernatural_use(d, "self")?;
        crate::monk_actions::require_action_available(d).map_err(EngineError::from_legacy)?;
        let level = d.level_in_class("Spellthief");
        let now = d.class_play.scene.encounter.seconds;
        if level < 15
            || !hostile && !standard_available
            || d.class_play
                .combat
                .tactics
                .spellthief_supernatural_suppressed
            || source.trim().is_empty()
            || source.len() > 4000
        {
            return Err(EngineError::rule_failure(
                "Steal Spell Resistance requires Spellthief 15, the appropriate action, unsuppressed power and a source",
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
        if d.class_play
            .combat
            .tactics
            .stolen_spell_resistance
            .iter()
            .any(|effect| effect.target == target && effect.expires > now)
        {
            return Err(EngineError::rule_failure(
                "This creature's stolen spell resistance has not yet returned",
            ));
        }
        let original = self.encounter_spell_defenses(d, target)?.spell_resistance;
        if original == 0 {
            return crate::primitives::sla::finish_checked(
                d.class_play.clone(),
                false,
                vec![
                    "Spell-resistance theft attempted; target has no registered spell resistance."
                        .into(),
                ],
            );
        }
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(EngineError::rule_failure(snapshot.diagnostics.join("; ")));
        }
        let rounds = (*snapshot
            .stats
            .get("CHA")
            .ok_or_else(|| EngineError::missing_evidence("Charisma unavailable"))?
            - 10)
            .div_euclid(2)
            .max(1) as u64;
        let expires = now
            .checked_add(rounds * 6)
            .ok_or_else(|| EngineError::overflow("Time overflow"))?
            .min(source_expires.unwrap_or(u64::MAX));
        if expires <= now {
            return Err(EngineError::rule_failure(
                "Temporary SR source already expired",
            ));
        }
        let gained = level
            .checked_add(5)
            .ok_or_else(|| EngineError::overflow("Spell resistance overflow"))?
            .min(original);
        let mut state = d.class_play.clone();
        state
            .combat
            .tactics
            .stolen_spell_resistance
            .retain(|effect| effect.expires > now);
        state.combat.tactics.stolen_spell_resistance.push(
            pcgen_core::spelltheft::SpellResistanceTheft {
                target: target.into(),
                original,
                gained,
                expires,
                source: source.into(),
            },
        );
        crate::primitives::sla::finish_checked(
            state,
            true,
            vec![format!(
                "Steal Spell Resistance via {}: target SR {original} reduced by five, minimum zero; thief gains SR {gained} until {expires}. Duration {rounds} rounds, capped by temporary-source expiry. Independent SR uses the highest value and never adds; same target cannot be reused until this theft ends.",
                if hostile {
                    "Sneak Attack substitution"
                } else {
                    "standard-action willing touch"
                }
            )],
        )
    }
}
