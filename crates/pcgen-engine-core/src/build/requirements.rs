//! Prerequisite formatting, entity lookup, class entry, and feat prerequisite evaluation.

use super::decision;
use crate::{CharacterDraft, Engine};
use pcgen_core::{build::*, CompiledEntity, EntityCategory, Predicate};

pub(super) fn requirement_label(pre: &Predicate) -> String {
    let bound = |min: Option<i32>, max: Option<i32>| match (min, max) {
        (Some(a), Some(b)) => format!("{a}–{b}"),
        (Some(a), None) => format!("at least {a}"),
        (None, Some(b)) => format!("at most {b}"),
        _ => "recorded".into(),
    };
    match pre {
        Predicate::Stat { stat, min, max } => format!("{stat} {}", bound(*min, *max)),
        Predicate::Alignment { allowed } => format!("Alignment: {}", allowed.join(" or ")),
        Predicate::SkillRanks { specs, min_count } => format!(
            "Meet {min_count} skill requirement(s): {}",
            specs
                .iter()
                .map(|s| format!("{} {} ranks", s.name, s.min_ranks))
                .collect::<Vec<_>>()
                .join("; ")
        ),
        Predicate::AbilityRequirement {
            category,
            wanted,
            excluded,
            min_count,
        } => format!(
            "Have {min_count} {category} selection(s) from {}; excluded: {}",
            wanted
                .iter()
                .map(|a| match a {
                    pcgen_core::AbilityRef::Name(n) => n.clone(),
                    pcgen_core::AbilityRef::Type(t) => format!("{t} type"),
                })
                .collect::<Vec<_>>()
                .join(", "),
            if excluded.is_empty() {
                "none".into()
            } else {
                excluded.join(", ")
            }
        ),
        Predicate::SpellcastingLevel { level, scope } => {
            format!("Requires {scope} spell/power grade {level}")
        }
        Predicate::SpellType { specs, count } => format!(
            "Cast {count} qualifying spell(s): {}",
            specs
                .iter()
                .map(|s| format!(
                    "{} level {} or higher",
                    s.spell_type.as_deref().unwrap_or("any type"),
                    s.min_level
                ))
                .collect::<Vec<_>>()
                .join(" or ")
        ),
        Predicate::BaseSave { save, min } => format!("Base {save} save at least +{min}"),
        Predicate::Deity { names, min_count } => format!(
            "Deity requirement ({min_count}): {}",
            names.iter().cloned().collect::<Vec<_>>().join(", ")
        ),
        Predicate::Domain { names, .. } => format!("Domain requirement: {}", names.join(", ")),
        Predicate::Item { specs, min_count } => format!(
            "Requires {min_count} matching item(s): {}",
            specs
                .iter()
                .map(format_item_spec)
                .collect::<Vec<_>>()
                .join(", ")
        ),
        Predicate::Equipped {
            specs, min_count, ..
        } => format!(
            "Requires {min_count} equipped item(s): {}",
            specs
                .iter()
                .map(format_item_spec)
                .collect::<Vec<_>>()
                .join(", ")
        ),
        Predicate::HasEntity { entity } => {
            format!("Requires {} `{}`", entity.entity_type, entity.key)
        }
        Predicate::SpecialAbility {
            prefixes,
            min_count,
        } => format!(
            "Requires {min_count} special ability: {}",
            prefixes.join(", ")
        ),
        Predicate::All(items) => items
            .iter()
            .map(requirement_label)
            .collect::<Vec<_>>()
            .join("; and "),
        Predicate::Any(items) => items
            .iter()
            .map(requirement_label)
            .collect::<Vec<_>>()
            .join("; or "),
        Predicate::Not(item) => format!("Must not meet: {}", requirement_label(item)),
        Predicate::Always => "No additional prerequisite".into(),
        Predicate::Variable { name, min, max } => format!("{name}: {}", bound(*min, *max)),
        _ => "Additional source requirement; see the attached RAW reference".into(),
    }
}

fn format_item_spec(spec: &pcgen_core::ItemSpec) -> String {
    match spec {
        pcgen_core::ItemSpec::Name(name) => name.clone(),
        pcgen_core::ItemSpec::Types(types) => format!("TYPE={}", types.join(".")),
        pcgen_core::ItemSpec::BaseItem(base) => format!("BASEITEM={base}"),
        pcgen_core::ItemSpec::WieldCategory(wield) => format!("WIELDCATEGORY={wield}"),
    }
}

