//! Structured ancestry taxonomy, commutative racial ART `⊗` preview/validation,
//! and chronological `Inherited -> Acquired` [`CreatureBody`] preview helpers.

use super::{canonical_race, canonical_template};
use crate::BuilderError;
use pcgen_core::coords::SlotPath;
use pcgen_core::creature_body::{
    build_race_slot_tree, compose_racial_patches_strict, partition_ordered_templates,
    resolve_creature_body, resolve_race_art_patches, AcquiredTemplateStep, AppliedTemplateRecord,
    CreatureBody, RaceBranchAxis, TemplateCostModel,
};
use pcgen_core::domain::{RaceDefinition, RacePlayability, TemplateDefinition, TemplateKind};
use pcgen_core::monster_progression::{MonsterChassisKind, MonsterProgressionRef};
use pcgen_core::rule_lens::RuleLens;
use pcgen_core::slot_algebra::{AttrValue, SlotConflictError, SlotPayload};
use pcgen_core::{CompiledRulePack, CoreError};
use pcgen_engine_core::CharacterDraft;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// One selectable race or derived branch entry inside a [`RaceFamilyGroup`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RaceBranchEntry {
    pub race_id: String,
    pub name: String,
    pub display_name: String,
    pub species_family: String,
    pub branch_axis: RaceBranchAxis,
    pub playability: RacePlayability,
    pub level_adjustment: Option<i32>,
    pub racial_hd: u32,
    pub size: String,
    pub counts_as: Vec<String>,
    pub art_count: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub progression_ref: Option<MonsterProgressionRef>,
}

/// Summary grouping parametric monster progression tiers by `(chassis, species_id)`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MonsterProgressionGroup {
    pub chassis: MonsterChassisKind,
    pub species_id: String,
    pub display_name: String,
    pub species_family: String,
    pub tier_count: usize,
    pub first_tier_label: String,
    pub last_tier_label: String,
    pub min_racial_hd: u32,
    pub max_racial_hd: u32,
    pub tiers: Vec<RaceBranchEntry>,
}

impl MonsterProgressionGroup {
    /// Human-readable range summary (e.g. `"Black Dragon [true_dragon: 12 tiers, Wyrmling..Great Wyrm]"`).
    pub fn format_summary(&self) -> String {
        let unit = if self.tier_count == 1 {
            "tier"
        } else {
            "tiers"
        };
        let range = if self.first_tier_label == self.last_tier_label {
            self.first_tier_label.clone()
        } else {
            format!("{}..{}", self.first_tier_label, self.last_tier_label)
        };
        format!(
            "{} [{}: {} {unit}, {range}]",
            self.display_name,
            self.chassis.as_str(),
            self.tier_count,
        )
    }
}

/// One species family grouping its optional base species and derived branches.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RaceFamilyGroup {
    pub family: String,
    pub base: Option<RaceBranchEntry>,
    pub branches: Vec<RaceBranchEntry>,
}

impl RaceFamilyGroup {
    /// All race entries in this family, base species first followed by branches.
    pub fn all_entries(&self) -> Vec<&RaceBranchEntry> {
        let mut out = Vec::with_capacity(usize::from(self.base.is_some()) + self.branches.len());
        if let Some(ref base) = self.base {
            out.push(base);
        }
        out.extend(self.branches.iter());
        out
    }

    /// Total number of races (base + branches) in this species family.
    pub fn total_count(&self) -> usize {
        usize::from(self.base.is_some()) + self.branches.len()
    }

    /// Group parametric monster progression tiers inside this family by `(chassis, species_id)`.
    pub fn progression_groups(&self) -> Vec<MonsterProgressionGroup> {
        group_progression_tiers(self.all_entries())
    }
}

/// Structured 2-level race tree separating playable character lineages from
/// monster age tiers, prebaked templates, advanced variants, and non-playable species.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RaceFamilyTree {
    pub playable_families: Vec<RaceFamilyGroup>,
    pub non_playable_families: Vec<RaceFamilyGroup>,
    pub playable_race_count: usize,
    pub non_playable_race_count: usize,
    pub monster_age_tier_count: usize,
    pub prebaked_template_count: usize,
    #[serde(default)]
    pub advanced_variant_count: usize,
}

