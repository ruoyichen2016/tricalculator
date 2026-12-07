//! Parametric monster progression chassis algebra, size-advancement operator,
//! and deterministic expanders for True Dragons, tiered species, and Hydras.
//!
//! All expanders produce pure [`RaceDefinition`] records with deterministic
//! [`MonsterProgressionRef`] provenance and exact [`Effect`] lists without any
//! external syntax or runtime side effects.

use crate::creature_body::{
    apply_size_transform, is_pf1_rule_lens, CreatureBody, RaceBranchAxis, SizeTransform,
    TemplateCostModel,
};
use crate::domain::{RaceDefinition, RacePlayability};
use crate::rational::Rational;
use crate::rule_lens::RuleLens;
use crate::rules::{
    normalize_size, size_rank, DamageReduction, Effect, EffectAction, EffectPhase, Modifier,
    ModifierOperation, NaturalAttack, Predicate, Provenance,
};
use crate::{CoreError, CoreResult};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Canonical 12 True Dragon age categories (`age_index` `0..12`).
pub const DRAGON_AGE_CATEGORIES: [&str; 12] = [
    "Wyrmling",
    "Very Young",
    "Young",
    "Juvenile",
    "Young Adult",
    "Adult",
    "Mature Adult",
    "Old",
    "Very Old",
    "Ancient",
    "Wyrm",
    "Great Wyrm",
];

/// Algebraic facade grouping the canonical True Dragon progression helpers.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct TrueDragonChassis;

impl TrueDragonChassis {
    /// Canonical 12 True Dragon age category labels (`Wyrmling` .. `Great Wyrm`).
    pub const fn age_categories() -> &'static [&'static str; 12] {
        &DRAGON_AGE_CATEGORIES
    }

    /// Canonical D&D 3.5e True Dragon racial HD: `base_hd + 3 * age_index`.
    pub const fn hd(base_hd: u32, age_index: u32) -> u32 {
        dragon_hd(base_hd, age_index)
    }

    /// Canonical D&D 3.5e True Dragon natural armor bonus: `hd - 1`.
    pub const fn natural_armor(hd: u32) -> i32 {
        dragon_natural_armor(hd)
    }

    /// Canonical True Dragon natural attacks for a creature size category.
    pub fn natural_attacks_for_size(size: &str) -> Vec<NaturalAttack> {
        dragon_natural_attacks_for_size(size)
    }

    /// Project a [`TrueDragonSpeciesSpec`] at `age_index` (`0..12`) under `lens`.
    pub fn project_for_lens(
        species: &TrueDragonSpeciesSpec,
        age_index: u32,
        lens: &RuleLens,
    ) -> CoreResult<DragonLensProjection> {
        dragon_projection_for_lens(species, age_index, lens)
    }

    /// Expand a [`TrueDragonSpeciesSpec`] into its 12 canonical age-category rows.
    pub fn expand(spec: &TrueDragonSpeciesSpec) -> CoreResult<Vec<ExpandedMonsterRace>> {
        expand_true_dragon_species(spec)
    }
}

/// Parametric monster progression chassis category.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MonsterChassisKind {
    TrueDragon,
    ElementalTier,
    SizeTier,
    SummonTier,
    AgeTier,
    HydraHeads,
}

impl MonsterChassisKind {
    /// Canonical `snake_case` identifier.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::TrueDragon => "true_dragon",
            Self::ElementalTier => "elemental_tier",
            Self::SizeTier => "size_tier",
            Self::SummonTier => "summon_tier",
            Self::AgeTier => "age_tier",
            Self::HydraHeads => "hydra_heads",
        }
    }
}

/// Deterministic parametric provenance attached to expanded monster races.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct MonsterProgressionRef {
    pub chassis: MonsterChassisKind,
    pub species_id: String,
    pub tier_index: u32,
    pub tier_label: String,
}

/// Declarative Hit Die and size advancement request for [`apply_monster_advancement`].
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct MonsterAdvancement {
    pub target_racial_hd: u32,
    pub size_steps: i32,
}

/// Single-step size-advancement stat deltas (D&D 3.5e MM Table 4-2 / PF1e Bestiary Table 2-2).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct SizeAdvancementDelta {
    pub str_delta: i32,
    pub dex_delta: i32,
    pub con_delta: i32,
    pub natural_armor_delta: i32,
}

/// Return the canonical single-step advancement deltas for growing from `from_size_rank`
/// (`0 = Fine .. 7 = Gargantuan`) to `from_size_rank + 1`.
pub const fn size_advancement_step_deltas(from_size_rank: usize) -> SizeAdvancementDelta {
    match from_size_rank {
        // Fine -> Diminutive
        0 => SizeAdvancementDelta {
            str_delta: 0,
            dex_delta: -2,
            con_delta: 0,
            natural_armor_delta: 0,
        },
        // Diminutive -> Tiny
        1 => SizeAdvancementDelta {
            str_delta: 2,
            dex_delta: -2,
            con_delta: 0,
            natural_armor_delta: 0,
        },
        // Tiny -> Small
        2 => SizeAdvancementDelta {
            str_delta: 4,
            dex_delta: -2,
            con_delta: 0,
            natural_armor_delta: 0,
        },
        // Small -> Medium
        3 => SizeAdvancementDelta {
            str_delta: 4,
            dex_delta: -2,
            con_delta: 2,
            natural_armor_delta: 0,
        },
        // Medium -> Large
        4 => SizeAdvancementDelta {
            str_delta: 8,
            dex_delta: -2,
            con_delta: 4,
            natural_armor_delta: 2,
        },
        // Large -> Huge
        5 => SizeAdvancementDelta {
            str_delta: 8,
            dex_delta: -2,
            con_delta: 4,
            natural_armor_delta: 3,
        },
        // Huge -> Gargantuan
        6 => SizeAdvancementDelta {
            str_delta: 8,
            dex_delta: 0,
            con_delta: 4,
            natural_armor_delta: 4,
        },
        // Gargantuan -> Colossal
        7 => SizeAdvancementDelta {
            str_delta: 8,
            dex_delta: 0,
            con_delta: 4,
            natural_armor_delta: 5,
        },
        _ => SizeAdvancementDelta {
            str_delta: 0,
            dex_delta: 0,
            con_delta: 0,
            natural_armor_delta: 0,
        },
    }
}

