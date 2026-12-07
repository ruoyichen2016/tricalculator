//! Unified `CreatureBody` carrier, non-commutative `TemplateTransform` pipeline,
//! structured race-branch taxonomy, `counts_as` ancestry closure, and Racial `SlotTree`.
//!
//! # Canonical `species_family` Convention
//! - Base/root species (`RaceBranchAxis::Base`, including hybrid core races such as
//!   *Half-Elf* and *Half-Orc* as well as standalone species) set `species_family: None`.
//! - Derived branches (`Subrace`, `Heritage`, `Environmental`, `Elemental`,
//!   `Dragonblood`, `LesserVariant`, `MonsterAgeTier`, `PrebakedTemplate`) set
//!   `species_family: Some("<CanonicalFamily>")` (e.g. `"Elf"`, `"Dwarf"`, `"Human"`,
//!   `"Half-Elf"`, `"Dragon"`).
//! - [`RaceDefinition::effective_species_family`] returns `species_family` when present,
//!   falling back to `race.name`.

use crate::coords::SlotPath;
use crate::domain::{RaceDefinition, TemplateDefinition, TemplateKind};
use crate::monster_progression::{
    apply_monster_advancement, default_reach_for_size_rank, default_space_for_size_rank,
    MonsterAdvancement, MonsterProgressionRef,
};
use crate::rule_lens::{ConcentrationLens, ContestLens, RuleLens};
use crate::rules::{normalize_size, size_rank, NaturalAttack, SIZE_ORDER};
use crate::slot_algebra::{
    apply_patches, validate_slot_path, AttrValue, FeatureGrant, SlotConflictError, SlotNode,
    SlotPartition, SlotPatch, SlotPayload, SlotTree,
};
use crate::{CoreError, CoreResult};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Canonical branch taxonomy separating playable base species and subraces/variants
/// from non-playable monster age tiers and prebaked template NPCs.
#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum RaceBranchAxis {
    /// Root or standalone species (e.g. `Human`, `Elf`, `Dwarf`, `Half-Elf`, `Kobold`).
    #[default]
    Base,
    /// Traditional cultural/biological subrace (e.g. `Sun Elf`, `Gold Dwarf`, `Drow`, `Gray Elf`).
    Subrace,
    /// Planar/bloodline heritage variant (e.g. `Tiefling` / `Aasimar` / `Fey` / `Hellbred` aspects).
    Heritage,
    /// Environmental racial variant (e.g. `Unearthed Arcana` Aquatic/Arctic/Desert/Jungle, Frostburn/Sandstorm/Stormwrack).
    Environmental,
    /// Elemental racial variant (e.g. `Unearthed Arcana` Air/Earth/Fire/Water races).
    Elemental,
    /// Dragonblood racial variant (e.g. `Dragon Magic` *Silverbrow Human*, *Forestlord Elf*).
    Dragonblood,
    /// LA +0 lesser planetouched variant (e.g. *Lesser Aasimar*, *Lesser Tiefling*).
    LesserVariant,
    /// True-dragon or monster age-category progression row (e.g. `Dragon (Black Wyrmling)` .. `Great Wyrm`).
    MonsterAgeTier,
    /// Prebaked race+template statblock row (e.g. `Human Warrior Skeleton`, `Kobold Zombie`).
    PrebakedTemplate,
    /// Singleton advanced monster variant (e.g. `Greater Barghest`, `Nessian Warhound`,
    /// `Cauchemar`, `Elder Black Pudding`, `Greater Shadow`, `Truly Horrid Umber Hulk`,
    /// `Dread Wraith`).
    AdvancedVariant,
}

impl RaceBranchAxis {
    /// True when this branch belongs to a playable/selectable character lineage rather
    /// than a monster age tier, singleton advanced monster variant, or prebaked template statblock.
    pub const fn is_character_lineage(self) -> bool {
        !matches!(
            self,
            Self::MonsterAgeTier | Self::PrebakedTemplate | Self::AdvancedVariant
        )
    }

    /// True when this branch belongs to the playable species tree (excludes
    /// `MonsterAgeTier`, `PrebakedTemplate`, and `AdvancedVariant`).
    pub const fn is_playable_tree_branch(self) -> bool {
        self.is_character_lineage()
    }

    /// True when this branch represents a monster progression tier, singleton advanced
    /// variant, or prebaked template statblock rather than a playable character lineage.
    pub const fn is_monster_or_prebaked(self) -> bool {
        !self.is_character_lineage()
    }

    /// Canonical `snake_case` identifier.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Base => "base",
            Self::Subrace => "subrace",
            Self::Heritage => "heritage",
            Self::Environmental => "environmental",
            Self::Elemental => "elemental",
            Self::Dragonblood => "dragonblood",
            Self::LesserVariant => "lesser_variant",
            Self::MonsterAgeTier => "monster_age_tier",
            Self::PrebakedTemplate => "prebaked_template",
            Self::AdvancedVariant => "advanced_variant",
        }
    }
}

/// Named, addressable racial trait node feeding a race's `traits.*` [`SlotTree`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct RacialTraitSlot {
    /// Canonical `traits.*` path (e.g. `"traits.stonecunning"`, `"traits.bonus_feat"`).
    pub slot: SlotPath,
    /// Human-readable display name.
    pub name: String,
    /// Concise rules summary.
    #[serde(default)]
    pub summary: String,
    /// Optional UI continuity group label.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ui_series_group: Option<String>,
}

