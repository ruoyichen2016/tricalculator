//! Lowering of record tags (`BONUS`, `TEMPBONUS`, `DEFINE`, `ABILITY`/`AUTO`,
//! `CHOOSE`, `SA`/`SAB`, `TEMPVALUE`) into runtime `Effect` and `TemporaryValue`
//! values.

use super::normalized_key;
use super::predicate::parse_predicate;
use crate::source::{RawRecord, RawTag};
use pcgen_core::GrantMode;
use pcgen_core::{
    Effect, EffectAction, EffectPhase, EntityId, Modifier, ModifierOperation, Predicate,
    Provenance, Rational, TemporaryValue,
};

pub(super) fn lower_bonus(
    tag: &RawTag,
    phase: EffectPhase,
    provenance: &Provenance,
    owner: Option<&str>,
) -> Option<Effect> {
    lower_bonus_effect(&tag.value, phase, provenance, owner)
}

fn temp_state_names(record: &RawRecord) -> Vec<String> {
    let mut states = Vec::new();
    for raw in [record.key.as_str(), record.name.as_str()] {
        let value = raw.trim();
        let base = value.strip_suffix(".MOD").unwrap_or(value).trim();
        let normalized = normalized_key(base);
        if !normalized.is_empty() && !states.contains(&normalized) {
            states.push(normalized);
        }
    }
    states
}

fn equipped_condition(qualifier: &str) -> Option<Predicate> {
    let mut any_groups = Vec::new();
    for group in qualifier.split(';') {
        let values: Vec<String> = group
            .split(',')
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(normalized_key)
            .collect();
        if values.is_empty() {
            continue;
        }
        let mut all = Vec::new();
        for value in values {
            all.push(Predicate::Equipped {
                slot: "any".to_string(),
                values: vec![value],
                // This qualifier path has always passed its keys through as text;
                // reading them as the reference would is `parse_equip_key`'s job,
                // and doing it here would change what these qualifiers mean.
                specs: Vec::new(),
                min_count: 1,
            });
        }
        any_groups.push(match <[Predicate; 1]>::try_from(all) {
            Ok([only]) => only,
            Err(all) => Predicate::All(all),
        });
    }
    match any_groups.len() {
        0 => None,
        1 => any_groups.pop(),
        _ => Some(Predicate::Any(any_groups)),
    }
}

fn combine_conditions(
    active: Option<Predicate>,
    scope: Option<Predicate>,
    existing: Option<Predicate>,
) -> Option<Predicate> {
    let mut all = Vec::new();
    if let Some(predicate) = active {
        all.push(predicate);
    }
    if let Some(predicate) = scope {
        all.push(predicate);
    }
    if let Some(predicate) = existing {
        all.push(predicate);
    }
    match all.len() {
        0 => None,
        1 => all.pop(),
        _ => Some(Predicate::All(all)),
    }
}

pub(super) fn lower_temp_bonus(
    record: &RawRecord,
    tag: &RawTag,
    phase: EffectPhase,
    provenance: &Provenance,
    owner: Option<&str>,
) -> Option<Effect> {
    let (scope, body) = tag.value.split_once('|')?;
    let scope = scope.trim().to_ascii_uppercase();
    if body.trim().is_empty() {
        return None;
    }
    let active = Predicate::ActiveState {
        states: temp_state_names(record),
    };
    let (bonus_body, scope_condition) = if scope == "EQ" {
        let (qualifier, rest) = body.split_once('|')?;
        (rest, equipped_condition(qualifier))
    } else {
        (body, None)
    };
    let mut effect = lower_bonus_effect(bonus_body, phase, provenance, owner)?;
    effect.condition = combine_conditions(Some(active), scope_condition, effect.condition);
    Some(effect)
}

