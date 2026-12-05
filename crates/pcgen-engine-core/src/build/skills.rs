//! Per-level skill-point budget and skill rank cap auditing.

use super::decision;
use crate::{effects::EffectState, CharacterDraft, Engine};
use pcgen_core::{build::*, AdvancementFrame};
use std::collections::BTreeSet;

const SKILL_EPSILON: f64 = 1e-9;

fn format_points(points: f64) -> String {
    if (points - points.round()).abs() < SKILL_EPSILON {
        format!("{}", points.round() as i64)
    } else {
        format!("{points:.1}")
    }
}

impl Engine {
    /// Permanent Intelligence modifier active at this character level (initial score +
    /// level-up increases + racial/template adjustments + stat minimums, excluding gear).
    pub(super) fn effective_int_modifier(
        &self,
        after: &CharacterDraft,
        state: &EffectState,
    ) -> i32 {
        let mut score = after.stats.get("INT").copied().unwrap_or(10);
        if let Some(race) = self.race(&after.race_id) {
            if let Some(adj) = race.ability_adjustments.get("INT") {
                score += adj;
            }
        }
        for (target, value) in &state.external_modifiers {
            if let Some(stats_part) = target.strip_prefix("STAT.") {
                for stat in stats_part.split(',') {
                    if stat.trim().eq_ignore_ascii_case("INT") {
                        score += value;
                    }
                }
            }
        }
        let mut min_int: Option<i32> = None;
        if let Some(race) = self.race(&after.race_id) {
            for (stat, minimum) in &race.stat_minimums {
                if stat.eq_ignore_ascii_case("INT") {
                    min_int = Some(min_int.map_or(*minimum, |cur| cur.max(*minimum)));
                }
            }
        }
        for template_name in &state.templates {
            let template = self.pack().templates.get(template_name).or_else(|| {
                self.pack()
                    .templates
                    .iter()
                    .find(|(key, t)| {
                        key.eq_ignore_ascii_case(template_name)
                            || t.name.eq_ignore_ascii_case(template_name)
                    })
                    .map(|(_, t)| t)
            });
            if let Some(template) = template {
                for (stat, minimum) in &template.stat_minimums {
                    if stat.eq_ignore_ascii_case("INT") {
                        min_int = Some(min_int.map_or(*minimum, |cur| cur.max(*minimum)));
                    }
                }
            }
        }
        if let Some(minimum) = min_int {
            score = score.max(minimum);
        }
        (score - 10).div_euclid(2)
    }

    /// Compute the skill-point budget for one advancement frame using progression rules,
    /// racial bonus skill points, first-level multiplier, and Gestalt max-of-lanes.
    fn level_skill_budget(
        &self,
        frame: &AdvancementFrame,
        after: &CharacterDraft,
        int_mod: i32,
    ) -> Option<u32> {
        let race = self.race(&after.race_id);
        let frame_lens = self.effective_frame_lens(after, frame.character_level);
        let first_level = frame.character_level == 1
            && frame_lens.skill_rank_model == pcgen_core::rule_lens::SkillRankModel::Dnd35QuadFirst;
        let mut best: Option<u32> = None;
        for lane in &frame.lanes {
            let suppressed = self.class(&lane.class_id).is_some_and(|c| {
                c.level_do_not_add
                    .get(&lane.class_level)
                    .is_some_and(|items| {
                        items
                            .iter()
                            .any(|item| item.eq_ignore_ascii_case("SKILLPOINTS"))
                    })
            });
            let Some(base_prog) = crate::progression::find_progression(self.pack(), &lane.class_id)
            else {
                continue;
            };
            let points = if suppressed {
                0
            } else {
                let adjusted = crate::progression::variant_adjusted_progression(
                    self.pack(),
                    after,
                    &lane.class_id,
                    base_prog,
                );
                crate::progression::skill_points_for_level(&adjusted, race, int_mod, first_level)
            };
            best = Some(best.map_or(points, |cur| cur.max(points)));
        }
        best
    }

