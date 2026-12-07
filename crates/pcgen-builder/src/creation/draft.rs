//! Character draft creation and validation against a compiled rule pack.

use super::ancestry::{
    resolve_acquired_templates, resolve_and_validate_arts, validate_draft_creature_body,
};
use super::archetypes::{slugify_segment, validate_archetype_stack, validate_draft_archetypes};
use super::fcb::{validate_and_merge_fcb_choices, FcbValidationContext};
use super::{
    average_hit_die_for_variants, average_hit_points, canonical_ability_category, canonical_class,
    canonical_equipment, canonical_race, canonical_skill, canonical_spell, canonical_template,
    equipment_cost, resolve_substitution_level, slug, spell_class_level_for_classes,
    spell_display_name, CreateAdvancementFrame, CreateRequest, CreateSpell, ABILITY_KEYS,
};
use crate::point_buy;
use crate::BuilderError;
use pcgen_core::coords::SlotPath;
use pcgen_core::decisions::{DecisionBinding, DecisionRecord};
use pcgen_core::{AdvancementFrame, AdvancementLane, CompiledRulePack, LaneId};
use pcgen_engine_core::{CharacterDraft, DraftSpell};
use std::collections::BTreeMap;

/// Build a `CharacterDraft` from a creation request, validating against the
/// compiled rule pack.
///
/// Prefer [`create_draft_with_engine`] when an [`pcgen_engine_core::Engine`] (or
/// shared `Arc<CompiledRulePack>` via [`pcgen_engine_core::Engine::from_arc`]) is
/// already available so skill-budget validation avoids cloning the rule pack.
pub fn create_draft(
    pack: &CompiledRulePack,
    request: &CreateRequest,
) -> Result<CharacterDraft, BuilderError> {
    create_draft_impl(pack, None, request)
}

/// Build a `CharacterDraft` from a creation request using an existing
/// [`pcgen_engine_core::Engine`], reusing its shared `Arc<CompiledRulePack>` and
/// cached effect index without cloning the rule pack.
pub fn create_draft_with_engine(
    engine: &pcgen_engine_core::Engine,
    request: &CreateRequest,
) -> Result<CharacterDraft, BuilderError> {
    create_draft_impl(engine.pack(), Some(engine), request)
}

fn create_draft_impl(
    pack: &CompiledRulePack,
    engine: Option<&pcgen_engine_core::Engine>,
    request: &CreateRequest,
) -> Result<CharacterDraft, BuilderError> {
    let race_id = canonical_race(pack, &request.race)
        .ok_or_else(|| BuilderError::UnknownRace(request.race.clone()))?;
    let stats = resolve_stats(request)?;
    let skills = resolve_skills(pack, &request.skills)?;
    let abilities = resolve_abilities(pack, &request.abilities)?;
    let equipment = resolve_equipment(pack, &request.equipment, request.equipment_budget)?;
    let templates = resolve_templates(pack, &request.templates)?;
    let (class_ids, mut advancement) = build_advancement(pack, request)?;
    let total_level = advancement.len().max(1) as u32;
    let racial_trait_patches =
        resolve_and_validate_arts(pack, &race_id, &request.racial_trait_patches)?;
    let acquired_templates =
        resolve_acquired_templates(pack, &request.acquired_templates, total_level)?;
    let mut decisions = Vec::new();
    if !request.archetypes.is_empty() {
        let primary_class = class_ids.first().cloned().unwrap_or_default();
        let preview = validate_archetype_stack(pack, &primary_class, &request.archetypes)?;
        apply_archetype_stack_to_advancement(
            &primary_class,
            &preview,
            &mut advancement,
            &mut decisions,
        );
    }
    let rank_model = request
        .active_lens_id
        .as_ref()
        .and_then(|id| pack.rule_lenses.get(id))
        .map(|lens| lens.frame.skill_rank_model)
        .unwrap_or_else(|| pack.active_rule_lens().frame.skill_rank_model);
    let spent_skill_points = validate_skill_ranks(pack, &advancement, &skills, rank_model)?;
    let spells = resolve_create_spells(pack, &request.spells, &class_ids)?;
    let fcb_ctx = FcbValidationContext {
        pack,
        active_lens_id: request.active_lens_id.as_ref(),
        race_id: &race_id,
        abilities: &abilities,
        advancement: &advancement,
    };
    let fcb_choices = validate_and_merge_fcb_choices(&fcb_ctx, &[], &request.fcb_choices, 1)?;

    let mut draft = CharacterDraft {
        id: if request.id.trim().is_empty() {
            slug(&request.name)
        } else {
            request.id.clone()
        },
        name: request.name.clone(),
        race_id,
        campaign: request.campaign.clone(),
        alignment: request.alignment.clone(),
        stats,
        advancement,
        skills,
        spells,
        equipment,
        templates,
        acquired_templates,
        racial_trait_patches,
        abilities,
        deity: request.deity.clone(),
        domains: request.domains.clone(),
        active_lens_id: request.active_lens_id.clone(),
        horizon_lens: request.horizon_lens.clone(),
        decisions,
        fcb_choices,
        ..CharacterDraft::default()
    };
    validate_draft_archetypes(pack, &draft)?;
    validate_draft_creature_body(pack, &draft)?;
    draft.required_extensions = crate::extension_quarantine::compute_minimal_extension_pins(
        &draft,
        &pack.mounted_extensions,
    );

    validate_skill_budget(pack, engine, &draft, spent_skill_points)?;
    draft.id = crate::sanitize_id(&draft.id).unwrap_or_else(|_| "character".to_string());
    Ok(draft)
}

