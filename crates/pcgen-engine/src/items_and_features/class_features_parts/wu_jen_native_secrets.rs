use super::wu_jen_spellbooks::annotate_wu_jen_error;
use crate::{CharacterDraft, Engine, EngineError, EngineResult};
use pcgen_core::magic::*;
use pcgen_engine_core::play_queries::class_features::same_feat;

impl Engine {
    fn select_wu_jen_spell_secret_historical(
        &self,
        draft: &CharacterDraft,
        history: &pcgen_core::build::BuildHistory,
        class_level: u32,
        spell: &str,
        modification: SpellRule,
        taboo: &str,
    ) -> EngineResult<CharacterDraft> {
        if ![3, 9, 12, 15, 18].contains(&class_level)
            || class_level > draft.level_in_class("Wu Jen")
            || draft.wu_jen_spell_secrets.contains_key(&class_level)
        {
            return Err(EngineError::invalid_input(
                "Choose an acquired, unfilled Wu Jen Spell Secret slot",
            ));
        }
        let acquired = draft
            .advancement
            .iter()
            .find(|frame| {
                frame.lanes.iter().any(|lane| {
                    lane.class_id.eq_ignore_ascii_case("Wu Jen") && lane.class_level == class_level
                })
            })
            .map(|frame| frame.character_level)
            .ok_or_else(|| {
                EngineError::missing_evidence("Spell Secret acquisition frame unavailable")
            })?;
        if history.recorded_through < acquired {
            return Err(EngineError::missing_evidence(
                "Record acquisition inputs through the Spell Secret frame first",
            ));
        }
        let index = history
            .events
            .partition_point(|event| event.level <= acquired);
        let mut historical = draft.build_at(acquired, index)?;
        historical
            .wu_jen_spell_secrets
            .retain(|level, _| *level < class_level);
        historical
            .wu_jen_taboos
            .retain(|level, _| *level < class_level);
        historical
            .extra_wu_jen_spell_secrets
            .retain(|_, record| record.acquired_at <= acquired);
        historical
            .wu_jen_book_acquisitions
            .retain(|level, _| *level <= class_level);
        let selected =
            self.select_wu_jen_spell_secret(&historical, class_level, spell, modification, taboo)?;
        let secret = selected
            .wu_jen_spell_secrets
            .get(&class_level)
            .ok_or_else(|| EngineError::rule_failure("Validated Spell Secret disappeared"))?
            .clone();
        let taboo = selected
            .wu_jen_taboos
            .get(&class_level)
            .ok_or_else(|| EngineError::rule_failure("Validated taboo disappeared"))?
            .clone();
        let mut updated = draft.clone();
        updated
            .build_history
            .as_mut()
            .ok_or_else(|| EngineError::missing_evidence("History disappeared"))?
            .events
            .insert(
                index,
                pcgen_core::build::BuildEvent {
                    level: acquired,
                    action: pcgen_core::build::Acquisition::WuJenSpellSecret {
                        class_level,
                        secret,
                        taboo,
                    },
                },
            );
        updated.refresh_build_projection()?;
        self.require_wu_jen_native_acquisitions(&updated)?;
        self.wu_jen_secret_modifications(&updated, "Wu Jen", spell)?;
        updated.class_play.revision = updated
            .class_play
            .revision
            .checked_add(1)
            .ok_or_else(|| EngineError::overflow("Revision overflow"))?;
        Ok(updated)
    }
    pub fn select_wu_jen_spell_secret(
        &self,
        draft: &CharacterDraft,
        class_level: u32,
        spell: &str,
        modification: SpellRule,
        taboo: &str,
    ) -> EngineResult<CharacterDraft> {
        if let Some(history) = &draft.build_history {
            return self.select_wu_jen_spell_secret_historical(
                draft,
                history,
                class_level,
                spell,
                modification,
                taboo,
            );
        }
        if ![3, 9, 12, 15, 18].contains(&class_level)
            || draft.level_in_class("Wu Jen") != class_level
        {
            return Err(EngineError::rule_failure("Select a Spell Secret at the current Wu Jen acquisition level: 3, 9, 12, 15 or 18; level 6 grants Elemental Mastery instead"));
        }
        if !matches!(
            modification,
            SpellRule::Enlarge | SpellRule::Extend | SpellRule::Still | SpellRule::Silent
        ) {
            return Err(EngineError::invalid_input(
                "Spell Secret permits only Enlarge, Extend, Still or Silent Spell",
            ));
        }
        if draft.wu_jen_spell_secrets.contains_key(&class_level) {
            return Err(EngineError::rule_failure(
                "This Spell Secret is permanent and already selected",
            ));
        }
        let taboo = taboo.trim();
        if taboo.is_empty() || taboo.len() > 1000 {
            return Err(EngineError::invalid_input(
                "Learning a Spell Secret requires one additional clearly described taboo",
            ));
        }
        if draft.wu_jen_taboos.contains_key(&class_level)
            || draft
                .wu_jen_taboos
                .values()
                .any(|old| old.trim().eq_ignore_ascii_case(taboo))
            || draft
                .extra_wu_jen_spell_secrets
                .values()
                .any(|record| record.taboo.trim().eq_ignore_ascii_case(taboo))
        {
            return Err(EngineError::rule_failure("This Spell Secret requires an additional taboo, not an existing taboo or an occupied acquisition slot"));
        }
        let selected = self
            .spell_catalog_checked(draft, "Wu Jen")?
            .into_iter()
            .find(|entry| {
                entry.spell.eq_ignore_ascii_case(spell) && entry.known && !entry.prohibited
            })
            .ok_or_else(|| {
                EngineError::rule_failure(
                    "Spell Secret requires a spell currently known as a Wu Jen",
                )
            })?;
        if self
            .wu_jen_secret_modifications(draft, "Wu Jen", &selected.spell)?
            .contains(&modification)
        {
            return Err(EngineError::rule_failure("The same spell may receive different Spell Secrets, not the same modification twice"));
        }
        let mut updated = draft.clone();
        updated.wu_jen_spell_secrets.insert(
            class_level,
            WuJenSpellSecret {
                spell: selected.spell,
                modification,
            },
        );
        updated.wu_jen_taboos.insert(class_level, taboo.into());
        updated.class_play.revision = updated
            .class_play
            .revision
            .checked_add(1)
            .ok_or_else(|| EngineError::overflow("Revision overflow"))?;
        Ok(updated)
    }
    pub fn require_wu_jen_secret_choice_edit(
        &self,
        before: &CharacterDraft,
        after: &CharacterDraft,
    ) -> EngineResult<()> {
        self.require_wu_jen_native_acquisitions(after)?;
        if before.class_play.arcane.wu_jen_taboo_breaches
            != after.class_play.arcane.wu_jen_taboo_breaches
        {
            return Err(EngineError::rule_failure("Ordinary editing cannot erase or rewrite Wu Jen taboo violations or their day-refresh status; use the native violation and daily refresh operations"));
        }
        if let Some(history) = &before.build_history {
            for event in history.events.iter().filter(|event| {
                matches!(
                    event.action,
                    pcgen_core::build::Acquisition::WuJenElementalMastery { .. }
                        | pcgen_core::build::Acquisition::WuJenSpellSecret { .. }
                        | pcgen_core::build::Acquisition::WuJenInitialTaboo { .. }
                        | pcgen_core::build::Acquisition::WuJenBonusMetamagic { .. }
                        | pcgen_core::build::Acquisition::WuJenExtraSpellSecret { .. }
                        | pcgen_core::build::Acquisition::WuJenBookAcquisition { .. }
                        | pcgen_core::build::Acquisition::WuJenCopiedSpell { .. }
                        | pcgen_core::build::Acquisition::WuJenReconstructedSpell { .. }
                )
            }) {
                if after
                    .build_history
                    .as_ref()
                    .is_none_or(|history| !history.events.contains(event))
                {
                    return Err(EngineError::rule_failure("Ordinary history editing cannot remove, move or replace an acquired Wu Jen mastery, Spell Secret, initial taboo, bonus metamagic or extra-secret event"));
                }
            }
        }
        // A completed physical inscription is not a freely editable knowledge row.
        // Book loss is represented by availability, retaining learned knowledge.
        let retained = |spell: &pcgen_core::DraftSpell| {
            after.spells.iter().any(|entry| {
                entry.name.eq_ignore_ascii_case(&spell.name)
                    && entry.level == spell.level
                    && entry
                        .class_id
                        .as_deref()
                        .is_some_and(|class| class.eq_ignore_ascii_case("Wu Jen"))
                    && entry
                        .book
                        .as_deref()
                        .zip(spell.book.as_deref())
                        .is_some_and(|(left, right)| left.trim().eq_ignore_ascii_case(right.trim()))
            })
        };
        for (id, writing) in &before.class_play.arcane.wu_jen_writings {
            for (index, copy) in writing
                .inscriptions
                .iter()
                .enumerate()
                .filter(|(_, copy)| copy.completed.is_some())
            {
                if after
                    .class_play
                    .arcane
                    .wu_jen_writings
                    .get(id)
                    .and_then(|writing| writing.inscriptions.get(index))
                    != Some(copy)
                    || copy
                        .copied_spell
                        .as_ref()
                        .is_some_and(|spell| !retained(spell))
                {
                    return Err(EngineError::rule_failure("Ordinary editing cannot rewrite completed Wu Jen copying or remove its physical book entry; record book availability separately"));
                }
            }
        }
        for (id, work) in before
            .class_play
            .arcane
            .wu_jen_book_reconstructions
            .iter()
            .filter(|(_, work)| work.completed.is_some())
        {
            if after.class_play.arcane.wu_jen_book_reconstructions.get(id) != Some(work)
                || !retained(&work.spell)
            {
                return Err(EngineError::rule_failure("Ordinary editing cannot rewrite completed Wu Jen reconstruction or remove its physical book entry; record book availability separately"));
            }
        }
        for (slot, record) in &before.creation_bonus_languages {
            if after.creation_bonus_languages.get(slot) != Some(record) {
                return Err(EngineError::rule_failure("Ordinary editing cannot rewrite a recorded starting bonus-language acquisition"));
            }
        }
        for (level, record) in &before.wu_jen_book_acquisitions {
            if after.wu_jen_book_acquisitions.get(level) != Some(record) {
                return Err(EngineError::rule_failure(
                    "Ordinary editing cannot rewrite a recorded Wu Jen free spellbook acquisition",
                ));
            }
            for name in &record.spells {
                if !after.spells.iter().any(|spell| {
                    spell.name.eq_ignore_ascii_case(name)
                        && spell
                            .class_id
                            .as_deref()
                            .is_some_and(|class| class.eq_ignore_ascii_case("Wu Jen"))
                }) {
                    return Err(EngineError::rule_failure("Removing an acquired Wu Jen book spell requires a sourced spellbook-loss or history transaction"));
                }
            }
        }
        for (slot, record) in &before.extra_wu_jen_spell_secrets {
            if after.extra_wu_jen_spell_secrets.get(slot) != Some(record) {
                return Err(EngineError::rule_failure(
                    "Ordinary editing cannot change an acquired Extra Spell Secret or its taboo",
                ));
            }
            if *slot == 0 || *slot as usize > self.extra_spell_secret_count(after) {
                return Err(EngineError::rule_failure("Ordinary editing cannot remove the Extra Spell Secret feat supporting a retained permanent binding; a sourced feat/history transition is required"));
            }
        }
        for (pool, name) in before
            .abilities
            .iter()
            .filter(|(pool, _)| pool.eq_ignore_ascii_case("wu_jen_bonus_metamagic_1"))
        {
            if !after.abilities.iter().any(|(new_pool, new_name)| {
                new_pool.eq_ignore_ascii_case(pool) && same_feat(name, new_name)
            }) {
                return Err(EngineError::rule_failure("Ordinary editing cannot remove or replace the acquired Wu Jen bonus metamagic feat"));
            }
        }
        if before.wu_jen_elemental_mastery.is_some()
            && before.wu_jen_elemental_mastery != after.wu_jen_elemental_mastery
        {
            return Err(EngineError::rule_failure(
                "Ordinary editing cannot replace an established Wu Jen elemental mastery",
            ));
        }
        for (level, taboo) in &before.wu_jen_taboos {
            if after
                .wu_jen_taboos
                .get(level)
                .is_none_or(|new| !new.trim().eq_ignore_ascii_case(taboo.trim()))
            {
                return Err(EngineError::rule_failure(
                    "Ordinary editing cannot remove or replace an established Wu Jen taboo",
                ));
            }
        }
        for (level, secret) in &before.wu_jen_spell_secrets {
            if after.wu_jen_spell_secrets.get(level) != Some(secret) {
                return Err(EngineError::rule_failure("An acquired Wu Jen Spell Secret cannot be removed or changed by ordinary editing"));
            }
        }
        Ok(())
    }
    /// Acquisition prerequisites are rules of the write transaction, not an
    /// endorsement from a build audit or from the final character snapshot.
    pub(crate) fn require_wu_jen_native_acquisitions(
        &self,
        draft: &CharacterDraft,
    ) -> EngineResult<()> {
        use pcgen_core::build::Acquisition;
        let Some(history) = &draft.build_history else {
            return Ok(());
        };
        for (index, event) in history.events.iter().enumerate() {
            if !matches!(
                event.action,
                Acquisition::WuJenBonusMetamagic { .. }
                    | Acquisition::WuJenInitialTaboo { .. }
                    | Acquisition::WuJenElementalMastery { .. }
                    | Acquisition::WuJenSpellSecret { .. }
                    | Acquisition::WuJenExtraSpellSecret { .. }
                    | Acquisition::WuJenBookAcquisition { .. }
                    | Acquisition::WuJenCopiedSpell { .. }
                    | Acquisition::WuJenReconstructedSpell { .. }
            ) {
                continue;
            }
            if history.recorded_through < event.level {
                return Err(EngineError::missing_evidence(
                    "Native Wu Jen acquisition extends beyond declared recorded history",
                ));
            }
            if let Acquisition::WuJenReconstructedSpell {
                operation,
                spell,
                source_book,
            } = &event.action
            {
                self.require_wu_jen_reconstruction_event(
                    draft,
                    operation,
                    spell,
                    source_book.as_deref(),
                    event.level,
                )?;
                continue;
            }
            if let Acquisition::WuJenCopiedSpell {
                writing,
                inscription,
                spell,
            } = &event.action
            {
                self.require_wu_jen_copy_event(draft, writing, *inscription, spell, event.level)?;
                continue;
            }
            let required = match &event.action {
                Acquisition::WuJenBonusMetamagic { .. } | Acquisition::WuJenInitialTaboo { .. } => {
                    1
                }
                Acquisition::WuJenElementalMastery { .. } => 6,
                Acquisition::WuJenSpellSecret { class_level, .. }
                | Acquisition::WuJenBookAcquisition { class_level, .. } => *class_level,
                Acquisition::WuJenExtraSpellSecret { slot, record } => {
                    if *slot == 0 || record.acquired_at != event.level {
                        return Err(EngineError::rule_failure(
                            "Extra-secret acquisition level/ordinal is invalid",
                        ));
                    }
                    let sources = self.extra_spell_secret_history_sources(draft)?;
                    let source = *sources.get((*slot - 1) as usize).ok_or_else(|| {
                        EngineError::missing_evidence(
                            "The bound Extra Spell Secret feat source is no longer acquired",
                        )
                    })?;
                    if source >= index || history.events[source].level != event.level {
                        return Err(EngineError::rule_failure("Extra secret must retain its actual supporting feat acquisition and order"));
                    }
                    0
                }
                _ => continue,
            };
            if required > 0
                && !draft.advancement.iter().any(|frame| {
                    frame.character_level == event.level
                        && frame.lanes.iter().any(|lane| {
                            lane.class_id.eq_ignore_ascii_case("Wu Jen")
                                && lane.class_level == required
                        })
                })
            {
                return Err(EngineError::rule_failure(format!("Wu Jen acquisition requires the actual class-level-{required} advancement frame")));
            }
            let mut before = draft.build_at(event.level, index)?;
            let wu_level = before.level_in_class("Wu Jen");
            before
                .wu_jen_spell_secrets
                .retain(|level, _| *level <= wu_level);
            before.wu_jen_taboos.retain(|level, _| *level <= wu_level);
            before
                .extra_wu_jen_spell_secrets
                .retain(|_, record| record.acquired_at <= event.level);
            before
                .wu_jen_book_acquisitions
                .retain(|level, _| *level <= wu_level);
            let result = match &event.action {
                Acquisition::WuJenBonusMetamagic { feat } => {
                    self.select_wu_jen_bonus_metamagic(&before, feat)
                }
                Acquisition::WuJenInitialTaboo { taboo } => {
                    self.select_wu_jen_initial_taboo(&before, taboo)
                }
                Acquisition::WuJenElementalMastery { element } => {
                    self.select_wu_jen_elemental_mastery(&before, *element)
                }
                Acquisition::WuJenSpellSecret {
                    class_level,
                    secret,
                    taboo,
                } => self.select_wu_jen_spell_secret(
                    &before,
                    *class_level,
                    &secret.spell,
                    secret.modification,
                    taboo,
                ),
                Acquisition::WuJenExtraSpellSecret { slot, record } => self
                    .select_extra_wu_jen_spell_secret(
                        &before,
                        *slot,
                        &record.secret.spell,
                        record.secret.modification,
                        &record.taboo,
                    ),
                Acquisition::WuJenBookAcquisition {
                    class_level,
                    record,
                    spells,
                } => {
                    let names = spells
                        .iter()
                        .filter(|spell| *class_level != 1 || spell.level == 1)
                        .map(|spell| spell.name.clone())
                        .collect::<Vec<_>>();
                    let selected = self.acquire_wu_jen_level_spells_at(
                        &before,
                        *class_level,
                        &record.book,
                        &names,
                    )?;
                    let expected = selected
                        .wu_jen_book_acquisitions
                        .get(class_level)
                        .ok_or_else(|| {
                            EngineError::rule_failure(
                                "Validated historical book record disappeared",
                            )
                        })?;
                    let additions = &selected.spells[before.spells.len()..];
                    if expected != record || additions != spells.as_slice() {
                        return Err(EngineError::rule_failure("Historical free-book payload does not match native spell quota, levels, cantrips or acquisition Intelligence"));
                    }
                    Ok(selected)
                }
                _ => continue,
            };
            result.map_err(|error| {
                annotate_wu_jen_error(
                    &format!(
                        "Wu Jen acquisition at character level {}, event {}",
                        event.level,
                        index + 1
                    ),
                    error,
                )
            })?;
        }
        Ok(())
    }
}
