//! Official 3.0e -> 3.5e skill, damage-reduction, predicate, and effect migrations.

use super::manifest_schema::{ConversionTableFile, SkillMigrationRule};
use pcgen_core::magic::ClassMagic;
use pcgen_core::{
    DamageReduction, DamageReductionSpec, Effect, EffectAction, LegacyPolicy, Predicate,
    SkillRequirement, SkillSpec,
};
use std::collections::{BTreeMap, BTreeSet};

pub(super) struct MigrationTables<'a> {
    skill_rules: BTreeMap<String, &'a SkillMigrationRule>,
    skill_map: BTreeMap<String, Option<String>>,
    dr_map: BTreeMap<String, String>,
}

impl<'a> MigrationTables<'a> {
    pub(super) fn from_conversion(conv: &'a ConversionTableFile) -> Self {
        let mut skill_rules = BTreeMap::new();
        let mut skill_map = BTreeMap::new();
        for rule in &conv.skill_migrations {
            let key = rule.legacy_name.to_ascii_lowercase();
            let target = if rule.canonical_name.trim().is_empty() {
                None
            } else {
                Some(rule.canonical_name.clone())
            };
            skill_rules.insert(key.clone(), rule);
            skill_map.insert(key, target);
        }
        let mut dr_map = BTreeMap::new();
        for rule in &conv.damage_reduction_migrations {
            dr_map.insert(
                rule.legacy_bypass.trim().to_ascii_lowercase(),
                rule.canonical_bypass.clone(),
            );
        }
        Self {
            skill_rules,
            skill_map,
            dr_map,
        }
    }

    pub(super) fn has_migrated_skill(&self, skill_id: &str) -> bool {
        self.skill_map.contains_key(&skill_id.to_ascii_lowercase())
    }

    fn should_migrate(book_edition: &str, legacy_policy: LegacyPolicy) -> bool {
        legacy_policy != LegacyPolicy::LegacyPrimary && book_edition.starts_with("3.0")
    }

    pub(super) fn migrate_skill_list(
        &self,
        skills: &[String],
        book_edition: &str,
        legacy_policy: LegacyPolicy,
    ) -> Vec<String> {
        if !Self::should_migrate(book_edition, legacy_policy) {
            return skills.to_vec();
        }
        let mut out = Vec::new();
        let mut seen = BTreeSet::new();
        for raw in skills {
            let mapped = match self.skill_map.get(&raw.to_ascii_lowercase()) {
                Some(Some(canonical)) => canonical.clone(),
                Some(None) => continue,
                None => raw.clone(),
            };
            if seen.insert(mapped.to_ascii_lowercase()) {
                out.push(mapped);
            }
        }
        out
    }

    fn migrate_dr_bypass(&self, bypass: &str) -> String {
        let key = bypass.trim().to_ascii_lowercase();
        self.dr_map
            .get(&key)
            .cloned()
            .unwrap_or_else(|| bypass.to_string())
    }

    fn migrate_dr_value(&self, value: &str) -> String {
        if let Some((amt, bypass)) = value.rsplit_once('/') {
            format!("{}/{}", amt.trim(), self.migrate_dr_bypass(bypass))
        } else {
            self.migrate_dr_bypass(value)
        }
    }

    pub(super) fn migrate_damage_reduction(
        &self,
        dr: &DamageReduction,
        book_edition: &str,
        legacy_policy: LegacyPolicy,
    ) -> DamageReduction {
        if !Self::should_migrate(book_edition, legacy_policy) {
            return dr.clone();
        }
        DamageReduction {
            value: self.migrate_dr_value(&dr.value),
            condition: dr
                .condition
                .as_ref()
                .and_then(|pred| self.migrate_predicate(pred, book_edition, legacy_policy)),
        }
    }

