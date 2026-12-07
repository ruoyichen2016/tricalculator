//! Cumulative ordinary feat slot quota and restricted bonus feat pool auditing.

use super::decision;
use crate::{effects::EffectState, CharacterDraft, Engine};
use pcgen_core::{build::*, EffectAction, EntityCategory, GrantMode};
use std::collections::BTreeMap;

fn base_feat_name(name: &str) -> &str {
    name.split_once(" (").map_or(name, |(base, _)| base)
}

pub(super) struct PoolFeatAudit<'a> {
    pub(super) draft: &'a CharacterDraft,
    pub(super) before: &'a CharacterDraft,
    pub(super) level: u32,
    pub(super) event_index: usize,
    pub(super) name: &'a str,
    pub(super) pool: &'a str,
    pub(super) recorded_through: u32,
}

impl Engine {
    /// Compute cumulative ordinary feat slots available at `level`:
    /// `(total_slots, base_level_slots, bonus_racial_and_flaw_slots)`.
    fn ordinary_feat_slots(
        &self,
        after: &CharacterDraft,
        state: &EffectState,
        level: u32,
    ) -> (u32, u32, u32) {
        let class_levels = crate::engine::effective_class_levels(self.pack(), after);
        let feat_cadence = self.effective_rule_lens(after).horizon.feat_cadence;
        let base_slots = if level == 0 {
            0
        } else if feat_cadence == pcgen_core::rule_lens::FeatCadence::Every2Levels {
            feat_cadence.general_feat_count(level)
        } else {
            let step = class_levels
                .iter()
                .find_map(|entry| {
                    self.progression(&entry.class_id)
                        .map(|progression| progression.levels_per_feat)
                })
                .unwrap_or(3)
                .max(1);
            1 + level / step
        };

        let mut bonus_slots: i32 = 0;
        for (target, value) in &state.external_modifiers {
            if let Some(pool) = target.strip_prefix("ABILITYPOOL.") {
                if pool.eq_ignore_ascii_case("FEAT") {
                    bonus_slots += *value;
                }
            }
        }

        // Races with `bonus_first_level_feat = true` set `BonusFirstLevelFeat = "1"`
        // on their entity; some also emit an explicit `ABILITYPOOL.FEAT` effect
        // (Human, Strongheart Halfling), while others (Azurin, Silverbrow Human)
        // rely on the fact alone. Avoid double-counting.
        if level >= 1 {
            if let Some(race_entity) =
                self.find_identity_entity(EntityCategory::Race, &after.race_id)
            {
                let has_fact = race_entity
                    .facts
                    .get("BonusFirstLevelFeat")
                    .is_some_and(|v| v == "1");
                let has_pool_effect =
                    race_entity
                        .effects
                        .iter()
                        .any(|effect| match &effect.action {
                            EffectAction::Modify { modifier } => {
                                modifier.target.eq_ignore_ascii_case("ABILITYPOOL.FEAT")
                            }
                            EffectAction::ModifyFormula { target, .. } => {
                                target.eq_ignore_ascii_case("ABILITYPOOL.FEAT")
                            }
                            _ => false,
                        });
                if has_fact && !has_pool_effect {
                    bonus_slots += 1;
                }
            }
        }

        let extra = bonus_slots.max(0) as u32;
        (base_slots.saturating_add(extra), base_slots, extra)
    }

    /// Count cumulative restricted bonus feat slots unlocked by active classes'
    /// `bonus_feat_tracks` (excluding non-feat categories such as Rogue special abilities).
    fn class_bonus_track_slots(&self, after: &CharacterDraft) -> u32 {
        let mut total = 0u32;
        for entry in crate::engine::effective_class_levels(self.pack(), after) {
            let Some(class) = self.class(&entry.class_id) else {
                continue;
            };
            for track in &class.bonus_feat_tracks {
                if track.id.eq_ignore_ascii_case("rogue_special_ability") {
                    continue;
                }
                total += track
                    .levels
                    .iter()
                    .filter(|&&grant_level| grant_level <= entry.level)
                    .count() as u32;
            }
        }
        total
    }

    /// Automatic class/race/template feat grants active at `after` that do not
    /// consume ordinary feat slots when explicitly echoed in acquisition history.
    fn automatic_feat_grants(
        &self,
        after: &CharacterDraft,
        state: &EffectState,
    ) -> BTreeMap<String, usize> {
        let mut grants: BTreeMap<String, usize> = BTreeMap::new();
        let mut add_grant = |name: &str| {
            let norm = name.trim().to_ascii_lowercase();
            if !norm.is_empty() {
                *grants.entry(norm).or_insert(0) += 1;
            }
        };

        for entry in crate::engine::effective_class_levels(self.pack(), after) {
            if let Some(magic) = self.class_magic(&entry.class_id) {
                for grant in &magic.bonus_feats {
                    if grant.level <= entry.level {
                        add_grant(&grant.feat);
                    }
                }
                for sudden in &magic.sudden_grants {
                    if sudden.level <= entry.level {
                        add_grant(&sudden.feat);
                    }
                }
            }
            if let Some(class) = self.class(&entry.class_id) {
                for grant in class.grants_up_to(entry.level) {
                    if grant.mode == GrantMode::Automatic
                        && grant
                            .pool
                            .as_deref()
                            .is_some_and(|pool| pool.eq_ignore_ascii_case("FEAT"))
                    {
                        add_grant(&grant.feature);
                    }
                }
            }
            if let Some(entity) = self.acquisition_entity(&entry.class_id, false) {
                self.collect_entity_granted_feats(entity, after, state, &mut add_grant);
            }
        }

        if let Some(race_entity) = self.find_identity_entity(EntityCategory::Race, &after.race_id) {
            self.collect_entity_granted_feats(race_entity, after, state, &mut add_grant);
        }
        for template in &after.templates {
            if let Some(template_entity) =
                self.find_identity_entity(EntityCategory::Template, template)
            {
                self.collect_entity_granted_feats(template_entity, after, state, &mut add_grant);
            }
        }
        grants
    }

