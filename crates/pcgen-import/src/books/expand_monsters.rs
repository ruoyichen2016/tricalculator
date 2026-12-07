//! Compile-time expansion of parametric monster chassis specs (`[[true_dragons]]`,
//! `[[tiered_species]]`, `[[parametric_species]]`) into canonical [`ExpandedMonsterRace`] rows.

use super::entity_schema::{
    TomlDamageReduction, TomlDragonAgeEffect, TomlDragonAgeTierSpec, TomlMonsterTierEntry,
    TomlParametricHydra, TomlParametricSpecies, TomlTierScopedEffect, TomlTieredSpecies,
    TomlTrueDragonSpecies,
};
use super::manifest_schema::BookManifestFile;
use super::validate::resolve_playability;
use crate::error::ImportError;
use pcgen_core::monster_progression::{
    expand_parametric_species, expand_tiered_species, expand_true_dragon_species, DragonAgeEffect,
    DragonAgeTierSpec, ExpandedMonsterRace, MonsterChassisKind, MonsterTierEntry,
    ParametricHydraSpec, ParametricSpeciesSpec, TierScopedEffect, TieredSpeciesSpec,
    TrueDragonSpeciesSpec,
};
use pcgen_core::RacePlayability;
use std::collections::BTreeMap;

/// One expanded parametric monster row paired with its raw TOML DR/playability inputs
/// so book validation, lifting, and lowering apply the exact same checks as `[[races]]`.
#[derive(Debug, Clone)]
pub(super) struct ExpandedBookRace {
    pub(super) expanded: ExpandedMonsterRace,
    pub(super) raw_damage_reduction: Vec<TomlDamageReduction>,
    pub(super) resolved_playability: RacePlayability,
    pub(super) raw_playable: Option<bool>,
    pub(super) raw_level_adjustment: Option<i32>,
}

/// Fast count of total expanded parametric monster entries declared in `book`.
pub(super) fn count_expanded_parametric_races(book: &BookManifestFile) -> usize {
    let dragons: usize = book.true_dragons.iter().map(|d| d.tiers.len()).sum();
    let tiered: usize = book.tiered_species.iter().map(|t| t.tiers.len()).sum();
    let parametric: usize = book
        .parametric_species
        .iter()
        .map(|spec| match spec {
            TomlParametricSpecies::Hydra(h) if h.max_heads >= h.min_heads && h.min_heads > 0 => {
                (h.max_heads - h.min_heads + 1) as usize
            }
            TomlParametricSpecies::Hydra(_) => 0,
        })
        .sum();
    dragons + tiered + parametric
}

/// Deterministically expand all `[[true_dragons]]`, `[[tiered_species]]`, and
/// `[[parametric_species]]` entries in `book`.
pub(super) fn expand_book_parametric_races(
    book: &BookManifestFile,
) -> Result<Vec<ExpandedBookRace>, ImportError> {
    let mut out = Vec::with_capacity(count_expanded_parametric_races(book));
    for dragon in &book.true_dragons {
        expand_toml_true_dragon(book, dragon, &mut out)?;
    }
    for tiered in &book.tiered_species {
        expand_toml_tiered_species(book, tiered, &mut out)?;
    }
    for parametric in &book.parametric_species {
        expand_toml_parametric_species(book, parametric, &mut out)?;
    }
    Ok(out)
}

fn resolve_monster_playability(
    kind: &str,
    id: &str,
    playability: Option<RacePlayability>,
    playable: Option<bool>,
) -> Result<RacePlayability, ImportError> {
    if playability.is_none() && playable.is_none() {
        return Ok(RacePlayability::NonPlayable);
    }
    resolve_playability(kind, id, playability, playable)
}

fn slugify_species_id(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    let mut prev_underscore = false;
    for ch in name.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            prev_underscore = false;
        } else if !prev_underscore && !out.is_empty() {
            out.push('_');
            prev_underscore = true;
        }
    }
    out.trim_end_matches('_').to_string()
}

