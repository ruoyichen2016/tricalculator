//! Three-valued predicate evaluation, leaf dispatch, and entity/ability/fact evaluators.

use super::bonuses::{reach_value, variable_value};
use super::predicate_combat::{
    eval_alignment, eval_base_save, eval_check, eval_class_requirement, eval_damage_reduction,
    eval_deity_alignment, eval_movement_count, eval_race_matches, eval_subclass, eval_vision,
};
use super::predicate_magic_gear::{
    eval_casting_type, eval_domain, eval_equipment_substring, eval_equipped, eval_has_spell_type,
    eval_item, eval_known_spell, eval_language, eval_spell_descriptor, eval_spell_school,
    eval_spell_school_level, eval_spell_school_sub, eval_spell_type, eval_spellcasting_level,
    eval_weapon_prof, eval_wield,
};
use super::skills::{class_skill_spec_holds, skill_requirement_holds, skill_total_ranks};
use super::state::{normalized, AbilityTraits, EffectState};
use crate::draft::CharacterDraft;
use pcgen_core::{Effect, EntityId, Predicate};

/// Three-valued conditions prevent `Not(unsupported)` from silently succeeding.
pub fn predicate_result(
    predicate: Option<&Predicate>,
    draft: &CharacterDraft,
    state: &EffectState,
) -> Option<bool> {
    let Some(predicate) = predicate else {
        return Some(true);
    };
    match predicate {
        Predicate::TotalBab { .. } if state.unresolved_derived.contains("BAB") => None,
        Predicate::SpellResistance { .. } if state.unresolved_derived.contains("SR") => None,
        Predicate::Check { base: false, .. }
            if ["CON", "DEX", "WIS"]
                .iter()
                .any(|stat| state.unresolved_variables.contains(*stat)) =>
        {
            None
        }

        Predicate::HighestClassBab { .. } if state.unresolved_derived.contains("MAX_BAB") => None,
        Predicate::BaseSave { .. } | Predicate::Check { .. }
            if state.unresolved_derived.contains("SAVES") =>
        {
            None
        }

        Predicate::Variable { name, min, max } => {
            let value = variable_value(state, name)?;
            Some(min.is_none_or(|min| value >= min) && max.is_none_or(|max| value <= max))
        }
        Predicate::VariableCompare {
            left,
            right,
            greater,
            strict,
        } => {
            let left = variable_value(state, left)?;
            let right = variable_value(state, right)?;
            Some(match (*greater, *strict) {
                (true, true) => left > right,
                (true, false) => left >= right,
                (false, true) => left < right,
                (false, false) => left <= right,
            })
        }
        Predicate::VariableEquals {
            left,
            right,
            equals,
        } => Some((variable_value(state, left)? == variable_value(state, right)?) == *equals),
        Predicate::AtLeast { n, items } => {
            let values: Vec<_> = items
                .iter()
                .map(|item| predicate_result(Some(item), draft, state))
                .collect();
            let yes = values.iter().filter(|value| **value == Some(true)).count() as u32;
            let unknown = values.iter().filter(|value| value.is_none()).count() as u32;
            if yes >= *n {
                Some(true)
            } else if yes + unknown < *n {
                Some(false)
            } else {
                None
            }
        }

        Predicate::Unsupported { .. } => None,
        Predicate::Not(inner) => predicate_result(Some(inner), draft, state).map(|value| !value),
        Predicate::All(parts) => {
            let values: Vec<_> = parts
                .iter()
                .map(|part| predicate_result(Some(part), draft, state))
                .collect();
            if values.contains(&Some(false)) {
                Some(false)
            } else if values.contains(&None) {
                None
            } else {
                Some(true)
            }
        }
        Predicate::Any(parts) => {
            let values: Vec<_> = parts
                .iter()
                .map(|part| predicate_result(Some(part), draft, state))
                .collect();
            if values.contains(&Some(true)) {
                Some(true)
            } else if values.contains(&None) {
                None
            } else {
                Some(false)
            }
        }
        _ => Some(predicate_leaf_holds(Some(predicate), draft, state)),
    }
}

pub fn predicate_holds(
    predicate: Option<&Predicate>,
    draft: &CharacterDraft,
    state: &EffectState,
) -> bool {
    predicate_result(predicate, draft, state) == Some(true)
}