pub(super) fn parse_temporary_value(tag: &RawTag) -> Option<TemporaryValue> {
    let mut value = TemporaryValue::default();
    let mut saw_any = false;
    for part in tag.value.split('|') {
        let Some((key, raw)) = part.split_once('=') else {
            continue;
        };
        match key.trim().to_ascii_uppercase().as_str() {
            "MIN" => {
                value.min = Some(raw.trim().parse::<i32>().ok()?);
                saw_any = true;
            }
            "MAX" => {
                value.max = Some(raw.trim().parse::<i32>().ok()?);
                saw_any = true;
            }
            "TITLE" => {
                value.title = Some(raw.trim().to_string());
                saw_any = true;
            }
            _ => {}
        }
    }
    saw_any.then_some(value)
}

/// Lower a raw `BONUS` value (without the `BONUS:` prefix) into an effect.
pub fn lower_bonus_effect(
    value: &str,
    phase: EffectPhase,
    provenance: &Provenance,
    owner: Option<&str>,
) -> Option<Effect> {
    let parts: Vec<&str> = value.split('|').map(str::trim).collect();
    let first = *parts.first()?;
    if first.is_empty() {
        return None;
    }
    let (target, value_index) =
        if parts.len() >= 3 && parts[1].parse::<i32>().is_err() && !parts[1].is_empty() {
            (format!("{first}.{}", parts[1]), 2)
        } else {
            (first.to_string(), 1)
        };
    // PCGen's formula dialect is translated here, where the owning class is
    // known, so the engine never has to interpret `CL` / `TL` /
    // `classlevel(...)`.  `classlevel("APPLIEDAS=NONEPIC")` in particular means
    // "this class's level", which is exactly the information that is available
    // now and was guesswork at runtime.
    let raw_value = crate::formula::normalize_pcgen_formula(parts.get(value_index)?, owner);
    let mut bonus_type = None;
    let mut stack_key = None;
    let mut conditions = Vec::new();
    for part in parts.iter().skip(value_index + 1) {
        if let Some(type_name) = part.strip_prefix("TYPE=") {
            // Preserve the full `TYPE=` expression so `.STACK` policies are
            // visible to the engine's stacking layer; category matching uses
            // `contains`, not equality.
            bonus_type = Some(type_name.trim().to_ascii_lowercase());
        } else if let Some(stack) = part.strip_prefix("STACK=") {
            stack_key = Some(if stack.eq_ignore_ascii_case("YES") || stack == "1" {
                "stack".to_string()
            } else {
                "nonstack".to_string()
            });
        } else if crate::tags::is_predicate_tag(part) {
            // Keep an unreadable gate as a first-class condition instead of
            // dropping the whole bonus. The engine keeps `Unsupported` unknown;
            // the raw text is also reported through
            // `CompiledEntity::unsupported_tags` by the caller.
            conditions.push(
                parse_predicate(part).unwrap_or_else(|| Predicate::Unsupported {
                    raw: part.to_string(),
                }),
            );
        }
    }
    let condition = match conditions.len() {
        0 => None,
        1 => conditions.pop(),
        _ => Some(Predicate::All(conditions)),
    };

    // `BONUS:VAR|A,B|expr` becomes a typed variable contribution.  The name
    // list is split here, where the tag is still in front of us.
    if first.eq_ignore_ascii_case("VAR") {
        let names: Vec<String> = parts
            .get(1)?
            .split(',')
            .map(str::trim)
            .filter(|name| !name.is_empty())
            .map(str::to_string)
            .collect();
        if names.is_empty() {
            return None;
        }
        return Some(Effect {
            phase,
            condition: condition.clone(),
            action: EffectAction::ModifyVariable {
                names,
                expression: raw_value,
                bonus_type,
                stack_key,
                condition,
                source: provenance.clone(),
            },
            source: provenance.clone(),
        });
    }

    if let Ok(value) = raw_value.parse::<i32>() {
        let modifier = Modifier {
            target,
            operation: ModifierOperation::Add,
            value: Rational::from(value),
            bonus_type: bonus_type.clone(),
            stack_key: stack_key.clone(),
            condition: condition.clone(),
            source: provenance.clone(),
        };
        Some(Effect {
            phase,
            condition,
            action: EffectAction::Modify { modifier },
            source: provenance.clone(),
        })
    } else if !raw_value.is_empty() {
        Some(Effect {
            phase,
            condition: condition.clone(),
            action: EffectAction::ModifyFormula {
                target,
                expression: raw_value,
                bonus_type,
                stack_key,
                condition,
                source: provenance.clone(),
            },
            source: provenance.clone(),
        })
    } else {
        None
    }
}

