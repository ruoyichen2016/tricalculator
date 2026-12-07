//! CAr Table 1-1 and p.7: chronological invocation learning and same/lower-grade replacement.
use crate::{CharacterDraft, Engine, EngineError, EngineResult};
use pcgen_core::warlock::*;
use std::collections::BTreeSet;

fn canonical(
    pack: &pcgen_core::CompiledRulePack,
    name: &str,
) -> EngineResult<(String, InvocationGrade)> {
    let trimmed = name.trim();
    if !pack.invocations.is_empty() {
        if let Some(def) = pack.invocations.values().find(|inv| {
            inv.id.eq_ignore_ascii_case(trimmed) || inv.name.eq_ignore_ascii_case(trimmed)
        }) {
            return Ok((def.name.clone(), def.grade));
        }
        return Err(EngineError::invalid_input(
            "Unknown invocation in rule pack",
        ));
    }
    invocation_catalog()
        .into_iter()
        .find(|(entry, _)| entry.eq_ignore_ascii_case(trimmed))
        .map(|(entry, grade)| (entry.to_owned(), grade))
        .ok_or_else(|| EngineError::invalid_input("Unknown Complete Arcane invocation"))
}

fn grade_limit_for_warlock(pack: &pcgen_core::CompiledRulePack, level: u32) -> InvocationGrade {
    crate::magic::class_magic(pack, "Warlock")
        .and_then(|m| m.invocations.as_ref())
        .and_then(|inv| inv.max_grade_by_level.get(&level.to_string()).copied())
        .unwrap_or_else(|| invocation_grade_limit(level))
}

fn apply(
    pack: &pcgen_core::CompiledRulePack,
    known: &mut BTreeSet<String>,
    level: u32,
    choice: &InvocationAcquisition,
) -> EngineResult<()> {
    let (learned, grade) = canonical(pack, &choice.learned)?;
    if grade > grade_limit_for_warlock(pack, level) || known.contains(&learned) {
        return Err(EngineError::rule_failure(
            "Invocation must be new and within the grade available at acquisition",
        ));
    }
    if let Some(replacement) = &choice.replacement {
        let (old, old_grade) = canonical(pack, &replacement.old)?;
        let (new, new_grade) = canonical(pack, &replacement.new)?;
        if !known.contains(&old)
            || old == new
            || new == learned
            || known.contains(&new)
            || new_grade > old_grade
        {
            return Err(EngineError::rule_failure(
                "Replace one previously known invocation with a different unknown invocation of the same or a lower grade",
            ));
        }
        known.remove(&old);
        known.insert(new);
    }
    known.insert(learned);
    Ok(())
}

impl Engine {
    pub fn available_invocations(&self, class_id: Option<&str>) -> Vec<&InvocationDefinition> {
        self.pack()
            .invocations
            .values()
            .filter(|inv| {
                class_id.is_none_or(|cid| {
                    inv.classes.is_empty()
                        || inv.classes.iter().any(|c| c.eq_ignore_ascii_case(cid))
                })
            })
            .collect()
    }

    pub fn warlock_known_invocations(&self, d: &CharacterDraft) -> EngineResult<Vec<String>> {
        let mut known = BTreeSet::new();
        let level = d.level_in_class("Warlock");
        for (index, (acquired, choice)) in d.warlock_invocations.iter().enumerate() {
            if INVOCATION_LEVELS.get(index) != Some(acquired) || *acquired > level {
                return Err(EngineError::rule_failure(
                    "Invocation history must follow acquired Warlock learning levels without gaps",
                ));
            }
            apply(self.pack(), &mut known, *acquired, choice)?;
        }
        Ok(known.into_iter().collect())
    }

    pub fn learn_warlock_invocation(
        &self,
        d: &CharacterDraft,
        name: &str,
        replacement: Option<InvocationReplacement>,
    ) -> EngineResult<CharacterDraft> {
        if d.build_history.is_some() {
            return Err(EngineError::not_implemented(
                "Invocation acquisition through materialized advancement history is not yet supported",
            ));
        }
        let known = self.warlock_known_invocations(d)?;
        let acquired = *INVOCATION_LEVELS
            .get(d.warlock_invocations.len())
            .ok_or_else(|| {
                EngineError::rule_failure(
                    "All twenty-level base Warlock invocation choices are already recorded",
                )
            })?;
        if acquired > d.level_in_class("Warlock") {
            return Err(EngineError::rule_failure(
                "Acquire the next Warlock invocation learning level first",
            ));
        }
        let choice = InvocationAcquisition {
            learned: canonical(self.pack(), name)?.0,
            replacement: replacement
                .map(|replacement| -> EngineResult<InvocationReplacement> {
                    Ok(InvocationReplacement {
                        old: canonical(self.pack(), &replacement.old)?.0,
                        new: canonical(self.pack(), &replacement.new)?.0,
                    })
                })
                .transpose()?,
        };
        let mut known: BTreeSet<_> = known.into_iter().collect();
        apply(self.pack(), &mut known, acquired, &choice)?;
        let mut result = d.clone();
        result.warlock_invocations.insert(acquired, choice);
        result.class_play.revision = result
            .class_play
            .revision
            .checked_add(1)
            .ok_or_else(|| EngineError::overflow("Revision overflow"))?;
        Ok(result)
    }
}
