//! CAd pp.16-17: resistance theft is a timed nonstacking overlay, never immunity theft.
use crate::{class_play::PlayResult, CharacterDraft, Engine, EngineError, EngineResult};
use pcgen_core::{class_play::Protections, magic::Energy, spelltheft::EnergyResistanceTheft};

pub(crate) fn energy_protection(
    d: &CharacterDraft,
    target: &str,
    base: &Protections,
) -> Protections {
    let mut result = base.clone();
    if d.class_play
        .combat
        .tactics
        .spellthief_supernatural_suppressed
    {
        return result;
    }
    for energy in [
        Energy::Acid,
        Energy::Cold,
        Energy::Electricity,
        Energy::Fire,
        Energy::Sonic,
    ] {
        let active = || {
            d.class_play
                .combat
                .tactics
                .stolen_energy_resistance
                .iter()
                .filter(|effect| {
                    effect.expires > d.class_play.scene.encounter.seconds && effect.energy == energy
                })
        };
        let loss = active()
            .filter(|effect| effect.target == target)
            .map(|effect| effect.amount)
            .max()
            .unwrap_or(0);
        let existing = result
            .resistance
            .get(&energy)
            .copied()
            .unwrap_or(0)
            .saturating_sub(loss);
        let gained = if target == "self" {
            active().map(|effect| effect.amount).max().unwrap_or(0)
        } else {
            0
        };
        result.resistance.insert(energy, existing.max(gained));
    }
    result
}

#[derive(Debug, Clone, Copy)]
pub struct StealWillingEnergyResistance<'a> {
    pub target: &'a str,
    pub requested: Option<Energy>,
    pub random_roll: Option<u32>,
    pub source: &'a str,
    pub source_expires: Option<u64>,
    pub standard_available: bool,
}

impl Engine {
    pub fn steal_willing_energy_resistance(
        &self,
        d: &CharacterDraft,
        req: StealWillingEnergyResistance<'_>,
    ) -> EngineResult<PlayResult> {
        crate::native_charge::require_ordinary_action(d).map_err(EngineError::from_legacy)?;
        let mut result = self.transfer_energy_resistance(d, req, false)?;
        crate::reactive_actions::spend_standard_action(&mut result.state)
            .map_err(EngineError::from_legacy)?;
        result.facts.push("Willing energy-resistance theft spends one standard action even when the executed attempt finds no protection; actual own-turn tracking records the expenditure.".into());
        Ok(result)
    }

    pub(crate) fn steal_hostile_energy_resistance(
        &self,
        d: &CharacterDraft,
        request: &pcgen_core::spelltheft::StealEnergyAttack,
    ) -> EngineResult<PlayResult> {
        self.transfer_energy_resistance(
            d,
            StealWillingEnergyResistance {
                target: &request.target,
                requested: request.energy,
                random_roll: request.random_roll,
                source: &request.source,
                source_expires: request.source_expires,
                standard_available: false,
            },
            true,
        )
    }