/// Does this condition carry an unreadable predicate that must stay in the
/// pack's unsupported report even though the effect itself is retained?
pub(super) fn condition_has_unsupported_predicate(condition: Option<&Predicate>) -> bool {
    condition.is_some_and(predicate_has_unsupported)
}

fn predicate_has_unsupported(predicate: &Predicate) -> bool {
    match predicate {
        Predicate::Unsupported { .. } => true,
        Predicate::All(items) | Predicate::Any(items) | Predicate::AtLeast { items, .. } => {
            items.iter().any(predicate_has_unsupported)
        }
        Predicate::Not(item) => predicate_has_unsupported(item),
        _ => false,
    }
}

pub(crate) fn lower_define(tag: &RawTag) -> Option<Effect> {
    let (name, expression) = tag.value.split_once('|')?;
    let name = name.trim();
    if name.is_empty() {
        return None;
    }
    let source = Provenance::new("pcgen", "DEFINE/VAR lowering");
    Some(Effect {
        phase: EffectPhase::Global,
        condition: None,
        action: EffectAction::DefineVariable {
            name: name.to_string(),
            expression: expression.trim().to_string(),
        },
        source,
    })
}

/// The pieces of a PCGen `ABILITY` grant row.
///
/// `lower_grant` and the class-level grant list both need these, and used to
/// derive them separately from the same string — the duplicate parse that put
/// raw rows on `ClassDefinition::level_abilities` *and* structured effects on
/// the `ClassLevel` entities.
pub(crate) struct GrantShape<'a> {
    /// Ability pool, e.g. `Wizard Class Feature`; `None` when the row names
    /// only a feature.
    pub pool: Option<&'a str>,
    pub feature: &'a str,
    pub mode: GrantMode,
    /// Replacement anchors from a `!PREABILITY:...TYPE.X` guard.
    pub anchors: Vec<String>,
    /// Pool those anchors are looked up in, e.g. `ACF`.
    pub anchor_category: Option<String>,
    /// Every other predicate, verbatim.
    pub guards: Vec<&'a str>,
}

/// Split a PCGen `ABILITY` grant row.
///
/// Returns `None` when the row names no feature, which is the one case that
/// cannot be represented.
pub(crate) fn expand_ability_grants(value: &str) -> Vec<String> {
    let parts: Vec<_> = value.split('|').map(str::trim).collect();
    if parts.len() < 3
        || !["AUTOMATIC", "VIRTUAL", "NORMAL"]
            .iter()
            .any(|mode| parts[1].eq_ignore_ascii_case(mode))
    {
        return vec![value.into()];
    }
    let guards: Vec<_> = parts[2..]
        .iter()
        .copied()
        .filter(|p| crate::tags::is_predicate_tag(p))
        .collect();
    parts[2..]
        .iter()
        .copied()
        .filter(|p| !p.is_empty() && !crate::tags::is_predicate_tag(p))
        .map(|feature| {
            let mut row = vec![parts[0], parts[1], feature];
            row.extend(guards.iter().copied());
            row.join("|")
        })
        .collect()
}