/// Declarative Alternate Racial Trait (ART) replacing one or more `traits.*` slots.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct AlternateRacialTrait {
    /// Stable identifier (e.g. `"focused_study"`, `"rock_stepper"`, `"fleet_footed"`).
    pub id: String,
    /// Human-readable display name.
    pub name: String,
    /// Canonical `traits.*` slot paths replaced by this ART (`1..N`).
    #[serde(default)]
    pub replaces: Vec<SlotPath>,
    /// Optional target `traits.*` slot installed when replacing multiple slots or adding a new node.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_slot: Option<SlotPath>,
    /// Concise rules summary.
    #[serde(default)]
    pub summary: String,
}

impl AlternateRacialTrait {
    /// Lower this Alternate Racial Trait into a commutative [`SlotPatch`] over `traits.*`.
    pub fn to_slot_patch(&self) -> CoreResult<SlotPatch> {
        let mut patch = SlotPatch::new(&self.id);
        for slot in &self.replaces {
            let part = validate_slot_path(slot)?;
            if part != SlotPartition::Traits {
                return Err(CoreError::invalid_input(format!(
                    "alternate racial trait '{}' replaces non-trait path '{}'",
                    self.id, slot
                )));
            }
        }

        let make_node = |path: SlotPath| {
            let mut grant = FeatureGrant::new(&self.id, &self.name);
            if !self.summary.trim().is_empty() {
                grant
                    .attrs
                    .insert("summary".to_string(), AttrValue::Text(self.summary.clone()));
            }
            SlotNode::new(path, 1, SlotPayload::FeatureGrant(grant))
        };

        if self.replaces.is_empty() {
            let target = self.resolved_target_slot()?;
            return Ok(patch.with_add(make_node(target)));
        }

        if self.replaces.len() == 1
            && self
                .target_slot
                .as_ref()
                .is_none_or(|target| target == &self.replaces[0])
        {
            let target = self.replaces[0].clone();
            return Ok(patch.with_replace(make_node(target)));
        }

        let target = self.resolved_target_slot()?;
        let mut target_in_replaces = false;
        for slot in &self.replaces {
            if slot == &target {
                target_in_replaces = true;
            } else {
                patch = patch.with_remove(slot.clone());
            }
        }
        patch = if target_in_replaces {
            patch.with_replace(make_node(target))
        } else {
            patch.with_add(make_node(target))
        };
        Ok(patch)
    }

    fn resolved_target_slot(&self) -> CoreResult<SlotPath> {
        let path = match &self.target_slot {
            Some(explicit) => explicit.clone(),
            None => SlotPath::new(format!("traits.{}", slugify_slot_segment(&self.id))),
        };
        let part = validate_slot_path(&path)?;
        if part != SlotPartition::Traits {
            return Err(CoreError::invalid_input(format!(
                "alternate racial trait '{}' target slot '{}' must be in the 'traits.*' partition",
                self.id, path
            )));
        }
        Ok(path)
    }
}

/// Declarative ability score transformation rule for races and templates.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AbilityRule {
    /// Additive delta (e.g. `+8 STR`, `-2 CON`).
    Delta(i32),
    /// Minimum score floor (e.g. `INT >= 3` for *Celestial* / *Fiendish*).
    Floor(i32),
    /// Removes the ability score entirely (`—`), e.g. Undead `CON = —` or Mindless `INT = —`.
    Nonability,
    /// Player-allocated flexible bonus (e.g. PF1 Human / Half-Elf / Half-Orc `+2` to 1 score).
    FlexibleBonus { count: u32, bonus: i32 },
}

/// Creature size transformation applied by a template.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SizeTransform {
    #[default]
    Unchanged,
    /// Shift along canonical d20 size order (`Fine..Colossal`) by `delta` steps (clamped).
    StepDelta(i32),
    /// Replace creature size directly (e.g. `"Large"`).
    Override(String),
    /// Increase size to at least the named category if currently smaller.
    ClampMin(String),
    /// Decrease size to at most the named category if currently larger.
    ClampMax(String),
}

/// Hit Die transformation applied by a template.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HitDieTransform {
    #[default]
    Unchanged,
    /// Convert all Hit Dice (racial and class) to `dN` (e.g. Undead `OverrideAll(12)`).
    OverrideAll(u32),
    /// Step racial Hit Dice only along `[d4, d6, d8, d10, d12]` (e.g. Half-Dragon `StepRacialOnly(1)`).
    StepRacialOnly(i32),
    /// Add bonus racial Hit Dice of size `die` (e.g. Lycanthrope animal HD).
    AddRacialHd { count: u32, die: u32 },
}

/// Movement mode transformation applied by a template.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MovementTransform {
    /// Grant or raise a movement mode to at least `feet` (e.g. Ghost `fly: 30`).
    AddMode { mode: String, feet: u32 },
    /// Derive a movement mode scaled from current base land (`walk`) speed.
    ScaleFromLand {
        mode: String,
        numerator: u32,
        denominator: u32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        maneuverability: Option<String>,
    },
    /// Adjust base land (`walk`) speed by `delta` feet (clamped at 0).
    DeltaLand(i32),
}

