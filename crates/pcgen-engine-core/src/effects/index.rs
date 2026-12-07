//! Precomputed rulepack index and entity lookup/matching helpers.

use super::skills::skill_type_index;
use super::state::{normalized, AbilityTraits, ClassTraits};
use crate::draft::{CharacterDraft, ClassLevelSummary};
use pcgen_core::{
    CompiledEntity, CompiledRulePack, EffectAction, EntityCategory, EntityId, Predicate,
};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::sync::Arc;

pub struct PackEffectIndex {
    pub class_traits: Arc<BTreeMap<String, ClassTraits>>,
    pub ability_traits: Arc<BTreeMap<String, AbilityTraits>>,
    pub skill_types: Arc<BTreeMap<String, Vec<String>>>,
    pub normalized_keys: Vec<String>,
    pub normalized_names: Vec<String>,
    pub internal_race_selectors: Vec<usize>,
    pub flaw_entities: Vec<usize>,
    pub by_key: HashMap<String, Vec<usize>>,
    pub by_name: HashMap<String, Vec<usize>>,
    pub mod_name_entities: Vec<usize>,
    pub declared_variables: HashSet<String>,
    pub grant_by_type_candidates: HashMap<(String, String), Vec<usize>>,
    pub prohibited_costs: BTreeMap<String, i32>,
    pub pending_rule_entities: Vec<usize>,
    pub weapon_prof_by_type: HashMap<String, Vec<String>>,
    pub trait_bearing_entities: Vec<usize>,
    pub dr_bearing_entities: Vec<usize>,
    pub ability_lists: BTreeMap<String, Vec<String>>,
    pub repeatable_abilities: Vec<String>,
    pub multi_ability_names: HashSet<String>,
    pub class_choices: BTreeMap<String, String>,
    pub class_magic_by_name: HashMap<String, usize>,
    pub class_entities: Vec<usize>,
    pub class_level_entities: Vec<(usize, String, u32)>,
}

struct EntityScanIndex {
    normalized_keys: Vec<String>,
    normalized_names: Vec<String>,
    internal_race_selectors: Vec<usize>,
    flaw_entities: Vec<usize>,
    by_key: HashMap<String, Vec<usize>>,
    by_name: HashMap<String, Vec<usize>>,
    mod_name_entities: Vec<usize>,
    declared_variables: HashSet<String>,
    grant_by_type_candidates: HashMap<(String, String), Vec<usize>>,
    prohibited_costs: BTreeMap<String, i32>,
    pending_rule_entities: Vec<usize>,
    trait_bearing_entities: Vec<usize>,
    dr_bearing_entities: Vec<usize>,
    class_magic_by_name: HashMap<String, usize>,
    class_entities: Vec<usize>,
    class_level_entities: Vec<(usize, String, u32)>,
}

impl PackEffectIndex {
    pub(crate) fn build(pack: &CompiledRulePack) -> Self {
        let class_traits = build_class_traits(pack);
        let ability_traits = build_ability_traits(pack);
        let skill_types = skill_type_index(pack);
        let scan = scan_pack_entities(pack);
        let weapon_prof_by_type = build_weapon_prof_by_type(pack);
        let ability_lists = pack
            .ability_categories
            .iter()
            .map(|(id, category)| (id.clone(), category.ability_list.clone()))
            .collect();
        let repeatable_abilities = build_repeatable_abilities(pack);
        let multi_ability_names = pack
            .abilities
            .values()
            .filter(|ability| ability.multi == Some(true))
            .map(|ability| ability.name.to_ascii_lowercase())
            .collect();
        let class_choices = pack
            .classes
            .iter()
            .filter_map(|(id, class)| {
                class
                    .subclass_choice
                    .as_ref()
                    .map(|choice| (id.clone(), choice.clone()))
            })
            .collect();

        Self {
            class_traits: Arc::new(class_traits),
            ability_traits: Arc::new(ability_traits),
            skill_types: Arc::new(skill_types),
            normalized_keys: scan.normalized_keys,
            normalized_names: scan.normalized_names,
            internal_race_selectors: scan.internal_race_selectors,
            flaw_entities: scan.flaw_entities,
            by_key: scan.by_key,
            by_name: scan.by_name,
            mod_name_entities: scan.mod_name_entities,
            declared_variables: scan.declared_variables,
            grant_by_type_candidates: scan.grant_by_type_candidates,
            prohibited_costs: scan.prohibited_costs,
            pending_rule_entities: scan.pending_rule_entities,
            weapon_prof_by_type,
            trait_bearing_entities: scan.trait_bearing_entities,
            dr_bearing_entities: scan.dr_bearing_entities,
            ability_lists,
            repeatable_abilities,
            multi_ability_names,
            class_choices,
            class_magic_by_name: scan.class_magic_by_name,
            class_entities: scan.class_entities,
            class_level_entities: scan.class_level_entities,
        }
    }
}

