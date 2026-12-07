//! Wizard spellbook and core spontaneous (Bard/Sorcerer) historical replay helpers.

use super::reconstruct::{has_class_level_at_frame, ReplayCtx};
use crate::class_play::{
    CoreSpontaneousAcquisition, WizardInitialBook, WizardLevelBook, WizardSpecialization,
};
use crate::{CoreError, CoreResult, DraftSpell};
use std::collections::BTreeSet;

pub(super) fn apply_wizard_level_book(
    ctx: &mut ReplayCtx<'_>,
    level: u32,
    record: &WizardLevelBook,
) -> CoreResult<()> {
    if record.class_level < 2
        || !ctx.state.wizard_book_levels.insert(record.class_level)
        || ctx
            .source
            .class_play
            .arcane
            .wizard_level_books
            .get(&record.class_level)
            != Some(record)
        || record.spells.len() != 2
        || record.highest_castable > 9
        || record.source.trim().is_empty()
        || !has_class_level_at_frame(&ctx.draft.advancement, level, "Wizard", record.class_level)
    {
        return Err(CoreError::rule_violation(
            "Wizard free-spell event must match its unique protected actual class-level grant",
        ));
    }
    let mut names = BTreeSet::new();
    for spell in &record.spells {
        if !names.insert(spell.name.to_ascii_lowercase())
            || spell.level > record.highest_castable
            || record.intelligence < 10 + spell.level as i32
            || spell.class_id.as_deref() != Some("Wizard")
            || spell.book.as_deref() != Some(record.book.as_str())
            || spell.times_memorized != 0
            || ctx.draft.spells.iter().any(|old| {
                old.class_id.as_deref() == Some("Wizard")
                    && old.name.eq_ignore_ascii_case(&spell.name)
            })
        {
            return Err(CoreError::rule_violation(
                "Wizard free-spell event contains invalid or already known entries",
            ));
        }
    }
    ctx.draft.spells.extend(record.spells.clone());
    Ok(())
}

pub(super) fn apply_wizard_specialization(
    ctx: &mut ReplayCtx<'_>,
    level: u32,
    record: &WizardSpecialization,
) -> CoreResult<()> {
    if ctx.source.class_play.arcane.wizard_specialization.as_ref() != Some(record)
        || ctx.draft.class_play.arcane.wizard_specialization.is_some()
        || ctx
            .draft
            .spells
            .iter()
            .any(|spell| spell.class_id.as_deref() == Some("Wizard"))
        || !has_class_level_at_frame(&ctx.draft.advancement, level, "Wizard", 1)
    {
        return Err(CoreError::rule_violation(
            "Wizard school choice must precede its original book grant in the actual Wizard-1 frame",
        ));
    }
    ctx.draft.class_play.arcane.wizard_specialization = Some(record.clone());
    Ok(())
}

pub(super) fn apply_wizard_initial_book(
    ctx: &mut ReplayCtx<'_>,
    level: u32,
    record: &WizardInitialBook,
) -> CoreResult<()> {
    if ctx.source.class_play.arcane.wizard_initial_book.as_ref() != Some(record)
        || record.intelligence < 11
        || record.source.trim().is_empty()
        || !has_class_level_at_frame(&ctx.draft.advancement, level, "Wizard", 1)
        || ctx.draft.spells.iter().any(|spell| {
            spell
                .class_id
                .as_deref()
                .is_some_and(|class| class.eq_ignore_ascii_case("Wizard"))
        })
    {
        return Err(CoreError::rule_violation(
            "Initial Wizard book event must match its actual protected first-level grant",
        ));
    }
    let required = 3 + ((record.intelligence - 10).div_euclid(2).max(0) as usize);
    let names = record
        .spells
        .iter()
        .map(|spell| spell.name.to_ascii_lowercase())
        .collect::<BTreeSet<_>>();
    if record.spells.len() > 100
        || names.len() != record.spells.len()
        || !record.spells.iter().any(|spell| spell.level == 0)
        || record
            .spells
            .iter()
            .filter(|spell| spell.level == 1)
            .count()
            != required
        || record.spells.iter().any(|spell| {
            spell.level > 1
                || spell.class_id.as_deref() != Some("Wizard")
                || spell.book.as_deref() != Some(record.book.as_str())
                || spell.times_memorized != 0
        })
    {
        return Err(CoreError::rule_violation(
            "Initial Wizard spellbook entries do not match their source grant",
        ));
    }
    ctx.draft.spells.extend(record.spells.clone());
    Ok(())
}

