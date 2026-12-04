//! Canonical encoders for [`ClassMagic`] and class-feature magic metadata types.

use super::hasher::{canonical_enum, canonical_struct};
use crate::build::{CoverageState, FeatureCoverage};
use crate::domain::SpellPowerType;
use crate::magic::{
    ArmorWeight, ArmoredCasting, BonusFeatGrant, BreathRule, ClassAbilityClassification,
    ClassAbilityKind, ClassChoiceOption, ClassChoiceRule, ClassMagic, DailyUseTier,
    DescriptorBonus, DetectionFeature, DomainAccess, Energy, FeatureFormula, FeatureLevel,
    FeatureResolution, LearningRule, LimitedSpellFeature, ListAccess, MetamagicCost,
    MetamagicFeature, MetamagicMode, ProficiencyGrant, SaveKind, SchoolChoice, ShieldWeight,
    SpellRule, SuddenGrant, TurningModeRule, VitalityEnergy, WingsFeature,
};
use crate::necromancy::DiseaseRule;
use crate::tactics::ChallengeMode;

canonical_enum!(SpellRule {
    Heighten,
    Earth,
    Versatile,
    Sanctum,
    Persistent,
    Extend,
    Enlarge,
    DivineMetamagic,
    Empower,
    Maximize,
    Silent,
    Still,
    Quicken,
    Widen,
});

canonical_struct!(MetamagicCost {
    slot_increase,
    casting_only,
});

canonical_struct!(DiseaseRule {
    name,
    dc,
    damage,
    blindness,
    drain,
});

canonical_enum!(Energy {
    Acid,
    Cold,
    Electricity,
    Fire,
    Sonic,
});

canonical_struct!(BreathRule { energy, cone });

canonical_struct!(ClassChoiceOption {
    breath,
    value,
    alignments,
    class_skills,
});

canonical_struct!(ClassChoiceRule {
    key,
    label,
    at_level,
    options,
});

canonical_enum!(CoverageState {
    Recorded,
    Implemented,
    Partial,
    NotImplemented,
    NotAssessed,
});

canonical_struct!(FeatureCoverage {
    data,
    qualification,
    execution,
    note,
});

canonical_struct!(FeatureLevel {
    coverage,
    level,
    name,
    summary,
});

canonical_enum!(ArmorWeight {
    None,
    Light,
    Medium,
    Heavy,
});

canonical_enum!(ShieldWeight {
    None,
    Buckler,
    Light,
    Heavy,
    Tower,
});

canonical_struct!(ProficiencyGrant {
    level,
    weapon_groups,
    weapons,
    armor,
    shields,
});

canonical_struct!(LearningRule {
    levels,
    lists,
    schools,
});

canonical_enum!(ClassAbilityKind {
    Extraordinary,
    Supernatural,
    SpellLike,
    PsiLike,
});

canonical_struct!(ClassAbilityClassification { kind, source });

canonical_enum!(ChallengeMode {
    Fighting,
    Mettle,
    Daunting,
});

canonical_enum!(VitalityEnergy {
    Positive,
    Negative,
    Healing,
    LivingHealing,
});

canonical_enum!(SaveKind {
    None,
    Fortitude,
    Reflex,
    Will,
});

canonical_enum!(FeatureResolution {
    unit: [BreathWeapon, QuickCast, SurpriseFeint, Rage],
    fields: [
        KnightChallenge { mode },
        Vitality {
            energy,
            self_only,
            touch,
            radius_feet,
            dice_sides,
            save,
            points,
            cap_half
        },
        FearAura { radius_feet },
    ],
});

canonical_struct!(FeatureFormula {
    classification,
    at_level,
    name,
    values,
    daily_uses,
    resolution,
});

canonical_struct!(BonusFeatGrant { level, feat });

canonical_struct!(SuddenGrant { level, feat, rule });

canonical_struct!(DailyUseTier { level, uses });

canonical_struct!(LimitedSpellFeature {
    spell,
    spell_level,
    period,
    tiers,
});

canonical_struct!(DomainAccess {
    level,
    domain,
    spells,
});

canonical_struct!(ArmoredCasting {
    light_from_level,
    medium_from_level,
    light_shield,
    heavy_shield_from_level,
});

canonical_struct!(WingsFeature {
    at_level,
    speed_feet,
    minutes_per_level,
    maneuverability,
});

canonical_struct!(DetectionFeature {
    at_level,
    spell,
    spell_level,
});

canonical_struct!(DescriptorBonus {
    at_level,
    descriptor,
    caster_level,
});

canonical_enum!(MetamagicMode {
    Cooperative,
    Effect,
});

canonical_struct!(MetamagicFeature {
    mode,
    at_level,
    dc_base,
    dc_per_spell_level,
    uses_base,
    uses_ability,
    action,
    excluded,
    source,
});

canonical_struct!(SchoolChoice {
    at_level,
    choice_key,
    allowed,
});

canonical_enum!(SpellPowerType {
    Arcane,
    Divine,
    Psionic,
    Unknown,
});

canonical_struct!(ListAccess {
    schools,
    target_class,
    power,
    max_spell_level,
    at_level,
    list,
    divine_unless_on,
});

canonical_enum!(TurningModeRule { Turn, Rebuke });

canonical_struct!(ClassMagic {
    save_dc_ability,
    incarnum,
    martial,
    diseases,
    choices,
    progression,
    proficiencies,
    advanced_learning,
    prepared_entire_list,
    caster_level_formula,
    first_spell_level,
    feature_values,
    bonus_feats,
    cloaked_casting,
    sudden_grants,
    improved_metamagic,
    instant_metamagic,
    trigger_from_level,
    seize_from_level,
    snatch_from_level,
    sacred_features,
    sacred_spells,
    domains,
    edge_ability,
    armored_casting,
    wings,
    exorcism_from_level,
    detections,
    descriptor_bonuses,
    metamagic_features,
    school_choice,
    entry_forbidden_schools,
    knows_entire_list,
    list_access,
    turning_from_level,
    turning_mode,
    tapestry_from_level,
    enlarged_tapestry_level,
    entry_spells_any,
    entry_states,
    psionic,
    invocations,
    pact_binding,
    shadow_magic,
    truenaming,
});
