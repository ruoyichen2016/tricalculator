//! CAr Wu Jen inherits SRD prepared-memory reconstruction and own-book copying.
use crate::{class_play::PlayResult, CharacterDraft, Engine, EngineError, EngineResult};
use pcgen_core::magic::{
    SpellbookInkEvent, SpellbookReconstructionCompletion, SpellbookReconstructionMode as Mode,
    WuJenBookReconstruction as Work,
};

pub(crate) fn work_active(d: &CharacterDraft) -> bool {
    d.class_play.arcane.wu_jen_writings.values().any(|writing| {
        writing
            .studies
            .last()
            .is_some_and(|study| study.result.is_none() && study.abandoned.is_none())
            || writing
                .inscriptions
                .last()
                .is_some_and(|copy| copy.completed.is_none() && copy.abandoned.is_none())
    }) || d
        .class_play
        .arcane
        .wu_jen_book_reconstructions
        .values()
        .any(|copy| copy.completed.is_none() && copy.abandoned.is_none())
}

fn evidence(source: &str) -> EngineResult<()> {
    if source.trim().is_empty() || source.len() > 4000 {
        return Err(EngineError::invalid_input(
            "Record bounded actual source evidence",
        ));
    }
    Ok(())
}

fn terms(mode: &Mode, level: u32) -> EngineResult<(u32, u64, u64)> {
    if level > 9 {
        return Err(EngineError::invalid_input(
            "Unsupported spell level for ordinary book reconstruction",
        ));
    }
    let pages = level.max(1);
    let (cost, time) = match mode {
        Mode::PreparedMemory => (10000, 86400),
        Mode::DuplicateBook { .. } => (5000, 43200),
    };
    Ok((pages, u64::from(pages) * cost, time))
}

fn source_book(mode: &Mode) -> Option<&str> {
    match mode {
        Mode::PreparedMemory => None,
        Mode::DuplicateBook { source_book } => Some(source_book),
    }
}

fn check_source(d: &CharacterDraft, work: &Work) -> EngineResult<()> {
    let known = d.spells.iter().any(|spell| {
        spell.name.eq_ignore_ascii_case(&work.spell.name)
            && spell.level == work.spell.level
            && spell
                .class_id
                .as_deref()
                .is_some_and(|class| class.eq_ignore_ascii_case("Wu Jen"))
            && source_book(&work.mode).is_none_or(|source| {
                spell
                    .book
                    .as_deref()
                    .is_some_and(|book| book.trim().eq_ignore_ascii_case(source))
            })
    });
    if !known {
        return Err(EngineError::missing_evidence(
            "The actual source spell/book entry is no longer recorded",
        ));
    }
    if let Some(source) = source_book(&work.mode) {
        if d.class_play
            .arcane
            .wu_jen_book_access
            .get(&source.to_ascii_lowercase())
            .is_some_and(|book| !book.available)
        {
            return Err(EngineError::rule_failure(
                "The original book must actually be accessible for reduced-cost duplication",
            ));
        }
    }
    Ok(())
}

fn prepared(d: &CharacterDraft, spell: &str) -> EngineResult<(String, u32, u32)> {
    let key = format!("wu jen|{}", spell.to_ascii_lowercase());
    let copies = d
        .prepared_copies("Wu Jen", spell)
        .map_err(EngineError::from_legacy)?;
    let spent = d
        .class_play
        .scene
        .resources
        .prepared_spent
        .get(&key)
        .copied()
        .unwrap_or(0);
    if spent >= copies {
        return Err(EngineError::rule_failure(
            "Record an actual unspent ordinary prepared Wu Jen copy; spellbook knowledge alone is not prepared memory",
        ));
    }
    Ok((key, copies, spent))
}

#[derive(Debug, Clone, Copy)]
pub struct WuJenBookReconstructionRequest<'a> {
    pub id: &'a str,
    pub spell: &'a str,
    pub book: &'a str,
    pub original_book: Option<&'a str>,
    pub source: &'a str,
    pub actual_access: bool,
}

