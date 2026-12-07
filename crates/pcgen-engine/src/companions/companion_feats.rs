//! Independent companion feat acquisition; never evaluates the master's stats.
use crate::{
    animal_companion::subordinates::bond_lifecycle::{self as bond, OptionErrExt},
    CharacterDraft, Engine, EngineError, EngineResult,
};
use pcgen_core::{
    druid::{CompanionFeatChoice, CompanionFeatContext},
    AbilityRef, Predicate,
};

impl Engine {
    pub fn select_companion_feat(
        &self,
        d: &CharacterDraft,
        hit_dice: u32,
        feat: &str,
    ) -> EngineResult<CharacterDraft> {
        let selection = bond::require_active_animal_companion(d, "No active companion")?;
        let base = selection
            .base_profile
            .as_ref()
            .ok_evidence("Record the companion base profile first")?;
        let total = base.hit_dice
            + self
                .animal_companion_growth_checked(d, selection)?
                .bonus_hit_dice;
        let next = (base.hit_dice + 1..=total)
            .filter(|hd| hd % 3 == 0)
            .find(|hd| !base.feat_acquisitions.contains_key(hd));
        bond::reject_rule(
            next != Some(hit_dice),
            "Choose the next acquired three-HD feat slot",
        )?;
        bond::reject_rule(
            (base.hit_dice + 1..=hit_dice).any(|hd| {
                !base.skill_allocations.contains_key(&hd)
                    || hd % 4 == 0 && !base.ability_increases.contains_key(&hd)
            }),
            "Record preceding ability and skill choices before selecting this feat",
        )?;
        let stats = self
            .companion_statistics_at_hd(d, selection, Some(hit_dice))?
            .ok_evidence("Companion statistics unavailable")?;
        let entity = self
            .pack()
            .entities
            .iter()
            .find(|entity| {
                entity.category == pcgen_core::EntityCategory::Feat
                    && (entity.id.key.eq_ignore_ascii_case(feat.trim())
                        || entity.name.eq_ignore_ascii_case(feat.trim()))
            })
            .ok_input("Unknown feat in the active rules")?;
        bond::reject_unimpl(
            entity
                .effects
                .iter()
                .any(|effect| matches!(&effect.action, pcgen_core::EffectAction::Choose { .. })),
            "This feat requires a target choice that companion feat acquisition does not yet support",
        )?;
        let mut held_feats = base.base_feats.clone();
        held_feats.extend(
            base.feat_acquisitions
                .range(..hit_dice)
                .map(|(_, choice)| choice.feat_id.clone()),
        );
        bond::reject_rule(
            !entity.name.eq_ignore_ascii_case("Toughness")
                && held_feats
                    .iter()
                    .any(|held| self.companion_feat_matches(held, &entity.name)),
            "This companion already has that feat",
        )?;
        let context = CompanionFeatContext {
            hit_dice,
            scores: stats.scores,
            base_attack_bonus: stats.base_attack_bonus,
            skill_ranks_half: stats.skill_ranks_half,
            held_feats,
        };
        for requirement in &entity.requirements {
            if !self.companion_feat_requirement(requirement, &context)? {
                return Err(EngineError::rule_failure(format!(
                    "Companion does not meet a prerequisite for {} at HD {hit_dice}",
                    entity.name
                )));
            }
        }
        let mut result = d.clone();
        result
            .animal_companion
            .as_mut()
            .and_then(|selection| selection.base_profile.as_mut())
            .ok_rule("No companion profile")?
            .feat_acquisitions
            .insert(
                hit_dice,
                CompanionFeatChoice {
                    feat_id: entity.id.key.clone(),
                    context,
                },
            );
        bond::bump_revision(&mut result.class_play)?;
        Ok(result)
    }

