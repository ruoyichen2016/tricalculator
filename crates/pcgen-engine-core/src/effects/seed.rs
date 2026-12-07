//! Pre-execution seeding of static character traits, proficiencies, spellcasting
//! prerequisites, active abilities, and runtime formula vocabulary variables.

use super::body::{
    draft_all_template_names, find_race_definition, find_template_definition,
    resolve_draft_creature_body,
};
use super::bonuses::seed_weapon_bonus;
use super::execution::unavailable_class_source;
use super::index::{
    ability_matches_draft, draft_has_ability_sources, find_spell, initial_entities, PackEffectIndex,
};
use super::skills::character_class_skills;
use super::state::{normalized, EffectState};
use crate::draft::CharacterDraft;
use pcgen_core::{CastingType, CompiledRulePack, SpellPowerType};
use std::collections::{BTreeMap, BTreeSet};

struct RaceTemplateTraits {
    size: String,
    race_types: Vec<String>,
    templates: BTreeSet<String>,
    race_creature_type: Option<String>,
    race_subtypes: Vec<String>,
    race_counts_as: BTreeSet<String>,
    creature_body: Option<pcgen_core::creature_body::CreatureBody>,
    body_diagnostics: Vec<String>,
    vision: Vec<String>,
    region: String,
    legs: u32,
    hands: u32,
    movement: BTreeMap<String, u32>,
}

struct KnownSpellTraits {
    descriptors: BTreeMap<String, Vec<u32>>,
    subschools: BTreeMap<String, Vec<u32>>,
    schools: BTreeMap<String, Vec<u32>>,
}

struct SpellcastingPrereq {
    spell_powers: BTreeSet<SpellPowerType>,
    max_spell_level: BTreeMap<SpellPowerType, u32>,
    spell_slots_by_type: BTreeMap<(String, u32), u32>,
    has_spellbook: bool,
    class_casting: BTreeMap<String, CastingType>,
    casting_errors: Vec<String>,
}

struct EquipmentTraits {
    equipment_values: BTreeSet<String>,
    item_types: BTreeMap<String, Vec<String>>,
    item_wields: BTreeMap<String, String>,
    equipped_primary: BTreeSet<String>,
    equipped_secondary: BTreeSet<String>,
    equipped_two_hands: BTreeSet<String>,
    equipped_both: BTreeSet<String>,
}

/// Build the initial `EffectState` seed and active entity list before the
/// fixed-point effect execution loop runs.
pub(super) fn build_initial_effect_state(
    pack: &CompiledRulePack,
    pack_index: &PackEffectIndex,
    draft: &CharacterDraft,
) -> (Vec<usize>, EffectState) {
    let class_traits = pack_index.class_traits.clone();
    let ability_traits = pack_index.ability_traits.clone();
    let skill_types = pack_index.skill_types.clone();
    // `PRECSKILL` asks whether a skill is a *class skill*, which is a property of
    // the character's classes rather than of anything spent.  It has to be known
    // before the effect loop, like vision and the base saves.
    let class_skills = character_class_skills(pack, draft, &skill_types, Some(pack_index));
    let known_spells = derive_known_spell_traits(pack, draft);
    let race_traits = derive_race_and_template_traits(pack, draft);
    let class_levels = character_class_levels(pack, draft);
    let spell_types = derive_spell_types(pack, draft);
    let initial = initial_entities(pack, pack_index, draft);

    let mut spellcasting = derive_spellcasting_prereq(pack, draft);
    apply_psionic_max_power_level(pack, pack_index, draft, &mut spellcasting.max_spell_level);

    let equipment = derive_equipment_traits(pack, draft);
    let (weapon_proficiencies, languages, favored_soul_error) =
        derive_proficiencies_and_languages(pack, pack_index, draft, &initial);
    let domains = derive_domains(draft);

    let mut stat_diagnostics = Vec::new();
    let mut unresolved_variables = BTreeSet::new();
    let ability_modifiers = derive_ability_modifiers(
        pack,
        draft,
        race_traits.creature_body.as_ref(),
        &mut stat_diagnostics,
        &mut unresolved_variables,
    );
    let hit_dice = compute_hit_dice(pack, draft, race_traits.creature_body.as_ref());
    let body_diagnostics = race_traits.body_diagnostics;

    let mut state = EffectState {
        unresolved_variables,
        size: race_traits.size,
        legs: race_traits.legs,
        race_types: race_traits.race_types,
        race_creature_type: race_traits.race_creature_type,
        race_subtypes: race_traits.race_subtypes,
        race_counts_as: race_traits.race_counts_as,
        creature_body: race_traits.creature_body,
        skill_types,
        class_skills,
        spell_descriptors: known_spells.descriptors,
        spell_subschools: known_spells.subschools,
        spell_schools: known_spells.schools,
        campaigns: pack.header.campaigns.clone(),
        ability_traits,
        class_traits,
        vision: race_traits.vision,
        region: race_traits.region,
        character_class_levels: class_levels,
        ability_modifiers,
        spell_powers: spellcasting.spell_powers,
        max_spell_level: spellcasting.max_spell_level,
        spell_slots_by_type: spellcasting.spell_slots_by_type,
        has_spellbook: spellcasting.has_spellbook,
        class_casting: spellcasting.class_casting,
        spell_types,
        templates: race_traits.templates,
        hands: race_traits.hands,
        movement: race_traits.movement,
        equipment_values: equipment.equipment_values,
        item_types: equipment.item_types,
        item_wields: equipment.item_wields,
        equipped_primary: equipment.equipped_primary,
        equipped_secondary: equipment.equipped_secondary,
        equipped_two_hands: equipment.equipped_two_hands,
        equipped_both: equipment.equipped_both,
        weapon_proficiencies,
        languages,
        domains,
        deity_alignment: draft
            .deity
            .as_deref()
            .and_then(|deity| pack.deities.get(deity))
            .and_then(|definition| definition.alignment.clone()),
        hit_dice,
        ..EffectState::default()
    };
    state.extend_diagnostics(crate::snapshot::SnapshotDomain::CoreStats, body_diagnostics);
    if let Some(error) = favored_soul_error {
        state.push_diagnostic(crate::snapshot::SnapshotDomain::Spellcasting, error);
    }
    state.extend_diagnostics(crate::snapshot::SnapshotDomain::CoreStats, stat_diagnostics);
    state.extend_diagnostics(
        crate::snapshot::SnapshotDomain::Spellcasting,
        spellcasting.casting_errors,
    );

    seed_active_abilities_and_flaws(pack, pack_index, draft, &mut state);
    seed_runtime_variables(pack, draft, &mut state);
    state.extend_diagnostics(
        crate::snapshot::SnapshotDomain::Combat,
        crate::bab::bab_cycle_diagnostics(pack, &initial),
    );
    crate::native_overrides::seed_skill_focus_bindings(pack, draft, &mut state.choice_bindings);
    (initial, state)
}