impl Engine {
    pub fn begin_wu_jen_book_reconstruction(
        &self,
        d: &CharacterDraft,
        req: WuJenBookReconstructionRequest<'_>,
    ) -> EngineResult<PlayResult> {
        let WuJenBookReconstructionRequest {
            id,
            spell,
            book,
            original_book,
            source,
            actual_access,
        } = req;
        crate::spellbook_learning::capable(d)?;
        evidence(source)?;
        if !actual_access
            || id.is_empty()
            || id.len() > 200
            || !id
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || b"-_".contains(&byte))
            || d.class_play
                .arcane
                .wu_jen_book_reconstructions
                .contains_key(id)
            || work_active(d)
        {
            return Err(EngineError::invalid_input(
                "Use a unique reconstruction ID with actual source/receiving access and no ongoing book study or writing",
            ));
        }
        let entry = self
            .spell_catalog_checked(d, "Wu Jen")?
            .into_iter()
            .find(|entry| {
                entry.spell.eq_ignore_ascii_case(spell.trim()) && entry.known && !entry.prohibited
            })
            .ok_or_else(|| {
                EngineError::rule_failure(
                    "Select a currently known Wu Jen spell for prepared-memory writing",
                )
            })?;
        let original_book = original_book.map(str::trim).filter(|book| !book.is_empty());
        let mode = if let Some(original) = original_book {
            Mode::DuplicateBook {
                source_book: original.into(),
            }
        } else {
            Mode::PreparedMemory
        };
        let book = book.trim();
        let (used, capacity) = self.wu_jen_book_space(d, book)?;
        if original_book.is_some_and(|original| original.eq_ignore_ascii_case(book))
            || d.spells.iter().any(|spell| {
                spell.name.eq_ignore_ascii_case(&entry.spell)
                    && spell
                        .class_id
                        .as_deref()
                        .is_some_and(|class| class.eq_ignore_ascii_case("Wu Jen"))
                    && spell
                        .book
                        .as_deref()
                        .is_some_and(|old| old.trim().eq_ignore_ascii_case(book))
            })
        {
            return Err(EngineError::rule_failure(
                "Use a distinct physical receiving book without this written spell",
            ));
        }
        if d.class_play
            .arcane
            .wu_jen_book_access
            .get(&book.to_ascii_lowercase())
            .is_some_and(|record| !record.available)
        {
            return Err(EngineError::rule_failure(
                "Establish actual receiving-book access first",
            ));
        }
        let (pages, material_cp, duration) = terms(&mode, entry.level)?;
        if used.checked_add(pages).is_none_or(|total| total > capacity)
            || d.class_play.arcane.spellbook_ink.available_value_cp() < material_cp
        {
            return Err(EngineError::rule_failure(
                "Insufficient unreserved book pages or actual standard writing materials",
            ));
        }
        let (prepared_key, _, _) = prepared(d, &entry.spell)?;
        let started = d.class_play.scene.encounter.seconds;
        let ready = started
            .checked_add(duration)
            .ok_or_else(|| EngineError::overflow("Reconstruction time overflow"))?;
        let work = Work {
            mode,
            spell: pcgen_core::DraftSpell {
                name: entry.spell,
                level: entry.level,
                class_id: Some("Wu Jen".into()),
                times_memorized: 0,
                book: Some(book.into()),
            },
            started,
            ready,
            pages,
            material_cp,
            prepared_key,
            source: source.trim().into(),
            completed: None,
            abandoned: None,
        };
        check_source(d, &work)?;
        let mut state = d.class_play.clone();
        let remaining_cp = state.arcane.spellbook_ink.available_value_cp() - material_cp;
        state
            .arcane
            .spellbook_ink
            .set_available_value_cp(remaining_cp);
        state.arcane.spellbook_ink.events.insert(
            format!("reconstruct-reserve:{id}"),
            SpellbookInkEvent {
                seconds: started,
                available_change: 0,
                consumed_pages: 0,
                source: source.trim().into(),
                available_change_cp: Some(
                    -i64::try_from(material_cp)
                        .map_err(|_| EngineError::overflow("Material value overflow"))?,
                ),
                consumed_cp: Some(0),
            },
        );
        state
            .arcane
            .wu_jen_book_reconstructions
            .insert(id.into(), work);
        crate::primitives::sla::finish_checked(
            state,
            true,
            vec![format!(
                "Book work {id}: {pages} pages reserved, materials worth {} gp reserved, ready at {ready}. Prepared memory is checked now and consumed once at successful completion; no spell is cast or newly prepared. Source: {source}",
                material_cp / 100
            )],
        )
    }

    fn validate_wu_jen_reconstruction_completion<'a>(
        &self,
        d: &'a CharacterDraft,
        id: &str,
        source: &str,
        actual_work_and_access: bool,
    ) -> EngineResult<(&'a Work, &'a str, u64, String, u32, u32)> {
        crate::spellbook_learning::capable(d)?;
        evidence(source)?;
        let work = d
            .class_play
            .arcane
            .wu_jen_book_reconstructions
            .get(id)
            .filter(|work| work.completed.is_none() && work.abandoned.is_none())
            .ok_or_else(|| EngineError::rule_failure("No ongoing book reconstruction"))?;
        let now = d.class_play.scene.encounter.seconds;
        let (pages, cost, duration) = terms(&work.mode, work.spell.level)?;
        if !actual_work_and_access
            || now < work.ready
            || work.ready
                != work
                    .started
                    .checked_add(duration)
                    .ok_or_else(|| EngineError::overflow("Reconstruction time overflow"))?
            || work.pages != pages
            || work.material_cp != cost
        {
            return Err(EngineError::rule_failure(
                "Complete the actual mode-specific writing time with matching source/page/material records",
            ));
        }
        check_source(d, work)?;
        let book = work
            .spell
            .book
            .as_deref()
            .ok_or_else(|| EngineError::missing_evidence("Receiving book missing"))?;
        let (used, capacity) = self.wu_jen_book_space(d, book)?;
        if used > capacity
            || d.class_play
                .arcane
                .wu_jen_book_access
                .get(&book.to_ascii_lowercase())
                .is_some_and(|record| !record.available)
            || d.spells.iter().any(|spell| {
                spell.name.eq_ignore_ascii_case(&work.spell.name)
                    && spell
                        .class_id
                        .as_deref()
                        .is_some_and(|class| class.eq_ignore_ascii_case("Wu Jen"))
                    && spell
                        .book
                        .as_deref()
                        .is_some_and(|old| old.trim().eq_ignore_ascii_case(book))
            })
        {
            return Err(EngineError::rule_failure(
                "Receiving book is unavailable, over capacity or already contains the spell",
            ));
        }
        let (key, copies, before) = prepared(d, &work.spell.name)?;
        if key != work.prepared_key {
            return Err(EngineError::rule_failure(
                "Prepared memory identity changed",
            ));
        }
        let reservation = d
            .class_play
            .arcane
            .spellbook_ink
            .events
            .get(&format!("reconstruct-reserve:{id}"))
            .ok_or_else(|| EngineError::missing_evidence("Actual materials reservation missing"))?;
        if reservation.seconds != work.started
            || reservation.delta_value_cp()
                != Some(
                    -i64::try_from(cost)
                        .map_err(|_| EngineError::overflow("Material value overflow"))?,
                )
            || reservation.consumed_value_cp() != 0
            || d.class_play
                .arcane
                .spellbook_ink
                .events
                .contains_key(&format!("reconstruct-consume:{id}"))
        {
            return Err(EngineError::rule_failure(
                "Materials reservation is mismatched or already consumed",
            ));
        }
        Ok((work, book, cost, key, copies, before))
    }

    pub fn complete_wu_jen_book_reconstruction(
        &self,
        d: &CharacterDraft,
        id: &str,
        source: &str,
        actual_work_and_access: bool,
    ) -> EngineResult<CharacterDraft> {
        let (work, book, cost, key, copies, before) =
            self.validate_wu_jen_reconstruction_completion(d, id, source, actual_work_and_access)?;
        let now = d.class_play.scene.encounter.seconds;
        let after = before
            .checked_add(1)
            .ok_or_else(|| EngineError::overflow("Prepared expenditure overflow"))?;
        let slot_before = d
            .class_play
            .scene
            .resources
            .slots_spent
            .get("wu jen")
            .and_then(|row| row.get(&work.spell.level))
            .copied()
            .unwrap_or(0);
        let slot_after = slot_before
            .checked_add(1)
            .ok_or_else(|| EngineError::overflow("Slot expenditure overflow"))?;
        let mut updated = d.clone();
        updated
            .class_play
            .scene
            .resources
            .prepared_spent
            .insert(key, after);
        updated
            .class_play
            .scene
            .resources
            .slots_spent
            .entry("wu jen".into())
            .or_default()
            .insert(work.spell.level, slot_after);
        updated.class_play.arcane.spellbook_ink.events.insert(
            format!("reconstruct-consume:{id}"),
            SpellbookInkEvent {
                seconds: now,
                available_change: 0,
                consumed_pages: 0,
                source: source.trim().into(),
                available_change_cp: Some(0),
                consumed_cp: Some(cost),
            },
        );
        updated
            .class_play
            .arcane
            .wu_jen_book_reconstructions
            .get_mut(id)
            .ok_or_else(|| EngineError::rule_failure("Reconstruction disappeared"))?
            .completed = Some(SpellbookReconstructionCompletion {
            seconds: now,
            character_level: d.total_level(),
            prepared_copies: copies,
            prepared_before: before,
            prepared_after: after,
            slot_before,
            slot_after,
            source: source.trim().into(),
        });
        updated
            .class_play
            .arcane
            .wu_jen_book_access
            .entry(book.to_ascii_lowercase())
            .or_insert(pcgen_core::magic::WuJenBookAccess {
                available: true,
                source: source.trim().into(),
                seconds: now,
                capacity: None,
            });
        if let Some(history) = updated.build_history.as_mut() {
            if history.recorded_through < d.total_level() {
                return Err(EngineError::missing_evidence(
                    "Record history through the current character level first",
                ));
            }
            let index = history
                .events
                .partition_point(|event| event.level <= d.total_level());
            history.events.insert(
                index,
                pcgen_core::build::BuildEvent {
                    level: d.total_level(),
                    action: pcgen_core::build::Acquisition::WuJenReconstructedSpell {
                        operation: id.into(),
                        spell: work.spell.clone(),
                        source_book: source_book(&work.mode).map(str::to_owned),
                    },
                },
            );
            updated
                .refresh_build_projection()
                .map_err(EngineError::from_legacy)?;
            self.require_wu_jen_native_acquisitions(&updated)?;
        } else {
            updated.spells.push(work.spell.clone());
        }
        updated.class_play =
            crate::primitives::sla::finish_checked(updated.class_play, true, Vec::new())?.state;
        Ok(updated)
    }

    pub fn abandon_wu_jen_book_reconstruction(
        &self,
        d: &CharacterDraft,
        id: &str,
        consumed_cp: u64,
        spoiled_pages: u32,
        source: &str,
        actual_loss: bool,
    ) -> EngineResult<PlayResult> {
        evidence(source)?;
        let work = d
            .class_play
            .arcane
            .wu_jen_book_reconstructions
            .get(id)
            .filter(|work| work.completed.is_none() && work.abandoned.is_none())
            .ok_or_else(|| EngineError::rule_failure("No ongoing book reconstruction"))?;
        if !actual_loss || consumed_cp > work.material_cp || spoiled_pages > work.pages {
            return Err(EngineError::invalid_input(
                "Record bounded actual materials consumed and physical pages spoiled",
            ));
        }
        let reserve = d
            .class_play
            .arcane
            .spellbook_ink
            .events
            .get(&format!("reconstruct-reserve:{id}"))
            .ok_or_else(|| EngineError::missing_evidence("Material reservation missing"))?;
        if reserve.delta_value_cp()
            != Some(
                -i64::try_from(work.material_cp)
                    .map_err(|_| EngineError::overflow("Material value overflow"))?,
            )
        {
            return Err(EngineError::rule_failure("Material reservation mismatch"));
        }
        let unused = work.material_cp - consumed_cp;
        let mut state = d.class_play.clone();
        let now = state.scene.encounter.seconds;
        let balance = state
            .arcane
            .spellbook_ink
            .available_value_cp()
            .checked_add(unused)
            .ok_or_else(|| EngineError::overflow("Material return overflow"))?;
        state.arcane.spellbook_ink.set_available_value_cp(balance);
        state.arcane.spellbook_ink.events.insert(
            format!("reconstruct-abandon:{id}"),
            SpellbookInkEvent {
                seconds: now,
                available_change: 0,
                consumed_pages: 0,
                source: source.trim().into(),
                available_change_cp: Some(
                    i64::try_from(unused)
                        .map_err(|_| EngineError::overflow("Material value overflow"))?,
                ),
                consumed_cp: Some(consumed_cp),
            },
        );
        state
            .arcane
            .wu_jen_book_reconstructions
            .get_mut(id)
            .ok_or_else(|| EngineError::rule_failure("Reconstruction disappeared"))?
            .abandoned = Some((now, source.trim().into(), consumed_cp, spoiled_pages));
        crate::primitives::sla::finish_checked(
            state,
            true,
            vec![format!(
                "Book work {id} abandoned; actual materials consumed {consumed_cp} cp, unused materials {unused} cp returned, spoiled book pages {spoiled_pages} retained. No prepared copy was consumed by this abandonment and no spell was added. Source: {source}"
            )],
        )
    }

    pub(crate) fn require_wu_jen_reconstruction_event(
        &self,
        d: &CharacterDraft,
        id: &str,
        spell: &pcgen_core::DraftSpell,
        original: Option<&str>,
        level: u32,
    ) -> EngineResult<()> {
        let work = d
            .class_play
            .arcane
            .wu_jen_book_reconstructions
            .get(id)
            .ok_or_else(|| {
                EngineError::missing_evidence("Reconstruction event lacks its native operation")
            })?;
        let completed = work
            .completed
            .as_ref()
            .ok_or_else(|| EngineError::rule_failure("Reconstruction event precedes completion"))?;
        let (pages, cost, duration) = terms(&work.mode, spell.level)?;
        if work.prepared_key != format!("wu jen|{}", spell.name.to_ascii_lowercase())
            || work.source.trim().is_empty()
            || work.abandoned.is_some()
            || work.spell != *spell
            || original != source_book(&work.mode)
            || completed.character_level != level
            || completed.seconds < work.ready
            || work.ready
                != work
                    .started
                    .checked_add(duration)
                    .ok_or_else(|| EngineError::overflow("Reconstruction duration overflow"))?
            || work.pages != pages
            || work.material_cp != cost
            || completed.prepared_before >= completed.prepared_copies
            || completed.prepared_after
                != completed
                    .prepared_before
                    .checked_add(1)
                    .ok_or_else(|| EngineError::overflow("Prepared count overflow"))?
            || completed.slot_after
                != completed
                    .slot_before
                    .checked_add(1)
                    .ok_or_else(|| EngineError::overflow("Slot count overflow"))?
            || completed.source.trim().is_empty()
        {
            return Err(EngineError::rule_failure(
                "Historical reconstruction does not match actual writing, material cost and prepared-copy consumption",
            ));
        }
        let reserve = d
            .class_play
            .arcane
            .spellbook_ink
            .events
            .get(&format!("reconstruct-reserve:{id}"))
            .ok_or_else(|| EngineError::missing_evidence("Reconstruction reserve missing"))?;
        let consume = d
            .class_play
            .arcane
            .spellbook_ink
            .events
            .get(&format!("reconstruct-consume:{id}"))
            .ok_or_else(|| {
                EngineError::missing_evidence("Reconstruction material consumption missing")
            })?;
        if reserve.seconds != work.started
            || reserve.delta_value_cp()
                != Some(
                    -i64::try_from(cost)
                        .map_err(|_| EngineError::overflow("Material value overflow"))?,
                )
            || reserve.consumed_value_cp() != 0
            || consume.seconds != completed.seconds
            || consume.delta_value_cp() != Some(0)
            || consume.consumed_value_cp() != cost
            || consume.source != completed.source
        {
            return Err(EngineError::rule_failure(
                "Reconstruction material events do not match completion",
            ));
        }
        Ok(())
    }
}