    pub fn queue_steal_energy_attack(
        &self,
        d: &CharacterDraft,
        request: pcgen_core::spelltheft::StealEnergyAttack,
    ) -> EngineResult<PlayResult> {
        crate::spellthief::require_supernatural_use(d, "self")?;
        if d.spellthief_substitutions
            .contains(&pcgen_core::spelltheft::SpellthiefSubstitution::HamperMagic)
        {
            return Err(EngineError::rule_failure(
                "Hamper Magic replaces Steal Energy Resistance",
            ));
        }
        if d.level_in_class("Spellthief") < 3
            || d.class_play
                .combat
                .tactics
                .spellthief_supernatural_suppressed
            || d.class_play.combat.tactics.steal_energy_attack.is_some()
        {
            return Err(EngineError::rule_failure(
                "Acquire unsuppressed energy theft and resolve the previous declaration",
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
                EngineError::rule_failure("Queue Sneak Attack against this target first")
            })?;
        if crate::rogue_strike::sneak_damage(d, sneak)? <= 0
            || !d.class_play.scene.protections.contains_key(&request.target)
            || request.source.trim().is_empty()
        {
            return Err(EngineError::rule_failure(
                "Require qualified Sneak Attack, recorded protections and the actual resistance source",
            ));
        }
        let mut state = d.class_play.clone();
        state.combat.tactics.steal_energy_attack = Some(request);
        crate::primitives::sla::finish_checked(
            state,
            true,
            vec!["Energy theft declared for the next native melee Sneak Attack; forgo one distinct d6, consume the declaration on hit or miss. Multiple substitutions require enough distinct Sneak Attack dice.".into()],
        )
    }

    pub fn clear_steal_energy_attack(&self, d: &CharacterDraft) -> EngineResult<PlayResult> {
        let mut state = d.class_play.clone();
        state.combat.tactics.steal_energy_attack = None;
        crate::primitives::sla::finish_checked(
            state,
            true,
            vec!["Pending energy-theft attack cleared.".into()],
        )
    }

    fn transfer_energy_resistance(
        &self,
        d: &CharacterDraft,
        req: StealWillingEnergyResistance<'_>,
        hostile: bool,
    ) -> EngineResult<PlayResult> {
        let StealWillingEnergyResistance {
            target,
            requested,
            random_roll,
            source,
            source_expires,
            standard_available,
        } = req;
        crate::spellthief::require_supernatural_use(d, "self")?;
        if d.spellthief_substitutions
            .contains(&pcgen_core::spelltheft::SpellthiefSubstitution::HamperMagic)
        {
            return Err(EngineError::rule_failure(
                "Hamper Magic replaces Steal Energy Resistance",
            ));
        }
        crate::monk_actions::require_action_available(d).map_err(EngineError::from_legacy)?;
        let level = d.level_in_class("Spellthief");
        let now = d.class_play.scene.encounter.seconds;
        if level < 3
            || !hostile && !standard_available
            || d.class_play
                .combat
                .tactics
                .spellthief_supernatural_suppressed
            || source.trim().is_empty()
            || source.len() > 4000
        {
            return Err(EngineError::rule_failure(
                "Energy theft requires Spellthief 3, the appropriate action, unsuppressed power and a resistance source",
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
                "Require an accessible valid target while able to act; willing use requires touch",
            ));
        }
        if !hostile {
            crate::monk_actions::require_same_plane(&d.class_play, "self", target)?;
        }
        let base =
            d.class_play.scene.protections.get(target).ok_or_else(|| {
                EngineError::missing_evidence("Register target energy protections")
            })?;
        let current = energy_protection(d, target, base);
        let eligible: Vec<_> = [
            Energy::Acid,
            Energy::Cold,
            Energy::Electricity,
            Energy::Fire,
            Energy::Sonic,
        ]
        .into_iter()
        .filter(|energy| {
            current.immunity.contains(energy)
                || current.resistance.get(energy).copied().unwrap_or(0) > 0
        })
        .collect();
        if eligible.is_empty() {
            return crate::primitives::sla::finish_checked(
                d.class_play.clone(),
                false,
                vec!["Energy-theft attempt committed; target currently has no remaining registered resistance or immunity. Existing thefts are not renewed and a qualifying Sneak Attack substitution remains spent.".into()],
            );
        }
        let energy = requested
            .filter(|energy| eligible.contains(energy))
            .or_else(|| {
                random_roll
                    .and_then(|roll| roll.checked_sub(1))
                    .and_then(|index| eligible.get(index as usize).copied())
            })
            .ok_or_else(|| {
                EngineError::invalid_input(format!(
                    "Supply an eligible energy or uniform GM random roll 1-{}",
                    eligible.len()
                ))
            })?;
        let amount = match level {
            3..=10 => 10,
            11..=18 => 20,
            _ => 30,
        };
        let expires = now
            .checked_add(60)
            .ok_or_else(|| EngineError::overflow("Time overflow"))?
            .min(source_expires.unwrap_or(u64::MAX));
        if expires <= now {
            return Err(EngineError::rule_failure(
                "Temporary resistance source already expired",
            ));
        }
        let mut state = d.class_play.clone();
        state
            .combat
            .tactics
            .stolen_energy_resistance
            .retain(|effect| effect.expires > now);
        state
            .combat
            .tactics
            .stolen_energy_resistance
            .push(EnergyResistanceTheft {
                target: target.into(),
                energy,
                amount,
                expires,
                source: source.into(),
            });
        crate::primitives::sla::finish_checked(
            state,
            true,
            vec![format!(
                "Steal Energy Resistance via {}: {energy:?} resistance {amount} gained until {expires}; target resistance reduction is the highest active theft amount, minimum zero. Energy immunity remains intact; repeated same-energy gains and reductions never add together, and each theft retains its own expiration. Temporary-source expiration caps duration.",
                if hostile {
                    "Sneak Attack substitution"
                } else {
                    "standard-action willing touch"
                }
            )],
        )
    }
}