/// Structured non-commutative template transform algebra payload.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct TemplateTransform {
    #[serde(default)]
    pub kind: TemplateKind,
    /// New creature type; when distinct from the current type, preserves `"Augmented <PriorType>"`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub type_rewrite: Option<String>,
    /// Structured ability rules keyed by stat code (`STR`..`CHA`, or `ANY` for flexible bonuses).
    #[serde(default)]
    pub ability_rules: BTreeMap<String, AbilityRule>,
    #[serde(default)]
    pub size_transform: SizeTransform,
    #[serde(default)]
    pub hit_die_transform: HitDieTransform,
    #[serde(default)]
    pub movement_transforms: Vec<MovementTransform>,
    /// Optional human-readable CR scaling hint (e.g. `"HD<=3:+0, HD<=7:+1, HD>=8:+2"`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cr_formula_hint: Option<String>,
    /// When `true`, rejects non-living creatures (`Undead`, `Construct`, or `CON` nonability).
    #[serde(default)]
    pub requires_living: bool,
    /// Optional whitelist of eligible intermediate creature types (case-insensitive).
    #[serde(default)]
    pub allowed_base_types: Vec<String>,
}

/// Chronological acquired-template step stored on [`crate::CharacterDraft`].
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AcquiredTemplateStep {
    pub template_id: String,
    #[serde(default = "default_acquired_level")]
    pub acquired_at_level: u32,
}

fn default_acquired_level() -> u32 {
    1
}

/// Lens-projected template cost model.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TemplateCostModel {
    /// D&D 3.0e / 3.5e Level Adjustment model.
    #[default]
    LevelAdjustment,
    /// Pathfinder 1e Challenge Rating adjustment model.
    CrAdjustment,
}

/// Chronological record of one applied template in a resolved [`CreatureBody`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct AppliedTemplateRecord {
    pub template_id: String,
    pub kind: TemplateKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub acquired_at_level: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prior_creature_type: Option<String>,
    pub resulting_creature_type: String,
}

/// Unified resolved creature body produced by
/// `Race ▷ ART_patches ▷ Inherited* ▷ Acquired* ▷ RuleLens`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CreatureBody {
    pub race_id: String,
    pub race_name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub species_family: Option<String>,
    #[serde(default)]
    pub branch_axis: RaceBranchAxis,
    /// Ancestry eligibility closure (`id`, `name`, `serves_as`, `species_family`, `counts_as`).
    #[serde(default)]
    pub counts_as: BTreeSet<String>,
    /// Effective creature type after all template rewrites.
    pub creature_type: String,
    /// Effective creature subtypes, including preserved `"Augmented <PriorType>"` tags.
    #[serde(default)]
    pub subtypes: Vec<String>,
    /// Preserved `"Augmented <PriorType>"` subtypes generated by type-rewriting templates.
    #[serde(default)]
    pub augmented_subtypes: Vec<String>,
    /// Effective canonical creature size (e.g. `"Medium"`, `"Large"`).
    pub size: String,
    /// Effective canonical size rank (`0..=8` in [`SIZE_ORDER`]).
    pub size_rank: usize,
    /// Cumulative ability deltas from race + templates (excluding nonabilities).
    #[serde(default)]
    pub ability_deltas: BTreeMap<String, i32>,
    /// Minimum ability floors (excluding nonabilities).
    #[serde(default)]
    pub ability_floors: BTreeMap<String, i32>,
    /// Abilities removed as nonabilities (`—`), e.g. `CON` for Undead or `INT` for Mindless.
    #[serde(default)]
    pub nonabilities: BTreeSet<String>,
    /// Unbound flexible ability bonuses `(count, bonus)`.
    #[serde(default)]
    pub flexible_ability_bonuses: Vec<(u32, i32)>,
    /// Effective racial Hit Dice count.
    pub racial_hd: u32,
    /// Effective racial Hit Die size (e.g. `Some(8)`, `Some(10)`, `Some(12)`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub racial_hit_die: Option<u32>,
    /// Global Hit Die override applied to all Hit Dice (class and racial), e.g. `Some(12)`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub all_hit_die_override: Option<u32>,
    /// Effective movement modes in feet (lowercased mode -> feet).
    #[serde(default)]
    pub movement: BTreeMap<String, u32>,
    /// Optional maneuverability per movement mode (lowercased mode -> maneuverability).
    #[serde(default)]
    pub movement_maneuverability: BTreeMap<String, String>,
    /// Vision entries granted by the race and applied templates.
    #[serde(default)]
    pub granted_vision: Vec<String>,
    /// Resolved Racial `SlotTree` (`traits.*`) after applying ART patches via `⊗` / `▷`.
    pub racial_slot_tree: SlotTree,
    /// Chronological trace of applied Inherited and Acquired templates.
    #[serde(default)]
    pub applied_templates: Vec<AppliedTemplateRecord>,
    /// Lens-projected HP bonus ability override (`Some("CHA")` for PF1e Undead, `None` for 3.5e Undead/default).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hp_ability_override: Option<String>,
    /// Lens-projected Fortitude save ability override (`Some("CHA")` for PF1e Undead, `None` for 3.5e Undead/default).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fort_ability_override: Option<String>,
    /// Lens-projected Concentration ability override (`Some("CHA")` for Undead).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub concentration_ability_override: Option<String>,
    /// Active template cost model projected from [`RuleLens`].
    #[serde(default)]
    pub cost_model: TemplateCostModel,
    /// Cumulative Level Adjustment (populated under 3.5e/3.0e lens).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level_adjustment: Option<i32>,
    /// Cumulative CR adjustment (populated under PF1e lens).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cr_adjustment: Option<i32>,
    /// Collected CR scaling formula hints from applied templates.
    #[serde(default)]
    pub cr_formula_hints: Vec<String>,
    /// Optional parametric monster progression provenance inherited from the race.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub progression_ref: Option<MonsterProgressionRef>,
    /// Cumulative natural armor bonus adjustment carried by the creature body (e.g. size advancement).
    #[serde(default)]
    pub natural_armor_bonus: i32,
    /// Effective combat space / facing string (e.g. `"5 ft."`, `"10 ft."`, `"15 ft."`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub space_feet: Option<String>,
    /// Effective natural reach in feet (e.g. `5`, `10`, `15`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reach_feet: Option<i32>,
    /// Effective natural attacks carried by the creature body.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub natural_attacks: Vec<NaturalAttack>,
}