impl RaceFamilyTree {
    /// Iterate over all included families (`playable_families`, then `non_playable_families`).
    pub fn all_families(&self) -> impl Iterator<Item = &RaceFamilyGroup> {
        self.playable_families
            .iter()
            .chain(self.non_playable_families.iter())
    }

    /// Group all included parametric monster progression tiers by `(chassis, species_id)`.
    pub fn progression_groups(&self) -> Vec<MonsterProgressionGroup> {
        group_progression_tiers(self.all_families().flat_map(RaceFamilyGroup::all_entries))
    }
}

/// Group parametric [`RaceBranchEntry`] records carrying [`MonsterProgressionRef`]
/// into deterministic [`MonsterProgressionGroup`] summaries keyed by `(chassis, species_id)`.
pub fn group_progression_tiers<'a>(
    entries: impl IntoIterator<Item = &'a RaceBranchEntry>,
) -> Vec<MonsterProgressionGroup> {
    let mut buckets: BTreeMap<(MonsterChassisKind, String), (String, Vec<RaceBranchEntry>)> =
        BTreeMap::new();
    for entry in entries {
        let Some(ref prog) = entry.progression_ref else {
            continue;
        };
        let key = (prog.chassis, prog.species_id.trim().to_ascii_lowercase());
        let bucket = buckets
            .entry(key)
            .or_insert_with(|| (prog.species_id.clone(), Vec::new()));
        bucket.1.push(entry.clone());
    }

    let mut groups = Vec::with_capacity(buckets.len());
    for ((chassis, _), (species_id, mut tiers)) in buckets {
        tiers.sort_by(|left, right| {
            let l_idx = left
                .progression_ref
                .as_ref()
                .map_or(u32::MAX, |p| p.tier_index);
            let r_idx = right
                .progression_ref
                .as_ref()
                .map_or(u32::MAX, |p| p.tier_index);
            l_idx
                .cmp(&r_idx)
                .then_with(|| {
                    left.name
                        .to_ascii_lowercase()
                        .cmp(&right.name.to_ascii_lowercase())
                })
                .then_with(|| left.race_id.cmp(&right.race_id))
        });

        let species_family = tiers
            .first()
            .map(|t| t.species_family.clone())
            .unwrap_or_default();
        let display_name = derive_progression_display_name(&species_id, &species_family, &tiers);
        let first_tier_label = tiers
            .first()
            .and_then(|t| t.progression_ref.as_ref().map(|p| p.tier_label.clone()))
            .unwrap_or_default();
        let last_tier_label = tiers
            .last()
            .and_then(|t| t.progression_ref.as_ref().map(|p| p.tier_label.clone()))
            .unwrap_or_default();
        let min_racial_hd = tiers.iter().map(|t| t.racial_hd).min().unwrap_or(0);
        let max_racial_hd = tiers.iter().map(|t| t.racial_hd).max().unwrap_or(0);
        let tier_count = tiers.len();

        groups.push(MonsterProgressionGroup {
            chassis,
            species_id,
            display_name,
            species_family,
            tier_count,
            first_tier_label,
            last_tier_label,
            min_racial_hd,
            max_racial_hd,
            tiers,
        });
    }
    groups.sort_by(|left, right| {
        left.display_name
            .to_ascii_lowercase()
            .cmp(&right.display_name.to_ascii_lowercase())
            .then_with(|| left.chassis.cmp(&right.chassis))
            .then_with(|| left.species_id.cmp(&right.species_id))
    });
    groups
}