pub(crate) fn parse_grant_shape(value: &str) -> Option<GrantShape<'_>> {
    let parts: Vec<&str> = value.split('|').map(str::trim).collect();
    let mut mode = GrantMode::Automatic;
    for part in &parts {
        if part.eq_ignore_ascii_case("VIRTUAL") || part.eq_ignore_ascii_case("NORMAL") {
            mode = GrantMode::Selectable;
        }
    }
    let meaningful: Vec<&str> = parts
        .iter()
        .copied()
        .filter(|part| {
            !part.is_empty()
                && !part.eq_ignore_ascii_case("AUTOMATIC")
                && !part.eq_ignore_ascii_case("VIRTUAL")
                && !part.eq_ignore_ascii_case("NORMAL")
                && !crate::tags::is_predicate_tag(part)
        })
        .collect();
    let feature = *meaningful.last()?;
    let pool = (meaningful.len() > 1).then(|| meaningful[0]);

    let mut anchors = Vec::new();
    let mut anchor_category = None;
    let mut guards = Vec::new();
    for part in parts
        .iter()
        .copied()
        .filter(|part| crate::tags::is_predicate_tag(part))
    {
        let body = part.split_once(':').map(|(_, body)| body).unwrap_or("");
        let mut found = Vec::new();
        for piece in body.split(',').map(str::trim) {
            if let Some(anchor) = piece.strip_prefix("TYPE.") {
                found.push(anchor.to_string());
            }
            if let Some(category) = piece.strip_prefix("CATEGORY=") {
                anchor_category = Some(category.to_string());
            }
        }
        if found.is_empty() {
            guards.push(part);
        } else {
            anchors.extend(found);
        }
    }

    Some(GrantShape {
        pool,
        feature,
        mode,
        anchors,
        anchor_category,
        guards,
    })
}

pub(super) fn lower_grant(record: &RawRecord, tag: &RawTag) -> Option<Effect> {
    let parts: Vec<&str> = tag.value.split('|').map(str::trim).collect();
    let first = *parts.first()?;
    if first.eq_ignore_ascii_case("WEAPONPROF")
        || first.eq_ignore_ascii_case("ARMORPROF")
        || first.eq_ignore_ascii_case("LANG")
        || first.eq_ignore_ascii_case("LANGBONUS")
    {
        // A predicate in the row is the grant's gate, not one of its values.
        // `AUTO:WEAPONPROF|TYPE=Martial|PREHD:MAX=0` used to fold both into the
        // tag, so `TYPE=Martial` and `PREHD:MAX=0` were inserted as weapon
        // proficiency *names* and the HD gate was never evaluated — it granted
        // martial proficiency to a 12th-level character.
        let mut conditions = Vec::new();
        let mut all_parsed = true;
        for part in parts
            .iter()
            .skip(1)
            .filter(|part| crate::tags::is_predicate_tag(part))
        {
            match parse_predicate(part) {
                Some(predicate) => conditions.push(predicate),
                None => all_parsed = false,
            }
        }
        let body = parts
            .iter()
            .skip(1)
            .copied()
            .filter(|part| !part.is_empty() && !crate::tags::is_predicate_tag(part))
            .collect::<Vec<_>>()
            .join("|");
        let action = if body.is_empty() {
            first.to_ascii_uppercase()
        } else {
            format!("{}|{}", first.to_ascii_uppercase(), body)
        };
        // An unparseable gate must not become an ungated grant, so keep the
        // previous conservative behaviour of leaving the condition unknown.
        let condition = if !all_parsed || conditions.is_empty() {
            None
        } else if conditions.len() == 1 {
            conditions.pop()
        } else {
            Some(Predicate::All(conditions))
        };
        return Some(Effect {
            phase: EffectPhase::Global,
            condition,
            action: EffectAction::GrantTag { tag: action },
            source: Provenance::new(
                record.source.path.display().to_string(),
                "AUTO proficiency lowering",
            ),
        });
    }
    // One parse, shared with the class-level grant list.
    let shape = parse_grant_shape(&tag.value)?;
    let key = shape.feature.to_string();
    let category = shape.pool.unwrap_or("Ability").to_string();
    let mut conditions = Vec::new();
    let mut all_conditions_parsed = true;
    for part in parts
        .iter()
        .copied()
        .filter(|part| crate::tags::is_predicate_tag(part))
    {
        match parse_predicate(part) {
            Some(predicate) => conditions.push(predicate),
            // Preserve the previous lowering behavior for unsupported
            // embedded predicates: keep the grant rather than dropping it
            // from the lowered set.  The unsupported predicate is still
            // visible through the source record and can be tightened later.
            None => all_conditions_parsed = false,
        }
    }
    let condition = if !all_conditions_parsed {
        None
    } else {
        match conditions.len() {
            0 => None,
            1 => conditions.pop(),
            _ => Some(Predicate::All(conditions)),
        }
    };
    Some(Effect {
        phase: EffectPhase::Global,
        condition,
        action: if let Some(type_tag) = key.strip_prefix("TYPE=") {
            EffectAction::GrantByType {
                category,
                type_tag: type_tag.to_string(),
            }
        } else {
            EffectAction::Grant {
                entity: EntityId::new("pcgen", record.source.source_id.clone(), category, key),
                ignore_prerequisites: parts
                    .iter()
                    .any(|part| part.eq_ignore_ascii_case("VIRTUAL")),
            }
        },
        source: Provenance::new(
            record.source.path.display().to_string(),
            "ABILITY/AUTO lowering",
        ),
    })
}