impl CreatureBody {
    /// Effective ability score governing bonus HP per Hit Die (`None` means 0 bonus HP,
    /// as with 3.5e Undead; `Some("CHA")` for PF1e Undead; `Some("CON")` for living creatures).
    pub fn effective_hp_ability(&self) -> Option<&str> {
        if let Some(ref ability) = self.hp_ability_override {
            return Some(ability.as_str());
        }
        if self.nonabilities.contains("CON") {
            None
        } else {
            Some("CON")
        }
    }

    /// Effective ability score governing Fortitude saving throws (`None` means 0 ability mod).
    pub fn effective_fort_ability(&self) -> Option<&str> {
        if let Some(ref ability) = self.fort_ability_override {
            return Some(ability.as_str());
        }
        if self.nonabilities.contains("CON") {
            None
        } else {
            Some("CON")
        }
    }

    /// Effective Hit Die size for racial Hit Dice (`all_hit_die_override` takes precedence).
    pub fn effective_racial_hit_die(&self) -> Option<u32> {
        if self.racial_hd == 0 {
            return None;
        }
        self.all_hit_die_override
            .or(self.racial_hit_die)
            .or(Some(8))
    }

    /// True if `query` matches this body's race ID, name, `serves_as`, `species_family`,
    /// or any `counts_as` eligibility tag (case-insensitive).
    pub fn matches_race_name(&self, query: &str) -> bool {
        let needle = query.trim();
        if needle.is_empty() {
            return false;
        }
        self.counts_as
            .iter()
            .any(|candidate| candidate.eq_ignore_ascii_case(needle))
    }

    /// Return a new [`CreatureBody`] advanced by Hit Dice and optional size steps under `lens`.
    pub fn with_monster_advancement(
        &self,
        adv: &MonsterAdvancement,
        lens: &RuleLens,
    ) -> CoreResult<Self> {
        apply_monster_advancement(self, adv, lens)
    }
}

/// Build the initial Racial [`SlotTree`] (`traits.*`) from a [`RaceDefinition`].
pub fn build_race_slot_tree(race: &RaceDefinition) -> SlotTree {
    let mut tree = SlotTree::new_racial(&race.id);
    for slot_def in &race.racial_traits {
        let path = normalize_trait_slot_path(&slot_def.slot, &slot_def.name);
        let feature_id = path
            .as_str()
            .strip_prefix("traits.")
            .unwrap_or(path.as_str())
            .to_string();
        let mut grant = FeatureGrant::new(feature_id, &slot_def.name);
        if !slot_def.summary.trim().is_empty() {
            grant.attrs.insert(
                "summary".to_string(),
                AttrValue::Text(slot_def.summary.clone()),
            );
        }
        let mut node = SlotNode::new(path, 1, SlotPayload::FeatureGrant(grant));
        if let Some(ref group) = slot_def.ui_series_group {
            node = node.with_ui_series_group(group.clone());
        }
        let _ = tree.insert_node(node);
    }
    tree
}

/// Compose and apply Alternate Racial Trait patches via `(SlotTree, ▷, ⊗)`,
/// returning the exact typed [`SlotConflictError`] on any collision.
pub fn compose_racial_patches_strict(
    tree: &SlotTree,
    patches: &[SlotPatch],
) -> Result<SlotTree, SlotConflictError> {
    apply_patches(tree, patches)
}

/// Compose and apply Alternate Racial Trait patches via `(SlotTree, ▷, ⊗)`,
/// reporting any [`SlotConflictError`] through [`CoreResult`].
pub fn compose_racial_patches(tree: &SlotTree, patches: &[SlotPatch]) -> CoreResult<SlotTree> {
    compose_racial_patches_strict(tree, patches)
        .map_err(|err| CoreError::rule_violation(err.to_string()))
}