fn build_class_traits(pack: &CompiledRulePack) -> BTreeMap<String, ClassTraits> {
    pack.classes
        .iter()
        .map(|(id, class)| {
            (
                id.clone(),
                ClassTraits {
                    type_tags: class
                        .type_tags
                        .iter()
                        .map(|tag| tag.to_ascii_lowercase())
                        .collect(),
                    is_prestige: class.is_prestige,
                    is_monster: class.is_monster,
                    is_psionic: class.is_psionic,
                    is_spellcaster: class.spellcasting_ability.is_some(),
                    spell_power: class.spell_power,
                },
            )
        })
        .collect()
}

fn build_ability_traits(pack: &CompiledRulePack) -> BTreeMap<String, AbilityTraits> {
    pack.entities
        .iter()
        .filter(|entity| entity.category.is_ability_like())
        .map(|entity| {
            (
                normalized(&entity.id.key),
                AbilityTraits {
                    name: entity.name.clone(),
                    category: entity.ability_category.clone().unwrap_or_default(),
                    types: entity
                        .type_tags
                        .iter()
                        .map(|tag| tag.to_ascii_lowercase())
                        .collect(),
                },
            )
        })
        .collect()
}

fn scan_pack_entities(pack: &CompiledRulePack) -> EntityScanIndex {
    let mut scan = EntityScanIndex {
        normalized_keys: Vec::with_capacity(pack.entities.len()),
        normalized_names: Vec::with_capacity(pack.entities.len()),
        internal_race_selectors: Vec::new(),
        flaw_entities: Vec::new(),
        by_key: HashMap::with_capacity(pack.entities.len()),
        by_name: HashMap::with_capacity(pack.entities.len()),
        mod_name_entities: Vec::new(),
        declared_variables: HashSet::new(),
        grant_by_type_candidates: HashMap::new(),
        prohibited_costs: BTreeMap::new(),
        pending_rule_entities: Vec::new(),
        trait_bearing_entities: Vec::new(),
        dr_bearing_entities: Vec::new(),
        class_magic_by_name: HashMap::new(),
        class_entities: Vec::new(),
        class_level_entities: Vec::new(),
    };
    let default_traits = pcgen_core::CreatureTraits::default();

    for (index, entity) in pack.entities.iter().enumerate() {
        index_single_entity(&mut scan, index, entity, &default_traits);
    }
    scan
}

fn index_single_entity(
    scan: &mut EntityScanIndex,
    index: usize,
    entity: &CompiledEntity,
    default_traits: &pcgen_core::CreatureTraits,
) {
    let nkey = normalized(&entity.id.key);
    let nname = normalized(&entity.name);
    scan.by_key.entry(nkey.clone()).or_default().push(index);
    scan.by_name.entry(nname.clone()).or_default().push(index);
    if nname.ends_with(".mod") {
        scan.mod_name_entities.push(index);
    }
    if entity.category == EntityCategory::Class {
        scan.class_entities.push(index);
    } else if entity.category == EntityCategory::ClassLevel {
        if let Some((cid, lvl)) = entity.id.key.split_once('#') {
            scan.class_level_entities.push((
                index,
                normalized(cid),
                lvl.parse::<u32>().unwrap_or(0),
            ));
        }
    }
    if entity.metadata.class_magic.is_some() {
        scan.class_magic_by_name
            .insert(entity.name.to_ascii_lowercase(), index);
        scan.class_magic_by_name
            .entry(entity.id.key.to_ascii_lowercase())
            .or_insert(index);
        scan.class_magic_by_name
            .entry(nkey.clone())
            .or_insert(index);
    }
    if !entity.traits.damage_reduction.is_empty() {
        scan.dr_bearing_entities.push(index);
    }
    if entity.traits != *default_traits {
        scan.trait_bearing_entities.push(index);
    }
    if let Some(pool) = entity.ability_category.as_deref() {
        let pool_lower = pool.to_ascii_lowercase();
        for tag in &entity.type_tags {
            scan.grant_by_type_candidates
                .entry((pool_lower.clone(), tag.to_ascii_lowercase()))
                .or_default()
                .push(index);
        }
    }
    if let Some(cost) = entity.metadata.prohibited_cost {
        scan.prohibited_costs.insert(entity.id.key.clone(), cost);
    }
    if entity.facts.contains_key("NativeRulePending") {
        scan.pending_rule_entities.push(index);
    }
    if entity.category.is_ability_like() {
        if internal_race_selector(entity) {
            scan.internal_race_selectors.push(index);
        }
        if entity
            .type_tags
            .iter()
            .any(|t| t.eq_ignore_ascii_case("Flaw"))
        {
            scan.flaw_entities.push(index);
        }
    }
    for effect in &entity.effects {
        if let EffectAction::DefineVariable { name, .. }
        | EffectAction::DeclareVariable { name, .. } = &effect.action
        {
            scan.declared_variables.insert(name.clone());
        }
    }
    scan.normalized_keys.push(nkey);
    scan.normalized_names.push(nname);
}