impl Engine {
    pub(super) fn acquisition_entity(&self, name: &str, feat: bool) -> Option<&CompiledEntity> {
        let base = name.split_once(" (").map(|(base, _)| base).unwrap_or(name);
        let index = self.effect_index();
        let mut candidates = Vec::new();
        if let Some(list) = index.by_name.get(&crate::effects::normalized(name)) {
            candidates.extend(list.iter().copied());
        }
        if base != name {
            if let Some(list) = index.by_name.get(&crate::effects::normalized(base)) {
                candidates.extend(list.iter().copied());
            }
        }
        candidates.sort_unstable();
        candidates.dedup();
        candidates
            .into_iter()
            .filter_map(|idx| self.pack().entities.get(idx))
            .find(|e| {
                let category = if feat {
                    e.category == EntityCategory::Feat
                        || (e.category == EntityCategory::Ability
                            && e.ability_category
                                .as_deref()
                                .is_some_and(|c| c.eq_ignore_ascii_case("FEAT")))
                } else {
                    e.category == EntityCategory::Class
                };
                category && (e.name.eq_ignore_ascii_case(name) || e.name.eq_ignore_ascii_case(base))
            })
    }

    pub(super) fn find_identity_entity(
        &self,
        category: EntityCategory,
        ident: &str,
    ) -> Option<&CompiledEntity> {
        let pack_index = self.effect_index();
        let norm = crate::effects::normalized(ident);
        let mut idxs = Vec::new();
        if let Some(list) = pack_index.by_key.get(&norm) {
            idxs.extend(list.iter().copied());
        }
        if let Some(list) = pack_index.by_name.get(&norm) {
            idxs.extend(list.iter().copied());
        }
        idxs.sort_unstable();
        idxs.dedup();
        idxs.into_iter()
            .filter_map(|idx| self.pack().entities.get(idx))
            .find(|e| {
                e.category == category
                    && (e.id.key.eq_ignore_ascii_case(ident)
                        || e.name.eq_ignore_ascii_case(ident)
                        || crate::effects::normalized(&e.id.key) == norm
                        || crate::effects::normalized(&e.name) == norm)
            })
    }

    pub(super) fn find_equipment_entity(&self, ident: &str) -> Option<&CompiledEntity> {
        let pack_index = self.effect_index();
        let norm = crate::effects::normalized(ident);
        let mut idxs = Vec::new();
        if let Some(list) = pack_index.by_key.get(&norm) {
            idxs.extend(list.iter().copied());
        }
        if let Some(list) = pack_index.by_name.get(&norm) {
            idxs.extend(list.iter().copied());
        }
        idxs.sort_unstable();
        idxs.dedup();
        idxs.into_iter()
            .filter_map(|idx| self.pack().entities.get(idx))
            .find(|e| {
                e.category == EntityCategory::Equipment
                    && !e.id.entity_type.eq_ignore_ascii_case("equipmod")
                    && (e.id.key.eq_ignore_ascii_case(ident)
                        || e.name.eq_ignore_ascii_case(ident)
                        || crate::effects::normalized(&e.id.key) == norm
                        || crate::effects::normalized(&e.name) == norm)
            })
    }

    pub(super) fn find_equipmod_entity(&self, ident: &str) -> Option<&CompiledEntity> {
        let pack_index = self.effect_index();
        let norm = crate::effects::normalized(ident);
        let mut idxs = Vec::new();
        if let Some(list) = pack_index.by_key.get(&norm) {
            idxs.extend(list.iter().copied());
        }
        if let Some(list) = pack_index.by_name.get(&norm) {
            idxs.extend(list.iter().copied());
        }
        idxs.sort_unstable();
        idxs.dedup();
        idxs.into_iter()
            .filter_map(|idx| self.pack().entities.get(idx))
            .find(|e| {
                (e.category == EntityCategory::EquipmentModifier
                    || (e.category == EntityCategory::Equipment
                        && e.id.entity_type.eq_ignore_ascii_case("equipmod")))
                    && (e.id.key.eq_ignore_ascii_case(ident)
                        || e.name.eq_ignore_ascii_case(ident)
                        || crate::effects::normalized(&e.id.key) == norm
                        || crate::effects::normalized(&e.name) == norm)
            })
    }