/// Resolve selected Alternate Racial Trait IDs declared on `race` into [`SlotPatch`]es.
pub fn resolve_race_art_patches(
    race: &RaceDefinition,
    selected_ids: &[String],
) -> CoreResult<Vec<SlotPatch>> {
    let mut patches = Vec::with_capacity(selected_ids.len());
    for raw_id in selected_ids {
        let needle = raw_id.trim();
        let art = race
            .alternate_racial_traits
            .iter()
            .find(|candidate| {
                candidate.id.eq_ignore_ascii_case(needle)
                    || candidate.name.eq_ignore_ascii_case(needle)
            })
            .ok_or_else(|| {
                CoreError::invalid_input(format!(
                    "Unknown alternate racial trait '{}' for race '{}'",
                    raw_id, race.name
                ))
            })?;
        patches.push(art.to_slot_patch()?);
    }
    Ok(patches)
}

/// Partitioned ordered template references: `(inherited, acquired_at_level)`.
pub type PartitionedTemplates<'a> = (
    Vec<&'a TemplateDefinition>,
    Vec<(&'a TemplateDefinition, u32)>,
);

/// Validate a mixed sequence of template declarations and split it into ordered
/// `(inherited, acquired)` slices, rejecting any `Inherited` template placed
/// after an `Acquired` template.
pub fn partition_ordered_templates<'a>(
    ordered: &[(&'a TemplateDefinition, Option<u32>)],
) -> CoreResult<PartitionedTemplates<'a>> {
    let mut inherited = Vec::new();
    let mut acquired = Vec::new();
    let mut first_acquired_name: Option<&str> = None;

    for &(template, explicit_level) in ordered {
        match template.kind {
            TemplateKind::Inherited => {
                if let Some(prev) = first_acquired_name {
                    return Err(CoreError::rule_violation(format!(
                        "Inherited template '{}' cannot be applied after acquired template '{}'",
                        template.name, prev
                    )));
                }
                if explicit_level.is_some() {
                    return Err(CoreError::rule_violation(format!(
                        "Inherited template '{}' cannot be scheduled as an acquired template at a character level",
                        template.name
                    )));
                }
                inherited.push(template);
            }
            TemplateKind::Acquired => {
                first_acquired_name.get_or_insert(template.name.as_str());
                acquired.push((template, explicit_level.unwrap_or(1)));
            }
        }
    }

    Ok((inherited, acquired))
}

/// Deterministic non-commutative pipeline:
/// `Race ▷ ART_patches ▷ Inherited* ▷ Acquired* ▷ RuleLens`.
pub fn resolve_creature_body(
    race: &RaceDefinition,
    inherited_templates: &[&TemplateDefinition],
    acquired_templates: &[(&TemplateDefinition, u32)],
    art_patches: &[SlotPatch],
    rule_lens: &RuleLens,
) -> CoreResult<CreatureBody> {
    let mut body = seed_body_from_race(race);
    body.racial_slot_tree = compose_racial_patches(&body.racial_slot_tree, art_patches)?;

    for template in inherited_templates {
        if template.kind != TemplateKind::Inherited {
            return Err(CoreError::rule_violation(format!(
                "Template '{}' is an acquired template and must be applied after inherited templates",
                template.name
            )));
        }
    }
    for (template, _) in acquired_templates {
        if template.kind != TemplateKind::Acquired {
            return Err(CoreError::rule_violation(format!(
                "Inherited template '{}' cannot be applied after acquired templates",
                template.name
            )));
        }
    }

    let mut total_la = race.level_adjustment;
    let mut total_cr = 0i32;

    for template in inherited_templates {
        apply_template_to_body(&mut body, template, None, &mut total_la, &mut total_cr)?;
    }

    let mut sorted_acquired: Vec<(&TemplateDefinition, u32)> = acquired_templates.to_vec();
    sorted_acquired.sort_by_key(|(_, level)| *level);
    for (template, level) in sorted_acquired {
        apply_template_to_body(
            &mut body,
            template,
            Some(level),
            &mut total_la,
            &mut total_cr,
        )?;
    }

    apply_rule_lens_projection(&mut body, rule_lens, total_la, total_cr);
    Ok(body)
}

/// Synthetic runtime acquired template representing the Dread Necromancer 20
/// *Lich Transformation* class capstone (Undead type, `CON = —`, `d12` HD,
/// Darkvision 60 ft., zero LA/CR or ability score changes).
pub fn runtime_dread_lich_overlay() -> TemplateDefinition {
    let mut tmpl = TemplateDefinition::new("Lich Transformation", "Lich Transformation");
    tmpl.kind = TemplateKind::Acquired;
    tmpl.type_override = Some("Undead".to_string());
    tmpl.type_rewrite = Some("Undead".to_string());
    tmpl.ability_rules
        .insert("CON".to_string(), AbilityRule::Nonability);
    tmpl.hit_die_transform = HitDieTransform::OverrideAll(12);
    tmpl.requires_living = true;
    tmpl.traits.race_type = Some("Undead".to_string());
    tmpl.traits.vision = vec!["Darkvision (60 feet)".to_string()];
    tmpl
}

/// True when `lens` projects Pathfinder 1e creature-body semantics (Undead CHA-to-HP
/// and CHA-to-Fortitude, CR template cost model) rather than D&D 3.0e/3.5e semantics.
pub fn is_pf1_rule_lens(lens: &RuleLens) -> bool {
    lens.horizon.contest == ContestLens::Pf1CmbCmd
        || lens.horizon.concentration == ConcentrationLens::CasterCheck
}

