//! Exhaustive canonical fingerprint encoders for `creature_body.rs` and
//! structured race/template ancestry and transform definitions.
//!
//! Zero `Debug` formatting is used anywhere in this module. Every struct
//! is destructured exhaustively and every enum is matched exhaustively so adding
//! any field or variant triggers a compile error until hashed.

use super::hasher::{canonical_enum, canonical_struct, CanonicalHash, FingerprintHasher};
use crate::creature_body::{
    AbilityRule, AcquiredTemplateStep, AlternateRacialTrait, AppliedTemplateRecord, CreatureBody,
    HitDieTransform, MovementTransform, RaceBranchAxis, RacialTraitSlot, SizeTransform,
    TemplateCostModel, TemplateTransform,
};
use crate::domain::{RaceDefinition, TemplateDefinition, TemplateKind};
use crate::monster_progression::{MonsterChassisKind, MonsterProgressionRef};

canonical_enum!(RaceBranchAxis {
    Base,
    Subrace,
    Heritage,
    Environmental,
    Elemental,
    Dragonblood,
    LesserVariant,
    MonsterAgeTier,
    PrebakedTemplate,
    AdvancedVariant,
});

canonical_enum!(MonsterChassisKind {
    TrueDragon,
    ElementalTier,
    SizeTier,
    SummonTier,
    AgeTier,
    HydraHeads,
});

canonical_struct!(MonsterProgressionRef {
    chassis,
    species_id,
    tier_index,
    tier_label,
});

canonical_struct!(RacialTraitSlot {
    slot,
    name,
    summary,
    ui_series_group,
});

canonical_struct!(AlternateRacialTrait {
    id,
    name,
    replaces,
    target_slot,
    summary,
});

canonical_enum!(AbilityRule {
    unit: [Nonability],
    tuple: [Delta(value), Floor(min)],
    fields: [FlexibleBonus { count, bonus }],
});

canonical_enum!(SizeTransform {
    unit: [Unchanged],
    tuple: [
        StepDelta(delta),
        Override(size),
        ClampMin(min_size),
        ClampMax(max_size),
    ],
});

canonical_enum!(HitDieTransform {
    unit: [Unchanged],
    tuple: [OverrideAll(die), StepRacialOnly(steps)],
    fields: [AddRacialHd { count, die }],
});

canonical_enum!(MovementTransform {
    tuple: [DeltaLand(delta)],
    fields: [
        AddMode { mode, feet },
        ScaleFromLand {
            mode,
            numerator,
            denominator,
            maneuverability,
        },
    ],
});

canonical_enum!(TemplateKind {
    Inherited,
    Acquired,
});

canonical_struct!(TemplateTransform {
    kind,
    type_rewrite,
    ability_rules,
    size_transform,
    hit_die_transform,
    movement_transforms,
    cr_formula_hint,
    requires_living,
    allowed_base_types,
});

canonical_struct!(AcquiredTemplateStep {
    template_id,
    acquired_at_level,
});

canonical_enum!(TemplateCostModel {
    LevelAdjustment,
    CrAdjustment,
});

canonical_struct!(AppliedTemplateRecord {
    template_id,
    kind,
    acquired_at_level,
    prior_creature_type,
    resulting_creature_type,
});

canonical_struct!(CreatureBody {
    race_id,
    race_name,
    species_family,
    branch_axis,
    counts_as,
    creature_type,
    subtypes,
    augmented_subtypes,
    size,
    size_rank,
    ability_deltas,
    ability_floors,
    nonabilities,
    flexible_ability_bonuses,
    racial_hd,
    racial_hit_die,
    all_hit_die_override,
    movement,
    movement_maneuverability,
    granted_vision,
    racial_slot_tree,
    applied_templates,
    hp_ability_override,
    fort_ability_override,
    concentration_ability_override,
    cost_model,
    level_adjustment,
    cr_adjustment,
    cr_formula_hints,
    progression_ref,
    natural_armor_bonus,
    space_feet,
    reach_feet,
    natural_attacks,
});

/// Hash the structured ancestry, Racial `SlotTree`, and monster progression provenance
/// metadata of a [`RaceDefinition`].
pub(super) fn write_race_ancestry(hasher: &mut FingerprintHasher, race: &RaceDefinition) {
    hasher.begin_struct("RaceAncestry");
    hasher.write_named_field("id", &race.id);
    hasher.write_named_field("species_family", &race.species_family);
    hasher.write_named_field("branch_axis", &race.branch_axis);
    hasher.write_named_field("counts_as", &race.counts_as);
    hasher.write_named_field("ability_rules", &race.ability_rules);
    hasher.write_named_field("racial_traits", &race.racial_traits);
    hasher.write_named_field("alternate_racial_traits", &race.alternate_racial_traits);
    hasher.write_named_field("progression_ref", &race.progression_ref);
    hasher.end_struct();
}

/// Hash the structured [`TemplateTransform`] metadata of a [`TemplateDefinition`].
pub(super) fn write_template_transform_def(
    hasher: &mut FingerprintHasher,
    template: &TemplateDefinition,
) {
    hasher.begin_struct("TemplateTransformDef");
    hasher.write_named_field("id", &template.id);
    hasher.write_named_field("kind", &template.kind);
    hasher.write_named_field("type_rewrite", &template.type_rewrite);
    hasher.write_named_field("ability_rules", &template.ability_rules);
    hasher.write_named_field("size_transform", &template.size_transform);
    hasher.write_named_field("hit_die_transform", &template.hit_die_transform);
    hasher.write_named_field("movement_transforms", &template.movement_transforms);
    hasher.write_named_field("cr_formula_hint", &template.cr_formula_hint);
    hasher.write_named_field("requires_living", &template.requires_living);
    hasher.write_named_field("allowed_base_types", &template.allowed_base_types);
    hasher.end_struct();
}

/// Deterministic, `Debug`-free canonical fingerprint of a resolved [`CreatureBody`].
pub fn creature_body_fingerprint(body: &CreatureBody) -> String {
    let mut hasher = FingerprintHasher::new();
    hasher.write_tag("pcgen-rust/creature-body");
    body.canonical_hash(&mut hasher);
    hasher.finish()
}

/// Deterministic, `Debug`-free canonical fingerprint of a [`TemplateTransform`].
pub fn template_transform_fingerprint(transform: &TemplateTransform) -> String {
    let mut hasher = FingerprintHasher::new();
    hasher.write_tag("pcgen-rust/template-transform");
    transform.canonical_hash(&mut hasher);
    hasher.finish()
}

/// Deterministic, `Debug`-free canonical fingerprint of a race's structured ancestry,
/// alternate racial traits, and parametric monster progression provenance.
pub fn race_ancestry_fingerprint(race: &RaceDefinition) -> String {
    let mut hasher = FingerprintHasher::new();
    hasher.write_tag("pcgen-rust/race-ancestry");
    write_race_ancestry(&mut hasher, race);
    hasher.finish()
}

/// Deterministic, `Debug`-free canonical fingerprint of a [`MonsterProgressionRef`].
pub fn monster_progression_ref_fingerprint(progression_ref: &MonsterProgressionRef) -> String {
    let mut hasher = FingerprintHasher::new();
    hasher.write_tag("pcgen-rust/monster-progression-ref");
    progression_ref.canonical_hash(&mut hasher);
    hasher.finish()
}
