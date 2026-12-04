//! Canonical encoders for core identity, vocabulary, prerequisite specs, and [`Predicate`].

use super::hasher::{canonical_enum, canonical_struct};
use crate::identity::EntityId;
use crate::rules::{
    AbilityRef, CampaignSpec, ClassSpec, DamageReductionSpec, FactSpec, ItemSpec, MovementSpec,
    Predicate, Provenance, RaceSpec, SaveSpec, SkillRequirement, SkillSpec, SpellDescriptorSpec,
    SpellSchoolSpec, SpellSchoolSubSpec, SpellTypeSpec, VisionSpec,
};
use crate::vocab::EntityCategory;

canonical_struct!(EntityId {
    ruleset,
    source,
    entity_type,
    key,
});

canonical_enum!(EntityCategory {
    unit: [
        Race,
        Class,
        ClassLevel,
        Skill,
        Spell,
        Equipment,
        EquipmentModifier,
        Ability,
        AbilityCategory,
        Feat,
        Template,
        Deity,
        Domain,
        CompanionMod,
        Kit,
        Language,
        Alignment,
        Size,
        Stat,
        Save,
        WeaponProf,
        ArmorProf,
        ShieldProf,
        DataControl,
        GlobalModifier,
        Dynamic,
        DataTable,
        BioSet,
    ],
    tuple: [Other(value)],
});

canonical_struct!(Provenance {
    source,
    line,
    rule_id,
    reason,
});

canonical_struct!(SkillRequirement {
    name,
    is_type,
    min_ranks,
});

canonical_struct!(SkillSpec { name, is_type });

canonical_struct!(SaveSpec { save, min });

canonical_enum!(ItemSpec {
    tuple: [
        Name(name),
        Types(types),
        BaseItem(name),
        WieldCategory(category),
    ],
});

canonical_struct!(VisionSpec { kind, min_distance });

canonical_enum!(ClassSpec {
    fields: [
        Class {
            class_id,
            min_level
        },
        Type {
            type_tag,
            min_level
        },
        Spellcaster { kind, min_level },
        Any { min_level },
    ],
});

canonical_enum!(AbilityRef {
    tuple: [Name(name), Type(type_tag)],
});

canonical_enum!(RaceSpec {
    tuple: [
        Name(value),
        Pattern(value),
        TypeTag(value),
        CreatureType(value),
        Subtype(value),
    ],
});

canonical_struct!(SpellTypeSpec {
    spell_type,
    min_level,
});

canonical_struct!(SpellDescriptorSpec {
    descriptor,
    min_level,
});

canonical_struct!(SpellSchoolSubSpec {
    subschool,
    min_level,
});

canonical_struct!(MovementSpec { mode, feet });

canonical_struct!(SpellSchoolSpec { school, min_level });

canonical_struct!(DamageReductionSpec { kind, min });

canonical_struct!(FactSpec { name, value });

canonical_enum!(CampaignSpec {
    tuple: [
        Key(value),
        BookType(value),
        Includes(value),
        IncludesBookType(value),
    ],
});

canonical_enum!(Predicate {
    unit: [Always, HasSpellbook],
    tuple: [All(items), Any(items), Not(inner)],
    fields: [
        Unsupported { raw },
        ActiveState { states },
        Stat { stat, min, max },
        HasEntity { entity },
        Variable { name, min, max },
        SkillRanks { specs, min_count },
        HighestClassBab { min },
        SkillTotal { specs, total },
        ClassSkill { specs, min_count },
        Alignment { allowed },
        DeityAlignment { allowed },
        CharacterLevel { min, max },
        CharacterClassLevel { min, max },
        TotalBab { min },
        BaseSave { save, min },
        Check {
            base,
            specs,
            min_count
        },
        HasTag { tag },
        SizeAtLeast { size },
        SizeAtMost { size },
        Item { specs, min_count },
        ReachAtLeast { feet },
        ReachAtMost { feet },
        LegsAtLeast { count },
        LegsAtMost { count },
        RuleEnabled { rule },
        AtLeast { n, items },
        RaceType { type_tag },
        SpellResistance { min, max },
        Vision { specs, min_count },
        Gender { prefix },
        Region { prefix },
        ClassRequirement { specs, min_count },
        AbilityRequirement {
            category,
            wanted,
            excluded,
            min_count
        },
        RaceMatches { specs, min_count },
        AgeCategory { category },
        SpellcastingLevel { level, scope },
        SpellType { specs, count },
        SpellDescriptor { specs, count },
        SpellSchoolSub { specs, count },
        HasSpellType { spell_type },
        CastingTypeIs { prepared },
        TemplateCount { names, min_count },
        HandsAtLeast { count },
        HandsAtMost { count },
        MovementAtLeast { mode, feet },
        MovementCount { min_count, specs },
        Equipped {
            slot,
            values,
            specs,
            min_count
        },
        WeaponProf { names },
        Wield { categories },
        Domain { names },
        Deity { names, min_count },
        HitDice { min, max },
        VariableCompare {
            left,
            right,
            greater,
            strict
        },
        VariableEquals {
            left,
            right,
            equals
        },
        ArmorType { types },
        ArmorProf { categories },
        ShieldProf { categories },
        KnownSpell { names },
        SpellSchoolLevel { entries },
        SpellSchool { specs, count },
        DamageReduction { specs, min_count },
        Fact {
            location,
            specs,
            min_count
        },
        SpecialAbility {
            prefixes,
            min_count
        },
        CharacterType { types, min_count },
        Campaign { specs, min_count },
        Subclass { names },
        Language { names },
    ],
});