fn build_weapon_prof_by_type(pack: &CompiledRulePack) -> HashMap<String, Vec<String>> {
    let mut weapon_prof_by_type: HashMap<String, Vec<String>> = HashMap::new();
    for definition in pack.equipment.values() {
        let nname = normalized(&definition.name);
        let nid = normalized(&definition.id);
        for tag in &definition.type_tags {
            let ntag = normalized(tag);
            let list = weapon_prof_by_type.entry(ntag).or_default();
            list.push(nname.clone());
            list.push(nid.clone());
        }
    }
    weapon_prof_by_type
}

fn build_repeatable_abilities(pack: &CompiledRulePack) -> Vec<String> {
    let mut repeatable_abilities: Vec<String> = pack
        .abilities
        .iter()
        .filter(|(_, ability)| ability.stack == Some(true) || ability.multi == Some(true))
        .map(|(id, _)| id.clone())
        .collect();
    if pack
        .abilities
        .contains_key("rogue_special_ability_~_skill_mastery")
    {
        repeatable_abilities.push("rogue_special_ability_~_skill_mastery".into());
    }
    repeatable_abilities.sort();
    repeatable_abilities.dedup();
    repeatable_abilities
}

/// Internal ability-category `.MOD` records that select racial defaults.
///
/// PCGen expresses racial traits as `CATEGORY=Internal|Select Racial Traits`
/// records whose grants are gated by `PRERACE`.  Activate those selector
/// records automatically; the normal grant closure then pulls in the
/// race-specific default ability, whose own grants stay gated by `PREABILITY`.
fn internal_race_selector(entity: &CompiledEntity) -> bool {
    // PCGen models racial defaults as ability-category records whose grants
    // are gated by PRERACE.  After `.MOD` merging the selector may live on the
    // base ability entity, so key/name prefixes are not reliable here.
    entity.effects.iter().any(|effect| {
        matches!(
            effect.action,
            EffectAction::Grant { .. } | EffectAction::GrantByType { .. }
        ) && effect
            .condition
            .as_ref()
            .is_some_and(contains_race_predicate)
    })
}

fn contains_race_predicate(predicate: &Predicate) -> bool {
    match predicate {
        Predicate::HasEntity { entity } => entity.entity_type.eq_ignore_ascii_case("race"),
        // `PRERACE` now lowers to this. Missing it here made
        // `internal_race_selector` return false, so the racial-defaults entity
        // was never activated and a Gnome lost every racial trait — the gate
        // was correct but nothing ever reached it.
        Predicate::RaceMatches { .. } => true,
        Predicate::All(items) | Predicate::Any(items) => items.iter().any(contains_race_predicate),
        Predicate::Not(item) => contains_race_predicate(item),
        Predicate::AtLeast { items, .. } => items.iter().any(contains_race_predicate),
        _ => false,
    }
}

pub fn ability_matches_draft(
    pack: &CompiledRulePack,
    draft: &CharacterDraft,
    entity: &CompiledEntity,
) -> bool {
    class_bonus_feat_matches_draft(pack, draft, entity)
        || draft.abilities.iter().any(|(_, ability)| {
            ability.eq_ignore_ascii_case(&entity.id.key)
                || ability.eq_ignore_ascii_case(&entity.name)
        })
}