pub(super) fn effect_condition_holds(
    effect: &Effect,
    draft: &CharacterDraft,
    condition_state: &EffectState,
    state: &mut EffectState,
) -> bool {
    match predicate_result(effect.condition.as_ref(), draft, condition_state) {
        Some(value) => value,
        None => {
            let domain = match &effect.action {
                pcgen_core::EffectAction::Modify { modifier } => {
                    crate::snapshot::SnapshotDomain::for_bonus_target(&modifier.target)
                }
                pcgen_core::EffectAction::ModifyFormula { target, .. } => {
                    crate::snapshot::SnapshotDomain::for_bonus_target(target)
                }
                _ => crate::snapshot::SnapshotDomain::General,
            };
            let message = format!(
                "unresolved condition {:?} at {}",
                effect.condition, effect.source.source
            );
            state.push_diagnostic(domain, message);
            false
        }
    }
}

fn predicate_leaf_holds(
    predicate: Option<&Predicate>,
    draft: &CharacterDraft,
    state: &EffectState,
) -> bool {
    let Some(predicate) = predicate else {
        return true;
    };
    match predicate {
        Predicate::Always => true,
        Predicate::Unsupported { .. } => false,
        Predicate::ActiveState { states } => eval_active_state(states, draft),
        Predicate::All(items) => items
            .iter()
            .all(|item| predicate_holds(Some(item), draft, state)),
        Predicate::Any(items) => items
            .iter()
            .any(|item| predicate_holds(Some(item), draft, state)),
        Predicate::Not(item) => !predicate_holds(Some(item), draft, state),
        Predicate::AtLeast { n, items } => eval_at_least(*n, items, draft, state),
        Predicate::Stat { stat, min, max } => {
            let value = draft.stats.get(stat).copied().unwrap_or(10);
            min.is_none_or(|min| value >= min) && max.is_none_or(|max| value <= max)
        }
        Predicate::HasEntity { entity } => entity_is_active(state, draft, entity),
        Predicate::Variable { .. }
        | Predicate::VariableCompare { .. }
        | Predicate::VariableEquals { .. } => {
            predicate_result(Some(predicate), draft, state) == Some(true)
        }
        Predicate::SkillRanks { specs, min_count } => {
            eval_skill_ranks(specs, *min_count, state, draft)
        }
        Predicate::ClassSkill { specs, min_count } => eval_class_skill(specs, *min_count, state),
        Predicate::SkillTotal { specs, total } => eval_skill_total(specs, *total, state, draft),
        Predicate::Alignment { allowed } => eval_alignment(allowed, state, draft),
        Predicate::DeityAlignment { allowed } => eval_deity_alignment(allowed, state),
        Predicate::CharacterLevel { min, max } => {
            let level = draft.total_level();
            min.is_none_or(|min| level >= min) && max.is_none_or(|max| level <= max)
        }
        Predicate::CharacterClassLevel { min, max } => {
            let value = state.character_class_levels;
            min.is_none_or(|min| value >= min) && max.is_none_or(|max| value <= max)
        }
        Predicate::TotalBab { min } => state.total_bab >= *min as i32,
        // `PreUnarmedAttackTester` compares the largest per-class base attack
        // bonus, not the summed one — see `HighestClassBab`.
        Predicate::HighestClassBab { min } => state.highest_class_bab >= *min,
        Predicate::BaseSave { save, min } => eval_base_save(save, *min, state),
        Predicate::Check {
            base,
            specs,
            min_count,
        } => eval_check(*base, specs, *min_count, state),
        Predicate::Gender { prefix } => draft.gender.starts_with(prefix.as_str()),
        Predicate::Item { specs, min_count } => eval_item(specs, *min_count, state, draft),
        Predicate::ReachAtLeast { feet } => reach_value(state) >= *feet,
        Predicate::ReachAtMost { feet } => reach_value(state) <= *feet,
        Predicate::DamageReduction { specs, min_count } => {
            eval_damage_reduction(specs, *min_count, state)
        }
        Predicate::Fact {
            location,
            specs,
            min_count,
        } => eval_fact(location, specs, *min_count, state),
        Predicate::SpecialAbility {
            prefixes,
            min_count,
        } => eval_special_ability(prefixes, *min_count, state),
        Predicate::CharacterType { types, min_count } => {
            eval_character_type(types, *min_count, draft)
        }
        // `PreRegionTester` upper-cases both sides and asks `startsWith`.  The
        // region is a prefix rather than an equality because the publishers
        // write `PREREGION:Varisia` for a region named `Varisia (Magnimar)`.
        Predicate::Region { prefix } => state
            .region
            .to_ascii_uppercase()
            .starts_with(&prefix.to_ascii_uppercase()),
        Predicate::SpellResistance { min, max } => {
            let value = state.spell_resistance.unwrap_or(0);
            min.is_none_or(|min| value >= min) && max.is_none_or(|max| value <= max)
        }
        Predicate::Vision { specs, min_count } => eval_vision(specs, *min_count, state),
        Predicate::ClassRequirement { specs, min_count } => {
            eval_class_requirement(specs, *min_count, state, draft)
        }
        Predicate::AbilityRequirement {
            category,
            wanted,
            excluded,
            min_count,
        } => eval_ability_requirement(category, wanted, excluded, *min_count, state, draft),
        Predicate::HasTag { tag } => state
            .active_abilities
            .iter()
            .any(|ability| ability.eq_ignore_ascii_case(tag)),
        Predicate::SizeAtLeast { size } => pcgen_core::size_at_least(&state.size, size),
        Predicate::SizeAtMost { size } => pcgen_core::size_at_most(&state.size, size),
        Predicate::LegsAtLeast { count } => state.legs >= *count,
        Predicate::LegsAtMost { count } => state.legs <= *count,
        Predicate::RuleEnabled { rule } => rule_enabled(rule, draft),
        Predicate::RaceType { type_tag } => state
            .race_types
            .iter()
            .any(|candidate| candidate == &type_tag.to_ascii_lowercase()),
        Predicate::RaceMatches { specs, min_count } => {
            eval_race_matches(specs, *min_count, state, draft)
        }
        Predicate::AgeCategory { category } => draft
            .choices
            .get("AGE.CATEGORY")
            .is_some_and(|value| value.eq_ignore_ascii_case(category)),
        Predicate::SpellcastingLevel { level, scope } => {
            eval_spellcasting_level(*level, scope, state)
        }
        Predicate::SpellType { specs, count } => eval_spell_type(specs, *count, state),
        Predicate::SpellDescriptor { specs, count } => eval_spell_descriptor(specs, *count, state),
        Predicate::SpellSchoolSub { specs, count } => eval_spell_school_sub(specs, *count, state),
        Predicate::HasSpellbook => state.has_spellbook,
        Predicate::HasSpellType { spell_type } => eval_has_spell_type(spell_type, state),
        Predicate::Campaign { specs, min_count } => eval_campaign(specs, *min_count, state),
        Predicate::TemplateCount { names, min_count } => {
            names
                .iter()
                .filter(|name| state.templates.contains(*name))
                .count() as u32
                >= *min_count
        }
        Predicate::HandsAtLeast { count } => state.hands >= *count,
        Predicate::HandsAtMost { count } => state.hands <= *count,
        Predicate::MovementAtLeast { mode, feet } => {
            state.movement.get(mode).is_some_and(|rate| *rate >= *feet)
        }
        Predicate::MovementCount { min_count, specs } => {
            eval_movement_count(*min_count, specs, state)
        }
        Predicate::Equipped {
            slot,
            values,
            specs,
            min_count,
        } => eval_equipped(slot, values, specs, *min_count, state, draft),
        Predicate::WeaponProf { names } => eval_weapon_prof(names, state),
        Predicate::Wield { categories } => eval_wield(categories, state),
        // Temporary: deity prerequisites are disabled until the deity
        // selection/faith pipeline is fully adapted to the new UI.
        Predicate::Deity { .. } => true,
        Predicate::Domain { names } => eval_domain(names, state),
        Predicate::HitDice { min, max } => {
            min.is_none_or(|min| state.hit_dice >= min)
                && max.is_none_or(|max| state.hit_dice <= max)
        }
        Predicate::ArmorType { types } => eval_equipment_substring(types, state),
        Predicate::ArmorProf { categories } | Predicate::ShieldProf { categories } => {
            eval_equipment_substring(categories, state)
        }
        Predicate::KnownSpell { names } => eval_known_spell(names, draft),
        Predicate::Subclass { names } => eval_subclass(names, draft),
        Predicate::Language { names } => eval_language(names, state),
        Predicate::SpellSchool { specs, count } => eval_spell_school(specs, *count, state),
        Predicate::SpellSchoolLevel { entries } => eval_spell_school_level(entries, state),
        Predicate::CastingTypeIs { prepared } => eval_casting_type(*prepared, state),
    }
}

