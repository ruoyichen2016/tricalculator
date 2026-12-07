//! Feat retraining prerequisite dependency and original-acquisition-time legality verification.

use super::decision;
use crate::{CharacterDraft, Engine};
use pcgen_core::{build::*, CompiledEntity, Predicate};
use std::collections::BTreeSet;

fn flatten_conjuncts<'a>(predicates: &'a [Predicate], out: &mut Vec<&'a Predicate>) {
    for pre in predicates {
        if let Predicate::All(items) = pre {
            flatten_conjuncts(items, out);
        } else {
            out.push(pre);
        }
    }
}

#[derive(Debug, Clone)]
struct FeatSlotOrigin {
    current_name: String,
    original_level: u32,
    original_event_index: usize,
}

/// Trace `history.events[..event_index]` to find the original acquisition slot
/// currently holding ordinary feat `old` (following any prior chained retrainings).
fn find_original_feat_slot(
    history: &BuildHistory,
    event_index: usize,
    old: &str,
) -> Option<FeatSlotOrigin> {
    let mut slots: Vec<FeatSlotOrigin> = Vec::new();
    for (idx, event) in history.events.iter().take(event_index).enumerate() {
        match &event.action {
            Acquisition::Feat { name } => slots.push(FeatSlotOrigin {
                current_name: name.clone(),
                original_level: event.level,
                original_event_index: idx,
            }),
            Acquisition::RetrainFeat {
                old: prev_old,
                new: prev_new,
            } => {
                if let Some(slot) = slots.iter_mut().find(|slot| slot.current_name == *prev_old) {
                    slot.current_name = prev_new.clone();
                }
            }
            _ => {}
        }
    }
    slots
        .into_iter()
        .find(|slot| slot.current_name == old)
        .or_else(|| {
            // Case-insensitive fallback if casing changed across history entries.
            history
                .events
                .iter()
                .take(event_index)
                .enumerate()
                .find_map(|(idx, event)| match &event.action {
                    Acquisition::Feat { name } if name.eq_ignore_ascii_case(old) => {
                        Some(FeatSlotOrigin {
                            current_name: name.clone(),
                            original_level: event.level,
                            original_event_index: idx,
                        })
                    }
                    _ => None,
                })
        })
}

pub(super) struct RetrainFeatAudit<'a> {
    pub(super) draft: &'a CharacterDraft,
    pub(super) history: &'a BuildHistory,
    pub(super) before: &'a CharacterDraft,
    pub(super) level: u32,
    pub(super) event_index: usize,
    pub(super) old: &'a str,
    pub(super) new: &'a str,
}

impl Engine {
    /// Returns true if `entity` has a requirement that fails on `without_old`
    /// but succeeds once `("FEAT", old)` is restored.
    fn removing_feat_breaks_entity(
        &self,
        without_old: &CharacterDraft,
        entity: &CompiledEntity,
        old: &str,
    ) -> bool {
        if entity.requirements.is_empty() {
            return false;
        }
        let mut conjuncts = Vec::new();
        flatten_conjuncts(&entity.requirements, &mut conjuncts);
        let state_without = self.apply_effects(without_old);
        let failing: Vec<&Predicate> = conjuncts
            .into_iter()
            .filter(|pre| {
                crate::effects::predicate_result(Some(*pre), without_old, &state_without)
                    == Some(false)
            })
            .collect();
        if failing.is_empty() {
            return false;
        }

        let mut with_old = without_old.clone();
        with_old.abilities.push(("FEAT".into(), old.to_owned()));
        let state_with = self.apply_effects(&with_old);
        failing.into_iter().any(|pre| {
            crate::effects::predicate_result(Some(pre), &with_old, &state_with) == Some(true)
        })
    }

