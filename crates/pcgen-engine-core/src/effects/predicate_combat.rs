//! Creature, race, class, save, alignment, vision, movement, and DR predicate evaluators.

use super::bonuses::damage_reduction_value;
use super::state::{ClassTraits, EffectState};
use crate::draft::CharacterDraft;
use pcgen_core::progression::SaveKind;

/// Map a PCGen save name to its kind.  The abbreviations are what the data
/// uses in `PRECHECK`-style gates as well as the full names.
fn save_kind(name: &str) -> Option<SaveKind> {
    match name.trim().to_ascii_lowercase().as_str() {
        "fort" | "fortitude" => Some(SaveKind::Fortitude),
        "ref" | "reflex" => Some(SaveKind::Reflex),
        "will" => Some(SaveKind::Will),
        _ => None,
    }
}

pub(super) fn eval_base_save(save: &str, min: i32, state: &EffectState) -> bool {
    save_kind(save).is_some_and(|kind| state.base_saves.get(&kind).copied().unwrap_or(0) >= min)
}

/// `PreCheckTester` counts how many of the listed saves clear their
/// minimum and compares that count with the operand.
pub(super) fn eval_check(
    base: bool,
    specs: &[pcgen_core::SaveSpec],
    min_count: u32,
    state: &EffectState,
) -> bool {
    let saves = if base {
        &state.base_saves
    } else {
        &state.total_saves
    };
    let met = specs
        .iter()
        .filter(|spec| {
            save_kind(&spec.save)
                .is_some_and(|kind| saves.get(&kind).copied().unwrap_or(0) >= spec.min)
        })
        .count() as u32;
    met >= min_count.max(1)
}

/// `PreAlignTester.alignMatches` first compares the character's alignment
/// with the named one, and then has one special case: the key `Deity`
/// matches when the character's alignment equals their *deity's*.  Both
/// halves matter — every game mode also defines a real alignment whose
/// key is `Deity` (`Deity's`), so the literal comparison comes first.
pub(super) fn eval_alignment(
    allowed: &[String],
    state: &EffectState,
    draft: &CharacterDraft,
) -> bool {
    allowed.iter().any(|alignment| {
        if alignment.eq_ignore_ascii_case(&draft.alignment) {
            return true;
        }
        alignment.eq_ignore_ascii_case("Deity")
            && state
                .deity_alignment
                .as_deref()
                .is_some_and(|deity| deity.eq_ignore_ascii_case(&draft.alignment))
    })
}

pub(super) fn eval_deity_alignment(allowed: &[String], state: &EffectState) -> bool {
    state.deity_alignment.as_deref().is_some_and(|deity| {
        allowed
            .iter()
            .any(|alignment| alignment.eq_ignore_ascii_case(deity))
    })
}

/// `PreDamageReductionTester` compares the character's reduction for one
/// type with the pair's value; its sub-prerequisites are not
/// `countMultiples`, so each contributes 0 or 1 and the wrapper counts how
/// many of the listed reductions hold.
pub(super) fn eval_damage_reduction(
    specs: &[pcgen_core::DamageReductionSpec],
    min_count: u32,
    state: &EffectState,
) -> bool {
    let matched = specs
        .iter()
        .filter(|spec| damage_reduction_value(state, &spec.kind) >= spec.min)
        .count() as u32;
    matched >= min_count.max(1)
}

pub(super) fn eval_vision(
    specs: &[pcgen_core::VisionSpec],
    min_count: u32,
    state: &EffectState,
) -> bool {
    let met = specs
        .iter()
        .filter(|spec| vision_spec_holds(spec, state))
        .count() as u32;
    met >= min_count.max(1)
}

/// Does one `PREVISION` requirement hold?
///
/// A vision entry is `Kind` or `Kind (RangeVariable)`, and the distance lives in
/// that variable.  The two sides do not always spell the kind the same way — the
/// data has `VISION:Low-Light` but `PREVISION:1,Low-Light Vision=1` — so the
/// comparison ignores case, spaces and hyphens and accepts a containment either
/// way.
fn vision_spec_holds(spec: &pcgen_core::VisionSpec, state: &EffectState) -> bool {
    let fold = |value: &str| -> String {
        value
            .chars()
            .filter(|ch| ch.is_ascii_alphanumeric())
            .flat_map(char::to_lowercase)
            .collect()
    };
    let wanted = fold(&spec.kind);
    state.vision.iter().any(|entry| {
        let (kind, range) = match entry.split_once('(') {
            Some((kind, rest)) => (kind.trim(), rest.trim_end_matches(')').trim()),
            None => (entry.trim(), ""),
        };
        let kind = fold(kind);
        if kind.is_empty() || !(kind.contains(&wanted) || wanted.contains(&kind)) {
            return false;
        }
        let Some(min) = spec.min_distance else {
            return true;
        };
        // The distance is the value of the variable named in the parentheses.
        let distance = state
            .variables
            .get(range)
            .copied()
            .or_else(|| {
                state
                    .variables
                    .iter()
                    .find(|(name, _)| name.eq_ignore_ascii_case(range))
                    .map(|(_, value)| *value)
            })
            .unwrap_or(0);
        distance >= min as i32
    })
}