/// Canonical d20 combat space string for a size rank (`0 = Fine .. 8 = Colossal`).
pub const fn default_space_for_size_rank(rank: usize) -> &'static str {
    match rank {
        0 => "1/2 ft.",
        1 => "1 ft.",
        2 => "2-1/2 ft.",
        3 | 4 => "5 ft.",
        5 => "10 ft.",
        6 => "15 ft.",
        7 => "20 ft.",
        _ => "30 ft.",
    }
}

/// Canonical d20 tall-creature reach in feet for a size rank (`0 = Fine .. 8 = Colossal`).
pub const fn default_reach_for_size_rank(rank: usize) -> i32 {
    match rank {
        0..=2 => 0,
        3 | 4 => 5,
        5 => 10,
        6 => 15,
        7 => 20,
        _ => 30,
    }
}

/// Step a natural attack damage die expression upward by `steps` size categories
/// using the canonical D&D 3.5e MM / PF1e Bestiary damage progression table.
pub fn step_natural_attack_damage(damage: &str, steps: i32) -> String {
    if steps <= 0 {
        return damage.to_string();
    }
    let trimmed = damage.trim();
    if trimmed.is_empty() {
        return damage.to_string();
    }
    let split_idx = trimmed
        .find(|c: char| !c.is_ascii_alphanumeric())
        .unwrap_or(trimmed.len());
    let (head, tail) = trimmed.split_at(split_idx);
    let mut current = head.to_ascii_lowercase();
    for _ in 0..steps {
        current = match step_single_damage_die(&current) {
            Some(next) => next.to_string(),
            None => break,
        };
    }
    format!("{current}{tail}")
}

fn step_single_damage_die(die: &str) -> Option<&'static str> {
    match die {
        "1" => Some("1d2"),
        "1d2" => Some("1d3"),
        "1d3" => Some("1d4"),
        "1d4" => Some("1d6"),
        "1d6" => Some("1d8"),
        "1d8" => Some("2d6"),
        "1d10" => Some("2d8"),
        "1d12" => Some("3d6"),
        "2d4" => Some("2d6"),
        "2d6" => Some("3d6"),
        "2d8" => Some("3d8"),
        "2d10" => Some("4d8"),
        "3d6" => Some("4d6"),
        "3d8" => Some("4d8"),
        "4d6" => Some("6d6"),
        "4d8" => Some("6d8"),
        "6d6" => Some("8d6"),
        "6d8" => Some("8d8"),
        "8d6" => Some("12d6"),
        "8d8" => Some("12d8"),
        "12d6" => Some("16d6"),
        "12d8" => Some("16d8"),
        _ => None,
    }
}

/// Apply racial Hit Die and size advancement to a resolved [`CreatureBody`] under `lens`.
///
/// Guarantees:
/// - Rejects shrinking `racial_hd` (`adv.target_racial_hd < body.racial_hd`).
/// - Rejects negative `size_steps`.
/// - Applies cumulative MM Table 4-2 / PF1e Bestiary Table 2-2 deltas per size step,
///   updating STR/DEX/CON deltas, `natural_armor_bonus`, `size`/`size_rank`,
///   `space_feet`/`reach_feet`, and `natural_attacks` damage dice.
/// - Strictly preserves [`CreatureBody::nonabilities`] (never mutates a `Nonability` score).
pub fn apply_monster_advancement(
    body: &CreatureBody,
    adv: &MonsterAdvancement,
    lens: &RuleLens,
) -> CoreResult<CreatureBody> {
    if adv.target_racial_hd < body.racial_hd {
        return Err(CoreError::rule_violation(format!(
            "cannot shrink racial HD for '{}' from {} to {}",
            body.race_name, body.racial_hd, adv.target_racial_hd
        )));
    }
    if adv.size_steps < 0 {
        return Err(CoreError::rule_violation(format!(
            "cannot shrink size for '{}' by {} steps during monster advancement",
            body.race_name, adv.size_steps
        )));
    }

    let mut next = body.clone();
    next.racial_hd = adv.target_racial_hd;

    if adv.size_steps > 0 {
        let start_rank = next.size_rank;
        let (next_size, end_rank) =
            apply_size_transform(&next.size, &SizeTransform::StepDelta(adv.size_steps));
        let actual_steps = end_rank.saturating_sub(start_rank);

        let mut total_str = 0i32;
        let mut total_dex = 0i32;
        let mut total_con = 0i32;
        let mut total_na = 0i32;
        for step_rank in start_rank..end_rank {
            let delta = size_advancement_step_deltas(step_rank);
            total_str = total_str.saturating_add(delta.str_delta);
            total_dex = total_dex.saturating_add(delta.dex_delta);
            total_con = total_con.saturating_add(delta.con_delta);
            total_na = total_na.saturating_add(delta.natural_armor_delta);
        }

        apply_advancement_ability_delta(&mut next, "STR", total_str);
        apply_advancement_ability_delta(&mut next, "DEX", total_dex);
        apply_advancement_ability_delta(&mut next, "CON", total_con);

        next.natural_armor_bonus = next.natural_armor_bonus.saturating_add(total_na);
        next.size = next_size;
        next.size_rank = end_rank;

        if actual_steps > 0 {
            next.space_feet = Some(default_space_for_size_rank(end_rank).to_string());
            next.reach_feet = Some(default_reach_for_size_rank(end_rank));
            let step_i32 = actual_steps as i32;
            for attack in &mut next.natural_attacks {
                attack.damage = step_natural_attack_damage(&attack.damage, step_i32);
            }
        }
    }

    project_advancement_lens(&mut next, lens);
    Ok(next)
}