    /// Class skills governing skill-point purchase cost (1 pt vs 2 pts per rank) for
    /// `frame`. Per D&D 3.5e RAW, purchase cost uses the class(es) taken at this level
    /// (union across Gestalt lanes), whereas rank caps use the union of all character classes.
    fn level_purchase_class_skills(
        &self,
        frame: &AdvancementFrame,
        after: &CharacterDraft,
        state: &EffectState,
    ) -> BTreeSet<String> {
        let all_prior_in_frame = after.advancement.iter().all(|f| {
            f.lanes.iter().all(|prior_lane| {
                frame
                    .lanes
                    .iter()
                    .any(|cur| cur.class_id.eq_ignore_ascii_case(&prior_lane.class_id))
            })
        });
        if all_prior_in_frame {
            return state.class_skills.clone();
        }
        let mut names = BTreeSet::new();
        for lane in &frame.lanes {
            names.extend(crate::effects::class_skill_names_for_class(
                self.pack(),
                after,
                &lane.class_id,
            ));
        }
        names
    }

    pub(super) fn audit_level_skill_budget(
        &self,
        frame: &AdvancementFrame,
        after: &CharacterDraft,
        state: &EffectState,
        history: &BuildHistory,
    ) -> Option<RuleDecision> {
        let level = frame.character_level;
        let int_mod = self.effective_int_modifier(after, state);
        let budget = self.level_skill_budget(frame, after, int_mod)?;
        let level_skills: Vec<(&str, f64)> = history
            .events
            .iter()
            .filter(|e| e.level == level)
            .filter_map(|e| match &e.action {
                Acquisition::Skill { name, ranks } => Some((name.as_str(), *ranks)),
                _ => None,
            })
            .collect();

        let frame_lens = self.effective_frame_lens(after, level);
        let pf1_flat_cost =
            frame_lens.skill_rank_model == pcgen_core::rule_lens::SkillRankModel::Pf1ClassBonus;
        let spent = if level_skills.is_empty() {
            0.0
        } else if pf1_flat_cost {
            level_skills.iter().map(|(_, ranks)| *ranks).sum::<f64>()
        } else {
            let has_able_learner = after
                .abilities
                .iter()
                .any(|(_, name)| name.eq_ignore_ascii_case("Able Learner"));
            let purchase_class_skills = if has_able_learner {
                BTreeSet::new()
            } else {
                self.level_purchase_class_skills(frame, after, state)
            };
            level_skills
                .iter()
                .map(|(name, ranks)| {
                    let is_class_cost = has_able_learner
                        || purchase_class_skills.contains(&name.to_ascii_lowercase());
                    pcgen_core::skill_rules::points_for_ranks(*ranks, is_class_cost)
                })
                .sum::<f64>()
        };

        let budget_f = f64::from(budget);
        let spent_text = format_points(spent);
        if spent > budget_f + SKILL_EPSILON {
            Some(decision(
                level,
                "Skill points",
                DecisionStatus::Failed,
                format!(
                    "Spent {spent_text} skill point(s), exceeding level {level} budget of {budget} (INT mod {int_mod:+})"
                ),
                None,
            ))
        } else if history.recorded_through >= level {
            let unspent = (budget_f - spent).max(0.0);
            let suffix = if unspent > SKILL_EPSILON {
                format!(" ({} unspent)", format_points(unspent))
            } else {
                String::new()
            };
            Some(decision(
                level,
                "Skill points",
                DecisionStatus::Satisfied,
                format!("Spent {spent_text} of {budget} skill points{suffix}"),
                None,
            ))
        } else {
            Some(decision(
                level,
                "Skill points",
                DecisionStatus::MissingEvidence,
                format!(
                    "Skill spending at level {level} is not completely recorded ({spent_text} of {budget} recorded)"
                ),
                None,
            ))
        }
    }

    pub(super) fn audit_skill_rank_cap(
        &self,
        before: &CharacterDraft,
        level: u32,
        name: &str,
        ranks: f64,
    ) -> RuleDecision {
        let state = self.apply_effects(before);
        let frame_lens = self.effective_frame_lens(before, level);
        let cap = if frame_lens.skill_rank_model
            == pcgen_core::rule_lens::SkillRankModel::Pf1ClassBonus
        {
            f64::from(level)
        } else {
            pcgen_core::skill_rules::max_rank(
                level,
                state.class_skills.contains(&name.to_ascii_lowercase()),
            )
        };
        let total = before.skills.get(name).unwrap_or(&0.0) + ranks;
        decision(
            level,
            name,
            if total <= cap {
                DecisionStatus::Satisfied
            } else {
                DecisionStatus::Failed
            },
            format!("{total} ranks after acquisition; maximum {cap}"),
            None,
        )
    }
}
