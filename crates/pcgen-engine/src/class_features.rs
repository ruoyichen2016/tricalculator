//! Full-level native class features, independent of any example build.
use crate::{CharacterDraft, Engine};
use pcgen_core::magic::*;
use pcgen_core::CompiledRulePack;
use serde::Serialize;
impl Engine {
    pub fn select_creation_bonus_language(
        &self,
        draft: &CharacterDraft,
        slot: u32,
        language: &str,
        racially_allowed: bool,
        eligibility_source: &str,
    ) -> Result<CharacterDraft, String> {
        if draft.build_history.is_some() || draft.total_level() != 1 {
            return Err("Select starting bonus languages at character level 1; later/history acquisitions are separate".into());
        }
        if eligibility_source.trim().is_empty() || eligibility_source.len() > 1000 {
            return Err(
                "Record the racial bonus-language eligibility source or Wu Jen substitution".into(),
            );
        }
        let snapshot = self.evaluate(draft);
        if !snapshot.is_available() {
            return Err(snapshot.diagnostics.join("; "));
        }
        let capacity = if let Some(record) = draft.creation_bonus_languages.values().next() {
            record.capacity
        } else {
            (snapshot
                .stats
                .get("INT")
                .copied()
                .ok_or("Starting Intelligence unavailable")?
                - 10)
                .div_euclid(2)
                .max(0) as u32
        };
        if slot == 0 || slot > capacity || draft.creation_bonus_languages.contains_key(&slot) {
            return Err("Select an unfilled starting Intelligence bonus-language slot".into());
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
            .ok_or("Choose a cataloged language")?;
        if snapshot.languages.iter().any(|known| {
            known.eq_ignore_ascii_case(&entity.name) || known.eq_ignore_ascii_case(&entity.id.key)
        }) {
            return Err("This language is already known".into());
        }
        if entity.name.eq_ignore_ascii_case("Druidic")
            || entity
                .type_tags
                .iter()
                .any(|tag| tag.eq_ignore_ascii_case("Secret"))
        {
            return Err("Secret languages cannot be selected through ordinary starting bonus-language slots".into());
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
            return Err("Wu Jen can substitute Draconic or Giant for only one starting racial bonus-language choice".into());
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
            .ok_or("Revision overflow")?;
        Ok(updated)
    }
    pub fn record_wu_jen_book_access(
        &self,
        draft: &CharacterDraft,
        book: &str,
        available: bool,
        source: &str,
    ) -> Result<crate::class_play::PlayResult, String> {
        if draft.level_in_class("Wu Jen") == 0 || source.trim().is_empty() || source.len() > 1000 {
            return Err("Identify the Wu Jen spellbook availability event and source".into());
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
            return Err(
                "Choose a recorded Wu Jen spellbook or a source-identified empty physical book"
                    .into(),
            );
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
        crate::feature_resolution::finish(state,true,vec![format!("Wu Jen book {book} available for preparation: {available}. Existing prepared spells and recorded knowledge are retained. Source: {source}")])
    }
    pub fn wu_jen_book_space(
        &self,
        draft: &CharacterDraft,
        book: &str,
    ) -> Result<(u32, u32), String> {
        let book = book.trim();
        if book.is_empty() || book.len() > 200 {
            return Err("Identify a physical spellbook in at most 200 bytes".into());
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
                    return Err("Reconcile conflicting levels on duplicate entries in the same physical book".into());
                }
            }
        }
        let mut used = entries
            .values()
            .try_fold(0u32, |pages, level| pages.checked_add((*level).max(1)))
            .ok_or("Spellbook page total overflow")?;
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
            used = used
                .checked_add(occupied)
                .ok_or("Reserved/spoiled spellbook page total overflow")?;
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
                .ok_or("Reconstruction book-page total overflow")?;
        }
        let capacity = if let Some(capacity) = draft
            .class_play
            .arcane
            .wu_jen_book_access
            .get(&book.to_ascii_lowercase())
            .and_then(|record| record.capacity.as_ref())
        {
            if capacity.pages == 0 || capacity.pages > 100000 || capacity.source.trim().is_empty() {
                return Err("Spellbook capacity lacks valid physical-source evidence".into());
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
    ) -> Result<crate::class_play::PlayResult, String> {
        if draft.level_in_class("Wu Jen") == 0
            || !actual_book
            || pages == 0
            || pages > 100000
            || source.trim().is_empty()
            || source.len() > 4000
        {
            return Err(
                "Record an actual physical spellbook capacity and its bounded source".into(),
            );
        }
        let (used, _) = self.wu_jen_book_space(draft, book)?;
        if pages < used {
            return Err(
                "The recorded book capacity is smaller than its existing written spells".into(),
            );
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
        crate::feature_resolution::finish(state,true,vec![format!("Spellbook {}: {used}/{pages} pages. Capacity evidence recorded without changing current access, learning spells or granting preparations. Source: {source}",book.trim())])
    }
    pub fn acquire_wu_jen_level_spells(
        &self,
        draft: &CharacterDraft,
        book: &str,
        selected: &[String],
    ) -> Result<CharacterDraft, String> {
        self.acquire_wu_jen_level_spells_at(draft, draft.level_in_class("Wu Jen"), book, selected)
    }
    pub fn acquire_wu_jen_level_spells_at(
        &self,
        draft: &CharacterDraft,
        level: u32,
        book: &str,
        selected: &[String],
    ) -> Result<CharacterDraft, String> {
        if level == 0
            || level > draft.level_in_class("Wu Jen")
            || draft.wu_jen_book_acquisitions.contains_key(&level)
        {
            return Err("Select an acquired unfilled Wu Jen free-book acquisition level".into());
        }
        if let Some(history) = &draft.build_history {
            let acquired = draft
                .advancement
                .iter()
                .find(|frame| {
                    frame.lanes.iter().any(|lane| {
                        lane.class_id.eq_ignore_ascii_case("Wu Jen") && lane.class_level == level
                    })
                })
                .map(|frame| frame.character_level)
                .ok_or("Wu Jen book acquisition frame unavailable")?;
            if history.recorded_through < acquired {
                return Err(
                    "Record history through the Wu Jen book acquisition frame first".into(),
                );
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
            let selected =
                self.acquire_wu_jen_level_spells_at(&historical, level, book, selected)?;
            let record = selected
                .wu_jen_book_acquisitions
                .get(&level)
                .ok_or("Validated book acquisition disappeared")?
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
                .ok_or("History disappeared")?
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
                .ok_or("Revision overflow")?;
            return Ok(updated);
        }
        if level != draft.level_in_class("Wu Jen") {
            return Err("Earlier free-book acquisitions require recorded history".into());
        }
        let acquired = draft
            .advancement
            .iter()
            .find(|frame| {
                frame.lanes.iter().any(|lane| {
                    lane.class_id.eq_ignore_ascii_case("Wu Jen") && lane.class_level == level
                })
            })
            .ok_or("Wu Jen acquisition frame unavailable")?;
        if acquired.character_level != draft.total_level() {
            return Err("Free Wu Jen level spells must be selected at their actual class-level acquisition; later changes require historical backfill".into());
        }
        let definition = self
            .pack()
            .classes
            .values()
            .find(|class| class.id.eq_ignore_ascii_case("Wu Jen"))
            .ok_or("Wu Jen class definition unavailable")?;
        let maximum = definition
            .spell_slots
            .get(&level)
            .and_then(|slots| slots.len().checked_sub(1))
            .ok_or("Wu Jen class-level spell access unavailable")?;
        if book.trim().is_empty() || book.len() > 200 {
            return Err("Identify the receiving Wu Jen spellbook in at most 200 bytes".into());
        }
        if level > 1 && !draft.wu_jen_book_acquisitions.contains_key(&1) {
            return Err("Record the initial Wu Jen book before adding level-up spells; legacy backfill needs a historical transaction".into());
        }
        let snapshot = self.evaluate(draft);
        if !snapshot.is_available() {
            return Err(snapshot.diagnostics.join("; "));
        }
        let intelligence = snapshot
            .stats
            .get("INT")
            .copied()
            .ok_or("Intelligence unavailable")?;
        let modifier = (intelligence - 10).div_euclid(2);
        let count = if level == 1 {
            3 + modifier.max(0) as usize
        } else {
            2
        };
        if selected.len() != count {
            return Err(format!(
                "This Wu Jen book acquisition requires exactly {count} selected spells"
            ));
        }
        let catalog = self.spell_catalog(draft, "Wu Jen")?;
        let own = |entry: &pcgen_core::DraftSpell| {
            entry
                .class_id
                .as_deref()
                .is_some_and(|class| class.eq_ignore_ascii_case("Wu Jen"))
        };
        if level == 1 && draft.spells.iter().any(own) {
            return Err("Existing Wu Jen book entries require reconciliation before initial-book acquisition".into());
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
                .ok_or("Choose a spell on the accessible Wu Jen list")?;
            if level == 1 && spell.level != 1 {
                return Err("Initial selected Wu Jen book spells must be first level".into());
            }
            if spell.level as usize > maximum {
                return Err("Free Wu Jen level spells use the new actual Wu Jen class level, not later prestige casting advancement".into());
            }
            if intelligence < 10 + spell.level as i32
                || snapshot
                    .spell_slots
                    .get(&format!("Wu Jen|{}", spell.level))
                    .copied()
                    .unwrap_or(0)
                    == 0
            {
                return Err("Learning requires sufficient Intelligence and an acquired castable spell level".into());
            }
            if !names.insert(spell.spell.clone())
                || draft
                    .spells
                    .iter()
                    .any(|entry| own(entry) && entry.name.eq_ignore_ascii_case(&spell.spell))
            {
                return Err("Free level-up book acquisitions must add distinct new spells".into());
            }
            additions.push((spell.spell.clone(), spell.level));
        }
        let (used, capacity) = self.wu_jen_book_space(draft, book)?;
        let added = additions
            .iter()
            .try_fold(0u32, |pages, (_, level)| pages.checked_add((*level).max(1)))
            .ok_or("New spellbook page total overflow")?;
        if used.checked_add(added).is_none_or(|pages| pages > capacity) {
            return Err(format!("Receiving book has {used}/{capacity} pages; the new spells require {added} more pages"));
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
            .ok_or("Revision overflow")?;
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
    ) -> Result<Vec<usize>, String> {
        use pcgen_core::build::Acquisition;
        let history = draft
            .build_history
            .as_ref()
            .ok_or("Extra Spell Secret acquisition history is missing")?;
        let definition = self
            .pack()
            .entities
            .iter()
            .find(|feat| feat.name.eq_ignore_ascii_case("Extra Spell Secret"))
            .ok_or("Extra Spell Secret feat definition unavailable")?;
        let matches =
            |name: &str| same_feat(name, &definition.name) || same_feat(name, &definition.id.key);
        let mut active = Vec::new();
        for (index, event) in history.events.iter().enumerate() {
            match &event.action {
                Acquisition::Feat { name } if matches(name) => active.push(index),
                Acquisition::RetrainFeat { old, new } => {
                    if matches(old) {
                        if active.is_empty() {
                            return Err(
                                "Extra Spell Secret retraining has no prior feat acquisition"
                                    .into(),
                            );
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
    pub fn select_extra_wu_jen_spell_secret(
        &self,
        draft: &CharacterDraft,
        slot: u32,
        spell: &str,
        modification: SpellRule,
        taboo: &str,
    ) -> Result<CharacterDraft, String> {
        if draft.level_in_class("Wu Jen") < 3 {
            return Err("Extra Spell Secret requires the Spell Secret class ability".into());
        }
        if slot == 0
            || slot as usize > self.extra_spell_secret_count(draft)
            || draft.extra_wu_jen_spell_secrets.contains_key(&slot)
        {
            return Err("Select an unfilled ordinal belonging to an actually selected Extra Spell Secret feat".into());
        }
        if let Some(history) = &draft.build_history {
            let sources = self.extra_spell_secret_history_sources(draft)?;
            let feat_index = *sources
                .get((slot - 1) as usize)
                .ok_or("This extra-secret feat instance lacks a recorded acquisition source")?;
            let acquired = history.events[feat_index].level;
            if history.recorded_through < acquired {
                return Err(
                    "Record history through the supporting Extra Spell Secret feat first".into(),
                );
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
            let selected = self.select_extra_wu_jen_spell_secret(
                &historical,
                slot,
                spell,
                modification,
                taboo,
            )?;
            let record = selected
                .extra_wu_jen_spell_secrets
                .get(&slot)
                .ok_or("Validated extra secret disappeared")?
                .clone();
            let mut updated = draft.clone();
            updated
                .build_history
                .as_mut()
                .ok_or("History disappeared")?
                .events
                .insert(
                    index,
                    pcgen_core::build::BuildEvent {
                        level: acquired,
                        action: pcgen_core::build::Acquisition::WuJenExtraSpellSecret {
                            slot,
                            record,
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
                .ok_or("Revision overflow")?;
            return Ok(updated);
        }
        if !matches!(
            modification,
            SpellRule::Enlarge | SpellRule::Extend | SpellRule::Still | SpellRule::Silent
        ) {
            return Err("Extra Spell Secret permits Enlarge, Extend, Still or Silent".into());
        }
        let snapshot = self.evaluate(draft);
        if !snapshot.is_available() {
            return Err(snapshot.diagnostics.join("; "));
        }
        let mut diagnostics = vec![];
        let levels = crate::magic::casting_levels(self.pack(), draft, &mut diagnostics);
        if !diagnostics.is_empty() {
            return Err(diagnostics.join("; "));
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
            return Err("Extra Spell Secret requires second-level spellcasting from an acquired arcane or divine track".into());
        }
        let selected = self
            .spell_catalog(draft, "Wu Jen")?
            .into_iter()
            .find(|entry| {
                entry.known && !entry.prohibited && entry.spell.eq_ignore_ascii_case(spell)
            })
            .ok_or("Choose a known Wu Jen spell")?;
        if self
            .wu_jen_secret_modifications(draft, "Wu Jen", &selected.spell)?
            .contains(&modification)
        {
            return Err("This spell already has that permanent modification".into());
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
            return Err("Choose an additional distinct taboo for this extra spell secret".into());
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
            .ok_or("Revision overflow")?;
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
    ) -> Result<crate::class_play::PlayResult, String> {
        let cast = draft
            .class_play
            .scene
            .cast_effects
            .get(casting)
            .ok_or("Register the incoming spell before selecting Guardian Spirit")?;
        if !self.has_guardian_spirit(draft)
            || !immediate_confirmed
            || !(1..=20).contains(&reroll)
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
            return Err("Guardian Spirit requires its feat, one unspent daily save reroll, an unresolved save and immediate-use confirmation; resolve other pending save rerolls first".into());
        }
        let mut state = draft.class_play.clone();
        state.arcane.guardian_spirit_save = Some(GuardianSpiritSave {
            kind: GuardianSpiritSaveKind::Spell,
            casting: casting.into(),
            round: cast.round,
            seconds: state.scene.encounter.seconds,
            reroll,
        });
        crate::feature_resolution::finish(state,true,vec![format!("Guardian Spirit replacement d20 {reroll} queued for self against {casting}, round {}. One daily save use is spent only when the actual save is made; the replacement is used even if worse. Immediate use after the original roll must be confirmed before consequences commit.",cast.round)])
    }
    pub fn clear_guardian_spirit_save(
        &self,
        draft: &CharacterDraft,
    ) -> Result<crate::class_play::PlayResult, String> {
        let mut state = draft.class_play.clone();
        if state.arcane.guardian_spirit_save.take().is_none() {
            return Err("No pending Guardian Spirit save input to clear".into());
        }
        crate::feature_resolution::finish(state,true,vec!["Pending Guardian Spirit save input cleared. No completed save was changed and no spent daily use was restored.".into()])
    }
    pub(crate) fn guardian_spirit_save_roll(
        &self,
        draft: &CharacterDraft,
        state: &mut pcgen_core::class_play::ClassPlay,
        kind: GuardianSpiritSaveKind,
        casting: &str,
        round: u32,
        original: u32,
        facts: &mut Vec<String>,
    ) -> Result<u32, String> {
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
        if !self.has_guardian_spirit(draft)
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
            return Err(
                "Guardian Spirit save eligibility changed or another save reroll is pending".into(),
            );
        }
        let queued = state
            .arcane
            .guardian_spirit_save
            .take()
            .ok_or("Guardian Spirit queue unavailable")?;
        if !(1..=20).contains(&original) || !(1..=20).contains(&queued.reroll) {
            return Err("Guardian Spirit requires two valid save d20 rolls".into());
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
    ) -> Result<CharacterDraft, String> {
        const POOL: &str = crate::bonus_feats::WU_JEN_BONUS_METAMAGIC_TRACK;
        let Some(&slot_level) =
            crate::bonus_feats::wu_jen_bonus_metamagic_levels(self.pack()).first()
        else {
            return Err("Wu Jen bonus metamagic feat slot is absent from the active rules".into());
        };
        if draft.level_in_class("Wu Jen") < slot_level
            || draft.build_history.is_none() && draft.level_in_class("Wu Jen") != slot_level
        {
            return Err(format!("Select the Wu Jen bonus metamagic feat at class level {slot_level} or through its actual historical acquisition frame"));
        }
        if draft
            .abilities
            .iter()
            .any(|(pool, _)| pool.eq_ignore_ascii_case(POOL))
        {
            return Err("The Wu Jen first-level bonus feat is already selected".into());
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
                .ok_or("Initial Wu Jen acquisition frame unavailable")?;
            if history.recorded_through < acquired
                || history.events.iter().any(|event| {
                    matches!(
                        event.action,
                        pcgen_core::build::Acquisition::WuJenBonusMetamagic { .. }
                    )
                })
            {
                return Err("Record history through the first Wu Jen frame and retain any existing bonus metamagic event".into());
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
                .ok_or("Validated bonus feat disappeared")?;
            let definition = self
                .pack()
                .entities
                .iter()
                .find(|entity| entity.name.eq_ignore_ascii_case(&feat))
                .ok_or("Validated feat definition disappeared")?;
            let repeatable = self
                .pack()
                .abilities
                .get(&definition.id.key)
                .is_some_and(|ability| ability.multi == Some(true));
            if !repeatable && crate::effects::ability_matches_draft(self.pack(), draft, definition)
            {
                return Err("This nonrepeatable feat was already acquired elsewhere; historical bonus selection cannot duplicate a later acquisition".into());
            }
            let mut updated = draft.clone();
            updated
                .build_history
                .as_mut()
                .ok_or("History disappeared")?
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
                .ok_or("Revision overflow")?;
            return Ok(updated);
        }
        let feat = self
            .pack()
            .entities
            .iter()
            .find(|feat| {
                feat.name.eq_ignore_ascii_case(name) || feat.id.key.eq_ignore_ascii_case(name)
            })
            .ok_or("Unknown bonus metamagic feat")?;
        if !feat
            .type_tags
            .iter()
            .any(|tag| tag.eq_ignore_ascii_case("Metamagic"))
        {
            return Err("Wu Jen's first-level bonus feat must be a metamagic feat".into());
        }
        let state = self.apply_effects(draft);
        if !state.diagnostics.is_empty() {
            return Err(state.diagnostics.join("; "));
        }
        let repeatable = self
            .pack()
            .abilities
            .get(&feat.id.key)
            .is_some_and(|ability| ability.multi == Some(true));
        if !repeatable && crate::effects::ability_matches_draft(self.pack(), draft, feat) {
            return Err("This nonrepeatable metamagic feat is already possessed".into());
        }
        if feat.requirements.iter().any(|requirement| {
            crate::effects::predicate_result(Some(requirement), draft, &state) != Some(true)
        }) {
            return Err("Wu Jen bonus metamagic prerequisites must be met at acquisition".into());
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
            .ok_or("Revision overflow")?;
        Ok(updated)
    }
    pub fn wu_jen_mastery_save_delta(
        &self,
        draft: &CharacterDraft,
        target: &str,
        spell: &str,
        origin: &pcgen_core::class_play::EffectOrigin,
        save: SaveKind,
    ) -> Result<i32, String> {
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
            return Err("Elemental Mastery save context unavailable".into());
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
            .ok_or("Elemental Mastery save unavailable")?
            .checked_sub(
                before
                    .saves
                    .get(key)
                    .copied()
                    .ok_or("Baseline conditional save unavailable")?,
            )
            .ok_or("Elemental Mastery save delta overflow".into())
    }
    pub fn select_wu_jen_elemental_mastery(
        &self,
        draft: &CharacterDraft,
        element: WuJenElement,
    ) -> Result<CharacterDraft, String> {
        if draft.level_in_class("Wu Jen") < 6 {
            return Err("Elemental Mastery requires Wu Jen 6".into());
        }
        if draft.wu_jen_elemental_mastery.is_some() {
            return Err("Wu Jen Elemental Mastery is already selected".into());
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
                .ok_or("Elemental Mastery's Wu Jen level-6 acquisition frame is unavailable")?;
            let history = updated
                .build_history
                .as_mut()
                .ok_or("Acquisition history disappeared")?;
            if history.recorded_through < acquired
                || history.events.iter().any(|event| {
                    matches!(
                        event.action,
                        pcgen_core::build::Acquisition::WuJenElementalMastery { .. }
                    )
                })
            {
                return Err("Record history through the acquisition frame and retain the existing permanent mastery event".into());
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
            .ok_or("Revision overflow")?;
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
    ) -> Result<CharacterDraft, String> {
        if draft.level_in_class("Wu Jen") == 0
            || draft.build_history.is_none() && draft.level_in_class("Wu Jen") != 1
        {
            return Err("Select the initial taboo at Wu Jen level 1 or through its actual historical acquisition frame".into());
        }
        if draft.wu_jen_taboos.contains_key(&1) {
            return Err("The initial Wu Jen taboo is already selected".into());
        }
        let taboo = taboo.trim();
        if taboo.is_empty() || taboo.len() > 1000 {
            return Err("Describe the initial Wu Jen taboo in at most 1000 bytes".into());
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
            return Err("This taboo is already recorded".into());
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
                .ok_or("Initial Wu Jen acquisition frame unavailable")?;
            let history = updated
                .build_history
                .as_mut()
                .ok_or("History disappeared")?;
            if history.recorded_through < acquired
                || history.events.iter().any(|event| {
                    matches!(
                        event.action,
                        pcgen_core::build::Acquisition::WuJenInitialTaboo { .. }
                    )
                })
            {
                return Err("Record history through the initial Wu Jen frame and preserve any existing initial taboo event".into());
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
            .ok_or("Revision overflow")?;
        Ok(updated)
    }
    pub fn record_wu_jen_taboo_breach(
        &self,
        draft: &CharacterDraft,
        event: &str,
        taboo_level: u32,
        source: &str,
        violation_confirmed: bool,
    ) -> Result<crate::class_play::PlayResult, String> {
        if draft.level_in_class("Wu Jen") == 0 || !violation_confirmed {
            return Err("Confirm an actual violation by a Wu Jen".into());
        }
        if event.trim().is_empty()
            || event.len() > 200
            || source.trim().is_empty()
            || source.len() > 1000
        {
            return Err("Identify the taboo violation event and adjudication source".into());
        }
        if draft
            .class_play
            .arcane
            .wu_jen_taboo_breaches
            .contains_key(event)
        {
            return Err("This taboo violation is already recorded".into());
        }
        let taboo = draft
            .wu_jen_taboos
            .get(&taboo_level)
            .filter(|taboo| !taboo.trim().is_empty())
            .ok_or("Select a recorded taboo that was actually violated")?;
        if taboo_level > draft.level_in_class("Wu Jen") {
            return Err("The violated taboo is not yet acquired".into());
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
        crate::feature_resolution::finish(state,true,vec![format!("Wu Jen taboo violated: {taboo}. Further spellcasting is unavailable for the remainder of the day; existing effects are not dispelled. Source: {source}")])
    }
    pub(crate) fn require_wu_jen_taboo_spellcasting(
        &self,
        draft: &CharacterDraft,
    ) -> Result<(), String> {
        if draft
            .class_play
            .arcane
            .wu_jen_taboo_breaches
            .values()
            .any(|breach| breach.cleared_at.is_none())
        {
            return Err("A recorded Wu Jen taboo violation prevents further spellcasting today; no action, preparation or slot was spent".into());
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
    ) -> Result<crate::class_play::PlayResult, String> {
        let record = draft
            .extra_wu_jen_spell_secrets
            .get(&slot)
            .ok_or("Unknown extra spell secret taboo")?;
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
            return Err("Confirm a new actual violation of an acquired extra spell secret taboo with event identity and adjudication source".into());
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
        crate::feature_resolution::finish(state,true,vec![format!("Extra Spell Secret taboo {slot} violated: {}. Further spellcasting is barred for the rest of the day. Source: {source}",record.taboo)])
    }
    pub(crate) fn wu_jen_secret_modifications(
        &self,
        draft: &CharacterDraft,
        track: &str,
        spell: &str,
    ) -> Result<Vec<SpellRule>, String> {
        if !track.eq_ignore_ascii_case("Wu Jen") {
            return Ok(vec![]);
        }
        let mut result = vec![];
        let mut taboos = std::collections::BTreeSet::new();
        if let Some(initial) = draft.wu_jen_taboos.get(&1) {
            let initial = initial.trim();
            if initial.is_empty() || initial.len() > 1000 {
                return Err("The recorded initial Wu Jen taboo is invalid".into());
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
                return Err("Invalid or unacquired Wu Jen Spell Secret record".into());
            }
            let taboo = draft
                .wu_jen_taboos
                .get(level)
                .map(|taboo| taboo.trim())
                .filter(|taboo| !taboo.is_empty() && taboo.len() <= 1000)
                .ok_or("Each acquired Spell Secret requires its recorded additional taboo")?;
            if !taboos.insert(taboo.to_ascii_lowercase()) {
                return Err("Spell Secrets require distinct additional taboos; an existing taboo cannot pay for another secret".into());
            }
            if secret.spell.eq_ignore_ascii_case(spell) {
                if result.contains(&secret.modification) {
                    return Err("Duplicate Spell Secret modification on the same spell".into());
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
                return Err("Invalid Extra Spell Secret acquisition record".into());
            }
            let taboo = record.taboo.trim();
            if taboo.is_empty() || taboo.len() > 1000 || !taboos.insert(taboo.to_ascii_lowercase())
            {
                return Err(
                    "Each Extra Spell Secret requires a distinct recorded additional taboo".into(),
                );
            }
            if record.secret.spell.eq_ignore_ascii_case(spell) {
                if result.contains(&record.secret.modification) {
                    return Err(
                        "Duplicate permanent modification across class and extra secrets".into(),
                    );
                }
                result.push(record.secret.modification);
            }
        }
        Ok(result)
    }
    pub fn select_wu_jen_spell_secret(
        &self,
        draft: &CharacterDraft,
        class_level: u32,
        spell: &str,
        modification: SpellRule,
        taboo: &str,
    ) -> Result<CharacterDraft, String> {
        if let Some(history) = &draft.build_history {
            if ![3, 9, 12, 15, 18].contains(&class_level)
                || class_level > draft.level_in_class("Wu Jen")
                || draft.wu_jen_spell_secrets.contains_key(&class_level)
            {
                return Err("Choose an acquired, unfilled Wu Jen Spell Secret slot".into());
            }
            let acquired = draft
                .advancement
                .iter()
                .find(|frame| {
                    frame.lanes.iter().any(|lane| {
                        lane.class_id.eq_ignore_ascii_case("Wu Jen")
                            && lane.class_level == class_level
                    })
                })
                .map(|frame| frame.character_level)
                .ok_or("Spell Secret acquisition frame unavailable")?;
            if history.recorded_through < acquired {
                return Err(
                    "Record acquisition inputs through the Spell Secret frame first".into(),
                );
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
            let selected = self.select_wu_jen_spell_secret(
                &historical,
                class_level,
                spell,
                modification,
                taboo,
            )?;
            let secret = selected
                .wu_jen_spell_secrets
                .get(&class_level)
                .ok_or("Validated Spell Secret disappeared")?
                .clone();
            let taboo = selected
                .wu_jen_taboos
                .get(&class_level)
                .ok_or("Validated taboo disappeared")?
                .clone();
            let mut updated = draft.clone();
            updated
                .build_history
                .as_mut()
                .ok_or("History disappeared")?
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
                .ok_or("Revision overflow")?;
            return Ok(updated);
        }
        if ![3, 9, 12, 15, 18].contains(&class_level)
            || draft.level_in_class("Wu Jen") != class_level
        {
            return Err("Select a Spell Secret at the current Wu Jen acquisition level: 3, 9, 12, 15 or 18; level 6 grants Elemental Mastery instead".into());
        }
        if !matches!(
            modification,
            SpellRule::Enlarge | SpellRule::Extend | SpellRule::Still | SpellRule::Silent
        ) {
            return Err("Spell Secret permits only Enlarge, Extend, Still or Silent Spell".into());
        }
        if draft.wu_jen_spell_secrets.contains_key(&class_level) {
            return Err("This Spell Secret is permanent and already selected".into());
        }
        let taboo = taboo.trim();
        if taboo.is_empty() || taboo.len() > 1000 {
            return Err(
                "Learning a Spell Secret requires one additional clearly described taboo".into(),
            );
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
            return Err("This Spell Secret requires an additional taboo, not an existing taboo or an occupied acquisition slot".into());
        }
        let selected = self
            .spell_catalog(draft, "Wu Jen")?
            .into_iter()
            .find(|entry| {
                entry.spell.eq_ignore_ascii_case(spell) && entry.known && !entry.prohibited
            })
            .ok_or("Spell Secret requires a spell currently known as a Wu Jen")?;
        if self
            .wu_jen_secret_modifications(draft, "Wu Jen", &selected.spell)?
            .contains(&modification)
        {
            return Err("The same spell may receive different Spell Secrets, not the same modification twice".into());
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
            .ok_or("Revision overflow")?;
        Ok(updated)
    }
    pub fn require_wu_jen_secret_choice_edit(
        &self,
        before: &CharacterDraft,
        after: &CharacterDraft,
    ) -> Result<(), String> {
        self.require_wu_jen_native_acquisitions(after)?;
        if before.class_play.arcane.wu_jen_taboo_breaches
            != after.class_play.arcane.wu_jen_taboo_breaches
        {
            return Err("Ordinary editing cannot erase or rewrite Wu Jen taboo violations or their day-refresh status; use the native violation and daily refresh operations".into());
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
                    return Err("Ordinary history editing cannot remove, move or replace an acquired Wu Jen mastery, Spell Secret, initial taboo, bonus metamagic or extra-secret event".into());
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
                    return Err("Ordinary editing cannot rewrite completed Wu Jen copying or remove its physical book entry; record book availability separately".into());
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
                return Err("Ordinary editing cannot rewrite completed Wu Jen reconstruction or remove its physical book entry; record book availability separately".into());
            }
        }
        for (slot, record) in &before.creation_bonus_languages {
            if after.creation_bonus_languages.get(slot) != Some(record) {
                return Err("Ordinary editing cannot rewrite a recorded starting bonus-language acquisition".into());
            }
        }
        for (level, record) in &before.wu_jen_book_acquisitions {
            if after.wu_jen_book_acquisitions.get(level) != Some(record) {
                return Err(
                    "Ordinary editing cannot rewrite a recorded Wu Jen free spellbook acquisition"
                        .into(),
                );
            }
            for name in &record.spells {
                if !after.spells.iter().any(|spell| {
                    spell.name.eq_ignore_ascii_case(name)
                        && spell
                            .class_id
                            .as_deref()
                            .is_some_and(|class| class.eq_ignore_ascii_case("Wu Jen"))
                }) {
                    return Err("Removing an acquired Wu Jen book spell requires a sourced spellbook-loss or history transaction".into());
                }
            }
        }
        for (slot, record) in &before.extra_wu_jen_spell_secrets {
            if after.extra_wu_jen_spell_secrets.get(slot) != Some(record) {
                return Err(
                    "Ordinary editing cannot change an acquired Extra Spell Secret or its taboo"
                        .into(),
                );
            }
            if *slot == 0 || *slot as usize > self.extra_spell_secret_count(after) {
                return Err("Ordinary editing cannot remove the Extra Spell Secret feat supporting a retained permanent binding; a sourced feat/history transition is required".into());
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
                return Err("Ordinary editing cannot remove or replace the acquired Wu Jen bonus metamagic feat".into());
            }
        }
        if before.wu_jen_elemental_mastery.is_some()
            && before.wu_jen_elemental_mastery != after.wu_jen_elemental_mastery
        {
            return Err(
                "Ordinary editing cannot replace an established Wu Jen elemental mastery".into(),
            );
        }
        for (level, taboo) in &before.wu_jen_taboos {
            if after
                .wu_jen_taboos
                .get(level)
                .is_none_or(|new| !new.trim().eq_ignore_ascii_case(taboo.trim()))
            {
                return Err(
                    "Ordinary editing cannot remove or replace an established Wu Jen taboo".into(),
                );
            }
        }
        for (level, secret) in &before.wu_jen_spell_secrets {
            if after.wu_jen_spell_secrets.get(level) != Some(secret) {
                return Err("An acquired Wu Jen Spell Secret cannot be removed or changed by ordinary editing".into());
            }
        }
        Ok(())
    }
    /// Acquisition prerequisites are rules of the write transaction, not an
    /// endorsement from a build audit or from the final character snapshot.
    pub(crate) fn require_wu_jen_native_acquisitions(
        &self,
        draft: &CharacterDraft,
    ) -> Result<(), String> {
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
                return Err(
                    "Native Wu Jen acquisition extends beyond declared recorded history".into(),
                );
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
                        return Err("Extra-secret acquisition level/ordinal is invalid".into());
                    }
                    let sources = self.extra_spell_secret_history_sources(draft)?;
                    let source = *sources
                        .get((*slot - 1) as usize)
                        .ok_or("The bound Extra Spell Secret feat source is no longer acquired")?;
                    if source >= index || history.events[source].level != event.level {
                        return Err("Extra secret must retain its actual supporting feat acquisition and order".into());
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
                return Err(format!("Wu Jen acquisition requires the actual class-level-{required} advancement frame"));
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
                        .ok_or("Validated historical book record disappeared")?;
                    let additions = &selected.spells[before.spells.len()..];
                    if expected != record || additions != spells.as_slice() {
                        return Err("Historical free-book payload does not match native spell quota, levels, cantrips or acquisition Intelligence".into());
                    }
                    Ok(selected)
                }
                _ => continue,
            };
            result.map_err(|error| {
                format!(
                    "Wu Jen acquisition at character level {}, event {}: {error}",
                    event.level,
                    index + 1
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
    ) -> Result<crate::class_play::PlayResult, String> {
        if draft.level_in_class("Wu Jen") == 0 {
            return Err("Watchful Spirit requires a Wu Jen level".into());
        }
        if !immediate_before_order_known
            || !(1..=20).contains(&original)
            || !(1..=20).contains(&reroll)
        {
            return Err("Supply both initiative d20 rolls and confirm immediate use before initiative order is known".into());
        }
        if event.trim().is_empty()
            || event.len() > 200
            || source.trim().is_empty()
            || source.len() > 1000
        {
            return Err("Identify the original initiative event and its timing source".into());
        }
        if draft
            .class_play
            .arcane
            .watchful_spirit_initiative
            .contains_key(event)
        {
            return Err("Watchful Spirit already rerolled this initiative event".into());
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
            return Err("Watchful Spirit combined with an already spent Fate initiative bonus needs explicit selected-die ordering support".into());
        }
        if native.is_some_and(|check| {
            check.die != original || check.seconds != draft.class_play.scene.encounter.seconds
        }) {
            return Err(
                "Use the original native initiative die immediately at its recorded encounter time"
                    .into(),
            );
        }
        let snapshot = self.evaluate(draft);
        if !snapshot.is_available() {
            return Err(snapshot.diagnostics.join("; "));
        }
        let guardian = self.pack().entities.iter().any(|feat| {
            (feat.name.eq_ignore_ascii_case("Guardian Spirit")
                || feat.id.key.eq_ignore_ascii_case("guardian_spirit"))
                && crate::effects::ability_matches_draft(self.pack(), draft, feat)
        });
        let limit = if guardian { 2 } else { 1 };
        let mut state = draft.class_play.clone();
        let used = state
            .scene
            .resources
            .daily
            .get("watchful_spirit_initiative")
            .copied()
            .unwrap_or(0);
        if used >= limit {
            return Err("No Watchful Spirit initiative rerolls remain today".into());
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
        crate::feature_resolution::finish(state,true,vec![format!("Watchful Spirit initiative {event}: keep {selected} from {original}/{reroll}, modifier {:+}, total {total}; daily use {}/{limit}. No turn action spent. Original-check timing confirmed by: {source}",modifier,used+1)])
    }
    /// PHB II p.7: an acquired Beguiler Advanced Learning spell is permanent.
    pub fn require_beguiler_learning_choice_edit(
        &self,
        before: &CharacterDraft,
        after: &CharacterDraft,
    ) -> Result<(), String> {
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
            let old = before
                .choices
                .get(&key)
                .ok_or("Original acquired Beguiler spell unavailable")?;
            if after
                .choices
                .get(&key)
                .is_none_or(|new| !new.trim().eq_ignore_ascii_case(old.trim()))
            {
                return Err(format!("Beguiler Advanced Learning at class level {level} permanently adds {old}; ordinary editing cannot remove or replace it"));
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
    ) -> Result<(), String> {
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
                return Err(format!("Warmage Advanced Learning at class level {acquired} permanently adds {old}; ordinary editing cannot remove or replace that selection"));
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
pub(crate) fn validate_class_choices(
    pack: &CompiledRulePack,
    pack_index: &crate::effects::PackEffectIndex,
    d: &CharacterDraft,
) -> Vec<String> {
    let mut errors = vec![];
    errors.extend(crate::rogue_strike::lurk_learning_errors(d));
    if let Err(error) = crate::favored_soul::validate_resistance_choices(d) {
        errors.push(error);
    }
    if d.warlock_energy_resistance
        .is_some_and(|choices| !crate::warlock::valid_energy_choices(&choices))
    {
        errors.push("Warlock energy resistance requires two different types: acid, cold, electricity, fire or sonic".into());
    }
    if crate::magic::has_battle_caster(pack, d)
        && !crate::engine::effective_class_levels(pack, d)
            .iter()
            .any(|level| {
                crate::magic::base_armored_casting_rank(pack, &level.class_id, level.level) > 0
            })
    {
        errors.push("Battle Caster requires an existing class ability to ignore arcane spell failure from armor; armor proficiency alone does not qualify".into());
    }
    for level in crate::engine::effective_class_levels(pack, d) {
        if let Some(m) = crate::magic::class_magic_with_index(pack, pack_index, &level.class_id) {
            for rule in m.choices.iter().filter(|r| r.at_level <= level.level) {
                let chosen = d
                    .choices
                    .get(&rule.key)
                    .and_then(|v| rule.options.iter().find(|o| &o.value == v));
                match chosen {
                    None => errors.push(format!("{}: choose {}", level.class_id, rule.label)),
                    Some(o)
                        if !o.alignments.is_empty()
                            && !o
                                .alignments
                                .iter()
                                .any(|a| a.eq_ignore_ascii_case(&d.alignment))
                        // Ex-Dragon Shaman is a playable class-standing state,
                        // not malformed data that invalidates unrelated classes.
                        && !level.class_id.eq_ignore_ascii_case("Dragon Shaman") =>
                    {
                        errors.push(format!("{}: alignment incompatible with {}; class powers unavailable until its required restoration",level.class_id,o.value));
                    }
                    _ => {}
                }
            }
        }
    }
    errors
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
/// Returns selected additional spells only after validating their acquisition level.
pub(crate) fn learned_spells(
    pack: &CompiledRulePack,
    pack_index: &crate::effects::PackEffectIndex,
    draft: &CharacterDraft,
    track: &str,
) -> Result<Vec<(String, u32)>, String> {
    let mut result = vec![];
    for class in crate::engine::effective_class_levels(pack, draft) {
        if !class.class_id.eq_ignore_ascii_case(track) {
            continue;
        }
        let Some(m) = crate::magic::class_magic_with_index(pack, pack_index, track) else {
            continue;
        };
        let Some(learning) = &m.advanced_learning else {
            continue;
        };
        for level in &learning.levels {
            let key = format!("{track}.AdvancedLearning.{level}");
            let Some(name) = draft.choices.get(&key) else {
                continue;
            };
            if *level > class.level {
                return Err(format!(
                    "Advanced Learning at level {level} is not acquired"
                ));
            }
            let spell = pack
                .spells
                .values()
                .find(|s| s.name.eq_ignore_ascii_case(name.trim()))
                .ok_or_else(|| format!("Unknown Advanced Learning spell: {name}"))?;
            if spell
                .class_levels
                .keys()
                .any(|id| id.eq_ignore_ascii_case(track))
            {
                return Err(
                    "Advanced Learning must add a spell outside the existing class list".into(),
                );
            }
            let wizard_level = spell
                .class_levels
                .iter()
                .filter(|(id, _)| {
                    learning
                        .lists
                        .iter()
                        .any(|list| list.eq_ignore_ascii_case(id))
                })
                .map(|(_, n)| *n)
                .min()
                .ok_or("Advanced Learning spell is not on an eligible source list")?;
            if !learning
                .schools
                .iter()
                .any(|school| school.eq_ignore_ascii_case(&spell.school))
            {
                return Err(format!(
                    "Advanced Learning requires one of these schools: {}",
                    learning.schools.join(", ")
                ));
            }
            let acquired = draft
                .advancement
                .iter()
                .position(|f| {
                    f.lanes
                        .iter()
                        .any(|l| l.class_id.eq_ignore_ascii_case(track) && l.class_level == *level)
                })
                .ok_or("Advanced Learning acquisition frame is unavailable")?;
            let mut before = draft.clone();
            before.advancement.truncate(acquired + 1);
            let mut errors = vec![];
            let progression = crate::magic::casting_levels(pack, &before, &mut errors);
            if !errors.is_empty() {
                return Err(errors.join("; "));
            }
            let cl = progression
                .get(track)
                .ok_or("Learning casting progression unavailable")?;
            let definition = pack
                .classes
                .values()
                .find(|c| c.id.eq_ignore_ascii_case(track))
                .ok_or("Learning class unavailable")?;
            let maximum = definition
                .spell_slots
                .get(cl)
                .and_then(|r| r.len().checked_sub(1))
                .ok_or("Learning spell levels unavailable")?;
            if wizard_level as usize > maximum {
                return Err(format!(
                    "{name} exceeds the spell level known when Advanced Learning was acquired"
                ));
            }
            if result.iter().any(|(n, _)| n == &spell.name) {
                return Err("Advanced Learning cannot add the same spell twice".into());
            }
            result.push((spell.name.clone(), wizard_level));
        }
    }
    Ok(result)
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

#[derive(Debug, Clone, Serialize)]
pub struct SuddenReplacement {
    pub pool: String,
    pub class_id: String,
    pub class_level: u32,
    pub character_level: u32,
    pub granted_feat: String,
    pub available: bool,
    pub selected: Option<String>,
}
pub(crate) fn sudden_pool(class: &str, level: u32) -> String {
    format!("{}_sudden_{level}", class.to_lowercase().replace(' ', "_"))
}
fn same_feat(a: &str, b: &str) -> bool {
    a.trim().to_ascii_lowercase().replace(' ', "_")
        == b.trim().to_ascii_lowercase().replace(' ', "_")
}
fn selected_level(
    pack: &CompiledRulePack,
    draft: &CharacterDraft,
    pool: &str,
    name: &str,
) -> Option<u32> {
    for class in &pack.entities {
        if let Some(m) = &class.metadata.class_magic {
            for g in &m.sudden_grants {
                if pool.eq_ignore_ascii_case(&sudden_pool(&class.name, g.level)) {
                    return draft
                        .advancement
                        .iter()
                        .find(|f| {
                            f.lanes.iter().any(|l| {
                                l.class_id.eq_ignore_ascii_case(&class.name)
                                    && l.class_level == g.level
                            })
                        })
                        .map(|f| f.character_level);
                }
            }
        }
    }
    draft
        .feat_acquired_at
        .iter()
        .find(|(n, _)| same_feat(n, name))
        .map(|(_, n)| *n)
}
pub(crate) fn sudden_slots(
    pack: &CompiledRulePack,
    pack_index: &crate::effects::PackEffectIndex,
    draft: &CharacterDraft,
) -> Result<Vec<SuddenReplacement>, String> {
    let mut slots = vec![];
    for class in crate::engine::effective_class_levels(pack, draft) {
        let Some(m) = crate::magic::class_magic_with_index(pack, pack_index, &class.class_id)
        else {
            continue;
        };
        for grant in m.sudden_grants.iter().filter(|g| g.level <= class.level) {
            let at = draft
                .advancement
                .iter()
                .find(|f| {
                    f.lanes.iter().any(|l| {
                        l.class_id.eq_ignore_ascii_case(&class.class_id)
                            && l.class_level == grant.level
                    })
                })
                .ok_or("Sudden grant acquisition frame unavailable")?
                .character_level;
            let pool = sudden_pool(&class.class_id, grant.level);
            let prior: Vec<_> = draft
                .abilities
                .iter()
                .filter(|(_, n)| same_feat(n, &grant.feat))
                .collect();
            let mut available = false;
            for (source, name) in prior {
                let acquired=selected_level(pack,draft,source,name).ok_or_else(||format!("Record when {name} was acquired before resolving its duplicate class grant"))?;
                if acquired == 0 || acquired >= at {
                    return Err(format!("{name} must have been acquired before character level {at}; it cannot be selected again after its automatic grant"));
                }
                available = true;
            }
            let selected: Vec<_> = draft
                .abilities
                .iter()
                .filter(|(p, _)| p.eq_ignore_ascii_case(&pool))
                .map(|(_, n)| n.clone())
                .collect();
            if selected.len() > 1 || (!available && !selected.is_empty()) {
                return Err(format!(
                    "{pool}: no replacement slot available for this selection"
                ));
            }
            if let Some(name) = selected.first() {
                let feat = pack
                    .entities
                    .iter()
                    .find(|e| {
                        e.name.eq_ignore_ascii_case(name) || e.id.key.eq_ignore_ascii_case(name)
                    })
                    .ok_or_else(|| format!("Unknown replacement feat {name}"))?;
                if !feat
                    .type_tags
                    .iter()
                    .any(|t| t.eq_ignore_ascii_case("Metamagic"))
                {
                    return Err(format!("{name} is not a metamagic feat"));
                }
                if same_feat(name, &grant.feat) {
                    return Err("Select a different metamagic feat for the replacement".into());
                }
                if draft.abilities.iter().any(|(p, n)| {
                    !p.eq_ignore_ascii_case(&pool)
                        && same_feat(n, name)
                        && selected_level(pack, draft, p, n).is_some_and(|l| l <= at)
                }) && !pack
                    .abilities
                    .get(&feat.id.key)
                    .is_some_and(|a| a.multi == Some(true))
                {
                    return Err(format!("{name} is already possessed"));
                }
            }
            slots.push(SuddenReplacement {
                pool,
                class_id: class.class_id.clone(),
                class_level: grant.level,
                character_level: at,
                granted_feat: grant.feat.clone(),
                available,
                selected: selected.first().cloned(),
            });
        }
    }
    Ok(slots)
}
impl Engine {
    /// CAr p.14 grants a replacement feat, not a freely reselectable daily option.
    /// Only an established legal selection is protected; correcting an invalid
    /// imported draft must not turn its editor text into an acquired feat.
    pub fn require_warmage_sudden_choice_edit(
        &self,
        before: &CharacterDraft,
        after: &CharacterDraft,
    ) -> Result<(), String> {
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
            let Ok(slots) = sudden_slots(self.pack(), self.effect_index(), &acquired) else {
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
        let retained = sudden_slots(self.pack(), self.effect_index(), after)?;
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
                return Err(format!("Ordinary editing cannot remove or replace the acquired Warmage bonus feat {name} at class level {}; a sourced feat/history transition is required",slot.class_level));
            }
        }
        Ok(())
    }
    pub fn sudden_replacements(
        &self,
        draft: &CharacterDraft,
    ) -> Result<Vec<SuddenReplacement>, String> {
        sudden_slots(self.pack(), self.effect_index(), draft)
    }
}
pub(crate) fn validate_replacements(
    pack: &CompiledRulePack,
    pack_index: &crate::effects::PackEffectIndex,
    draft: &CharacterDraft,
) -> Result<(), String> {
    for slot in sudden_slots(pack, pack_index, draft)? {
        let Some(name) = slot.selected else {
            continue;
        };
        let mut before = draft.clone();
        before
            .advancement
            .retain(|f| f.character_level <= slot.character_level);
        before.abilities.retain(|(pool, name)| {
            !pool.eq_ignore_ascii_case(&slot.pool)
                && selected_level(pack, draft, pool, name)
                    .is_some_and(|at| at <= slot.character_level)
        });
        let state = crate::effects::apply_effects_with_index(pack, &before, pack_index);
        if !state.diagnostics.is_empty() {
            return Err(state.diagnostics.join("; "));
        }
        let feat = pack
            .entities
            .iter()
            .find(|e| e.name.eq_ignore_ascii_case(&name) || e.id.key.eq_ignore_ascii_case(&name))
            .ok_or("Replacement feat unavailable")?;
        if feat
            .requirements
            .iter()
            .any(|p| crate::effects::predicate_result(Some(p), &before, &state) != Some(true))
        {
            return Err(format!("{name}: prerequisites not established at character level {}; record prerequisite feat acquisition levels",slot.character_level));
        }
    }
    Ok(())
}

pub(crate) fn validate_sudden_feats(
    pack: &CompiledRulePack,
    pack_index: &crate::effects::PackEffectIndex,
    draft: &CharacterDraft,
) -> Result<(), String> {
    for (pool, name) in &draft.abilities {
        let Some(feat) = pack.entities.iter().find(|e| {
            e.metadata.sudden_rule.is_some()
                && (e.name.eq_ignore_ascii_case(name) || e.id.key.eq_ignore_ascii_case(name))
        }) else {
            continue;
        };
        let mut before = draft.clone();
        if let Some(at) = selected_level(pack, draft, pool, name) {
            if at == 0 || at > draft.total_level() {
                return Err(format!("Invalid acquisition level for {name}"));
            }
            before.advancement.retain(|f| f.character_level <= at);
            before.abilities.retain(|(p, n)| {
                !same_feat(n, name)
                    && selected_level(pack, draft, p, n).is_some_and(|level| level <= at)
            });
        } else {
            before.abilities.retain(|(_, n)| !same_feat(n, name));
        }
        let state = crate::effects::apply_effects_with_index(pack, &before, pack_index);
        if !state.diagnostics.is_empty() {
            return Err(state.diagnostics.join("; "));
        }
        if feat
            .requirements
            .iter()
            .any(|p| crate::effects::predicate_result(Some(p), &before, &state) != Some(true))
        {
            return Err(format!(
                "{name}: prerequisites are unmet or unavailable before selection"
            ));
        }
    }
    Ok(())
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

#[derive(Debug, Serialize)]
pub struct ResolvedClassFeature {
    pub classification: Option<pcgen_core::magic::ClassAbilityClassification>,
    pub class_id: String,
    pub name: String,
    pub values: std::collections::BTreeMap<String, i32>,
    pub daily_uses: Option<u32>,
    pub resolution: Option<pcgen_core::magic::FeatureResolution>,
}
pub(crate) fn resolve_feature_values(
    pack: &CompiledRulePack,
    d: &CharacterDraft,
    stats: &std::collections::BTreeMap<String, i32>,
) -> Result<Vec<ResolvedClassFeature>, String> {
    let mut out = vec![];
    for l in crate::engine::effective_class_levels(pack, d) {
        if l.class_id.eq_ignore_ascii_case("Dragon Shaman")
            && !crate::dragon_aura::compatible_totem(pack, d)
        {
            continue;
        }
        let Some(m) = crate::magic::class_magic(pack, &l.class_id) else {
            continue;
        };
        if l.class_id.eq_ignore_ascii_case("Spellthief") && l.level > 0 {
            out.push(ResolvedClassFeature {
                classification: None,
                class_id: l.class_id.clone(),
                name: "Sneak Attack".into(),
                values: std::collections::BTreeMap::from([(
                    "dice".into(),
                    crate::spellthief::sneak_attack_dice(d) as i32,
                )]),
                daily_uses: None,
                resolution: None,
            });
        }
        if l.class_id.eq_ignore_ascii_case("Bard")
            && d.class_play.bard.bardic_knack_source.is_some()
            && d.level_in_class("Bard") > 0
        {
            out.push(ResolvedClassFeature {
                classification: None,
                class_id: l.class_id.clone(),
                name: "Bardic Knack".into(),
                values: std::collections::BTreeMap::from([(
                    "substitute_ranks".into(),
                    d.level_in_class("Bard").div_ceil(2) as i32,
                )]),
                daily_uses: None,
                resolution: None,
            });
        }
        if l.class_id.eq_ignore_ascii_case("Hexblade")
            && d.class_play.companions.dark_companion.is_some()
            && d.level_in_class("Hexblade") >= 4
        {
            out.push(ResolvedClassFeature {
                classification: None,
                class_id: l.class_id.clone(),
                name: "Dark Companion".into(),
                values: std::collections::BTreeMap::from([(
                    "spell_level".into(),
                    (d.level_in_class("Hexblade") / 4) as i32,
                )]),
                daily_uses: None,
                resolution: None,
            });
        }
        if l.class_id.eq_ignore_ascii_case("Cleric") {
            if d.class_play.divine.cleric_war_weapon.is_some() {
                let grant = crate::cleric_war::active_grant(d);
                out.push(ResolvedClassFeature {
                    classification: None,
                    class_id: l.class_id.clone(),
                    name: "War Domain Favored Weapon".into(),
                    values: std::collections::BTreeMap::from([
                        ("source_active".into(), if grant.is_some() { 1 } else { 0 }),
                        (
                            "martial_proficiency_granted".into(),
                            if grant.is_some_and(|record| record.martial_feat.is_some()) {
                                1
                            } else {
                                0
                            },
                        ),
                    ]),
                    daily_uses: None,
                    resolution: None,
                });
            }
            if let Some(choice) = &d.class_play.divine.spontaneous_domain_casting {
                out.push(ResolvedClassFeature {
                    classification: None,
                    class_id: l.class_id.clone(),
                    name: "Spontaneous Domain Casting".into(),
                    values: std::collections::BTreeMap::from([(
                        "selected_domain_accessible".into(),
                        if d.domains
                            .iter()
                            .any(|domain| domain.eq_ignore_ascii_case(&choice.domain))
                        {
                            1
                        } else {
                            0
                        },
                    )]),
                    daily_uses: None,
                    resolution: None,
                });
            }
        }
        let mut vars = std::collections::HashMap::from([(
            "CLASSLEVEL".into(),
            (l.level as i32 - crate::necromancy::negative_levels(&d.class_play, "self")).max(0),
        )]);
        for (key, score) in stats {
            vars.insert(key.clone(), (score - 10).div_euclid(2));
        }
        for f in m.feature_values.iter().filter(|f| f.at_level <= l.level) {
            if l.class_id.eq_ignore_ascii_case("Bard")
                && d.class_play.bard.bardic_knack_source.is_some()
                && f.name.eq_ignore_ascii_case("Bardic Knowledge")
            {
                continue;
            }
            if l.class_id.eq_ignore_ascii_case("Hexblade")
                && d.class_play.companions.dark_companion.is_some()
                && f.name.eq_ignore_ascii_case("Familiar")
            {
                continue;
            }
            if l.class_id.eq_ignore_ascii_case("Favored Soul")
                && d.class_play.divine.favored_soul_deitys_favor.is_some()
                && matches!(
                    f.name.as_str(),
                    "Deity's Weapon Focus" | "Deity's Weapon Specialization"
                )
            {
                continue;
            }

            let eval = |formula: &str| {
                pcgen_formula::Formula::parse(formula)
                    .and_then(|f| f.eval_i32(&vars))
                    .map_err(|e| format!("{} / {} / {formula}: {e}", l.class_id, f.name))
            };
            let values = f
                .values
                .iter()
                .map(|(k, v)| eval(v).map(|n| (k.clone(), n)))
                .collect::<Result<_, _>>()?;
            let daily_uses = f
                .daily_uses
                .as_ref()
                .map(|n| {
                    eval(n).and_then(|n| {
                        u32::try_from(n).map_err(|_| "Negative resource allowance".into())
                    })
                })
                .transpose()?;
            out.push(ResolvedClassFeature {
                classification: f.classification.clone(),
                class_id: l.class_id.clone(),
                name: f.name.clone(),
                values,
                daily_uses,
                resolution: f.resolution.clone(),
            });
        }
    }
    Ok(out)
}
impl Engine {
    pub fn class_feature_values(
        &self,
        d: &CharacterDraft,
    ) -> Result<Vec<ResolvedClassFeature>, String> {
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(snapshot.diagnostics.join("; "));
        }
        resolve_feature_values(self.pack(), d, &snapshot.stats)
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
    ) -> Result<crate::class_play::PlayResult, String> {
        if d.level_in_class("Cleric") == 0
            || source.trim().is_empty()
            || source.len() > 1000
            || d.class_play.divine.spontaneous_domain_casting.is_some()
        {
            return Err("Select Spontaneous Domain Casting at Cleric 1 with its actual acquisition source; an existing permanent choice cannot be overwritten".into());
        }
        if d.level_in_class("Cleric") > 1 && !historical {
            return Err(
                "Confirm actual Cleric-1 selection; this does not grant later-level retraining"
                    .into(),
            );
        }
        let selected = d
            .domains
            .iter()
            .find(|name| name.eq_ignore_ascii_case(domain.trim()))
            .ok_or("Choose one of the character's selected domains, not an offered deity domain")?;
        if !self
            .pack()
            .domains
            .keys()
            .any(|name| name.eq_ignore_ascii_case(selected))
        {
            return Err("The selected domain is not available in the active native catalog".into());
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
        crate::feature_resolution::finish(state,true,vec![format!("Spontaneous Domain Casting selected for {selected}. This records the permanent replacement choice; native conversion and additional domain preparation use their own operations and current implementation boundaries. No spell or resource granted. Source: {source}")])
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
    ) -> Result<crate::class_play::PlayResult, String> {
        if !actual
            || d.level_in_class("Cleric") == 0
            || source.trim().is_empty()
            || source.len() > 1000
        {
            return Err(
                "Record the actual current Cleric preparation-slot provenance and source".into(),
            );
        }
        let definition = self
            .pack()
            .spells
            .values()
            .find(|s| {
                s.id.eq_ignore_ascii_case(spell.trim()) || s.name.eq_ignore_ascii_case(spell.trim())
            })
            .ok_or("Choose a native spell with current Cleric preparations")?;
        let copies = d.prepared_copies("Cleric", &definition.name)?;
        if copies == 0 || ordinary.checked_add(domain) != Some(copies) || copies > 10000 {
            return Err("Ordinary and domain copies must exactly partition the current positive prepared count")?;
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
            return Err("Record slot provenance before spending any copy; aggregate expenditure does not identify which slot was consumed")?;
        }
        if d.class_play
            .divine
            .cleric_preparation_kinds
            .contains_key(&key)
        {
            return Err("Current preparation provenance already recorded; do not overwrite its actual slot origins")?;
        }
        let level = definition
            .class_levels
            .iter()
            .find(|(class, _)| class.eq_ignore_ascii_case("Cleric"))
            .map(|(_, level)| *level)
            .ok_or("Domain-only preparations need their own native domain-list level identity")?;
        if domain > 1 {
            return Err("This ordinary-list preparation record supports at most one domain copy of a spell; reconcile exceptional domain capacity separately")?;
        }
        let existing = d
            .class_play
            .divine
            .cleric_preparation_kinds
            .values()
            .filter(|record| record.level == level)
            .try_fold(0u32, |sum, record| sum.checked_add(record.domain))
            .ok_or("Domain preparation count overflow")?;
        if domain > 0 && (level == 0 || existing.checked_add(domain).is_none_or(|count| count > 1))
        {
            return Err("The standard Cleric has one additional domain preparation per nonzero spell level across all spells, not one per domain or spell")?;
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
        crate::feature_resolution::finish(state,true,vec![format!("Current Cleric {} preparations classified: {ordinary} ordinary, {domain} domain, total {copies}. No preparation or slot granted; this source record alone does not execute spontaneous conversion. Source: {source}",definition.name)])
    }
}
