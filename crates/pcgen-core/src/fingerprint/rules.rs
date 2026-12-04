//! Canonical encoders for effects, modifiers, creature traits, companion mods,
//! and entity metadata.

use super::hasher::{canonical_enum, canonical_struct, CanonicalHash, FingerprintHasher};
use crate::domain::{CompanionBonus, CompanionModDefinition, CreatureTraits};
use crate::rules::{
    AddedDomain, AlternateWeaponProfile, DamageReduction, Effect, EffectAction, EffectPhase,
    EntityMetadata, Modifier, ModifierOperation, NaturalAttack, TemporaryValue,
};

/// Canonical, `Debug`-free fingerprint of a single [`CompanionModDefinition`] row.
///
/// Used by `pcgen-ir` when computing the typed definitions digest so companion
/// modifier rows never depend on Rust `Debug` formatting.
pub fn companion_mod_fingerprint(row: &CompanionModDefinition) -> String {
    let mut hasher = FingerprintHasher::new();
    hasher.write_tag("pcgen-rust/companion-mod/v1");
    row.canonical_hash(&mut hasher);
    hasher.finish()
}

canonical_enum!(EffectPhase {
    Base,
    Race,
    Class,
    Template,
    Feat,
    Ability,
    Equipment,
    Faith,
    Global,
    Final,
});

canonical_enum!(ModifierOperation {
    Add,
    Set,
    Replace,
    Min,
    Max,
    Multiply,
});

canonical_struct!(Modifier {
    target,
    operation,
    value,
    bonus_type,
    stack_key,
    condition,
    source,
});

canonical_enum!(EffectAction {
    fields: [
        Modify { modifier },
        ModifyFormula {
            target,
            expression,
            bonus_type,
            stack_key,
            condition,
            source
        },
        ModifyVariable {
            names,
            expression,
            bonus_type,
            stack_key,
            condition,
            source
        },
        Grant {
            entity,
            ignore_prerequisites
        },
        GrantByType { category, type_tag },
        GrantTag { tag },
        Choose { spec },
        GrantSpecialAbility { name },
        DeclareVariable { name, initial },
        DefineVariable { name, expression },
        SetVariable { name, value },
    ],
});

canonical_struct!(Effect {
    phase,
    condition,
    action,
    source,
});

canonical_struct!(NaturalAttack {
    name,
    count,
    damage,
    types,
    special_property,
});

canonical_struct!(DamageReduction { value, condition });

canonical_struct!(CreatureTraits {
    reach_feet,
    reach_mult,
    legs,
    face,
    subtypes,
    race_type,
    natural_attacks,
    unarmed_damage,
    unarmed_mult,
    damage_reduction,
    spell_resistance,
    challenge_rating,
    vision,
    move_clone,
    unencumbered_move,
    attack_cycle,
    region,
    subregion,
});

canonical_struct!(TemporaryValue { min, max, title });

canonical_struct!(CompanionBonus {
    target,
    formula,
    bonus_type,
    stack_key,
});

canonical_struct!(CompanionModDefinition {
    id,
    companion_type,
    master_variable,
    master_level,
    hit_dice_bonus,
    spell_resistance,
    traits,
    abilities,
    requirements,
    bonuses,
    race_names,
});

canonical_struct!(AlternateWeaponProfile {
    damage,
    crit_mult,
    crit_range,
    types,
    equipment_mods,
    base_quantity,
});

canonical_struct!(AddedDomain { domain, condition });

canonical_struct!(EntityMetadata {
    sudden_rule,
    class_magic,
    spell_rule,
    metamagic_cost,
    alternate_weapon,
    weapon_bonus,
    changed_proficiencies,
    armor_types,
    added_domains,
    prohibited_cost,
    do_not_add,
    spell_variants,
    language_bonus,
});