fn derive_race_and_template_traits(
    pack: &CompiledRulePack,
    draft: &CharacterDraft,
) -> RaceTemplateTraits {
    let race = find_race_definition(pack, &draft.race_id);
    let resolution = resolve_draft_creature_body(pack, draft);
    let ordered_template_names = draft_all_template_names(pack, draft);
    let templates: BTreeSet<String> = ordered_template_names
        .iter()
        .map(|name| name.to_ascii_lowercase())
        .collect();

    let race_types = race
        .map(|race| {
            race.type_tags
                .iter()
                .map(|tag| tag.to_ascii_lowercase())
                .collect()
        })
        .unwrap_or_default();

    let size = resolution
        .body
        .as_ref()
        .map(|body| body.size.clone())
        .or_else(|| {
            race.map(|race| race.size.clone())
                .filter(|size| !size.trim().is_empty())
        })
        .unwrap_or_else(|| "Medium".to_string());

    let race_creature_type = resolution.body.as_ref().and_then(|body| {
        resolution
            .has_explicit_creature_type
            .then(|| body.creature_type.to_ascii_lowercase())
    });
    let race_subtypes = resolution
        .body
        .as_ref()
        .map(|body| {
            body.subtypes
                .iter()
                .map(|sub| sub.to_ascii_lowercase())
                .collect()
        })
        .unwrap_or_default();
    let race_counts_as = resolution
        .body
        .as_ref()
        .map(|body| {
            body.counts_as
                .iter()
                .map(|entry| entry.trim().to_ascii_lowercase())
                .collect()
        })
        .unwrap_or_default();

    let legs = derive_legs(pack, race, &ordered_template_names);
    let (mut vision, region) = derive_vision_and_region(pack, race, &templates);
    if let Some(body) = &resolution.body {
        for entry in &body.granted_vision {
            if !vision
                .iter()
                .any(|existing| existing.eq_ignore_ascii_case(entry))
            {
                vision.push(entry.clone());
            }
        }
    }
    let hands = race.map(|race| race.hands).unwrap_or(2);
    let movement = crate::play_queries::druid_actions::shape_movement(draft).unwrap_or_else(|| {
        resolution
            .body
            .as_ref()
            .map(|body| body.movement.clone())
            .unwrap_or_else(|| race.map(|race| race.movement.clone()).unwrap_or_default())
    });

    RaceTemplateTraits {
        size,
        race_types,
        templates,
        race_creature_type,
        race_subtypes,
        race_counts_as,
        creature_body: resolution.body,
        body_diagnostics: resolution.diagnostics,
        vision,
        region,
        legs,
        hands,
        movement,
    }
}