fn eval_active_state(states: &[String], draft: &CharacterDraft) -> bool {
    states.iter().any(|state| {
        draft
            .active_states
            .iter()
            .any(|active| normalized(active) == normalized(state))
    })
}

fn eval_at_least(n: u32, items: &[Predicate], draft: &CharacterDraft, state: &EffectState) -> bool {
    items
        .iter()
        .filter(|item| predicate_holds(Some(item), draft, state))
        .count() as u32
        >= n
}

fn eval_skill_ranks(
    specs: &[pcgen_core::SkillRequirement],
    min_count: u32,
    state: &EffectState,
    draft: &CharacterDraft,
) -> bool {
    let matches = specs
        .iter()
        .filter(|spec| skill_requirement_holds(spec, state, draft))
        .count() as u32;
    matches >= min_count.max(1)
}

/// `PreCSkillTester` asks `character.isClassSkill(skill)` per listed
/// selector and compares the count.  A `TYPE.` selector is satisfied when
/// any skill of that type is a class skill.
fn eval_class_skill(specs: &[pcgen_core::SkillSpec], min_count: u32, state: &EffectState) -> bool {
    let matches = specs
        .iter()
        .filter(|spec| class_skill_spec_holds(spec, state))
        .count() as u32;
    matches >= min_count.max(1)
}

