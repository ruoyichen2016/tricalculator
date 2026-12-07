use crate::{CharacterDraft, Engine, EngineError, EngineResult};
use pcgen_core::magic::*;

#[derive(Debug, Clone, Copy)]
pub(crate) struct GuardianSpiritSaveRoll<'a> {
    pub(crate) kind: GuardianSpiritSaveKind,
    pub(crate) casting: &'a str,
    pub(crate) round: u32,
    pub(crate) original: u32,
}

pub(super) fn annotate_wu_jen_error(prefix: &str, error: EngineError) -> EngineError {
    let message = format!("{prefix}: {}", error.message());
    match error {
        EngineError::InvalidInput(_) => EngineError::invalid_input(message),
        EngineError::MissingEvidence(_) => EngineError::missing_evidence(message),
        EngineError::NeedsRuling(_) => EngineError::needs_ruling(message),
        EngineError::NotImplemented(_) => EngineError::not_implemented(message),
        EngineError::RuleData(_) => EngineError::rule_data(message),
        EngineError::Formula(_) => EngineError::formula(message),
        EngineError::ArithmeticOverflow(_) => EngineError::overflow(message),
        EngineError::RuleFailure(_) => EngineError::rule_failure(message),
    }
}

impl Engine {
    pub fn select_creation_bonus_language(
        &self,
        draft: &CharacterDraft,
        slot: u32,
        language: &str,
        racially_allowed: bool,
        eligibility_source: &str,
    ) -> EngineResult<CharacterDraft> {
        if draft.build_history.is_some() || draft.total_level() != 1 {
            return Err(EngineError::rule_failure("Select starting bonus languages at character level 1; later/history acquisitions are separate"));
        }
        if eligibility_source.trim().is_empty() || eligibility_source.len() > 1000 {
            return Err(EngineError::invalid_input(
                "Record the racial bonus-language eligibility source or Wu Jen substitution",
            ));
        }
        let snapshot = self.evaluate(draft);
        if !snapshot.is_available() {
            return Err(EngineError::rule_failure(snapshot.diagnostics.join("; ")));
        }
        let capacity = if let Some(record) = draft.creation_bonus_languages.values().next() {
            record.capacity
        } else {
            (snapshot
                .stats
                .get("INT")
                .copied()
                .ok_or_else(|| EngineError::rule_data("Starting Intelligence unavailable"))?
                - 10)
                .div_euclid(2)
                .max(0) as u32
        };
        if slot == 0 || slot > capacity || draft.creation_bonus_languages.contains_key(&slot) {
            return Err(EngineError::invalid_input(
                "Select an unfilled starting Intelligence bonus-language slot",
            ));
        }
        let entity = self
            .pack()
            .entities
            .iter()
            .find(|entity| {
                ["lang", "language"]
                    .iter()
                    .any(|kind| entity.id.entity_type.eq_ignore_ascii_case(kind))
                    && (entity.name.eq_ignore_ascii_case(language)
                        || entity.id.key.eq_ignore_ascii_case(language))
            })
            .ok_or_else(|| EngineError::invalid_input("Choose a cataloged language"))?;
        if snapshot.languages.iter().any(|known| {
            known.eq_ignore_ascii_case(&entity.name) || known.eq_ignore_ascii_case(&entity.id.key)
        }) {
            return Err(EngineError::rule_failure("This language is already known"));
        }
        if entity.name.eq_ignore_ascii_case("Druidic")
            || entity
                .type_tags
                .iter()
                .any(|tag| tag.eq_ignore_ascii_case("Secret"))
        {
            return Err(EngineError::rule_failure("Secret languages cannot be selected through ordinary starting bonus-language slots"));
        }
        let name = entity.name.to_ascii_lowercase();
        let class_option = draft.level_in_class("Wizard") > 0 && name == "draconic"
            || draft.level_in_class("Druid") > 0 && name == "sylvan"
            || draft.level_in_class("Cleric") > 0
                && ["abyssal", "celestial", "infernal"].contains(&name.as_str());
        let race = draft.race_id.trim().to_ascii_lowercase().replace('_', " ");
        let racial_option = match race.as_str() {
            "human" | "half-elf" | "half elf" => Some(true),
            "dwarf" => Some(
                ["giant", "gnome", "goblin", "orc", "terran", "undercommon"]
                    .contains(&name.as_str()),
            ),
            "elf" => Some(
                ["draconic", "gnoll", "gnome", "goblin", "orc", "sylvan"].contains(&name.as_str()),
            ),
            "gnome" => Some(
                ["draconic", "dwarven", "elven", "giant", "goblin", "orc"].contains(&name.as_str()),
            ),
            "half-orc" | "half orc" => {
                Some(["draconic", "giant", "gnoll", "goblin", "abyssal"].contains(&name.as_str()))
            }
            "halfling" => {
                Some(["dwarven", "elven", "gnome", "goblin", "orc"].contains(&name.as_str()))
            }
            _ => None,
        };
        let substitution = !(class_option || racial_option.unwrap_or(racially_allowed));
        if substitution
            && (draft.level_in_class("Wu Jen") == 0
                || !["Draconic", "Giant"]
                    .iter()
                    .any(|name| entity.name.eq_ignore_ascii_case(name))
                || draft
                    .creation_bonus_languages
                    .values()
                    .any(|record| record.wu_jen_substitution))
        {
            return Err(EngineError::rule_failure("Wu Jen can substitute Draconic or Giant for only one starting racial bonus-language choice"));
        }
        let mut updated = draft.clone();
        updated.creation_bonus_languages.insert(
            slot,
            CreationBonusLanguage {
                language: entity.name.clone(),
                capacity,
                wu_jen_substitution: substitution,
                eligibility_source: eligibility_source.into(),
            },
        );
        updated.class_play.revision = updated
            .class_play
            .revision
            .checked_add(1)
            .ok_or_else(|| EngineError::overflow("Revision overflow"))?;
        Ok(updated)
    }
    pub fn record_wu_jen_book_access(
        &self,
        draft: &CharacterDraft,
        book: &str,
        available: bool,
        source: &str,
    ) -> EngineResult<crate::class_play::PlayResult> {
        if draft.level_in_class("Wu Jen") == 0 || source.trim().is_empty() || source.len() > 1000 {
            return Err(EngineError::invalid_input(
                "Identify the Wu Jen spellbook availability event and source",
            ));
        }
        let book = book.trim();
        if book.is_empty()
            || !draft.spells.iter().any(|spell| {
                spell
                    .class_id
                    .as_deref()
                    .is_some_and(|class| class.eq_ignore_ascii_case("Wu Jen"))
                    && spell
                        .book
                        .as_deref()
                        .is_some_and(|label| label.trim().eq_ignore_ascii_case(book))
            }) && !draft
                .class_play
                .arcane
                .wu_jen_book_access
                .get(&book.to_ascii_lowercase())
                .is_some_and(|record| record.capacity.is_some())
        {
            return Err(EngineError::missing_evidence(
                "Choose a recorded Wu Jen spellbook or a source-identified empty physical book",
            ));
        }
        let mut state = draft.class_play.clone();
        let capacity = state
            .arcane
            .wu_jen_book_access
            .get(&book.to_ascii_lowercase())
            .and_then(|record| record.capacity.clone());
        state.arcane.wu_jen_book_access.insert(
            book.to_ascii_lowercase(),
            WuJenBookAccess {
                available,
                source: source.into(),
                seconds: state.scene.encounter.seconds,
                capacity,
            },
        );
        crate::primitives::sla::finish_checked(state,true,vec![format!("Wu Jen book {book} available for preparation: {available}. Existing prepared spells and recorded knowledge are retained. Source: {source}")])
    }
    pub fn wu_jen_book_space(
        &self,
        draft: &CharacterDraft,
        book: &str,
    ) -> EngineResult<(u32, u32)> {
        let book = book.trim();
        if book.is_empty() || book.len() > 200 {
            return Err(EngineError::invalid_input(
                "Identify a physical spellbook in at most 200 bytes",
            ));
        }
        let mut entries = std::collections::BTreeMap::new();
        for spell in draft.spells.iter().filter(|spell| {
            spell
                .class_id
                .as_deref()
                .is_some_and(|class| class.eq_ignore_ascii_case("Wu Jen"))
                && spell
                    .book
                    .as_deref()
                    .is_some_and(|label| label.trim().eq_ignore_ascii_case(book))
        }) {
            if let Some(old) = entries.insert(spell.name.trim().to_ascii_lowercase(), spell.level) {
                if old != spell.level {
                    return Err(EngineError::rule_failure("Reconcile conflicting levels on duplicate entries in the same physical book"));
                }
            }
        }
        let mut used = entries
            .values()
            .try_fold(0u32, |pages, level| pages.checked_add((*level).max(1)))
            .ok_or_else(|| EngineError::overflow("Spellbook page total overflow"))?;
        for copy in draft
            .class_play
            .arcane
            .wu_jen_writings
            .values()
            .flat_map(|writing| writing.inscriptions.iter())
            .filter(|copy| copy.book.trim().eq_ignore_ascii_case(book))
        {
            let occupied = if copy.completed.is_some() {
                0
            } else if let Some((_, _, _, spoiled)) = &copy.abandoned {
                *spoiled
            } else {
                copy.pages
            };
            used = used.checked_add(occupied).ok_or_else(|| {
                EngineError::overflow("Reserved/spoiled spellbook page total overflow")
            })?;
        }
        for work in draft
            .class_play
            .arcane
            .wu_jen_book_reconstructions
            .values()
            .filter(|work| {
                work.spell
                    .book
                    .as_deref()
                    .is_some_and(|label| label.trim().eq_ignore_ascii_case(book))
            })
        {
            let occupied = if work.completed.is_some() {
                0
            } else if let Some((_, _, _, spoiled)) = &work.abandoned {
                *spoiled
            } else {
                work.pages
            };
            used = used
                .checked_add(occupied)
                .ok_or_else(|| EngineError::overflow("Reconstruction book-page total overflow"))?;
        }
        let capacity = if let Some(capacity) = draft
            .class_play
            .arcane
            .wu_jen_book_access
            .get(&book.to_ascii_lowercase())
            .and_then(|record| record.capacity.as_ref())
        {
            if capacity.pages == 0 || capacity.pages > 100000 || capacity.source.trim().is_empty() {
                return Err(EngineError::missing_evidence(
                    "Spellbook capacity lacks valid physical-source evidence",
                ));
            }
            capacity.pages
        } else {
            100
        };
        Ok((used, capacity))
    }
    pub fn record_wu_jen_book_capacity(
        &self,
        draft: &CharacterDraft,
        book: &str,
        pages: u32,
        source: &str,
        actual_book: bool,
    ) -> EngineResult<crate::class_play::PlayResult> {
        if draft.level_in_class("Wu Jen") == 0
            || !actual_book
            || pages == 0
            || pages > 100000
            || source.trim().is_empty()
            || source.len() > 4000
        {
            return Err(EngineError::invalid_input(
                "Record an actual physical spellbook capacity and its bounded source",
            ));
        }
        let (used, _) = self.wu_jen_book_space(draft, book)?;
        if pages < used {
            return Err(EngineError::rule_failure(
                "The recorded book capacity is smaller than its existing written spells",
            ));
        }
        let mut state = draft.class_play.clone();
        let now = state.scene.encounter.seconds;
        let record = state
            .arcane
            .wu_jen_book_access
            .entry(book.trim().to_ascii_lowercase())
            .or_insert(WuJenBookAccess {
                available: false,
                source: "Capacity recorded; current preparation access not established".into(),
                seconds: now,
                capacity: None,
            });
        record.capacity = Some(SpellbookCapacity {
            pages,
            source: source.trim().into(),
        });
        crate::primitives::sla::finish_checked(state,true,vec![format!("Spellbook {}: {used}/{pages} pages. Capacity evidence recorded without changing current access, learning spells or granting preparations. Source: {source}",book.trim())])
    }
    pub fn acquire_wu_jen_level_spells(
        &self,
        draft: &CharacterDraft,
        book: &str,
        selected: &[String],
    ) -> EngineResult<CharacterDraft> {
        self.acquire_wu_jen_level_spells_at(draft, draft.level_in_class("Wu Jen"), book, selected)
    }
    fn acquire_wu_jen_level_spells_historical(
        &self,
        draft: &CharacterDraft,
        history: &pcgen_core::build::BuildHistory,
        level: u32,
        book: &str,
        selected: &[String],
    ) -> EngineResult<CharacterDraft> {
        let acquired = draft
            .advancement
            .iter()
            .find(|frame| {
                frame.lanes.iter().any(|lane| {
                    lane.class_id.eq_ignore_ascii_case("Wu Jen") && lane.class_level == level
                })
            })
            .map(|frame| frame.character_level)
            .ok_or_else(|| {
                EngineError::missing_evidence("Wu Jen book acquisition frame unavailable")
            })?;
        if history.recorded_through < acquired {
            return Err(EngineError::missing_evidence(
                "Record history through the Wu Jen book acquisition frame first",
            ));
        }
        let index = history
            .events
            .partition_point(|event| event.level <= acquired);
        let mut historical = draft.build_at(acquired, index)?;
        historical
            .wu_jen_book_acquisitions
            .retain(|class_level, _| *class_level < level);
        historical
            .wu_jen_spell_secrets
            .retain(|class_level, _| *class_level <= level);
        historical
            .wu_jen_taboos
            .retain(|class_level, _| *class_level <= level);
        historical
            .extra_wu_jen_spell_secrets
            .retain(|_, record| record.acquired_at <= acquired);
        let selected = self.acquire_wu_jen_level_spells_at(&historical, level, book, selected)?;
        let record = selected
            .wu_jen_book_acquisitions
            .get(&level)
            .ok_or_else(|| EngineError::rule_failure("Validated book acquisition disappeared"))?
            .clone();
        let spells = selected
            .spells
            .iter()
            .skip(historical.spells.len())
            .cloned()
            .collect();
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
                    action: pcgen_core::build::Acquisition::WuJenBookAcquisition {
                        class_level: level,
                        record,
                        spells,
                    },
                },
            );
        updated.refresh_build_projection()?;
        self.require_wu_jen_native_acquisitions(&updated)?;
        updated.class_play.revision = updated
            .class_play
            .revision
            .checked_add(1)
            .ok_or_else(|| EngineError::overflow("Revision overflow"))?;
        Ok(updated)
    }
    fn collect_wu_jen_level_spell_additions(
        &self,
        draft: &CharacterDraft,
        snapshot: &crate::CharacterSnapshot,
        level: u32,
        maximum: usize,
        selected: &[String],
    ) -> EngineResult<(Vec<(String, u32)>, i32)> {
        let intelligence = snapshot
            .stats
            .get("INT")
            .copied()
            .ok_or_else(|| EngineError::rule_data("Intelligence unavailable"))?;
        let modifier = (intelligence - 10).div_euclid(2);
        let count = if level == 1 {
            3 + modifier.max(0) as usize
        } else {
            2
        };
        if selected.len() != count {
            return Err(EngineError::invalid_input(format!(
                "This Wu Jen book acquisition requires exactly {count} selected spells"
            )));
        }
        let catalog = self.spell_catalog_checked(draft, "Wu Jen")?;
        let own = |entry: &pcgen_core::DraftSpell| {
            entry
                .class_id
                .as_deref()
                .is_some_and(|class| class.eq_ignore_ascii_case("Wu Jen"))
        };
        if level == 1 && draft.spells.iter().any(own) {
            return Err(EngineError::rule_failure("Existing Wu Jen book entries require reconciliation before initial-book acquisition"));
        }
        let mut names = std::collections::BTreeSet::new();
        let mut additions = vec![];
        if level == 1 {
            for spell in catalog
                .iter()
                .filter(|spell| spell.level == 0 && !spell.prohibited)
            {
                names.insert(spell.spell.clone());
                additions.push((spell.spell.clone(), 0));
            }
        }
        for name in selected {
            let spell = catalog
                .iter()
                .find(|spell| spell.spell.eq_ignore_ascii_case(name) && !spell.prohibited)
                .ok_or_else(|| {
                    EngineError::invalid_input("Choose a spell on the accessible Wu Jen list")
                })?;
            if level == 1 && spell.level != 1 {
                return Err(EngineError::invalid_input(
                    "Initial selected Wu Jen book spells must be first level",
                ));
            }
            if spell.level as usize > maximum {
                return Err(EngineError::rule_failure("Free Wu Jen level spells use the new actual Wu Jen class level, not later prestige casting advancement"));
            }
            if intelligence < 10 + spell.level as i32
                || snapshot
                    .spell_slots
                    .get(&format!("Wu Jen|{}", spell.level))
                    .copied()
                    .unwrap_or(0)
                    == 0
            {
                return Err(EngineError::rule_failure("Learning requires sufficient Intelligence and an acquired castable spell level"));
            }
            if !names.insert(spell.spell.clone())
                || draft
                    .spells
                    .iter()
                    .any(|entry| own(entry) && entry.name.eq_ignore_ascii_case(&spell.spell))
            {
                return Err(EngineError::rule_failure(
                    "Free level-up book acquisitions must add distinct new spells",
                ));
            }
            additions.push((spell.spell.clone(), spell.level));
        }
        Ok((additions, modifier))
    }
    pub fn acquire_wu_jen_level_spells_at(
        &self,
        draft: &CharacterDraft,
        level: u32,
        book: &str,
        selected: &[String],
    ) -> EngineResult<CharacterDraft> {
        if level == 0
            || level > draft.level_in_class("Wu Jen")
            || draft.wu_jen_book_acquisitions.contains_key(&level)
        {
            return Err(EngineError::invalid_input(
                "Select an acquired unfilled Wu Jen free-book acquisition level",
            ));
        }
        if let Some(history) = &draft.build_history {
            return self
                .acquire_wu_jen_level_spells_historical(draft, history, level, book, selected);
        }
        if level != draft.level_in_class("Wu Jen") {
            return Err(EngineError::missing_evidence(
                "Earlier free-book acquisitions require recorded history",
            ));
        }
        let acquired = draft
            .advancement
            .iter()
            .find(|frame| {
                frame.lanes.iter().any(|lane| {
                    lane.class_id.eq_ignore_ascii_case("Wu Jen") && lane.class_level == level
                })
            })
            .ok_or_else(|| EngineError::missing_evidence("Wu Jen acquisition frame unavailable"))?;
        if acquired.character_level != draft.total_level() {
            return Err(EngineError::rule_failure("Free Wu Jen level spells must be selected at their actual class-level acquisition; later changes require historical backfill"));
        }
        let definition = self
            .pack()
            .classes
            .values()
            .find(|class| class.id.eq_ignore_ascii_case("Wu Jen"))
            .ok_or_else(|| EngineError::rule_data("Wu Jen class definition unavailable"))?;
        let maximum = definition
            .spell_slots
            .get(&level)
            .and_then(|slots| slots.len().checked_sub(1))
            .ok_or_else(|| EngineError::rule_data("Wu Jen class-level spell access unavailable"))?;
        if book.trim().is_empty() || book.len() > 200 {
            return Err(EngineError::invalid_input(
                "Identify the receiving Wu Jen spellbook in at most 200 bytes",
            ));
        }
        if level > 1 && !draft.wu_jen_book_acquisitions.contains_key(&1) {
            return Err(EngineError::rule_failure("Record the initial Wu Jen book before adding level-up spells; legacy backfill needs a historical transaction"));
        }
        let snapshot = self.evaluate(draft);
        if !snapshot.is_available() {
            return Err(EngineError::rule_failure(snapshot.diagnostics.join("; ")));
        }
        let (additions, modifier) =
            self.collect_wu_jen_level_spell_additions(draft, &snapshot, level, maximum, selected)?;
        let (used, capacity) = self.wu_jen_book_space(draft, book)?;
        let added = additions
            .iter()
            .try_fold(0u32, |pages, (_, level)| pages.checked_add((*level).max(1)))
            .ok_or_else(|| EngineError::overflow("New spellbook page total overflow"))?;
        if used.checked_add(added).is_none_or(|pages| pages > capacity) {
            return Err(EngineError::rule_failure(format!("Receiving book has {used}/{capacity} pages; the new spells require {added} more pages")));
        }
        let mut updated = draft.clone();
        let recorded = additions.iter().map(|(name, _)| name.clone()).collect();
        for (name, spell_level) in additions {
            updated.spells.push(pcgen_core::DraftSpell {
                name,
                level: spell_level,
                class_id: Some("Wu Jen".into()),
                times_memorized: 0,
                book: Some(book.trim().into()),
            });
        }
        updated.wu_jen_book_acquisitions.insert(
            level,
            WuJenBookAcquisition {
                book: book.trim().into(),
                spells: recorded,
                character_level: draft.total_level(),
                intelligence_modifier: modifier,
            },
        );
        let seconds = updated.class_play.scene.encounter.seconds;
        let capacity = updated
            .class_play
            .arcane
            .wu_jen_book_access
            .get(&book.trim().to_ascii_lowercase())
            .and_then(|record| record.capacity.clone());
        updated.class_play.arcane.wu_jen_book_access.insert(
            book.trim().to_ascii_lowercase(),
            WuJenBookAccess {
                available: true,
                source: format!("Receiving book for Wu Jen class-level {level} acquisition"),
                seconds,
                capacity,
            },
        );
        updated.class_play.revision = updated
            .class_play
            .revision
            .checked_add(1)
            .ok_or_else(|| EngineError::overflow("Revision overflow"))?;
        Ok(updated)
    }
}
