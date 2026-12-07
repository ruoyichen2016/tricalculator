//! Creature trait aggregation (vision, DR, SR, natural attacks, reach, move clones).

use super::stats::{effective_class_levels, normalized_name};
use super::Engine;
use crate::draft::{CharacterDraft, ClassLevelSummary};
use pcgen_core::CompiledRulePack;

/// Aggregated creature traits merged from all active owner entities.
#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct CreatureTraitAccumulator {
    pub(super) vision: Vec<String>,
    pub(super) damage_reduction: Vec<String>,
    pub(super) spell_resistance: Option<i32>,
    pub(super) natural_attacks: Vec<pcgen_core::NaturalAttack>,
    pub(super) reach_feet: Option<i32>,
    pub(super) reach_mult: Option<i32>,
    pub(super) unarmed_damage: Vec<String>,
    pub(super) unarmed_mult: Option<i32>,
    pub(super) attack_cycle: Vec<String>,
    pub(super) move_clone: Vec<String>,
}

impl Engine {
    pub(super) fn creature_traits(
        &self,
        draft: &CharacterDraft,
        effect_state: &crate::effects::EffectState,
        diagnostics: &mut Vec<String>,
    ) -> CreatureTraitAccumulator {
        let mut merged = CreatureTraitAccumulator::default();
        let class_levels = effective_class_levels(&self.pack, draft);

        let pack_index = self.effect_index();
        for &idx in &pack_index.trait_bearing_entities {
            let entity = &self.pack.entities[idx];
            if !entity_is_active_for_traits(self.pack(), entity, draft, effect_state, &class_levels)
            {
                continue;
            }
            merge_creature_traits(
                &entity.traits,
                &mut merged,
                draft,
                effect_state,
                &entity.id.key,
                diagnostics,
            );
        }
        for traits in self.equipmod_traits(draft) {
            merge_creature_traits(
                &traits,
                &mut merged,
                draft,
                effect_state,
                "equipment modifier",
                diagnostics,
            );
        }

        if let Some(body) = &effect_state.creature_body {
            merged.vision.extend(body.granted_vision.iter().cloned());
        }
        apply_native_vision_modes(draft, &mut merged.vision, diagnostics);
        apply_native_damage_reductions(draft, &mut merged.damage_reduction, diagnostics);
        merged.natural_attacks.sort();
        merged.natural_attacks.dedup();
        merged.unarmed_damage.sort();
        merged.unarmed_damage.dedup();
        merged.attack_cycle.sort();
        merged.attack_cycle.dedup();
        merged.move_clone.sort();
        merged.move_clone.dedup();
        merged
    }

    /// Creature traits contributed by equipment modifiers (`EQMOD`)
    /// referenced by the character's equipped items.
    fn equipmod_traits(&self, draft: &CharacterDraft) -> Vec<pcgen_core::CreatureTraits> {
        let mut traits = Vec::new();
        for item in &draft.equipment {
            if crate::play_queries::druid_actions::equipment_is_melded(draft, item) {
                continue;
            }
            let key = item.trim().to_ascii_lowercase();
            let item_mods = self
                .pack
                .equipment
                .get(item.trim())
                .or_else(|| {
                    self.pack
                        .equipment
                        .iter()
                        .find(|(k, def)| {
                            k.eq_ignore_ascii_case(item.trim())
                                || def.name.eq_ignore_ascii_case(item.trim())
                        })
                        .map(|(_, def)| def)
                })
                .map(|def| def.equipment_mods.as_slice())
                .unwrap_or(&[]);
            let draft_mods = draft
                .equipment_modifiers
                .get(&key)
                .map(Vec::as_slice)
                .unwrap_or(&[]);
            for modifier in item_mods.iter().chain(draft_mods.iter()) {
                if let Some(definition) = self.equipment_modifier(modifier) {
                    if definition.traits != pcgen_core::CreatureTraits::default() {
                        traits.push(definition.traits.clone());
                    }
                }
            }
        }
        traits
    }
}

fn apply_native_vision_modes(
    draft: &CharacterDraft,
    vision: &mut Vec<String>,
    diagnostics: &mut Vec<String>,
) {
    vision.sort();
    if draft.level_in_class("Ninja") >= 16 && !draft.class_play.combat.tactics.ninja_ki_suppressed {
        vision.push("Ghost Sight (invisible and ethereal creatures)".into());
    }
    if draft.level_in_class("Scout") >= 10 {
        vision.push("Blindsense (30 feet)".into());
    }
    if draft.level_in_class("Scout") >= 20 {
        vision.push("Blindsight (30 feet)".into());
    }
    vision.extend(crate::play_queries::warlock_skill_invocations::vision_modes(draft));
    if let Err(error) =
        crate::play_queries::mantle_senses::apply_light_darkness_vision(draft, vision)
    {
        diagnostics.push(error.to_string());
    }
    vision.sort();
    vision.dedup();
}

