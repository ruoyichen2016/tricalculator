//! Wu Jen historical acquisition replay helpers (mastery, spell secrets,
//! taboos, bonus metamagic, free/copied/reconstructed spellbooks).

use super::reconstruct::{has_class_level_at_frame, has_class_through_level, ReplayCtx};
use crate::magic::{
    ExtraWuJenSpellSecret, SpellRule, WuJenBookAcquisition, WuJenElement, WuJenSpellSecret,
};
use crate::{CoreError, CoreResult, DraftSpell};
use std::collections::BTreeSet;

fn is_wu_jen_spell(spell: &DraftSpell) -> bool {
    spell
        .class_id
        .as_deref()
        .is_some_and(|class| class.eq_ignore_ascii_case("Wu Jen"))
}

fn is_valid_secret_modification(rule: SpellRule) -> bool {
    matches!(
        rule,
        SpellRule::Enlarge | SpellRule::Extend | SpellRule::Still | SpellRule::Silent
    )
}

fn is_known_for_secret(spells: &[DraftSpell], spell_name: &str) -> bool {
    spell_name.eq_ignore_ascii_case("Read Magic")
        || spells
            .iter()
            .any(|spell| spell.name.eq_ignore_ascii_case(spell_name) && is_wu_jen_spell(spell))
}

pub(super) fn apply_elemental_mastery(
    ctx: &mut ReplayCtx<'_>,
    level: u32,
    element: WuJenElement,
) -> CoreResult<()> {
    let acquired = has_class_level_at_frame(&ctx.source.advancement, level, "Wu Jen", 6);
    if !acquired || ctx.draft.wu_jen_elemental_mastery.is_some() {
        return Err(CoreError::rule_violation(
            "Record one Elemental Mastery acquisition in the actual Wu Jen level-6 frame",
        ));
    }
    ctx.draft.wu_jen_elemental_mastery = Some(element);
    Ok(())
}

pub(super) fn apply_spell_secret(
    ctx: &mut ReplayCtx<'_>,
    level: u32,
    class_level: u32,
    secret: &WuJenSpellSecret,
    taboo: &str,
) -> CoreResult<()> {
    let acquired = [3, 9, 12, 15, 18].contains(&class_level)
        && has_class_level_at_frame(&ctx.source.advancement, level, "Wu Jen", class_level);
    let known = is_known_for_secret(&ctx.draft.spells, &secret.spell);
    if !acquired
        || !known
        || ctx.draft.wu_jen_spell_secrets.contains_key(&class_level)
        || !is_valid_secret_modification(secret.modification)
        || taboo.trim().is_empty()
        || taboo.len() > 1000
        || ctx
            .draft
            .wu_jen_taboos
            .values()
            .any(|old| old.trim().eq_ignore_ascii_case(taboo.trim()))
        || ctx.draft.wu_jen_spell_secrets.values().any(|old| {
            old.spell.eq_ignore_ascii_case(&secret.spell) && old.modification == secret.modification
        })
    {
        return Err(CoreError::rule_violation("Spell Secret requires its actual class acquisition frame, a previously known Wu Jen spell, an unused modification and an additional taboo"));
    }
    ctx.draft
        .wu_jen_spell_secrets
        .insert(class_level, secret.clone());
    ctx.draft
        .wu_jen_taboos
        .insert(class_level, taboo.trim().into());
    Ok(())
}

pub(super) fn apply_initial_taboo(
    ctx: &mut ReplayCtx<'_>,
    level: u32,
    taboo: &str,
) -> CoreResult<()> {
    let acquired = has_class_level_at_frame(&ctx.source.advancement, level, "Wu Jen", 1);
    if !acquired
        || ctx.draft.wu_jen_taboos.contains_key(&1)
        || taboo.trim().is_empty()
        || taboo.len() > 1000
        || ctx
            .draft
            .wu_jen_taboos
            .values()
            .any(|old| old.trim().eq_ignore_ascii_case(taboo.trim()))
    {
        return Err(CoreError::rule_violation(
            "Record one distinct initial taboo in the actual Wu Jen level-1 acquisition frame",
        ));
    }
    ctx.draft.wu_jen_taboos.insert(1, taboo.trim().into());
    Ok(())
}