fn apply_advancement_ability_delta(body: &mut CreatureBody, stat: &str, delta: i32) {
    if delta == 0 || body.nonabilities.contains(stat) {
        return;
    }
    let updated = body
        .ability_deltas
        .get(stat)
        .copied()
        .unwrap_or(0)
        .saturating_add(delta);
    if updated == 0 {
        body.ability_deltas.remove(stat);
    } else {
        body.ability_deltas.insert(stat.to_string(), updated);
    }
}

fn project_advancement_lens(body: &mut CreatureBody, lens: &RuleLens) {
    let pf1 = is_pf1_rule_lens(lens);
    let is_undead_no_con =
        body.nonabilities.contains("CON") && body.creature_type.eq_ignore_ascii_case("Undead");
    if is_undead_no_con {
        if pf1 {
            body.hp_ability_override = Some("CHA".to_string());
            body.fort_ability_override = Some("CHA".to_string());
            body.concentration_ability_override = Some("CHA".to_string());
        } else {
            body.hp_ability_override = None;
            body.fort_ability_override = None;
            body.concentration_ability_override = Some("CHA".to_string());
        }
    }
    if pf1 {
        body.cost_model = TemplateCostModel::CrAdjustment;
        body.level_adjustment = None;
    } else {
        body.cost_model = TemplateCostModel::LevelAdjustment;
    }
}

/// Canonical D&D 3.5e True Dragon racial HD for `age_index` in `0..12`:
/// `base_hd + 3 * age_index`.
pub const fn dragon_hd(base_hd: u32, age_index: u32) -> u32 {
    base_hd.saturating_add(3u32.saturating_mul(age_index))
}

/// Canonical D&D 3.5e True Dragon natural armor bonus: `hd - 1`.
pub const fn dragon_natural_armor(hd: u32) -> i32 {
    hd.saturating_sub(1) as i32
}

/// Canonical True Dragon natural attack suite driven strictly by size category
/// (D&D 3.5e MM p. 69 / PF1e Bestiary p. 90).
///
/// - Tiny: Bite + 2 Claws
/// - Small: Bite + 2 Claws
/// - Medium: + 2 Wings
/// - Large: + Tail Slap
/// - Huge: + Crush
/// - Gargantuan / Colossal: + Tail Sweep
pub fn dragon_natural_attacks_for_size(size: &str) -> Vec<NaturalAttack> {
    let rank = size_rank(size);
    let (bite, claw, wing, tail, crush, sweep) = match rank {
        0 => ("1", "1", None, None, None, None),
        1 => ("1d3", "1d2", None, None, None, None),
        2 => ("1d4", "1d3", None, None, None, None),
        3 => ("1d6", "1d4", None, None, None, None),
        4 => ("1d8", "1d6", Some("1d4"), None, None, None),
        5 => ("2d6", "1d8", Some("1d6"), Some("1d8"), None, None),
        6 => ("2d8", "2d6", Some("1d8"), Some("2d6"), Some("2d8"), None),
        7 => (
            "4d6",
            "2d8",
            Some("2d6"),
            Some("2d8"),
            Some("4d6"),
            Some("2d6"),
        ),
        _ => (
            "4d8",
            "4d6",
            Some("2d8"),
            Some("4d6"),
            Some("4d8"),
            Some("2d8"),
        ),
    };

    let mut attacks = vec![
        natural_attack("Bite", 1, bite, &["Bludgeoning", "Piercing", "Slashing"]),
        natural_attack("Claw", 2, claw, &["Piercing", "Slashing"]),
    ];
    if let Some(dmg) = wing {
        attacks.push(natural_attack("Wing", 2, dmg, &["Bludgeoning"]));
    }
    if let Some(dmg) = tail {
        attacks.push(natural_attack("Tail Slap", 1, dmg, &["Bludgeoning"]));
    }
    if let Some(dmg) = crush {
        attacks.push(natural_attack("Crush", 1, dmg, &["Bludgeoning"]));
    }
    if let Some(dmg) = sweep {
        attacks.push(natural_attack("Tail Sweep", 1, dmg, &["Bludgeoning"]));
    }
    attacks
}

fn natural_attack(name: &str, count: u32, damage: &str, damage_types: &[&str]) -> NaturalAttack {
    let mut types = vec!["Natural".to_string(), "Melee".to_string()];
    types.extend(damage_types.iter().map(|t| (*t).to_string()));
    NaturalAttack {
        name: name.to_string(),
        count,
        damage: damage.to_string(),
        types,
        special_property: None,
    }
}

/// Lens-projected True Dragon statistics for a specific age category under a [`RuleLens`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DragonLensProjection {
    pub species_id: String,
    pub age_index: u32,
    pub age_category: String,
    pub size: String,
    pub racial_hd: u32,
    pub racial_hit_die: u32,
    pub natural_armor: i32,
    pub natural_attacks: Vec<NaturalAttack>,
    pub has_frightful_presence: bool,
    pub has_crush: bool,
    pub has_tail_sweep: bool,
    pub cost_model: TemplateCostModel,
    pub level_adjustment: Option<i32>,
    pub contest_size_modifier: i32,
    pub is_pf1: bool,
}