fn derive_legs(
    pack: &CompiledRulePack,
    race: Option<&pcgen_core::domain::RaceDefinition>,
    ordered_templates: &[String],
) -> u32 {
    // `LegsFacet.getLegs` starts from the race's `LEGS` — `IntegerKey.LEGS`
    // defaults to 2 — and then walks the character's templates in order, the last
    // one stating a value winning.  A character with no race has none at all.
    let mut legs = race.map(|race| race.traits.legs.unwrap_or(2)).unwrap_or(0);
    for name in ordered_templates {
        if let Some(value) =
            find_template_definition(pack, name).and_then(|template| template.traits.legs)
        {
            legs = value;
        }
    }
    legs
}

fn derive_vision_and_region(
    pack: &CompiledRulePack,
    race: Option<&pcgen_core::domain::RaceDefinition>,
    templates: &BTreeSet<String>,
) -> (Vec<String>, String) {
    // Vision and spell resistance come from the race *and* the templates
    // together.  `merge_creature_traits` does this in the engine layer, but it
    // runs after `apply_effects` and `predicate_holds` cannot reach it — so
    // `PREVISION` and `PRESRGTEQ` could not be answered at all.  Neither merge
    // needs a gate evaluated, so both can be done here, before the effect loop.
    let mut vision: Vec<String> = Vec::new();
    if let Some(race) = race {
        vision.extend(race.traits.vision.iter().cloned());
    }
    // Region is template-only, unlike vision and spell resistance: PCGen's
    // `RegionFacet.getTemplateRegion` walks `PCTemplate` objects and a `REGION:`
    // on a race row is an unrecognized token there.  The third-party data does
    // put one on races, so honouring it from the race would invent a region the
    // reference does not have.  Templates are reduced keeping the last, with the
    // region and subregion tracked independently.
    let mut region: Option<String> = None;
    let mut subregion: Option<String> = None;
    for name in templates {
        if let Some(template) = find_template_definition(pack, name) {
            vision.extend(template.traits.vision.iter().cloned());
            if template.traits.region.is_some() {
                region = template.traits.region.clone();
            }
            if template.traits.subregion.is_some() {
                subregion = template.traits.subregion.clone();
            }
        }
    }
    let formatted_region = match (region.as_deref(), subregion.as_deref()) {
        (Some(region), Some(subregion)) => format!("{region} ({subregion})"),
        (Some(region), None) => region.to_string(),
        // PCGen's `Region.NONE`, which is what `getFullRegion` returns when
        // no template sets one.
        (None, None) => "None".to_string(),
        (None, Some(subregion)) => format!("None ({subregion})"),
    };
    (vision, formatted_region)
}

fn derive_known_spell_traits(pack: &CompiledRulePack, draft: &CharacterDraft) -> KnownSpellTraits {
    // `PRESPELLDESCRIPTOR` counts the character's known spells per descriptor, so
    // each draft spell has to be joined to its `DESCRIPTOR:` list here.
    let mut descriptors: BTreeMap<String, Vec<u32>> = BTreeMap::new();
    let mut subschools: BTreeMap<String, Vec<u32>> = BTreeMap::new();
    let mut schools: BTreeMap<String, Vec<u32>> = BTreeMap::new();
    for spell in &draft.spells {
        let Some(definition) = find_spell(pack, &spell.name) else {
            continue;
        };
        for descriptor in &definition.descriptors {
            descriptors
                .entry(descriptor.to_ascii_lowercase())
                .or_default()
                .push(spell.level);
        }
        if let Some(subschool) = definition.subschool.as_deref() {
            subschools
                .entry(subschool.to_ascii_lowercase())
                .or_default()
                .push(spell.level);
        }
        if !definition.school.trim().is_empty() {
            schools
                .entry(definition.school.to_ascii_lowercase())
                .or_default()
                .push(spell.level);
        }
    }
    KnownSpellTraits {
        descriptors,
        subschools,
        schools,
    }
}

fn derive_spell_types(pack: &CompiledRulePack, draft: &CharacterDraft) -> BTreeSet<String> {
    // `PRESPELLCAST:TYPE=` asks about the character's own classes' `SpellType`
    // facts, so it cannot be answered from `class_traits`, which holds every class
    // in the pack.
    crate::engine::effective_class_levels(pack, draft)
        .iter()
        .filter_map(|entry| {
            pack.classes
                .get(&entry.class_id)
                .or_else(|| {
                    pack.classes
                        .iter()
                        .find(|(key, _)| key.eq_ignore_ascii_case(&entry.class_id))
                        .map(|(_, class)| class)
                })
                .map(|class| class.spell_type.clone())
        })
        // `getSpellType` answers `None` when the class declares no spell type,
        // which is what `PRESPELLCAST:TYPE=None` asks about.
        .map(|spell_type| {
            if spell_type.is_empty() {
                "None".to_string()
            } else {
                spell_type
            }
        })
        .collect()
}

