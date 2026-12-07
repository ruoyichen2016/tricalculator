//! Rule-pack option catalogs, search endpoints, and UI-UUID resolution helpers.

use super::blocking_api_response;
use super::dto::{
    AbilityOptionDetail, AbilityOptionsQuery, AbilityOptionsResponse, EquipmentOption,
    EquipmentOptionsQuery, EquipmentOptionsResponse, NamedOption, PackOptions, PackOptionsQuery,
    PageMeta, RaceOptionDetail, RaceOptionsQuery, SpellOption, SpellOptionsQuery,
    SpellOptionsResponse, TemplateOptionDetail, TemplateOptionsQuery, TemplateOptionsResponse,
    VariantOption,
};
use crate::security::resolve_path;
use crate::{cached_engine, AppState};
use axum::{
    extract::{Query, State},
    http::StatusCode,
    response::IntoResponse,
    Json,
};
use pcgen_builder::{is_playable_character_lineage, starting_gold_for_class, CreateRequest};
use pcgen_core::creature_body::RaceBranchAxis;
use pcgen_core::monster_progression::MonsterProgressionRef;
use pcgen_core::CompiledRulePack;
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
struct AlternateRacialTraitOption {
    id: String,
    name: String,
    replaces: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    target_slot: Option<String>,
    summary: String,
}

#[derive(Debug, Clone, Serialize)]
struct EnrichedRaceOptionDetail {
    #[serde(flatten)]
    base: RaceOptionDetail,
    species_family: String,
    branch_axis: RaceBranchAxis,
    is_character_lineage: bool,
    counts_as: Vec<String>,
    alternate_racial_traits: Vec<AlternateRacialTraitOption>,
    #[serde(skip_serializing_if = "Option::is_none")]
    progression_ref: Option<MonsterProgressionRef>,
}

#[derive(Debug, Serialize)]
struct EnrichedRaceOptionsResponse {
    categories: Vec<String>,
    items: Vec<EnrichedRaceOptionDetail>,
    meta: PageMeta,
}

fn named_options<T>(
    values: impl Iterator<Item = T>,
    id: impl Fn(&T) -> String,
    name: impl Fn(&T) -> String,
) -> Vec<NamedOption> {
    let mut options: Vec<NamedOption> = values
        .map(|value| NamedOption {
            id: id(&value),
            name: name(&value),
            cost_gp: None,
            starting_gold: None,
            class_levels: None,
            serves_as: None,
            uuid: stable_id("option", &id(&value)),
            is_prestige: false,
            skill_points_per_level: 0,
            skill_multiplier: 1,
            type_tags: Vec::new(),
        })
        .collect();
    options.sort_by(|left, right| left.name.cmp(&right.name));
    options
}

fn race_options(pack: &CompiledRulePack) -> Vec<NamedOption> {
    let mut options: Vec<NamedOption> = pack
        .races
        .values()
        .map(|race| NamedOption {
            id: race.id.clone(),
            name: race.display_name.clone(),
            cost_gp: None,
            starting_gold: None,
            class_levels: None,
            serves_as: race.serves_as.clone(),
            uuid: stable_id("race", &race.id),
            is_prestige: false,
            skill_points_per_level: 0,
            skill_multiplier: 1,
            type_tags: race.type_tags.clone(),
        })
        .collect();
    options.sort_by(|left, right| left.name.cmp(&right.name));
    options
}

fn class_options(pack: &CompiledRulePack) -> Vec<NamedOption> {
    let mut options: Vec<NamedOption> = pack
        .classes
        .values()
        .map(|class| NamedOption {
            id: class.id.clone(),
            name: class.name.clone(),
            cost_gp: None,
            starting_gold: Some(starting_gold_for_class(&class.name)),
            class_levels: None,
            serves_as: class.serves_as.clone(),
            uuid: stable_id("class", &class.id),
            is_prestige: class.is_prestige,
            skill_points_per_level: class.skill_points_per_level,
            skill_multiplier: class.skill_multiplier.unwrap_or(4),
            type_tags: class.type_tags.clone(),
        })
        .collect();
    options.sort_by(|left, right| left.name.cmp(&right.name));
    options
}

