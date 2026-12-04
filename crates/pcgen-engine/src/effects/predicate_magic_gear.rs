//! Spellcasting, equipment, item, proficiency, domain, and language predicate evaluators.

use super::state::{fold_key, normalized, EffectState};
use crate::draft::CharacterDraft;
use pcgen_core::CastingType;
use std::collections::BTreeSet;

/// How many known spells carry one trait at or above `min_level`?
///
/// The window is the reference's own `aggregateSpellList(..., minLevel, 20)`, so
/// a spell known above 20th level would not count; that is kept rather than
/// simplified to an open-ended `>=`.
fn spell_trait_count(levels: Option<&Vec<u32>>, min_level: u32) -> u32 {
    levels
        .map(|levels| {
            levels
                .iter()
                .filter(|level| **level >= min_level && **level <= 20)
                .count() as u32
        })
        .unwrap_or(0)
}

pub(super) fn eval_spellcasting_level(level: u32, scope: &str, state: &EffectState) -> bool {
    state.max_spell_level.iter().any(|(power, maximum)| {
        *maximum >= level
            && (scope.eq_ignore_ascii_case("any")
                || scope.eq_ignore_ascii_case(&format!("{power:?}")))
    })
}

/// `PreSpellTypeTester` asks `countSpellCastTypeLevel` for the listed type
/// at the listed level and compares the answer with 1; the list's
/// sub-requirements count multiples, so the wrapper sums those counts and
/// compares them with the operand.  Each pair is therefore counted on its
/// own — two pairs naming the same type count its slots twice, which is
/// what the reference does.
pub(super) fn eval_spell_type(
    specs: &[pcgen_core::SpellTypeSpec],
    count: u32,
    state: &EffectState,
) -> bool {
    let available: u32 = specs
        .iter()
        .map(|spec| {
            state
                .spell_slots_by_type
                .iter()
                .filter(|((spell_type, level), _)| {
                    spec.spell_type.as_deref().is_none_or(|wanted| {
                        // `countSpellCastTypeLevel` treats `Any` as the
                        // wildcard and compares case-insensitively.
                        wanted.eq_ignore_ascii_case("any")
                            || wanted.eq_ignore_ascii_case(spell_type)
                    }) && *level >= spec.min_level
                })
                .map(|(_, slots)| *slots)
                .sum::<u32>()
        })
        .sum();
    available >= count.max(1)
}

/// `PreSpellDescriptorTester` counts the known spells matching its one
/// descriptor at or above the required level, and the list wrapper adds
/// those counts up before comparing with the operand.  The level window
/// is the reference's: `aggregateSpellList(..., requiredLevel, 20)`.
pub(super) fn eval_spell_descriptor(
    specs: &[pcgen_core::SpellDescriptorSpec],
    count: u32,
    state: &EffectState,
) -> bool {
    let available: u32 = specs
        .iter()
        .map(|spec| {
            spell_trait_count(
                state
                    .spell_descriptors
                    .get(&spec.descriptor.to_ascii_lowercase()),
                spec.min_level,
            )
        })
        .sum();
    available >= count.max(1)
}

/// `PreSpellSchoolSubTester` is the descriptor tester with the
/// sub-school slot of `aggregateSpellList` filled in, so the pairs sum
/// here as well.
pub(super) fn eval_spell_school_sub(
    specs: &[pcgen_core::SpellSchoolSubSpec],
    count: u32,
    state: &EffectState,
) -> bool {
    let available: u32 = specs
        .iter()
        .map(|spec| {
            spell_trait_count(
                state
                    .spell_subschools
                    .get(&spec.subschool.to_ascii_lowercase()),
                spec.min_level,
            )
        })
        .sum();
    available >= count.max(1)
}

/// `PreSpellCastTester` counts the classes whose `getSpellType` equals the
/// value, case-insensitively, and compares the count with the default
/// operand of 1 — so this is "some class has this spell type".
pub(super) fn eval_has_spell_type(spell_type: &str, state: &EffectState) -> bool {
    state
        .spell_types
        .iter()
        .any(|known| known.eq_ignore_ascii_case(spell_type.trim()))
}

pub(super) fn eval_known_spell(names: &[String], draft: &CharacterDraft) -> bool {
    names.iter().any(|name| {
        draft
            .spells
            .iter()
            .any(|spell| spell.name.eq_ignore_ascii_case(name))
    })
}