/// Stage-A spellcasting state: derived only from class levels and static
/// class definitions, never from effects, so `PRESPELL*` predicates can be
/// evaluated without a fixed-point loop.
fn derive_spellcasting_prereq(
    pack: &CompiledRulePack,
    draft: &CharacterDraft,
) -> SpellcastingPrereq {
    let mut spell_powers = BTreeSet::new();
    let mut max_spell_level: BTreeMap<SpellPowerType, u32> = BTreeMap::new();
    let mut spell_slots_by_type: BTreeMap<(String, u32), u32> = BTreeMap::new();
    let mut has_spellbook = false;
    let mut class_casting = BTreeMap::new();
    let mut casting_errors = Vec::new();
    let tracks = crate::magic::casting_levels(pack, draft, &mut casting_errors);
    for entry in crate::engine::effective_class_levels(pack, draft) {
        let Some(class) = pack.classes.get(&entry.class_id).or_else(|| {
            pack.classes
                .iter()
                .find(|(key, _)| key.eq_ignore_ascii_case(&entry.class_id))
                .map(|(_, class)| class)
        }) else {
            continue;
        };
        class_casting.insert(class.id.clone(), class.casting_type);
        if class.requires_spellbook {
            has_spellbook = true;
        }
        // `countSpellCastTypeLevel` walks every class and matches the
        // `FACT:SpellType` text with no spellcasting-ability filter — and skips a
        // class whose fact is unset, which is why an empty text contributes
        // nothing here.
        if !class.spell_type.is_empty() {
            if let Some(table) = class
                .spell_slots
                .get(tracks.get(&class.id).unwrap_or(&entry.level))
            {
                for (level, count) in table.iter().enumerate() {
                    if *count == 0 {
                        continue;
                    }
                    *spell_slots_by_type
                        .entry((class.spell_type.to_ascii_lowercase(), level as u32))
                        .or_insert(0) += *count;
                }
            }
        }
        if class.spellcasting_ability.is_none() && !class.is_psionic {
            continue;
        }
        // Psionic classes often carry `FACT:SpellType|Psionic` without
        // `SPELLSTAT`; treat `is_psionic` as authoritative and default to INT.
        let power = if class.spell_power != SpellPowerType::Unknown {
            class.spell_power
        } else if class.is_psionic {
            SpellPowerType::Psionic
        } else {
            SpellPowerType::Unknown
        };
        if power != SpellPowerType::Unknown {
            spell_powers.insert(power);
        }
        if let Some(table) = class
            .spell_slots
            .get(tracks.get(&class.id).unwrap_or(&entry.level))
        {
            for (level, count) in table.iter().enumerate() {
                if *count == 0 {
                    continue;
                }
                let level = level as u32;
                max_spell_level
                    .entry(power)
                    .and_modify(|current| *current = (*current).max(level))
                    .or_insert(level);
            }
        }
    }
    SpellcastingPrereq {
        spell_powers,
        max_spell_level,
        spell_slots_by_type,
        has_spellbook,
        class_casting,
        casting_errors,
    }
}

fn apply_psionic_max_power_level(
    pack: &CompiledRulePack,
    pack_index: &PackEffectIndex,
    draft: &CharacterDraft,
    max_spell_level: &mut BTreeMap<SpellPowerType, u32>,
) {
    for (name, level) in crate::magic::psionic_levels(pack, draft) {
        let Some(class) = pack.classes.get(&name) else {
            continue;
        };
        let psionic_meta = crate::magic::class_magic_with_index(pack, pack_index, &name)
            .and_then(|m| m.psionic.as_ref());
        let grade = if let Some(meta) = psionic_meta {
            if let Some(&max_lvl) = meta.max_power_level_by_level.get(&level.to_string()) {
                max_lvl
            } else {
                let effective = level.saturating_sub(meta.manifester_level_offset);
                let key = name.to_ascii_lowercase();
                match key.as_str() {
                    "psion" | "wilder" | "erudite" | "ardent" => level.div_ceil(2).min(9),
                    "psychic warrior" | "lurk" => level.div_ceil(3).min(6),
                    "divine mind" => pcgen_core::psionics::divine_mind_power_limits(level).2,
                    _ => effective.div_ceil(2).min(9),
                }
            }
        } else {
            let key = name.to_ascii_lowercase();
            match key.as_str() {
                "psion" | "wilder" | "erudite" | "ardent" => level.div_ceil(2).min(9),
                "psychic warrior" | "lurk" => level.div_ceil(3).min(6),
                "divine mind" => pcgen_core::psionics::divine_mind_power_limits(level).2,
                _ => 0,
            }
        };
        let stat = psionic_meta
            .map(|m| m.ability.as_str())
            .filter(|s| !s.is_empty())
            .or(class.spellcasting_ability.as_deref())
            .unwrap_or("INT");
        let grade = grade.min(
            draft
                .stats
                .get(stat)
                .copied()
                .unwrap_or(10)
                .saturating_sub(10)
                .max(0) as u32,
        );
        let maximum = max_spell_level.entry(SpellPowerType::Psionic).or_insert(0);
        *maximum = (*maximum).max(grade);
    }
}

