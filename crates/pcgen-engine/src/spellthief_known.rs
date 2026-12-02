//! CAd Tables 1-3/1-4 and own-spell replacement at class levels 12/15/18.
use crate::{CharacterDraft, Engine};
impl Engine {
    pub fn learn_spellthief_spell(
        &self,
        d: &CharacterDraft,
        name: &str,
        replace: Option<&str>,
        at_level_acquisition: bool,
    ) -> Result<CharacterDraft, String> {
        self.learn_spellthief_spell_at_list_level(d, name, replace, at_level_acquisition, None)
    }
    pub fn learn_spellthief_spell_at_list_level(
        &self,
        d: &CharacterDraft,
        name: &str,
        replace: Option<&str>,
        at_level_acquisition: bool,
        list_level: Option<u32>,
    ) -> Result<CharacterDraft, String> {
        if d.spellthief_substitutions
            .contains(&pcgen_core::spelltheft::SpellthiefSubstitution::Spellskill)
        {
            return Err(
                "Spellskill replaces native Spellthief spells known; stolen spells remain separate"
                    .into(),
            );
        }
        if d.build_history.is_some() {
            return Err("Record historical spell choices through advancement history before using current-level acquisition".into());
        }
        let class_level = d.level_in_class("Spellthief");
        let trickster = d
            .spellthief_substitutions
            .contains(&pcgen_core::spelltheft::SpellthiefSubstitution::Trickster);
        let first = if trickster { 1 } else { 4 };
        let highest_supported = if trickster { 6 } else { 4 };
        if class_level < first || !at_level_acquisition {
            return Err(format!("Select own Spellthief spells at class-level acquisition, beginning at class level {first}"));
        }
        let mut catalog_draft = d.clone();
        if let Some(selected) = list_level {
            if !trickster {
                return Err("Explicit combined-list level selection requires Trickster".into());
            }
            let base = self.spell_catalog(d, "Spellthief")?;
            let baseline = base
                .iter()
                .find(|entry| entry.spell.eq_ignore_ascii_case(name) && !entry.prohibited)
                .ok_or("Spell is outside the combined Trickster lists")?;
            // The catalog validates the proposed stored level against both
            // direct lists and school-restricted baseline list-access rules.
            catalog_draft
                .spells
                .push(pcgen_core::character::DraftSpell {
                    name: baseline.spell.clone(),
                    level: selected,
                    class_id: Some("Spellthief".into()),
                    times_memorized: 0,
                    book: None,
                });
        }
        let catalog = self.spell_catalog(&catalog_draft, "Spellthief")?;
        let candidate = catalog
            .iter()
            .find(|spell| spell.spell.eq_ignore_ascii_case(name) && !spell.prohibited)
            .ok_or("Spell is outside the currently accessible Spellthief list")?;
        if !trickster && candidate.level == 0 || candidate.level > highest_supported {
            return Err("Spell level is outside this Spellthief casting progression".into());
        }
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(snapshot.diagnostics.join("; "));
        }
        let charisma = *snapshot.stats.get("CHA").ok_or("Charisma unavailable")?;
        let charisma_modifier = (charisma - 10).div_euclid(2);
        // Dragon 353 p.85 imports the Bard capacities, including acquired
        // levels with zero base slots but Charisma bonus slots. The native
        // snapshot stores base slots separately from ability bonus slots.
        // Known capacity distinguishes an acquired zero entry from padding
        // for a spell level this progression has not reached yet.
        let castable_level = |level: u32| {
            let key = format!("Spellthief|{level}");
            charisma >= 10 + level as i32
                && snapshot.known_limits.get(&key).copied().unwrap_or(0) > 0
                && snapshot
                    .spell_slots
                    .get(&key)
                    .is_some_and(|base| *base > 0 || level > 0 && charisma_modifier >= level as i32)
        };
        if !castable_level(candidate.level) {
            return Err("This spell level requires sufficient Charisma and a daily slot, including a bonus slot at a zero-base-slot entry level".into());
        }
        let own = |spell: &pcgen_core::character::DraftSpell| {
            spell
                .class_id
                .as_deref()
                .is_some_and(|class| class.eq_ignore_ascii_case("Spellthief"))
        };
        if d.spells
            .iter()
            .any(|spell| own(spell) && spell.name.eq_ignore_ascii_case(&candidate.spell))
        {
            return Err("This Spellthief spell is already known".into());
        }
        let mut updated = d.clone();
        if let Some(old) = replace {
            // The article changes daily/known tables, not the separate CAd
            // replacement rule. Do not import Bard replacement milestones.
            if ![12, 15, 18].contains(&class_level)
                || d.spellthief_replacements.contains_key(&class_level)
            {
                return Err(
                    "Spellthief replacement is available once at class levels 12, 15 and 18 only"
                        .into(),
                );
            }
            let index = d
                .spells
                .iter()
                .position(|spell| own(spell) && spell.name.eq_ignore_ascii_case(old))
                .ok_or("Replacement must lose an actually known Spellthief spell")?;
            let old = &d.spells[index];
            let highest = (0..=highest_supported)
                .filter(|level| castable_level(*level))
                .max()
                .unwrap_or(0);
            if old.level != candidate.level || candidate.level + 2 > highest {
                return Err("Replacement must have the same spell level and be at least two levels below the highest Spellthief spell currently castable".into());
            }
            updated.spells.remove(index);
            updated.spellthief_replacements.insert(
                class_level,
                pcgen_core::spelltheft::SpellthiefReplacement {
                    old_spell: old.name.clone(),
                    new_spell: candidate.spell.clone(),
                    level: candidate.level,
                },
            );
        } else {
            let count = d
                .spells
                .iter()
                .filter(|spell| own(spell) && spell.level == candidate.level)
                .count();
            let limit = snapshot
                .known_limits
                .get(&format!("Spellthief|{}", candidate.level))
                .copied()
                .unwrap_or(0);
            if count >= limit as usize {
                return Err("This level's printed Spellthief spells-known capacity is full".into());
            }
        }
        updated.spells.push(pcgen_core::character::DraftSpell {
            name: candidate.spell.clone(),
            level: candidate.level,
            class_id: Some("Spellthief".into()),
            times_memorized: 0,
            book: None,
        });
        updated.class_play.revision = updated
            .class_play
            .revision
            .checked_add(1)
            .ok_or("Revision overflow")?;
        Ok(updated)
    }
}