pub(super) fn apply_core_spontaneous_spell(
    ctx: &mut ReplayCtx<'_>,
    level: u32,
    index: u32,
    record: &CoreSpontaneousAcquisition,
) -> CoreResult<()> {
    if !ctx.state.core_spell_events.insert(index)
        || ctx
            .source
            .class_play
            .arcane
            .core_spontaneous_acquisitions
            .get(index as usize)
            != Some(record)
        || !["Bard", "Sorcerer"].contains(&record.class_id.as_str())
        || record.source.trim().is_empty()
        || record.source.len() > 1000
        || record.spell_level > 9
    {
        return Err(CoreError::rule_violation(
            "Core spontaneous spell event must match one unique protected actual acquisition record",
        ));
    }
    let acquired = ctx
        .draft
        .advancement
        .iter()
        .filter(|frame| frame.character_level <= level)
        .flat_map(|frame| frame.lanes.iter())
        .filter(|lane| lane.class_id.eq_ignore_ascii_case(&record.class_id))
        .count();
    if acquired != record.class_level as usize {
        return Err(CoreError::rule_violation(
            "Core spontaneous spell event has the wrong actual class acquisition level",
        ));
    }
    if !has_class_level_at_frame(
        &ctx.draft.advancement,
        level,
        &record.class_id,
        record.class_level,
    ) {
        return Err(CoreError::rule_violation(
            "Core spontaneous spell event must occur in its actual class-level acquisition frame",
        ));
    }
    if record
        .charisma
        .is_some_and(|score| score < 10 + record.spell_level as i32)
        || record.highest_castable.is_some_and(|highest| {
            highest < record.spell_level
                || highest > 9
                || record.replaced.is_some() && record.spell_level + 2 > highest
        })
    {
        return Err(CoreError::rule_violation(
            "Captured core spontaneous acquisition ability/maximum spell level is insufficient",
        ));
    }
    let own = |spell: &DraftSpell| {
        spell
            .class_id
            .as_deref()
            .is_some_and(|class| class.eq_ignore_ascii_case(&record.class_id))
    };
    if ctx
        .draft
        .spells
        .iter()
        .any(|spell| own(spell) && spell.name.eq_ignore_ascii_case(&record.spell))
    {
        return Err(CoreError::rule_violation(
            "Core spontaneous acquisition duplicates an already known spell",
        ));
    }
    if let Some(limit) = record.known_limit {
        let count = ctx
            .draft
            .spells
            .iter()
            .filter(|spell| own(spell) && spell.level == record.spell_level)
            .count();
        if limit == 0
            || if record.replaced.is_some() {
                count > limit as usize
            } else {
                count >= limit as usize
            }
        {
            return Err(CoreError::rule_violation(
                "Core spontaneous acquisition exceeds its captured known-spell quota",
            ));
        }
    }
    if let Some(old) = &record.replaced {
        let milestone = if record.class_id == "Sorcerer" {
            record.class_level >= 4 && record.class_level.is_multiple_of(2)
        } else {
            record.class_level >= 5 && (record.class_level - 5).is_multiple_of(3)
        };
        if !milestone
            || !ctx
                .state
                .core_spell_exchanges
                .insert((record.class_id.clone(), record.class_level))
        {
            return Err(CoreError::rule_violation(
                "Invalid or repeated core spontaneous milestone exchange",
            ));
        }
        let at = ctx
            .draft
            .spells
            .iter()
            .position(|spell| {
                own(spell)
                    && spell.name.eq_ignore_ascii_case(old)
                    && spell.level == record.spell_level
            })
            .ok_or_else(|| {
                CoreError::rule_violation(
                    "Core spontaneous exchange precedes its same-track known spell",
                )
            })?;
        ctx.draft.spells.remove(at);
    }
    ctx.draft.spells.push(DraftSpell {
        name: record.spell.clone(),
        level: record.spell_level,
        class_id: Some(record.class_id.clone()),
        times_memorized: 0,
        book: None,
    });
    Ok(())
}