    fn companion_feat_requirement(
        &self,
        requirement: &Predicate,
        context: &CompanionFeatContext,
    ) -> EngineResult<bool> {
        let result = match requirement {
            Predicate::Always => true,
            Predicate::All(items) => {
                let mut valid = true;
                for item in items {
                    valid &= self.companion_feat_requirement(item, context)?;
                }
                valid
            }
            Predicate::Any(items) => {
                let mut valid = false;
                for item in items {
                    valid |= self.companion_feat_requirement(item, context)?;
                }
                valid
            }
            Predicate::Not(item) => !self.companion_feat_requirement(item, context)?,
            Predicate::Stat { stat, min, max } => {
                let score = context
                    .scores
                    .get(stat)
                    .ok_data("Unknown companion prerequisite ability")?;
                min.is_none_or(|minimum| *score >= minimum)
                    && max.is_none_or(|maximum| *score <= maximum)
            }
            Predicate::TotalBab { min } => context.base_attack_bonus >= *min as i32,
            Predicate::HighestClassBab { min } => context.base_attack_bonus >= *min,
            Predicate::CharacterLevel { min, max } | Predicate::HitDice { min, max } => {
                min.is_none_or(|minimum| context.hit_dice >= minimum)
                    && max.is_none_or(|maximum| context.hit_dice <= maximum)
            }
            Predicate::AtLeast { n, items } => {
                let mut met = 0u32;
                for item in items {
                    if self.companion_feat_requirement(item, context)? {
                        met = met.saturating_add(1);
                    }
                }
                met >= *n
            }
            Predicate::HasEntity { entity } if entity.entity_type.eq_ignore_ascii_case("Feat") => {
                context
                    .held_feats
                    .iter()
                    .any(|held| self.companion_feat_matches(held, &entity.key))
            }
            Predicate::AbilityRequirement {
                category,
                wanted,
                excluded,
                min_count,
            } if category.eq_ignore_ascii_case("Feat")
                || category.eq_ignore_ascii_case("Ability") =>
            {
                let matches = |held: &str, wanted: &AbilityRef| match wanted {
                    AbilityRef::Name(name) => self.companion_feat_matches(held, name),
                    AbilityRef::Type(kind) => self.pack().entities.iter().any(|entity| {
                        entity.category == pcgen_core::EntityCategory::Feat
                            && self.companion_feat_matches(held, &entity.id.key)
                            && entity
                                .type_tags
                                .iter()
                                .any(|tag| tag.eq_ignore_ascii_case(kind))
                    }),
                };
                !excluded.iter().any(|name| {
                    context
                        .held_feats
                        .iter()
                        .any(|held| self.companion_feat_matches(held, name))
                }) && (wanted.is_empty()
                    || context
                        .held_feats
                        .iter()
                        .filter(|held| wanted.iter().any(|wanted| matches(held, wanted)))
                        .count()
                        >= (*min_count).max(1) as usize)
            }
            Predicate::SkillRanks { specs, min_count } => {
                specs
                    .iter()
                    .filter(|spec| {
                        self.pack().skills.values().any(|skill| {
                            (if spec.is_type {
                                skill
                                    .type_tags
                                    .iter()
                                    .any(|tag| tag.eq_ignore_ascii_case(&spec.name))
                            } else {
                                skill.name.eq_ignore_ascii_case(&spec.name)
                                    || skill.id.eq_ignore_ascii_case(&spec.name)
                            }) && context
                                .skill_ranks_half
                                .get(&skill.name)
                                .copied()
                                .unwrap_or(0)
                                / 2
                                >= spec.min_ranks
                        })
                    })
                    .count()
                    >= (*min_count).max(1) as usize
            }
            _ => {
                return Err(EngineError::not_implemented(format!(
                    "Companion prerequisite is not implemented: {requirement:?}"
                )))
            }
        };
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pcgen_core::CompiledRulePack;
    use std::collections::BTreeMap;

    #[test]
    fn companion_feat_requirement_evaluates_highest_class_bab_hit_dice_and_at_least() {
        let engine = Engine::new(CompiledRulePack::default());
        let ctx = CompanionFeatContext {
            hit_dice: 6,
            scores: BTreeMap::from([("STR".to_string(), 15), ("DEX".to_string(), 14)]),
            base_attack_bonus: 4,
            skill_ranks_half: BTreeMap::new(),
            held_feats: vec!["Dodge".to_string()],
        };

        assert_eq!(
            engine.companion_feat_requirement(&Predicate::HighestClassBab { min: 4 }, &ctx),
            Ok(true)
        );
        assert_eq!(
            engine.companion_feat_requirement(&Predicate::HighestClassBab { min: 5 }, &ctx),
            Ok(false)
        );
        assert_eq!(
            engine.companion_feat_requirement(
                &Predicate::HitDice {
                    min: Some(4),
                    max: Some(8),
                },
                &ctx
            ),
            Ok(true)
        );
        assert_eq!(
            engine.companion_feat_requirement(
                &Predicate::HitDice {
                    min: Some(7),
                    max: None,
                },
                &ctx
            ),
            Ok(false)
        );
        let at_least_two = Predicate::AtLeast {
            n: 2,
            items: vec![
                Predicate::HighestClassBab { min: 4 },
                Predicate::HitDice {
                    min: Some(6),
                    max: None,
                },
                Predicate::HitDice {
                    min: Some(9),
                    max: None,
                },
            ],
        };
        assert_eq!(
            engine.companion_feat_requirement(&at_least_two, &ctx),
            Ok(true)
        );
        let at_least_three = Predicate::AtLeast {
            n: 3,
            items: vec![
                Predicate::HighestClassBab { min: 4 },
                Predicate::HitDice {
                    min: Some(6),
                    max: None,
                },
                Predicate::HitDice {
                    min: Some(9),
                    max: None,
                },
            ],
        };
        assert_eq!(
            engine.companion_feat_requirement(&at_least_three, &ctx),
            Ok(false)
        );
    }
}