    pub(super) fn requirements_at(
        &self,
        d: &CharacterDraft,
        entity: &CompiledEntity,
        level: u32,
        complete: bool,
    ) -> Vec<RuleDecision> {
        let state = self.apply_effects(d);
        let mut out = Vec::new();
        for pre in &entity.requirements {
            if let Predicate::SkillRanks { specs, min_count } = pre {
                let caps: Vec<_> = specs
                    .iter()
                    .map(|spec| {
                        let cap = crate::effects::skill_requirement_rank_cap(spec, d, &state);
                        (spec, cap)
                    })
                    .collect();
                if caps
                    .iter()
                    .filter(|(spec, cap)| spec.min_ranks as f64 <= *cap)
                    .count()
                    < *min_count as usize
                {
                    for (spec, cap) in caps
                        .iter()
                        .filter(|(spec, cap)| spec.min_ranks as f64 > *cap)
                    {
                        out.push(decision(
                            level,
                            &entity.name,
                            DecisionStatus::Failed,
                            format!(
                                "{} requires {} ranks before entry; the unmodified cap is {cap}. No class-skill override is recorded.",
                                spec.name, spec.min_ranks
                            ),
                            Some(&entity.source),
                        ));
                    }
                }
            }
            let result = crate::effects::predicate_result(Some(pre), d, &state);
            let status = match result {
                Some(true) => DecisionStatus::Satisfied,
                None => DecisionStatus::NotImplemented,
                Some(false) => {
                    if !complete
                        && (matches!(
                            pre,
                            Predicate::SkillRanks { .. }
                                | Predicate::AbilityRequirement { .. }
                                | Predicate::SpellType { .. }
                                | Predicate::SpellcastingLevel { .. }
                                | Predicate::SpellSchool { .. }
                        ) || matches!(
                            pre,
                            Predicate::AtLeast { items, .. }
                                if items.iter().all(|item| matches!(item, Predicate::SpellSchool { .. }))
                        ))
                    {
                        DecisionStatus::MissingEvidence
                    } else {
                        DecisionStatus::Failed
                    }
                }
            };
            out.push(decision(
                level,
                &entity.name,
                status,
                match pre {
                    Predicate::TotalBab { min } => format!(
                        "Requires BAB {min}; actual BAB {}",
                        self.evaluate(d).base_attack_bonus
                    ),
                    _ => requirement_label(pre),
                },
                Some(&entity.source),
            ));
        }
        if let Some(pending) = entity.facts.get("NativeRulePending") {
            out.push(decision(
                level,
                &entity.name,
                DecisionStatus::NotImplemented,
                pending,
                Some(&entity.source),
            ));
        }
        if !entity.unsupported_tags.is_empty() {
            out.push(decision(
                level,
                &entity.name,
                DecisionStatus::NotImplemented,
                entity.unsupported_tags.join("; "),
                Some(&entity.source),
            ));
        }
        out
    }

    pub fn feat_acquisition(
        &self,
        d: &CharacterDraft,
        name: &str,
        level: u32,
        complete: bool,
    ) -> Vec<RuleDecision> {
        let Some(entity) = self.acquisition_entity(name, true) else {
            return vec![decision(
                level,
                name,
                DecisionStatus::NotImplemented,
                "No structured feat definition",
                None,
            )];
        };
        let mut out = self.requirements_at(d, entity, level, complete);
        let repeatable = self
            .effect_index()
            .multi_ability_names
            .contains(&entity.name.to_ascii_lowercase());
        if !repeatable
            && d.abilities
                .iter()
                .any(|(_, n)| n.eq_ignore_ascii_case(name))
        {
            out.push(decision(
                level,
                name,
                DecisionStatus::Failed,
                "This feat cannot be selected more than once",
                Some(&entity.source),
            ));
        }
        if entity.metadata.spell_rule == Some(pcgen_core::magic::SpellRule::DivineMetamagic) {
            let turning = self.evaluate(d).turning.is_some();
            out.push(decision(
                level,
                name,
                if turning {
                    DecisionStatus::Satisfied
                } else {
                    DecisionStatus::Failed
                },
                "Turn/rebuke undead must be acquired before selecting Divine Metamagic",
                Some(&entity.source),
            ));
        }
        if out.is_empty() {
            out.push(decision(
                level,
                name,
                DecisionStatus::Satisfied,
                "Recorded acquisition prerequisites satisfied; feat-slot allocation is checked separately",
                Some(&entity.source),
            ));
        }
        out
    }