    fn migrate_skill_ranks_predicate(
        &self,
        specs: &[SkillRequirement],
        min_count: u32,
    ) -> Option<Predicate> {
        let mut kept: Vec<SkillRequirement> = Vec::new();
        let mut extra = Vec::new();
        let mut seen_kept: BTreeMap<String, usize> = BTreeMap::new();
        for spec in specs {
            if spec.is_type {
                kept.push(spec.clone());
                continue;
            }
            match self.skill_rules.get(&spec.name.to_ascii_lowercase()) {
                Some(rule) => {
                    if !rule.canonical_name.trim().is_empty() {
                        let key = rule.canonical_name.to_ascii_lowercase();
                        if let Some(&idx) = seen_kept.get(&key) {
                            kept[idx].min_ranks = kept[idx].min_ranks.max(spec.min_ranks);
                        } else {
                            seen_kept.insert(key, kept.len());
                            let mut updated = spec.clone();
                            updated.name = rule.canonical_name.clone();
                            kept.push(updated);
                        }
                    } else if let Some(feat) = &rule.replacement_feature {
                        extra.push(Predicate::SpecialAbility {
                            prefixes: vec![feat.clone()],
                            min_count: 1,
                        });
                    }
                }
                None => {
                    let key = spec.name.to_ascii_lowercase();
                    if let Some(&idx) = seen_kept.get(&key) {
                        kept[idx].min_ranks = kept[idx].min_ranks.max(spec.min_ranks);
                    } else {
                        seen_kept.insert(key, kept.len());
                        kept.push(spec.clone());
                    }
                }
            }
        }
        if kept.is_empty() && extra.is_empty() {
            None
        } else if extra.is_empty() {
            Some(Predicate::SkillRanks {
                min_count: min_count.min(kept.len() as u32).max(1),
                specs: kept,
            })
        } else if kept.is_empty() {
            if extra.len() == 1 && min_count <= 1 {
                Some(extra.into_iter().next().unwrap())
            } else if min_count <= 1 {
                Some(Predicate::Any(extra))
            } else {
                let new_n = min_count.min(extra.len() as u32);
                Some(Predicate::AtLeast {
                    n: new_n,
                    items: extra,
                })
            }
        } else if min_count <= 1 {
            let mut all_options = vec![Predicate::SkillRanks {
                specs: kept,
                min_count: 1,
            }];
            all_options.extend(extra);
            Some(Predicate::Any(all_options))
        } else {
            let mut all_options: Vec<Predicate> = kept
                .into_iter()
                .map(|spec| Predicate::SkillRanks {
                    specs: vec![spec],
                    min_count: 1,
                })
                .collect();
            all_options.extend(extra);
            let new_n = min_count.min(all_options.len() as u32);
            Some(Predicate::AtLeast {
                n: new_n,
                items: all_options,
            })
        }
    }

    fn partition_skill_specs(&self, specs: &[SkillSpec]) -> (Vec<SkillSpec>, Vec<Predicate>) {
        let mut kept = Vec::new();
        let mut extra = Vec::new();
        let mut seen_kept = BTreeSet::new();
        for spec in specs {
            if spec.is_type {
                kept.push(spec.clone());
                continue;
            }
            match self.skill_rules.get(&spec.name.to_ascii_lowercase()) {
                Some(rule) => {
                    if !rule.canonical_name.trim().is_empty() {
                        if seen_kept.insert(rule.canonical_name.to_ascii_lowercase()) {
                            let mut updated = spec.clone();
                            updated.name = rule.canonical_name.clone();
                            kept.push(updated);
                        }
                    } else if let Some(feat) = &rule.replacement_feature {
                        extra.push(Predicate::SpecialAbility {
                            prefixes: vec![feat.clone()],
                            min_count: 1,
                        });
                    }
                }
                None => {
                    if seen_kept.insert(spec.name.to_ascii_lowercase()) {
                        kept.push(spec.clone());
                    }
                }
            }
        }
        (kept, extra)
    }

    fn migrate_skill_total_predicate(&self, specs: &[SkillSpec], total: i32) -> Option<Predicate> {
        let (kept, extra) = self.partition_skill_specs(specs);
        if kept.is_empty() && extra.is_empty() {
            None
        } else if extra.is_empty() {
            Some(Predicate::SkillTotal { specs: kept, total })
        } else if kept.is_empty() {
            if extra.len() == 1 {
                Some(extra.into_iter().next().unwrap())
            } else {
                Some(Predicate::Any(extra))
            }
        } else {
            let mut all_options = vec![Predicate::SkillTotal { specs: kept, total }];
            all_options.extend(extra);
            Some(Predicate::Any(all_options))
        }
    }

