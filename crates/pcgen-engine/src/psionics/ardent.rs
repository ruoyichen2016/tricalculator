//! Complete Psionic pp.5-8: sourced, sequential Ardent acquisition.
use crate::divine_mind::aura_engine::{
    reject_input, reject_missing, reject_rule, reject_unimpl, MantleGate, OptionExt,
};
use crate::{CharacterDraft, Engine, EngineError, EngineResult};
use pcgen_core::ardent::{
    ArdentHistoricalLearning, ArdentLearningLevel, ArdentMantle, ArdentPower,
    ArdentPriorityDecision, MANTLE_LEVELS,
};
pub(crate) use pcgen_engine_core::play_queries::ardent::{
    granted_mantle, granted_mantle_acquisition, mantle_granted,
};
use std::collections::{BTreeMap, BTreeSet};

fn source_text(source: &str) -> EngineResult<&str> {
    MantleGate::require_source(
        source,
        true,
        4000,
        "Record actual Ardent acquisition evidence in a nonempty source up to 4000 characters",
    )
}

fn next_revision(d: &mut CharacterDraft) -> EngineResult<()> {
    MantleGate::bump_revision(d, "Ardent acquisition revision overflow")
}

fn open_level(d: &CharacterDraft, level: u32) -> EngineResult<&ArdentLearningLevel> {
    let (key, record) = d
        .ardent_learning
        .last_key_value()
        .or_missing("Record this Ardent level's actual learning context first")?;
    reject_rule(
        *key != level || record.class_level != level || d.level_in_class("Ardent") < level,
        "Resolve acquisition in its current open Ardent learning level; later levels cannot rewrite an earlier choice",
    )?;
    Ok(record)
}

fn require_mantles(d: &CharacterDraft, level: u32) -> EngineResult<()> {
    for (index, required) in MANTLE_LEVELS
        .iter()
        .enumerate()
        .filter(|(_, required)| **required <= level)
    {
        reject_rule(
            d.ardent_mantles
                .get(&(index as u32 + 1))
                .is_none_or(|r| r.acquisition_class_level != *required),
            "Select every mantle acquired through this learning level before choosing powers or advancing",
        )?;
    }
    Ok(())
}

fn primary_at(d: &CharacterDraft, level: u32) -> EngineResult<BTreeSet<String>> {
    let mut primary = BTreeSet::new();
    for slot in [1, 2] {
        primary.insert(
            d.ardent_mantles
                .get(&slot)
                .or_missing("Select both initial primary mantles")?
                .mantle
                .clone(),
        );
    }
    for (_, decision) in d.ardent_priority.range(..=level) {
        match (&decision.demoted, &decision.promoted) {
            (Some(demoted), Some(promoted)) => reject_rule(
                !primary.remove(demoted) || !primary.insert(promoted.clone()),
                "The recorded Ardent priority history is inconsistent",
            )?,
            (None, None) => {}
            _ => {
                return Err(EngineError::invalid_input("An Ardent priority decision must swap exactly one primary and one secondary mantle or decline"));
            }
        }
    }
    Ok(primary)
}

fn counts(d: &CharacterDraft) -> BTreeMap<String, u32> {
    let mut result: BTreeMap<String, u32> = d
        .ardent_mantles
        .values()
        .map(|record| (record.mantle.clone(), 0))
        .collect();
    for power in d.ardent_powers.values() {
        *result.entry(power.mantle.clone()).or_default() += 1;
    }
    result
}

fn regular_choice(
    primary: &BTreeSet<String>,
    counts: &BTreeMap<String, u32>,
    mantle: &str,
) -> bool {
    primary.contains(mantle)
        || primary.iter().all(|name| {
            counts.get(mantle).copied().unwrap_or(0) < counts.get(name).copied().unwrap_or(0)
        })
}

fn required_catch_up(d: &CharacterDraft, level: u32) -> Option<&str> {
    d.ardent_priority
        .values()
        .find(|d| d.catch_up_required && d.catch_up_completed.is_none() && d.class_level < level)
        .and_then(|d| d.promoted.as_deref())
}

fn known(d: &CharacterDraft, name: &str) -> bool {
    d.ardent_powers
        .values()
        .any(|power| power.power_name.eq_ignore_ascii_case(name))
}

fn can_learn(context: &ArdentLearningLevel, power_level: u32) -> bool {
    crate::mantle_catalog::minimum_cost(power_level).is_some_and(|cost| {
        cost <= context.manifester_level && (context.class_level != 1 || cost == 1)
    }) && context.wisdom >= 10 + power_level as i32
}