fn derive_equipment_traits(pack: &CompiledRulePack, draft: &CharacterDraft) -> EquipmentTraits {
    let mut equipment_values = BTreeSet::new();
    let mut equipped_primary = BTreeSet::new();
    let mut equipped_secondary = BTreeSet::new();
    let mut equipped_both = BTreeSet::new();
    // `PreEquipTwoWeaponTester` asks about `EquipmentLocation.EQUIPPED_TWO_HANDS`,
    // which comes from the character's equip *slots* rather than from the items'
    // `WIELD` tags — that is what the `.pcg`'s `EQUIPSET:` rows are for.
    let equipped_two_hands: BTreeSet<String> = draft
        .equip_slots
        .iter()
        .filter(|(_, location)| location.as_str() == "two_hands")
        .map(|(item, _)| normalized(item))
        .collect();
    for item in &draft.equipment {
        let normalized_item = normalized(item);
        equipment_values.insert(normalized_item.clone());
        for (id, definition) in &pack.equipment {
            if normalized(id) == normalized_item || normalized(&definition.name) == normalized_item
            {
                equipment_values.extend(definition.type_tags.iter().map(|tag| normalized(tag)));
                if let Some(wield) = &definition.wield {
                    equipment_values.insert(normalized(wield));
                }
                if definition.slot == pcgen_core::equipment::EquipSlot::Weapon
                    || definition.slot == pcgen_core::equipment::EquipSlot::Shield
                {
                    match definition
                        .wield
                        .as_deref()
                        .map(|wield| wield.to_ascii_lowercase())
                        .as_deref()
                    {
                        Some("twohanded") | Some("two-handed") | Some("both") => {
                            equipped_both.insert(normalized_item.clone());
                        }
                        Some("offhand") | Some("off-hand") | Some("secondary") => {
                            equipped_secondary.insert(normalized_item.clone());
                        }
                        _ => {
                            equipped_primary.insert(normalized_item.clone());
                        }
                    }
                }
            }
        }
    }
    // `PREITEM` matches possessed items by name and by type.  The name test reads
    // the draft's own list; the type test needs the definition, resolved the way
    // `Engine::resolve_equipment` does.
    let mut item_types: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut item_wields: BTreeMap<String, String> = BTreeMap::new();
    for item in &draft.equipment {
        let customised = draft
            .equipment_base_items
            .get(&item.to_ascii_lowercase())
            .cloned();
        let display = draft
            .equipment_display_names
            .get(&item.to_ascii_lowercase())
            .cloned();
        let lookup = normalized(
            display
                .as_deref()
                .or(customised.as_deref())
                .unwrap_or(item.as_str())
                .trim(),
        );
        for (id, definition) in &pack.equipment {
            if normalized(id) == lookup || normalized(&definition.name) == lookup {
                let mut tags = definition.type_tags.clone();
                let draft_mods = draft
                    .equipment_modifiers
                    .get(&item.to_ascii_lowercase())
                    .map(Vec::as_slice)
                    .unwrap_or(&[]);
                for modifier in definition.equipment_mods.iter().chain(draft_mods.iter()) {
                    let upper = modifier.to_ascii_uppercase();
                    if upper.strip_prefix("PLUS").is_some_and(|rest| {
                        rest.strip_suffix(['A', 'S', 'W'])
                            .is_some_and(|digits| digits.parse::<i32>().is_ok())
                    }) {
                        for extra in ["Masterwork", "Enhancement", "Magic"] {
                            if !tags.iter().any(|t| t.eq_ignore_ascii_case(extra)) {
                                tags.push(extra.to_string());
                            }
                        }
                    } else if let Some(mod_def) =
                        pack.equipment_modifiers.get(modifier).or_else(|| {
                            pack.equipment_modifiers
                                .iter()
                                .find(|(k, m)| {
                                    k.eq_ignore_ascii_case(modifier)
                                        || m.name.eq_ignore_ascii_case(modifier)
                                })
                                .map(|(_, m)| m)
                        })
                    {
                        let is_enhancement_mod = mod_def
                            .type_tags
                            .iter()
                            .any(|tag| tag.eq_ignore_ascii_case("Enhancement"));
                        for extra in &mod_def.item_types {
                            if extra.eq_ignore_ascii_case("Enhancement") && !is_enhancement_mod {
                                continue;
                            }
                            if !tags.iter().any(|t| t.eq_ignore_ascii_case(extra)) {
                                tags.push(extra.clone());
                            }
                        }
                    }
                }
                item_types.insert(normalized(item), tags);
                if let Some(wield) = &definition.wield {
                    item_wields.insert(normalized(item), normalized(wield));
                }
            }
        }
    }
    EquipmentTraits {
        equipment_values,
        item_types,
        item_wields,
        equipped_primary,
        equipped_secondary,
        equipped_two_hands,
        equipped_both,
    }
}