/// Apply a [`SizeTransform`] to `current_size`, returning `(canonical_size_name, size_rank)`.
pub fn apply_size_transform(current_size: &str, transform: &SizeTransform) -> (String, usize) {
    let current_rank = size_rank(current_size);
    let max_rank = SIZE_ORDER.len().saturating_sub(1);
    let next_rank = match transform {
        SizeTransform::Unchanged => current_rank,
        SizeTransform::StepDelta(delta) => {
            (current_rank as isize + *delta as isize).clamp(0, max_rank as isize) as usize
        }
        SizeTransform::Override(target) => size_rank(target),
        SizeTransform::ClampMin(min_size) => current_rank.max(size_rank(min_size)),
        SizeTransform::ClampMax(max_size) => current_rank.min(size_rank(max_size)),
    };
    (canonical_size_title(next_rank), next_rank)
}

/// Step a Hit Die size along the canonical d20 progression `[d4, d6, d8, d10, d12]`.
pub fn step_hit_die_size(die: u32, steps: i32) -> u32 {
    const DIE_LADDER: [u32; 5] = [4, 6, 8, 10, 12];
    let idx = DIE_LADDER
        .iter()
        .position(|&candidate| candidate >= die)
        .unwrap_or(DIE_LADDER.len() - 1);
    let next = (idx as isize + steps as isize).clamp(0, (DIE_LADDER.len() - 1) as isize) as usize;
    DIE_LADDER[next]
}

fn seed_body_from_race(race: &RaceDefinition) -> CreatureBody {
    let mut counts_as = BTreeSet::new();
    for raw in [
        Some(race.id.as_str()),
        Some(race.name.as_str()),
        race.serves_as.as_deref(),
        race.species_family.as_deref(),
    ]
    .into_iter()
    .flatten()
    .chain(race.counts_as.iter().map(String::as_str))
    {
        let trimmed = raw.trim();
        if !trimmed.is_empty() {
            counts_as.insert(trimmed.to_string());
        }
    }

    let creature_type = race
        .traits
        .race_type
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(canonical_type_name)
        .unwrap_or_else(|| "Humanoid".to_string());

    let (size, rank) = apply_size_transform(
        if race.size.trim().is_empty() {
            "Medium"
        } else {
            &race.size
        },
        &SizeTransform::Unchanged,
    );

    let mut ability_deltas = BTreeMap::new();
    for (stat, &delta) in &race.ability_adjustments {
        if delta != 0 {
            ability_deltas.insert(stat.trim().to_ascii_uppercase(), delta);
        }
    }
    let mut ability_floors = BTreeMap::new();
    for (stat, &min) in &race.stat_minimums {
        ability_floors.insert(stat.trim().to_ascii_uppercase(), min);
    }

    let mut subtypes = Vec::new();
    for sub in &race.traits.subtypes {
        push_unique_ci(&mut subtypes, sub);
    }

    let mut nonabilities = BTreeSet::new();
    if is_nonliving_type(&creature_type, &subtypes) {
        nonabilities.insert("CON".to_string());
    }
    let mut flexible_ability_bonuses = Vec::new();
    for (stat, rule) in &race.ability_rules {
        apply_ability_rule(
            stat,
            *rule,
            &mut ability_deltas,
            &mut ability_floors,
            &mut nonabilities,
            &mut flexible_ability_bonuses,
        );
    }

    let mut movement: BTreeMap<String, u32> = race
        .movement
        .iter()
        .map(|(mode, &feet)| (mode.trim().to_ascii_lowercase(), feet))
        .collect();
    if movement.is_empty() && race.speed_feet > 0 {
        movement.insert("walk".to_string(), race.speed_feet as u32);
    }

    CreatureBody {
        race_id: race.id.clone(),
        race_name: race.name.clone(),
        species_family: race.species_family.clone(),
        branch_axis: race.branch_axis,
        counts_as,
        creature_type,
        subtypes,
        augmented_subtypes: Vec::new(),
        size,
        size_rank: rank,
        ability_deltas,
        ability_floors,
        nonabilities,
        flexible_ability_bonuses,
        racial_hd: race.racial_hd,
        racial_hit_die: race.racial_hit_die,
        all_hit_die_override: None,
        movement,
        movement_maneuverability: BTreeMap::new(),
        granted_vision: race.traits.vision.clone(),
        racial_slot_tree: build_race_slot_tree(race),
        applied_templates: Vec::new(),
        hp_ability_override: None,
        fort_ability_override: None,
        concentration_ability_override: None,
        cost_model: TemplateCostModel::LevelAdjustment,
        level_adjustment: race.level_adjustment,
        cr_adjustment: None,
        cr_formula_hints: Vec::new(),
        progression_ref: race.progression_ref.clone(),
        natural_armor_bonus: 0,
        space_feet: race
            .traits
            .face
            .clone()
            .or_else(|| Some(default_space_for_size_rank(rank).to_string())),
        reach_feet: race
            .traits
            .reach_feet
            .or_else(|| Some(default_reach_for_size_rank(rank))),
        natural_attacks: race.traits.natural_attacks.clone(),
    }
}

