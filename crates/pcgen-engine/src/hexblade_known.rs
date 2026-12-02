//! Complete Warrior pp.7–8, Table 1–2: independent spontaneous acquisition.
use crate::{CharacterDraft, Engine};

impl Engine {
    pub fn learn_hexblade_spell(
        &self,
        d: &CharacterDraft,
        name: &str,
        replace: Option<&str>,
        at_level_acquisition: bool,
    ) -> Result<CharacterDraft, String> {
        let level = d.level_in_class("Hexblade");
        if level < 4 || !crate::hexblade::active(d) {
            return Err("An active Hexblade of class level 4 or higher is required".into());
        }
        if !at_level_acquisition || d.build_history.is_some() {
            return Err("Record this choice at Hexblade level acquisition; historical spell acquisition needs an ordered advancement path".into());
        }
        let catalog = self.spell_catalog(d, "Hexblade")?;
        let candidate = catalog
            .iter()
            .find(|entry| entry.spell.eq_ignore_ascii_case(name) && !entry.prohibited)
            .ok_or("Spell is outside the currently accessible Hexblade list")?;
        if !(1..=4).contains(&candidate.level) {
            return Err("Hexblade spells use spell levels 1 through 4".into());
        }
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(snapshot.diagnostics.join("; "));
        }
        let charisma = *snapshot.stats.get("CHA").ok_or("Charisma unavailable")?;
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
            return Err("Learning requires sufficient Charisma and an available daily capacity, including the required bonus slot at a zero-base-slot entry level".into());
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
            return Err("This Hexblade spell is already known".into());
        }
        let mut result = d.clone();
        if let Some(old_name) = replace {
            if ![12, 15, 18].contains(&level) || d.hexblade_spell_replacements.contains_key(&level)
            {
                return Err("Exchange one Hexblade spell only at class level 12, 15 or 18".into());
            }
            let index = d
                .spells
                .iter()
                .position(|spell| own(spell) && spell.name.eq_ignore_ascii_case(old_name))
                .ok_or("Lose an actually known Hexblade spell")?;
            let old = &d.spells[index];
            let highest = (1..=4)
                .filter(|spell_level| castable(*spell_level))
                .max()
                .unwrap_or(0);
            if old.level != candidate.level || candidate.level + 2 > highest {
                return Err("The exchange must retain spell level and be at least two levels below the highest Hexblade spell currently castable".into());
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
                return Err(
                    "This Hexblade spell level's printed known-spell capacity is full".into(),
                );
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
            .ok_or("Revision overflow")?;
        Ok(result)
    }
}
