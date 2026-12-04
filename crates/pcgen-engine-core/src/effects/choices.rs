//! Choice resolution and `%CHOICE%` / `%LIST%` placeholder binding.

use super::state::{normalized, EffectState};
use crate::draft::CharacterDraft;
use pcgen_core::{ChoiceKind, CompiledRulePack, EntityId};

pub(super) fn apply_choose(
    spec: &str,
    draft: &CharacterDraft,
    state: &mut EffectState,
    source_entity: Option<&EntityId>,
    pack: &CompiledRulePack,
) {
    if crate::native_overrides::apply_native_slot_choices(pack, draft, source_entity, |choice| {
        record_choice(state, spec, choice, source_entity);
    }) {
        return;
    }
    let spec = spec.trim();
    if let Some(choice) = draft.choices.get(spec).cloned().or_else(|| {
        draft
            .choices
            .iter()
            .find(|(key, _)| key.eq_ignore_ascii_case(spec))
            .map(|(_, value)| value.clone())
    }) {
        record_choice(state, spec, choice, source_entity);
        return;
    }
    if let Some(entity) = source_entity {
        let wanted = normalized(&entity.key);
        if let Some(choice) = draft.choices.iter().find_map(|(key, value)| {
            let candidate = normalized(key);
            (candidate == wanted
                || candidate == entity.key.to_ascii_lowercase()
                || candidate.ends_with(&format!("::{wanted}")))
            .then_some(value.clone())
        }) {
            record_choice(state, spec, choice, source_entity);
            return;
        }
    }
    if crate::native_overrides::additive_choice_satisfied(
        draft,
        source_entity,
        &state.choice_bindings,
    ) {
        return;
    }
    if spec.eq_ignore_ascii_case("NOCHOICE") {
        record_choice(state, spec, String::new(), source_entity);
        return;
    }
    if let Some(candidate) = resolve_dynamic_choice(spec, draft, pack) {
        record_choice(state, spec, candidate, source_entity);
        return;
    }
    if let Some(candidate) = concrete_choice_candidate(spec) {
        record_choice(state, spec, candidate, source_entity);
        return;
    }
    state.unresolved_choices.push(spec.to_string());
    state.push_diagnostic(
        crate::snapshot::SnapshotDomain::General,
        format!("unresolved choice `{spec}`"),
    );
}

fn record_choice(
    state: &mut EffectState,
    spec: &str,
    choice: String,
    source_entity: Option<&EntityId>,
) {
    state.choices.insert(spec.to_string(), choice.clone());
    if let Some(entity) = source_entity {
        let key = normalized(&entity.key);
        let single_weapon_benefit = key == "weapon_focus" || key == "martial_weapon_proficiency";
        let bindings = state.choice_bindings.entry(key).or_default();
        if !single_weapon_benefit
            || !bindings
                .iter()
                .any(|known| known.trim().eq_ignore_ascii_case(choice.trim()))
        {
            bindings.push(choice);
        }
    }
}

fn resolve_dynamic_choice(
    spec: &str,
    draft: &CharacterDraft,
    pack: &CompiledRulePack,
) -> Option<String> {
    let upper = spec.trim().to_ascii_uppercase();
    if !upper.starts_with("CLASS|") {
        return None;
    }
    let filters: Vec<String> = spec
        .split('|')
        .skip(1)
        .flat_map(|part| part.split(','))
        .map(|part| part.trim().to_ascii_uppercase())
        .filter(|part| !part.is_empty())
        .collect();
    let all_classes = filters.iter().any(|filter| filter == "ALL");
    let mut candidates: Vec<String> = if all_classes {
        pack.classes
            .values()
            .map(|class| class.id.clone())
            .collect()
    } else {
        draft
            .class_levels()
            .iter()
            .map(|entry| entry.class_id.clone())
            .chain(
                draft
                    .advancement
                    .iter()
                    .flat_map(|frame| frame.lanes.iter().map(|lane| lane.class_id.clone())),
            )
            .collect()
    };
    candidates.sort();
    candidates.dedup();
    candidates.retain(|class_id| {
        let Some(class) = pack.classes.get(class_id) else {
            return false;
        };
        filters.iter().all(|filter| match filter.as_str() {
            "ALL" | "PC" | "ANY" => true,
            "SPELLCASTER" => class.spellcasting_ability.is_some(),
            "SPELLCASTER.ARCANE" | "SPELLTYPE=ARCANE" => {
                matches!(class.spell_power, pcgen_core::SpellPowerType::Arcane)
            }
            "SPELLCASTER.DIVINE" | "SPELLTYPE=DIVINE" => {
                matches!(class.spell_power, pcgen_core::SpellPowerType::Divine)
            }
            "SPELLCASTER.PSIONIC" | "SPELLTYPE=PSIONIC" => {
                matches!(class.spell_power, pcgen_core::SpellPowerType::Psionic)
            }
            "TYPE=BASE" | "TYPE.BASE" => !class.is_prestige,
            "TYPE=PRESTIGE" | "TYPE.PRESTIGE" => class.is_prestige,
            "TYPE=MONSTER" | "TYPE.MONSTER" => class.is_monster,
            "TYPE=PSIONIC" | "TYPE.PSIONIC" => class.is_psionic,
            _ => true,
        })
    });
    if candidates.is_empty() {
        None
    } else {
        Some(candidates.join(","))
    }
}

fn concrete_choice_candidate(spec: &str) -> Option<String> {
    let tokens: Vec<&str> = spec
        .split('|')
        .map(str::trim)
        .filter(|token| !token.is_empty())
        .collect();
    if tokens.len() == 1 {
        let token = tokens[0];
        if token.eq_ignore_ascii_case("NOCHOICE") || ChoiceKind::is_keyword(token) {
            return None;
        }
        return Some(token.to_string());
    }
    for token in tokens.iter().skip(1) {
        let upper = token.to_ascii_uppercase();
        if ChoiceKind::is_keyword(token)
            || matches!(upper.as_str(), "LIST" | "%LIST" | "%CHOICE" | "SPELLCASTER")
            || upper.starts_with("TYPE=")
            || upper.starts_with("TYPE.")
            || upper.starts_with("PRE")
            || token.contains('[')
        {
            continue;
        }
        return Some((*token).to_string());
    }
    None
}

/// Prepare an expression for evaluation.
///
/// PCGen's dialect is translated at lowering time
/// ([`pcgen_core::formula_vocab`]), so `CL`, `TL`, `classlevel(...)` and
/// `var(...)` no longer appear here.  What remains is the choice placeholders,
/// which depend on what the player selected at this character's own table.
pub(crate) fn bind_choices(
    expression: &str,
    state: &EffectState,
    source_key: Option<&str>,
) -> String {
    let mut normalized = expression.to_string();
    let bound = source_key
        .and_then(|key| state.choice_bindings.get(key))
        .filter(|values| !values.is_empty());
    if let Some(first) = bound
        .and_then(|values| values.first().cloned())
        .or_else(|| {
            source_key
                .is_none()
                .then(|| state.choices.values().next().cloned())
                .flatten()
        })
    {
        normalized = normalized
            .replace("%CHOICE%", &first)
            .replace("%choice%", &first);
    }
    if let Some(list) = bound.map(|values| values.join(",")).or_else(|| {
        (source_key.is_none() && !state.choices.is_empty()).then(|| {
            state
                .choices
                .values()
                .cloned()
                .collect::<Vec<_>>()
                .join(",")
        })
    }) {
        normalized = normalized.replace("%LIST%", &list).replace("%list%", &list);
    }
    normalized
}
