//! Complete Psionic pp.5-8: sourced, sequential Ardent acquisition.
use crate::{CharacterDraft, Engine};
use pcgen_core::ardent::{
    ArdentHistoricalLearning, ArdentLearningLevel, ArdentMantle, ArdentPower,
    ArdentPriorityDecision, MANTLE_LEVELS,
};
use std::collections::{BTreeMap, BTreeSet};

fn source_text(source: &str) -> Result<(), String> {
    if source.trim().is_empty() || source.len() > 4000 {
        return Err(
            "Record actual Ardent acquisition evidence in a nonempty source up to 4000 characters"
                .into(),
        );
    }
    Ok(())
}

fn next_revision(d: &mut CharacterDraft) -> Result<(), String> {
    d.class_play.revision = d
        .class_play
        .revision
        .checked_add(1)
        .ok_or("Ardent acquisition revision overflow")?;
    Ok(())
}

fn open_level(d: &CharacterDraft, level: u32) -> Result<&ArdentLearningLevel, String> {
    let (key, record) = d
        .ardent_learning
        .last_key_value()
        .ok_or("Record this Ardent level's actual learning context first")?;
    if *key != level || record.class_level != level || d.level_in_class("Ardent") < level {
        return Err("Resolve acquisition in its current open Ardent learning level; later levels cannot rewrite an earlier choice".into());
    }
    Ok(record)
}

fn require_mantles(d: &CharacterDraft, level: u32) -> Result<(), String> {
    for (index, required) in MANTLE_LEVELS
        .iter()
        .enumerate()
        .filter(|(_, required)| **required <= level)
    {
        if d.ardent_mantles
            .get(&(index as u32 + 1))
            .is_none_or(|record| record.acquisition_class_level != *required)
        {
            return Err("Select every mantle acquired through this learning level before choosing powers or advancing".into());
        }
    }
    Ok(())
}

pub(crate) fn mantle_granted(d: &CharacterDraft, name: &str) -> bool {
    granted_mantle(d, name).is_some()
}
pub(crate) fn granted_mantle<'a>(d: &'a CharacterDraft, name: &str) -> Option<&'a ArdentMantle> {
    granted_mantle_acquisition(d, name).map(|(_, record)| record)
}
pub(crate) fn granted_mantle_acquisition<'a>(
    d: &'a CharacterDraft,
    name: &str,
) -> Option<(u32, &'a ArdentMantle)> {
    d.ardent_mantles
        .iter()
        .find(|(slot, record)| {
            **slot > 0
                && MANTLE_LEVELS.get(slot.saturating_sub(1) as usize)
                    == Some(&record.acquisition_class_level)
                && d.level_in_class("Ardent") >= record.acquisition_class_level
                && record.character_level <= d.total_level()
                && d.ardent_learning
                    .get(&record.acquisition_class_level)
                    .is_some_and(|learning| {
                        learning.class_level == record.acquisition_class_level
                            && learning.character_level == record.character_level
                            && learning.character_level >= learning.class_level
                    })
                && record.mantle.eq_ignore_ascii_case(name)
        })
        .map(|(slot, record)| (*slot, record))
}

