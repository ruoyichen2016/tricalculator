//! PHB II p.18: externally sourced mentor payments, seven days, atomic remapping.
use crate::{CharacterDraft, Engine, EngineError, EngineResult};
use pcgen_core::dragon_aura::{TotemRitual, TotemRitualDay};
use std::collections::{BTreeMap, BTreeSet};

const DAY: u64 = 86400;

fn revise(mut draft: CharacterDraft) -> EngineResult<CharacterDraft> {
    draft.class_play.revision = draft
        .class_play
        .revision
        .checked_add(1)
        .ok_or_else(|| EngineError::overflow("Revision overflow"))?;
    Ok(draft)
}

fn active(d: &CharacterDraft) -> EngineResult<&TotemRitual> {
    d.dragon_totem_rituals
        .last()
        .filter(|ritual| !ritual.completed && ritual.ended.is_none())
        .ok_or_else(|| EngineError::rule_failure("Begin a totem ritual first"))
}

impl Engine {
    /// Ordinary persisted edits can assign the first totem, but cannot replace
    /// or erase an established class choice outside the completion transaction.
    pub fn require_dragon_totem_choice_edit(
        &self,
        before: &CharacterDraft,
        after: &CharacterDraft,
    ) -> EngineResult<()> {
        if before.level_in_class("Dragon Shaman") == 0 {
            return Ok(());
        }
        let key = self
            .class_magic("Dragon Shaman")
            .and_then(|magic| {
                magic
                    .choices
                    .iter()
                    .find(|rule| rule.options.iter().any(|option| option.breath.is_some()))
            })
            .map(|rule| rule.key.as_str())
            .unwrap_or("Dragon Shaman.Totem");
        let Some(old) = before
            .choices
            .get(key)
            .filter(|value| !value.trim().is_empty())
        else {
            return Ok(());
        };
        if after
            .choices
            .get(key)
            .is_none_or(|new| !new.trim().eq_ignore_ascii_case(old.trim()))
        {
            return Err(EngineError::rule_failure(
                "Changing or removing an established Dragon Shaman totem requires the week-long mentor ritual on the class-play page",
            ));
        }
        Ok(())
    }

    pub fn begin_dragon_totem_ritual(
        &self,
        d: &CharacterDraft,
        new_totem: &str,
        mentor: &str,
        mentor_level: u32,
        mentor_totem: &str,
        source: &str,
    ) -> EngineResult<CharacterDraft> {
        if d.build_history.is_some() {
            return Err(EngineError::not_implemented(
                "Historical totem rituals require advancement-history integration",
            ));
        }
        if d.dragon_totem_rituals
            .last()
            .is_some_and(|ritual| !ritual.completed && ritual.ended.is_none())
        {
            return Err(EngineError::rule_failure(
                "Complete or explicitly end the active totem ritual first",
            ));
        }
        let level = d.level_in_class("Dragon Shaman");
        if level == 0
            || mentor_level <= level
            || !(6..=1000).contains(&mentor_level)
            || mentor == "self"
            || source.trim().is_empty()
            || source.len() > 1000
        {
            return Err(EngineError::rule_failure(
                "Identify a separate higher-level Dragon Shaman mentor with Touch of Vitality and a qualification source",
            ));
        }
        let actor = d
            .class_play
            .scene
            .actors
            .get(mentor)
            .ok_or_else(|| EngineError::missing_evidence("Register the mentor"))?;
        if actor.dead || actor.unconscious || !actor.willing {
            return Err(EngineError::rule_failure(
                "The mentor must be alive, conscious and explicitly willing",
            ));
        }
        if d.class_play
            .scene
            .encounter
            .combat
            .get(mentor)
            .is_some_and(|facts| facts.hit_dice < mentor_level)
        {
            return Err(EngineError::rule_failure(
                "Recorded mentor Hit Dice cannot be below the asserted Dragon Shaman level",
            ));
        }
        let magic = self
            .class_magic("Dragon Shaman")
            .ok_or_else(|| EngineError::rule_data("Dragon Shaman rules unavailable"))?;
        let rule = magic
            .choices
            .iter()
            .find(|rule| rule.options.iter().any(|option| option.breath.is_some()))
            .ok_or_else(|| EngineError::rule_data("Totem options unavailable"))?;
        let option = rule
            .options
            .iter()
            .find(|option| option.value.eq_ignore_ascii_case(new_totem) && option.breath.is_some())
            .ok_or_else(|| EngineError::invalid_input("Choose a supported true-dragon totem"))?;
        if !option.value.eq_ignore_ascii_case(mentor_totem)
            || !option
                .alignments
                .iter()
                .any(|alignment| alignment.eq_ignore_ascii_case(&d.alignment))
        {
            return Err(EngineError::rule_failure(
                "The mentor must follow the new totem and the character's alignment must suit it",
            ));
        }
        let old = d
            .choices
            .get(&rule.key)
            .ok_or_else(|| EngineError::missing_evidence("Record the previous totem"))?;
        if old.eq_ignore_ascii_case(&option.value) {
            return Err(EngineError::invalid_input(
                "Choose a different totem for this change ritual",
            ));
        }
        let mut updated = d.clone();
        updated.dragon_totem_rituals.push(TotemRitual {
            old_totem: old.clone(),
            new_totem: option.value.clone(),
            mentor: mentor.into(),
            mentor_level,
            mentor_source: source.into(),
            started: d.class_play.scene.encounter.seconds,
            days: Vec::new(),
            ended: None,
            completed: false,
        });
        revise(updated)
    }