/// Exhaustion is evaluated against all printed entries in all acquired mantles,
/// including powers whose manifestation effects are not implemented.
fn has_regular_alternative(
    d: &CharacterDraft,
    context: &ArdentLearningLevel,
    primary: &BTreeSet<String>,
    counts: &BTreeMap<String, u32>,
) -> EngineResult<bool> {
    let forced = required_catch_up(d, context.class_level);
    for record in d
        .ardent_mantles
        .values()
        .filter(|r| r.acquisition_class_level <= context.class_level)
    {
        let list = crate::mantle_catalog::powers(&record.mantle).or_data(
            "A complete primary mantle list is required before applying the exhausted-choice exception",
        )?;
        if forced.is_some_and(|n| n != record.mantle)
            || !regular_choice(primary, counts, &record.mantle)
        {
            continue;
        }
        if list
            .iter()
            .any(|(level, name)| can_learn(context, *level) && !known(d, name))
        {
            return Ok(true);
        }
    }
    Ok(false)
}

impl Engine {
    pub fn ardent_mantle_options(&self) -> Vec<String> {
        crate::mantle_catalog::MANTLES
            .iter()
            .map(|n| (*n).into())
            .collect()
    }

    pub fn ardent_primary_mantles_checked(&self, d: &CharacterDraft) -> EngineResult<Vec<String>> {
        Ok(primary_at(d, d.level_in_class("Ardent"))?
            .into_iter()
            .collect())
    }
    pub fn ardent_primary_mantles(&self, d: &CharacterDraft) -> Result<Vec<String>, String> {
        self.ardent_primary_mantles_checked(d).map_err(Into::into)
    }

    /// Establish one immutable learning context. Historical backfill records
    /// explicit old Wisdom/character level; it never substitutes current stats.
    pub fn record_ardent_learning_level_checked(
        &self,
        d: &CharacterDraft,
        level: u32,
        historical: Option<&ArdentHistoricalLearning>,
        source: &str,
    ) -> EngineResult<CharacterDraft> {
        let trimmed_source = source_text(source)?;
        reject_rule(
            !(1..=20).contains(&level)
                || d.level_in_class("Ardent") < level
                || d.ardent_learning.contains_key(&level)
                || d.ardent_learning
                    .last_key_value()
                    .map_or(1, |(prev, _)| prev + 1)
                    != level,
            "Record acquired Ardent learning levels once, in order from one through twenty",
        )?;
        if level > 1 {
            require_mantles(d, level - 1)?;
            reject_rule(
                d.ardent_powers.len() != level as usize
                    || [8, 15].contains(&(level - 1)) && !d.ardent_priority.contains_key(&(level - 1)),
                "Finish the previous level's powers and any eighth/fifteenth-level priority decision before recording another learning level",
            )?;
        }
        let (character_level, wisdom, historical, evidence) = if let Some(history) = historical {
            source_text(&history.source)?;
            reject_input(
                level >= d.level_in_class("Ardent")
                    || history.character_level < level
                    || history.character_level >= d.total_level()
                    || !(1..=500).contains(&history.wisdom),
                "Historical acquisition needs an earlier acquired Ardent level, its actual earlier total character level and sourced Wisdom from that time",
            )?;
            (
                history.character_level,
                history.wisdom,
                true,
                format!("{source}; historical learning evidence: {}", history.source),
            )
        } else {
            reject_missing(
                level != d.level_in_class("Ardent"),
                "An older learning slot requires explicit historical character-level and Wisdom evidence; current stats cannot backfill it",
            )?;
            let snapshot = MantleGate::evaluate_available(self, d, None)?;
            let wisdom = *snapshot
                .stats
                .get("WIS")
                .or_missing("Current native Wisdom is unavailable")?;
            (d.total_level(), wisdom, false, trimmed_source.into())
        };
        reject_rule(
            d.ardent_learning
                .last_key_value()
                .is_some_and(|(_, prev)| prev.character_level >= character_level),
            "Successive Ardent class levels must have strictly increasing recorded total character levels",
        )?;
        let mut updated = d.clone();
        updated.ardent_learning.insert(
            level,
            ArdentLearningLevel {
                class_level: level,
                character_level,
                wisdom,
                manifester_level: level,
                historical,
                source: evidence,
            },
        );
        next_revision(&mut updated)?;
        Ok(updated)
    }
    pub fn record_ardent_learning_level(
        &self,
        d: &CharacterDraft,
        level: u32,
        historical: Option<&ArdentHistoricalLearning>,
        source: &str,
    ) -> Result<CharacterDraft, String> {
        self.record_ardent_learning_level_checked(d, level, historical, source)
            .map_err(Into::into)
    }

