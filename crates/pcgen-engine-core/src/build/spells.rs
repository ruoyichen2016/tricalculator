//! Spell-list eligibility and spontaneous/limited-known spell quota auditing.

use super::decision;
use crate::{CharacterDraft, Engine};
use pcgen_core::{build::*, CastingType, ClassDefinition, DraftSpell};
use std::collections::BTreeSet;

impl Engine {
    /// Collect spells granted outside the base `spells_known` table (e.g., class
    /// domain spells on a spontaneous track or Advanced Learning / Expanded Knowledge).
    fn bonus_known_spells(
        &self,
        draft: &CharacterDraft,
        class: &ClassDefinition,
    ) -> BTreeSet<(String, u32)> {
        let mut bonus = BTreeSet::new();
        if let Ok(learned) = crate::play_queries::class_features::learned_spells(
            self.pack(),
            self.effect_index(),
            draft,
            &class.id,
        ) {
            for (name, lvl) in learned {
                bonus.insert((name.to_ascii_lowercase(), lvl));
            }
        }
        let levels = crate::engine::effective_class_levels(self.pack(), draft);
        for level_entry in &levels {
            if let Some(magic) = self.class_magic(&level_entry.class_id) {
                for dom in &magic.domains {
                    if dom.level <= level_entry.level {
                        for (name, lvl) in &dom.spells {
                            bonus.insert((name.to_ascii_lowercase(), *lvl));
                        }
                    }
                }
            }
        }
        for domain_name in draft.domains.iter().chain(&draft.deity_domains) {
            if let Some(domain_def) = self.pack().domains.get(domain_name).or_else(|| {
                self.pack()
                    .domains
                    .iter()
                    .find(|(k, d)| {
                        k.eq_ignore_ascii_case(domain_name)
                            || d.name.eq_ignore_ascii_case(domain_name)
                    })
                    .map(|(_, d)| d)
            }) {
                for domain_spell in &domain_def.domain_spells {
                    bonus.insert((domain_spell.name.to_ascii_lowercase(), domain_spell.level));
                }
            }
        }
        bonus
    }

    pub(super) fn audit_spell_acquisition(
        &self,
        d: &CharacterDraft,
        before: &CharacterDraft,
        level: u32,
        event_index: usize,
        spell: &DraftSpell,
    ) -> Vec<RuleDecision> {
        let mut out = Vec::new();
        let mut casting_errors = Vec::new();
        let tracks = crate::magic::casting_levels(self.pack(), before, &mut casting_errors);

        let resolved_class = spell.class_id.as_deref().and_then(|track| {
            let base = crate::progression::find_class(self.pack(), track)?;
            let projected = self
                .spellthief_casting_projection(before, base)
                .ok()
                .flatten();
            Some(projected.unwrap_or_else(|| base.clone()))
        });

        let effective_level = resolved_class
            .as_ref()
            .and_then(|c| tracks.get(&c.id).copied());

        let within_level = resolved_class
            .as_ref()
            .zip(effective_level)
            .and_then(|(c, eff)| c.spell_slots.get(&eff))
            .is_some_and(|row| (spell.level as usize) < row.len());

        let list_result = spell
            .class_id
            .as_ref()
            .and_then(|track| self.spell_catalog(before, track).ok())
            .map(|list| {
                list.iter().any(|s| {
                    within_level
                        && s.spell.eq_ignore_ascii_case(&spell.name)
                        && s.level == spell.level
                        && !s.prohibited
                })
            });

        out.push(decision(
            level,
            &spell.name,
            match list_result {
                Some(true) => DecisionStatus::Satisfied,
                Some(false) => DecisionStatus::Failed,
                None => DecisionStatus::MissingEvidence,
            },
            "Spell must be on the selected casting track at its recorded level",
            None,
        ));

        let (Some(class), Some(eff_level)) = (resolved_class.as_ref(), effective_level) else {
            return out;
        };

        let policy = self.class_magic(&class.id);
        let excluded_from_quota = class.casting_type == CastingType::Prepared
            || class.requires_spellbook
            || policy.is_some_and(|m| m.knows_entire_list || m.prepared_entire_list);
        if excluded_from_quota {
            return out;
        }

        if class.spells_known.is_empty() {
            out.push(decision(
                level,
                &spell.name,
                DecisionStatus::NotImplemented,
                format!(
                    "Known-spell quota for spontaneous track {} has no modeled spells_known table",
                    class.id
                ),
                None,
            ));
            return out;
        }

        let after_event = match d.build_at(level, event_index + 1) {
            Ok(a) => a,
            Err(e) => {
                out.push(decision(
                    level,
                    &spell.name,
                    DecisionStatus::Failed,
                    e,
                    None,
                ));
                return out;
            }
        };

        let already_known = before.spells.iter().any(|existing| {
            existing
                .class_id
                .as_deref()
                .is_some_and(|id| id.eq_ignore_ascii_case(&class.id))
                && existing.name.eq_ignore_ascii_case(&spell.name)
        });
        if already_known {
            out.push(decision(
                level,
                &spell.name,
                DecisionStatus::Failed,
                format!(
                    "{} is already known on spontaneous track {}",
                    spell.name, class.id
                ),
                None,
            ));
            return out;
        }

        let bonus_spells = self.bonus_known_spells(before, class);
        if bonus_spells.contains(&(spell.name.to_ascii_lowercase(), spell.level)) {
            out.push(decision(
                level,
                &spell.name,
                DecisionStatus::Satisfied,
                format!(
                    "Bonus/domain/expanded spell on {} (level {}) does not consume base known-spell quota",
                    class.id, spell.level
                ),
                None,
            ));
            return out;
        }

        let base_quota = class
            .spells_known
            .get(&eff_level)
            .and_then(|row| row.get(spell.level as usize))
            .copied()
            .unwrap_or(0);
        let quota = if base_quota > 0 {
            base_quota.saturating_add(class.known_spells_from_specialty)
        } else {
            0
        };

        let learned_count = after_event
            .spells
            .iter()
            .filter(|s| {
                s.class_id
                    .as_deref()
                    .is_some_and(|id| id.eq_ignore_ascii_case(&class.id))
                    && s.level == spell.level
                    && !bonus_spells.contains(&(s.name.to_ascii_lowercase(), s.level))
            })
            .count() as u32;

        if learned_count <= quota {
            out.push(decision(
                level,
                &spell.name,
                DecisionStatus::Satisfied,
                format!(
                    "Known-spell quota for {} level-{} spells: {} of {} (effective casting level {})",
                    class.id, spell.level, learned_count, quota, eff_level
                ),
                None,
            ));
        } else {
            out.push(decision(
                level,
                &spell.name,
                DecisionStatus::Failed,
                format!(
                    "{} level-{} spells known ({}) exceeds quota ({}) at effective casting level {}",
                    class.id, spell.level, learned_count, quota, eff_level
                ),
                None,
            ));
        }
        out
    }
}
