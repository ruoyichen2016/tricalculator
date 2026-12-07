//! Full-level native class features, independent of any example build.
use crate::{CharacterDraft, Engine, EngineError, EngineResult};
use pcgen_core::magic::*;
use pcgen_core::CompiledRulePack;
pub(crate) use pcgen_engine_core::play_queries::class_features::{
    learned_spells, resolve_feature_values, resolve_feature_values_checked, sudden_pool,
    sudden_slots_checked, validate_replacements,
};
use pcgen_engine_core::play_queries::class_features::{same_feat, selected_level};
pub use pcgen_engine_core::play_queries::class_features::{
    ResolvedClassFeature, SuddenReplacement,
};
use serde::Serialize;

#[derive(Debug, Clone, Copy)]
pub(crate) struct GuardianSpiritSaveRoll<'a> {
    pub(crate) kind: GuardianSpiritSaveKind,
    pub(crate) casting: &'a str,
    pub(crate) round: u32,
    pub(crate) original: u32,
}

fn annotate_wu_jen_error(prefix: &str, error: EngineError) -> EngineError {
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
    pub fn extra_spell_secret_count(&self, draft: &CharacterDraft) -> usize {
        draft
            .abilities
            .iter()
            .filter(|(_, name)| {
                self.pack().entities.iter().any(|feat| {
                    feat.name.eq_ignore_ascii_case("Extra Spell Secret")
                        && (same_feat(name, &feat.name) || same_feat(name, &feat.id.key))
                })
            })
            .count()
    }
    fn extra_spell_secret_history_sources(
        &self,
        draft: &CharacterDraft,
    ) -> EngineResult<Vec<usize>> {
        use pcgen_core::build::Acquisition;
        let history = draft.build_history.as_ref().ok_or_else(|| {
            EngineError::missing_evidence("Extra Spell Secret acquisition history is missing")
        })?;
        let definition = self
            .pack()
            .entities
            .iter()
            .find(|feat| feat.name.eq_ignore_ascii_case("Extra Spell Secret"))
            .ok_or_else(|| {
                EngineError::rule_data("Extra Spell Secret feat definition unavailable")
            })?;
        let matches =
            |name: &str| same_feat(name, &definition.name) || same_feat(name, &definition.id.key);
        let mut active = Vec::new();
        for (index, event) in history.events.iter().enumerate() {
            match &event.action {
                Acquisition::Feat { name } if matches(name) => active.push(index),
                Acquisition::RetrainFeat { old, new } => {
                    if matches(old) {
                        if active.is_empty() {
                            return Err(EngineError::rule_failure(
                                "Extra Spell Secret retraining has no prior feat acquisition",
                            ));
                        }
                        active.remove(0);
                    }
                    if matches(new) {
                        active.push(index);
                    }
                }
                _ => {}
            }
        }
        Ok(active)
    }
    fn select_extra_wu_jen_spell_secret_historical(
        &self,
        draft: &CharacterDraft,
        history: &pcgen_core::build::BuildHistory,
        slot: u32,
        spell: &str,
        modification: SpellRule,
        taboo: &str,
    ) -> EngineResult<CharacterDraft> {
        let sources = self.extra_spell_secret_history_sources(draft)?;
        let feat_index = *sources.get((slot - 1) as usize).ok_or_else(|| {
            EngineError::missing_evidence(
                "This extra-secret feat instance lacks a recorded acquisition source",
            )
        })?;
        let acquired = history.events[feat_index].level;
        if history.recorded_through < acquired {
            return Err(EngineError::missing_evidence(
                "Record history through the supporting Extra Spell Secret feat first",
            ));
        }
        let index = history
            .events
            .partition_point(|event| event.level <= acquired);
        let mut historical = draft.build_at(acquired, index)?;
        let wu_level = historical.level_in_class("Wu Jen");
        historical
            .wu_jen_spell_secrets
            .retain(|level, _| *level <= wu_level);
        historical
            .wu_jen_taboos
            .retain(|level, _| *level <= wu_level);
        historical
            .extra_wu_jen_spell_secrets
            .retain(|_, record| record.acquired_at <= acquired);
        historical
            .wu_jen_book_acquisitions
            .retain(|level, _| *level <= wu_level);
        let selected =
            self.select_extra_wu_jen_spell_secret(&historical, slot, spell, modification, taboo)?;
        let record = selected
            .extra_wu_jen_spell_secrets
            .get(&slot)
            .ok_or_else(|| EngineError::rule_failure("Validated extra secret disappeared"))?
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
                    action: pcgen_core::build::Acquisition::WuJenExtraSpellSecret { slot, record },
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
    pub fn select_extra_wu_jen_spell_secret(
        &self,
        draft: &CharacterDraft,
        slot: u32,
        spell: &str,
        modification: SpellRule,
        taboo: &str,
    ) -> EngineResult<CharacterDraft> {
        if draft.level_in_class("Wu Jen") < 3 {
            return Err(EngineError::rule_failure(
                "Extra Spell Secret requires the Spell Secret class ability",
            ));
        }
        if slot == 0
            || slot as usize > self.extra_spell_secret_count(draft)
            || draft.extra_wu_jen_spell_secrets.contains_key(&slot)
        {
            return Err(EngineError::invalid_input("Select an unfilled ordinal belonging to an actually selected Extra Spell Secret feat"));
        }
        if let Some(history) = &draft.build_history {
            return self.select_extra_wu_jen_spell_secret_historical(
                draft,
                history,
                slot,
                spell,
                modification,
                taboo,
            );
        }
        if !matches!(
            modification,
            SpellRule::Enlarge | SpellRule::Extend | SpellRule::Still | SpellRule::Silent
        ) {
            return Err(EngineError::invalid_input(
                "Extra Spell Secret permits Enlarge, Extend, Still or Silent",
            ));
        }
        let snapshot = self.evaluate(draft);
        if !snapshot.is_available() {
            return Err(EngineError::rule_failure(snapshot.diagnostics.join("; ")));
        }
        let mut diagnostics = vec![];
        let levels = crate::magic::casting_levels(self.pack(), draft, &mut diagnostics);
        if !diagnostics.is_empty() {
            return Err(EngineError::rule_failure(diagnostics.join("; ")));
        }
        let can_cast_second = self.pack().classes.values().any(|class| {
            if !matches!(
                class.spell_power,
                pcgen_core::SpellPowerType::Arcane | pcgen_core::SpellPowerType::Divine
            ) {
                return false;
            }
            let Some(progression) = levels.get(&class.id) else {
                return false;
            };
            let Some(ability) = class.spellcasting_ability.as_ref() else {
                return false;
            };
            snapshot.stats.get(ability).copied().unwrap_or(0) >= 12
                && class
                    .spell_slots
                    .get(progression)
                    .is_some_and(|slots| slots.len() >= 3)
                && snapshot
                    .spell_slots
                    .get(&format!("{}|2", class.id))
                    .copied()
                    .unwrap_or(0)
                    > 0
        });
        if !can_cast_second {
            return Err(EngineError::rule_failure("Extra Spell Secret requires second-level spellcasting from an acquired arcane or divine track"));
        }
        let selected = self
            .spell_catalog_checked(draft, "Wu Jen")?
            .into_iter()
            .find(|entry| {
                entry.known && !entry.prohibited && entry.spell.eq_ignore_ascii_case(spell)
            })
            .ok_or_else(|| EngineError::rule_failure("Choose a known Wu Jen spell"))?;
        if self
            .wu_jen_secret_modifications(draft, "Wu Jen", &selected.spell)?
            .contains(&modification)
        {
            return Err(EngineError::rule_failure(
                "This spell already has that permanent modification",
            ));
        }
        let taboo = taboo.trim();
        if taboo.is_empty()
            || taboo.len() > 1000
            || draft
                .wu_jen_taboos
                .values()
                .any(|old| old.trim().eq_ignore_ascii_case(taboo))
            || draft
                .extra_wu_jen_spell_secrets
                .values()
                .any(|old| old.taboo.eq_ignore_ascii_case(taboo))
        {
            return Err(EngineError::invalid_input(
                "Choose an additional distinct taboo for this extra spell secret",
            ));
        }
        let mut updated = draft.clone();
        updated.extra_wu_jen_spell_secrets.insert(
            slot,
            ExtraWuJenSpellSecret {
                secret: WuJenSpellSecret {
                    spell: selected.spell,
                    modification,
                },
                taboo: taboo.into(),
                acquired_at: draft.total_level(),
            },
        );
        updated.class_play.revision = updated
            .class_play
            .revision
            .checked_add(1)
            .ok_or_else(|| EngineError::overflow("Revision overflow"))?;
        Ok(updated)
    }
    pub fn has_guardian_spirit(&self, draft: &CharacterDraft) -> bool {
        draft.level_in_class("Wu Jen") > 0
            && self.pack().entities.iter().any(|feat| {
                (feat.name.eq_ignore_ascii_case("Guardian Spirit")
                    || feat.id.key.eq_ignore_ascii_case("guardian_spirit"))
                    && crate::effects::ability_matches_draft(self.pack(), draft, feat)
            })
    }
    pub fn queue_guardian_spirit_spell_save(
        &self,
        draft: &CharacterDraft,
        casting: &str,
        reroll: u32,
        immediate_confirmed: bool,
    ) -> EngineResult<crate::class_play::PlayResult> {
        let cast = draft
            .class_play
            .scene
            .cast_effects
            .get(casting)
            .ok_or_else(|| {
                EngineError::missing_evidence(
                    "Register the incoming spell before selecting Guardian Spirit",
                )
            })?;
        if !immediate_confirmed || !(1..=20).contains(&reroll) {
            return Err(EngineError::invalid_input("Guardian Spirit requires its feat, one unspent daily save reroll, an unresolved save and immediate-use confirmation; resolve other pending save rerolls first"));
        }
        if !self.has_guardian_spirit(draft)
            || draft
                .class_play
                .scene
                .resources
                .daily
                .get("guardian_spirit_save")
                .copied()
                .unwrap_or(0)
                >= 1
            || draft.class_play.arcane.guardian_spirit_save.is_some()
            || draft.class_play.combat.tactics.next_lucky_save.is_some()
            || cast.ended
            || cast.round >= cast.rounds
            || cast
                .bound_target
                .as_deref()
                .is_some_and(|target| target != "self")
            || cast
                .defense
                .as_ref()
                .is_none_or(|defense| defense.save == SaveKind::None)
            || cast.resolved.contains_key(&format!("{}:self", cast.round))
        {
            return Err(EngineError::rule_failure("Guardian Spirit requires its feat, one unspent daily save reroll, an unresolved save and immediate-use confirmation; resolve other pending save rerolls first"));
        }
        let mut state = draft.class_play.clone();
        state.arcane.guardian_spirit_save = Some(GuardianSpiritSave {
            kind: GuardianSpiritSaveKind::Spell,
            casting: casting.into(),
            round: cast.round,
            seconds: state.scene.encounter.seconds,
            reroll,
        });
        crate::primitives::sla::finish_checked(state,true,vec![format!("Guardian Spirit replacement d20 {reroll} queued for self against {casting}, round {}. One daily save use is spent only when the actual save is made; the replacement is used even if worse. Immediate use after the original roll must be confirmed before consequences commit.",cast.round)])
    }
    pub fn clear_guardian_spirit_save(
        &self,
        draft: &CharacterDraft,
    ) -> EngineResult<crate::class_play::PlayResult> {
        let mut state = draft.class_play.clone();
        if state.arcane.guardian_spirit_save.take().is_none() {
            return Err(EngineError::rule_failure(
                "No pending Guardian Spirit save input to clear",
            ));
        }
        crate::primitives::sla::finish_checked(state,true,vec!["Pending Guardian Spirit save input cleared. No completed save was changed and no spent daily use was restored.".into()])
    }
    pub(crate) fn guardian_spirit_save_roll(
        &self,
        draft: &CharacterDraft,
        state: &mut pcgen_core::class_play::ClassPlay,
        req: GuardianSpiritSaveRoll<'_>,
        facts: &mut Vec<String>,
    ) -> EngineResult<u32> {
        let GuardianSpiritSaveRoll {
            kind,
            casting,
            round,
            original,
        } = req;
        if !state
            .arcane
            .guardian_spirit_save
            .as_ref()
            .is_some_and(|queued| {
                queued.kind == kind
                    && queued.casting == casting
                    && queued.round == round
                    && queued.seconds == state.scene.encounter.seconds
            })
        {
            return Ok(original);
        }
        let guardian_pool_key = pcgen_core::encounter_ledger::PoolKey::new(
            pcgen_core::mechanisms::ActorId::new("self"),
            pcgen_core::mechanisms::PoolId::new(
                crate::item_casting::ledger::GUARDIAN_SPIRIT_SAVE_POOL_ID,
            ),
        );
        if !self.has_guardian_spirit(draft)
            || draft
                .encounter_ledger
                .pools
                .get(&guardian_pool_key)
                .is_some_and(|pool| pool.remaining() == 0)
            || state
                .scene
                .resources
                .daily
                .get("guardian_spirit_save")
                .copied()
                .unwrap_or(0)
                >= 1
            || state.combat.tactics.next_lucky_save.is_some()
        {
            return Err(EngineError::rule_failure(
                "Guardian Spirit save eligibility changed or another save reroll is pending",
            ));
        }
        let queued =
            state.arcane.guardian_spirit_save.take().ok_or_else(|| {
                EngineError::missing_evidence("Guardian Spirit queue unavailable")
            })?;
        if !(1..=20).contains(&original) || !(1..=20).contains(&queued.reroll) {
            return Err(EngineError::invalid_input(
                "Guardian Spirit requires two valid save d20 rolls",
            ));
        }
        state
            .scene
            .resources
            .daily
            .insert("guardian_spirit_save".into(), 1);
        facts.push(format!("Guardian Spirit: original save d20 {original} replaced by {}, even if worse; one daily save reroll spent independently of Watchful Spirit initiative uses",queued.reroll));
        Ok(queued.reroll)
    }
    pub fn select_wu_jen_bonus_metamagic(
        &self,
        draft: &CharacterDraft,
        name: &str,
    ) -> EngineResult<CharacterDraft> {
        const POOL: &str = crate::bonus_feats::WU_JEN_BONUS_METAMAGIC_TRACK;
        let Some(&slot_level) =
            crate::bonus_feats::wu_jen_bonus_metamagic_levels(self.pack()).first()
        else {
            return Err(EngineError::rule_data(
                "Wu Jen bonus metamagic feat slot is absent from the active rules",
            ));
        };
        if draft.level_in_class("Wu Jen") < slot_level
            || draft.build_history.is_none() && draft.level_in_class("Wu Jen") != slot_level
        {
            return Err(EngineError::rule_failure(format!("Select the Wu Jen bonus metamagic feat at class level {slot_level} or through its actual historical acquisition frame")));
        }
        if draft
            .abilities
            .iter()
            .any(|(pool, _)| pool.eq_ignore_ascii_case(POOL))
        {
            return Err(EngineError::rule_failure(
                "The Wu Jen first-level bonus feat is already selected",
            ));
        }
        if let Some(history) = &draft.build_history {
            let acquired = draft
                .advancement
                .iter()
                .find(|frame| {
                    frame.lanes.iter().any(|lane| {
                        lane.class_id.eq_ignore_ascii_case("Wu Jen")
                            && lane.class_level == slot_level
                    })
                })
                .map(|frame| frame.character_level)
                .ok_or_else(|| {
                    EngineError::missing_evidence("Initial Wu Jen acquisition frame unavailable")
                })?;
            if history.recorded_through < acquired
                || history.events.iter().any(|event| {
                    matches!(
                        event.action,
                        pcgen_core::build::Acquisition::WuJenBonusMetamagic { .. }
                    )
                })
            {
                return Err(EngineError::rule_failure("Record history through the first Wu Jen frame and retain any existing bonus metamagic event"));
            }
            let index = history
                .events
                .partition_point(|event| event.level <= acquired);
            let historical = draft.build_at(acquired, index)?;
            let selected = self.select_wu_jen_bonus_metamagic(&historical, name)?;
            let feat = selected
                .abilities
                .iter()
                .find(|(pool, _)| pool.eq_ignore_ascii_case(POOL))
                .map(|(_, feat)| feat.clone())
                .ok_or_else(|| EngineError::rule_failure("Validated bonus feat disappeared"))?;
            let definition = self
                .pack()
                .entities
                .iter()
                .find(|entity| entity.name.eq_ignore_ascii_case(&feat))
                .ok_or_else(|| EngineError::rule_data("Validated feat definition disappeared"))?;
            let repeatable = self
                .pack()
                .abilities
                .get(&definition.id.key)
                .is_some_and(|ability| ability.multi == Some(true));
            if !repeatable && crate::effects::ability_matches_draft(self.pack(), draft, definition)
            {
                return Err(EngineError::rule_failure("This nonrepeatable feat was already acquired elsewhere; historical bonus selection cannot duplicate a later acquisition"));
            }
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
                        action: pcgen_core::build::Acquisition::WuJenBonusMetamagic { feat },
                    },
                );
            updated.refresh_build_projection()?;
            self.require_wu_jen_native_acquisitions(&updated)?;
            updated.class_play.revision = updated
                .class_play
                .revision
                .checked_add(1)
                .ok_or_else(|| EngineError::overflow("Revision overflow"))?;
            return Ok(updated);
        }
        let feat = self
            .pack()
            .entities
            .iter()
            .find(|feat| {
                feat.name.eq_ignore_ascii_case(name) || feat.id.key.eq_ignore_ascii_case(name)
            })
            .ok_or_else(|| EngineError::invalid_input("Unknown bonus metamagic feat"))?;
        if !feat
            .type_tags
            .iter()
            .any(|tag| tag.eq_ignore_ascii_case("Metamagic"))
        {
            return Err(EngineError::invalid_input(
                "Wu Jen's first-level bonus feat must be a metamagic feat",
            ));
        }
        let state = self.apply_effects(draft);
        if !state.diagnostics.is_empty() {
            return Err(EngineError::rule_failure(state.diagnostics.join("; ")));
        }
        let repeatable = self
            .pack()
            .abilities
            .get(&feat.id.key)
            .is_some_and(|ability| ability.multi == Some(true));
        if !repeatable && crate::effects::ability_matches_draft(self.pack(), draft, feat) {
            return Err(EngineError::rule_failure(
                "This nonrepeatable metamagic feat is already possessed",
            ));
        }
        if feat.requirements.iter().any(|requirement| {
            crate::effects::predicate_result(Some(requirement), draft, &state) != Some(true)
        }) {
            return Err(EngineError::rule_failure(
                "Wu Jen bonus metamagic prerequisites must be met at acquisition",
            ));
        }
        let mut updated = draft.clone();
        updated.abilities.push((POOL.into(), feat.name.clone()));
        updated
            .feat_acquired_at
            .entry(feat.name.clone())
            .or_insert(draft.total_level());
        updated.class_play.revision = updated
            .class_play
            .revision
            .checked_add(1)
            .ok_or_else(|| EngineError::overflow("Revision overflow"))?;
        Ok(updated)
    }
    pub fn wu_jen_mastery_save_delta(
        &self,
        draft: &CharacterDraft,
        target: &str,
        spell: &str,
        origin: &pcgen_core::class_play::EffectOrigin,
        save: SaveKind,
    ) -> EngineResult<i32> {
        if target != "self"
            || save == SaveKind::None
            || !matches!(origin, pcgen_core::class_play::EffectOrigin::Spell)
            || !self.wu_jen_mastery_matches(draft, spell)
        {
            return Ok(0);
        }
        // Spellgrace is already accounted for by the caller. Compare against
        // that same context so two competence class bonuses never add twice.
        let before = self.evaluate_class_spell_save_context(draft, true, false);
        let after = self.evaluate_class_spell_save_context(draft, true, true);
        if !before.is_available() || !after.is_available() {
            return Err(EngineError::rule_failure(
                "Elemental Mastery save context unavailable",
            ));
        }
        let key = match save {
            SaveKind::Fortitude => "Fortitude",
            SaveKind::Reflex => "Reflex",
            SaveKind::Will => "Will",
            SaveKind::None => return Ok(0),
        };
        after
            .saves
            .get(key)
            .copied()
            .ok_or_else(|| EngineError::rule_data("Elemental Mastery save unavailable"))?
            .checked_sub(
                before.saves.get(key).copied().ok_or_else(|| {
                    EngineError::rule_data("Baseline conditional save unavailable")
                })?,
            )
            .ok_or_else(|| EngineError::overflow("Elemental Mastery save delta overflow"))
    }
    pub fn select_wu_jen_elemental_mastery(
        &self,
        draft: &CharacterDraft,
        element: WuJenElement,
    ) -> EngineResult<CharacterDraft> {
        if draft.level_in_class("Wu Jen") < 6 {
            return Err(EngineError::rule_failure(
                "Elemental Mastery requires Wu Jen 6",
            ));
        }
        if draft.wu_jen_elemental_mastery.is_some() {
            return Err(EngineError::rule_failure(
                "Wu Jen Elemental Mastery is already selected",
            ));
        }
        let mut updated = draft.clone();
        if updated.build_history.is_some() {
            let acquired = updated
                .advancement
                .iter()
                .find(|frame| {
                    frame.lanes.iter().any(|lane| {
                        lane.class_id.eq_ignore_ascii_case("Wu Jen") && lane.class_level == 6
                    })
                })
                .map(|frame| frame.character_level)
                .ok_or_else(|| {
                    EngineError::missing_evidence(
                        "Elemental Mastery's Wu Jen level-6 acquisition frame is unavailable",
                    )
                })?;
            let history = updated
                .build_history
                .as_mut()
                .ok_or_else(|| EngineError::missing_evidence("Acquisition history disappeared"))?;
            if history.recorded_through < acquired
                || history.events.iter().any(|event| {
                    matches!(
                        event.action,
                        pcgen_core::build::Acquisition::WuJenElementalMastery { .. }
                    )
                })
            {
                return Err(EngineError::rule_failure("Record history through the acquisition frame and retain the existing permanent mastery event"));
            }
            let index = history
                .events
                .partition_point(|event| event.level <= acquired);
            history.events.insert(
                index,
                pcgen_core::build::BuildEvent {
                    level: acquired,
                    action: pcgen_core::build::Acquisition::WuJenElementalMastery { element },
                },
            );
            updated.refresh_build_projection()?;
            self.require_wu_jen_native_acquisitions(&updated)?;
        } else {
            updated.wu_jen_elemental_mastery = Some(element);
        }
        updated.class_play.revision = updated
            .class_play
            .revision
            .checked_add(1)
            .ok_or_else(|| EngineError::overflow("Revision overflow"))?;
        Ok(updated)
    }
    /// CAr pp.91–95, explicitly grouped spell-list entries.
    /// Energy descriptors cannot substitute for the book's elemental groups.
    pub(crate) fn wu_jen_mastery_matches(&self, draft: &CharacterDraft, spell: &str) -> bool {
        use WuJenElement::*;
        if draft.level_in_class("Wu Jen") < 6 {
            return false;
        }
        let Some(element) = draft.wu_jen_elemental_mastery else {
            return false;
        };
        let name = spell.to_ascii_lowercase();
        let group = match name.as_str() {
            "elemental burst" | "endure elements" | "resist energy" | "protection from energy" => {
                return true
            }
            "hail of stone"
            | "bear's endurance"
            | "bull's strength"
            | "earthbolt"
            | "terra cotta warrior" => Earth,
            "dancing lights" | "flare" | "fiery eyes" | "melt" | "smoke ladder"
            | "animate fire" | "cat's grace" | "fire shuriken" | "pyrotechnics" | "fire wings"
            | "fireball" => Fire,
            "iron scarf"
            | "magic weapon"
            | "entangling scarf"
            | "protection from arrows"
            | "rain of needles"
            | "keen edge"
            | "magic weapon, greater"
            | "greater magic weapon"
            | "magic weapon (greater)"
            | "magnetism" => Metal,
            "ray of frost" | "animate water" | "cobra's breath" | "obscuring mist"
            | "fog cloud" | "ice blast" | "ice knife" | "swim" | "gaseous form"
            | "steam breath" | "stinking cloud" | "water breathing" => Water,
            "animate wood" | "backbiter" | "warp wood" | "wood shape" | "plant growth"
            | "thornskin" => Wood,
            "elemental ward" | "scrying" | "scrying, greater" | "greater scrying"
            | "scrying (greater)" => return true,
            "dimension door" | "stoneskin" | "stone shape" | "terra cotta lion"
            | "wall of stone" | "flesh to stone" | "move earth" | "stone to flesh" | "statue"
            | "earthquake" => Earth,
            "fire shield"
            | "fire trap"
            | "wall of fire"
            | "fire breath"
            | "fire seeds"
            | "delayed blast fireball"
            | "incendiary cloud"
            | "internal fire" => Fire,
            "dancing blade"
            | "poison needles"
            | "rusting grasp"
            | "metal skin"
            | "spirit needle"
            | "wall of iron"
            | "decapitating scarf"
            | "repel metal or stone" => Metal,
            "ice storm" | "solid fog" | "wall of ice" | "water to poison" | "cone of cold"
            | "control water" | "cloud chariot" | "horrid wilting" => Water,
            "antiplant shell"
            | "command plants"
            | "wood rot"
            | "ironwood"
            | "repel wood"
            | "transmute metal to wood"
            | "control plants" => Wood,
            _ => return false,
        };
        group == element
    }
    pub fn select_wu_jen_initial_taboo(
        &self,
        draft: &CharacterDraft,
        taboo: &str,
    ) -> EngineResult<CharacterDraft> {
        if draft.level_in_class("Wu Jen") == 0
            || draft.build_history.is_none() && draft.level_in_class("Wu Jen") != 1
        {
            return Err(EngineError::rule_failure("Select the initial taboo at Wu Jen level 1 or through its actual historical acquisition frame"));
        }
        if draft.wu_jen_taboos.contains_key(&1) {
            return Err(EngineError::rule_failure(
                "The initial Wu Jen taboo is already selected",
            ));
        }
        let taboo = taboo.trim();
        if taboo.is_empty() || taboo.len() > 1000 {
            return Err(EngineError::invalid_input(
                "Describe the initial Wu Jen taboo in at most 1000 bytes",
            ));
        }
        if draft
            .wu_jen_taboos
            .values()
            .any(|old| old.trim().eq_ignore_ascii_case(taboo))
            || draft
                .extra_wu_jen_spell_secrets
                .values()
                .any(|record| record.taboo.trim().eq_ignore_ascii_case(taboo))
        {
            return Err(EngineError::rule_failure("This taboo is already recorded"));
        }
        let mut updated = draft.clone();
        if updated.build_history.is_some() {
            let acquired = updated
                .advancement
                .iter()
                .find(|frame| {
                    frame.lanes.iter().any(|lane| {
                        lane.class_id.eq_ignore_ascii_case("Wu Jen") && lane.class_level == 1
                    })
                })
                .map(|frame| frame.character_level)
                .ok_or_else(|| {
                    EngineError::missing_evidence("Initial Wu Jen acquisition frame unavailable")
                })?;
            let history = updated
                .build_history
                .as_mut()
                .ok_or_else(|| EngineError::missing_evidence("History disappeared"))?;
            if history.recorded_through < acquired
                || history.events.iter().any(|event| {
                    matches!(
                        event.action,
                        pcgen_core::build::Acquisition::WuJenInitialTaboo { .. }
                    )
                })
            {
                return Err(EngineError::rule_failure("Record history through the initial Wu Jen frame and preserve any existing initial taboo event"));
            }
            let index = history
                .events
                .partition_point(|event| event.level <= acquired);
            history.events.insert(
                index,
                pcgen_core::build::BuildEvent {
                    level: acquired,
                    action: pcgen_core::build::Acquisition::WuJenInitialTaboo {
                        taboo: taboo.into(),
                    },
                },
            );
            updated.refresh_build_projection()?;
            self.require_wu_jen_native_acquisitions(&updated)?;
        } else {
            updated.wu_jen_taboos.insert(1, taboo.into());
        }
        updated.class_play.revision = updated
            .class_play
            .revision
            .checked_add(1)
            .ok_or_else(|| EngineError::overflow("Revision overflow"))?;
        Ok(updated)
    }
    pub fn record_wu_jen_taboo_breach(
        &self,
        draft: &CharacterDraft,
        event: &str,
        taboo_level: u32,
        source: &str,
        violation_confirmed: bool,
    ) -> EngineResult<crate::class_play::PlayResult> {
        if draft.level_in_class("Wu Jen") == 0 || !violation_confirmed {
            return Err(EngineError::rule_failure(
                "Confirm an actual violation by a Wu Jen",
            ));
        }
        if event.trim().is_empty()
            || event.len() > 200
            || source.trim().is_empty()
            || source.len() > 1000
        {
            return Err(EngineError::invalid_input(
                "Identify the taboo violation event and adjudication source",
            ));
        }
        if draft
            .class_play
            .arcane
            .wu_jen_taboo_breaches
            .contains_key(event)
        {
            return Err(EngineError::rule_failure(
                "This taboo violation is already recorded",
            ));
        }
        let taboo = draft
            .wu_jen_taboos
            .get(&taboo_level)
            .filter(|taboo| !taboo.trim().is_empty())
            .ok_or_else(|| {
                EngineError::missing_evidence("Select a recorded taboo that was actually violated")
            })?;
        if taboo_level > draft.level_in_class("Wu Jen") {
            return Err(EngineError::rule_failure(
                "The violated taboo is not yet acquired",
            ));
        }
        let mut state = draft.class_play.clone();
        let seconds = state.scene.encounter.seconds;
        state.arcane.wu_jen_taboo_breaches.insert(
            event.into(),
            WuJenTabooBreach {
                extra_secret_slot: None,
                taboo_level,
                taboo: taboo.clone(),
                source: source.into(),
                seconds,
                cleared_at: None,
            },
        );
        crate::primitives::sla::finish_checked(state,true,vec![format!("Wu Jen taboo violated: {taboo}. Further spellcasting is unavailable for the remainder of the day; existing effects are not dispelled. Source: {source}")])
    }
    pub(crate) fn require_wu_jen_taboo_spellcasting(
        &self,
        draft: &CharacterDraft,
    ) -> EngineResult<()> {
        if draft
            .class_play
            .arcane
            .wu_jen_taboo_breaches
            .values()
            .any(|breach| breach.cleared_at.is_none())
        {
            return Err(EngineError::rule_failure("A recorded Wu Jen taboo violation prevents further spellcasting today; no action, preparation or slot was spent"));
        }
        Ok(())
    }
    pub fn record_extra_wu_jen_taboo_breach(
        &self,
        draft: &CharacterDraft,
        event: &str,
        slot: u32,
        source: &str,
        violation_confirmed: bool,
    ) -> EngineResult<crate::class_play::PlayResult> {
        let record = draft
            .extra_wu_jen_spell_secrets
            .get(&slot)
            .ok_or_else(|| EngineError::missing_evidence("Unknown extra spell secret taboo"))?;
        if draft.level_in_class("Wu Jen") == 0
            || !violation_confirmed
            || event.trim().is_empty()
            || event.len() > 200
            || source.trim().is_empty()
            || source.len() > 1000
            || record.acquired_at > draft.total_level()
            || draft
                .class_play
                .arcane
                .wu_jen_taboo_breaches
                .contains_key(event)
        {
            return Err(EngineError::invalid_input("Confirm a new actual violation of an acquired extra spell secret taboo with event identity and adjudication source"));
        }
        let mut state = draft.class_play.clone();
        let seconds = state.scene.encounter.seconds;
        state.arcane.wu_jen_taboo_breaches.insert(
            event.into(),
            WuJenTabooBreach {
                extra_secret_slot: Some(slot),
                taboo_level: 0,
                taboo: record.taboo.clone(),
                source: source.into(),
                seconds,
                cleared_at: None,
            },
        );
        crate::primitives::sla::finish_checked(state,true,vec![format!("Extra Spell Secret taboo {slot} violated: {}. Further spellcasting is barred for the rest of the day. Source: {source}",record.taboo)])
    }
    pub(crate) fn wu_jen_secret_modifications(
        &self,
        draft: &CharacterDraft,
        track: &str,
        spell: &str,
    ) -> EngineResult<Vec<SpellRule>> {
        if !track.eq_ignore_ascii_case("Wu Jen") {
            return Ok(vec![]);
        }
        let mut result = vec![];
        let mut taboos = std::collections::BTreeSet::new();
        if let Some(initial) = draft.wu_jen_taboos.get(&1) {
            let initial = initial.trim();
            if initial.is_empty() || initial.len() > 1000 {
                return Err(EngineError::invalid_input(
                    "The recorded initial Wu Jen taboo is invalid",
                ));
            }
            taboos.insert(initial.to_ascii_lowercase());
        }
        for (level, secret) in &draft.wu_jen_spell_secrets {
            if ![3, 9, 12, 15, 18].contains(level)
                || *level > draft.level_in_class("Wu Jen")
                || !matches!(
                    secret.modification,
                    SpellRule::Enlarge | SpellRule::Extend | SpellRule::Still | SpellRule::Silent
                )
            {
                return Err(EngineError::rule_failure(
                    "Invalid or unacquired Wu Jen Spell Secret record",
                ));
            }
            let taboo = draft
                .wu_jen_taboos
                .get(level)
                .map(|taboo| taboo.trim())
                .filter(|taboo| !taboo.is_empty() && taboo.len() <= 1000)
                .ok_or_else(|| {
                    EngineError::missing_evidence(
                        "Each acquired Spell Secret requires its recorded additional taboo",
                    )
                })?;
            if !taboos.insert(taboo.to_ascii_lowercase()) {
                return Err(EngineError::rule_failure("Spell Secrets require distinct additional taboos; an existing taboo cannot pay for another secret"));
            }
            if secret.spell.eq_ignore_ascii_case(spell) {
                if result.contains(&secret.modification) {
                    return Err(EngineError::rule_failure(
                        "Duplicate Spell Secret modification on the same spell",
                    ));
                }
                result.push(secret.modification);
            }
        }
        for (slot, record) in &draft.extra_wu_jen_spell_secrets {
            if *slot == 0
                || *slot as usize > self.extra_spell_secret_count(draft)
                || record.acquired_at == 0
                || record.acquired_at > draft.total_level()
                || !matches!(
                    record.secret.modification,
                    SpellRule::Enlarge | SpellRule::Extend | SpellRule::Still | SpellRule::Silent
                )
            {
                return Err(EngineError::rule_failure(
                    "Invalid Extra Spell Secret acquisition record",
                ));
            }
            let taboo = record.taboo.trim();
            if taboo.is_empty() || taboo.len() > 1000 || !taboos.insert(taboo.to_ascii_lowercase())
            {
                return Err(EngineError::rule_failure(
                    "Each Extra Spell Secret requires a distinct recorded additional taboo",
                ));
            }
            if record.secret.spell.eq_ignore_ascii_case(spell) {
                if result.contains(&record.secret.modification) {
                    return Err(EngineError::rule_failure(
                        "Duplicate permanent modification across class and extra secrets",
                    ));
                }
                result.push(record.secret.modification);
            }
        }
        Ok(result)
    }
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
    /// Initiative order and the just-made original check are supplied by the
    /// encounter controller; this transaction does not spend a turn action.
    pub fn reroll_watchful_spirit_initiative(
        &self,
        draft: &CharacterDraft,
        event: &str,
        source: &str,
        original: u32,
        reroll: u32,
        immediate_before_order_known: bool,
    ) -> EngineResult<crate::class_play::PlayResult> {
        if draft.level_in_class("Wu Jen") == 0 {
            return Err(EngineError::rule_failure(
                "Watchful Spirit requires a Wu Jen level",
            ));
        }
        if !immediate_before_order_known
            || !(1..=20).contains(&original)
            || !(1..=20).contains(&reroll)
        {
            return Err(EngineError::invalid_input("Supply both initiative d20 rolls and confirm immediate use before initiative order is known"));
        }
        if event.trim().is_empty()
            || event.len() > 200
            || source.trim().is_empty()
            || source.len() > 1000
        {
            return Err(EngineError::invalid_input(
                "Identify the original initiative event and its timing source",
            ));
        }
        if draft
            .class_play
            .arcane
            .watchful_spirit_initiative
            .contains_key(event)
        {
            return Err(EngineError::rule_failure(
                "Watchful Spirit already rerolled this initiative event",
            ));
        }
        let native = draft.class_play.scene.native_initiative_checks.get(event);
        if draft.class_play.psionics.fate_aura_uses.iter().any(|used| {
            used.roll == FateAuraRoll::Initiative
                && used.recipient == "self"
                && used.subject == event
        }) || draft
            .class_play
            .psionics
            .fate_mantle_uses
            .iter()
            .any(|used| used.event == event)
        {
            return Err(EngineError::needs_ruling("Watchful Spirit combined with an already spent Fate initiative bonus needs explicit selected-die ordering support"));
        }
        if native.is_some_and(|check| {
            check.die != original || check.seconds != draft.class_play.scene.encounter.seconds
        }) {
            return Err(EngineError::rule_failure(
                "Use the original native initiative die immediately at its recorded encounter time",
            ));
        }
        let snapshot = self.evaluate(draft);
        if !snapshot.is_available() {
            return Err(EngineError::rule_failure(snapshot.diagnostics.join("; ")));
        }
        let guardian = self.pack().entities.iter().any(|feat| {
            (feat.name.eq_ignore_ascii_case("Guardian Spirit")
                || feat.id.key.eq_ignore_ascii_case("guardian_spirit"))
                && crate::effects::ability_matches_draft(self.pack(), draft, feat)
        });
        let limit = if guardian { 2 } else { 1 };
        let mut state = draft.class_play.clone();
        let self_actor = pcgen_core::mechanisms::ActorId::new("self");
        let ws_pool = pcgen_core::mechanisms::PoolId::new(
            crate::item_casting::ledger::WATCHFUL_SPIRIT_INITIATIVE_POOL_ID,
        );
        let ledger_pool =
            draft
                .encounter_ledger
                .pools
                .get(&pcgen_core::encounter_ledger::PoolKey::new(
                    self_actor, ws_pool,
                ));
        if ledger_pool.is_some_and(|pool| pool.remaining() == 0) {
            return Err(EngineError::rule_failure(
                "No Watchful Spirit initiative rerolls remain today",
            ));
        }
        let mirror_used = state
            .scene
            .resources
            .daily
            .get("watchful_spirit_initiative")
            .copied()
            .unwrap_or(0);
        let used = mirror_used.max(ledger_pool.map_or(0, |pool| pool.spent));
        if used >= limit {
            return Err(EngineError::rule_failure(
                "No Watchful Spirit initiative rerolls remain today",
            ));
        }
        let selected = original.max(reroll);
        let modifier = native.map_or(snapshot.initiative, |check| check.modifier);
        let total = i64::from(selected) + i64::from(modifier);
        let seconds = state.scene.encounter.seconds;
        state.arcane.watchful_spirit_initiative.insert(
            event.into(),
            WatchfulSpiritInitiative {
                source: source.into(),
                original,
                reroll,
                selected,
                modifier,
                total,
                seconds,
            },
        );
        state
            .scene
            .resources
            .daily
            .insert("watchful_spirit_initiative".into(), used + 1);
        let mut next_ledger = draft.encounter_ledger.clone();
        crate::item_casting::ledger::sync_class_feature_daily_pools_to_ledger(
            self,
            draft,
            &state,
            &mut next_ledger,
        )?;
        crate::primitives::sla::finish_ledger_checked(
            state,
            next_ledger,
            true,
            vec![format!(
                "Watchful Spirit initiative {event}: keep {selected} from {original}/{reroll}, modifier {:+}, total {total}; daily use {}/{limit}. No turn action spent. Original-check timing confirmed by: {source}",
                modifier,
                used + 1
            )],
        )
    }
    /// PHB II p.7: an acquired Beguiler Advanced Learning spell is permanent.
    pub fn require_beguiler_learning_choice_edit(
        &self,
        before: &CharacterDraft,
        after: &CharacterDraft,
    ) -> EngineResult<()> {
        learned_spells(self.pack(), self.effect_index(), after, "Beguiler")?;
        let Some(learning) = self
            .class_magic("Beguiler")
            .and_then(|magic| magic.advanced_learning.as_ref())
        else {
            return Ok(());
        };
        for level in learning
            .levels
            .iter()
            .copied()
            .filter(|level| *level <= before.level_in_class("Beguiler"))
        {
            if !self.beguiler_learning_choice_is_permanent(before, level) {
                continue;
            }
            let key = format!("Beguiler.AdvancedLearning.{level}");
            let old = before.choices.get(&key).ok_or_else(|| {
                EngineError::missing_evidence("Original acquired Beguiler spell unavailable")
            })?;
            if after
                .choices
                .get(&key)
                .is_none_or(|new| !new.trim().eq_ignore_ascii_case(old.trim()))
            {
                return Err(EngineError::rule_failure(format!("Beguiler Advanced Learning at class level {level} permanently adds {old}; ordinary editing cannot remove or replace it")));
            }
        }
        Ok(())
    }
    pub fn beguiler_learning_choice_is_permanent(&self, d: &CharacterDraft, level: u32) -> bool {
        if level > d.level_in_class("Beguiler") {
            return false;
        }
        let key = format!("Beguiler.AdvancedLearning.{level}");
        let mut isolated = d.clone();
        isolated.choices.retain(|choice, _| {
            !choice.starts_with("Beguiler.AdvancedLearning.") || choice == &key
        });
        let Ok(spells) = learned_spells(self.pack(), self.effect_index(), &isolated, "Beguiler")
        else {
            return false;
        };
        let Some((name, _)) = spells.first() else {
            return false;
        };
        !d.choices.iter().any(|(prior, value)| {
            prior
                .strip_prefix("Beguiler.AdvancedLearning.")
                .and_then(|number| number.parse::<u32>().ok())
                .is_some_and(|prior_level| {
                    prior_level < level
                        && value.trim().eq_ignore_ascii_case(name)
                        && self.beguiler_learning_choice_is_permanent(d, prior_level)
                })
        })
    }
    /// CAr p.14: an acquired Warmage Advanced Learning spell is permanent.
    /// This protects ordinary persisted edits; historical corrections and
    /// explicitly sourced retraining need their own transactions.
    pub fn require_warmage_learning_choice_edit(
        &self,
        before: &CharacterDraft,
        after: &CharacterDraft,
    ) -> EngineResult<()> {
        learned_spells(self.pack(), self.effect_index(), after, "Warmage")?;
        let level = before.level_in_class("Warmage");
        if level == 0 {
            return Ok(());
        }
        let Some(learning) = self
            .class_magic("Warmage")
            .and_then(|magic| magic.advanced_learning.as_ref())
        else {
            return Ok(());
        };
        for acquired in learning
            .levels
            .iter()
            .filter(|acquired| **acquired <= level)
        {
            let key = format!("Warmage.AdvancedLearning.{acquired}");
            let Some(old) = before
                .choices
                .get(&key)
                .filter(|spell| !spell.trim().is_empty())
            else {
                continue;
            };
            if !self.warmage_learning_choice_is_permanent(before, *acquired) {
                continue;
            }
            if after
                .choices
                .get(&key)
                .is_none_or(|new| !new.trim().eq_ignore_ascii_case(old.trim()))
            {
                return Err(EngineError::rule_failure(format!("Warmage Advanced Learning at class level {acquired} permanently adds {old}; ordinary editing cannot remove or replace that selection")));
            }
        }
        Ok(())
    }
    /// A nonempty editor field alone does not establish a legal acquisition.
    /// Isolate this slot so unrelated invalid input cannot unlock valid spells.
    pub fn warmage_learning_choice_is_permanent(&self, d: &CharacterDraft, level: u32) -> bool {
        if level > d.level_in_class("Warmage") {
            return false;
        }
        let key = format!("Warmage.AdvancedLearning.{level}");
        let mut isolated = d.clone();
        isolated
            .choices
            .retain(|choice, _| !choice.starts_with("Warmage.AdvancedLearning.") || choice == &key);
        let Ok(spells) = learned_spells(self.pack(), self.effect_index(), &isolated, "Warmage")
        else {
            return false;
        };
        let Some((name, _)) = spells.first() else {
            return false;
        };
        // A duplicate later slot was never a second acquisition of a new spell.
        !d.choices.iter().any(|(prior, value)| {
            prior
                .strip_prefix("Warmage.AdvancedLearning.")
                .and_then(|number| number.parse::<u32>().ok())
                .is_some_and(|prior_level| {
                    prior_level < level
                        && value.trim().eq_ignore_ascii_case(name)
                        && self.warmage_learning_choice_is_permanent(d, prior_level)
                })
        })
    }
}