fn stable_id(kind: &str, value: &str) -> String {
    let mut h1: u64 = 0xcbf29ce484222325;
    let mut h2: u64 = 0x9e3779b97f4a7c15;
    let input = format!("{kind}:{value}");
    for byte in input.bytes() {
        h1 ^= u64::from(byte);
        h1 = h1.wrapping_mul(0x100000001b3);
    }
    for byte in input.bytes().rev() {
        h2 ^= u64::from(byte);
        h2 = h2.wrapping_mul(0x100000001b3);
    }
    format!(
        "{:08x}-{:04x}-4{:03x}-8{:03x}-{:012x}",
        (h1 >> 32) as u32,
        ((h1 >> 16) & 0xffff) as u16,
        (h1 & 0xfff) as u16,
        ((h2 >> 48) & 0xfff) as u16,
        h2 & 0xffff_ffff_ffff
    )
}

/// True when `variant`'s `REPLACES` targets actually resolve against the
/// class's own feature lines.
///
/// This shares [`pcgen_core::ReplaceTarget`] with the engine: the UI must not
/// decide visibility with different matching rules than the one that applies
/// the variant, or it will hide variants the engine would happily apply (and
/// vice versa).
fn variant_matches_class_features(
    variant: &pcgen_core::VariantDefinition,
    features: &[String],
) -> bool {
    if variant.replaces.is_empty() {
        return true;
    }
    variant.replace_targets().iter().any(|target| {
        features
            .iter()
            .any(|line| target.matches_feature_line(line))
    })
}

fn class_feature_lines(pack: &CompiledRulePack, class_id: &str) -> Vec<String> {
    // The grants live on the class and nowhere else; the progression used to
    // carry a copy, so this used to return each feature twice.
    pack.classes
        .get(class_id)
        .map(|class| {
            class
                .level_abilities
                .values()
                .flatten()
                .map(|grant| grant.render())
                .collect()
        })
        .unwrap_or_default()
}

pub(crate) async fn pack_options(
    State(state): State<AppState>,
    Query(query): Query<PackOptionsQuery>,
) -> impl IntoResponse {
    let result = tokio::task::spawn_blocking(move || {
        let pcc_path = resolve_path(&state.config.data_root, &query.pcc);
        let engine = cached_engine(&state, &pcc_path)
            .map_err(|error| (StatusCode::BAD_REQUEST, error.to_string()))?;
        let pack = engine.pack();
        let options = PackOptions {
            races: race_options(pack),
            classes: class_options(pack),
            skills: named_options(
                pack.skills.values(),
                |item| item.id.clone(),
                |item| item.name.clone(),
            ),
            ability_categories: named_options(
                pack.ability_categories.values(),
                |item| item.id.clone(),
                |item| item.name.clone(),
            ),
            variants: {
                let mut class_features_cache: std::collections::HashMap<String, Vec<String>> =
                    std::collections::HashMap::new();
                pack.variants
                    .values()
                    .map(|variant| {
                        let kind = variant.kind.as_deref().unwrap_or(
                            if variant.id.contains(" ~ level ") {
                                "substitution"
                            } else {
                                "archetype"
                            },
                        );
                        let class_features: Vec<String> = variant
                            .applies_to
                            .as_deref()
                            .map(|class_id| {
                                class_features_cache
                                    .entry(class_id.to_ascii_lowercase())
                                    .or_insert_with(|| class_feature_lines(pack, class_id))
                                    .clone()
                            })
                            .unwrap_or_default();
                        let matches_features =
                            variant_matches_class_features(variant, &class_features);
                        VariantOption {
                            id: variant.id.clone(),
                            name: variant.name.clone(),
                            applies_to: variant.applies_to.clone(),
                            kind: kind.to_string(),
                            level: variant
                                .id
                                .rsplit_once(" ~ level ")
                                .and_then(|(_, level)| level.trim().parse().ok()),
                            replaces: variant.replaces.clone(),
                            grants: variant.grants.clone(),
                            matches_features,
                        }
                    })
                    .collect()
            },
            deities: named_options(
                pack.deities.values(),
                |item| item.id.clone(),
                |item| item.name.clone(),
            ),
            domains: named_options(
                pack.domains.values(),
                |item| item.id.clone(),
                |item| item.name.clone(),
            ),
            alignments: named_options(
                pack.alignments.values(),
                |item| item.id.clone(),
                |item| item.name.clone(),
            ),
            standard_point_buy_budget: pcgen_builder::point_buy::STANDARD_BUDGET,
        };
        Ok(Json(options).into_response())
    })
    .await;
    blocking_api_response(result)
}

