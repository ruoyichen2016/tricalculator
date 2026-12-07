//! Rule-pack-aware character creation, level-up, and preview workflows.

mod ancestry;
mod archetypes;
mod draft;
mod fcb;
mod level_up;
mod preview;
#[cfg(test)]
mod tests;

pub use ancestry::{
    effective_draft_rule_lens, group_progression_tiers, group_races_by_family,
    is_playable_character_lineage, parse_acquired_template_spec, preview_creature_body,
    preview_racial_art_stack, validate_draft_creature_body, validate_racial_art_stack,
    CreatureBodyPreview, MonsterProgressionGroup, RaceBranchEntry, RaceFamilyGroup, RaceFamilyTree,
    RacialArtConflictDetail, RacialArtEntry, RacialArtStackPreview, ResolvedRacialTrait,
};
pub use archetypes::{
    collect_draft_archetypes_by_class, preview_archetype_stack, preview_draft_archetypes,
    validate_archetype_stack, validate_draft_archetypes, variant_to_slot_patch,
    ArchetypeConflictDetail, ArchetypeEntry, ArchetypeStackPreview,
};
pub use draft::{create_draft, create_draft_with_engine};
pub use fcb::{
    effective_favored_class_lens, evaluate_draft_fcbs, format_fcb_diagnostic,
    format_fcb_progress_label, is_standard_fcb_slope, normalize_class_family, parse_fcb_slope,
    parse_fcb_spec, validate_and_merge_fcb_choices, FcbValidationContext,
};
pub use level_up::{apply_level_up, level_up_draft};
pub use preview::preview_level_up;

use crate::BuilderError;
use pcgen_core::CompiledRulePack;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub(super) const ABILITY_KEYS: [&str; 6] = ["STR", "DEX", "CON", "INT", "WIS", "CHA"];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateSpell {
    pub name: String,
    #[serde(default)]
    pub level: u32,
    #[serde(default = "default_times")]
    pub times_memorized: u32,
    #[serde(default)]
    pub book: Option<String>,
}