/// Project a [`TrueDragonSpeciesSpec`] at `age_index` (`0..12`) through a [`RuleLens`],
/// capturing both D&D 3.5e (`+3 HD/age`, LA cost model, Grapple size modifier) and
/// Pathfinder 1e (`+2 HD/age`, CR cost model, CMB/CMD size modifier) rules cleanly.
pub fn dragon_projection_for_lens(
    species: &TrueDragonSpeciesSpec,
    age_index: u32,
    lens: &RuleLens,
) -> CoreResult<DragonLensProjection> {
    let idx = age_index as usize;
    let Some(&age_label) = DRAGON_AGE_CATEGORIES.get(idx) else {
        return Err(CoreError::invalid_input(format!(
            "dragon age_index {age_index} out of range (expected 0..12)"
        )));
    };
    let Some(tier) = species.tiers.get(idx) else {
        return Err(CoreError::invalid_input(format!(
            "true dragon '{}' is missing age tier {} ('{age_label}')",
            species.species_id, age_index
        )));
    };

    let pf1 = is_pf1_rule_lens(lens);
    let hd_35 = tier
        .racial_hd
        .unwrap_or_else(|| dragon_hd(species.base_hd, age_index));
    let racial_hd = if pf1 {
        species
            .base_hd
            .saturating_add(2u32.saturating_mul(age_index))
    } else {
        hd_35
    };
    let natural_armor = tier
        .natural_armor
        .unwrap_or_else(|| dragon_natural_armor(hd_35));
    let rank = size_rank(&tier.size);
    let contest_size_modifier = if pf1 {
        pf1_cmb_size_modifier(rank)
    } else {
        dnd35_grapple_size_modifier(rank)
    };
    let (cost_model, level_adjustment) = if pf1 {
        (TemplateCostModel::CrAdjustment, None)
    } else {
        (
            TemplateCostModel::LevelAdjustment,
            effective_level_adjustment(tier.playability, tier.level_adjustment),
        )
    };

    Ok(DragonLensProjection {
        species_id: species.species_id.clone(),
        age_index,
        age_category: age_label.to_string(),
        size: normalize_size(&tier.size),
        racial_hd,
        racial_hit_die: species.racial_hit_die,
        natural_armor,
        natural_attacks: dragon_natural_attacks_for_size(&tier.size),
        has_frightful_presence: age_index >= 4,
        has_crush: rank >= 6,
        has_tail_sweep: rank >= 7,
        cost_model,
        level_adjustment,
        contest_size_modifier,
        is_pf1: pf1,
    })
}

const fn dnd35_grapple_size_modifier(rank: usize) -> i32 {
    match rank {
        0 => -16,
        1 => -12,
        2 => -8,
        3 => -4,
        4 => 0,
        5 => 4,
        6 => 8,
        7 => 12,
        _ => 16,
    }
}

const fn pf1_cmb_size_modifier(rank: usize) -> i32 {
    match rank {
        0 => -8,
        1 => -4,
        2 => -2,
        3 => -1,
        4 => 0,
        5 => 1,
        6 => 2,
        7 => 4,
        _ => 8,
    }
}

/// Fully expanded monster progression row produced by any chassis expander.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExpandedMonsterRace {
    pub race: RaceDefinition,
    pub effects: Vec<Effect>,
    pub requirements: Vec<Predicate>,
    pub page: Option<u32>,
    pub summary: String,
    pub progression_ref: MonsterProgressionRef,
}

/// Age-range-gated species effect attached to a [`TrueDragonSpeciesSpec`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DragonAgeEffect {
    pub min_age_index: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_age_index: Option<u32>,
    pub effect: Effect,
}

/// Compact per-age override row inside a [`TrueDragonSpeciesSpec`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DragonAgeTierSpec {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    pub size: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub racial_hd: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub natural_armor: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub speed_feet: Option<i32>,
    #[serde(default = "default_non_playable")]
    pub playability: RacePlayability,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level_adjustment: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page: Option<u32>,
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub ability_adjustments: BTreeMap<String, i32>,
    #[serde(default)]
    pub damage_reduction: Vec<DamageReduction>,
    #[serde(default)]
    pub extra_effects: Vec<Effect>,
    #[serde(default)]
    pub requirements: Vec<Predicate>,
}

/// Parametric specification for a 12-age True Dragon species.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TrueDragonSpeciesSpec {
    pub species_id: String,
    pub species_name: String,
    pub id_prefix: String,
    #[serde(default = "default_dragon_family")]
    pub species_family: String,
    #[serde(default = "default_dragon_counts_as")]
    pub counts_as: Vec<String>,
    #[serde(default = "default_dragon_type")]
    pub creature_type: String,
    #[serde(default)]
    pub subtypes: Vec<String>,
    pub speed_feet: i32,
    #[serde(default = "default_dragon_vision")]
    pub vision: Vec<String>,
    pub base_hd: u32,
    #[serde(default = "default_dragon_hit_die")]
    pub racial_hit_die: u32,
    #[serde(default = "default_true")]
    pub emit_standard_dragon_traits: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub natural_armor_reason: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_book: Option<String>,
    #[serde(default)]
    pub base_effects: Vec<Effect>,
    #[serde(default)]
    pub age_effects: Vec<DragonAgeEffect>,
    pub tiers: Vec<DragonAgeTierSpec>,
}