    pub fn record_dragon_totem_ritual_day(
        &self,
        d: &CharacterDraft,
        all_vitality_expended: bool,
        source: &str,
    ) -> EngineResult<CharacterDraft> {
        let ritual = active(d)?;
        if !all_vitality_expended || source.trim().is_empty() || source.len() > 1000 {
            return Err(EngineError::invalid_input(
                "Identify the mentor's completed expenditure of all daily Touch of Vitality on this character",
            ));
        }
        if ritual.days.len() >= 7 {
            return Err(EngineError::rule_failure(
                "All seven daily expenditures are already recorded",
            ));
        }
        if ritual
            .days
            .iter()
            .any(|day| day.source.trim() == source.trim())
        {
            return Err(EngineError::invalid_input(
                "Each ritual day requires its own completed expenditure event identity",
            ));
        }
        let elapsed = d
            .class_play
            .scene
            .encounter
            .seconds
            .checked_sub(ritual.started)
            .ok_or_else(|| EngineError::rule_failure("Ritual clock moved backwards"))?;
        if elapsed / DAY != ritual.days.len() as u64 {
            return Err(EngineError::rule_failure(
                "Record exactly one completed expenditure in each successive ritual day; missed days require ending and restarting the ritual",
            ));
        }
        let mentor = d
            .class_play
            .scene
            .actors
            .get(&ritual.mentor)
            .ok_or_else(|| EngineError::missing_evidence("Register the recorded mentor"))?;
        if mentor.dead
            || mentor.unconscious
            || !mentor.willing
            || ritual.mentor_level <= d.level_in_class("Dragon Shaman")
        {
            return Err(EngineError::rule_failure(
                "The recorded mentor must remain willing, conscious and higher level",
            ));
        }
        let mut updated = d.clone();
        updated
            .dragon_totem_rituals
            .last_mut()
            .ok_or_else(|| EngineError::rule_failure("Ritual unavailable"))?
            .days
            .push(TotemRitualDay {
                seconds: d.class_play.scene.encounter.seconds,
                source: source.into(),
            });
        revise(updated)
    }

    pub fn end_dragon_totem_ritual(
        &self,
        d: &CharacterDraft,
        reason: &str,
    ) -> EngineResult<CharacterDraft> {
        active(d)?;
        if reason.trim().is_empty() || reason.len() > 1000 {
            return Err(EngineError::invalid_input("Identify why the ritual ended"));
        }
        let mut updated = d.clone();
        updated
            .dragon_totem_rituals
            .last_mut()
            .ok_or_else(|| EngineError::rule_failure("Ritual unavailable"))?
            .ended = Some(reason.into());
        revise(updated)
    }

    pub fn complete_dragon_totem_ritual(
        &self,
        d: &CharacterDraft,
        focus: &BTreeMap<u32, String>,
    ) -> EngineResult<CharacterDraft> {
        if d.build_history.is_some() {
            return Err(EngineError::not_implemented(
                "Historical ritual completion requires advancement-history integration",
            ));
        }
        let ritual = active(d)?;
        if ritual.days.len() != 7
            || d.class_play
                .scene
                .encounter
                .seconds
                .checked_sub(ritual.started)
                .is_none_or(|elapsed| elapsed < 7 * DAY)
        {
            return Err(EngineError::rule_failure(
                "Completion requires all seven daily expenditures and one full elapsed week",
            ));
        }
        let magic = self
            .class_magic("Dragon Shaman")
            .ok_or_else(|| EngineError::rule_data("Dragon Shaman rules unavailable"))?;
        let rule = magic
            .choices
            .iter()
            .find(|rule| rule.options.iter().any(|option| option.breath.is_some()))
            .ok_or_else(|| EngineError::rule_data("Totem options unavailable"))?;
        if !d
            .choices
            .get(&rule.key)
            .is_some_and(|current| current.trim().eq_ignore_ascii_case(ritual.old_totem.trim()))
        {
            return Err(EngineError::rule_failure(
                "The totem changed outside this recorded ritual",
            ));
        }
        let mut events = BTreeSet::new();
        for (index, day) in ritual.days.iter().enumerate() {
            if day
                .seconds
                .checked_sub(ritual.started)
                .is_none_or(|elapsed| elapsed / DAY != index as u64)
                || day.source.trim().is_empty()
                || !events.insert(day.source.trim())
            {
                return Err(EngineError::rule_failure(
                    "Ritual receipts must identify seven distinct expenditures on successive days",
                ));
            }
        }
        let slot_levels = crate::bonus_feats::dragon_shaman_skill_focus_levels(self.pack());
        let slots = slot_levels
            .iter()
            .copied()
            .filter(|slot| d.level_in_class("Dragon Shaman") >= *slot)
            .collect::<BTreeSet<_>>();
        if slots != focus.keys().copied().collect() {
            return Err(EngineError::invalid_input(format!(
                "Provide one replacement for every acquired level-{} class Skill Focus reward",
                crate::bonus_feats::format_level_slashes(slot_levels)
            )));
        }
        let mut updated = d.clone();
        updated
            .choices
            .insert(rule.key.clone(), ritual.new_totem.clone());
        updated.dragon_skill_focus.clear();
        if !crate::dragon_aura::compatible_totem(self.pack(), &updated) {
            return Err(EngineError::rule_failure(
                "Current alignment no longer permits the new totem",
            ));
        }
        for (slot, skill) in focus {
            updated = self.select_dragon_skill_focus(&updated, *slot, skill, true)?;
        }
        // Ex sharing was granted by the old adaptation; existing cast spells
        // keep their own durations rather than receiving a free recast.
        updated.class_play.draconic.shared_draconic_adaptation = None;
        let completed = updated
            .dragon_totem_rituals
            .last_mut()
            .ok_or_else(|| EngineError::rule_failure("Ritual unavailable"))?;
        completed.completed = true;
        completed.ended =
            Some("Completed totem change after seven daily mentor expenditures".into());
        revise(updated)
    }
}