pub(super) fn apply_bonus_metamagic(
    ctx: &mut ReplayCtx<'_>,
    level: u32,
    feat: &str,
) -> CoreResult<()> {
    let acquired = has_class_level_at_frame(&ctx.source.advancement, level, "Wu Jen", 1);
    if !acquired
        || feat.trim().is_empty()
        || feat.len() > 1000
        || ctx
            .draft
            .abilities
            .iter()
            .any(|(pool, _)| pool.eq_ignore_ascii_case("wu_jen_bonus_metamagic_1"))
    {
        return Err(CoreError::rule_violation(
            "Record one Wu Jen bonus metamagic feat in the actual first Wu Jen frame",
        ));
    }
    ctx.draft
        .abilities
        .push(("wu_jen_bonus_metamagic_1".into(), feat.trim().into()));
    ctx.draft
        .feat_acquired_at
        .entry(feat.trim().into())
        .or_insert(level);
    Ok(())
}

pub(super) fn apply_extra_spell_secret(
    ctx: &mut ReplayCtx<'_>,
    level: u32,
    slot: u32,
    record: &ExtraWuJenSpellSecret,
) -> CoreResult<()> {
    let wu_level = ctx
        .source
        .advancement
        .iter()
        .filter(|frame| frame.character_level <= level)
        .flat_map(|frame| frame.lanes.iter())
        .filter(|lane| lane.class_id.eq_ignore_ascii_case("Wu Jen"))
        .map(|lane| lane.class_level)
        .max()
        .unwrap_or(0);
    let known = is_known_for_secret(&ctx.draft.spells, &record.secret.spell);
    let duplicate = ctx
        .draft
        .wu_jen_spell_secrets
        .values()
        .chain(
            ctx.draft
                .extra_wu_jen_spell_secrets
                .values()
                .map(|entry| &entry.secret),
        )
        .any(|old| {
            old.spell.eq_ignore_ascii_case(&record.secret.spell)
                && old.modification == record.secret.modification
        });
    if slot == 0
        || wu_level < 3
        || !known
        || record.acquired_at != level
        || ctx.draft.extra_wu_jen_spell_secrets.contains_key(&slot)
        || !is_valid_secret_modification(record.secret.modification)
        || duplicate
        || record.taboo.trim().is_empty()
        || record.taboo.len() > 1000
        || ctx
            .draft
            .wu_jen_taboos
            .values()
            .chain(
                ctx.draft
                    .extra_wu_jen_spell_secrets
                    .values()
                    .map(|entry| &entry.taboo),
            )
            .any(|old| old.trim().eq_ignore_ascii_case(record.taboo.trim()))
    {
        return Err(CoreError::rule_violation("Extra Spell Secret requires its historical Wu Jen ability, known spell, unique modification, additional taboo and unused feat ordinal"));
    }
    ctx.draft
        .extra_wu_jen_spell_secrets
        .insert(slot, record.clone());
    Ok(())
}

