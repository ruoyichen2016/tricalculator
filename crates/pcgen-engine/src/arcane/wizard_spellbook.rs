//! PHB Wizard initial spellbook, using native catalog identities.
use crate::{CharacterDraft, Engine};
impl Engine {
    pub fn acquire_wizard_initial_book(
        &self,
        input: &CharacterDraft,
        book: &str,
        selected: &[String],
        source: &str,
        actual: bool,
    ) -> Result<CharacterDraft, String> {
        let mut d = input.materialized()?;
        d.build_history = input.build_history.clone();
        if !actual
            || d.level_in_class("Wizard") != 1
            || d.class_play.arcane.wizard_initial_book.is_some()
            || book.trim().is_empty()
            || book.len() > 200
            || source.trim().is_empty()
            || source.len() > 1000
        {
            return Err("Record one actual initial Wizard-1 spellbook and its source; later or replacement books need their own workflow".into());
        }
        if !d.advancement.iter().any(|frame| {
            frame.character_level == d.total_level()
                && frame.lanes.iter().any(|lane| {
                    lane.class_id.eq_ignore_ascii_case("Wizard") && lane.class_level == 1
                })
        }) {
            return Err("Initial book acquisition must occur in the actual Wizard-1 frame".into());
        }
        if d.spells.iter().any(|spell| {
            spell
                .class_id
                .as_deref()
                .is_some_and(|class| class.eq_ignore_ascii_case("Wizard"))
        }) {
            return Err("Reconcile existing Wizard spell entries before initial native book acquisition; they cannot create another free book grant".into());
        }
        if d.class_play.arcane.wizard_specialization.is_none() {
            return Err("Record the actual Wizard-1 generalist/specialist choice before initial book acquisition".into());
        }
        let snapshot = self.evaluate(&d);
        if !snapshot.is_available() {
            return Err(snapshot.diagnostics.join("; "));
        }
        let intelligence = *snapshot
            .stats
            .get("INT")
            .ok_or("Intelligence unavailable")?;
        if intelligence < 11 {
            return Err("Learning the initial first-level spells requires Intelligence 11".into());
        }
        let required = 3 + ((intelligence - 10).div_euclid(2).max(0) as usize);
        if selected.len() != required {
            return Err(format!("Choose exactly {required} distinct first-level Wizard spells for this actual initial Intelligence"));
        }
        let catalog = self.spell_catalog(&d, "Wizard")?;
        let mut spells = Vec::new();
        let mut names = std::collections::BTreeSet::new();
        for spell in catalog
            .iter()
            .filter(|spell| spell.level == 0 && !spell.prohibited)
        {
            if names.insert(spell.spell.to_ascii_lowercase()) {
                spells.push(pcgen_core::DraftSpell {
                    name: spell.spell.clone(),
                    level: 0,
                    class_id: Some("Wizard".into()),
                    times_memorized: 0,
                    book: Some(book.trim().into()),
                });
            }
        }
        if spells.is_empty() {
            return Err("Native cantrip definitions are unavailable; do not record an incomplete initial book as complete".into());
        }
        for name in selected {
            let spell = catalog
                .iter()
                .find(|spell| {
                    spell.spell.eq_ignore_ascii_case(name.trim())
                        && spell.level == 1
                        && !spell.prohibited
                })
                .ok_or("Choose only accessible native first-level Wizard spells")?;
            if !names.insert(spell.spell.to_ascii_lowercase()) {
                return Err("Initial book spell choices must be distinct".into());
            }
            spells.push(pcgen_core::DraftSpell {
                name: spell.spell.clone(),
                level: 1,
                class_id: Some("Wizard".into()),
                times_memorized: 0,
                book: Some(book.trim().into()),
            });
        }
        if spells.len() > 100 {
            return Err("This initial standard spellbook exceeds its one-hundred-page capacity; exceptional books require separate source integration".into());
        }
        let record = pcgen_core::class_play::WizardInitialBook {
            book: book.trim().into(),
            intelligence,
            spells: spells.clone(),
            source: source.trim().into(),
            seconds: d.class_play.scene.encounter.seconds,
        };
        d.class_play.arcane.wizard_initial_book = Some(record.clone());
        let level = d.total_level();
        if let Some(history) = d.build_history.as_mut() {
            if history.recorded_through < level {
                return Err(
                    "Record build history through actual Wizard-1 acquisition first".into(),
                );
            }
            let at = history.events.partition_point(|event| event.level <= level);
            history.events.insert(
                at,
                pcgen_core::build::BuildEvent {
                    level,
                    action: pcgen_core::build::Acquisition::WizardInitialBook { record },
                },
            );
            d.refresh_build_projection()?;
        } else {
            d.spells.extend(spells);
        }
        d.class_play.revision = d
            .class_play
            .revision
            .checked_add(1)
            .ok_or("Revision overflow")?;
        Ok(d)
    }
    pub fn require_wizard_book_history_edit(
        &self,
        before: &CharacterDraft,
        after: &CharacterDraft,
    ) -> Result<(), String> {
        if before.class_play.arcane.wizard_initial_book
            != after.class_play.arcane.wizard_initial_book
            || before.class_play.arcane.wizard_level_books
                != after.class_play.arcane.wizard_level_books
            || before.class_play.arcane.wizard_specialization
                != after.class_play.arcane.wizard_specialization
        {
            return Err(
                "Use native Wizard book acquisition rather than rewriting its original grant"
                    .into(),
            );
        }
        Ok(())
    }
}