fn derive_proficiencies_and_languages(
    pack: &CompiledRulePack,
    pack_index: &PackEffectIndex,
    draft: &CharacterDraft,
    initial: &[usize],
) -> (BTreeSet<String>, BTreeSet<String>, Option<String>) {
    let mut weapon_proficiencies: BTreeSet<String> = draft
        .abilities
        .iter()
        .map(|(_, key)| normalized(key))
        .collect();
    for class in crate::engine::effective_class_levels(pack, draft) {
        if let Some(magic) = crate::magic::class_magic_with_index(pack, pack_index, &class.class_id)
        {
            for grant in magic
                .proficiencies
                .iter()
                .filter(|g| g.level <= class.level)
            {
                for group in &grant.weapon_groups {
                    seed_weapon_bonus(
                        pack_index,
                        &mut weapon_proficiencies,
                        &format!("TYPE.{group}"),
                    );
                }
                for weapon in &grant.weapons {
                    seed_weapon_bonus(pack_index, &mut weapon_proficiencies, weapon);
                }
            }
        }
    }
    if let Some(record) = crate::play_queries::cleric_war::active_grant(draft)
        .filter(|record| record.martial_feat.is_some())
    {
        seed_weapon_bonus(pack_index, &mut weapon_proficiencies, &record.weapon);
    }
    let favored_soul_weapon = crate::play_queries::favored_soul::favored_weapon(pack, draft);
    if let Ok(Some(weapon)) = &favored_soul_weapon {
        seed_weapon_bonus(pack_index, &mut weapon_proficiencies, weapon);
    }
    let mut languages: BTreeSet<String> = BTreeSet::new();
    for (slot, selection) in &draft.creation_bonus_languages {
        if *slot > 0 && *slot <= selection.capacity && !selection.language.trim().is_empty() {
            languages.insert(normalized(&selection.language));
        }
    }
    for &index in initial {
        if let Some(entity) = pack.entities.get(index) {
            if crate::native_overrides::domain_entity_retracted(pack, draft, &entity.id) {
                continue;
            }
            for bonus in &entity.metadata.weapon_bonus {
                seed_weapon_bonus(pack_index, &mut weapon_proficiencies, bonus);
            }
            for (from, to) in &entity.metadata.changed_proficiencies {
                weapon_proficiencies.insert(normalized(from));
                weapon_proficiencies.insert(normalized(to));
            }
            for language in &entity.metadata.language_bonus {
                languages.insert(normalized(language));
            }
        }
    }
    let has_fs_deity = draft.deity.is_some()
        || draft.advancement.iter().any(|frame| {
            frame.lanes.iter().any(|lane| {
                lane.class_id.eq_ignore_ascii_case("Favored Soul") && lane.deity.is_some()
            })
        });
    let favored_soul_error = if has_fs_deity {
        favored_soul_weapon.err().map(|error| error.to_string())
    } else {
        None
    };
    (weapon_proficiencies, languages, favored_soul_error)
}

fn derive_domains(draft: &CharacterDraft) -> BTreeSet<String> {
    let mut domains = BTreeSet::new();
    if draft.level_in_class("Cleric") == 0 || crate::play_queries::cleric_faith::active(draft) {
        domains.extend(draft.domains.iter().map(|domain| normalized(domain)));
    }
    for frame in &draft.advancement {
        for lane in &frame.lanes {
            if lane.class_id.eq_ignore_ascii_case("Cleric")
                && !crate::play_queries::cleric_faith::active(draft)
            {
                continue;
            }
            domains.extend(lane.domains.iter().map(|domain| normalized(domain)));
        }
    }
    domains
}

fn derive_ability_modifiers(
    pack: &CompiledRulePack,
    draft: &CharacterDraft,
    creature_body: Option<&pcgen_core::creature_body::CreatureBody>,
    diagnostics: &mut Vec<String>,
    unresolved_variables: &mut BTreeSet<String>,
) -> BTreeMap<String, i32> {
    let mut ability_modifiers = BTreeMap::new();
    let mut stats = crate::play_queries::feature_resolution::encounter_stats(draft);
    if let Some(race) = find_race_definition(pack, &draft.race_id) {
        for (stat, adjustment) in &race.ability_adjustments {
            if crate::play_queries::druid_actions::replaces_physical(draft, stat) {
                continue;
            }
            *stats.entry(stat.clone()).or_insert(10) += adjustment;
        }
    }
    for stat in ["STR", "DEX", "CON", "INT", "WIS", "CHA"] {
        if creature_body.is_some_and(|body| body.nonabilities.contains(stat)) {
            ability_modifiers.insert(stat.to_string(), 0);
            continue;
        }
        let score = stats.get(stat).copied().unwrap_or(10);
        match crate::derived::report(
            crate::engine::stat_modifier_for_pack(pack, stat, score),
            diagnostics,
        ) {
            Some(value) => {
                ability_modifiers.insert(stat.to_string(), value);
            }
            None => {
                unresolved_variables.insert(stat.to_string());
            }
        }
    }
    ability_modifiers
}

