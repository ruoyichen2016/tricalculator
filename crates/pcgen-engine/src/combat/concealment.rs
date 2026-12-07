//! Ranged and melee concealment / miss-chance resolution (including blindness,
//! Blind-Fight rerolls, Scout blindsight, Lurk Ignore Concealment, and
//! source-bound nonvisual wards).

use super::conditions::blinded;
use crate::{class_play::PlayResult, CharacterDraft, Engine, EngineError, EngineResult};
use pcgen_core::class_play::*;

fn validate_concealment_components(visual: u32, nonvisual: u32) -> EngineResult<()> {
    if visual > 50 || nonvisual > 50 {
        return Err(EngineError::invalid_input(
            "Concealment components must be 0-50 percent",
        ));
    }
    Ok(())
}

pub(crate) fn ranged_concealment(
    engine: &Engine,
    d: &CharacterDraft,
    target: &str,
    visual: u32,
    nonvisual: u32,
    facts: &mut Vec<String>,
) -> EngineResult<u32> {
    ranged_concealment_with_lurk(engine, d, target, visual, nonvisual, false, facts)
}

pub(super) fn ranged_concealment_with_lurk(
    engine: &Engine,
    d: &CharacterDraft,
    target: &str,
    visual: u32,
    nonvisual: u32,
    ignore_visual: bool,
    facts: &mut Vec<String>,
) -> EngineResult<u32> {
    validate_concealment_components(visual, nonvisual)?;
    let blindsight = engine.scout_attack_blindsight(d, target)?;
    let remaining_visual = if blindsight || ignore_visual {
        0
    } else {
        visual
    };
    let ward = crate::attack_wards::miss_chance(d, target, true);
    let mut chance = remaining_visual.max(nonvisual).max(ward);
    if blinded(&d.class_play, "self") && !blindsight && !ignore_visual {
        chance = chance.max(50);
    }
    if ignore_visual {
        facts.push("Lurk Ignore Concealment applies to this feat-qualified ranged weapon attack within 30 feet; visual concealment is ignored, nonvisual wards and incorporeal defense remain separate.".into());
    }
    facts.push(format!("Ranged miss chance: visual {visual}%, nonvisual/unclassified {nonvisual}%, source-bound ward {ward}%, Scout blindsight {blindsight}; final {chance}%. Highest remaining chance is used once; incorporeal defense remains separate. Blindsight does not remove the ward."));
    Ok(chance)
}

pub(crate) fn blind_melee_missed(
    engine: &Engine,
    d: &CharacterDraft,
    state: &mut ClassPlay,
    target: &str,
    hit: bool,
    facts: &mut Vec<String>,
) -> EngineResult<bool> {
    let queued = state.combat.tactics.next_blind_melee.take();
    if !hit {
        return Ok(false);
    }
    let ignore =
        crate::rogue_strike::lurk_ignore_concealment_active(&d.class_play, &d.encounter_ledger);
    let visual = if !ignore
        && blinded(&d.class_play, "self")
        && !engine.scout_attack_blindsight(d, target)?
    {
        50
    } else {
        0
    };
    if ignore {
        facts.push("Lurk Ignore Concealment removes visual concealment miss chance for this attack only; nonvisual wards, incorporeal defense, actual target-square evidence and precision eligibility remain separate.".into());
    }
    let ward = crate::attack_wards::miss_chance(d, target, false);
    let chance = visual.max(ward);
    if chance == 0 {
        return Ok(false);
    }
    let (expected, at, die, retry) = queued.ok_or_else(|| {
        EngineError::missing_evidence(
            "Queue current melee miss-chance percentiles for this target's blindness or Aura of Unluck",
        )
    })?;
    if expected != target || at != state.scene.encounter.seconds {
        return Err(EngineError::rule_failure(
            "Blind melee percentiles must match the target and current encounter second",
        ));
    }
    let blind_fight = engine.pack().entities.iter().any(|entity| {
        entity.name.eq_ignore_ascii_case("Blind-Fight")
            && crate::effects::ability_matches_draft(engine.pack(), d, entity)
    });
    let mut missed = die <= chance;
    if missed && blind_fight && visual > 0 && chance == visual {
        let retry = retry.ok_or_else(|| {
            EngineError::missing_evidence(
                "Blind-Fight concealment miss requires its second percentile",
            )
        })?;
        missed = retry <= chance;
        facts.push(format!(
            "Blind-Fight concealment reroll {retry}: missed {missed}"
        ));
    }
    facts.push(format!("Melee miss percentile {die}: visual {visual}%, source-bound nonvisual ward {ward}%, chance {chance}%, final miss {missed}. Blind-Fight cannot reroll a ward-only miss."));
    Ok(missed)
}

impl Engine {
    pub fn queue_blind_melee(
        &self,
        d: &CharacterDraft,
        target: &str,
        die: u32,
        retry: Option<u32>,
    ) -> EngineResult<PlayResult> {
        if !(1..=100).contains(&die) || retry.is_some_and(|n| !(1..=100).contains(&n)) {
            return Err(EngineError::invalid_input(
                "Supply a registered target and percentiles from 1 to 100",
            ));
        }
        if !d.class_play.scene.actors.contains_key(target) {
            return Err(EngineError::missing_evidence(
                "Supply a registered target and percentiles from 1 to 100",
            ));
        }
        let mut next_ledger = d.encounter_ledger.clone();
        crate::primitives::timed::sync_ledger_clock_from_seconds(
            &mut next_ledger,
            d.class_play.scene.encounter.seconds,
        )?;
        let mut state = d.class_play.clone();
        state.combat.tactics.next_blind_melee =
            Some((target.into(), state.scene.encounter.seconds, die, retry));
        let mut play = crate::feature_resolution::finish(
            state,
            true,
            vec!["Queued current blindness/ward miss-chance rolls for the next native melee weapon or unwilling touch attack; Blind-Fight applies only to eligible visual concealment".into()],
        )?;
        super::ledger::sync_combat_state_to_ledger(&play.state, &mut next_ledger)?;
        play.ledger = Some(next_ledger);
        Ok(play)
    }
}

#[cfg(test)]
mod concealment_tests {
    use super::*;

    #[test]
    fn concealment_bounds_validate_with_invalid_input_error() {
        assert!(validate_concealment_components(0, 50).is_ok());
        assert!(matches!(
            validate_concealment_components(55, 0),
            Err(EngineError::InvalidInput(_))
        ));
    }
}