/// Expand a [`TrueDragonSpeciesSpec`] into its 12 canonical age-category [`ExpandedMonsterRace`] rows.
pub fn expand_true_dragon_species(
    spec: &TrueDragonSpeciesSpec,
) -> CoreResult<Vec<ExpandedMonsterRace>> {
    if spec.species_id.trim().is_empty() {
        return Err(CoreError::invalid_input(
            "TrueDragonSpeciesSpec requires non-empty species_id",
        ));
    }
    if spec.tiers.len() != DRAGON_AGE_CATEGORIES.len() {
        return Err(CoreError::invalid_input(format!(
            "true dragon '{}' must declare all 12 canonical age categories, found {}",
            spec.species_id,
            spec.tiers.len()
        )));
    }
    if spec.base_hd == 0 {
        return Err(CoreError::invalid_input(format!(
            "true dragon '{}' requires positive base_hd",
            spec.species_id
        )));
    }

    let mut out = Vec::with_capacity(DRAGON_AGE_CATEGORIES.len());
    for (idx, (tier, &age_label)) in spec
        .tiers
        .iter()
        .zip(DRAGON_AGE_CATEGORIES.iter())
        .enumerate()
    {
        let age_index = idx as u32;
        let id = tier
            .id
            .clone()
            .unwrap_or_else(|| format_dragon_tier_id(&spec.id_prefix, age_label));
        let name = tier
            .name
            .clone()
            .unwrap_or_else(|| format!("{}, {age_label}", spec.species_name));
        let hd = tier
            .racial_hd
            .unwrap_or_else(|| dragon_hd(spec.base_hd, age_index));
        let natural_armor = tier
            .natural_armor
            .unwrap_or_else(|| dragon_natural_armor(hd));
        let effective_page = tier.page.or(spec.page);
        let citation = format_effect_citation(spec.source_book.as_deref(), effective_page);
        let na_reason = interpolate_reason(
            spec.natural_armor_reason
                .as_deref()
                .unwrap_or("Natural armor"),
            &name,
            None,
        );

        let mut effects = Vec::new();
        if natural_armor != 0 {
            effects.push(build_natural_armor_effect(
                natural_armor,
                &citation,
                &na_reason,
            ));
        }
        for eff in &spec.base_effects {
            effects.push(instantiate_effect(eff, &citation, &name, None));
        }
        for gated in &spec.age_effects {
            let max_ok = gated
                .max_age_index
                .is_none_or(|max_idx| age_index <= max_idx);
            if age_index >= gated.min_age_index && max_ok {
                effects.push(instantiate_effect(&gated.effect, &citation, &name, None));
            }
        }
        for eff in &tier.extra_effects {
            effects.push(instantiate_effect(eff, &citation, &name, None));
        }
        if spec.emit_standard_dragon_traits {
            append_standard_dragon_age_traits(&mut effects, age_index, &tier.size, &citation);
        }

        let prog_ref = MonsterProgressionRef {
            chassis: MonsterChassisKind::TrueDragon,
            species_id: spec.species_id.clone(),
            tier_index: age_index,
            tier_label: age_label.to_string(),
        };

        let mut race = RaceDefinition::new(&id, &name);
        race.size = tier.size.clone();
        race.speed_feet = tier.speed_feet.unwrap_or(spec.speed_feet);
        race.playability = tier.playability;
        race.level_adjustment = effective_level_adjustment(tier.playability, tier.level_adjustment);
        race.racial_hd = hd;
        race.racial_hit_die = (hd > 0).then_some(spec.racial_hit_die);
        race.ability_adjustments = tier.ability_adjustments.clone();
        race.species_family = Some(spec.species_family.clone());
        race.branch_axis = RaceBranchAxis::MonsterAgeTier;
        race.counts_as = if spec.counts_as.is_empty() {
            vec![spec.species_family.clone()]
        } else {
            spec.counts_as.clone()
        };
        race.traits.race_type = Some(spec.creature_type.clone());
        race.traits.subtypes = spec.subtypes.clone();
        race.traits.vision = spec.vision.clone();
        race.traits.damage_reduction = tier.damage_reduction.clone();
        race.progression_ref = Some(prog_ref.clone());

        out.push(ExpandedMonsterRace {
            race,
            effects,
            requirements: tier.requirements.clone(),
            page: effective_page,
            summary: tier.summary.clone(),
            progression_ref: prog_ref,
        });
    }
    Ok(out)
}

fn format_dragon_tier_id(id_prefix: &str, age_label: &str) -> String {
    if id_prefix.contains('(') && !id_prefix.ends_with(')') {
        format!("{id_prefix}{age_label})")
    } else {
        format!("{id_prefix}{age_label}")
    }
}

fn append_standard_dragon_age_traits(
    effects: &mut Vec<Effect>,
    age_index: u32,
    size: &str,
    citation: &str,
) {
    if age_index >= 4 {
        effects.push(grant_special_ability_effect(
            "Frightful Presence",
            citation,
            "Dragon age trait",
        ));
    }
    let rank = size_rank(size);
    if rank >= 6 {
        effects.push(grant_special_ability_effect(
            "Crush",
            citation,
            "Dragon size trait",
        ));
    }
    if rank >= 7 {
        effects.push(grant_special_ability_effect(
            "Tail Sweep",
            citation,
            "Dragon size trait",
        ));
    }
}

/// Tier-index-gated effect shared across a contiguous range of tiers in a [`TieredSpeciesSpec`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TierScopedEffect {
    #[serde(default)]
    pub min_tier: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_tier: Option<u32>,
    pub effect: Effect,
}

/// Compact per-tier delta entry inside a [`TieredSpeciesSpec`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MonsterTierEntry {
    pub id: String,
    pub name: String,
    pub tier_label: String,
    pub size: String,
    pub racial_hd: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub racial_hit_die: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub speed_feet: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vision: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subtypes: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub natural_armor: Option<i32>,
    #[serde(default = "default_non_playable")]
    pub playability: RacePlayability,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level_adjustment: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page: Option<u32>,
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub ability_adjustments: BTreeMap<String, i32>,
    #[serde(default)]
    pub damage_reduction: Vec<DamageReduction>,
    #[serde(default)]
    pub extra_effects: Vec<Effect>,
    #[serde(default)]
    pub requirements: Vec<Predicate>,
}

/// Parametric specification for tiered monster species (`ElementalTier`, `SizeTier`,
/// `SummonTier`, `AgeTier`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TieredSpeciesSpec {
    pub species_id: String,
    pub species_family: String,
    pub chassis: MonsterChassisKind,
    pub creature_type: String,
    #[serde(default)]
    pub subtypes: Vec<String>,
    #[serde(default)]
    pub counts_as: Vec<String>,
    pub speed_feet: i32,
    pub racial_hit_die: u32,
    #[serde(default)]
    pub vision: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub natural_armor_reason: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_book: Option<String>,
    #[serde(default)]
    pub base_effects: Vec<Effect>,
    #[serde(default)]
    pub scoped_effects: Vec<TierScopedEffect>,
    #[serde(default)]
    pub post_effects: Vec<Effect>,
    pub tiers: Vec<MonsterTierEntry>,
}