pub(super) fn eval_class_requirement(
    specs: &[pcgen_core::ClassSpec],
    min_count: u32,
    state: &EffectState,
    draft: &CharacterDraft,
) -> bool {
    let met = specs
        .iter()
        .filter(|spec| class_spec_holds(spec, state, draft))
        .count() as u32;
    met >= min_count.max(1)
}

/// Does one `PRECLASS` requirement hold?
///
/// `SPELLCASTER` sums the levels of every matching class, which is how PCGen
/// treats a multiclass caster: a Sorcerer 6 / Wizard 6 has twelve spellcaster
/// levels.
fn class_spec_holds(
    spec: &pcgen_core::ClassSpec,
    state: &EffectState,
    draft: &CharacterDraft,
) -> bool {
    let levels_in = |predicate: &dyn Fn(&ClassTraits) -> bool| -> u32 {
        state
            .class_traits
            .iter()
            .filter(|(_, traits)| predicate(traits))
            .map(|(id, _)| draft.level_in_class(id))
            .sum()
    };
    match spec {
        pcgen_core::ClassSpec::Class {
            class_id,
            min_level,
        } => draft.level_in_class(class_id) >= *min_level,
        pcgen_core::ClassSpec::Any { min_level } => draft.total_level() >= *min_level,
        pcgen_core::ClassSpec::Type {
            type_tag,
            min_level,
        } => {
            let wanted = type_tag.to_ascii_lowercase();
            levels_in(&|traits| traits.type_tags.contains(&wanted)) >= *min_level
        }
        pcgen_core::ClassSpec::Spellcaster { kind, min_level } => {
            let kind = kind.as_deref().map(str::to_ascii_uppercase);
            levels_in(&|traits| match kind.as_deref() {
                None => traits.is_spellcaster,
                Some("ARCANE") => {
                    matches!(traits.spell_power, pcgen_core::SpellPowerType::Arcane)
                }
                Some("DIVINE") => {
                    matches!(traits.spell_power, pcgen_core::SpellPowerType::Divine)
                }
                Some("PSIONIC") => {
                    matches!(traits.spell_power, pcgen_core::SpellPowerType::Psionic)
                }
                Some(_) => false,
            }) >= *min_level
        }
    }
}

pub(super) fn eval_race_matches(
    specs: &[pcgen_core::RaceSpec],
    min_count: u32,
    state: &EffectState,
    draft: &CharacterDraft,
) -> bool {
    let matches = specs
        .iter()
        .filter(|spec| race_spec_matches(spec, state, draft))
        .count() as u32;
    matches >= min_count.max(1)
}

/// Does one `PRERACE` value describe this character's race?
fn race_spec_matches(
    spec: &pcgen_core::RaceSpec,
    state: &EffectState,
    draft: &CharacterDraft,
) -> bool {
    let race = draft.race_id.as_str();
    let lower = |value: &str| value.trim().to_ascii_lowercase();
    match spec {
        pcgen_core::RaceSpec::Name(name) => {
            let wanted = lower(name);
            lower(race) == wanted || state.race_counts_as.contains(&wanted)
        }
        // `Elf%` is a prefix match; a bare `%` matches any race.
        pcgen_core::RaceSpec::Pattern(pattern) => {
            let prefix = lower(pattern).trim_end_matches('%').to_string();
            prefix.is_empty()
                || lower(race).starts_with(&prefix)
                || state
                    .race_counts_as
                    .iter()
                    .any(|candidate| candidate.starts_with(&prefix))
        }
        pcgen_core::RaceSpec::TypeTag(tag) => state
            .race_types
            .iter()
            .any(|candidate| candidate == &lower(tag)),
        pcgen_core::RaceSpec::CreatureType(kind) => state
            .race_creature_type
            .as_deref()
            .is_some_and(|candidate| candidate == lower(kind)),
        pcgen_core::RaceSpec::Subtype(kind) => state
            .race_subtypes
            .iter()
            .any(|candidate| candidate == &lower(kind)),
    }
}

pub(super) fn eval_movement_count(
    min_count: u32,
    specs: &[pcgen_core::MovementSpec],
    state: &EffectState,
) -> bool {
    specs
        .iter()
        .filter(|spec| {
            state
                .movement
                .get(&spec.mode)
                .is_some_and(|rate| *rate >= spec.feet)
        })
        .count() as u32
        >= min_count
}

pub(super) fn eval_subclass(names: &[String], draft: &CharacterDraft) -> bool {
    names.iter().any(|name| {
        draft
            .advancement
            .iter()
            .flat_map(|frame| frame.lanes.iter())
            .any(|lane| {
                lane.subclass
                    .as_deref()
                    .or(lane.substitution_level.as_deref())
                    .is_some_and(|subclass| subclass.eq_ignore_ascii_case(name))
            })
            || draft
                .class_subclasses
                .values()
                .any(|subclass| subclass.eq_ignore_ascii_case(name))
    })
}