pub(crate) fn improved_cost(pack: &CompiledRulePack, draft: &CharacterDraft, cost: u32) -> u32 {
    let reduced = crate::engine::effective_class_levels(pack, draft)
        .iter()
        .any(|l| {
            crate::magic::class_magic(pack, &l.class_id)
                .is_some_and(|m| m.improved_metamagic.is_some_and(|n| l.level >= n))
        });
    if reduced && cost > 0 {
        cost.saturating_sub(1).max(1)
    } else {
        cost
    }
}
pub(crate) fn instant_uses(pack: &CompiledRulePack, draft: &CharacterDraft) -> u32 {
    crate::engine::effective_class_levels(pack, draft)
        .iter()
        .filter_map(|l| {
            crate::magic::class_magic(pack, &l.class_id).and_then(|m| {
                m.instant_metamagic
                    .iter()
                    .filter(|t| t.level <= l.level)
                    .max_by_key(|t| t.level)
                    .map(|t| t.uses)
            })
        })
        .max()
        .unwrap_or(0)
}
pub(crate) fn sudden_granted(
    pack: &CompiledRulePack,
    draft: &CharacterDraft,
    rule: SpellRule,
) -> bool {
    if !draft.abilities.is_empty()
        && pack.entities.iter().rev().any(|e| {
            e.metadata.sudden_rule == Some(rule)
                && crate::effects::ability_matches_draft(pack, draft, e)
        })
    {
        return true;
    }
    crate::engine::effective_class_levels(pack, draft)
        .iter()
        .any(|l| {
            crate::magic::class_magic(pack, &l.class_id).is_some_and(|m| {
                m.sudden_grants
                    .iter()
                    .any(|g| l.level >= g.level && g.rule == rule)
            })
        })
}
#[derive(Debug, Serialize)]
pub struct FeatureSummary {
    pub class_id: String,
    pub level: u32,
    pub features: Vec<FeatureLevel>,
    pub choices: Vec<String>,
}
impl Engine {
    pub fn class_features(&self, draft: &CharacterDraft) -> Vec<FeatureSummary> {
        crate::engine::effective_class_levels(self.pack(), draft)
            .iter()
            .filter_map(|l| {
                let m = self.class_magic(&l.class_id)?;
                Some(FeatureSummary {
                    class_id: l.class_id.clone(),
                    level: l.level,
                    features: m
                        .progression
                        .iter()
                        .filter(|f| f.level <= l.level)
                        .cloned()
                        .map(|mut feature| {
                            if l.class_id.eq_ignore_ascii_case("Bard") && draft.class_play.bard.bardic_knack_source.is_some() && feature.level==1 {
                                feature.name=feature.name.split(',').map(str::trim).filter(|name|!name.eq_ignore_ascii_case("bardic knowledge")).collect::<Vec<_>>().join(", ");
                                if let Some(start)=feature.summary.find("Bardic knowledge uses ") {
                                    if let Some(end)=feature.summary[start..].find(". ") {feature.summary.replace_range(start..start+end+2,"");}
                                }
                                feature.summary.push_str(" Bardic Knack (PHB II p.35) replaces Bardic Knowledge: rolled skill checks may substitute rounded-up half Bard level; take 10 and training use actual ranks.");
                                feature.coverage.note="Bardic Knowledge surrendered by source-recorded Bardic Knack selection. Shared and specified specialized skill checks implemented and verified; remaining consumers and historical acquisition remain partial. Other composite-row grants retain their separate implementation boundaries.".into();
                            }
                            if l.class_id.eq_ignore_ascii_case("Cleric") && feature.level==1 {
                                if let Some(record)=&draft.class_play.divine.cleric_war_weapon {
                                    feature.summary.push_str(&format!(" Recorded War-domain weapon: {}; this source currently active: {}. Independent feat choices remain separate.",record.weapon,crate::cleric_war::active_grant(draft).is_some()));
                                }
                                if let Some(choice)=&draft.class_play.divine.spontaneous_domain_casting {
                                    feature.summary=feature.summary.replace("Spontaneous cure/inflict conversion consumes a non-domain prepared spell of the same or higher level.","Spontaneous Domain Casting (PHB II p.37) replaces spontaneous cure/inflict conversion: surrender an ordinary prepared spell for a selected-domain spell of the same or lower level. Same-level cure/inflict spells matching original polarity may occupy domain slots.");
                                    feature.summary.push_str(&format!(" Permanent conversion domain: {}. Current access: {}. Original cure/inflict polarity: {}.",choice.domain,draft.domains.iter().any(|domain|domain.eq_ignore_ascii_case(&choice.domain)),match choice.original_cure {Some(true)=>"cure",Some(false)=>"inflict",None=>"not recorded"}));
                                    feature.coverage.note.push_str(" Active alternative: source-recorded Spontaneous Domain Casting; native conversion, extra domain preparation and explicit-origin payments are implemented and verified. Metamagic, legacy consumers, historical replay and exceptional domain identities remain boundary-scoped. The surrendered conversion is not granted by this summary.");
                                }
                            }
                            if l.class_id.eq_ignore_ascii_case("Hexblade") && draft.class_play.companions.dark_companion.is_some() && feature.name.eq_ignore_ascii_case("Familiar") {
                                feature.name="Dark Companion".into();
                                feature.summary="PHB II p.47: replaces the Hexblade familiar. Create in 24 hours with 100 gp magical materials; a noncreature companion sharing the owner's movement modes, imposing -2 AC and saves on adjacent enemies while occupying its own square. Can be suppressed/dispelled; dispelled companion reforms after 24 hours. Mandatory adjacent recall on loss of line of effect or beyond 120 feet at owner-turn start.".into();
                                feature.coverage.note="Native creation, movement, suppression, dispel, recall and AC/save consumers are implemented and verified. Additional movement budgets, geometry, automatic return-square selection and remaining external consumers are boundary-scoped. Selection alone does not create the companion. Other classes' familiar grants remain independent.".into();
                            }
                            feature
                        })
                        .collect(),
                    choices: m
                        .advanced_learning
                        .iter()
                        .flat_map(|r| r.levels.iter())
                        .filter(|n| **n <= l.level)
                        .map(|n| format!("{}.AdvancedLearning.{n}", l.class_id))
                        .collect(),
                })
            })
            .collect()
    }
}