/// Expand a [`TieredSpeciesSpec`] into deterministic [`ExpandedMonsterRace`] rows.
pub fn expand_tiered_species(spec: &TieredSpeciesSpec) -> CoreResult<Vec<ExpandedMonsterRace>> {
    if spec.species_id.trim().is_empty() {
        return Err(CoreError::invalid_input(
            "TieredSpeciesSpec requires non-empty species_id",
        ));
    }
    if spec.species_family.trim().is_empty() {
        return Err(CoreError::invalid_input(format!(
            "tiered species '{}' requires non-empty species_family",
            spec.species_id
        )));
    }
    if spec.tiers.is_empty() {
        return Err(CoreError::invalid_input(format!(
            "tiered species '{}' must declare at least one tier",
            spec.species_id
        )));
    }

    let mut out = Vec::with_capacity(spec.tiers.len());
    for (idx, tier) in spec.tiers.iter().enumerate() {
        let tier_index = idx as u32;
        let effective_page = tier.page.or(spec.page);
        let citation = format_effect_citation(spec.source_book.as_deref(), effective_page);
        let na_reason = interpolate_reason(
            spec.natural_armor_reason
                .as_deref()
                .unwrap_or("Natural armor"),
            &tier.name,
            None,
        );

        let mut effects = Vec::new();
        if let Some(na) = tier.natural_armor {
            if na != 0 {
                effects.push(build_natural_armor_effect(na, &citation, &na_reason));
            }
        }
        for eff in &spec.base_effects {
            effects.push(instantiate_effect(eff, &citation, &tier.name, None));
        }
        for gated in &spec.scoped_effects {
            let max_ok = gated.max_tier.is_none_or(|max_t| tier_index <= max_t);
            if tier_index >= gated.min_tier && max_ok {
                effects.push(instantiate_effect(
                    &gated.effect,
                    &citation,
                    &tier.name,
                    None,
                ));
            }
        }
        for eff in &tier.extra_effects {
            effects.push(instantiate_effect(eff, &citation, &tier.name, None));
        }
        for eff in &spec.post_effects {
            effects.push(instantiate_effect(eff, &citation, &tier.name, None));
        }

        let prog_ref = MonsterProgressionRef {
            chassis: spec.chassis,
            species_id: spec.species_id.clone(),
            tier_index,
            tier_label: tier.tier_label.clone(),
        };

        let mut race = RaceDefinition::new(&tier.id, &tier.name);
        race.size = tier.size.clone();
        race.speed_feet = tier.speed_feet.unwrap_or(spec.speed_feet);
        race.playability = tier.playability;
        race.level_adjustment = effective_level_adjustment(tier.playability, tier.level_adjustment);
        race.racial_hd = tier.racial_hd;
        race.racial_hit_die =
            (tier.racial_hd > 0).then_some(tier.racial_hit_die.unwrap_or(spec.racial_hit_die));
        race.ability_adjustments = tier.ability_adjustments.clone();
        race.species_family = Some(spec.species_family.clone());
        race.branch_axis = RaceBranchAxis::MonsterAgeTier;
        race.counts_as = if spec.counts_as.is_empty() {
            vec![spec.species_family.clone()]
        } else {
            spec.counts_as.clone()
        };
        race.traits.race_type = Some(spec.creature_type.clone());
        race.traits.subtypes = tier
            .subtypes
            .clone()
            .unwrap_or_else(|| spec.subtypes.clone());
        race.traits.vision = tier.vision.clone().unwrap_or_else(|| spec.vision.clone());
        race.traits.damage_reduction = tier.damage_reduction.clone();
        race.progression_ref = Some(prog_ref.clone());

        out.push(ExpandedMonsterRace {
            race,
            effects,
            requirements: tier.requirements.clone(),
            page: effective_page,
            summary: tier.summary.clone(),
            progression_ref: prog_ref,
        });
    }
    Ok(out)
}

/// Parametric Hydra chassis specification (`heads = min_heads..=max_heads`, canonical `5..=12`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ParametricHydraSpec {
    pub species_id: String,
    #[serde(default = "default_hydra_family")]
    pub species_family: String,
    #[serde(default = "default_hydra_counts_as")]
    pub counts_as: Vec<String>,
    #[serde(default = "default_hydra_type")]
    pub creature_type: String,
    #[serde(default)]
    pub subtypes: Vec<String>,
    #[serde(default = "default_hydra_size")]
    pub size: String,
    #[serde(default = "default_hydra_speed")]
    pub speed_feet: i32,
    #[serde(default = "default_hydra_hit_die")]
    pub racial_hit_die: u32,
    #[serde(default = "default_hydra_vision")]
    pub vision: Vec<String>,
    #[serde(default = "default_hydra_min_heads")]
    pub min_heads: u32,
    #[serde(default = "default_hydra_max_heads")]
    pub max_heads: u32,
    #[serde(default = "default_hydra_base_str")]
    pub base_str_delta: i32,
    #[serde(default = "default_hydra_na_offset")]
    pub natural_armor_offset: i32,
    #[serde(default = "default_hydra_fh_base")]
    pub fast_healing_base: u32,
    #[serde(default = "default_non_playable")]
    pub playability: RacePlayability,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level_adjustment: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub natural_armor_reason: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fast_healing_reason: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_book: Option<String>,
    #[serde(default = "default_hydra_ability_adjustments")]
    pub base_ability_adjustments: BTreeMap<String, i32>,
    #[serde(default)]
    pub page_by_heads: BTreeMap<u32, u32>,
    #[serde(default)]
    pub summary_overrides: BTreeMap<u32, String>,
    #[serde(default)]
    pub base_effects: Vec<Effect>,
    #[serde(default)]
    pub post_effects: Vec<Effect>,
}

