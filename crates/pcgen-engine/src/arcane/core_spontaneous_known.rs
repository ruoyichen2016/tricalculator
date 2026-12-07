//! PHB Bard/Sorcerer spontaneous known-spell acquisition and milestone exchanges.
use crate::{CharacterDraft, Engine, EngineError, EngineResult};

fn append_spontaneous_acquisition_history(
    result: &mut CharacterDraft,
    acquisition: pcgen_core::class_play::CoreSpontaneousAcquisition,
) -> EngineResult<()> {
    result
        .class_play
        .arcane
        .core_spontaneous_acquisitions
        .push(acquisition);
    let character_level = result.total_level();
    let index = u32::try_from(result.class_play.arcane.core_spontaneous_acquisitions.len() - 1)
        .map_err(|_| EngineError::overflow("Acquisition index overflow"))?;
    let record = result
        .class_play
        .arcane
        .core_spontaneous_acquisitions
        .last()
        .ok_or_else(|| EngineError::rule_failure("Acquisition disappeared"))?
        .clone();
    if let Some(history) = result.build_history.as_mut() {
        if history.recorded_through < character_level {
            return Err(EngineError::missing_evidence(
                "Record build history through the current level before this actual spell acquisition",
            ));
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
        result
            .refresh_build_projection()
            .map_err(EngineError::from_legacy)?;
    }
    result.class_play.revision = result
        .class_play
        .revision
        .checked_add(1)
        .ok_or_else(|| EngineError::overflow("Revision overflow"))?;
    Ok(())
}

struct SpontaneousReplacementCtx<'a> {
    class: &'a str,
    level: u32,
    candidate_level: u32,
    highest: u32,
    count: usize,
    limit: usize,
}

fn resolve_spontaneous_replacement(
    d: &CharacterDraft,
    result: &mut CharacterDraft,
    old_name: &str,
    ctx: SpontaneousReplacementCtx<'_>,
) -> EngineResult<String> {
    let SpontaneousReplacementCtx {
        class,
        level,
        candidate_level,
        highest,
        count,
        limit,
    } = ctx;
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
                entry.class_id == class && entry.class_level == level && entry.replaced.is_some()
            })
    {
        return Err(EngineError::rule_failure(
            "Only one exchange is permitted at each actual class replacement milestone",
        ));
    }
    let index = d
        .spells
        .iter()
        .position(|spell| {
            spell
                .class_id
                .as_deref()
                .is_some_and(|track| track.eq_ignore_ascii_case(class))
                && spell.name.eq_ignore_ascii_case(old_name)
        })
        .ok_or_else(|| {
            EngineError::invalid_input("Replace an actually known spell on this same class track")
        })?;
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
        return Err(EngineError::rule_failure(
            "This spell was acquired at the current class-level choice; the milestone exchange requires a previously known spell, not a new choice from the same acquisition",
        ));
    }
    if old.level != candidate_level || candidate_level + 2 > highest || count > limit {
        return Err(EngineError::rule_failure(
            "Retain spell level, remain two levels below the highest class spell castable, and reconcile any exceeded known-spell quota",
        ));
    }
    let replaced = old.name.clone();
    result.spells.remove(index);
    Ok(replaced)
}