fn compute_hit_dice(
    pack: &CompiledRulePack,
    draft: &CharacterDraft,
    creature_body: Option<&pcgen_core::creature_body::CreatureBody>,
) -> u32 {
    draft.total_level()
        + if draft.class_levels().iter().any(|entry| {
            pack.classes
                .get(&entry.class_id)
                .is_some_and(|c| c.is_monster)
        }) {
            0
        } else {
            creature_body
                .map(|body| body.racial_hd)
                .unwrap_or_else(|| pack.races.get(&draft.race_id).map_or(0, |r| r.racial_hd))
        }
}

/// Count character class levels, excluding Monster (Racial) classes.
///
/// When the draft only has advancement frames (no explicit class_levels), fall
/// back to `total_level()` rather than guessing which lanes are racial HD.
fn character_class_levels(pack: &CompiledRulePack, draft: &CharacterDraft) -> u32 {
    let levels = crate::engine::effective_class_levels(pack, draft);
    if levels.is_empty() {
        return draft.total_level();
    }
    levels
        .iter()
        .filter_map(|entry| {
            let class = pack.classes.get(&entry.class_id).or_else(|| {
                pack.classes
                    .iter()
                    .find(|(key, _)| key.eq_ignore_ascii_case(&entry.class_id))
                    .map(|(_, class)| class)
            });
            match class {
                Some(class) if class.is_monster => None,
                _ => Some(entry.level),
            }
        })
        .sum()
}

fn seed_active_abilities_and_flaws(
    pack: &CompiledRulePack,
    pack_index: &PackEffectIndex,
    draft: &CharacterDraft,
    state: &mut EffectState,
) {
    for class in crate::engine::effective_class_levels(pack, draft) {
        if let Some(m) = crate::magic::class_magic_with_index(pack, pack_index, &class.class_id) {
            for g in m.sudden_grants.iter().filter(|g| g.level <= class.level) {
                if let Some(feat) = pack
                    .entities
                    .iter()
                    .find(|e| e.name.eq_ignore_ascii_case(&g.feat))
                {
                    state.active_abilities.insert(feat.id.key.clone());
                }
            }
        }
    }

    // Selected abilities and granted abilities use the same identity set.
    if draft_has_ability_sources(draft) {
        for (idx, e) in pack.entities.iter().enumerate() {
            if e.category.is_ability_like()
                && ability_matches_draft(pack, draft, e)
                && !unavailable_class_source(pack, draft, &e.id.key)
            {
                state.active_abilities.insert(e.id.key.clone());
                state.granted_entity_indices.insert(idx);
            }
        }
    }
    let flaws_count = if draft.abilities.is_empty() {
        0
    } else {
        pack_index
            .flaw_entities
            .iter()
            .filter(|&&idx| ability_matches_draft(pack, draft, &pack.entities[idx]))
            .count()
    };
    if flaws_count > 2 {
        state.push_diagnostic(
            crate::snapshot::SnapshotDomain::General,
            "At most two creation flaws are permitted",
        );
    }
}

fn seed_runtime_variables(
    pack: &CompiledRulePack,
    draft: &CharacterDraft,
    state: &mut EffectState,
) {
    // The runtime formula vocabulary.  PCGen's `CL` / `TL` / `classlevel(...)`
    // are translated at lowering time (see `pcgen_core::formula_vocab`), so the
    // engine only has to publish the values those names refer to.  Doing it
    // here also means `CL` is resolved from the *class* rather than guessed
    // from whichever record happened to carry the formula.
    // The core 3.5 skill synergy amount is a ruleset constant. Imported
    // references are normalized at the compiler boundary, not parsed here.
    if pack
        .header
        .game_mode
        .as_deref()
        .is_some_and(|mode| mode.eq_ignore_ascii_case("35e"))
    {
        state
            .variables
            .insert(pcgen_core::formula_vocab::SKILL_SYNERGY_BONUS.into(), 2);
    }
    state.variables.insert(
        pcgen_core::formula_vocab::CHARACTER_LEVEL.to_string(),
        draft.total_level() as i32,
    );
    state
        .variables
        .insert("TotalCharacterLevel".into(), draft.total_level() as i32);
    state.variables.insert(
        "CHA_MOD".into(),
        state.ability_modifiers.get("CHA").copied().unwrap_or(0),
    );
    state.variables.insert(
        pcgen_core::formula_vocab::HIT_DICE.to_string(),
        state.hit_dice as i32,
    );
    seed_native_feat_and_combat_variables(draft, state);
    seed_class_level_variables(pack, draft, state);
}