fn derive_progression_display_name(
    species_id: &str,
    species_family: &str,
    tiers: &[RaceBranchEntry],
) -> String {
    for sep in [", ", " ("] {
        let prefixes: Vec<&str> = tiers
            .iter()
            .filter_map(|t| t.name.split_once(sep).map(|(head, _)| head.trim()))
            .filter(|head| !head.is_empty())
            .collect();
        if prefixes.len() == tiers.len() {
            if let Some(&first) = prefixes.first() {
                if prefixes.iter().all(|p| p.eq_ignore_ascii_case(first)) {
                    return first.to_string();
                }
            }
        }
    }
    let trimmed_family = species_family.trim();
    if !trimmed_family.is_empty() && trimmed_family.eq_ignore_ascii_case(species_id.trim()) {
        return trimmed_family.to_string();
    }
    species_id
        .split(['_', '-', ' '])
        .filter(|part| !part.is_empty())
        .map(|part| {
            let mut chars = part.chars();
            match chars.next() {
                Some(first) => format!("{}{}", first.to_ascii_uppercase(), chars.as_str()),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Resolved Alternate Racial Trait metadata included in [`RacialArtStackPreview`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RacialArtEntry {
    pub id: String,
    pub name: String,
    pub replaces: Vec<SlotPath>,
    pub summary: String,
}

/// One active racial trait present on the resolved `traits.*` [`pcgen_core::slot_algebra::SlotTree`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResolvedRacialTrait {
    pub slot: SlotPath,
    pub id: String,
    pub name: String,
    pub summary: String,
    pub from_art: bool,
}

/// Exact collision entry when two Alternate Racial Traits touch the same `traits.*` slot.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RacialArtConflictDetail {
    pub path: SlotPath,
    pub reason: String,
    pub arts: Vec<String>,
}

/// Non-mutating result of composing a race's Alternate Racial Traits via `SlotTree ⊗`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RacialArtStackPreview {
    pub race_id: String,
    pub race_name: String,
    pub selected_arts: Vec<RacialArtEntry>,
    pub compatible: bool,
    pub replaced_slots: Vec<SlotPath>,
    pub final_traits: Vec<ResolvedRacialTrait>,
    pub conflicts: Vec<RacialArtConflictDetail>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conflict_error: Option<SlotConflictError>,
}

impl RacialArtStackPreview {
    /// Human-readable commutative ART stack expression (e.g. `"Focused Study ⊗ Silver Tongued"`).
    pub fn stack_expression(&self) -> String {
        self.selected_arts
            .iter()
            .map(|art| art.name.as_str())
            .collect::<Vec<_>>()
            .join(" ⊗ ")
    }
}

/// Non-mutating summary of resolving `Race ▷ ART_patches ▷ Inherited* ▷ Acquired* ▷ RuleLens`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CreatureBodyPreview {
    pub body: CreatureBody,
    pub creature_type: String,
    pub subtypes: Vec<String>,
    pub augmented_subtypes: Vec<String>,
    pub counts_as: Vec<String>,
    pub nonabilities: Vec<String>,
    pub hp_ability_override: Option<String>,
    pub fort_ability_override: Option<String>,
    pub concentration_ability_override: Option<String>,
    pub cost_model: TemplateCostModel,
    pub level_adjustment: Option<i32>,
    pub cr_adjustment: Option<i32>,
    pub cr_formula_hints: Vec<String>,
    pub art_preview: RacialArtStackPreview,
    pub applied_templates: Vec<AppliedTemplateRecord>,
}

/// Group all races in `pack` into a deterministic 2-level species-family tree.
///
/// Playable character lineages (`branch_axis.is_character_lineage()` and
/// `playability == RacePlayability::Playable`) populate `playable_families`.
/// `MonsterAgeTier` (e.g. true dragon age rows), `PrebakedTemplate` (e.g.
/// skeleton/zombie rows), and non-playable/cohort-only races are isolated into
/// `non_playable_families`, which is populated only when `include_non_playable`
/// is `true` while counts are always reported.
pub fn group_races_by_family(
    pack: &CompiledRulePack,
    include_non_playable: bool,
) -> RaceFamilyTree {
    let mut playable_entries = Vec::new();
    let mut non_playable_entries = Vec::new();
    let mut monster_age_tier_count = 0usize;
    let mut prebaked_template_count = 0usize;
    let mut advanced_variant_count = 0usize;

    for (key, race) in &pack.races {
        match race.branch_axis {
            RaceBranchAxis::MonsterAgeTier => monster_age_tier_count += 1,
            RaceBranchAxis::PrebakedTemplate => prebaked_template_count += 1,
            RaceBranchAxis::AdvancedVariant => advanced_variant_count += 1,
            _ => {}
        }
        let entry = build_branch_entry(key, race);
        if is_playable_character_lineage(race) {
            playable_entries.push(entry);
        } else {
            non_playable_entries.push(entry);
        }
    }

    let playable_race_count = playable_entries.len();
    let non_playable_race_count = non_playable_entries.len();
    let playable_families = fold_family_groups(playable_entries);
    let non_playable_families = if include_non_playable {
        fold_family_groups(non_playable_entries)
    } else {
        Vec::new()
    };

    RaceFamilyTree {
        playable_families,
        non_playable_families,
        playable_race_count,
        non_playable_race_count,
        monster_age_tier_count,
        prebaked_template_count,
        advanced_variant_count,
    }
}

/// True when `race` belongs to the default playable character lineage picker
/// rather than a monster age tier, prebaked template, or non-playable statblock.
pub fn is_playable_character_lineage(race: &RaceDefinition) -> bool {
    race.branch_axis.is_character_lineage() && race.playability == RacePlayability::Playable
}

/// Pure preview of applying `art_ids` onto `race_id`'s racial `SlotTree` using
/// strict commutative `compose_racial_patches_strict` (`⊗`).
pub fn preview_racial_art_stack(
    pack: &CompiledRulePack,
    race_id: &str,
    art_ids: &[String],
) -> Result<RacialArtStackPreview, BuilderError> {
    let canonical_id = canonical_race(pack, race_id)
        .ok_or_else(|| BuilderError::UnknownRace(race_id.to_string()))?;
    let race = pack
        .races
        .get(&canonical_id)
        .ok_or_else(|| BuilderError::UnknownRace(race_id.to_string()))?;
    let selected_arts = resolve_art_entries(race, art_ids)?;
    let selected_ids: Vec<String> = selected_arts.iter().map(|entry| entry.id.clone()).collect();
    let patches = resolve_race_art_patches(race, &selected_ids)?;
    let base_tree = build_race_slot_tree(race);
    let replaced_slots = collect_replaced_slots(&selected_arts);
    let art_id_set: BTreeSet<String> = selected_arts
        .iter()
        .map(|entry| entry.id.to_ascii_lowercase())
        .collect();

    match compose_racial_patches_strict(&base_tree, &patches) {
        Ok(resolved_tree) => Ok(RacialArtStackPreview {
            race_id: canonical_id,
            race_name: race.name.clone(),
            selected_arts,
            compatible: true,
            replaced_slots,
            final_traits: extract_resolved_traits(&resolved_tree, &art_id_set),
            conflicts: Vec::new(),
            conflict_error: None,
        }),
        Err(slot_err) => {
            let conflicts = slot_err
                .conflicts
                .iter()
                .map(|conflict| RacialArtConflictDetail {
                    path: conflict.path.clone(),
                    reason: conflict.reason.to_string(),
                    arts: conflict.involved_sources.iter().cloned().collect(),
                })
                .collect();
            Ok(RacialArtStackPreview {
                race_id: canonical_id,
                race_name: race.name.clone(),
                selected_arts,
                compatible: false,
                replaced_slots,
                final_traits: extract_resolved_traits(&base_tree, &BTreeSet::new()),
                conflicts,
                conflict_error: Some(slot_err),
            })
        }
    }
}

/// Strictly validate `art_ids` for `race_id`, failing closed on any unknown ART
/// or `SlotTree ⊗` collision.
pub fn validate_racial_art_stack(
    pack: &CompiledRulePack,
    race_id: &str,
    art_ids: &[String],
) -> Result<RacialArtStackPreview, BuilderError> {
    let preview = preview_racial_art_stack(pack, race_id, art_ids)?;
    if let Some(ref err) = preview.conflict_error {
        return Err(BuilderError::Core(CoreError::rule_violation(format!(
            "Alternate racial trait conflict for '{}': {err}",
            preview.race_name
        ))));
    }
    Ok(preview)
}

/// Pure preview of the unified [`CreatureBody`] pipeline:
/// `Race ▷ ART_patches ▷ Inherited* ▷ Acquired* ▷ RuleLens`.
///
/// Validates ART `⊗` compatibility, `Inherited -> Acquired` chronological
/// ordering, positive acquisition levels, and template eligibility (`requires_living`,
/// `allowed_base_types`).
pub fn preview_creature_body(
    pack: &CompiledRulePack,
    race_id: &str,
    art_ids: &[String],
    inherited_templates: &[String],
    acquired_templates: &[AcquiredTemplateStep],
    lens: &RuleLens,
) -> Result<CreatureBodyPreview, BuilderError> {
    let canonical_id = canonical_race(pack, race_id)
        .ok_or_else(|| BuilderError::UnknownRace(race_id.to_string()))?;
    let race = pack
        .races
        .get(&canonical_id)
        .ok_or_else(|| BuilderError::UnknownRace(race_id.to_string()))?;

    let art_preview = validate_racial_art_stack(pack, &canonical_id, art_ids)?;
    let canonical_art_ids: Vec<String> = art_preview
        .selected_arts
        .iter()
        .map(|entry| entry.id.clone())
        .collect();
    let art_patches = resolve_race_art_patches(race, &canonical_art_ids)?;

    let mut inherited_defs: Vec<&TemplateDefinition> = Vec::new();
    for raw_name in &race.templates {
        if let Some(id) = canonical_template(pack, raw_name) {
            if let Some(def) = pack.templates.get(&id) {
                if def.kind == TemplateKind::Inherited {
                    inherited_defs.push(def);
                }
            }
        }
    }
    for raw_name in inherited_templates {
        let trimmed = raw_name.trim();
        if trimmed.is_empty() {
            continue;
        }
        let tmpl_id = canonical_template(pack, trimmed)
            .ok_or_else(|| BuilderError::UnknownTemplate(raw_name.clone()))?;
        let def = pack
            .templates
            .get(&tmpl_id)
            .ok_or_else(|| BuilderError::UnknownTemplate(raw_name.clone()))?;
        if def.kind != TemplateKind::Inherited {
            return Err(BuilderError::Core(CoreError::rule_violation(format!(
                "Template '{}' is an acquired template and must be scheduled in acquired templates after inherited templates",
                def.name
            ))));
        }
        inherited_defs.push(def);
    }

    let mut acquired_defs: Vec<(&TemplateDefinition, u32)> = Vec::new();
    for step in acquired_templates {
        if step.acquired_at_level == 0 {
            return Err(BuilderError::InvalidLevel(0));
        }
        let tmpl_id = canonical_template(pack, &step.template_id)
            .ok_or_else(|| BuilderError::UnknownTemplate(step.template_id.clone()))?;
        let def = pack
            .templates
            .get(&tmpl_id)
            .ok_or_else(|| BuilderError::UnknownTemplate(step.template_id.clone()))?;
        if def.kind != TemplateKind::Acquired {
            return Err(BuilderError::Core(CoreError::rule_violation(format!(
                "Inherited template '{}' cannot be applied as an acquired template at level {}",
                def.name, step.acquired_at_level
            ))));
        }
        acquired_defs.push((def, step.acquired_at_level));
    }

    let body = resolve_creature_body(race, &inherited_defs, &acquired_defs, &art_patches, lens)?;
    Ok(CreatureBodyPreview {
        creature_type: body.creature_type.clone(),
        subtypes: body.subtypes.clone(),
        augmented_subtypes: body.augmented_subtypes.clone(),
        counts_as: body.counts_as.iter().cloned().collect(),
        nonabilities: body.nonabilities.iter().cloned().collect(),
        hp_ability_override: body.hp_ability_override.clone(),
        fort_ability_override: body.fort_ability_override.clone(),
        concentration_ability_override: body.concentration_ability_override.clone(),
        cost_model: body.cost_model,
        level_adjustment: body.level_adjustment,
        cr_adjustment: body.cr_adjustment,
        cr_formula_hints: body.cr_formula_hints.clone(),
        applied_templates: body.applied_templates.clone(),
        art_preview,
        body,
    })
}

/// Parse `<TEMPLATE_ID>@<LEVEL>` (e.g. `"Lich@11"`) into an [`AcquiredTemplateStep`].
pub fn parse_acquired_template_spec(spec: &str) -> Result<AcquiredTemplateStep, BuilderError> {
    let trimmed = spec.trim();
    let Some((raw_id, raw_level)) = trimmed.rsplit_once('@') else {
        return Err(BuilderError::Core(CoreError::invalid_input(format!(
            "acquired template '{spec}' must use '<TEMPLATE_ID>@<LEVEL>' format (e.g. 'Lich@11')"
        ))));
    };
    let template_id = raw_id.trim();
    if template_id.is_empty() {
        return Err(BuilderError::Core(CoreError::invalid_input(format!(
            "acquired template '{spec}' is missing a template identifier before '@'"
        ))));
    }
    let acquired_at_level = raw_level.trim().parse::<u32>().map_err(|_| {
        BuilderError::Core(CoreError::invalid_input(format!(
            "acquired template '{spec}' has invalid level '{raw_level}' (expected positive integer)"
        )))
    })?;
    if acquired_at_level == 0 {
        return Err(BuilderError::InvalidLevel(0));
    }
    Ok(AcquiredTemplateStep {
        template_id: template_id.to_string(),
        acquired_at_level,
    })
}

/// Resolve canonical ART IDs and validate `SlotTree ⊗` compatibility for `race_id`.
pub(super) fn resolve_and_validate_arts(
    pack: &CompiledRulePack,
    race_id: &str,
    requested: &[String],
) -> Result<Vec<String>, BuilderError> {
    if requested.is_empty() {
        return Ok(Vec::new());
    }
    let preview = validate_racial_art_stack(pack, race_id, requested)?;
    Ok(preview
        .selected_arts
        .into_iter()
        .map(|entry| entry.id)
        .collect())
}

/// Resolve canonical acquired-template steps, enforcing positive levels `<= max_level`
/// and `TemplateKind::Acquired`.
pub(super) fn resolve_acquired_templates(
    pack: &CompiledRulePack,
    requested: &[AcquiredTemplateStep],
    max_level: u32,
) -> Result<Vec<AcquiredTemplateStep>, BuilderError> {
    let mut resolved = Vec::with_capacity(requested.len());
    for step in requested {
        if step.acquired_at_level == 0 || step.acquired_at_level > max_level {
            return Err(BuilderError::InvalidLevel(step.acquired_at_level));
        }
        let tmpl_id = canonical_template(pack, &step.template_id)
            .ok_or_else(|| BuilderError::UnknownTemplate(step.template_id.clone()))?;
        let def = pack
            .templates
            .get(&tmpl_id)
            .ok_or_else(|| BuilderError::UnknownTemplate(step.template_id.clone()))?;
        if def.kind != TemplateKind::Acquired {
            return Err(BuilderError::Core(CoreError::rule_violation(format!(
                "Inherited template '{}' cannot be applied as an acquired template at level {}",
                def.name, step.acquired_at_level
            ))));
        }
        resolved.push(AcquiredTemplateStep {
            template_id: tmpl_id,
            acquired_at_level: step.acquired_at_level,
        });
    }
    resolved.sort_by(|left, right| {
        left.acquired_at_level
            .cmp(&right.acquired_at_level)
            .then_with(|| left.template_id.cmp(&right.template_id))
    });
    Ok(resolved)
}

/// Validate a draft's full `CreatureBody` pipeline (ARTs, `Inherited -> Acquired`
/// ordering, acquired-level bounds, and template eligibility) against `pack`.
pub fn validate_draft_creature_body(
    pack: &CompiledRulePack,
    draft: &CharacterDraft,
) -> Result<CreatureBody, BuilderError> {
    let canonical_id = canonical_race(pack, &draft.race_id)
        .ok_or_else(|| BuilderError::UnknownRace(draft.race_id.clone()))?;
    let race = pack
        .races
        .get(&canonical_id)
        .ok_or_else(|| BuilderError::UnknownRace(draft.race_id.clone()))?;
    let art_preview = validate_racial_art_stack(pack, &canonical_id, &draft.racial_trait_patches)?;
    let art_ids: Vec<String> = art_preview
        .selected_arts
        .iter()
        .map(|entry| entry.id.clone())
        .collect();
    let art_patches = resolve_race_art_patches(race, &art_ids)?;

    let max_level = draft.total_level().max(1);
    let mut ordered: Vec<(&TemplateDefinition, Option<u32>)> = Vec::new();
    for raw_name in &race.templates {
        if let Some(id) = canonical_template(pack, raw_name) {
            if let Some(def) = pack.templates.get(&id) {
                ordered.push((def, None));
            }
        }
    }
    for raw_name in &draft.templates {
        let tmpl_id = canonical_template(pack, raw_name)
            .ok_or_else(|| BuilderError::UnknownTemplate(raw_name.clone()))?;
        let def = pack
            .templates
            .get(&tmpl_id)
            .ok_or_else(|| BuilderError::UnknownTemplate(raw_name.clone()))?;
        ordered.push((def, None));
    }
    for step in &draft.acquired_templates {
        if step.acquired_at_level == 0 || step.acquired_at_level > max_level {
            return Err(BuilderError::InvalidLevel(step.acquired_at_level));
        }
        let tmpl_id = canonical_template(pack, &step.template_id)
            .ok_or_else(|| BuilderError::UnknownTemplate(step.template_id.clone()))?;
        let def = pack
            .templates
            .get(&tmpl_id)
            .ok_or_else(|| BuilderError::UnknownTemplate(step.template_id.clone()))?;
        ordered.push((def, Some(step.acquired_at_level)));
    }

    let (inherited, acquired) = partition_ordered_templates(&ordered)?;
    let lens = effective_draft_rule_lens(pack, draft);
    Ok(resolve_creature_body(
        race,
        &inherited,
        &acquired,
        &art_patches,
        &lens,
    )?)
}

/// Resolve the active [`RuleLens`] for `draft` against `pack` (honoring `active_lens_id`
/// and optional per-character `horizon_lens` override).
pub fn effective_draft_rule_lens(pack: &CompiledRulePack, draft: &CharacterDraft) -> RuleLens {
    let mut lens = draft
        .active_lens_id
        .as_ref()
        .and_then(|id| pack.rule_lenses.get(id))
        .cloned()
        .unwrap_or_else(|| pack.active_rule_lens().clone());
    if let Some(ref horizon) = draft.horizon_lens {
        lens.horizon = horizon.clone();
    }
    lens
}

fn build_branch_entry(key: &str, race: &RaceDefinition) -> RaceBranchEntry {
    let display_name = if race.display_name.trim().is_empty() {
        race.name.clone()
    } else {
        race.display_name.clone()
    };
    let mut counts_set = BTreeSet::new();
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

    RaceBranchEntry {
        race_id: key.to_string(),
        name: race.name.clone(),
        display_name,
        species_family: race.effective_species_family().to_string(),
        branch_axis: race.branch_axis,
        playability: race.playability,
        level_adjustment: race.level_adjustment,
        racial_hd: race.racial_hd,
        size: race.size.clone(),
        counts_as: counts_set.into_iter().collect(),
        art_count: race.alternate_racial_traits.len(),
        progression_ref: race.progression_ref.clone(),
    }
}

fn branch_entry_sort_key(
    entry: &RaceBranchEntry,
) -> (
    RaceBranchAxis,
    bool,
    Option<MonsterChassisKind>,
    String,
    u32,
    String,
    String,
) {
    match &entry.progression_ref {
        Some(prog) => (
            entry.branch_axis,
            false,
            Some(prog.chassis),
            prog.species_id.to_ascii_lowercase(),
            prog.tier_index,
            entry.name.to_ascii_lowercase(),
            entry.race_id.clone(),
        ),
        None => (
            entry.branch_axis,
            true,
            None,
            String::new(),
            0,
            entry.name.to_ascii_lowercase(),
            entry.race_id.clone(),
        ),
    }
}

fn fold_family_groups(entries: Vec<RaceBranchEntry>) -> Vec<RaceFamilyGroup> {
    let mut grouped: BTreeMap<String, (String, Vec<RaceBranchEntry>)> = BTreeMap::new();
    for entry in entries {
        let family_key = entry.species_family.trim().to_ascii_lowercase();
        let slot = grouped
            .entry(family_key)
            .or_insert_with(|| (entry.species_family.clone(), Vec::new()));
        if entry.branch_axis == RaceBranchAxis::Base
            && entry.name.eq_ignore_ascii_case(&entry.species_family)
        {
            slot.0 = entry.name.clone();
        }
        slot.1.push(entry);
    }

    let mut families = Vec::with_capacity(grouped.len());
    for (_, (family, mut members)) in grouped {
        members.sort_by_key(branch_entry_sort_key);

        let base_idx = members
            .iter()
            .position(|entry| {
                entry.branch_axis == RaceBranchAxis::Base
                    && entry.name.eq_ignore_ascii_case(&family)
            })
            .or_else(|| {
                members
                    .iter()
                    .position(|entry| entry.branch_axis == RaceBranchAxis::Base)
            });

        let base = base_idx.map(|idx| members.remove(idx));
        families.push(RaceFamilyGroup {
            family,
            base,
            branches: members,
        });
    }
    families
}

fn resolve_art_entries(
    race: &RaceDefinition,
    art_ids: &[String],
) -> Result<Vec<RacialArtEntry>, BuilderError> {
    let mut entries = Vec::new();
    let mut seen = BTreeSet::new();
    for raw_id in art_ids {
        let needle = raw_id.trim();
        if needle.is_empty() {
            continue;
        }
        let art = race
            .alternate_racial_traits
            .iter()
            .find(|candidate| {
                candidate.id.eq_ignore_ascii_case(needle)
                    || candidate.name.eq_ignore_ascii_case(needle)
            })
            .ok_or_else(|| {
                BuilderError::Core(CoreError::invalid_input(format!(
                    "Unknown alternate racial trait '{}' for race '{}'",
                    raw_id, race.name
                )))
            })?;
        if !seen.insert(art.id.to_ascii_lowercase()) {
            continue;
        }
        entries.push(RacialArtEntry {
            id: art.id.clone(),
            name: art.name.clone(),
            replaces: art.replaces.clone(),
            summary: art.summary.clone(),
        });
    }
    Ok(entries)
}

fn collect_replaced_slots(selected_arts: &[RacialArtEntry]) -> Vec<SlotPath> {
    let mut slots = BTreeSet::new();
    for art in selected_arts {
        for slot in &art.replaces {
            slots.insert(slot.clone());
        }
    }
    slots.into_iter().collect()
}

fn extract_resolved_traits(
    tree: &pcgen_core::slot_algebra::SlotTree,
    art_ids: &BTreeSet<String>,
) -> Vec<ResolvedRacialTrait> {
    let mut traits = Vec::new();
    for (slot, node) in &tree.nodes {
        if let SlotPayload::FeatureGrant(grant) = &node.payload {
            let summary = grant
                .attrs
                .get("summary")
                .and_then(|val| match val {
                    AttrValue::Text(text) => Some(text.clone()),
                    _ => None,
                })
                .unwrap_or_default();
            traits.push(ResolvedRacialTrait {
                slot: slot.clone(),
                id: grant.feature_id.clone(),
                name: grant.display_name.clone(),
                summary,
                from_art: art_ids.contains(&grant.feature_id.to_ascii_lowercase()),
            });
        }
    }
    traits
}