impl Engine {
    /// CAr p.14 grants a replacement feat, not a freely reselectable daily option.
    /// Only an established legal selection is protected; correcting an invalid
    /// imported draft must not turn its editor text into an acquired feat.
    pub fn require_warmage_sudden_choice_edit(
        &self,
        before: &CharacterDraft,
        after: &CharacterDraft,
    ) -> EngineResult<()> {
        let Some(magic) = self.class_magic("Warmage") else {
            return Ok(());
        };
        let mut previous = Vec::new();
        for grant in &magic.sudden_grants {
            let Some(at) = before
                .advancement
                .iter()
                .find(|frame| {
                    frame.lanes.iter().any(|lane| {
                        lane.class_id.eq_ignore_ascii_case("Warmage")
                            && lane.class_level == grant.level
                    })
                })
                .map(|frame| frame.character_level)
            else {
                continue;
            };
            let mut acquired = before.clone();
            acquired
                .advancement
                .retain(|frame| frame.character_level <= at);
            acquired.abilities.retain(|(pool, name)| {
                selected_level(self.pack(), before, pool, name).is_none_or(|level| level <= at)
            });
            // Later unfinished replacement fields cannot invalidate a feat
            // already legally acquired at this earlier advancement frame.
            for entity in &self.pack().entities {
                if let Some(class_magic) = &entity.metadata.class_magic {
                    for later in &class_magic.sudden_grants {
                        if acquired.level_in_class(&entity.name) < later.level {
                            let future = sudden_pool(&entity.name, later.level);
                            acquired
                                .abilities
                                .retain(|(pool, _)| !pool.eq_ignore_ascii_case(&future));
                        }
                    }
                }
            }
            let Ok(slots) = sudden_slots_checked(self.pack(), self.effect_index(), &acquired)
            else {
                continue;
            };
            if validate_replacements(self.pack(), self.effect_index(), &acquired).is_err() {
                continue;
            }
            let pool = sudden_pool("Warmage", grant.level);
            previous.extend(
                slots
                    .into_iter()
                    .filter(|slot| slot.pool.eq_ignore_ascii_case(&pool)),
            );
        }
        let retained = sudden_slots_checked(self.pack(), self.effect_index(), after)?;
        for slot in previous
            .iter()
            .filter(|slot| slot.class_id.eq_ignore_ascii_case("Warmage"))
        {
            let Some(name) = &slot.selected else {
                continue;
            };
            if !retained.iter().any(|new| {
                new.pool.eq_ignore_ascii_case(&slot.pool)
                    && new.available
                    && new
                        .selected
                        .as_ref()
                        .is_some_and(|selected| same_feat(selected, name))
            }) {
                return Err(EngineError::rule_failure(format!("Ordinary editing cannot remove or replace the acquired Warmage bonus feat {name} at class level {}; a sourced feat/history transition is required",slot.class_level)));
            }
        }
        Ok(())
    }
    pub fn sudden_replacements(
        &self,
        draft: &CharacterDraft,
    ) -> EngineResult<Vec<SuddenReplacement>> {
        sudden_slots_checked(self.pack(), self.effect_index(), draft)
    }
}