fn apply_template_to_body(
    body: &mut CreatureBody,
    template: &TemplateDefinition,
    acquired_at_level: Option<u32>,
    total_la: &mut Option<i32>,
    total_cr: &mut i32,
) -> CoreResult<()> {
    let transform = template.effective_transform();

    if transform.requires_living
        && (is_nonliving_type(&body.creature_type, &body.subtypes)
            || body.nonabilities.contains("CON"))
    {
        return Err(CoreError::rule_violation(format!(
            "Template '{}' requires a living creature, but intermediate creature type is '{}'",
            template.name, body.creature_type
        )));
    }
    if !transform.allowed_base_types.is_empty()
        && !transform
            .allowed_base_types
            .iter()
            .any(|allowed| allowed.eq_ignore_ascii_case(&body.creature_type))
    {
        return Err(CoreError::rule_violation(format!(
            "Template '{}' does not accept intermediate creature type '{}' (allowed: {})",
            template.name,
            body.creature_type,
            transform.allowed_base_types.join(", ")
        )));
    }

    let mut prior_creature_type = None;
    if let Some(ref target_type) = transform.type_rewrite {
        let next_type = canonical_type_name(target_type);
        if !next_type.eq_ignore_ascii_case(&body.creature_type) {
            let prior = body.creature_type.clone();
            let augmented = format!("Augmented {prior}");
            push_unique_ci(&mut body.augmented_subtypes, &augmented);
            push_unique_ci(&mut body.subtypes, &augmented);
            prior_creature_type = Some(prior);
            body.creature_type = next_type;
        }
    }

    for sub in &template.traits.subtypes {
        push_unique_ci(&mut body.subtypes, sub);
    }
    for vis in &template.traits.vision {
        push_unique_ci(&mut body.granted_vision, vis);
    }

    for (stat, &rule) in &transform.ability_rules {
        apply_ability_rule(
            stat,
            rule,
            &mut body.ability_deltas,
            &mut body.ability_floors,
            &mut body.nonabilities,
            &mut body.flexible_ability_bonuses,
        );
    }
    for (stat, &min) in &template.stat_minimums {
        apply_ability_rule(
            stat,
            AbilityRule::Floor(min),
            &mut body.ability_deltas,
            &mut body.ability_floors,
            &mut body.nonabilities,
            &mut body.flexible_ability_bonuses,
        );
    }

    let (next_size, next_rank) = apply_size_transform(&body.size, &transform.size_transform);
    body.size = next_size;
    body.size_rank = next_rank;

    apply_hit_die_transform(body, transform.hit_die_transform);
    for mv in &transform.movement_transforms {
        apply_movement_transform(body, mv);
    }

    if let Some(la) = template.level_adjustment {
        *total_la = Some(total_la.unwrap_or(0).saturating_add(la));
    }
    if let Some(cr) = template.cr_adjustment {
        *total_cr = total_cr.saturating_add(cr);
    }
    if let Some(ref hint) = transform.cr_formula_hint {
        if !hint.trim().is_empty() {
            body.cr_formula_hints.push(hint.clone());
        }
    }

    body.applied_templates.push(AppliedTemplateRecord {
        template_id: template.id.clone(),
        kind: template.kind,
        acquired_at_level,
        prior_creature_type,
        resulting_creature_type: body.creature_type.clone(),
    });
    Ok(())
}

fn apply_ability_rule(
    raw_stat: &str,
    rule: AbilityRule,
    deltas: &mut BTreeMap<String, i32>,
    floors: &mut BTreeMap<String, i32>,
    nonabilities: &mut BTreeSet<String>,
    flexible: &mut Vec<(u32, i32)>,
) {
    let stat = raw_stat.trim().to_ascii_uppercase();
    match rule {
        AbilityRule::Nonability => {
            nonabilities.insert(stat.clone());
            deltas.remove(&stat);
            floors.remove(&stat);
        }
        AbilityRule::Delta(delta) => {
            if !nonabilities.contains(&stat) && delta != 0 {
                *deltas.entry(stat).or_insert(0) += delta;
            }
        }
        AbilityRule::Floor(min) => {
            if !nonabilities.contains(&stat) {
                floors
                    .entry(stat)
                    .and_modify(|current| *current = (*current).max(min))
                    .or_insert(min);
            }
        }
        AbilityRule::FlexibleBonus { count, bonus } => {
            if count > 0 && bonus != 0 {
                flexible.push((count, bonus));
            }
        }
    }
}

fn apply_hit_die_transform(body: &mut CreatureBody, transform: HitDieTransform) {
    match transform {
        HitDieTransform::Unchanged => {}
        HitDieTransform::OverrideAll(die) => {
            if die > 0 {
                body.all_hit_die_override = Some(die);
                if body.racial_hd > 0 {
                    body.racial_hit_die = Some(die);
                }
            }
        }
        HitDieTransform::StepRacialOnly(steps) => {
            if body.racial_hd > 0 && body.all_hit_die_override.is_none() {
                let base = body.racial_hit_die.unwrap_or(8);
                body.racial_hit_die = Some(step_hit_die_size(base, steps));
            }
        }
        HitDieTransform::AddRacialHd { count, die } => {
            body.racial_hd = body.racial_hd.saturating_add(count);
            if body.all_hit_die_override.is_none() && body.racial_hit_die.is_none() && die > 0 {
                body.racial_hit_die = Some(die);
            }
        }
    }
}

