//! Independent companion feat acquisition; never evaluates the master's stats.
use crate::{CharacterDraft, Engine};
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
    ) -> Result<CharacterDraft, String> {
        let selection = d
            .animal_companion
            .as_ref()
            .filter(|_| !d.class_play.companions.animal_companion_retired)
            .ok_or("No active companion")?;
        let base = selection
            .base_profile
            .as_ref()
            .ok_or("Record the companion base profile first")?;
        let total = base.hit_dice + self.animal_companion_growth(d, selection)?.bonus_hit_dice;
        let next = (base.hit_dice + 1..=total)
            .filter(|hd| hd % 3 == 0)
            .find(|hd| !base.feat_acquisitions.contains_key(hd));
        if next != Some(hit_dice) {
            return Err("Choose the next acquired three-HD feat slot".into());
        }
        if (base.hit_dice + 1..=hit_dice).any(|hd| {
            !base.skill_allocations.contains_key(&hd)
                || hd % 4 == 0 && !base.ability_increases.contains_key(&hd)
        }) {
            return Err(
                "Record preceding ability and skill choices before selecting this feat".into(),
            );
        }
        let stats = self
            .companion_statistics_at_hd(d, selection, Some(hit_dice))?
            .ok_or("Companion statistics unavailable")?;
        let entity = self
            .pack()
            .entities
            .iter()
            .find(|entity| {
                entity.category == pcgen_core::EntityCategory::Feat
                    && (entity.id.key.eq_ignore_ascii_case(feat.trim())
                        || entity.name.eq_ignore_ascii_case(feat.trim()))
            })
            .ok_or("Unknown feat in the active rules")?;
        if entity
            .effects
            .iter()
            .any(|effect| matches!(&effect.action, pcgen_core::EffectAction::Choose { .. }))
        {
            return Err("This feat requires a target choice that companion feat acquisition does not yet support".into());
        }
        let mut held_feats = base.base_feats.clone();
        held_feats.extend(
            base.feat_acquisitions
                .range(..hit_dice)
                .map(|(_, choice)| choice.feat_id.clone()),
        );
        if !entity.name.eq_ignore_ascii_case("Toughness")
            && held_feats
                .iter()
                .any(|held| self.companion_feat_matches(held, &entity.name))
        {
            return Err("This companion already has that feat".into());
        }
        let context = CompanionFeatContext {
            hit_dice,
            scores: stats.scores,
            base_attack_bonus: stats.base_attack_bonus,
            skill_ranks_half: stats.skill_ranks_half,
            held_feats,
        };
        for requirement in &entity.requirements {
            if !self.companion_feat_requirement(requirement, &context)? {
                return Err(format!(
                    "Companion does not meet a prerequisite for {} at HD {hit_dice}",
                    entity.name
                ));
            }
        }
        let mut result = d.clone();
        result
            .animal_companion
            .as_mut()
            .and_then(|selection| selection.base_profile.as_mut())
            .ok_or("No companion profile")?
            .feat_acquisitions
            .insert(
                hit_dice,
                CompanionFeatChoice {
                    feat_id: entity.id.key.clone(),
                    context,
                },
            );
        result.class_play.revision = result
            .class_play
            .revision
            .checked_add(1)
            .ok_or("Revision overflow")?;
        Ok(result)
    }

    pub(crate) fn companion_feat_matches(&self, held: &str, wanted: &str) -> bool {
        held.eq_ignore_ascii_case(wanted)
            || self.pack().entities.iter().any(|entity| {
                entity.category == pcgen_core::EntityCategory::Feat
                    && (entity.id.key.eq_ignore_ascii_case(held)
                        || entity.name.eq_ignore_ascii_case(held))
                    && (entity.id.key.eq_ignore_ascii_case(wanted)
                        || entity.name.eq_ignore_ascii_case(wanted))
            })
    }

    fn companion_feat_requirement(
        &self,
        requirement: &Predicate,
        context: &CompanionFeatContext,
    ) -> Result<bool, String> {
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
                    .ok_or("Unknown companion prerequisite ability")?;
                min.is_none_or(|minimum| *score >= minimum)
                    && max.is_none_or(|maximum| *score <= maximum)
            }
            Predicate::TotalBab { min } => context.base_attack_bonus >= *min as i32,
            Predicate::CharacterLevel { min, max } => {
                min.is_none_or(|minimum| context.hit_dice >= minimum)
                    && max.is_none_or(|maximum| context.hit_dice <= maximum)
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
                return Err(format!(
                    "Companion prerequisite is not implemented: {requirement:?}"
                ))
            }
        };
        Ok(result)
    }
}