fn class_bonus_feat_matches_draft(
    pack: &CompiledRulePack,
    draft: &CharacterDraft,
    entity: &CompiledEntity,
) -> bool {
    let is_feat = entity.category == EntityCategory::Feat;
    let cleric_war = is_feat
        && crate::play_queries::cleric_war::active_grant(draft).is_some_and(|record| {
            entity.id.key == record.focus_feat
                || record.martial_feat.as_ref() == Some(&entity.id.key)
        });
    let familiar_alertness = is_feat
        && entity.name.eq_ignore_ascii_case("Alertness")
        && crate::play_queries::hexblade_familiar::alertness_active(&draft.class_play, "self");
    let knight_grant = is_feat
        && ((entity.name.eq_ignore_ascii_case("Mounted Combat")
            && draft.level_in_class("Knight") > 0
            && crate::bonus_feats::class_auto_bonus_feat_level(pack, "Knight", "Mounted Combat")
                .is_some_and(|lvl| draft.level_in_class("Knight") >= lvl))
            || (!draft.knight_bonus_feats.is_empty() && {
                let knight_slots = crate::bonus_feats::knight_bonus_feat_levels(pack);
                let knight_level = draft.level_in_class("Knight");
                draft.knight_bonus_feats.iter().any(|(level, choice)| {
                    knight_slots.contains(level)
                        && knight_level >= *level
                        && entity.name.eq_ignore_ascii_case(choice.feat.name())
                })
            }));
    let monk_grant = !draft.monk_bonus_feats.is_empty() && {
        let monk_level = draft.level_in_class("Monk");
        draft.monk_bonus_feats.iter().any(|(level, feat)| {
            monk_level >= *level
                && entity.name.eq_ignore_ascii_case(feat.name())
                && crate::bonus_feats::monk_bonus_feat_levels_for(pack, *feat).contains(level)
        })
    };
    let scout_grant = is_feat && !draft.scout_bonus_feats.is_empty() && {
        let scout_slots = crate::bonus_feats::scout_bonus_feat_levels(pack);
        let scout_level = draft.level_in_class("Scout");
        draft.scout_bonus_feats.iter().any(|(level, choice)| {
            scout_slots.contains(level) && scout_level >= *level && entity.id.key == choice.feat_id
        })
    };
    let hexblade_grant = is_feat && !draft.hexblade_bonus_feats.is_empty() && {
        let hexblade_slots = crate::bonus_feats::hexblade_bonus_feat_levels(pack);
        let hexblade_level = draft.level_in_class("Hexblade");
        draft.hexblade_bonus_feats.iter().any(|(level, choice)| {
            hexblade_slots.contains(level)
                && hexblade_level >= *level
                && entity.id.key == choice.feat_id
        })
    };
    let dragon_focus = is_feat
        && !draft.dragon_skill_focus.is_empty()
        && entity.name.eq_ignore_ascii_case("Skill Focus")
        && {
            let dragon_slots = crate::bonus_feats::dragon_shaman_skill_focus_levels(pack);
            let dragon_level = draft.level_in_class("Dragon Shaman");
            draft
                .dragon_skill_focus
                .iter()
                .any(|(level, _)| dragon_slots.contains(level) && dragon_level >= *level)
        };
    cleric_war
        || familiar_alertness
        || favored_soul_bonus_feat_matches(pack, draft, entity, is_feat)
        || knight_grant
        || monk_grant
        || scout_grant
        || hexblade_grant
        || dragon_focus
}

fn favored_soul_bonus_feat_matches(
    pack: &CompiledRulePack,
    draft: &CharacterDraft,
    entity: &CompiledEntity,
    is_feat: bool,
) -> bool {
    if !is_feat || draft.class_play.divine.favored_soul_deitys_favor.is_some() {
        return false;
    }
    let fs_level = draft.level_in_class("Favored Soul");
    let favored_soul_grant = !draft.class_play.divine.favored_soul_weapon_feats.is_empty()
        && draft
            .class_play
            .divine
            .favored_soul_weapon_feats
            .iter()
            .any(|(level, record)| {
                fs_level >= *level
                    && entity.id.key == record.feat_id
                    && !record.weapon.trim().is_empty()
                    && !record.source.trim().is_empty()
                    && crate::bonus_feats::favored_soul_deity_weapon_feat_for_level(pack, *level)
                        .is_some_and(|(expected, _)| entity.name.eq_ignore_ascii_case(expected))
            });
    let favored_soul_alternative = !draft
        .class_play
        .divine
        .favored_soul_alternative_feats
        .is_empty()
        && {
            let favored_soul_slots = crate::bonus_feats::favored_soul_deity_weapon_levels(pack);
            draft
                .class_play
                .divine
                .favored_soul_alternative_feats
                .iter()
                .any(|(level, record)| {
                    favored_soul_slots.contains(level)
                        && fs_level >= *level
                        && entity.id.key == record.acquisition.feat_id
                        && !record.weapon.trim().is_empty()
                        && !record.source.trim().is_empty()
                })
        };
    favored_soul_grant || favored_soul_alternative
}