fn equip_slot_name(slot: pcgen_core::equipment::EquipSlot) -> &'static str {
    match slot {
        pcgen_core::equipment::EquipSlot::Head => "head",
        pcgen_core::equipment::EquipSlot::Body => "body",
        pcgen_core::equipment::EquipSlot::Arms => "arms",
        pcgen_core::equipment::EquipSlot::Hands => "hands",
        pcgen_core::equipment::EquipSlot::Feet => "feet",
        pcgen_core::equipment::EquipSlot::Waist => "waist",
        pcgen_core::equipment::EquipSlot::Neck => "neck",
        pcgen_core::equipment::EquipSlot::Wrist => "wrist",
        pcgen_core::equipment::EquipSlot::Weapon => "weapon",
        pcgen_core::equipment::EquipSlot::OffHand => "offhand",
        pcgen_core::equipment::EquipSlot::Shield => "shield",
        pcgen_core::equipment::EquipSlot::Special => "special",
        pcgen_core::equipment::EquipSlot::None => "none",
    }
}

pub(crate) async fn spell_search_options(
    State(state): State<AppState>,
    Query(query): Query<SpellOptionsQuery>,
) -> impl IntoResponse {
    let result = tokio::task::spawn_blocking(move || {
        let pcc_path = resolve_path(&state.config.data_root, &query.pcc);
        let engine = cached_engine(&state, &pcc_path)
            .map_err(|error| (StatusCode::BAD_REQUEST, error.to_string()))?;
        let pack = engine.pack();
        let page = query.page.unwrap_or(1).max(1);
        let page_size = query.page_size.unwrap_or(50).clamp(1, 200);
        let search = query.search.as_deref().map(str::to_lowercase);
        let prohibited: Vec<pcgen_core::ProhibitedSpell> = query
            .prohibited
            .as_deref()
            .and_then(|raw| serde_json::from_str(raw).ok())
            .unwrap_or_default();

        let mut items: Vec<SpellOption> = pack
            .spells
            .values()
            .filter(|spell| {
                // A Wizard must forbid two schools and a Cleric of an evil deity
                // does not cast Good spells; until this filter existed both were
                // offered anyway.
                if prohibited.iter().any(|entry| entry.covers(spell)) {
                    return false;
                }
                if let Some(class) = &query.class {
                    if !spell
                        .class_levels
                        .keys()
                        .any(|candidate| candidate.eq_ignore_ascii_case(class))
                    {
                        return false;
                    }
                }
                if let Some(level) = query.level {
                    let level_match = spell.class_levels.values().any(|value| *value == level)
                        || spell.level == level;
                    if !level_match {
                        return false;
                    }
                }
                if let Some(domain) = &query.domain {
                    if !spell
                        .domains
                        .iter()
                        .any(|candidate| candidate.eq_ignore_ascii_case(domain))
                    {
                        return false;
                    }
                }
                if let Some(school) = &query.school {
                    if !spell.school.eq_ignore_ascii_case(school) {
                        return false;
                    }
                }
                if let Some(search) = &search {
                    if !spell.name.to_lowercase().contains(search)
                        && !spell.id.to_lowercase().contains(search)
                    {
                        return false;
                    }
                }
                true
            })
            .map(|spell| SpellOption {
                id: spell.id.clone(),
                name: spell.name.clone(),
                school: spell.school.clone(),
                class_levels: spell.class_levels.clone(),
                domains: spell.domains.clone(),
                is_psionic: spell.is_psionic,
            })
            .collect();
        items.sort_by(|left, right| left.name.cmp(&right.name));
        let total = items.len();
        let start = ((page - 1) as usize * page_size as usize).min(total);
        let end = (start + page_size as usize).min(total);
        Ok(Json(SpellOptionsResponse {
            meta: PageMeta {
                page,
                page_size,
                total,
                total_pages: total.div_ceil(page_size as usize) as u32,
            },
            items: items[start..end].to_vec(),
        })
        .into_response())
    })
    .await;
    blocking_api_response(result)
}