/// `PreSpellSchoolTester` fills the school slot of `aggregateSpellList`,
/// so this is the sub-school tester one field over: the pairs sum and the
/// count is a total.
pub(super) fn eval_spell_school(
    specs: &[pcgen_core::SpellSchoolSpec],
    count: u32,
    state: &EffectState,
) -> bool {
    let available: u32 = specs
        .iter()
        .map(|spec| {
            spell_trait_count(
                state.spell_schools.get(&spec.school.to_ascii_lowercase()),
                spec.min_level,
            )
        })
        .sum();
    available >= count.max(1)
}

/// The pre-`SpellSchool` shape, still read from old packs.  It never
/// stored the count, so its entries stay "all of them" — but the matching
/// is the corrected one, against the spell's `SCHOOL:`.  The old test
/// compared the school name with the spell's *name*, which no spell but a
/// handful happens to contain; preserving that would be preserving a bug.
pub(super) fn eval_spell_school_level(entries: &[(String, u32)], state: &EffectState) -> bool {
    entries.iter().all(|(school, level)| {
        spell_trait_count(
            state.spell_schools.get(&school.to_ascii_lowercase()),
            *level,
        ) > 0
    })
}

pub(super) fn eval_casting_type(prepared: bool, state: &EffectState) -> bool {
    state.class_casting.values().any(|mode| {
        if prepared {
            *mode == CastingType::Prepared
        } else {
            matches!(mode, CastingType::Spontaneous | CastingType::Innate)
        }
    })
}

/// `PreItemTester`'s name test: an exact match, or a prefix match when the pattern
/// carries a `%` wildcard — everything from the first `%` on is ignored, so
/// `Sword%` finds any sword and `%` finds the first item of any name.
fn item_name_matches(item: &str, pattern: &str) -> bool {
    let name = normalized(item);
    match pattern.find('%') {
        Some(index) => name.starts_with(&normalized(&pattern[..index])),
        None => name == normalized(pattern),
    }
}

/// Does one `PREEQUIP*` key match this item?
///
/// Both `PreEquippedTester` and `PreEquipTester` branch on the key's prefix, and
/// the branches are what the typed [`pcgen_core::ItemSpec`] keeps: `TYPE=` against
/// the item's types (all of them, dot-separated), `BASEITEM=` against its base
/// item name, `WIELDCATEGORY=` against its wield category, and anything else
/// against its name.  Names and base item names take a `%` wildcard.
fn equip_spec_matches(
    spec: &pcgen_core::ItemSpec,
    item: &str,
    state: &EffectState,
    draft: &CharacterDraft,
) -> bool {
    let lookup = normalized(item);
    match spec {
        pcgen_core::ItemSpec::Name(pattern) => item_name_matches(item, pattern),
        pcgen_core::ItemSpec::Types(types) => state.item_types.get(&lookup).is_some_and(|tags| {
            types
                .iter()
                .all(|kind| tags.iter().any(|tag| tag.eq_ignore_ascii_case(kind.trim())))
        }),
        pcgen_core::ItemSpec::BaseItem(pattern) => draft
            .equipment_base_items
            .get(&item.to_ascii_lowercase())
            .is_some_and(|base| item_name_matches(base, pattern)),
        pcgen_core::ItemSpec::WieldCategory(wanted) => state
            .item_wields
            .get(&lookup)
            .is_some_and(|wield| fold_key(wield) == fold_key(wanted)),
    }
}

