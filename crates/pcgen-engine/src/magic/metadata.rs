use crate::{CharacterDraft, EngineError, EngineResult};
use pcgen_core::magic::{ClassMagic, SpellRule};
use pcgen_core::{ClassDefinition, CompiledRulePack};

pub(super) fn find_class<'a>(pack: &'a CompiledRulePack, id: &str) -> Option<&'a ClassDefinition> {
    pack.classes
        .values()
        .find(|c| c.id.eq_ignore_ascii_case(id))
}

pub(crate) fn class_magic_with_index<'a>(
    pack: &'a CompiledRulePack,
    pack_index: &crate::effects::PackEffectIndex,
    id: &str,
) -> Option<&'a ClassMagic> {
    pack_index
        .class_magic_by_name
        .get(&id.to_ascii_lowercase())
        .or_else(|| {
            pack_index
                .class_magic_by_name
                .get(&crate::effects::normalized(id))
        })
        .and_then(|&idx| pack.entities.get(idx))
        .and_then(|entity| entity.metadata.class_magic.as_ref())
}

pub(crate) fn class_magic<'a>(pack: &'a CompiledRulePack, id: &str) -> Option<&'a ClassMagic> {
    let lower = id.to_ascii_lowercase();
    let norm = crate::effects::normalized(id);
    let mut lower_match: Option<usize> = None;
    let mut norm_match: Option<usize> = None;
    for (index, entity) in pack.entities.iter().enumerate() {
        if entity.metadata.class_magic.is_none() {
            continue;
        }
        let name_lower = entity.name.to_ascii_lowercase();
        let key_lower = entity.id.key.to_ascii_lowercase();
        let nkey = crate::effects::normalized(&entity.id.key);
        if name_lower == lower || (lower_match.is_none() && (key_lower == lower || nkey == lower)) {
            lower_match = Some(index);
        }
        if name_lower == norm || (norm_match.is_none() && (key_lower == norm || nkey == norm)) {
            norm_match = Some(index);
        }
    }
    lower_match
        .or(norm_match)
        .and_then(|idx| pack.entities.get(idx))
        .and_then(|entity| entity.metadata.class_magic.as_ref())
}

/// Native school choices are canonical restrictions, independent of Java tags.
pub(crate) fn native_prohibited_schools_checked(
    pack: &CompiledRulePack,
    draft: &CharacterDraft,
) -> EngineResult<Vec<String>> {
    let mut result = Vec::new();
    for level in crate::engine::effective_class_levels(pack, draft) {
        if let Some(choice) = class_magic(pack, &level.class_id)
            .and_then(|m| m.school_choice.as_ref())
            .filter(|c| level.level >= c.at_level)
        {
            let selected = draft.choices.get(&choice.choice_key).ok_or_else(|| {
                EngineError::missing_evidence(format!(
                    "Required school choice is missing: {}",
                    choice.choice_key
                ))
            })?;
            let canonical = choice
                .allowed
                .iter()
                .find(|s| s.eq_ignore_ascii_case(selected))
                .ok_or_else(|| {
                    EngineError::invalid_input(format!(
                        "Invalid prohibited school for {}: {selected}",
                        choice.choice_key
                    ))
                })?;
            if result.contains(canonical) {
                return Err(EngineError::rule_failure(
                    "An additional prohibited school must be a new school",
                ));
            }
            result.push(canonical.clone());
        }
    }
    Ok(result)
}

/// Legacy `String`-error bridge for callers pushing directly into `Vec<String>` diagnostics.
pub(crate) fn native_prohibited_schools(
    pack: &CompiledRulePack,
    draft: &CharacterDraft,
) -> Result<Vec<String>, String> {
    native_prohibited_schools_checked(pack, draft).map_err(Into::into)
}

pub(crate) fn serde_rule_name(rule: SpellRule) -> &'static str {
    match rule {
        SpellRule::Empower => "empower",
        SpellRule::Enlarge => "enlarge",
        SpellRule::Widen => "widen",
        SpellRule::Maximize => "maximize",
        SpellRule::Extend => "extend",
        SpellRule::Silent => "silent",
        SpellRule::Still => "still",
        SpellRule::Quicken => "quicken",
        _ => "unsupported",
    }
}

pub(crate) fn policy_dc_ability<'a>(pack: &'a CompiledRulePack, class: &str) -> Option<&'a String> {
    class_magic(pack, class)?.save_dc_ability.as_ref()
}