fn apply_archetype_stack_to_advancement(
    class_id: &str,
    preview: &super::archetypes::ArchetypeStackPreview,
    advancement: &mut [AdvancementFrame],
    decisions: &mut Vec<DecisionRecord>,
) {
    let mut matching_lanes: Vec<&mut AdvancementLane> = advancement
        .iter_mut()
        .flat_map(|f| f.lanes.iter_mut())
        .filter(|l| l.class_id.eq_ignore_ascii_case(class_id))
        .collect();
    for (idx, entry) in preview.archetypes.iter().enumerate() {
        if let Some(lane) = matching_lanes.get_mut(idx) {
            if lane.archetype.is_none() {
                lane.archetype = Some(entry.id.clone());
            }
        }
    }
    if preview.archetypes.len() >= 2 {
        let slot_path = SlotPath::new(format!("features.{}.archetypes", slugify_segment(class_id)));
        let chain: Vec<String> = preview.archetypes.iter().map(|e| e.id.clone()).collect();
        let mut rec = DecisionRecord::permanent(slot_path, 1, String::new())
            .with_owner_class(class_id.to_string());
        rec.binding = DecisionBinding::BoundChain(chain);
        decisions.push(rec);
    }
}

fn resolve_stats(request: &CreateRequest) -> Result<BTreeMap<String, i32>, BuilderError> {
    let mut stats = BTreeMap::new();
    for key in ABILITY_KEYS {
        stats.insert(key.to_string(), 10);
    }
    for (key, value) in &request.stats {
        let key = key.to_ascii_uppercase();
        if !ABILITY_KEYS.contains(&key.as_str()) {
            return Err(BuilderError::InvalidAbilityScore(key));
        }
        stats.insert(key, *value);
    }
    if let Some(budget) = request.point_buy_budget {
        point_buy::validate(&stats, budget)?;
    }
    Ok(stats)
}

fn resolve_skills(
    pack: &CompiledRulePack,
    requested: &BTreeMap<String, f64>,
) -> Result<BTreeMap<String, f64>, BuilderError> {
    let mut skills = BTreeMap::new();
    for (name, ranks) in requested {
        if *ranks < 0.0 {
            return Err(BuilderError::InvalidSkillRank(name.clone()));
        }
        let key =
            canonical_skill(pack, name).ok_or_else(|| BuilderError::UnknownSkill(name.clone()))?;
        skills.insert(key, *ranks);
    }
    Ok(skills)
}

fn resolve_abilities(
    pack: &CompiledRulePack,
    requested: &[(String, String)],
) -> Result<Vec<(String, String)>, BuilderError> {
    let mut abilities = Vec::new();
    for (category, key) in requested {
        if category.trim().is_empty() || key.trim().is_empty() {
            return Err(BuilderError::InvalidAbility(key.clone()));
        }
        // Ability categories are data-dependent; keep the user-provided value
        // when the pack has no matching typed category yet.
        let category =
            canonical_ability_category(pack, category).unwrap_or_else(|| category.clone());
        abilities.push((category, key.clone()));
    }
    Ok(abilities)
}