/// `PreItemTester` counts, per listed entry, how many of the character's
/// possessed items match, and the list wrapper sums those counts.  A name
/// entry breaks at its first match, so it contributes at most one; a `TYPE`
/// entry has no such break and contributes every matching item.
pub(super) fn eval_item(
    specs: &[pcgen_core::ItemSpec],
    min_count: u32,
    state: &EffectState,
    draft: &CharacterDraft,
) -> bool {
    let available: u32 = specs
        .iter()
        .map(|spec| match spec {
            pcgen_core::ItemSpec::Name(pattern) => u32::from(
                draft
                    .equipment
                    .iter()
                    .any(|item| item_name_matches(item, pattern)),
            ),
            pcgen_core::ItemSpec::Types(types) => draft
                .equipment
                .iter()
                .filter(|item| {
                    let found = state.item_types.get(&normalized(item));
                    types.iter().all(|kind| {
                        found.is_some_and(|tags| {
                            tags.iter().any(|tag| tag.eq_ignore_ascii_case(kind.trim()))
                        })
                    })
                })
                .count() as u32,
            // `PreItemTester` itself has no branch for these two, so the
            // `PREITEM` lowering never emits them; they are answered the
            // way its `TYPE` branch counts, because that is the branch
            // that does not stop at the first matching item.
            pcgen_core::ItemSpec::BaseItem(_) | pcgen_core::ItemSpec::WieldCategory(_) => draft
                .equipment
                .iter()
                .filter(|item| equip_spec_matches(spec, item, state, draft))
                .count()
                as u32,
        })
        .sum();
    available >= min_count.max(1)
}

pub(super) fn eval_equipped(
    slot: &str,
    values: &[String],
    specs: &[pcgen_core::ItemSpec],
    min_count: u32,
    state: &EffectState,
    draft: &CharacterDraft,
) -> bool {
    if specs.is_empty() {
        // The loose shape, kept for packs written before the keys were
        // typed and for the `BONUS` qualifier path that still builds it.
        let matches = |item: &String, value: &str| item == value || item.contains(value);
        let in_scope = |set: &BTreeSet<String>| {
            values
                .iter()
                .any(|value| set.iter().any(|item| matches(item, value)))
        };
        // The hand slots are a partition, as the reference's locations
        // are: a two-handed weapon is `EQUIPPED_BOTH` and is *not* in the
        // primary or secondary hand, so `PREEQUIPPRIMARY` does not match a
        // greatsword.  The old `primary | both` union made it match one.
        return match slot {
            "primary" => in_scope(&state.equipped_primary),
            "secondary" => in_scope(&state.equipped_secondary),
            "both" => in_scope(&state.equipped_both),
            "two_hands" => in_scope(&state.equipped_two_hands),
            _ => in_scope(&state.equipment_values),
        };
    }
    let in_slot = |item: &String| {
        let key = normalized(item);
        // The hand slots are a partition, as the reference's locations
        // are: a two-handed weapon is `EQUIPPED_BOTH`, not a primary or
        // secondary one.  The union this used to be made a greatsword
        // answer `PREEQUIPPRIMARY` — invisible until `TYPE=` keys started
        // matching, because a name key only ever matched its own item.
        match slot {
            "primary" => state.equipped_primary.contains(&key),
            "secondary" => state.equipped_secondary.contains(&key),
            "both" => state.equipped_both.contains(&key),
            "two_hands" => state.equipped_two_hands.contains(&key),
            _ => true,
        }
    };
    // One count per key, as the reference's list wrapper counts one per
    // sub-requirement: `PREEQUIP:2,Chain,Sword` needs both keys to match
    // and `PREEQUIP:2,Chain` can never be satisfied.
    let matched = specs
        .iter()
        .filter(|spec| {
            draft
                .equipment
                .iter()
                .any(|item| in_slot(item) && equip_spec_matches(spec, item, state, draft))
        })
        .count() as u32;
    matched >= min_count
}

pub(super) fn eval_weapon_prof(names: &[String], state: &EffectState) -> bool {
    names.iter().any(|name| {
        state
            .weapon_proficiencies
            .iter()
            .any(|prof| prof == name || prof.contains(name))
    })
}

pub(super) fn eval_wield(categories: &[String], state: &EffectState) -> bool {
    categories.iter().any(|category| {
        state
            .equipment_values
            .iter()
            .any(|item| item == category || item.contains(category))
    })
}

pub(super) fn eval_equipment_substring(needles: &[String], state: &EffectState) -> bool {
    needles.iter().any(|needle| {
        state
            .equipment_values
            .iter()
            .any(|item| item.contains(needle))
    })
}

pub(super) fn eval_domain(names: &[String], state: &EffectState) -> bool {
    names.iter().any(|name| {
        let wanted = normalized(name);
        state
            .domains
            .iter()
            .any(|domain| domain == &wanted || domain.contains(&wanted))
    })
}

pub(super) fn eval_language(names: &[String], state: &EffectState) -> bool {
    names.iter().any(|name| {
        state
            .languages
            .iter()
            .any(|language| language == &normalized(name))
    })
}