    pub fn select_ardent_mantle_checked(
        &self,
        d: &CharacterDraft,
        slot: u32,
        mantle: &str,
        source: &str,
    ) -> EngineResult<CharacterDraft> {
        let trimmed_source = source_text(source)?;
        let index = slot
            .checked_sub(1)
            .or_input("Ardent mantle slots begin at one")? as usize;
        let level = MANTLE_LEVELS
            .get(index)
            .copied()
            .or_input("Ardent has six baseline mantle slots")?;
        let context = open_level(d, level)?;
        reject_rule(
            slot != d.ardent_mantles.len() as u32 + 1 || d.ardent_mantles.contains_key(&slot),
            "Fill Ardent mantle slots once in acquisition order; the first two are primary",
        )?;
        let mantle = crate::mantle_catalog::canonical(mantle)
            .or_input("Select one of the thirty primary-book mantles")?;
        reject_rule(
            d.ardent_mantles.values().any(|r| r.mantle == mantle),
            "Choose a distinct additional mantle",
        )?;
        let mut updated = d.clone();
        updated.ardent_mantles.insert(
            slot,
            ArdentMantle {
                mantle: mantle.into(),
                acquisition_class_level: level,
                character_level: context.character_level,
                source: trimmed_source.into(),
            },
        );
        next_revision(&mut updated)?;
        Ok(updated)
    }
    pub fn select_ardent_mantle(
        &self,
        d: &CharacterDraft,
        slot: u32,
        mantle: &str,
        source: &str,
    ) -> Result<CharacterDraft, String> {
        self.select_ardent_mantle_checked(d, slot, mantle, source)
            .map_err(Into::into)
    }

    pub fn decide_ardent_priority_checked(
        &self,
        d: &CharacterDraft,
        level: u32,
        demote: Option<&str>,
        promote: Option<&str>,
        source: &str,
    ) -> EngineResult<CharacterDraft> {
        let trimmed_source = source_text(source)?;
        open_level(d, level)?;
        require_mantles(d, level)?;
        reject_rule(
            ![8, 15].contains(&level)
                || d.ardent_priority.contains_key(&level)
                || ![level as usize, level as usize + 1].contains(&d.ardent_powers.len()),
            "Record one swap or decline during Ardent eight or fifteen, after that level's mantle acquisition and before advancing again",
        )?;
        let primary = primary_at(d, level)?;
        let current = counts(d);
        let (demoted, promoted, catch_up_required) = match (demote, promote) {
            (None, None) => (None, None, false),
            (Some(old), Some(new)) => {
                reject_unimpl(
                    d.ardent_priority
                        .values()
                        .any(|dec| dec.catch_up_required && dec.catch_up_completed.is_none()),
                    "Finish the earlier promoted mantle's mandatory learning before another priority swap; overlapping catch-up obligations are not resolved by this path",
                )?;
                let old =
                    crate::mantle_catalog::canonical(old).or_input("Unknown primary mantle")?;
                let new =
                    crate::mantle_catalog::canonical(new).or_input("Unknown secondary mantle")?;
                reject_rule(
                    !primary.contains(old)
                        || primary.contains(new)
                        || !d.ardent_mantles.values().any(|r| r.mantle == new),
                    "Swap exactly one actually acquired primary mantle with an acquired secondary mantle",
                )?;
                let amount = current.get(new).copied().unwrap_or(0);
                let behind = current
                    .iter()
                    .any(|(name, count)| name != new && *count > amount);
                (Some(old.into()), Some(new.into()), behind)
            }
            _ => {
                return Err(EngineError::invalid_input("Supply both the demoted primary and promoted secondary, or neither to decline this optional swap"));
            }
        };
        let mut updated = d.clone();
        updated.ardent_priority.insert(
            level,
            ArdentPriorityDecision {
                class_level: level,
                demoted,
                promoted,
                catch_up_required,
                catch_up_completed: None,
                source: trimmed_source.into(),
            },
        );
        next_revision(&mut updated)?;
        Ok(updated)
    }
    pub fn decide_ardent_priority(
        &self,
        d: &CharacterDraft,
        level: u32,
        demote: Option<&str>,
        promote: Option<&str>,
        source: &str,
    ) -> Result<CharacterDraft, String> {
        self.decide_ardent_priority_checked(d, level, demote, promote, source)
            .map_err(Into::into)
    }