fn apply_native_damage_reductions(
    draft: &CharacterDraft,
    damage_reduction: &mut Vec<String>,
    diagnostics: &mut Vec<String>,
) {
    // Compatibility sheet projection of independently typed class rules.
    // Runtime physical mitigation consumes the native rules directly.
    for rule in crate::play_queries::combat::native_class_reductions(draft) {
        let bypass = if rule.bypass.is_empty() {
            "-"
        } else if rule.bypass == vec![vec![pcgen_core::combat::WeaponTrait::ColdIron]] {
            "Cold Iron"
        } else {
            "Magic"
        };
        damage_reduction.push(format!("{}/{bypass}", rule.amount));
    }
    match crate::play_queries::favored_soul::damage_reduction(draft) {
        Ok(Some(rule)) => {
            let bypass = if rule.bypass == vec![vec![pcgen_core::combat::WeaponTrait::Silver]] {
                "Silver"
            } else {
                "Cold Iron"
            };
            damage_reduction.push(format!("{}/{bypass}", rule.amount));
        }
        Ok(None) => {}
        Err(error) => diagnostics.push(error.to_string()),
    }
    // Same-type reductions do not stack: keep the highest per bypass type.
    *damage_reduction = pcgen_core::collapse_damage_reduction(damage_reduction);
}

fn merge_creature_traits(
    traits: &pcgen_core::CreatureTraits,
    merged: &mut CreatureTraitAccumulator,
    draft: &CharacterDraft,
    state: &crate::effects::EffectState,
    owner: &str,
    diagnostics: &mut Vec<String>,
) {
    merged.vision.extend(traits.vision.iter().cloned());
    // Each entry carries its own gate (`5/Magic|PRELEVEL:MIN=4`).  Passing the
    // raw string through meant the snapshot showed both entries of a Celestial
    // at level 1, conditions and all.
    for entry in &traits.damage_reduction {
        if !crate::effects::predicate_holds(entry.condition.as_ref(), draft, state) {
            continue;
        }
        let Some((raw, bypass)) = entry.value.rsplit_once('/') else {
            diagnostics.push(format!("creature `{owner}`: invalid DR {}", entry.value));
            continue;
        };
        let value = crate::derived::report(
            pcgen_formula::Formula::parse(raw)
                .and_then(|formula| formula.eval_i32(state))
                .map_err(|error| {
                    crate::derived::context(error, &format!("creature `{owner}` DR"), raw)
                }),
            diagnostics,
        );
        if let Some(value) = value {
            if value < 0 {
                diagnostics.push(format!("creature `{owner}`: negative DR {value}"));
            } else {
                merged.damage_reduction.push(format!("{value}/{bypass}"));
            }
        }
    }
    merged
        .natural_attacks
        .extend(traits.natural_attacks.iter().cloned());
    merged
        .unarmed_damage
        .extend(traits.unarmed_damage.iter().cloned());
    merged
        .attack_cycle
        .extend(traits.attack_cycle.iter().cloned());
    merged.move_clone.extend(traits.move_clone.iter().cloned());
    if let Some(value) = traits.reach_feet {
        merged.reach_feet = Some(
            merged
                .reach_feet
                .map_or(value, |current| current.max(value)),
        );
    }
    if let Some(value) = traits.reach_mult {
        merged.reach_mult = Some(
            merged
                .reach_mult
                .map_or(value, |current| current.max(value)),
        );
    }
    if let Some(value) = traits.unarmed_mult {
        merged.unarmed_mult = Some(
            merged
                .unarmed_mult
                .map_or(value, |current| current.max(value)),
        );
    }
    if let Some(raw) = &traits.spell_resistance {
        let value = crate::derived::report(
            pcgen_formula::Formula::parse(raw)
                .and_then(|formula| formula.eval_i32(state))
                .map_err(|error| {
                    crate::derived::context(error, &format!("creature `{owner}` SR"), raw)
                }),
            diagnostics,
        );
        if let Some(value) = value {
            merged.spell_resistance = Some(
                merged
                    .spell_resistance
                    .map_or(value, |current| current.max(value)),
            );
        }
    }
}

fn entity_is_active_for_traits(
    pack: &CompiledRulePack,
    entity: &pcgen_core::CompiledEntity,
    draft: &CharacterDraft,
    effect_state: &crate::effects::EffectState,
    class_levels: &[ClassLevelSummary],
) -> bool {
    match &entity.category {
        pcgen_core::EntityCategory::Race => {
            normalized_name(&entity.id.key) == normalized_name(&draft.race_id)
                || normalized_name(&entity.name) == normalized_name(&draft.race_id)
        }
        pcgen_core::EntityCategory::Template => effect_state.templates.iter().any(|template| {
            normalized_name(template) == normalized_name(&entity.id.key)
                || normalized_name(template) == normalized_name(&entity.name)
        }),
        pcgen_core::EntityCategory::Class => class_levels.iter().any(|class_level| {
            normalized_name(&class_level.class_id) == normalized_name(&entity.id.key)
                || normalized_name(&class_level.class_id) == normalized_name(&entity.name)
        }),
        pcgen_core::EntityCategory::ClassLevel => {
            entity
                .id
                .key
                .split_once('#')
                .is_some_and(|(class_id, level)| {
                    crate::effects::class_level_is_active(
                        class_levels,
                        class_id,
                        level.parse::<u32>().unwrap_or(0),
                    )
                })
        }
        pcgen_core::EntityCategory::Ability | pcgen_core::EntityCategory::Feat => {
            crate::effects::ability_matches_draft(pack, draft, entity)
                || effect_state.active_abilities.iter().any(|ability| {
                    ability.eq_ignore_ascii_case(&entity.id.key)
                        || ability.eq_ignore_ascii_case(&entity.name)
                })
        }
        pcgen_core::EntityCategory::Equipment => {
            crate::effects::equipment_matches_draft(draft, entity)
        }
        _ => false,
    }
}