/// Tagged union of closed-form parametric monster species specifications.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ParametricSpeciesSpec {
    Hydra(ParametricHydraSpec),
}

/// Expand any [`ParametricSpeciesSpec`] into deterministic [`ExpandedMonsterRace`] rows.
pub fn expand_parametric_species(
    spec: &ParametricSpeciesSpec,
) -> CoreResult<Vec<ExpandedMonsterRace>> {
    match spec {
        ParametricSpeciesSpec::Hydra(hydra) => expand_parametric_hydra(hydra),
    }
}

/// Expand a [`ParametricHydraSpec`] across `min_heads..=max_heads` into deterministic
/// [`ExpandedMonsterRace`] rows (`HD = heads`, `NA = heads + natural_armor_offset`,
/// `Fast Healing (fast_healing_base + heads)`, STR progression, and exact citations).
pub fn expand_parametric_hydra(spec: &ParametricHydraSpec) -> CoreResult<Vec<ExpandedMonsterRace>> {
    if spec.species_id.trim().is_empty() {
        return Err(CoreError::invalid_input(
            "ParametricHydraSpec requires non-empty species_id",
        ));
    }
    if spec.min_heads == 0 || spec.min_heads > spec.max_heads {
        return Err(CoreError::invalid_input(format!(
            "hydra '{}' has invalid head range {}..={}",
            spec.species_id, spec.min_heads, spec.max_heads
        )));
    }

    let mut out = Vec::with_capacity((spec.max_heads - spec.min_heads + 1) as usize);
    for heads in spec.min_heads..=spec.max_heads {
        let word = hydra_head_word(heads);
        let id = format!("Hydra ({heads}-Headed)");
        let name = format!("{word}-Headed Hydra");
        let effective_page = spec.page_by_heads.get(&heads).copied().or(spec.page);
        let citation = format_effect_citation(spec.source_book.as_deref(), effective_page);
        let natural_armor = (heads as i32).saturating_add(spec.natural_armor_offset);
        let fast_healing = spec.fast_healing_base.saturating_add(heads);
        let str_delta = spec
            .base_str_delta
            .saturating_add(2 * ((heads.saturating_sub(spec.min_heads) / 2) as i32));

        let mut abilities = spec.base_ability_adjustments.clone();
        abilities.insert("STR".to_string(), str_delta);

        let na_reason = interpolate_reason(
            spec.natural_armor_reason
                .as_deref()
                .unwrap_or("{word}-headed hydra natural armor"),
            &name,
            Some(&word),
        );
        let fh_reason = interpolate_reason(
            spec.fast_healing_reason
                .as_deref()
                .unwrap_or("Hydra special quality"),
            &name,
            Some(&word),
        );

        let mut effects = Vec::new();
        if natural_armor != 0 {
            effects.push(build_natural_armor_effect(
                natural_armor,
                &citation,
                &na_reason,
            ));
        }
        for eff in &spec.base_effects {
            effects.push(instantiate_effect(eff, &citation, &name, Some(&word)));
        }
        effects.push(grant_special_ability_effect(
            &format!("Fast Healing ({fast_healing})"),
            &citation,
            &fh_reason,
        ));
        for eff in &spec.post_effects {
            effects.push(instantiate_effect(eff, &citation, &name, Some(&word)));
        }

        let summary = spec
            .summary_overrides
            .get(&heads)
            .cloned()
            .unwrap_or_else(|| {
                default_hydra_summary(heads, natural_armor, str_delta, fast_healing)
            });

        let prog_ref = MonsterProgressionRef {
            chassis: MonsterChassisKind::HydraHeads,
            species_id: spec.species_id.clone(),
            tier_index: heads,
            tier_label: format!("{heads}-Headed"),
        };

        let mut race = RaceDefinition::new(&id, &name);
        race.size = spec.size.clone();
        race.speed_feet = spec.speed_feet;
        race.playability = spec.playability;
        race.level_adjustment = effective_level_adjustment(spec.playability, spec.level_adjustment);
        race.racial_hd = heads;
        race.racial_hit_die = Some(spec.racial_hit_die);
        race.ability_adjustments = abilities;
        race.species_family = Some(spec.species_family.clone());
        race.branch_axis = RaceBranchAxis::MonsterAgeTier;
        race.counts_as = if spec.counts_as.is_empty() {
            vec![spec.species_family.clone()]
        } else {
            spec.counts_as.clone()
        };
        race.traits.race_type = Some(spec.creature_type.clone());
        race.traits.subtypes = spec.subtypes.clone();
        race.traits.vision = spec.vision.clone();
        race.progression_ref = Some(prog_ref.clone());

        out.push(ExpandedMonsterRace {
            race,
            effects,
            requirements: Vec::new(),
            page: effective_page,
            summary,
            progression_ref: prog_ref,
        });
    }
    Ok(out)
}

/// Canonical English numeral word for Hydra head counts (`1..=12`, falling back to decimal digits).
pub fn hydra_head_word(heads: u32) -> String {
    match heads {
        1 => "One".to_string(),
        2 => "Two".to_string(),
        3 => "Three".to_string(),
        4 => "Four".to_string(),
        5 => "Five".to_string(),
        6 => "Six".to_string(),
        7 => "Seven".to_string(),
        8 => "Eight".to_string(),
        9 => "Nine".to_string(),
        10 => "Ten".to_string(),
        11 => "Eleven".to_string(),
        12 => "Twelve".to_string(),
        other => other.to_string(),
    }
}