fn expand_toml_true_dragon(
    book: &BookManifestFile,
    dragon: &TomlTrueDragonSpecies,
    out: &mut Vec<ExpandedBookRace>,
) -> Result<(), ImportError> {
    let species_id = dragon
        .species_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| slugify_species_id(&dragon.species_name));

    let mut tiers = Vec::with_capacity(dragon.tiers.len());
    let mut tier_meta = Vec::with_capacity(dragon.tiers.len());
    for (idx, tier) in dragon.tiers.iter().enumerate() {
        let label = format!("{species_id}[{idx}]");
        let playability =
            resolve_monster_playability("true_dragon", &label, tier.playability, tier.playable)?;
        tiers.push(convert_dragon_tier(tier, playability));
        tier_meta.push((
            tier.damage_reduction.clone(),
            playability,
            tier.playable,
            tier.level_adjustment,
        ));
    }

    let spec = TrueDragonSpeciesSpec {
        species_id,
        species_name: dragon.species_name.clone(),
        id_prefix: dragon.id_prefix.clone(),
        species_family: dragon.species_family.clone(),
        counts_as: dragon.counts_as.clone(),
        creature_type: dragon.creature_type.clone(),
        subtypes: dragon.subtypes.clone(),
        speed_feet: dragon.speed_feet,
        vision: dragon.vision.clone(),
        base_hd: dragon.base_hd,
        racial_hit_die: dragon.racial_hit_die,
        emit_standard_dragon_traits: dragon.emit_standard_dragon_traits,
        natural_armor_reason: dragon.natural_armor_reason.clone(),
        page: dragon.page,
        source_book: dragon
            .source_book
            .clone()
            .or_else(|| Some(book.title.clone())),
        base_effects: dragon.base_effects.clone(),
        age_effects: dragon
            .age_effects
            .iter()
            .map(convert_dragon_age_effect)
            .collect(),
        tiers,
    };

    let expanded = expand_true_dragon_species(&spec)
        .map_err(|err| ImportError::validation(format!("book '{}': {err}", book.id)))?;
    for (row, (raw_damage_reduction, resolved_playability, raw_playable, raw_level_adjustment)) in
        expanded.into_iter().zip(tier_meta)
    {
        out.push(ExpandedBookRace {
            expanded: row,
            raw_damage_reduction,
            resolved_playability,
            raw_playable,
            raw_level_adjustment,
        });
    }
    Ok(())
}

fn convert_dragon_age_effect(src: &TomlDragonAgeEffect) -> DragonAgeEffect {
    DragonAgeEffect {
        min_age_index: src.min_age_index,
        max_age_index: src.max_age_index,
        effect: src.effect.clone(),
    }
}

fn convert_dragon_tier(
    src: &TomlDragonAgeTierSpec,
    playability: RacePlayability,
) -> DragonAgeTierSpec {
    DragonAgeTierSpec {
        id: src.id.clone(),
        name: src.name.clone(),
        size: src.size.clone(),
        racial_hd: src.racial_hd,
        natural_armor: src.natural_armor,
        speed_feet: src.speed_feet,
        playability,
        level_adjustment: src.level_adjustment,
        page: src.page,
        summary: src.summary.clone(),
        ability_adjustments: src.ability_adjustments.clone(),
        damage_reduction: src
            .damage_reduction
            .iter()
            .map(TomlDamageReduction::to_damage_reduction)
            .collect(),
        extra_effects: src.extra_effects.clone(),
        requirements: src.requirements.clone(),
    }
}

fn expand_toml_tiered_species(
    book: &BookManifestFile,
    tiered: &TomlTieredSpecies,
    out: &mut Vec<ExpandedBookRace>,
) -> Result<(), ImportError> {
    if matches!(
        tiered.chassis,
        MonsterChassisKind::TrueDragon | MonsterChassisKind::HydraHeads
    ) {
        return Err(ImportError::validation(format!(
            "book '{}' tiered_species '{}': chassis {:?} must be authored under [[true_dragons]] or [[parametric_species]]",
            book.id, tiered.species_id, tiered.chassis
        )));
    }

    let mut tiers = Vec::with_capacity(tiered.tiers.len());
    let mut tier_meta = Vec::with_capacity(tiered.tiers.len());
    for tier in &tiered.tiers {
        let playability = resolve_monster_playability(
            "tiered_species",
            &tier.id,
            tier.playability,
            tier.playable,
        )?;
        tiers.push(convert_tiered_entry(tier, playability));
        tier_meta.push((
            tier.damage_reduction.clone(),
            playability,
            tier.playable,
            tier.level_adjustment,
        ));
    }

    let spec = TieredSpeciesSpec {
        species_id: tiered.species_id.clone(),
        species_family: tiered.species_family.clone(),
        chassis: tiered.chassis,
        creature_type: tiered.creature_type.clone(),
        subtypes: tiered.subtypes.clone(),
        counts_as: tiered.counts_as.clone(),
        speed_feet: tiered.speed_feet,
        racial_hit_die: tiered.racial_hit_die,
        vision: tiered.vision.clone(),
        natural_armor_reason: tiered.natural_armor_reason.clone(),
        page: tiered.page,
        source_book: tiered
            .source_book
            .clone()
            .or_else(|| Some(book.title.clone())),
        base_effects: tiered.base_effects.clone(),
        scoped_effects: tiered
            .scoped_effects
            .iter()
            .map(convert_scoped_effect)
            .collect(),
        post_effects: tiered.post_effects.clone(),
        tiers,
    };

    let expanded = expand_tiered_species(&spec)
        .map_err(|err| ImportError::validation(format!("book '{}': {err}", book.id)))?;
    for (row, (raw_damage_reduction, resolved_playability, raw_playable, raw_level_adjustment)) in
        expanded.into_iter().zip(tier_meta)
    {
        out.push(ExpandedBookRace {
            expanded: row,
            raw_damage_reduction,
            resolved_playability,
            raw_playable,
            raw_level_adjustment,
        });
    }
    Ok(())
}