pub(crate) async fn equipment_search_options(
    State(state): State<AppState>,
    Query(query): Query<EquipmentOptionsQuery>,
) -> impl IntoResponse {
    let result = tokio::task::spawn_blocking(move || {
        let pcc_path = resolve_path(&state.config.data_root, &query.pcc);
        let engine = cached_engine(&state, &pcc_path)
            .map_err(|error| (StatusCode::BAD_REQUEST, error.to_string()))?;
        let pack = engine.pack();
        let page = query.page.unwrap_or(1).max(1);
        let page_size = query.page_size.unwrap_or(50).clamp(1, 200);
        let search = query.search.as_deref().map(str::to_lowercase);

        let mut items: Vec<EquipmentOption> = pack
            .equipment
            .values()
            .filter(|item| {
                if let Some(type_tag) = &query.type_tag {
                    if !item
                        .type_tags
                        .iter()
                        .any(|candidate| candidate.eq_ignore_ascii_case(type_tag))
                    {
                        return false;
                    }
                }
                if let Some(slot) = &query.slot {
                    if !equip_slot_name(item.slot).eq_ignore_ascii_case(slot) {
                        return false;
                    }
                }
                if let Some(base_item) = &query.base_item {
                    if !item
                        .base_item
                        .as_deref()
                        .is_some_and(|candidate| candidate.eq_ignore_ascii_case(base_item))
                    {
                        return false;
                    }
                }
                if let Some(search) = &search {
                    if !item.name.to_lowercase().contains(search)
                        && !item.id.to_lowercase().contains(search)
                    {
                        return false;
                    }
                }
                true
            })
            .map(|item| EquipmentOption {
                id: item.id.clone(),
                name: item.name.clone(),
                type_tags: item.type_tags.clone(),
                slot: equip_slot_name(item.slot).to_string(),
                base_item: item.base_item.clone(),
                cost_gp: item.cost_gp,
            })
            .collect();
        items.sort_by(|left, right| left.name.cmp(&right.name));
        let total = items.len();
        let start = ((page - 1) as usize * page_size as usize).min(total);
        let end = (start + page_size as usize).min(total);
        Ok(Json(EquipmentOptionsResponse {
            meta: PageMeta {
                page,
                page_size,
                total,
                total_pages: total.div_ceil(page_size as usize) as u32,
            },
            items: items[start..end].to_vec(),
        })
        .into_response())
    })
    .await;
    blocking_api_response(result)
}

fn collect_has_entity_keys(predicate: &pcgen_core::Predicate, out: &mut Vec<String>) {
    use pcgen_core::Predicate;
    match predicate {
        Predicate::HasEntity { entity } => out.push(entity.key.clone()),
        Predicate::All(items) | Predicate::Any(items) | Predicate::AtLeast { items, .. } => {
            for item in items {
                collect_has_entity_keys(item, out);
            }
        }
        Predicate::Not(item) => collect_has_entity_keys(item, out),
        _ => {}
    }
}

fn ability_requires(
    pack: &CompiledRulePack,
    ability: &pcgen_core::domain::AbilityDefinition,
) -> Vec<String> {
    let entity = pack.entities.iter().find(|entity| {
        entity.id.key.eq_ignore_ascii_case(&ability.id)
            || entity.name.eq_ignore_ascii_case(&ability.name)
    });
    let Some(entity) = entity else {
        return Vec::new();
    };
    let mut keys = Vec::new();
    for requirement in &entity.requirements {
        collect_has_entity_keys(requirement, &mut keys);
    }
    keys.sort();
    keys.dedup();
    keys.into_iter()
        .filter(|key| {
            pack.abilities.contains_key(key)
                || pack
                    .abilities
                    .values()
                    .any(|candidate| candidate.name.eq_ignore_ascii_case(key))
        })
        .collect()
}