pub(super) fn lower_choose(tag: &RawTag) -> Option<Effect> {
    let spec = tag.value.trim();
    if spec.is_empty() {
        return None;
    }
    Some(Effect {
        phase: EffectPhase::Global,
        condition: None,
        action: EffectAction::Choose {
            spec: spec.to_string(),
        },
        source: Provenance::new("pcgen", "CHOOSE lowering"),
    })
}

/// Lower an `SA:`/`SAB:` tag into a granted special ability.
///
/// The tag's shape is `<key name>|<display text>|<PRE...>`, where the tokens after
/// the key name are display text until one "looks like a prerequisite" — PCGen's
/// `looksLikeAPrerequisite` is just a `PRE` prefix test — and the rest are
/// prerequisites for the ability.  `SabLst` puts the first token into
/// `new SpecialAbility(firstToken)`, and `PreSpecialAbilityTester` matches
/// `PRESA` against that key name with `startsWith`, which is why the display text
/// and the `%` placeholders do not have to be modelled here.
///
/// `.CLEAR` and `.CLEAR.Text` are per-object list edits, so they are applied to
/// the effects collected for *this* record, in tag order.
pub(super) fn lower_special_ability(
    tag: &RawTag,
    phase: EffectPhase,
    provenance: &Provenance,
    effects: &mut Vec<Effect>,
) -> Option<()> {
    let mut parts = tag.value.split('|').map(str::trim);
    let head = parts.next().unwrap_or_default();
    let upper = head.to_ascii_uppercase();
    if upper == ".CLEAR" {
        effects.retain(|effect| !matches!(effect.action, EffectAction::GrantSpecialAbility { .. }));
        return Some(());
    }
    // `SAB:.CLEAR.Text` removes the ability whose name matches the text up to its
    // first open parenthesis, and only within this object.  The prefix is checked
    // through `get` so a value that is not `.CLEAR.` cannot split a character.
    let cleared = head
        .get(..7)
        .filter(|prefix| prefix.eq_ignore_ascii_case(".CLEAR."))
        .map(|_| clear_key(&head[7..]));
    if let Some(wanted) = cleared {
        effects.retain(|effect| match &effect.action {
            EffectAction::GrantSpecialAbility { name } => clear_key(name) != wanted,
            _ => true,
        });
        return Some(());
    }
    if head.is_empty() {
        return None;
    }
    let mut conditions = Vec::new();
    for part in parts {
        if part.is_empty() {
            continue;
        }
        if !part.to_ascii_uppercase().starts_with("PRE") {
            // Display text.
            continue;
        }
        if let Some(predicate) = parse_predicate(part) {
            conditions.push(predicate);
        }
    }
    let condition = match conditions.len() {
        0 => None,
        1 => conditions.pop(),
        _ => Some(Predicate::All(conditions)),
    };
    effects.push(Effect {
        phase,
        condition,
        action: EffectAction::GrantSpecialAbility {
            name: head.to_string(),
        },
        source: provenance.clone(),
    });
    Some(())
}

/// The text `.CLEAR.Text` compares against: everything before the first `(`.
fn clear_key(text: &str) -> String {
    text.split('(')
        .next()
        .unwrap_or(text)
        .trim()
        .to_ascii_lowercase()
}