    pub fn select_ardent_power_checked(
        &self,
        d: &CharacterDraft,
        slot: u32,
        mantle: &str,
        power: &str,
        source: &str,
    ) -> EngineResult<CharacterDraft> {
        let trimmed_source = source_text(source)?;
        let level = pcgen_core::ardent::power_acquisition_level(slot)
            .or_input("Ardent has twenty-one baseline known-power slots")?;
        let context = open_level(d, level)?;
        require_mantles(d, level)?;
        reject_rule(
            slot != d.ardent_powers.len() as u32 + 1 || d.ardent_powers.contains_key(&slot),
            "Choose each acquired Ardent power slot once, in chronological order",
        )?;
        let mantle = crate::mantle_catalog::canonical(mantle).or_input("Unknown mantle")?;
        reject_rule(
            !d.ardent_mantles
                .values()
                .any(|r| r.mantle == mantle && r.acquisition_class_level <= level),
            "The power must come from a mantle acquired by this specific learning level",
        )?;
        let (power_level, name) = crate::mantle_catalog::powers(mantle)
            .or_data("Mantle list unavailable")?
            .iter()
            .find(|(_, n)| {
                n.eq_ignore_ascii_case(power.trim())
                    || power_key(n).eq_ignore_ascii_case(power.trim())
            })
            .copied()
            .or_input("Select a power from this mantle's printed source list")?;
        reject_rule(
            !can_learn(context, power_level),
            "The learning level's actual Wisdom and baseline manifester PP limit must permit this power; the first two powers must cost one PP",
        )?;
        reject_rule(
            known(d, name),
            "A power already known cannot fill another slot through a different mantle",
        )?;
        reject_rule(
            required_catch_up(d, level).is_some_and(|forced| forced != mantle),
            "The previously promoted primary mantle must receive each next-level power until its known count exceeds every other mantle",
        )?;
        let primary = primary_at(d, level)?;
        let current = counts(d);
        let exhausted_choice = !regular_choice(&primary, &current, mantle);
        reject_rule(
            exhausted_choice && has_regular_alternative(d, context, &primary, &current)?,
            "A secondary mantle cannot exceed either primary while a source-valid ordinary learning choice exists",
        )?;
        let mut updated = d.clone();
        updated.ardent_powers.insert(
            slot,
            ArdentPower {
                power: power_key(name),
                power_name: name.into(),
                mantle: mantle.into(),
                power_level,
                minimum_power_points: crate::mantle_catalog::minimum_cost(power_level)
                    .or_input("Unsupported power level")?,
                acquisition_class_level: level,
                character_level: context.character_level,
                exhausted_choice,
                source: trimmed_source.into(),
            },
        );
        let after = counts(&updated);
        for decision in updated
            .ardent_priority
            .values_mut()
            .filter(|dec| dec.catch_up_required && dec.catch_up_completed.is_none())
        {
            if let Some(promoted) = &decision.promoted {
                let number = after.get(promoted).copied().unwrap_or(0);
                if after
                    .iter()
                    .all(|(n, count)| n == promoted || number > *count)
                {
                    decision.catch_up_completed = Some(level);
                }
            }
        }
        next_revision(&mut updated)?;
        Ok(updated)
    }
    pub fn select_ardent_power(
        &self,
        d: &CharacterDraft,
        slot: u32,
        mantle: &str,
        power: &str,
        source: &str,
    ) -> Result<CharacterDraft, String> {
        self.select_ardent_power_checked(d, slot, mantle, power, source)
            .map_err(Into::into)
    }

    pub fn require_ardent_acquisition_edit_checked(
        &self,
        before: &CharacterDraft,
        after: &CharacterDraft,
    ) -> EngineResult<()> {
        let msg = "Use sourced Ardent learning, mantle, power and priority operations rather than rewriting acquisitions through ordinary editing";
        MantleGate::require_all(&[
            (
                before.class_play.psionics.ardent_sense == after.class_play.psionics.ardent_sense,
                "Use the sourced Ardent Light and Darkness acquisition operation instead of rewriting its fixed sense choice through ordinary editing",
            ),
            (before.ardent_learning == after.ardent_learning, msg),
            (before.ardent_mantles == after.ardent_mantles, msg),
            (before.ardent_powers == after.ardent_powers, msg),
            (before.ardent_priority == after.ardent_priority, msg),
        ])
    }
    pub fn require_ardent_acquisition_edit(
        &self,
        before: &CharacterDraft,
        after: &CharacterDraft,
    ) -> Result<(), String> {
        self.require_ardent_acquisition_edit_checked(before, after)
            .map_err(Into::into)
    }
}

fn power_key(name: &str) -> String {
    format!(
        "cpsi_mantle:{}",
        name.trim().to_ascii_lowercase().replace(' ', "_")
    )
}