pub(super) fn apply_book_acquisition(
    ctx: &mut ReplayCtx<'_>,
    level: u32,
    class_level: u32,
    record: &WuJenBookAcquisition,
    spells: &[DraftSpell],
) -> CoreResult<()> {
    let acquired = has_class_level_at_frame(&ctx.source.advancement, level, "Wu Jen", class_level);
    let names = record
        .spells
        .iter()
        .map(|name| name.trim().to_ascii_lowercase())
        .collect::<BTreeSet<_>>();
    let entries = spells
        .iter()
        .map(|spell| spell.name.trim().to_ascii_lowercase())
        .collect::<BTreeSet<_>>();
    if !acquired
        || class_level == 0
        || record.character_level != level
        || record.book.trim().is_empty()
        || record.book.len() > 200
        || spells.is_empty()
        || names != entries
        || names.len() != record.spells.len()
        || entries.len() != spells.len()
        || ctx
            .draft
            .wu_jen_book_acquisitions
            .contains_key(&class_level)
        || spells.iter().any(|spell| {
            spell.name.trim().is_empty()
                || spell.level > 9
                || spell.times_memorized != 0
                || !is_wu_jen_spell(spell)
                || !spell
                    .book
                    .as_deref()
                    .is_some_and(|book| book.trim().eq_ignore_ascii_case(record.book.trim()))
                || ctx
                    .draft
                    .spells
                    .iter()
                    .any(|old| old.name.eq_ignore_ascii_case(&spell.name) && is_wu_jen_spell(old))
        })
    {
        return Err(CoreError::rule_violation("Wu Jen free book acquisition requires its actual class frame, a matching spell/book record and distinct unprepared spell entries"));
    }
    ctx.draft.spells.extend(spells.iter().cloned());
    ctx.draft
        .wu_jen_book_acquisitions
        .insert(class_level, record.clone());
    Ok(())
}

pub(super) fn apply_copied_spell(
    ctx: &mut ReplayCtx<'_>,
    level: u32,
    writing: &str,
    spell: &DraftSpell,
) -> CoreResult<()> {
    let acquired = has_class_through_level(&ctx.source.advancement, level, "Wu Jen");
    if !acquired
        || writing.trim().is_empty()
        || spell.name.trim().is_empty()
        || spell.level > 9
        || spell.times_memorized != 0
        || !is_wu_jen_spell(spell)
        || !spell
            .book
            .as_deref()
            .is_some_and(|book| !book.trim().is_empty())
        || ctx
            .draft
            .spells
            .iter()
            .any(|old| old.name.eq_ignore_ascii_case(&spell.name) && is_wu_jen_spell(old))
    {
        return Err(CoreError::rule_violation("Historical new-spell copying requires an acquired Wu Jen track and a distinct unprepared book entry"));
    }
    ctx.draft.spells.push(spell.clone());
    Ok(())
}

pub(super) fn apply_reconstructed_spell(
    ctx: &mut ReplayCtx<'_>,
    level: u32,
    operation: &str,
    spell: &DraftSpell,
    source_book: Option<&str>,
) -> CoreResult<()> {
    let target = spell
        .book
        .as_deref()
        .filter(|book| !book.trim().is_empty() && book.trim().len() <= 200);
    let acquired = has_class_through_level(&ctx.source.advancement, level, "Wu Jen");
    let known = ctx.draft.spells.iter().any(|old| {
        old.name.eq_ignore_ascii_case(&spell.name)
            && old.level == spell.level
            && is_wu_jen_spell(old)
            && source_book.is_none_or(|source| {
                old.book
                    .as_deref()
                    .is_some_and(|book| book.trim().eq_ignore_ascii_case(source.trim()))
            })
    });
    if !acquired
        || operation.is_empty()
        || operation.len() > 200
        || !operation
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"-_".contains(&byte))
        || spell.name.trim().is_empty()
        || !known
        || target.is_none()
        || spell.times_memorized != 0
        || spell.level > 9
        || !is_wu_jen_spell(spell)
        || source_book.is_some_and(|source| {
            source.trim().is_empty()
                || source.trim().len() > 200
                || target.is_some_and(|book| book.trim().eq_ignore_ascii_case(source.trim()))
        })
        || ctx.draft.spells.iter().any(|old| {
            old.name.eq_ignore_ascii_case(&spell.name)
                && is_wu_jen_spell(old)
                && old
                    .book
                    .as_deref()
                    .zip(spell.book.as_deref())
                    .is_some_and(|(old, new)| old.trim().eq_ignore_ascii_case(new.trim()))
        })
    {
        return Err(CoreError::rule_violation("Book reconstruction requires a previously known Wu Jen spell, valid source and distinct physical receiving book"));
    }
    ctx.draft.spells.push(spell.clone());
    Ok(())
}