fn resolve_equipment(
    pack: &CompiledRulePack,
    requested: &[String],
    budget: Option<f64>,
) -> Result<Vec<String>, BuilderError> {
    let mut equipment = Vec::new();
    for item in requested {
        let key = canonical_equipment(pack, item)
            .ok_or_else(|| BuilderError::UnknownEquipment(item.clone()))?;
        equipment.push(key);
    }
    if let Some(budget) = budget {
        let spent = equipment_cost(pack, &equipment);
        if spent > budget + 1e-9 {
            return Err(BuilderError::EquipmentBudgetExceeded { spent, budget });
        }
    }
    Ok(equipment)
}

fn resolve_templates(
    pack: &CompiledRulePack,
    requested: &[String],
) -> Result<Vec<String>, BuilderError> {
    let mut templates = Vec::new();
    for template in requested {
        let template_id = canonical_template(pack, template)
            .ok_or_else(|| BuilderError::UnknownTemplate(template.clone()))?;
        templates.push(template_id);
    }
    Ok(templates)
}

/// Resolve class progression: either an explicit per-level advancement
/// (normal multiclass or Gestalt) or the legacy single-class request.
fn build_advancement(
    pack: &CompiledRulePack,
    request: &CreateRequest,
) -> Result<(Vec<String>, Vec<AdvancementFrame>), BuilderError> {
    if !request.advancement.is_empty() {
        build_explicit_advancement(pack, &request.advancement)
    } else {
        build_single_class_advancement(pack, &request.class_id, request.level)
    }
}

fn build_explicit_advancement(
    pack: &CompiledRulePack,
    frames: &[CreateAdvancementFrame],
) -> Result<(Vec<String>, Vec<AdvancementFrame>), BuilderError> {
    let mut class_ids: Vec<String> = Vec::new();
    let mut advancement = Vec::new();
    let mut lane_levels: BTreeMap<String, u32> = BTreeMap::new();

    for (index, frame) in frames.iter().enumerate() {
        if frame.lanes.is_empty() {
            return Err(BuilderError::InvalidLevel(index as u32 + 1));
        }
        let character_level = if frame.character_level == 0 {
            index as u32 + 1
        } else {
            frame.character_level
        };
        if character_level != index as u32 + 1 || character_level > 20 {
            return Err(BuilderError::InvalidLevel(character_level));
        }

        let mut lanes = Vec::new();
        for (lane_index, lane) in frame.lanes.iter().enumerate() {
            let class_id = canonical_class(pack, &lane.class)
                .ok_or_else(|| BuilderError::UnknownClass(lane.class.clone()))?;
            let lane_id = if frame.lanes.len() == 1 {
                LaneId::primary()
            } else if lane_index == 0 {
                LaneId::new("primary")
            } else {
                LaneId::new(format!("lane-{}", lane_index + 1))
            };
            let next_level = lane_levels.entry(class_id.clone()).or_insert(0);
            *next_level += 1;
            if let Some(class) = pack.classes.get(&class_id) {
                if class.max_level > 0 && *next_level > class.max_level {
                    return Err(BuilderError::InvalidLevel(*next_level));
                }
            }
            let hit_points = lane.hit_points_gained.unwrap_or_else(|| {
                average_hit_die_for_variants(
                    pack,
                    &class_id,
                    lane.archetype.as_deref(),
                    lane.substitution_level.as_deref(),
                )
            });
            let mut advancement_lane =
                AdvancementLane::new(lane_id, class_id.clone(), *next_level, hit_points, 0);
            if let Some(archetype) = &lane.archetype {
                advancement_lane = advancement_lane.with_archetype(archetype.clone());
            }
            if let Some(substitution_level) = &lane.substitution_level {
                let variant_id =
                    resolve_substitution_level(pack, &class_id, *next_level, substitution_level)?;
                advancement_lane = advancement_lane.with_substitution_level(variant_id);
            }
            if let Some(subclass) = &lane.subclass {
                advancement_lane = advancement_lane.with_subclass(subclass.clone());
            }
            lanes.push(advancement_lane);
            if !class_ids.contains(&class_id) {
                class_ids.push(class_id);
            }
        }
        advancement.push(AdvancementFrame::new(character_level, lanes));
    }

    Ok((class_ids, advancement))
}

fn build_single_class_advancement(
    pack: &CompiledRulePack,
    requested_class: &str,
    level: u32,
) -> Result<(Vec<String>, Vec<AdvancementFrame>), BuilderError> {
    let class_id = canonical_class(pack, requested_class)
        .ok_or_else(|| BuilderError::UnknownClass(requested_class.to_string()))?;
    if level == 0 || level > 20 {
        return Err(BuilderError::InvalidLevel(level));
    }
    if let Some(class) = pack.classes.get(&class_id) {
        if class.max_level > 0 && level > class.max_level {
            return Err(BuilderError::InvalidLevel(level));
        }
    }
    let advancement = average_hit_points(pack, &class_id, level)
        .into_iter()
        .enumerate()
        .map(|(index, hp)| {
            AdvancementFrame::single(index as u32 + 1, class_id.clone(), index as u32 + 1, hp, 0)
        })
        .collect();
    Ok((vec![class_id], advancement))
}

