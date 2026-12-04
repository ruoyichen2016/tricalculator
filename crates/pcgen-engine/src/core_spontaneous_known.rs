//! PHB Bard/Sorcerer spontaneous known-spell acquisition and milestone exchanges.
use crate::{CharacterDraft, Engine};
impl Engine {
    pub fn learn_core_spontaneous_spell(
        &self,
        d: &CharacterDraft,
        class: &str,
        name: &str,
        replace: Option<&str>,
        source: &str,
        at_acquisition: bool,
    ) -> Result<CharacterDraft, String> {
        let mut current = d.materialized()?;
        current.build_history = d.build_history.clone();
        let d = &current;
        let class = if class.eq_ignore_ascii_case("Bard") {
            "Bard"
        } else if class.eq_ignore_ascii_case("Sorcerer") {
            "Sorcerer"
        } else {
            return Err("Choose the actual Bard or Sorcerer acquisition track".into());
        };
        let level = d.level_in_class(class);
        if !at_acquisition || level == 0 || source.trim().is_empty() || source.len() > 1000 {
            return Err("Record a sourced actual class-level known-spell acquisition; past acquisition changes need their own historical correction".into());
        }
        if !d.advancement.iter().any(|frame| {
            frame.character_level == d.total_level()
                && frame.lanes.iter().any(|lane| {
                    lane.class_id.eq_ignore_ascii_case(class) && lane.class_level == level
                })
        }) {
            return Err("The current character-level frame must actually acquire the selected Bard/Sorcerer class level; a later unrelated level cannot reopen the choice".into());
        }
        let catalog = self.spell_catalog(d, class)?;
        let candidate = catalog
            .iter()
            .find(|spell| spell.spell.eq_ignore_ascii_case(name) && !spell.prohibited)
            .ok_or("Choose a native spell on the currently accessible class list")?;
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(snapshot.diagnostics.join("; "));
        }
        let charisma = *snapshot.stats.get("CHA").ok_or("Charisma unavailable")?;
        let castable = |n: u32| {
            charisma >= 10 + n as i32
                && snapshot
                    .spell_slots
                    .get(&format!("{class}|{n}"))
                    .copied()
                    .unwrap_or(0)
                    > 0
                && snapshot
                    .known_limits
                    .get(&format!("{class}|{n}"))
                    .copied()
                    .unwrap_or(0)
                    > 0
        };
        if !castable(candidate.level) {
            return Err("An acquired known-spell capacity, sufficient Charisma and daily slot capacity are required; zero-base entries require an actual bonus slot".into());
        }
        let own = |spell: &pcgen_core::DraftSpell| {
            spell
                .class_id
                .as_deref()
                .is_some_and(|track| track.eq_ignore_ascii_case(class))
        };
        if d.spells
            .iter()
            .any(|spell| own(spell) && spell.name.eq_ignore_ascii_case(&candidate.spell))
        {
            return Err("This spell is already known on the selected track".into());
        }
        let limit = snapshot
            .known_limits
            .get(&format!("{class}|{}", candidate.level))
            .copied()
            .unwrap_or(0) as usize;
        let count = d
            .spells
            .iter()
            .filter(|spell| own(spell) && spell.level == candidate.level)
            .count();
        let highest = (0..=9).filter(|n| castable(*n)).max().unwrap_or(0);
        let mut result = d.clone();
        let mut replaced = None;
        if let Some(old_name) = replace {
            let milestone = if class == "Sorcerer" {
                level >= 4 && level % 2 == 0
            } else {
                level >= 5 && (level - 5) % 3 == 0
            };
            if !milestone
                || d.class_play
                    .arcane
                    .core_spontaneous_acquisitions
                    .iter()
                    .any(|entry| {
                        entry.class_id == class
                            && entry.class_level == level
                            && entry.replaced.is_some()
                    })
            {
                return Err(
                    "Only one exchange is permitted at each actual class replacement milestone"
                        .into(),
                );
            }
            let index = d
                .spells
                .iter()
                .position(|spell| own(spell) && spell.name.eq_ignore_ascii_case(old_name))
                .ok_or("Replace an actually known spell on this same class track")?;
            let old = &d.spells[index];
            if d.class_play
                .arcane
                .core_spontaneous_acquisitions
                .iter()
                .any(|entry| {
                    entry.class_id == class
                        && entry.class_level == level
                        && entry.spell.eq_ignore_ascii_case(&old.name)
                })
            {
                return Err("This spell was acquired at the current class-level choice; the milestone exchange requires a previously known spell, not a new choice from the same acquisition".into());
            }
            if old.level != candidate.level || candidate.level + 2 > highest || count > limit {
                return Err("Retain spell level, remain two levels below the highest class spell castable, and reconcile any exceeded known-spell quota".into());
            }
            replaced = Some(old.name.clone());
            result.spells.remove(index);
        } else if count >= limit {
            return Err("The printed known-spell quota at this level is full".into());
        }
        result.spells.push(pcgen_core::DraftSpell {
            name: candidate.spell.clone(),
            level: candidate.level,
            class_id: Some(class.into()),
            times_memorized: 0,
            book: None,
        });
        result.class_play.arcane.core_spontaneous_acquisitions.push(
            pcgen_core::class_play::CoreSpontaneousAcquisition {
                class_id: class.into(),
                class_level: level,
                spell: candidate.spell.clone(),
                spell_level: candidate.level,
                replaced,
                seconds: d.class_play.scene.encounter.seconds,
                source: source.trim().into(),
                charisma: Some(charisma),
                known_limit: Some(u32::try_from(limit).map_err(|_| "Known quota overflow")?),
                highest_castable: Some(highest),
            },
        );
        let character_level = result.total_level();
        let index = u32::try_from(result.class_play.arcane.core_spontaneous_acquisitions.len() - 1)
            .map_err(|_| "Acquisition index overflow")?;
        let record = result
            .class_play
            .arcane
            .core_spontaneous_acquisitions
            .last()
            .ok_or("Acquisition disappeared")?
            .clone();
        if let Some(history) = result.build_history.as_mut() {
            if history.recorded_through < character_level {
                return Err("Record build history through the current level before this actual spell acquisition".into());
            }
            let at = history
                .events
                .partition_point(|event| event.level <= character_level);
            history.events.insert(
                at,
                pcgen_core::build::BuildEvent {
                    level: character_level,
                    action: pcgen_core::build::Acquisition::CoreSpontaneousSpell { index, record },
                },
            );
            result.refresh_build_projection()?;
        }
        result.class_play.revision = result
            .class_play
            .revision
            .checked_add(1)
            .ok_or("Revision overflow")?;
        Ok(result)
    }
    pub fn require_core_spontaneous_history_edit(
        &self,
        before: &CharacterDraft,
        after: &CharacterDraft,
    ) -> Result<(), String> {
        if before.class_play.arcane.core_spontaneous_acquisitions
            != after.class_play.arcane.core_spontaneous_acquisitions
        {
            return Err("Use actual core spontaneous spell acquisition; ordinary editing cannot reopen spent exchanges or rewrite their source history".into());
        }
        if before.build_history.is_none() || after.build_history.is_none() {
            let known = |d: &CharacterDraft| {
                let mut entries = d
                    .spells
                    .iter()
                    .filter_map(|spell| {
                        spell
                            .class_id
                            .as_deref()
                            .filter(|class| {
                                class.eq_ignore_ascii_case("Bard")
                                    || class.eq_ignore_ascii_case("Sorcerer")
                            })
                            .map(|class| {
                                (
                                    class.to_ascii_lowercase(),
                                    spell.name.to_ascii_lowercase(),
                                    spell.level,
                                )
                            })
                    })
                    .collect::<Vec<_>>();
                entries.sort();
                entries
            };
            if known(&before.materialized()?) != known(&after.materialized()?) {
                return Err("Use the native Bard/Sorcerer known-spell operation for additions and milestone exchanges; ordinary editing cannot grant, remove or replace these known spells".into());
            }
        } else {
            let events = |d: &CharacterDraft| {
                d.build_history
                    .as_ref()
                    .map(|history| {
                        history
                            .events
                            .iter()
                            .filter(|event| match &event.action {
                                pcgen_core::build::Acquisition::CoreSpontaneousSpell { .. } => true,
                                pcgen_core::build::Acquisition::Spell { spell } => {
                                    spell.class_id.as_deref().is_some_and(|class| {
                                        class.eq_ignore_ascii_case("Bard")
                                            || class.eq_ignore_ascii_case("Sorcerer")
                                    })
                                }
                                _ => false,
                            })
                            .cloned()
                            .collect::<Vec<_>>()
                    })
                    .unwrap_or_default()
            };
            if events(before) != events(after) {
                return Err("Use native current-level Bard/Sorcerer learning; ordinary historical editing cannot rewrite core known-spell events, move their acquisition levels or substitute generic Spell events".into());
            }
        }
        Ok(())
    }
}