    /// PHB II p. 193: a retrained replacement feat must have been legally
    /// selectable at the original acquisition level of the replaced feat slot.
    fn audit_original_acquisition_legality(
        &self,
        d: &CharacterDraft,
        history: &BuildHistory,
        level: u32,
        event_index: usize,
        old: &str,
        new: &str,
    ) -> (Option<u32>, RuleDecision) {
        let Some(origin) = find_original_feat_slot(history, event_index, old) else {
            return (
                None,
                decision(
                    level,
                    new,
                    DecisionStatus::MissingEvidence,
                    format!(
                        "Retraining {old} into {new}: original acquisition level of {old} is not recorded in build history; cannot verify original-acquisition-time prerequisites"
                    ),
                    None,
                ),
            );
        };
        let orig_level = origin.original_level;
        let orig_before = match d.build_at(orig_level, origin.original_event_index) {
            Ok(snapshot) => snapshot,
            Err(error) => {
                return (
                    Some(orig_level),
                    decision(
                        level,
                        new,
                        DecisionStatus::Failed,
                        format!(
                            "Retraining {old} into {new}: unable to reconstruct state at original acquisition level {orig_level}: {error}"
                        ),
                        None,
                    ),
                );
            }
        };

        let orig_decisions = self.feat_acquisition(
            &orig_before,
            new,
            orig_level,
            history.recorded_through >= orig_level,
        );
        let failed: Vec<&str> = orig_decisions
            .iter()
            .filter(|dec| dec.status == DecisionStatus::Failed)
            .map(|dec| dec.explanation.as_str())
            .collect();
        if !failed.is_empty() {
            return (
                Some(orig_level),
                decision(
                    level,
                    new,
                    DecisionStatus::Failed,
                    format!(
                        "Retraining {old} into {new} fails original-acquisition-time legality at level {orig_level}: {}",
                        failed.join("; ")
                    ),
                    None,
                ),
            );
        }

        let missing: Vec<&str> = orig_decisions
            .iter()
            .filter(|dec| dec.status == DecisionStatus::MissingEvidence)
            .map(|dec| dec.explanation.as_str())
            .collect();
        if !missing.is_empty() {
            return (
                Some(orig_level),
                decision(
                    level,
                    new,
                    DecisionStatus::MissingEvidence,
                    format!(
                        "Retraining {old} into {new}: incomplete acquisition history at original level {orig_level} prevents certifying prerequisites: {}",
                        missing.join("; ")
                    ),
                    None,
                ),
            );
        }

        let unmodeled: Vec<&str> = orig_decisions
            .iter()
            .filter(|dec| {
                matches!(
                    dec.status,
                    DecisionStatus::NotImplemented | DecisionStatus::NeedsRuling
                )
            })
            .map(|dec| dec.explanation.as_str())
            .collect();
        if !unmodeled.is_empty() {
            return (
                Some(orig_level),
                decision(
                    level,
                    new,
                    DecisionStatus::NeedsRuling,
                    format!(
                        "Retraining {old} into {new}: original-acquisition-time prerequisites at level {orig_level} require manual verification: {}",
                        unmodeled.join("; ")
                    ),
                    None,
                ),
            );
        }

        (
            Some(orig_level),
            decision(
                level,
                new,
                DecisionStatus::Satisfied,
                format!(
                    "Original-acquisition-time legality verified at level {orig_level}: {new} satisfies recorded prerequisites for the original slot of {old}"
                ),
                None,
            ),
        )
    }