    fn migrate_class_skill_predicate(
        &self,
        specs: &[SkillSpec],
        min_count: u32,
    ) -> Option<Predicate> {
        let (kept, extra) = self.partition_skill_specs(specs);
        if kept.is_empty() && extra.is_empty() {
            None
        } else if extra.is_empty() {
            Some(Predicate::ClassSkill {
                min_count: min_count.min(kept.len() as u32).max(1),
                specs: kept,
            })
        } else if kept.is_empty() {
            if extra.len() == 1 && min_count <= 1 {
                Some(extra.into_iter().next().unwrap())
            } else if min_count <= 1 {
                Some(Predicate::Any(extra))
            } else {
                let new_n = min_count.min(extra.len() as u32);
                Some(Predicate::AtLeast {
                    n: new_n,
                    items: extra,
                })
            }
        } else if min_count <= 1 {
            let mut all_options = vec![Predicate::ClassSkill {
                specs: kept,
                min_count: 1,
            }];
            all_options.extend(extra);
            Some(Predicate::Any(all_options))
        } else {
            let mut all_options: Vec<Predicate> = kept
                .into_iter()
                .map(|spec| Predicate::ClassSkill {
                    specs: vec![spec],
                    min_count: 1,
                })
                .collect();
            all_options.extend(extra);
            let new_n = min_count.min(all_options.len() as u32);
            Some(Predicate::AtLeast {
                n: new_n,
                items: all_options,
            })
        }
    }

    fn migrate_predicate(
        &self,
        pred: &Predicate,
        book_edition: &str,
        legacy_policy: LegacyPolicy,
    ) -> Option<Predicate> {
        if !Self::should_migrate(book_edition, legacy_policy) {
            return Some(pred.clone());
        }
        match pred {
            Predicate::All(items) => {
                let migrated: Vec<Predicate> = items
                    .iter()
                    .filter_map(|p| self.migrate_predicate(p, book_edition, legacy_policy))
                    .collect();
                if migrated.is_empty() {
                    None
                } else {
                    Some(Predicate::All(migrated))
                }
            }
            Predicate::Any(items) => {
                let migrated: Vec<Predicate> = items
                    .iter()
                    .filter_map(|p| self.migrate_predicate(p, book_edition, legacy_policy))
                    .collect();
                if migrated.is_empty() {
                    None
                } else {
                    Some(Predicate::Any(migrated))
                }
            }
            Predicate::Not(inner) => self
                .migrate_predicate(inner, book_edition, legacy_policy)
                .map(|m| Predicate::Not(Box::new(m))),
            Predicate::AtLeast { n, items } => {
                let migrated: Vec<Predicate> = items
                    .iter()
                    .filter_map(|p| self.migrate_predicate(p, book_edition, legacy_policy))
                    .collect();
                let new_n = (*n).min(migrated.len() as u32);
                if new_n == 0 || migrated.is_empty() {
                    None
                } else {
                    Some(Predicate::AtLeast {
                        n: new_n,
                        items: migrated,
                    })
                }
            }
            Predicate::SkillRanks { specs, min_count } => {
                self.migrate_skill_ranks_predicate(specs, *min_count)
            }
            Predicate::SkillTotal { specs, total } => {
                self.migrate_skill_total_predicate(specs, *total)
            }
            Predicate::ClassSkill { specs, min_count } => {
                self.migrate_class_skill_predicate(specs, *min_count)
            }
            Predicate::DamageReduction { specs, min_count } => {
                let migrated_specs = specs
                    .iter()
                    .map(|spec| DamageReductionSpec {
                        kind: self.migrate_dr_bypass(&spec.kind),
                        min: spec.min,
                    })
                    .collect();
                Some(Predicate::DamageReduction {
                    specs: migrated_specs,
                    min_count: *min_count,
                })
            }
            other => Some(other.clone()),
        }
    }