fn primary_at(d: &CharacterDraft, level: u32) -> Result<BTreeSet<String>, String> {
    let mut primary = BTreeSet::new();
    for slot in [1, 2] {
        primary.insert(
            d.ardent_mantles
                .get(&slot)
                .ok_or("Select both initial primary mantles")?
                .mantle
                .clone(),
        );
    }
    for (_, decision) in d.ardent_priority.range(..=level) {
        match (&decision.demoted,&decision.promoted) {
            (Some(demoted),Some(promoted))=>{
                if !primary.remove(demoted) || !primary.insert(promoted.clone()) {return Err("The recorded Ardent priority history is inconsistent".into());}
            },
            (None,None)=>{},_=>return Err("An Ardent priority decision must swap exactly one primary and one secondary mantle or decline".into()),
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
        .find(|decision| {
            decision.catch_up_required
                && decision.catch_up_completed.is_none()
                && decision.class_level < level
        })
        .and_then(|decision| decision.promoted.as_deref())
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
/// including powers whose manifestation effects are not implemented. Missing
/// effect implementations never manufacture the printed learning exception.
fn has_regular_alternative(
    d: &CharacterDraft,
    context: &ArdentLearningLevel,
    primary: &BTreeSet<String>,
    counts: &BTreeMap<String, u32>,
) -> Result<bool, String> {
    let forced = required_catch_up(d, context.class_level);
    for record in d
        .ardent_mantles
        .values()
        .filter(|record| record.acquisition_class_level <= context.class_level)
    {
        let list=crate::mantle_catalog::powers(&record.mantle).ok_or("A complete primary mantle list is required before applying the exhausted-choice exception")?;
        if forced.is_some_and(|name| name != record.mantle)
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
            .map(|name| (*name).into())
            .collect()
    }

    pub fn ardent_primary_mantles(&self, d: &CharacterDraft) -> Result<Vec<String>, String> {
        Ok(primary_at(d, d.level_in_class("Ardent"))?
            .into_iter()
            .collect())
    }

    /// Establish one immutable learning context. Historical backfill records
    /// explicit old Wisdom/character level; it never substitutes current stats.
    /// Only baseline Ardent class manifester levels are integrated here.
    pub fn record_ardent_learning_level(
        &self,
        d: &CharacterDraft,
        level: u32,
        historical: Option<&ArdentHistoricalLearning>,
        source: &str,
    ) -> Result<CharacterDraft, String> {
        source_text(source)?;
        if !(1..=20).contains(&level)
            || d.level_in_class("Ardent") < level
            || d.ardent_learning.contains_key(&level)
            || d.ardent_learning
                .last_key_value()
                .map_or(1, |(previous, _)| previous + 1)
                != level
        {
            return Err(
                "Record acquired Ardent learning levels once, in order from one through twenty"
                    .into(),
            );
        }
        if level > 1 {
            require_mantles(d, level - 1)?;
            if d.ardent_powers.len() != level as usize
                || [8, 15].contains(&(level - 1)) && !d.ardent_priority.contains_key(&(level - 1))
            {
                return Err("Finish the previous level's powers and any eighth/fifteenth-level priority decision before recording another learning level".into());
            }
        }
        let (character_level, wisdom, historical, evidence) = if let Some(history) = historical {
            source_text(&history.source)?;
            if level >= d.level_in_class("Ardent")
                || history.character_level < level
                || history.character_level >= d.total_level()
                || !(1..=500).contains(&history.wisdom)
            {
                return Err("Historical acquisition needs an earlier acquired Ardent level, its actual earlier total character level and sourced Wisdom from that time".into());
            }
            (
                history.character_level,
                history.wisdom,
                true,
                format!("{source}; historical learning evidence: {}", history.source),
            )
        } else {
            if level != d.level_in_class("Ardent") {
                return Err("An older learning slot requires explicit historical character-level and Wisdom evidence; current stats cannot backfill it".into());
            }
            let snapshot = self.evaluate(d);
            if !snapshot.is_available() {
                return Err(snapshot.diagnostics.join("; "));
            }
            let wisdom = *snapshot
                .stats
                .get("WIS")
                .ok_or("Current native Wisdom is unavailable")?;
            (d.total_level(), wisdom, false, source.trim().into())
        };
        if d.ardent_learning
            .last_key_value()
            .is_some_and(|(_, previous)| previous.character_level >= character_level)
        {
            return Err("Successive Ardent class levels must have strictly increasing recorded total character levels".into());
        }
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

    pub fn select_ardent_mantle(
        &self,
        d: &CharacterDraft,
        slot: u32,
        mantle: &str,
        source: &str,
    ) -> Result<CharacterDraft, String> {
        source_text(source)?;
        let level = MANTLE_LEVELS
            .get(
                slot.checked_sub(1)
                    .ok_or("Ardent mantle slots begin at one")? as usize,
            )
            .copied()
            .ok_or("Ardent has six baseline mantle slots")?;
        let context = open_level(d, level)?;
        if slot != d.ardent_mantles.len() as u32 + 1 || d.ardent_mantles.contains_key(&slot) {
            return Err(
                "Fill Ardent mantle slots once in acquisition order; the first two are primary"
                    .into(),
            );
        }
        let mantle = crate::mantle_catalog::canonical(mantle)
            .ok_or("Select one of the thirty primary-book mantles")?;
        if d.ardent_mantles
            .values()
            .any(|record| record.mantle == mantle)
        {
            return Err("Choose a distinct additional mantle".into());
        }
        let mut updated = d.clone();
        updated.ardent_mantles.insert(
            slot,
            ArdentMantle {
                mantle: mantle.into(),
                acquisition_class_level: level,
                character_level: context.character_level,
                source: source.trim().into(),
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
        source_text(source)?;
        open_level(d, level)?;
        require_mantles(d, level)?;
        if ![8, 15].contains(&level)
            || d.ardent_priority.contains_key(&level)
            || ![level as usize, level as usize + 1].contains(&d.ardent_powers.len())
        {
            return Err("Record one swap or decline during Ardent eight or fifteen, after that level's mantle acquisition and before advancing again".into());
        }
        let primary = primary_at(d, level)?;
        let current = counts(d);
        let (demoted,promoted,catch_up_required)=match (demote,promote) {
            (None,None)=>(None,None,false),
            (Some(old),Some(new))=>{
                if d.ardent_priority.values().any(|decision|decision.catch_up_required && decision.catch_up_completed.is_none()) {
                    return Err("Finish the earlier promoted mantle's mandatory learning before another priority swap; overlapping catch-up obligations are not resolved by this path".into());
                }
                let old=crate::mantle_catalog::canonical(old).ok_or("Unknown primary mantle")?;
                let new=crate::mantle_catalog::canonical(new).ok_or("Unknown secondary mantle")?;
                if !primary.contains(old) || primary.contains(new) || !d.ardent_mantles.values().any(|record|record.mantle==new) {
                    return Err("Swap exactly one actually acquired primary mantle with an acquired secondary mantle".into());
                }
                let amount=current.get(new).copied().unwrap_or(0);
                let behind=current.iter().any(|(name,count)|name!=new && *count>amount);
                (Some(old.into()),Some(new.into()),behind)
            },_=>return Err("Supply both the demoted primary and promoted secondary, or neither to decline this optional swap".into()),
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
                source: source.trim().into(),
            },
        );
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
        source_text(source)?;
        let level = pcgen_core::ardent::power_acquisition_level(slot)
            .ok_or("Ardent has twenty-one baseline known-power slots")?;
        let context = open_level(d, level)?;
        require_mantles(d, level)?;
        if slot != d.ardent_powers.len() as u32 + 1 || d.ardent_powers.contains_key(&slot) {
            return Err(
                "Choose each acquired Ardent power slot once, in chronological order".into(),
            );
        }
        let mantle = crate::mantle_catalog::canonical(mantle).ok_or("Unknown mantle")?;
        if !d
            .ardent_mantles
            .values()
            .any(|record| record.mantle == mantle && record.acquisition_class_level <= level)
        {
            return Err(
                "The power must come from a mantle acquired by this specific learning level".into(),
            );
        }
        let (power_level, name) = crate::mantle_catalog::powers(mantle)
            .ok_or("Mantle list unavailable")?
            .iter()
            .find(|(_, name)| {
                name.eq_ignore_ascii_case(power.trim())
                    || power_key(name).eq_ignore_ascii_case(power.trim())
            })
            .copied()
            .ok_or("Select a power from this mantle's printed source list")?;
        if !can_learn(context, power_level) {
            return Err("The learning level's actual Wisdom and baseline manifester PP limit must permit this power; the first two powers must cost one PP".into());
        }
        if known(d, name) {
            return Err(
                "A power already known cannot fill another slot through a different mantle".into(),
            );
        }
        if required_catch_up(d, level).is_some_and(|forced| forced != mantle) {
            return Err("The previously promoted primary mantle must receive each next-level power until its known count exceeds every other mantle".into());
        }
        let primary = primary_at(d, level)?;
        let current = counts(d);
        let exhausted_choice = !regular_choice(&primary, &current, mantle);
        if exhausted_choice && has_regular_alternative(d, context, &primary, &current)? {
            return Err("A secondary mantle cannot exceed either primary while a source-valid ordinary learning choice exists".into());
        }
        let mut updated = d.clone();
        updated.ardent_powers.insert(
            slot,
            ArdentPower {
                power: power_key(name),
                power_name: name.into(),
                mantle: mantle.into(),
                power_level,
                minimum_power_points: crate::mantle_catalog::minimum_cost(power_level)
                    .ok_or("Unsupported power level")?,
                acquisition_class_level: level,
                character_level: context.character_level,
                exhausted_choice,
                source: source.trim().into(),
            },
        );
        let after = counts(&updated);
        for decision in updated
            .ardent_priority
            .values_mut()
            .filter(|decision| decision.catch_up_required && decision.catch_up_completed.is_none())
        {
            if let Some(promoted) = &decision.promoted {
                let number = after.get(promoted).copied().unwrap_or(0);
                if after
                    .iter()
                    .all(|(name, count)| name == promoted || number > *count)
                {
                    decision.catch_up_completed = Some(level);
                }
            }
        }
        next_revision(&mut updated)?;
        Ok(updated)
    }

    pub fn require_ardent_acquisition_edit(
        &self,
        before: &CharacterDraft,
        after: &CharacterDraft,
    ) -> Result<(), String> {
        if before.class_play.psionics.ardent_sense != after.class_play.psionics.ardent_sense {
            return Err("Use the sourced Ardent Light and Darkness acquisition operation instead of rewriting its fixed sense choice through ordinary editing".into());
        }
        if before.ardent_learning != after.ardent_learning
            || before.ardent_mantles != after.ardent_mantles
            || before.ardent_powers != after.ardent_powers
            || before.ardent_priority != after.ardent_priority
        {
            return Err("Use sourced Ardent learning, mantle, power and priority operations rather than rewriting acquisitions through ordinary editing".into());
        }
        Ok(())
    }
}

fn power_key(name: &str) -> String {
    format!(
        "cpsi_mantle:{}",
        name.trim().to_ascii_lowercase().replace(' ', "_")
    )
}