impl Engine {
    pub fn learn_core_spontaneous_spell(
        &self,
        d: &CharacterDraft,
        class: &str,
        name: &str,
        replace: Option<&str>,
        source: &str,
        at_acquisition: bool,
    ) -> EngineResult<CharacterDraft> {
        let mut current = d.materialized().map_err(EngineError::from_legacy)?;
        current.build_history = d.build_history.clone();
        let d = &current;
        let class = if class.eq_ignore_ascii_case("Bard") {
            "Bard"
        } else if class.eq_ignore_ascii_case("Sorcerer") {
            "Sorcerer"
        } else {
            return Err(EngineError::invalid_input(
                "Choose the actual Bard or Sorcerer acquisition track",
            ));
        };
        let level = d.level_in_class(class);
        if !at_acquisition || level == 0 || source.trim().is_empty() || source.len() > 1000 {
            return Err(EngineError::rule_failure(
                "Record a sourced actual class-level known-spell acquisition; past acquisition changes need their own historical correction",
            ));
        }
        if !d.advancement.iter().any(|frame| {
            frame.character_level == d.total_level()
                && frame.lanes.iter().any(|lane| {
                    lane.class_id.eq_ignore_ascii_case(class) && lane.class_level == level
                })
        }) {
            return Err(EngineError::rule_failure(
                "The current character-level frame must actually acquire the selected Bard/Sorcerer class level; a later unrelated level cannot reopen the choice",
            ));
        }
        let catalog = self.spell_catalog_checked(d, class)?;
        let candidate = catalog
            .iter()
            .find(|spell| spell.spell.eq_ignore_ascii_case(name) && !spell.prohibited)
            .ok_or_else(|| {
                EngineError::invalid_input(
                    "Choose a native spell on the currently accessible class list",
                )
            })?;
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(EngineError::missing_evidence(
                snapshot.diagnostics.join("; "),
            ));
        }
        let charisma = *snapshot
            .stats
            .get("CHA")
            .ok_or_else(|| EngineError::missing_evidence("Charisma unavailable"))?;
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
            return Err(EngineError::rule_failure(
                "An acquired known-spell capacity, sufficient Charisma and daily slot capacity are required; zero-base entries require an actual bonus slot",
            ));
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
            return Err(EngineError::rule_failure(
                "This spell is already known on the selected track",
            ));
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
        let replaced = if let Some(old_name) = replace {
            Some(resolve_spontaneous_replacement(
                d,
                &mut result,
                old_name,
                SpontaneousReplacementCtx {
                    class,
                    level,
                    candidate_level: candidate.level,
                    highest,
                    count,
                    limit,
                },
            )?)
        } else if count >= limit {
            return Err(EngineError::rule_failure(
                "The printed known-spell quota at this level is full",
            ));
        } else {
            None
        };
        result.spells.push(pcgen_core::DraftSpell {
            name: candidate.spell.clone(),
            level: candidate.level,
            class_id: Some(class.into()),
            times_memorized: 0,
            book: None,
        });
        append_spontaneous_acquisition_history(
            &mut result,
            pcgen_core::class_play::CoreSpontaneousAcquisition {
                class_id: class.into(),
                class_level: level,
                spell: candidate.spell.clone(),
                spell_level: candidate.level,
                replaced,
                seconds: d.class_play.scene.encounter.seconds,
                source: source.trim().into(),
                charisma: Some(charisma),
                known_limit: Some(
                    u32::try_from(limit)
                        .map_err(|_| EngineError::overflow("Known quota overflow"))?,
                ),
                highest_castable: Some(highest),
            },
        )?;
        Ok(result)
    }

    pub fn require_core_spontaneous_history_edit(
        &self,
        before: &CharacterDraft,
        after: &CharacterDraft,
    ) -> EngineResult<()> {
        if before.class_play.arcane.core_spontaneous_acquisitions
            != after.class_play.arcane.core_spontaneous_acquisitions
        {
            return Err(EngineError::rule_failure(
                "Use actual core spontaneous spell acquisition; ordinary editing cannot reopen spent exchanges or rewrite their source history",
            ));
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
            let before_mat = before.materialized().map_err(EngineError::from_legacy)?;
            let after_mat = after.materialized().map_err(EngineError::from_legacy)?;
            if known(&before_mat) != known(&after_mat) {
                return Err(EngineError::rule_failure(
                    "Use the native Bard/Sorcerer known-spell operation for additions and milestone exchanges; ordinary editing cannot grant, remove or replace these known spells",
                ));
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
                return Err(EngineError::rule_failure(
                    "Use native current-level Bard/Sorcerer learning; ordinary historical editing cannot rewrite core known-spell events, move their acquisition levels or substitute generic Spell events",
                ));
            }
        }
        Ok(())
    }
}