    fn migrate_target(&self, target: &str) -> Option<String> {
        if target.len() >= 6 && target[..6].eq_ignore_ascii_case("SKILL.") {
            let suffix = &target[6..];
            let mut mapped = Vec::new();
            let mut seen = BTreeSet::new();
            for part in suffix.split(',') {
                let name = part.trim();
                let next = match self.skill_map.get(&name.to_ascii_lowercase()) {
                    Some(Some(canonical)) => canonical.clone(),
                    Some(None) => continue,
                    None => name.to_string(),
                };
                if seen.insert(next.to_ascii_lowercase()) {
                    mapped.push(next);
                }
            }
            if mapped.is_empty() {
                None
            } else {
                Some(format!("SKILL.{}", mapped.join(",")))
            }
        } else if target.len() >= 3
            && (target[..3].eq_ignore_ascii_case("DR.") || target[..3].eq_ignore_ascii_case("DR/"))
        {
            let prefix = &target[..3];
            let suffix = &target[3..];
            Some(format!("{prefix}{}", self.migrate_dr_bypass(suffix)))
        } else {
            Some(target.to_string())
        }
    }

    fn migrate_effect(
        &self,
        eff: &Effect,
        book_edition: &str,
        legacy_policy: LegacyPolicy,
    ) -> Option<Effect> {
        if !Self::should_migrate(book_edition, legacy_policy) {
            return Some(eff.clone());
        }
        let mut cloned = eff.clone();
        cloned.condition = cloned
            .condition
            .as_ref()
            .and_then(|c| self.migrate_predicate(c, book_edition, legacy_policy));
        match &mut cloned.action {
            EffectAction::Modify { modifier } => {
                modifier.condition = modifier
                    .condition
                    .as_ref()
                    .and_then(|c| self.migrate_predicate(c, book_edition, legacy_policy));
                modifier.target = self.migrate_target(&modifier.target)?;
            }
            EffectAction::ModifyFormula {
                target, condition, ..
            } => {
                *condition = condition
                    .as_ref()
                    .and_then(|c| self.migrate_predicate(c, book_edition, legacy_policy));
                *target = self.migrate_target(target)?;
            }
            EffectAction::ModifyVariable { condition, .. } => {
                *condition = condition
                    .as_ref()
                    .and_then(|c| self.migrate_predicate(c, book_edition, legacy_policy));
            }
            EffectAction::Choose { spec }
                if spec.len() >= 6 && spec[..6].eq_ignore_ascii_case("SKILL|") =>
            {
                let parts: Vec<&str> = spec[6..].split('|').collect();
                let mut mapped = Vec::new();
                let mut seen = BTreeSet::new();
                for part in parts {
                    let name = part.trim();
                    if name.is_empty() {
                        continue;
                    }
                    let next = match self.skill_map.get(&name.to_ascii_lowercase()) {
                        Some(Some(canonical)) => canonical.clone(),
                        Some(None) => continue,
                        None => name.to_string(),
                    };
                    if seen.insert(next.to_ascii_lowercase()) {
                        mapped.push(next);
                    }
                }
                if mapped.is_empty() {
                    return None;
                }
                *spec = format!("SKILL|{}", mapped.join("|"));
            }
            _ => {}
        }
        Some(cloned)
    }

    pub(super) fn migrate_effects(
        &self,
        effects: &[Effect],
        book_edition: &str,
        legacy_policy: LegacyPolicy,
    ) -> Vec<Effect> {
        if !Self::should_migrate(book_edition, legacy_policy) {
            return effects.to_vec();
        }
        effects
            .iter()
            .filter_map(|e| self.migrate_effect(e, book_edition, legacy_policy))
            .collect()
    }

    pub(super) fn migrate_predicates(
        &self,
        preds: &[Predicate],
        book_edition: &str,
        legacy_policy: LegacyPolicy,
    ) -> Vec<Predicate> {
        if !Self::should_migrate(book_edition, legacy_policy) {
            return preds.to_vec();
        }
        preds
            .iter()
            .filter_map(|p| self.migrate_predicate(p, book_edition, legacy_policy))
            .collect()
    }

    pub(super) fn migrate_class_magic(
        &self,
        magic: &ClassMagic,
        book_edition: &str,
        legacy_policy: LegacyPolicy,
    ) -> ClassMagic {
        let mut out = magic.clone();
        if !Self::should_migrate(book_edition, legacy_policy) {
            return out;
        }
        for choice in &mut out.choices {
            for opt in &mut choice.options {
                opt.class_skills =
                    self.migrate_skill_list(&opt.class_skills, book_edition, legacy_policy);
            }
        }
        out
    }
}