    fn collect_entity_granted_feats(
        &self,
        entity: &pcgen_core::CompiledEntity,
        draft: &CharacterDraft,
        state: &EffectState,
        add_grant: &mut impl FnMut(&str),
    ) {
        for effect in &entity.effects {
            if !crate::effects::predicate_holds(effect.condition.as_ref(), draft, state) {
                continue;
            }
            if let EffectAction::Grant { entity: target, .. } = &effect.action {
                if target.entity_type.eq_ignore_ascii_case("feat") {
                    add_grant(&target.key);
                }
            }
        }
    }

    pub(super) fn audit_level_feat_slots(
        &self,
        after: &CharacterDraft,
        state: &EffectState,
        level: u32,
        recorded_through: u32,
    ) -> RuleDecision {
        let (ordinary_slots, base_slots, extra_slots) =
            self.ordinary_feat_slots(after, state, level);
        let mut auto_grants = self.automatic_feat_grants(after, state);

        let mut consumed = 0u32;
        let mut waived_auto = 0u32;
        for (category, name) in &after.abilities {
            if !category.eq_ignore_ascii_case("FEAT") {
                continue;
            }
            let exact = name.trim().to_ascii_lowercase();
            let base = base_feat_name(name).trim().to_ascii_lowercase();
            let matched = if auto_grants.get(&exact).copied().unwrap_or(0) > 0 {
                Some(exact)
            } else if auto_grants.get(&base).copied().unwrap_or(0) > 0 {
                Some(base)
            } else {
                None
            };
            if let Some(key) = matched {
                if let Some(count) = auto_grants.get_mut(&key) {
                    *count = count.saturating_sub(1);
                }
                waived_auto += 1;
            } else {
                consumed += 1;
            }
        }

        let bonus_track_slots = self.class_bonus_track_slots(after);
        let breakdown = if extra_slots > 0 {
            format!("{base_slots} level + {extra_slots} racial/flaw")
        } else {
            format!("{base_slots} level")
        };
        let auto_note = if waived_auto > 0 {
            format!("; {waived_auto} automatic class/race grant(s) excluded")
        } else {
            String::new()
        };
        let track_note = if bonus_track_slots > 0 {
            format!("; {bonus_track_slots} restricted class bonus-feat track slot(s) separate")
        } else {
            String::new()
        };

        if consumed <= ordinary_slots {
            decision(
                level,
                "Feat slots",
                DecisionStatus::Satisfied,
                format!(
                    "Consumed {consumed} of {ordinary_slots} ordinary feat slot(s) ({breakdown}){auto_note}{track_note}"
                ),
                None,
            )
        } else if recorded_through >= level {
            decision(
                level,
                "Feat slots",
                DecisionStatus::Failed,
                format!(
                    "Consumed {consumed} ordinary feat slot(s), exceeding available {ordinary_slots} ({breakdown}){auto_note}{track_note}"
                ),
                None,
            )
        } else {
            decision(
                level,
                "Feat slots",
                DecisionStatus::MissingEvidence,
                format!(
                    "Recorded {consumed} feat(s) against {ordinary_slots} ordinary slot(s) ({breakdown}){auto_note}{track_note}; incomplete history through level {level} omits bonus/flaw sources"
                ),
                None,
            )
        }
    }

    pub(super) fn audit_pool_feat(&self, input: PoolFeatAudit<'_>) -> Vec<RuleDecision> {
        let PoolFeatAudit {
            draft: d,
            before,
            level,
            event_index,
            name,
            pool,
            recorded_through,
        } = input;
        let mut out = self.feat_acquisition(before, name, level, recorded_through >= level);
        let after = match d.build_at(level, event_index + 1) {
            Ok(a) => a,
            Err(e) => {
                out.push(decision(
                    level,
                    name,
                    DecisionStatus::Failed,
                    e.to_string(),
                    None,
                ));
                return out;
            }
        };
        let snapshot = self.evaluate(&after);
        let category = self
            .pack()
            .ability_categories
            .iter()
            .find(|(id, c)| id.eq_ignore_ascii_case(pool) || c.name.eq_ignore_ascii_case(pool));
        let valid = category.is_some_and(|(id, c)| {
            c.category.as_deref().is_some_and(|category| {
                category.eq_ignore_ascii_case("FEAT")
                    || category.eq_ignore_ascii_case("Flaw") && level == 1
            }) && snapshot.ability_pool_usage.get(id).is_some_and(|usage| {
                usage.spent <= usage.pool
                    && usage.selection_counts.get(name).copied().unwrap_or(0) > 0
            })
        }) && snapshot.diagnostics.is_empty();
        out.push(decision(
            level,
            name,
            if valid {
                DecisionStatus::Satisfied
            } else {
                DecisionStatus::Failed
            },
            format!(
                "Restricted bonus pool {pool}: {}",
                if valid {
                    "capacity and eligibility satisfied".to_string()
                } else {
                    format!("unavailable or ineligible; {:?}", snapshot.diagnostics)
                }
            ),
            None,
        ));
        out
    }
}
