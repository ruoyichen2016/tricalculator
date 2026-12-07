//! Complete Warrior pp.7–8, Table 1–2: independent spontaneous acquisition.
use crate::{CharacterDraft, Engine, EngineError, EngineResult};

impl Engine {
    pub fn learn_hexblade_spell(
        &self,
        d: &CharacterDraft,
        name: &str,
        replace: Option<&str>,
        at_level_acquisition: bool,
    ) -> EngineResult<CharacterDraft> {
        let level = d.level_in_class("Hexblade");
        if level < 4 || !crate::hexblade::active(d) {
            return Err(EngineError::rule_failure(
                "An active Hexblade of class level 4 or higher is required",
            ));
        }
        if !at_level_acquisition || d.build_history.is_some() {
            return Err(EngineError::missing_evidence(
                "Record this choice at Hexblade level acquisition; historical spell acquisition needs an ordered advancement path",
            ));
        }
        let catalog = self.spell_catalog_checked(d, "Hexblade")?;
        let candidate = catalog
            .iter()
            .find(|entry| entry.spell.eq_ignore_ascii_case(name) && !entry.prohibited)
            .ok_or_else(|| {
                EngineError::invalid_input(
                    "Spell is outside the currently accessible Hexblade list",
                )
            })?;
        if !(1..=4).contains(&candidate.level) {
            return Err(EngineError::invalid_input(
                "Hexblade spells use spell levels 1 through 4",
            ));
        }
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(EngineError::rule_failure(snapshot.diagnostics.join("; ")));
        }
        let charisma = *snapshot
            .stats
            .get("CHA")
            .ok_or_else(|| EngineError::missing_evidence("Charisma unavailable"))?;
        let castable = |spell_level: u32| {
            charisma >= 10 + spell_level as i32
                && snapshot
                    .spell_slots
                    .get(&format!("Hexblade|{spell_level}"))
                    .copied()
                    .unwrap_or(0)
                    > 0
        };
        if !castable(candidate.level) {
            return Err(EngineError::rule_failure(
                "Learning requires sufficient Charisma and an available daily capacity, including the required bonus slot at a zero-base-slot entry level",
            ));
        }
        let own = |spell: &pcgen_core::character::DraftSpell| {
            spell
                .class_id
                .as_deref()
                .is_some_and(|id| id.eq_ignore_ascii_case("Hexblade"))
        };
        if d.spells
            .iter()
            .any(|spell| own(spell) && spell.name.eq_ignore_ascii_case(&candidate.spell))
        {
            return Err(EngineError::rule_failure(
                "This Hexblade spell is already known",
            ));
        }
        let mut result = d.clone();
        if let Some(old_name) = replace {
            if ![12, 15, 18].contains(&level) || d.hexblade_spell_replacements.contains_key(&level)
            {
                return Err(EngineError::rule_failure(
                    "Exchange one Hexblade spell only at class level 12, 15 or 18",
                ));
            }
            let index = d
                .spells
                .iter()
                .position(|spell| own(spell) && spell.name.eq_ignore_ascii_case(old_name))
                .ok_or_else(|| {
                    EngineError::invalid_input("Lose an actually known Hexblade spell")
                })?;
            let old = &d.spells[index];
            let highest = (1..=4)
                .filter(|spell_level| castable(*spell_level))
                .max()
                .unwrap_or(0);
            if old.level != candidate.level || candidate.level + 2 > highest {
                return Err(EngineError::rule_failure(
                    "The exchange must retain spell level and be at least two levels below the highest Hexblade spell currently castable",
                ));
            }
            result.spells.remove(index);
            result.hexblade_spell_replacements.insert(
                level,
                pcgen_core::hexblade::HexbladeSpellReplacement {
                    old_spell: old.name.clone(),
                    new_spell: candidate.spell.clone(),
                    spell_level: candidate.level,
                },
            );
        } else {
            let limit = snapshot
                .known_limits
                .get(&format!("Hexblade|{}", candidate.level))
                .copied()
                .unwrap_or(0);
            if d.spells
                .iter()
                .filter(|spell| own(spell) && spell.level == candidate.level)
                .count()
                >= limit as usize
            {
                return Err(EngineError::rule_failure(
                    "This Hexblade spell level's printed known-spell capacity is full",
                ));
            }
        }
        result.spells.push(pcgen_core::character::DraftSpell {
            name: candidate.spell.clone(),
            level: candidate.level,
            class_id: Some("Hexblade".into()),
            times_memorized: 0,
            book: None,
        });
        result.class_play.revision = result
            .class_play
            .revision
            .checked_add(1)
            .ok_or_else(|| EngineError::overflow("Revision overflow"))?;
        Ok(result)
    }
}