pub(crate) async fn race_search_options(
    State(state): State<AppState>,
    Query(query): Query<RaceOptionsQuery>,
) -> impl IntoResponse {
    let result = tokio::task::spawn_blocking(move || {
        let pcc_path = resolve_path(&state.config.data_root, &query.pcc);
        let engine = cached_engine(&state, &pcc_path)
            .map_err(|error| (StatusCode::BAD_REQUEST, error.to_string()))?;
        let pack = engine.pack();
        let page = query.page.unwrap_or(1).max(1);
        let page_size = query.page_size.unwrap_or(50).clamp(1, 200);
        let search = query.search.as_deref().map(str::to_lowercase);
        let mut categories: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
        for race in pack.races.values() {
            for tag in &race.type_tags {
                categories.insert(tag.clone());
            }
        }
        let mut items: Vec<EnrichedRaceOptionDetail> = pack
            .races
            .values()
            .filter(|race| {
                if let Some(category) = &query.category {
                    if !race
                        .type_tags
                        .iter()
                        .any(|tag| tag.eq_ignore_ascii_case(category))
                    {
                        return false;
                    }
                }
                if let Some(search) = &search {
                    if !race.name.to_lowercase().contains(search)
                        && !race.display_name.to_lowercase().contains(search)
                        && !race.id.to_lowercase().contains(search)
                        && !race
                            .effective_species_family()
                            .to_lowercase()
                            .contains(search)
                        && !race.branch_axis.as_str().contains(search)
                        && !race.progression_ref.as_ref().is_some_and(|prog| {
                            prog.chassis.as_str().contains(search)
                                || prog.species_id.to_lowercase().contains(search)
                                || prog.tier_label.to_lowercase().contains(search)
                        })
                    {
                        return false;
                    }
                }
                true
            })
            .map(build_enriched_race_option)
            .collect();
        items.sort_by(|left, right| left.base.display_name.cmp(&right.base.display_name));
        let total = items.len();
        let start = ((page - 1) as usize * page_size as usize).min(total);
        let end = (start + page_size as usize).min(total);
        Ok(Json(EnrichedRaceOptionsResponse {
            categories: categories.into_iter().collect(),
            meta: PageMeta {
                page,
                page_size,
                total,
                total_pages: total.div_ceil(page_size as usize) as u32,
            },
            items: items[start..end].to_vec(),
        })
        .into_response())
    })
    .await;
    blocking_api_response(result)
}

fn build_enriched_race_option(
    race: &pcgen_core::domain::RaceDefinition,
) -> EnrichedRaceOptionDetail {
    let mut counts_set = std::collections::BTreeSet::new();
    for tag in &race.counts_as {
        let trimmed = tag.trim();
        if !trimmed.is_empty() {
            counts_set.insert(trimmed.to_string());
        }
    }
    if let Some(ref serves_as) = race.serves_as {
        let trimmed = serves_as.trim();
        if !trimmed.is_empty() {
            counts_set.insert(trimmed.to_string());
        }
    }
    if let Some(ref family) = race.species_family {
        let trimmed = family.trim();
        if !trimmed.is_empty() {
            counts_set.insert(trimmed.to_string());
        }
    }
    if counts_set.is_empty() {
        counts_set.insert(race.name.clone());
    }
    let alternate_racial_traits = race
        .alternate_racial_traits
        .iter()
        .map(|art| AlternateRacialTraitOption {
            id: art.id.clone(),
            name: art.name.clone(),
            replaces: art
                .replaces
                .iter()
                .map(|p| p.as_str().to_string())
                .collect(),
            target_slot: art.target_slot.as_ref().map(|p| p.as_str().to_string()),
            summary: art.summary.clone(),
        })
        .collect();
    EnrichedRaceOptionDetail {
        base: RaceOptionDetail {
            uuid: stable_id("race", &race.id),
            id: race.id.clone(),
            name: race.name.clone(),
            display_name: race.display_name.clone(),
            serves_as: race.serves_as.clone(),
            type_tags: race.type_tags.clone(),
            size: race.size.clone(),
            speed: race.movement.clone(),
            ability_adjustments: race.ability_adjustments.clone(),
            favored_class: race.favored_class.clone(),
            playability: race.playability,
            level_adjustment: race.level_adjustment,
            racial_hd: race.racial_hd,
        },
        species_family: race.effective_species_family().to_string(),
        branch_axis: race.branch_axis,
        is_character_lineage: is_playable_character_lineage(race),
        counts_as: counts_set.into_iter().collect(),
        alternate_racial_traits,
        progression_ref: race.progression_ref.clone(),
    }
}