pub(crate) fn equipment_matches_draft(draft: &CharacterDraft, entity: &CompiledEntity) -> bool {
    draft.equipment.iter().any(|item| {
        !crate::play_queries::druid_actions::equipment_is_melded(draft, item)
            && (normalized(item) == normalized(&entity.id.key)
                || normalized(item) == normalized(&entity.name))
    })
}

pub(crate) fn class_level_is_active(
    class_levels: &[ClassLevelSummary],
    class_id: &str,
    level: u32,
) -> bool {
    class_levels.iter().any(|entry| {
        entry.level >= level
            && (entry.class_id.eq_ignore_ascii_case(class_id)
                || normalized(&entry.class_id) == normalized(class_id))
    })
}

pub(super) fn draft_has_ability_sources(draft: &CharacterDraft) -> bool {
    !draft.abilities.is_empty()
        || !draft.monk_bonus_feats.is_empty()
        || !draft.scout_bonus_feats.is_empty()
        || !draft.hexblade_bonus_feats.is_empty()
        || !draft.dragon_skill_focus.is_empty()
        || !draft.knight_bonus_feats.is_empty()
        || !draft.class_play.divine.favored_soul_weapon_feats.is_empty()
        || !draft
            .class_play
            .divine
            .favored_soul_alternative_feats
            .is_empty()
        || draft.level_in_class("Knight") > 0
        || crate::play_queries::cleric_war::active_grant(draft).is_some()
        || crate::play_queries::hexblade_familiar::alertness_active(&draft.class_play, "self")
}

pub(super) fn initial_entities(
    pack: &CompiledRulePack,
    pack_index: &PackEffectIndex,
    draft: &CharacterDraft,
) -> Vec<usize> {
    let mut indexes = BTreeSet::new();
    let class_levels = crate::engine::effective_class_levels(pack, draft);
    let norm_race = normalized(&draft.race_id);
    if let Some(race_indices) = pack_index.by_key.get(&norm_race) {
        for &idx in race_indices {
            if pack.entities[idx].category == EntityCategory::Race {
                indexes.insert(idx);
            }
        }
    }
    for &idx in &pack_index.internal_race_selectors {
        indexes.insert(idx);
    }
    for &idx in &pack_index.class_entities {
        let entity = &pack.entities[idx];
        if draft.level_in_class(&entity.id.key) > 0 || draft.level_in_class(&entity.name) > 0 {
            indexes.insert(idx);
        }
    }
    if !class_levels.is_empty() {
        let active_class_map: HashMap<String, u32> = class_levels
            .iter()
            .map(|entry| (normalized(&entry.class_id), entry.level))
            .collect();
        for &(idx, ref norm_cid, level) in &pack_index.class_level_entities {
            if active_class_map
                .get(norm_cid)
                .is_some_and(|&cl| cl >= level)
            {
                indexes.insert(idx);
            }
        }
    }
    let has_abilities = draft_has_ability_sources(draft);
    let has_extra = !draft.equipment.is_empty()
        || !draft.active_states.is_empty()
        || !draft.templates.is_empty()
        || !draft.acquired_templates.is_empty()
        || has_abilities;
    if has_extra {
        for (index, entity) in pack.entities.iter().enumerate() {
            let key = &pack_index.normalized_keys[index];
            let active = match &entity.category {
                EntityCategory::Equipment => {
                    !draft.equipment.is_empty() && equipment_matches_draft(draft, entity)
                }
                EntityCategory::Spell | EntityCategory::Skill => {
                    !draft.active_states.is_empty()
                        && draft.active_states.iter().any(|state| {
                            let ns = normalized(state);
                            ns == *key || ns == pack_index.normalized_names[index]
                        })
                }
                EntityCategory::Template => {
                    (!draft.templates.is_empty() || !draft.acquired_templates.is_empty())
                        && draft
                            .templates
                            .iter()
                            .map(String::as_str)
                            .chain(
                                draft
                                    .acquired_templates
                                    .iter()
                                    .map(|step| step.template_id.as_str()),
                            )
                            .any(|template| {
                                let nt = normalized(template);
                                nt == *key || nt == pack_index.normalized_names[index]
                            })
                }
                category if category.is_ability_like() => {
                    has_abilities && ability_matches_draft(pack, draft, entity)
                }
                _ => false,
            };
            if active {
                indexes.insert(index);
            }
        }
    }
    indexes.into_iter().collect()
}