fn seed_native_feat_and_combat_variables(draft: &CharacterDraft, state: &mut EffectState) {
    state.variables.insert(
        "ExpandedKnowledgeSelections".into(),
        count_feat_selections(draft, "Expanded Knowledge", "expanded_knowledge"),
    );
    state.variables.insert(
        "FontOfInspirationSelections".into(),
        count_feat_selections(draft, "Font of Inspiration", "font_of_inspiration"),
    );
    // Dragon #344 explicitly includes class precision-damage dice in ambush
    // prerequisites. This native quantity does not reuse imported formulas.
    state.variables.insert(
        "NativeAmbushPrecisionDice".into(),
        crate::play_queries::ambush::native_precision_dice(draft) as i32,
    );
    let native_ninja_level = draft.level_in_class("Ninja").min(20);
    state.variables.insert(
        "NativeNinjaSuddenStrikeDice".into(),
        if native_ninja_level == 0 {
            0
        } else {
            (1 + (native_ninja_level - 1) / 2) as i32
        },
    );
    state.variables.insert(
        "NativeNinjaAcrobatics".into(),
        i32::from(native_ninja_level >= 6),
    );
    let scout_level = crate::play_queries::scout::effective_skirmish_level(draft).min(20);
    let improved_skirmish = draft
        .abilities
        .iter()
        .any(|(_, feat)| feat.eq_ignore_ascii_case("Improved Skirmish"));
    state.variables.insert(
        "NativeScoutSkirmishDice".into(),
        if scout_level == 0 {
            0
        } else {
            (1 + (scout_level - 1) / 4
                + if improved_skirmish && scout_level >= 5 {
                    2
                } else {
                    0
                }) as i32
        },
    );
    state.variables.insert(
        "SwiftHunterFavoredEnemyLevel".into(),
        if draft
            .abilities
            .iter()
            .any(|(_, feat)| feat.eq_ignore_ascii_case("Swift Hunter"))
            && draft.level_in_class("Scout") >= 3
            && draft.level_in_class("Ranger") >= 1
        {
            (draft.level_in_class("Scout") + draft.level_in_class("Ranger")) as i32
        } else {
            draft.level_in_class("Ranger") as i32
        },
    );
    state.variables.insert(
        "DaringOutlawSneakAttackDice".into(),
        if draft
            .abilities
            .iter()
            .any(|(_, feat)| feat.eq_ignore_ascii_case("Daring Outlaw"))
            && draft.level_in_class("Rogue") >= 3
            && draft.level_in_class("Swashbuckler") >= 2
        {
            (draft.level_in_class("Rogue") + draft.level_in_class("Swashbuckler")).div_ceil(2)
                as i32
        } else {
            draft.level_in_class("Rogue").div_ceil(2) as i32
        },
    );
}

fn count_feat_selections(draft: &CharacterDraft, display_name: &str, key_name: &str) -> i32 {
    draft
        .abilities
        .iter()
        .filter(|(category, name)| {
            category.eq_ignore_ascii_case("FEAT")
                && (name
                    .split_once(" (")
                    .map_or(name.as_str(), |(base, _)| base)
                    .eq_ignore_ascii_case(display_name)
                    || name.eq_ignore_ascii_case(key_name))
        })
        .count() as i32
}

fn seed_class_level_variables(
    pack: &CompiledRulePack,
    draft: &CharacterDraft,
    state: &mut EffectState,
) {
    for entry in crate::engine::effective_class_levels(pack, draft) {
        let lvl = entry.level as i32;
        state.variables.insert(
            pcgen_core::formula_vocab::class_level_variable(&entry.class_id),
            lvl,
        );
        // Also expose plain snake_case and apostrophe-free class-level aliases
        // used by authored RAW TOML formulas (e.g. `ClassLevel_frost_mage`,
        // `ClassLevel_psychic_warrior`, `ClassLevel_natures_20warrior`).
        let snake: String = entry
            .class_id
            .trim()
            .chars()
            .filter(|c| *c != '\'')
            .map(|c| {
                if c.is_ascii_alphanumeric() {
                    c.to_ascii_lowercase()
                } else {
                    '_'
                }
            })
            .collect();
        if !snake.is_empty() {
            state
                .variables
                .entry(format!("ClassLevel_{snake}"))
                .or_insert(lvl);
        }
        if entry.class_id.contains('\'') {
            state
                .variables
                .entry(pcgen_core::formula_vocab::class_level_variable(
                    &entry.class_id.replace('\'', ""),
                ))
                .or_insert(lvl);
        }
    }
}