    /// Read-only core check for whether a historical projection can cast a known
    /// spell on `track` (used by standalone `CoreEngine::audit_build` without encounter
    /// preview resolvers).
    pub(super) fn can_cast_known_entry_spell(
        &self,
        before: &CharacterDraft,
        track: &str,
        spell_name: &str,
    ) -> bool {
        let Ok(catalog) = self.spell_catalog_checked(before, track) else {
            return false;
        };
        let Some(access) = catalog
            .iter()
            .find(|s| s.spell.eq_ignore_ascii_case(spell_name) && s.known && !s.prohibited)
        else {
            return false;
        };
        let Some(base_class) = crate::magic::find_class(self.pack(), track) else {
            return false;
        };
        let class = match self.spellthief_casting_projection(before, base_class) {
            Ok(Some(projected)) => std::borrow::Cow::Owned(projected),
            Ok(None) => std::borrow::Cow::Borrowed(base_class),
            Err(_) => return false,
        };
        if class.id.eq_ignore_ascii_case("Paladin") && !crate::play_queries::paladin::active(before)
        {
            return false;
        }
        let snapshot = self.evaluate(before);
        if !snapshot.is_available() {
            return false;
        }
        let Some(ability) = class.spellcasting_ability.as_ref() else {
            return false;
        };
        let Some(&score) = snapshot.stats.get(ability) else {
            return false;
        };
        if score < 10 + access.level as i32 {
            return false;
        }
        let key = format!("{}|{}", class.id, access.level);
        snapshot.spell_slots.get(&key).copied().unwrap_or(0) > 0
    }

    pub(super) fn audit_class_entry(
        &self,
        before: &CharacterDraft,
        class_id: &str,
        is_prestige: bool,
        level: u32,
        recorded_through: u32,
        can_cast_entry_spell: &dyn Fn(&CharacterDraft, &str, &str) -> bool,
    ) -> Vec<RuleDecision> {
        let mut out = Vec::new();
        let Some(entity) = self.acquisition_entity(class_id, false) else {
            if is_prestige {
                out.push(decision(
                    level,
                    class_id,
                    DecisionStatus::NotImplemented,
                    "Class entry model unavailable",
                    None,
                ));
            }
            return out;
        };
        out.extend(self.requirements_at(
            before,
            entity,
            level,
            recorded_through >= level.saturating_sub(1),
        ));
        if let Some(m) = &entity.metadata.class_magic {
            for evidence in &m.entry_states {
                out.push(decision(
                    level,
                    class_id,
                    if before.active_states.contains(evidence) {
                        DecisionStatus::Satisfied
                    } else {
                        DecisionStatus::MissingEvidence
                    },
                    evidence,
                    Some(&entity.source),
                ));
            }
            if !m.entry_spells_any.is_empty() {
                let requirement = format!("Can cast any of: {}", m.entry_spells_any.join(", "));
                let check_result: crate::EngineResult<bool> = (|| {
                    let state = self.apply_effects(before);
                    if !state.diagnostics.is_empty() {
                        return Err(crate::EngineError::missing_evidence(
                            state.diagnostics.join("; "),
                        ));
                    }
                    let snapshot = self.evaluate(before);
                    if !snapshot.is_available() {
                        return Err(crate::EngineError::missing_evidence(
                            snapshot.diagnostics.join("; "),
                        ));
                    }
                    let tracks = crate::magic::casting_levels(self.pack(), before, &mut Vec::new());
                    let mut known = false;
                    for track in tracks.keys() {
                        for spell in self.spell_catalog_checked(before, track)? {
                            if spell.known
                                && m.entry_spells_any
                                    .iter()
                                    .any(|s| s.eq_ignore_ascii_case(&spell.spell))
                                && can_cast_entry_spell(before, track, &spell.spell)
                            {
                                known = true;
                            }
                        }
                    }
                    Ok(known)
                })();
                match check_result {
                    Ok(known) => {
                        out.push(decision(
                            level,
                            class_id,
                            if known {
                                DecisionStatus::Satisfied
                            } else if recorded_through >= level {
                                DecisionStatus::Failed
                            } else {
                                DecisionStatus::MissingEvidence
                            },
                            requirement,
                            Some(&entity.source),
                        ));
                    }
                    Err(e) => out.push(decision(
                        level,
                        class_id,
                        DecisionStatus::MissingEvidence,
                        e.to_string(),
                        Some(&entity.source),
                    )),
                }
            }
        }
        out
    }
}