pub(super) fn find_entity(
    pack: &CompiledRulePack,
    pack_index: &PackEffectIndex,
    entity: &EntityId,
) -> Option<usize> {
    let target_key = normalized(&entity.key);
    let mut candidate_indices: Vec<usize> = Vec::new();
    if let Some(indices) = pack_index.by_key.get(&target_key) {
        candidate_indices.extend(indices.iter().copied());
    }
    if let Some(indices) = pack_index.by_name.get(&target_key) {
        candidate_indices.extend(indices.iter().copied());
    }
    for &idx in &pack_index.mod_name_entities {
        let cname = &pack_index.normalized_names[idx];
        if cname
            .strip_suffix(".mod")
            .is_some_and(|base| base == target_key || base.ends_with(&target_key))
        {
            candidate_indices.push(idx);
        }
    }
    candidate_indices.sort_unstable();
    candidate_indices.dedup();
    if let Some(&exact) = candidate_indices
        .iter()
        .find(|&&idx| pack.entities[idx].id == *entity)
    {
        return Some(exact);
    }
    let mut key_fallback: Option<usize> = None;
    let mut name_fallback: Option<usize> = None;
    let mut effect_fallback: Option<usize> = None;
    for index in candidate_indices {
        let candidate = &pack.entities[index];
        let candidate_key = &pack_index.normalized_keys[index];
        let candidate_name = &pack_index.normalized_names[index];
        let name_match = *candidate_name == target_key
            || candidate_name
                .strip_suffix(".mod")
                .is_some_and(|base| base == target_key || base.ends_with(&target_key));
        let key_match = *candidate_key == target_key;
        if !key_match && !name_match {
            continue;
        }
        if key_match
            && candidate
                .ability_category
                .as_deref()
                .is_some_and(|pool| pool.eq_ignore_ascii_case(&entity.entity_type))
        {
            return Some(index);
        }
        if name_match && !candidate.effects.is_empty() {
            return Some(index);
        }
        if key_match {
            key_fallback.get_or_insert(index);
        } else {
            name_fallback.get_or_insert(index);
        }
        if !candidate.effects.is_empty() {
            effect_fallback.get_or_insert(index);
        }
    }
    key_fallback.or(name_fallback).or(effect_fallback)
}

/// Resolve a known spell's definition by key or by display name.
pub(super) fn find_spell<'a>(
    pack: &'a CompiledRulePack,
    name: &str,
) -> Option<&'a pcgen_core::SpellDefinition> {
    pack.spells.get(name).or_else(|| {
        pack.spells
            .iter()
            .find(|(key, spell)| {
                key.eq_ignore_ascii_case(name) || spell.name.eq_ignore_ascii_case(name)
            })
            .map(|(_, spell)| spell)
    })
}

/// A progression is "populated" when it actually has table data.  Monster
/// classes can have an entry with empty vectors, which must be treated as
/// absent so their formula BONUS tags are applied instead.
pub(super) fn class_progression_for<'a>(
    pack: &'a CompiledRulePack,
    entity_key: &str,
) -> Option<&'a pcgen_core::ClassProgression> {
    // Class-level entities carry keys such as `charlie_class#1`; the
    // progression is keyed by the class id only.
    let class_key = entity_key.split('#').next().unwrap_or(entity_key);
    let wanted = normalized(class_key);
    pack.progressions.get(class_key).or_else(|| {
        pack.progressions
            .iter()
            .find(|(key, _)| key.eq_ignore_ascii_case(class_key) || normalized(key) == wanted)
            .map(|(_, progression)| progression)
    })
}

pub(super) fn find_variant<'a>(
    pack: &'a CompiledRulePack,
    id: &str,
) -> Option<&'a pcgen_core::VariantDefinition> {
    pack.variants.get(id).or_else(|| {
        pack.variants
            .iter()
            .find(|(key, _)| key.eq_ignore_ascii_case(id))
            .map(|(_, variant)| variant)
    })
}

pub(super) fn class_progression_is_populated(progression: &pcgen_core::ClassProgression) -> bool {
    !progression.base_attack_bonus.is_empty()
        || !progression.fortitude.is_empty()
        || !progression.reflex.is_empty()
        || !progression.will.is_empty()
}