/// `PreSkillTotalParser` marks every listed skill `totalValues`, so
/// `PreSkillTester` adds each matching skill's ranks and the group compares
/// that total with the operand.  A formula with no `=` leaves the operand at
/// 0, which is why `PRESKILLTOT:Spot,Listen` always holds.
fn eval_skill_total(
    specs: &[pcgen_core::SkillSpec],
    total: i32,
    state: &EffectState,
    draft: &CharacterDraft,
) -> bool {
    let ranks: f64 = specs
        .iter()
        .map(|spec| skill_total_ranks(spec, state, draft))
        .sum();
    ranks >= f64::from(total)
}

fn entity_is_active(state: &EffectState, draft: &CharacterDraft, entity: &EntityId) -> bool {
    match entity.entity_type.to_ascii_lowercase().as_str() {
        "race" => normalized(&draft.race_id) == normalized(&entity.key),
        "class" => draft.level_in_class(&entity.key) > 0,
        "domain" => state.domains.contains(&normalized(&entity.key)),
        "equipment" => draft
            .equipment
            .iter()
            .any(|item| normalized(item) == normalized(&entity.key)),
        "equipmod" => draft
            .equipment_modifiers
            .values()
            .flatten()
            .any(|modifier| normalized(modifier) == normalized(&entity.key)),
        _ => state
            .active_abilities
            .iter()
            .any(|ability| ability.eq_ignore_ascii_case(&entity.key)),
    }
}

/// `PreFactTester` walks the objects in one `OutputDB` location and counts
/// those whose fact equals the target value; the list wrapper sums the
/// counts.  Values are compared case-insensitively: 215 of the 217 fact
/// names the third-party data tests are declared `DATAFORMAT:BOOLEAN`,
/// where PCGen's typed parse makes `true` and `True` the same value.
fn eval_fact(
    location: &str,
    specs: &[pcgen_core::FactSpec],
    min_count: u32,
    state: &EffectState,
) -> bool {
    let objects = state.location_facts.get(location).map(Vec::as_slice);
    let matched = specs
        .iter()
        .map(|spec| {
            objects
                .unwrap_or_default()
                .iter()
                .filter(|facts| {
                    facts
                        .get(&spec.name)
                        .is_some_and(|value| value.eq_ignore_ascii_case(spec.value.trim()))
                })
                .count() as u32
        })
        .sum::<u32>();
    matched >= min_count.max(1)
}

/// `PreSpecialAbilityTester` counts, for each listed text, the character's
/// abilities whose key name *starts with* it, and the list wrapper sums the
/// counts.  `startsWith` is load-bearing: an `SAB`'s key name is its first
/// `|`-separated token, so `Sneak Attack +%d%` is found by `Sneak Attack`.
fn eval_special_ability(prefixes: &[String], min_count: u32, state: &EffectState) -> bool {
    let matched = prefixes
        .iter()
        .map(|prefix| {
            let prefix = prefix.trim().to_ascii_lowercase();
            state
                .special_abilities
                .iter()
                .filter(|ability| ability.to_ascii_lowercase().starts_with(&prefix))
                .count() as u32
        })
        .sum::<u32>();
    matched >= min_count.max(1)
}

/// `PreCharactertypeTester` compares the character's type with each listed
/// key; the list wrapper sums the matches, and a character has exactly one
/// type.
fn eval_character_type(types: &[String], min_count: u32, draft: &CharacterDraft) -> bool {
    let matched = types
        .iter()
        .filter(|kind| {
            kind.trim()
                .eq_ignore_ascii_case(draft.character_type.trim())
        })
        .count() as u32;
    matched >= min_count.max(1)
}