fn convert_scoped_effect(src: &TomlTierScopedEffect) -> TierScopedEffect {
    TierScopedEffect {
        min_tier: src.min_tier,
        max_tier: src.max_tier,
        effect: src.effect.clone(),
    }
}

fn convert_tiered_entry(
    src: &TomlMonsterTierEntry,
    playability: RacePlayability,
) -> MonsterTierEntry {
    MonsterTierEntry {
        id: src.id.clone(),
        name: src.name.clone(),
        tier_label: src.tier_label.clone(),
        size: src.size.clone(),
        racial_hd: src.racial_hd,
        racial_hit_die: src.racial_hit_die,
        speed_feet: src.speed_feet,
        vision: src.vision.clone(),
        subtypes: src.subtypes.clone(),
        natural_armor: src.natural_armor,
        playability,
        level_adjustment: src.level_adjustment,
        page: src.page,
        summary: src.summary.clone(),
        ability_adjustments: src.ability_adjustments.clone(),
        damage_reduction: src
            .damage_reduction
            .iter()
            .map(TomlDamageReduction::to_damage_reduction)
            .collect(),
        extra_effects: src.extra_effects.clone(),
        requirements: src.requirements.clone(),
    }
}

fn expand_toml_parametric_species(
    book: &BookManifestFile,
    parametric: &TomlParametricSpecies,
    out: &mut Vec<ExpandedBookRace>,
) -> Result<(), ImportError> {
    match parametric {
        TomlParametricSpecies::Hydra(hydra) => expand_toml_hydra(book, hydra, out),
    }
}

fn parse_u32_map<V: Clone>(
    book_id: &str,
    species_id: &str,
    field: &str,
    raw: &BTreeMap<String, V>,
) -> Result<BTreeMap<u32, V>, ImportError> {
    let mut parsed = BTreeMap::new();
    for (key, value) in raw {
        let heads = key.trim().parse::<u32>().map_err(|_| {
            ImportError::validation(format!(
                "book '{book_id}' parametric_species '{species_id}': invalid integer key '{key}' in {field}"
            ))
        })?;
        parsed.insert(heads, value.clone());
    }
    Ok(parsed)
}

fn expand_toml_hydra(
    book: &BookManifestFile,
    hydra: &TomlParametricHydra,
    out: &mut Vec<ExpandedBookRace>,
) -> Result<(), ImportError> {
    let playability = resolve_monster_playability(
        "parametric_species",
        &hydra.species_id,
        hydra.playability,
        hydra.playable,
    )?;
    let page_by_heads = parse_u32_map(
        &book.id,
        &hydra.species_id,
        "page_by_heads",
        &hydra.page_by_heads,
    )?;
    let summary_overrides = parse_u32_map(
        &book.id,
        &hydra.species_id,
        "summary_overrides",
        &hydra.summary_overrides,
    )?;

    let spec = ParametricSpeciesSpec::Hydra(ParametricHydraSpec {
        species_id: hydra.species_id.clone(),
        species_family: hydra.species_family.clone(),
        counts_as: hydra.counts_as.clone(),
        creature_type: hydra.creature_type.clone(),
        subtypes: hydra.subtypes.clone(),
        size: hydra.size.clone(),
        speed_feet: hydra.speed_feet,
        racial_hit_die: hydra.racial_hit_die,
        vision: hydra.vision.clone(),
        min_heads: hydra.min_heads,
        max_heads: hydra.max_heads,
        base_str_delta: hydra.base_str_delta,
        natural_armor_offset: hydra.natural_armor_offset,
        fast_healing_base: hydra.fast_healing_base,
        playability,
        level_adjustment: hydra.level_adjustment,
        natural_armor_reason: hydra.natural_armor_reason.clone(),
        fast_healing_reason: hydra.fast_healing_reason.clone(),
        page: hydra.page,
        source_book: hydra
            .source_book
            .clone()
            .or_else(|| Some(book.title.clone())),
        base_ability_adjustments: hydra.base_ability_adjustments.clone(),
        page_by_heads,
        summary_overrides,
        base_effects: hydra.base_effects.clone(),
        post_effects: hydra.post_effects.clone(),
    });

    let expanded = expand_parametric_species(&spec)
        .map_err(|err| ImportError::validation(format!("book '{}': {err}", book.id)))?;
    for row in expanded {
        out.push(ExpandedBookRace {
            expanded: row,
            raw_damage_reduction: Vec::new(),
            resolved_playability: playability,
            raw_playable: hydra.playable,
            raw_level_adjustment: hydra.level_adjustment,
        });
    }
    Ok(())
}