impl Engine {
    pub fn acquire_wizard_level_book_spells(
        &self,
        input: &CharacterDraft,
        book: &str,
        selected: &[String],
        source: &str,
        actual: bool,
    ) -> Result<CharacterDraft, String> {
        let mut d = input.materialized()?;
        d.build_history = input.build_history.clone();
        let level = d.level_in_class("Wizard");
        if !actual
            || level < 2
            || selected.len() != 2
            || d.class_play.arcane.wizard_level_books.contains_key(&level)
            || book.trim().is_empty()
            || book.len() > 200
            || source.trim().is_empty()
            || source.len() > 1000
        {
            return Err("Record two distinct actual new Wizard-level spells once, with the accessible receiving book and acquisition source".into());
        }
        if !d.advancement.iter().any(|frame| {
            frame.character_level == d.total_level()
                && frame.lanes.iter().any(|lane| {
                    lane.class_id.eq_ignore_ascii_case("Wizard") && lane.class_level == level
                })
        }) {
            return Err(
                "Free Wizard book spells belong to the actual new Wizard-level frame".into(),
            );
        }
        let snapshot = self.evaluate(&d);
        if !snapshot.is_available() {
            return Err(snapshot.diagnostics.join("; "));
        }
        let intelligence = *snapshot
            .stats
            .get("INT")
            .ok_or("Intelligence unavailable")?;
        let class = self
            .pack()
            .classes
            .values()
            .find(|class| class.id.eq_ignore_ascii_case("Wizard"))
            .ok_or("Native Wizard definition unavailable")?;
        let slots = class
            .spell_slots
            .get(&level)
            .ok_or("Native Wizard-level spell progression unavailable")?;
        let highest = slots
            .iter()
            .enumerate()
            .filter(|(n, count)| **count > 0 && intelligence >= 10 + *n as i32)
            .map(|(n, _)| n as u32)
            .max()
            .ok_or("No Wizard spell level currently learnable")?;
        let catalog = self.spell_catalog(&d, "Wizard")?;
        let mut spells = Vec::new();
        let mut names = std::collections::BTreeSet::new();
        let own = |spell: &pcgen_core::DraftSpell| {
            spell
                .class_id
                .as_deref()
                .is_some_and(|class| class.eq_ignore_ascii_case("Wizard"))
        };
        for name in selected {
            let spell=catalog.iter().find(|spell|spell.spell.eq_ignore_ascii_case(name.trim()) && !spell.prohibited && spell.level<=highest && slots.get(spell.level as usize).is_some_and(|count|*count>0) && intelligence>=10+spell.level as i32).ok_or("Choose an accessible spell castable from the actual new Wizard level and Intelligence")?;
            if !names.insert(spell.spell.to_ascii_lowercase())
                || d.spells
                    .iter()
                    .any(|old| own(old) && old.name.eq_ignore_ascii_case(&spell.spell))
            {
                return Err("Free Wizard choices must be distinct newly learned spells; copying an already known spell is a separate operation".into());
            }
            spells.push(pcgen_core::DraftSpell {
                name: spell.spell.clone(),
                level: spell.level,
                class_id: Some("Wizard".into()),
                times_memorized: 0,
                book: Some(book.trim().into()),
            });
        }
        if let Some(school) = crate::wizard_specialization::choices(&d)?.0 {
            if !spells.iter().any(|spell| {
                self.pack().spells.values().any(|definition| {
                    definition.name.eq_ignore_ascii_case(&spell.name)
                        && definition.school.eq_ignore_ascii_case(&school)
                })
            }) {
                return Err("At least one of the two free level-up spells must belong to the Wizard specialty school".into());
            }
        }
        let used = d
            .spells
            .iter()
            .filter(|spell| {
                own(spell)
                    && spell
                        .book
                        .as_deref()
                        .is_some_and(|old| old.trim().eq_ignore_ascii_case(book.trim()))
            })
            .try_fold(0u32, |sum, spell| {
                sum.checked_add(spell.level.max(1))
                    .ok_or("Book page total overflow")
            })?;
        let added = spells.iter().map(|spell| spell.level.max(1)).sum::<u32>();
        if used.checked_add(added).is_none_or(|pages| pages > 100) {
            return Err("Actual standard receiving book lacks sufficient pages; another physical book requires its own identity".into());
        }
        let record = pcgen_core::class_play::WizardLevelBook {
            class_level: level,
            book: book.trim().into(),
            intelligence,
            highest_castable: highest,
            spells: spells.clone(),
            source: source.trim().into(),
            seconds: d.class_play.scene.encounter.seconds,
        };
        d.class_play
            .arcane
            .wizard_level_books
            .insert(level, record.clone());
        let character_level = d.total_level();
        if let Some(history) = d.build_history.as_mut() {
            if history.recorded_through < character_level {
                return Err("Record history through the actual Wizard-level frame first".into());
            }
            let at = history
                .events
                .partition_point(|event| event.level <= character_level);
            history.events.insert(
                at,
                pcgen_core::build::BuildEvent {
                    level: character_level,
                    action: pcgen_core::build::Acquisition::WizardLevelBook { record },
                },
            );
            d.refresh_build_projection()?;
        } else {
            d.spells.extend(spells);
        }
        d.class_play.revision = d
            .class_play
            .revision
            .checked_add(1)
            .ok_or("Revision overflow")?;
        Ok(d)
    }
}