impl Engine {
    pub fn class_proficiencies(&self, draft: &CharacterDraft) -> Vec<ProficiencyGrant> {
        crate::engine::effective_class_levels(self.pack(), draft)
            .iter()
            .flat_map(|l| {
                self.class_magic(&l.class_id)
                    .into_iter()
                    .flat_map(|m| m.proficiencies.iter())
                    .filter(|g| g.level <= l.level)
                    .cloned()
            })
            .collect()
    }
}

impl Engine {
    pub fn class_feature_values(
        &self,
        d: &CharacterDraft,
    ) -> EngineResult<Vec<ResolvedClassFeature>> {
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(EngineError::rule_failure(snapshot.diagnostics.join("; ")));
        }
        resolve_feature_values_checked(self.pack(), d, &snapshot.stats)
    }
}

impl Engine {
    /// PHB II p.37: acquisition only; not a conversion, spell grant or preparation.
    pub fn select_spontaneous_domain_casting(
        &self,
        d: &CharacterDraft,
        domain: &str,
        source: &str,
        historical: bool,
    ) -> EngineResult<crate::class_play::PlayResult> {
        if d.level_in_class("Cleric") == 0
            || source.trim().is_empty()
            || source.len() > 1000
            || d.class_play.divine.spontaneous_domain_casting.is_some()
        {
            return Err(EngineError::rule_failure("Select Spontaneous Domain Casting at Cleric 1 with its actual acquisition source; an existing permanent choice cannot be overwritten"));
        }
        if d.level_in_class("Cleric") > 1 && !historical {
            return Err(EngineError::rule_failure(
                "Confirm actual Cleric-1 selection; this does not grant later-level retraining",
            ));
        }
        let selected = d
            .domains
            .iter()
            .find(|name| name.eq_ignore_ascii_case(domain.trim()))
            .ok_or_else(|| {
                EngineError::invalid_input(
                    "Choose one of the character's selected domains, not an offered deity domain",
                )
            })?;
        if !self
            .pack()
            .domains
            .keys()
            .any(|name| name.eq_ignore_ascii_case(selected))
        {
            return Err(EngineError::rule_data(
                "The selected domain is not available in the active native catalog",
            ));
        }
        let mut state = d.class_play.clone();
        state.divine.spontaneous_domain_casting =
            Some(pcgen_core::class_play::SpontaneousDomainCasting {
                domain: selected.clone(),
                source: source.trim().into(),
                selected_at: state.scene.encounter.seconds,
                original_cure: state
                    .divine
                    .cleric_polarity
                    .as_ref()
                    .map(|record| record.cure),
                polarity_source: state
                    .divine
                    .cleric_polarity
                    .as_ref()
                    .map(|record| record.source.clone()),
                context: Some(pcgen_core::class_play::SpontaneousDomainContext {
                    alignment: d.alignment.clone(),
                    deity: d.deity.clone(),
                }),
            });
        crate::primitives::sla::finish_checked(state,true,vec![format!("Spontaneous Domain Casting selected for {selected}. This records the permanent replacement choice; native conversion and additional domain preparation use their own operations and current implementation boundaries. No spell or resource granted. Source: {source}")])
    }
}