fn default_times() -> u32 {
    1
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CreateAdvancementLane {
    pub class: String,
    /// Optional explicit HP gained for this lane; defaults to average HD.
    #[serde(default)]
    pub hit_points_gained: Option<i32>,
    /// Optional archetype / alternate ability variant id.
    #[serde(default)]
    pub archetype: Option<String>,
    /// Optional substitution-level variant id.
    #[serde(default)]
    pub substitution_level: Option<String>,
    /// Optional subclass/specialty selection.
    #[serde(default)]
    pub subclass: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CreateAdvancementFrame {
    /// 1-based character level. If 0, it is inferred from the frame index.
    #[serde(default)]
    pub character_level: u32,
    /// One lane for normal characters; two or more for Gestalt.
    #[serde(default)]
    pub lanes: Vec<CreateAdvancementLane>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CreateRequest {
    pub id: String,
    pub name: String,
    pub race: String,
    #[serde(rename = "class")]
    pub class_id: String,
    pub level: u32,
    #[serde(default)]
    pub alignment: String,
    #[serde(default)]
    pub campaign: String,
    /// Per-level advancement frames. When non-empty, this takes precedence
    /// over `class` / `level` and is used as the authoritative progression.
    #[serde(default)]
    pub advancement: Vec<CreateAdvancementFrame>,
    #[serde(default)]
    pub stats: BTreeMap<String, i32>,
    #[serde(default)]
    pub point_buy_budget: Option<u32>,
    #[serde(default)]
    pub skills: BTreeMap<String, f64>,
    #[serde(default)]
    pub abilities: Vec<(String, String)>,
    #[serde(default)]
    pub spells: Vec<CreateSpell>,
    #[serde(default)]
    pub equipment: Vec<String>,
    /// Applied creature templates.
    #[serde(default)]
    pub templates: Vec<String>,
    /// Chronologically ordered acquired templates with explicit acquisition character level.
    #[serde(default)]
    pub acquired_templates: Vec<pcgen_core::creature_body::AcquiredTemplateStep>,
    /// Selected Alternate Racial Trait (ART) patch IDs applied to the race's `traits.*` `SlotTree`.
    #[serde(default)]
    pub racial_trait_patches: Vec<String>,
    /// Optional starting-gold budget; equipment cost is summed and checked.
    #[serde(default)]
    pub equipment_budget: Option<f64>,
    #[serde(default)]
    pub deity: Option<String>,
    #[serde(default)]
    pub domains: Vec<String>,
    /// Optional explicit active [`pcgen_core::coords::LensId`] (core tabletop or mounted extension).
    #[serde(default)]
    pub active_lens_id: Option<pcgen_core::coords::LensId>,
    /// Optional per-character [`pcgen_core::rule_lens::HorizonLens`] override.
    #[serde(default)]
    pub horizon_lens: Option<pcgen_core::rule_lens::HorizonLens>,
    /// Optional per-level fractional Favored Class Bonus selections.
    #[serde(default)]
    pub fcb_choices: Vec<pcgen_core::decisions::FcbChoice>,
    /// Optional archetype stack applied to `class_id` during single-class creation.
    #[serde(default)]
    pub archetypes: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct LevelUpRequest {
    #[serde(rename = "class")]
    pub class_id: String,
    #[serde(default)]
    pub hp_gained: Option<i32>,
    #[serde(default)]
    pub skills: BTreeMap<String, f64>,
    #[serde(default)]
    pub abilities: Vec<(String, String)>,
    #[serde(default)]
    pub spells: Vec<CreateSpell>,
    /// Creature templates appended while leveling up.
    #[serde(default)]
    pub templates: Vec<String>,
    /// Replace the draft's template list instead of appending to it.
    #[serde(default)]
    pub replace_templates: bool,
    /// Chronologically ordered acquired templates added during level-up.
    #[serde(default)]
    pub acquired_templates: Vec<pcgen_core::creature_body::AcquiredTemplateStep>,
    /// Optional Alternate Racial Trait (ART) patch IDs validated and merged onto the draft.
    #[serde(default)]
    pub racial_trait_patches: Vec<String>,
    /// Optional archetype / alternate ability variant id for this level.
    #[serde(default)]
    pub archetype: Option<String>,
    /// Optional substitution-level variant id for this level.
    #[serde(default)]
    pub substitution_level: Option<String>,
    /// Optional subclass / specialty selection for this level.
    #[serde(default)]
    pub subclass: Option<String>,
    /// Extra class lanes to advance in the same character level (Gestalt).
    /// `class_id` / `hp_gained` still describe the primary lane.
    #[serde(default)]
    pub lanes: Vec<LevelUpLane>,
    /// Optional per-level fractional Favored Class Bonus selections for this level-up.
    #[serde(default)]
    pub fcb_choices: Vec<pcgen_core::decisions::FcbChoice>,
    /// Additional archetypes stacked alongside `archetype` on the primary class.
    #[serde(default)]
    pub additional_archetypes: Vec<String>,
}

/// One class-lane to advance during a single character level.
///
/// A normal character has one lane; a Gestalt character has one lane per
/// parallel class progression.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct LevelUpLane {
    #[serde(rename = "class")]
    pub class_id: String,
    /// Explicit HP gained for this lane; defaults to the class hit-die average.
    #[serde(default)]
    pub hp_gained: Option<i32>,
    /// Optional archetype / alternate ability variant id for this lane.
    #[serde(default)]
    pub archetype: Option<String>,
    /// Optional substitution-level variant id for this lane.
    #[serde(default)]
    pub substitution_level: Option<String>,
    /// Optional subclass / specialty selection for this lane.
    #[serde(default)]
    pub subclass: Option<String>,
}

/// Deterministic 3.5e starting gold by class name (average of the DMG roll).
pub fn starting_gold_for_class(class_name: &str) -> f64 {
    match class_name.trim().to_ascii_lowercase().as_str() {
        "barbarian" | "bard" => 100.0,
        "cleric" | "rogue" => 125.0,
        "druid" => 50.0,
        "fighter" | "paladin" | "ranger" => 150.0,
        "monk" => 12.5,
        "sorcerer" | "wizard" => 75.0,
        _ => 100.0,
    }
}

/// Sum the gold cost of canonical equipment keys.
pub fn equipment_cost(pack: &CompiledRulePack, equipment: &[String]) -> f64 {
    equipment
        .iter()
        .filter_map(|item| pack.equipment.get(item))
        .map(|item| item.cost_gp)
        .sum()
}

/// Resolve a variant id by key or case-insensitive match, erroring when absent.
pub(super) fn resolve_variant(
    pack: &CompiledRulePack,
    value: &str,
) -> Result<pcgen_core::VariantDefinition, BuilderError> {
    pack.variants
        .get(value)
        .or_else(|| {
            pack.variants
                .iter()
                .find(|(key, variant)| {
                    key.eq_ignore_ascii_case(value) || variant.name.eq_ignore_ascii_case(value)
                })
                .map(|(_, variant)| variant)
        })
        .cloned()
        .ok_or_else(|| BuilderError::UnknownVariant(value.to_string()))
}

/// Validate a substitution-level variant for `class_id` at `class_level`,
/// returning its canonical id.
pub(super) fn resolve_substitution_level(
    pack: &CompiledRulePack,
    class_id: &str,
    class_level: u32,
    value: &str,
) -> Result<String, BuilderError> {
    let variant = resolve_variant(pack, value)?;
    if let Some(applies_to) = &variant.applies_to {
        if !applies_to.eq_ignore_ascii_case(class_id) {
            return Err(BuilderError::InvalidSubstitutionLevel {
                class: class_id.to_string(),
                level: class_level,
                variant: variant.id.clone(),
            });
        }
    }
    let variant_level = substitution_level_value(&variant.id).ok_or_else(|| {
        BuilderError::InvalidSubstitutionLevel {
            class: class_id.to_string(),
            level: class_level,
            variant: variant.id.clone(),
        }
    })?;
    if variant_level != class_level {
        return Err(BuilderError::InvalidSubstitutionLevel {
            class: class_id.to_string(),
            level: class_level,
            variant: variant.id.clone(),
        });
    }
    Ok(variant.id.clone())
}

pub(super) fn spell_display_name(pack: &CompiledRulePack, spell_id: &str) -> String {
    pack.spells
        .get(spell_id)
        .map(|spell| spell.name.clone())
        .unwrap_or_else(|| spell_id.to_string())
}

pub(super) fn spell_level_for_class(
    pack: &CompiledRulePack,
    spell_id: &str,
    class_id: &str,
) -> Option<u32> {
    let spell = pack.spells.get(spell_id)?;
    if spell.class_levels.is_empty() {
        return Some(0);
    }
    if let Some(level) = spell.class_levels.get(class_id) {
        return Some(*level);
    }
    let class_name = pack
        .classes
        .get(class_id)
        .map(|class| class.name.as_str())?;
    spell
        .class_levels
        .iter()
        .find(|(key, _)| key.eq_ignore_ascii_case(class_name))
        .map(|(_, level)| *level)
}

pub(super) fn spell_class_level_for_classes(
    pack: &CompiledRulePack,
    spell_id: &str,
    class_ids: &[String],
) -> Option<(String, u32)> {
    for class_id in class_ids {
        if let Some(level) = spell_level_for_class(pack, spell_id, class_id) {
            return Some((class_id.clone(), level));
        }
    }
    None
}

fn substitution_level_value(variant_id: &str) -> Option<u32> {
    variant_id
        .rsplit_once(" ~ level ")
        .and_then(|(_, level)| level.trim().parse().ok())
}

pub(super) fn average_hit_points(pack: &CompiledRulePack, class_id: &str, level: u32) -> Vec<i32> {
    let average = average_hit_die(pack, class_id);
    if average <= 0 {
        Vec::new()
    } else {
        vec![average; level as usize]
    }
}

pub(super) fn average_hit_die_for_variants(
    pack: &CompiledRulePack,
    class_id: &str,
    archetype: Option<&str>,
    substitution_level: Option<&str>,
) -> i32 {
    for id in substitution_level.into_iter().chain(archetype) {
        if let Ok(variant) = resolve_variant(pack, id) {
            if variant
                .applies_to
                .as_deref()
                .is_none_or(|applies| applies.eq_ignore_ascii_case(class_id))
            {
                if let Some(hd) = variant.override_hit_die {
                    return hd as i32 / 2 + 1;
                }
            }
        }
    }
    average_hit_die(pack, class_id)
}

fn average_hit_die(pack: &CompiledRulePack, class_id: &str) -> i32 {
    pack.classes
        .get(class_id)
        .and_then(|class| parse_die(&class.hit_die))
        .map(|die| die / 2 + 1)
        .unwrap_or(0)
}

fn parse_die(value: &str) -> Option<i32> {
    let digits: String = value
        .chars()
        .filter(|character| character.is_ascii_digit())
        .collect();
    digits.parse().ok()
}

pub(super) fn slug(value: &str) -> String {
    let value = value.trim();
    if value.is_empty() {
        "character".to_string()
    } else {
        value
            .chars()
            .map(|character| {
                if character.is_ascii_alphanumeric() {
                    character.to_ascii_lowercase()
                } else {
                    '-'
                }
            })
            .collect()
    }
}

pub(super) fn canonical_race(pack: &CompiledRulePack, value: &str) -> Option<String> {
    if pack.races.contains_key(value) {
        return Some(value.to_string());
    }
    pack.races
        .iter()
        .find(|(_, race)| race.name.eq_ignore_ascii_case(value))
        .map(|(key, _)| key.clone())
}

pub(super) fn canonical_class(pack: &CompiledRulePack, value: &str) -> Option<String> {
    if pack.classes.contains_key(value) {
        return Some(value.to_string());
    }
    pack.classes
        .iter()
        .find(|(_, class)| class.name.eq_ignore_ascii_case(value))
        .map(|(key, _)| key.clone())
}

pub(super) fn canonical_skill(pack: &CompiledRulePack, value: &str) -> Option<String> {
    if pack.skills.contains_key(value) {
        return Some(value.to_string());
    }
    pack.skills
        .iter()
        .find(|(_, skill)| skill.name.eq_ignore_ascii_case(value))
        .map(|(key, _)| key.clone())
}

pub(super) fn canonical_spell(pack: &CompiledRulePack, value: &str) -> Option<String> {
    if pack.spells.contains_key(value) {
        return Some(value.to_string());
    }
    pack.spells
        .iter()
        .find(|(_, spell)| spell.name.eq_ignore_ascii_case(value))
        .map(|(key, _)| key.clone())
}

pub(super) fn canonical_equipment(pack: &CompiledRulePack, value: &str) -> Option<String> {
    if pack.equipment.contains_key(value) {
        return Some(value.to_string());
    }
    pack.equipment
        .iter()
        .find(|(_, item)| item.name.eq_ignore_ascii_case(value))
        .map(|(key, _)| key.clone())
}

pub(super) fn canonical_template(pack: &CompiledRulePack, value: &str) -> Option<String> {
    if pack.templates.contains_key(value) {
        return Some(value.to_string());
    }
    pack.templates
        .iter()
        .find(|(_, template)| template.name.eq_ignore_ascii_case(value))
        .map(|(key, _)| key.clone())
}

pub(super) fn canonical_ability_category(pack: &CompiledRulePack, value: &str) -> Option<String> {
    if pack.ability_categories.contains_key(value) {
        return Some(value.to_string());
    }
    pack.ability_categories
        .iter()
        .find(|(_, category)| category.name.eq_ignore_ascii_case(value))
        .map(|(key, _)| key.clone())
}
