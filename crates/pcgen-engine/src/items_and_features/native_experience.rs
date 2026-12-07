//! Sourced actual XP and paid costs; progression-lane XP is not a balance.
use crate::{class_play::PlayResult, CharacterDraft, Engine, EngineError, EngineResult};
use pcgen_core::{
    class_play::ClassPlay,
    experience::{ExperienceEntry, NativeExperience},
};
fn floor(level: u32) -> EngineResult<u64> {
    if !(1..=1000).contains(&level) {
        return Err(EngineError::invalid_input(
            "Supply bounded actual effective character level 1–1000",
        ));
    }
    Ok(u64::from(level) * u64::from(level - 1) * 500)
}
fn hd(d: &CharacterDraft, state: &ClassPlay) -> EngineResult<u32> {
    let hd = state
        .scene
        .encounter
        .combat
        .get("self")
        .ok_or_else(|| {
            EngineError::missing_evidence("Record actual self Hit Dice before XP accounting")
        })?
        .hit_dice;
    if hd == 0 || hd < d.total_level() {
        return Err(EngineError::rule_failure(
            "Self Hit Dice are stale below current character levels",
        ));
    }
    Ok(hd)
}
pub(crate) fn spend(
    d: &CharacterDraft,
    state: &mut ClassPlay,
    amount: u32,
    event: &str,
    source: &str,
) -> EngineResult<()> {
    if amount == 0 {
        return Ok(());
    }
    let hd = hd(d, state)?;
    let now = state.scene.encounter.seconds;
    let ledger = state.scene.experience.as_mut().ok_or_else(|| {
        EngineError::missing_evidence(
            "Record actual current XP/ECL before paying a native XP cost; advancement-lane gains do not prove spendable XP",
        )
    })?;
    if ledger.character_levels != d.total_level()
        || ledger.hit_dice != hd
        || ledger.race_id != d.race_id
    {
        return Err(EngineError::rule_failure("XP level/HD/race binding changed; rebind the actual ECL without inventing a new balance before paying XP"));
    }
    if ledger.entries.iter().any(|entry| entry.event == event) {
        return Err(EngineError::rule_failure(
            "This XP cost event was already paid",
        ));
    }
    let remaining = ledger
        .balance
        .checked_sub(u64::from(amount))
        .ok_or_else(|| EngineError::rule_failure("Insufficient actual XP for this cost"))?;
    if remaining < floor(ledger.effective_level)? {
        return Err(EngineError::rule_failure("Paying this XP cost would lose an effective character level; the cost is not permitted"));
    }
    ledger.balance = remaining;
    ledger.entries.push(ExperienceEntry {
        event: event.into(),
        seconds: now,
        change: -i64::from(amount),
        source: source.into(),
    });
    Ok(())
}
impl Engine {
    pub fn initialize_native_experience(
        &self,
        d: &CharacterDraft,
        balance: u64,
        effective_level: u32,
        source: &str,
        actual_balance: bool,
    ) -> EngineResult<PlayResult> {
        if !actual_balance
            || source.trim().is_empty()
            || source.len() > 1000
            || balance > i64::MAX as u64
        {
            return Err(EngineError::invalid_input("Record actual sourced current XP once; use explicit gains/expenditures later, never reinitialize to refund paid costs"));
        }
        if d.class_play.scene.experience.is_some() {
            return Err(EngineError::rule_failure("Record actual sourced current XP once; use explicit gains/expenditures later, never reinitialize to refund paid costs"));
        }
        let actual_hd = hd(d, &d.class_play)?;
        if effective_level < actual_hd || balance < floor(effective_level)? {
            return Err(EngineError::rule_failure("Actual ECL must include HD/level adjustment, with current XP at least its level floor"));
        }
        let mut state = d.class_play.clone();
        state.scene.experience = Some(NativeExperience {
            balance,
            effective_level,
            character_levels: d.total_level(),
            hit_dice: actual_hd,
            race_id: d.race_id.clone(),
            source: source.trim().into(),
            entries: Vec::new(),
        });
        crate::primitives::sla::finish_checked(state,true,vec!["Actual XP/ECL recorded independently of class/gestalt lane totals. This grants no XP, level, action or resource refresh; all later changes require actual source events.".into()])
    }
    pub fn change_native_experience(
        &self,
        d: &CharacterDraft,
        event: &str,
        amount: u32,
        gain: bool,
        source: &str,
        actual_event: bool,
    ) -> EngineResult<PlayResult> {
        if !actual_event
            || event.trim().is_empty()
            || event.len() > 200
            || source.trim().is_empty()
            || source.len() > 1000
            || amount == 0
        {
            return Err(EngineError::invalid_input(
                "Confirm an actual unique XP gain/expenditure and its positive amount/source",
            ));
        }
        let mut state = d.class_play.clone();
        if gain {
            let seconds = state.scene.encounter.seconds;
            let ledger = state
                .scene
                .experience
                .as_mut()
                .ok_or_else(|| EngineError::missing_evidence("Initialize actual XP first"))?;
            if ledger
                .entries
                .iter()
                .any(|entry| entry.event == event.trim())
            {
                return Err(EngineError::rule_failure(
                    "This XP event is already recorded",
                ));
            }
            ledger.balance = ledger
                .balance
                .checked_add(u64::from(amount))
                .filter(|value| *value <= i64::MAX as u64)
                .ok_or_else(|| EngineError::overflow("XP balance overflow"))?;
            ledger.entries.push(ExperienceEntry {
                event: event.trim().into(),
                seconds,
                change: i64::from(amount),
                source: source.trim().into(),
            });
        } else {
            spend(d, &mut state, amount, event.trim(), source.trim())?;
        }
        crate::primitives::sla::finish_checked(state,true,vec!["Actual XP source change recorded once; no automatic class advancement or resource refresh. XP loss that changes levels requires its own level-loss workflow, not an XP-cost entry.".into()])
    }
    pub fn rebind_native_experience_level(
        &self,
        d: &CharacterDraft,
        effective_level: u32,
        source: &str,
        actual_level: bool,
    ) -> EngineResult<PlayResult> {
        if !actual_level || source.trim().is_empty() || source.len() > 1000 {
            return Err(EngineError::invalid_input(
                "Confirm actual current ECL/source without changing XP balance",
            ));
        }
        let actual_hd = hd(d, &d.class_play)?;
        let mut state = d.class_play.clone();
        let ledger = state
            .scene
            .experience
            .as_mut()
            .ok_or_else(|| EngineError::missing_evidence("Initialize XP first"))?;
        if effective_level < actual_hd || ledger.balance < floor(effective_level)? {
            return Err(EngineError::rule_failure(
                "Current XP/HD do not support this actual effective level",
            ));
        }
        ledger.effective_level = effective_level;
        ledger.character_levels = d.total_level();
        ledger.hit_dice = actual_hd;
        ledger.race_id = d.race_id.clone();
        ledger.source = source.trim().into();
        crate::primitives::sla::finish_checked(state,true,vec!["Actual XP level/HD/race binding updated; balance and paid-cost history unchanged. This does not grant a class level or reverse level loss.".into()])
    }
}