pub(crate) async fn template_search_options(
    State(state): State<AppState>,
    Query(query): Query<TemplateOptionsQuery>,
) -> impl IntoResponse {
    let result = tokio::task::spawn_blocking(move || {
        let pcc_path = resolve_path(&state.config.data_root, &query.pcc);
        let engine = cached_engine(&state, &pcc_path)
            .map_err(|error| (StatusCode::BAD_REQUEST, error.to_string()))?;
        let pack = engine.pack();
        let page = query.page.unwrap_or(1).max(1);
        let page_size = query.page_size.unwrap_or(50).clamp(1, 200);
        let search = query.search.as_deref().map(str::to_lowercase);
        let mut items: Vec<TemplateOptionDetail> = pack
            .templates
            .values()
            .filter(|template| {
                if let Some(search) = &search {
                    if !template.name.to_lowercase().contains(search)
                        && !template.id.to_lowercase().contains(search)
                    {
                        return false;
                    }
                }
                true
            })
            .map(|template| TemplateOptionDetail {
                uuid: stable_id("template", &template.id),
                id: template.id.clone(),
                name: template.name.clone(),
                type_tags: template.type_tags.clone(),
            })
            .collect();
        items.sort_by(|left, right| left.name.cmp(&right.name));
        let total = items.len();
        let start = ((page - 1) as usize * page_size as usize).min(total);
        let end = (start + page_size as usize).min(total);
        Ok(Json(TemplateOptionsResponse {
            meta: PageMeta {
                page,
                page_size,
                total,
                total_pages: total.div_ceil(page_size as usize) as u32,
            },
            items: items[start..end].to_vec(),
        })
        .into_response())
    })
    .await;
    blocking_api_response(result)
}

pub(crate) async fn ability_search_options(
    State(state): State<AppState>,
    Query(query): Query<AbilityOptionsQuery>,
) -> impl IntoResponse {
    let result = tokio::task::spawn_blocking(move || {
        let pcc_path = resolve_path(&state.config.data_root, &query.pcc);
        let engine = cached_engine(&state, &pcc_path)
            .map_err(|error| (StatusCode::BAD_REQUEST, error.to_string()))?;
        let pack = engine.pack();
        let page = query.page.unwrap_or(1).max(1);
        let page_size = query.page_size.unwrap_or(50).clamp(1, 200);
        let search = query.search.as_deref().map(str::to_lowercase);

        let mut items: Vec<AbilityOptionDetail> = pack
            .abilities
            .values()
            .filter(|ability| {
                if let Some(category) = &query.category {
                    if !ability
                        .category
                        .as_deref()
                        .is_some_and(|candidate| candidate.eq_ignore_ascii_case(category))
                    {
                        return false;
                    }
                }
                if let Some(type_tag) = &query.type_tag {
                    if !ability
                        .type_tags
                        .iter()
                        .any(|candidate| candidate.eq_ignore_ascii_case(type_tag))
                    {
                        return false;
                    }
                }
                if let Some(search) = &search {
                    if !ability.name.to_lowercase().contains(search)
                        && !ability.id.to_lowercase().contains(search)
                    {
                        return false;
                    }
                }
                true
            })
            .map(|ability| AbilityOptionDetail {
                id: ability.id.clone(),
                name: ability.name.clone(),
                category: ability.category.clone(),
                type_tags: ability.type_tags.clone(),
                requires: ability_requires(pack, ability),
            })
            .collect();
        items.sort_by(|left, right| left.name.cmp(&right.name));
        let total = items.len();
        let start = ((page - 1) as usize * page_size as usize).min(total);
        let end = (start + page_size as usize).min(total);
        Ok(Json(AbilityOptionsResponse {
            meta: PageMeta {
                page,
                page_size,
                total,
                total_pages: total.div_ceil(page_size as usize) as u32,
            },
            items: items[start..end].to_vec(),
        })
        .into_response())
    })
    .await;
    blocking_api_response(result)
}