fn eval_ability_requirement(
    category: &str,
    wanted: &[pcgen_core::AbilityRef],
    excluded: &[String],
    min_count: u32,
    state: &EffectState,
    draft: &CharacterDraft,
) -> bool {
    // The active abilities in the required category, with whatever the
    // pack knows about each.
    let mut in_category: Vec<(&String, Option<&AbilityTraits>)> = state
        .active_abilities
        .iter()
        .filter(|key| {
            category.eq_ignore_ascii_case("Ability")
                || state
                    .ability_traits
                    .get(&normalized(key))
                    .is_some_and(|traits| traits.category.eq_ignore_ascii_case(category))
        })
        .map(|key| (key, state.ability_traits.get(&normalized(key))))
        .collect();
    // Parameterized repeatable feats retain distinct selections while
    // using their base definition's category and type tags.
    for (_, name) in &draft.abilities {
        let Some((base, _)) = name.split_once(" (") else {
            continue;
        };
        if in_category
            .iter()
            .any(|(key, _)| key.eq_ignore_ascii_case(name))
        {
            continue;
        }
        let traits = state.ability_traits.get(&normalized(base));
        if traits.is_some_and(|t| {
            category.eq_ignore_ascii_case("Ability") || t.category.eq_ignore_ascii_case(category)
        }) {
            in_category.push((name, traits));
        }
    }
    let named = |name: &str| {
        in_category.iter().any(|(key, traits)| {
            key.eq_ignore_ascii_case(name)
                || traits.is_some_and(|traits| traits.name.eq_ignore_ascii_case(name))
        })
    };
    // `[Name]` is an exclusion: every one of them must be absent.
    if excluded.iter().any(|name| named(name)) {
        return false;
    }
    // Nothing wanted means only the exclusions mattered.
    if wanted.is_empty() {
        return true;
    }
    // The count is the number of *held abilities* that match any of the
    // wanted refs, not the number of refs satisfied: the reference's
    // `PREABILITY:3,Category=Feat,TYPE.Metamagic` lists one type and
    // asks for three feats carrying it.
    let matches = in_category
        .iter()
        .filter(|(key, traits)| {
            wanted.iter().any(|wanted| match wanted {
                pcgen_core::AbilityRef::Name(name) => {
                    key.eq_ignore_ascii_case(name)
                        || traits.is_some_and(|traits| traits.name.eq_ignore_ascii_case(name))
                }
                pcgen_core::AbilityRef::Type(kind) => {
                    let kind = kind.to_ascii_lowercase();
                    traits.is_some_and(|traits| traits.types.contains(&kind))
                }
            })
        })
        .count() as u32;
    matches >= min_count.max(1)
}

/// `PreCampaignTester` counts matching *campaigns* and compares the count
/// with the operand, summing across the listed selectors.  A plain name
/// and `BOOKTYPE=` count only the selected (root) source; `INCLUDES=` and
/// `INCLUDESBOOKTYPE=` also count what it includes.
fn eval_campaign(specs: &[pcgen_core::CampaignSpec], min_count: u32, state: &EffectState) -> bool {
    let available: u32 = specs
        .iter()
        .map(|spec| campaign_matches(&state.campaigns, spec))
        .sum();
    available >= min_count.max(1)
}

/// How many of the loaded campaigns match one `PRECAMPAIGN` selector?
fn campaign_matches(
    campaigns: &[pcgen_core::CampaignSource],
    spec: &pcgen_core::CampaignSpec,
) -> u32 {
    let key_matches = |campaign: &pcgen_core::CampaignSource, key: &str| {
        campaign.identifier().eq_ignore_ascii_case(key.trim())
    };
    campaigns
        .iter()
        .filter(|campaign| match spec {
            pcgen_core::CampaignSpec::Key(key) => campaign.is_root && key_matches(campaign, key),
            pcgen_core::CampaignSpec::BookType(book_type) => {
                campaign.is_root && campaign.has_book_type(book_type)
            }
            pcgen_core::CampaignSpec::Includes(key) => key_matches(campaign, key),
            pcgen_core::CampaignSpec::IncludesBookType(book_type) => {
                campaign.has_book_type(book_type)
            }
        })
        .count() as u32
}

/// PCGen game-mode rules (`PRERULE`) default to *on*; characters may disable
/// them explicitly via the draft's choice map (`RULE:<name> = off`).
fn rule_enabled(rule: &str, draft: &CharacterDraft) -> bool {
    !matches!(
        draft
            .choices
            .get(&format!("RULE:{rule}"))
            .map(String::as_str),
        Some("off") | Some("false") | Some("0") | Some("no")
    )
}