/// Validate per-skill rank caps and compute total skill points spent.
///
/// SRD, "Skills Summary": a class skill costs 1 point per rank, a cross-class
/// skill 1 point per half rank, and a skill that is a class skill for any of
/// the character's classes uses the `character_level + 3` cap.
fn validate_skill_ranks(
    pack: &CompiledRulePack,
    advancement: &[AdvancementFrame],
    skills: &BTreeMap<String, f64>,
    rank_model: pcgen_core::rule_lens::SkillRankModel,
) -> Result<f64, BuilderError> {
    let character_level = advancement.len() as u32;
    let skill_context = CharacterDraft {
        advancement: advancement.to_vec(),
        ..Default::default()
    };
    let class_skill_names = pcgen_engine_core::effects::class_skill_names(pack, &skill_context);
    let is_class_skill = |skill: &str| class_skill_names.contains(&skill.to_ascii_lowercase());

    let mut spent_skill_points = 0.0_f64;
    for (skill, ranks) in skills {
        let class_skill = is_class_skill(skill);
        let max = match rank_model {
            pcgen_core::rule_lens::SkillRankModel::Dnd35QuadFirst => {
                pcgen_core::skill_rules::max_rank(character_level, class_skill)
            }
            pcgen_core::rule_lens::SkillRankModel::Pf1ClassBonus => f64::from(character_level),
        };
        if *ranks > max + 1e-9 {
            return Err(BuilderError::SkillRankExceeded {
                skill: skill.clone(),
                ranks: *ranks,
                max,
            });
        }
        spent_skill_points += match rank_model {
            pcgen_core::rule_lens::SkillRankModel::Dnd35QuadFirst => {
                pcgen_core::skill_rules::points_for_ranks(*ranks, class_skill)
            }
            pcgen_core::rule_lens::SkillRankModel::Pf1ClassBonus => *ranks,
        };
    }
    Ok(spent_skill_points)
}

fn resolve_create_spells(
    pack: &CompiledRulePack,
    requested: &[CreateSpell],
    class_ids: &[String],
) -> Result<Vec<DraftSpell>, BuilderError> {
    let mut spells = Vec::new();
    for spell in requested {
        let name = canonical_spell(pack, &spell.name)
            .ok_or_else(|| BuilderError::UnknownSpell(spell.name.clone()))?;
        let (spell_class_id, class_level) = spell_class_level_for_classes(pack, &name, class_ids)
            .ok_or_else(|| {
            BuilderError::SpellNotOnClassList(
                name.clone(),
                class_ids.first().cloned().unwrap_or_default(),
            )
        })?;
        let level = if spell.level > 0 {
            spell.level
        } else {
            class_level
        };
        spells.push(DraftSpell {
            name: spell_display_name(pack, &name),
            level,
            class_id: Some(spell_class_id),
            times_memorized: spell.times_memorized,
            book: spell.book.clone(),
        });
    }
    Ok(spells)
}

fn validate_skill_budget(
    pack: &CompiledRulePack,
    engine: Option<&pcgen_engine_core::Engine>,
    draft: &CharacterDraft,
    spent_skill_points: f64,
) -> Result<(), BuilderError> {
    if spent_skill_points <= 0.0 {
        return Ok(());
    }
    let owned_engine;
    let eval_engine = match engine {
        Some(engine) => engine,
        None => {
            owned_engine = pcgen_engine_core::Engine::new(pack.clone());
            &owned_engine
        }
    };
    let snapshot = eval_engine.evaluate(draft);
    if !snapshot.is_available() {
        return Err(BuilderError::DerivedUnavailable(
            snapshot.diagnostics.join("; "),
        ));
    }
    let skill_budget = snapshot
        .available(snapshot.skill_points)
        .unwrap_or_default()
        .max(0) as u32;
    if spent_skill_points > f64::from(skill_budget) + 1e-9 {
        return Err(BuilderError::SkillPointsExceeded {
            spent: spent_skill_points,
            budget: skill_budget,
        });
    }
    Ok(())
}
