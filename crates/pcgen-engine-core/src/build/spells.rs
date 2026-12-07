//! Spell-list eligibility and pack-driven spontaneous/limited-known spell quota auditing.

use super::decision;
use crate::{CharacterDraft, Engine};
use pcgen_core::class_play::CoreSpontaneousAcquisition;
use pcgen_core::{build::*, CastingType, ClassDefinition, DraftSpell};
use std::collections::{BTreeMap, BTreeSet};

enum SpontaneousQuotaTable<'a> {
    Excluded,
    Modeled(&'a BTreeMap<u32, Vec<u32>>),
    Unmodeled,
}

struct SpellQuotaContext<'a> {
    draft: &'a CharacterDraft,
    before: &'a CharacterDraft,
    level: u32,
    event_index: usize,
    spell: &'a DraftSpell,
    class: &'a ClassDefinition,
    eff_level: u32,
}

impl Engine {
    /// Resolve the pack-provided spontaneous known-spell progression table from
    /// [`ClassDefinition`] / [`pcgen_core::magic::ClassMagic`] metadata (falling back
    /// through `serves_as` when a variant class inherits its base class table).
    fn resolve_spontaneous_quota_table<'a>(
        &'a self,
        class: &'a ClassDefinition,
        policy: Option<&pcgen_core::magic::ClassMagic>,
    ) -> SpontaneousQuotaTable<'a> {
        let excluded = class.casting_type == CastingType::Prepared
            || class.requires_spellbook
            || policy.is_some_and(|m| m.knows_entire_list || m.prepared_entire_list);
        if excluded {
            return SpontaneousQuotaTable::Excluded;
        }
        if !class.spells_known.is_empty() {
            return SpontaneousQuotaTable::Modeled(&class.spells_known);
        }
        if let Some(base_id) = class.serves_as.as_deref() {
            if let Some(parent) = crate::progression::find_class(self.pack(), base_id) {
                let parent_policy = self.class_magic(&parent.id);
                if parent.casting_type == CastingType::Prepared
                    || parent.requires_spellbook
                    || parent_policy.is_some_and(|m| m.knows_entire_list || m.prepared_entire_list)
                {
                    return SpontaneousQuotaTable::Excluded;
                }
                if !parent.spells_known.is_empty() {
                    return SpontaneousQuotaTable::Modeled(&parent.spells_known);
                }
            }
        }
        SpontaneousQuotaTable::Unmodeled
    }

    /// Collect spells granted outside the base `spells_known` table (e.g., class
    /// domain spells, sacred spells, lane/added domains, or Advanced Learning).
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
        let state = self.apply_effects(draft);
        let mut domain_names: Vec<String> = draft.domains.clone();
        for frame in &draft.advancement {
            for lane in &frame.lanes {
                domain_names.extend(lane.domains.iter().cloned());
            }
        }
        for level_entry in &levels {
            if let Some(magic) = self.class_magic(&level_entry.class_id) {
                for dom in &magic.domains {
                    if dom.level <= level_entry.level {
                        for (name, lvl) in &dom.spells {
                            bonus.insert((name.to_ascii_lowercase(), *lvl));
                        }
                    }
                }
                for sacred in &magic.sacred_spells {
                    let unlocked = sacred.tiers.is_empty()
                        || sacred
                            .tiers
                            .iter()
                            .any(|tier| tier.level <= level_entry.level);
                    if unlocked {
                        bonus.insert((sacred.spell.to_ascii_lowercase(), sacred.spell_level));
                    }
                }
            }
            domain_names.extend(self.class_added_domains(&level_entry.class_id, draft, &state));
        }
        if domain_names.is_empty() {
            domain_names.extend(draft.deity_domains.iter().cloned());
        }
        for domain_name in &domain_names {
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

    pub(super) fn audit_core_spontaneous_spell(
        &self,
        d: &CharacterDraft,
        before: &CharacterDraft,
        level: u32,
        event_index: usize,
        record: &CoreSpontaneousAcquisition,
    ) -> Vec<RuleDecision> {
        let spell = DraftSpell {
            name: record.spell.clone(),
            level: record.spell_level,
            class_id: Some(record.class_id.clone()),
            times_memorized: 0,
            book: None,
        };
        self.audit_spell_acquisition(d, before, level, event_index, &spell)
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
            .and_then(|track| self.spell_catalog_checked(before, track).ok())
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

        self.audit_spontaneous_quota(
            &SpellQuotaContext {
                draft: d,
                before,
                level,
                event_index,
                spell,
                class,
                eff_level,
            },
            &mut out,
        );
        out
    }

    fn audit_spontaneous_quota(&self, ctx: &SpellQuotaContext<'_>, out: &mut Vec<RuleDecision>) {
        let SpellQuotaContext {
            draft: d,
            before,
            level,
            event_index,
            spell,
            class,
            eff_level,
        } = *ctx;
        let policy = self.class_magic(&class.id);
        let quota_table = match self.resolve_spontaneous_quota_table(class, policy) {
            SpontaneousQuotaTable::Excluded => return,
            SpontaneousQuotaTable::Unmodeled => {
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
                return;
            }
            SpontaneousQuotaTable::Modeled(table) => table,
        };

        if let Some(min_level) = policy.map(|m| m.first_spell_level).filter(|&lvl| lvl > 0) {
            if spell.level < min_level {
                out.push(decision(
                    level,
                    &spell.name,
                    DecisionStatus::Failed,
                    format!(
                        "{} spells begin at spell level {}; level-{} spell {} is not learnable",
                        class.id, min_level, spell.level, spell.name
                    ),
                    None,
                ));
                return;
            }
        }

        let after_event = match d.build_at(level, event_index + 1) {
            Ok(a) => a,
            Err(e) => {
                out.push(decision(
                    level,
                    &spell.name,
                    DecisionStatus::Failed,
                    e.to_string(),
                    None,
                ));
                return;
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
            return;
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
            return;
        }

        let max_modeled_level = quota_table.keys().next_back().copied().unwrap_or(0);
        if eff_level > max_modeled_level {
            out.push(decision(
                level,
                &spell.name,
                DecisionStatus::NotImplemented,
                format!(
                    "Known-spell quota for spontaneous track {} at effective casting level {} exceeds modeled spells_known table (max level {})",
                    class.id, eff_level, max_modeled_level
                ),
                None,
            ));
            return;
        }

        let base_quota = quota_table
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
    }
}