    pub(super) fn audit_retrain_feat(&self, input: RetrainFeatAudit<'_>) -> Vec<RuleDecision> {
        let RetrainFeatAudit {
            draft: d,
            history,
            before,
            level,
            event_index,
            old,
            new,
        } = input;
        // Evaluate `new`'s prerequisites with `old` already removed so a feat cannot
        // qualify for its own replacement using the feat being retrained away.
        let mut before_without_old = before.clone();
        if let Some(pos) = before_without_old
            .abilities
            .iter()
            .position(|(cat, name)| cat == "FEAT" && name == old)
        {
            before_without_old.abilities.remove(pos);
        }
        let mut out = self.feat_acquisition(
            &before_without_old,
            new,
            level,
            history.recorded_through >= level,
        );

        let (original_level, original_legality) =
            self.audit_original_acquisition_legality(d, history, level, event_index, old, new);
        out.push(original_legality);

        let after_retrain = match d.build_at(level, event_index + 1) {
            Ok(a) => a,
            Err(e) => {
                out.push(decision(
                    level,
                    new,
                    DecisionStatus::Failed,
                    e.to_string(),
                    None,
                ));
                return out;
            }
        };

        let mut broken_dependents: Vec<String> = Vec::new();
        let mut seen: BTreeSet<String> = BTreeSet::new();
        let mut record_dependent = |label: String| {
            let key = label.to_ascii_lowercase();
            if seen.insert(key) {
                broken_dependents.push(label);
            }
        };

        // 1. Feats and prestige classes currently active immediately after retraining
        //    (includes `new` itself to block retraining a prerequisite into its dependent,
        //    as well as previously acquired feats/prestige classes that remain on the build).
        for (_, held_feat) in &after_retrain.abilities {
            if let Some(entity) = self.acquisition_entity(held_feat, true) {
                if self.removing_feat_breaks_entity(&after_retrain, entity, old) {
                    record_dependent(format!("feat `{held_feat}` (active at level {level})"));
                }
            }
        }
        for entry in crate::engine::effective_class_levels(self.pack(), &after_retrain) {
            if self.class(&entry.class_id).is_some_and(|c| c.is_prestige) {
                if let Some(entity) = self.acquisition_entity(&entry.class_id, false) {
                    if self.removing_feat_breaks_entity(&after_retrain, entity, old) {
                        record_dependent(format!(
                            "prestige class `{}` (active at level {level})",
                            entry.class_id
                        ));
                    }
                }
            }
        }

        // 2. Subsequent feat events (index > event_index, same or later character level).
        for (later_idx, later_event) in history.events.iter().enumerate().skip(event_index + 1) {
            let later_feat = match &later_event.action {
                Acquisition::Feat { name } | Acquisition::PoolFeat { name, .. } => name.as_str(),
                Acquisition::RetrainFeat { new: later_new, .. } => later_new.as_str(),
                _ => continue,
            };
            let Some(entity) = self.acquisition_entity(later_feat, true) else {
                continue;
            };
            let Ok(before_later) = d.build_at(later_event.level, later_idx) else {
                continue;
            };
            if self.removing_feat_breaks_entity(&before_later, entity, old) {
                record_dependent(format!("feat `{later_feat}` (level {})", later_event.level));
            }
        }

        // 3. Subsequent class frames (character_level > level): entry prerequisites for
        //    new classes and continuing prestige classes.
        for frame in d
            .advancement
            .iter()
            .filter(|frame| frame.character_level > level)
        {
            let Ok(before_frame) = d.build_at(
                frame.character_level.saturating_sub(1),
                history.events.len(),
            ) else {
                continue;
            };
            for lane in &frame.lanes {
                let is_prestige = self.class(&lane.class_id).is_some_and(|c| c.is_prestige);
                if lane.class_level != 1 && !is_prestige {
                    continue;
                }
                let Some(entity) = self.acquisition_entity(&lane.class_id, false) else {
                    continue;
                };
                if self.removing_feat_breaks_entity(&before_frame, entity, old) {
                    let kind = if is_prestige {
                        "prestige class"
                    } else {
                        "class"
                    };
                    record_dependent(format!(
                        "{kind} `{}` (level {})",
                        lane.class_id, frame.character_level
                    ));
                }
            }
        }

        if !broken_dependents.is_empty() {
            out.push(decision(
                level,
                new,
                DecisionStatus::Failed,
                format!(
                    "Retraining {old} breaks recorded prerequisite(s) required by: {}",
                    broken_dependents.join(", ")
                ),
                None,
            ));
        } else {
            let orig_note = match original_level {
                Some(orig) => {
                    format!("original-acquisition-time prerequisites checked at level {orig}; ")
                }
                None => String::new(),
            };
            out.push(decision(
                level,
                new,
                DecisionStatus::NeedsRuling,
                format!(
                    "Retraining {old}: no recorded feat or class dependency broken; {orig_note}verify external dependencies and PHB II retraining table approval before certifying this replacement"
                ),
                None,
            ));
        }

        out
    }
}