pub(crate) fn resolve_class_id(pack: &CompiledRulePack, value: &str) -> String {
    if pack.classes.contains_key(value) {
        return value.to_string();
    }
    // UI sends deterministic UUIDs; convert back to the internal PCGen key.
    let uuid = value;
    pack.classes
        .iter()
        .find(|(_, class)| stable_id("class", &class.id) == uuid)
        .map(|(id, _)| id.clone())
        .unwrap_or_else(|| value.to_string())
}

fn resolve_race_id(pack: &CompiledRulePack, value: &str) -> String {
    if pack.races.contains_key(value) {
        return value.to_string();
    }
    let uuid = value;
    pack.races
        .iter()
        .find(|(_, race)| stable_id("race", &race.id) == uuid)
        .map(|(id, _)| id.clone())
        .unwrap_or_else(|| value.to_string())
}

pub(crate) fn map_create_request_classes(pack: &CompiledRulePack, request: &mut CreateRequest) {
    request.class_id = resolve_class_id(pack, &request.class_id);
    request.race = resolve_race_id(pack, &request.race);
    for frame in &mut request.advancement {
        for lane in &mut frame.lanes {
            lane.class = resolve_class_id(pack, &lane.class);
        }
    }
}

#[cfg(test)]
mod variant_visibility_tests {
    use super::*;
    use pcgen_core::VariantDefinition;

    fn fighter_features() -> Vec<String> {
        vec![
            "Fighter Class Feature|AUTOMATIC|Fighter ~ Weapon and Armor Proficiency|!PREABILITY:1,CATEGORY=ACF,TYPE.FighterProficiencies".to_string(),
            "Fighter Class Feature|AUTOMATIC|Fighter ~ Bonus Feats|!PREABILITY:1,CATEGORY=ACF,TYPE.FighterBonusFeat,TYPE.FighterBonusFeats".to_string(),
        ]
    }

    #[test]
    fn type_addressed_variant_is_visible() {
        let variant = VariantDefinition {
            id: "Weapon Master".to_string(),
            name: "Weapon Master".to_string(),
            applies_to: Some("Fighter".to_string()),
            replaces: vec!["TYPE=FighterBonusFeat".to_string()],
            ..VariantDefinition::default()
        };
        assert!(
            variant_matches_class_features(&variant, &fighter_features()),
            "a variant whose REPLACES resolves must stay selectable in the UI"
        );
    }

    #[test]
    fn unresolvable_variant_is_hidden() {
        // A target the class does not have must not be offered.
        let variant = VariantDefinition {
            id: "Bogus".to_string(),
            name: "Bogus".to_string(),
            applies_to: Some("Fighter".to_string()),
            replaces: vec!["TYPE=NoSuchAnchor".to_string()],
            ..VariantDefinition::default()
        };
        assert!(!variant_matches_class_features(
            &variant,
            &fighter_features()
        ));
    }

    #[test]
    fn variant_without_replaces_is_always_visible() {
        let variant = VariantDefinition {
            id: "Pure Addition".to_string(),
            name: "Pure Addition".to_string(),
            applies_to: Some("Fighter".to_string()),
            ..VariantDefinition::default()
        };
        assert!(variant_matches_class_features(&variant, &[]));
    }

    #[test]
    fn plain_name_target_is_visible_against_the_progression_line() {
        // Regression: the old substring matcher hid Cleric/Wizard variants.
        let variant = VariantDefinition {
            id: "Cloistered Cleric".to_string(),
            name: "Cloistered Cleric".to_string(),
            applies_to: Some("Cleric".to_string()),
            replaces: vec!["Cleric ~ Weapon and Armor Proficiency".to_string()],
            ..VariantDefinition::default()
        };
        let cleric = vec![
            "Cleric Class Feature|AUTOMATIC|Cleric ~ Weapon and Armor Proficiency".to_string(),
            "Cleric Class Feature|AUTOMATIC|Cleric ~ Aura".to_string(),
        ];
        assert!(variant_matches_class_features(&variant, &cleric));
    }
}