fn apply_movement_transform(body: &mut CreatureBody, transform: &MovementTransform) {
    match transform {
        MovementTransform::AddMode { mode, feet } => {
            let key = mode.trim().to_ascii_lowercase();
            if !key.is_empty() {
                body.movement
                    .entry(key)
                    .and_modify(|cur| *cur = (*cur).max(*feet))
                    .or_insert(*feet);
            }
        }
        MovementTransform::ScaleFromLand {
            mode,
            numerator,
            denominator,
            maneuverability,
        } => {
            let key = mode.trim().to_ascii_lowercase();
            let land = body.movement.get("walk").copied().unwrap_or(0);
            if !key.is_empty() && land > 0 {
                let denom = u64::from((*denominator).max(1));
                let scaled = ((u64::from(land) * u64::from(*numerator)) / denom)
                    .min(u64::from(u32::MAX)) as u32;
                body.movement
                    .entry(key.clone())
                    .and_modify(|cur| *cur = (*cur).max(scaled))
                    .or_insert(scaled);
                if let Some(man) = maneuverability {
                    body.movement_maneuverability.insert(key, man.clone());
                }
            }
        }
        MovementTransform::DeltaLand(delta) => {
            let current = body.movement.get("walk").copied().unwrap_or(0);
            let updated =
                (i64::from(current) + i64::from(*delta)).clamp(0, i64::from(u32::MAX)) as u32;
            body.movement.insert("walk".to_string(), updated);
        }
    }
}

fn apply_rule_lens_projection(
    body: &mut CreatureBody,
    rule_lens: &RuleLens,
    total_la: Option<i32>,
    total_cr: i32,
) {
    let pf1 = is_pf1_rule_lens(rule_lens);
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
    } else {
        body.hp_ability_override = None;
        body.fort_ability_override = None;
        body.concentration_ability_override = None;
    }

    if pf1 {
        body.cost_model = TemplateCostModel::CrAdjustment;
        body.level_adjustment = None;
        body.cr_adjustment = Some(total_cr);
    } else {
        body.cost_model = TemplateCostModel::LevelAdjustment;
        body.level_adjustment = total_la;
        body.cr_adjustment = None;
    }
}

fn is_living_construct(creature_type: &str, subtypes: &[String]) -> bool {
    creature_type.eq_ignore_ascii_case("Construct")
        && subtypes
            .iter()
            .any(|s| s.eq_ignore_ascii_case("Living Construct"))
}

fn is_nonliving_type(creature_type: &str, subtypes: &[String]) -> bool {
    creature_type.eq_ignore_ascii_case("Undead")
        || (creature_type.eq_ignore_ascii_case("Construct")
            && !is_living_construct(creature_type, subtypes))
}

fn canonical_type_name(raw: &str) -> String {
    raw.split_whitespace()
        .map(|word| {
            let mut chars = word.chars();
            match chars.next() {
                Some(first) => {
                    let mut s = first.to_uppercase().to_string();
                    s.push_str(&chars.as_str().to_ascii_lowercase());
                    s
                }
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn canonical_size_title(rank: usize) -> String {
    let raw = SIZE_ORDER.get(rank).copied().unwrap_or("medium");
    canonical_type_name(&normalize_size(raw))
}

fn push_unique_ci(list: &mut Vec<String>, value: &str) {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return;
    }
    if !list
        .iter()
        .any(|existing| existing.eq_ignore_ascii_case(trimmed))
    {
        list.push(trimmed.to_string());
    }
}

fn slugify_slot_segment(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut prev_underscore = false;
    for ch in raw.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            prev_underscore = false;
        } else if !prev_underscore && !out.is_empty() {
            out.push('_');
            prev_underscore = true;
        }
    }
    let trimmed = out.trim_end_matches('_');
    if trimmed.is_empty() {
        "trait".to_string()
    } else {
        trimmed.to_string()
    }
}

fn normalize_trait_slot_path(slot: &SlotPath, fallback_name: &str) -> SlotPath {
    if validate_slot_path(slot) == Ok(SlotPartition::Traits) {
        return slot.clone();
    }
    let raw = slot.as_str().trim();
    let tail = raw.strip_prefix("traits.").unwrap_or(raw);
    let seg = if tail.is_empty() {
        slugify_slot_segment(fallback_name)
    } else {
        slugify_slot_segment(tail)
    };
    SlotPath::new(format!("traits.{seg}"))
}

/// Parse a legacy `HITDIE:` string (e.g. `"d12"`, `"d%up1"`) into [`HitDieTransform`].
pub(crate) fn parse_legacy_hit_die_transform(raw: &str) -> HitDieTransform {
    let head = raw
        .split('|')
        .next()
        .unwrap_or("")
        .trim()
        .trim_start_matches(['d', 'D']);
    if let Ok(die) = head.parse::<u32>() {
        if die > 0 {
            return HitDieTransform::OverrideAll(die);
        }
    }
    if let Some(body) = head.strip_prefix('%') {
        let body = body.strip_prefix(['H', 'h']).unwrap_or(body);
        let lower = body.to_ascii_lowercase();
        if let Some(steps) = lower
            .strip_prefix("up")
            .and_then(|s| s.trim().parse::<i32>().ok())
        {
            return HitDieTransform::StepRacialOnly(steps);
        }
        if let Some(steps) = lower
            .strip_prefix("down")
            .and_then(|s| s.trim().parse::<i32>().ok())
        {
            return HitDieTransform::StepRacialOnly(-steps);
        }
    }
    HitDieTransform::Unchanged
}