impl Engine {
    /// Bind current preparation counts to their actual slot origins before any
    /// copy is spent. This does not prepare spells or grant slot capacity.
    pub fn record_cleric_preparation_kinds(
        &self,
        d: &CharacterDraft,
        spell: &str,
        ordinary: u32,
        domain: u32,
        source: &str,
        actual: bool,
    ) -> EngineResult<crate::class_play::PlayResult> {
        if !actual
            || d.level_in_class("Cleric") == 0
            || source.trim().is_empty()
            || source.len() > 1000
        {
            return Err(EngineError::invalid_input(
                "Record the actual current Cleric preparation-slot provenance and source",
            ));
        }
        let definition = self
            .pack()
            .spells
            .values()
            .find(|s| {
                s.id.eq_ignore_ascii_case(spell.trim()) || s.name.eq_ignore_ascii_case(spell.trim())
            })
            .ok_or_else(|| {
                EngineError::invalid_input("Choose a native spell with current Cleric preparations")
            })?;
        let copies = d.prepared_copies("Cleric", &definition.name)?;
        if copies == 0 || ordinary.checked_add(domain) != Some(copies) || copies > 10000 {
            return Err(EngineError::invalid_input("Ordinary and domain copies must exactly partition the current positive prepared count"));
        }
        let key = format!("cleric|{}", definition.name.to_ascii_lowercase());
        if d.class_play
            .scene
            .resources
            .prepared_spent
            .get(&key)
            .copied()
            .unwrap_or(0)
            > 0
        {
            return Err(EngineError::rule_failure("Record slot provenance before spending any copy; aggregate expenditure does not identify which slot was consumed"));
        }
        if d.class_play
            .divine
            .cleric_preparation_kinds
            .contains_key(&key)
        {
            return Err(EngineError::rule_failure("Current preparation provenance already recorded; do not overwrite its actual slot origins"));
        }
        let level = definition
            .class_levels
            .iter()
            .find(|(class, _)| class.eq_ignore_ascii_case("Cleric"))
            .map(|(_, level)| *level)
            .ok_or_else(|| {
                EngineError::rule_data(
                    "Domain-only preparations need their own native domain-list level identity",
                )
            })?;
        if domain > 1 {
            return Err(EngineError::needs_ruling("This ordinary-list preparation record supports at most one domain copy of a spell; reconcile exceptional domain capacity separately"));
        }
        let existing = d
            .class_play
            .divine
            .cleric_preparation_kinds
            .values()
            .filter(|record| record.level == level)
            .try_fold(0u32, |sum, record| sum.checked_add(record.domain))
            .ok_or_else(|| EngineError::overflow("Domain preparation count overflow"))?;
        if domain > 0 && (level == 0 || existing.checked_add(domain).is_none_or(|count| count > 1))
        {
            return Err(EngineError::rule_failure("The standard Cleric has one additional domain preparation per nonzero spell level across all spells, not one per domain or spell"));
        }

        let mut state = d.class_play.clone();
        let now = state.scene.encounter.seconds;
        state.divine.cleric_preparation_kinds.insert(
            key,
            pcgen_core::class_play::ClericPreparationKinds {
                spell: definition.name.clone(),
                level,
                copies,
                ordinary,
                domain,
                source: source.trim().into(),
                seconds: now,
                ordinary_spent: 0,
                domain_spent: 0,
                spending_history: Vec::new(),
            },
        );
        crate::primitives::sla::finish_checked(state,true,vec![format!("Current Cleric {} preparations classified: {ordinary} ordinary, {domain} domain, total {copies}. No preparation or slot granted; this source record alone does not execute spontaneous conversion. Source: {source}",definition.name)])
    }
}