fn default_hydra_summary(
    heads: u32,
    natural_armor: i32,
    str_delta: i32,
    fast_healing: u32,
) -> String {
    let cr = heads.saturating_sub(1);
    let variant_cr = heads.saturating_add(1);
    let bite_mod = str_delta / 2;
    let breath_dc = 15 + heads / 2;
    format!(
        "Huge Magical Beast; {heads}d10 HD; CR {cr}; Space/Reach 15 ft./10 ft.; \
         Speed 20 ft., swim 20 ft. (+8 racial Swim, can take 10); +{natural_armor} natural armor; \
         {heads} bites (1d10+{bite_mod}); Fast Healing {fast_healing}, Combat Reflexes (B), \
         +2 racial Listen/Spot, Darkvision 60 ft., Low-Light Vision, Scent. \
         Variants (p.156-157, CR {variant_cr}): Pyrohydra (Fire subtype, {heads}x 3d6 fire breath Ref DC {breath_dc}) \
         and Cryohydra (Cold subtype, {heads}x 3d6 cold breath Ref DC {breath_dc}); Always N."
    )
}

fn effective_level_adjustment(playability: RacePlayability, la: Option<i32>) -> Option<i32> {
    match playability {
        RacePlayability::Playable => Some(la.unwrap_or(0)),
        RacePlayability::CohortOnly => la,
        RacePlayability::NonPlayable => None,
    }
}

fn format_effect_citation(source_book: Option<&str>, page: Option<u32>) -> String {
    match (source_book.map(str::trim).filter(|s| !s.is_empty()), page) {
        (Some(book), Some(p)) if !book.contains("p.") => format!("{book}, p.{p}"),
        (Some(book), _) => book.to_string(),
        (None, Some(p)) => format!("p.{p}"),
        (None, None) => "Monster Progression".to_string(),
    }
}

fn interpolate_reason(template: &str, tier_name: &str, head_word: Option<&str>) -> String {
    let mut out = template.replace("{name}", tier_name);
    if let Some(word) = head_word {
        out = out
            .replace("{word}", word)
            .replace("{word_lower}", &word.to_ascii_lowercase());
    }
    out
}

fn interpolate_provenance(
    prov: &mut Provenance,
    citation: &str,
    tier_name: &str,
    head_word: Option<&str>,
) {
    if prov.source.trim().is_empty() || prov.source == "{source}" {
        prov.source = citation.to_string();
    } else if prov.source.contains("{source}") {
        prov.source = prov.source.replace("{source}", citation);
    }
    prov.reason = interpolate_reason(&prov.reason, tier_name, head_word);
}

fn instantiate_effect(
    effect: &Effect,
    citation: &str,
    tier_name: &str,
    head_word: Option<&str>,
) -> Effect {
    let mut out = effect.clone();
    interpolate_provenance(&mut out.source, citation, tier_name, head_word);
    match &mut out.action {
        EffectAction::Modify { modifier } => {
            interpolate_provenance(&mut modifier.source, citation, tier_name, head_word);
        }
        EffectAction::ModifyFormula { source, .. }
        | EffectAction::ModifyVariable { source, .. } => {
            interpolate_provenance(source, citation, tier_name, head_word);
        }
        _ => {}
    }
    out
}

fn build_natural_armor_effect(value: i32, citation: &str, reason: &str) -> Effect {
    let prov = Provenance::new(citation, reason);
    Effect {
        phase: EffectPhase::Race,
        condition: None,
        action: EffectAction::Modify {
            modifier: Modifier {
                target: "COMBAT.AC".to_string(),
                operation: ModifierOperation::Add,
                value: Rational::from_integer(i64::from(value)),
                bonus_type: Some("NaturalArmor".to_string()),
                stack_key: None,
                condition: None,
                source: prov.clone(),
            },
        },
        source: prov,
    }
}

fn grant_special_ability_effect(name: &str, citation: &str, reason: &str) -> Effect {
    Effect {
        phase: EffectPhase::Race,
        condition: None,
        action: EffectAction::GrantSpecialAbility {
            name: name.to_string(),
        },
        source: Provenance::new(citation, reason),
    }
}

fn default_non_playable() -> RacePlayability {
    RacePlayability::NonPlayable
}

fn default_true() -> bool {
    true
}

fn default_dragon_family() -> String {
    "Dragon".to_string()
}

fn default_dragon_counts_as() -> Vec<String> {
    vec!["Dragon".to_string()]
}

fn default_dragon_type() -> String {
    "Dragon".to_string()
}

fn default_dragon_vision() -> Vec<String> {
    vec![
        "Blindsense (60 ft.)".to_string(),
        "Darkvision (120 ft.)".to_string(),
        "Low-Light".to_string(),
    ]
}

fn default_dragon_hit_die() -> u32 {
    12
}

fn default_hydra_family() -> String {
    "Hydra".to_string()
}

fn default_hydra_counts_as() -> Vec<String> {
    vec!["Hydra".to_string()]
}

fn default_hydra_type() -> String {
    "Magical Beast".to_string()
}

fn default_hydra_size() -> String {
    "H".to_string()
}

fn default_hydra_speed() -> i32 {
    20
}

fn default_hydra_hit_die() -> u32 {
    10
}

fn default_hydra_vision() -> Vec<String> {
    vec![
        "Darkvision (60 ft.)".to_string(),
        "Low-Light".to_string(),
        "Scent".to_string(),
    ]
}

fn default_hydra_min_heads() -> u32 {
    5
}

fn default_hydra_max_heads() -> u32 {
    12
}

fn default_hydra_base_str() -> i32 {
    6
}

fn default_hydra_na_offset() -> i32 {
    1
}

fn default_hydra_fh_base() -> u32 {
    10
}

fn default_hydra_ability_adjustments() -> BTreeMap<String, i32> {
    BTreeMap::from([
        ("DEX".to_string(), 2),
        ("CON".to_string(), 10),
        ("INT".to_string(), -8),
        ("CHA".to_string(), -2),
    ])
}
