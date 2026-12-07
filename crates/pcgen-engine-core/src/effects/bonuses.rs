//! Bonus target routing, variable resolution, and combat-stat value helpers.

use super::choices::bind_choices;
use super::index::PackEffectIndex;
use super::state::{normalized, EffectState, PendingFormula, TypedBonus};
use pcgen_formula::{Value as FormulaValue, VariableResolver};
use std::collections::BTreeSet;

pub(super) fn is_typed_bonus_target(target: &str) -> bool {
    let upper = target.to_ascii_uppercase();
    upper == "AC"
        || ["INIT", "INITIATIVE", "COMBAT.INITIATIVE"].contains(&upper.as_str())
        || upper == "MOVEADD"
        || upper.starts_with("MOVEADD.")
        || upper.starts_with("DC.")
        || upper == "COMBAT.AC"
        || upper.starts_with("SAVE")
        || upper.starts_with("SKILL")
        || upper.contains("TOHIT")
        || upper.starts_with("WEAPON")
        || upper.starts_with("COMBAT.ATTACK")
        || upper.starts_with("ATTACK")
}

pub(super) fn add_target(state: &mut EffectState, target: &str, value: i32) {
    *state
        .external_modifiers
        .entry(target.to_string())
        .or_insert(0) += value;
}

pub(super) fn add_formula_target(state: &mut EffectState, pending: &PendingFormula, value: i32) {
    if is_typed_bonus_target(&pending.target) {
        state.typed_bonuses.push(TypedBonus {
            target: pending.target.clone(),
            value,
            bonus_type: pending.bonus_type.clone(),
            stack_key: pending.stack_key.clone(),
            source: pending.source_key.clone(),
        });
    } else {
        add_target(state, &pending.target, value);
    }
}

pub(super) fn variable_value(state: &EffectState, expression: &str) -> Option<i32> {
    if expression.eq_ignore_ascii_case("NativeShurikenWeaponFocus") {
        // Only resolved choices bound to the actual Weapon Focus entity count.
        // An unrelated free-form choice mentioning shuriken is insufficient.
        return Some(i32::from(
            state
                .choice_bindings
                .get("weapon_focus")
                .is_some_and(|choices| {
                    choices
                        .iter()
                        .any(|choice| choice.trim().eq_ignore_ascii_case("shuriken"))
                }),
        ));
    }
    struct PredicateScope<'a>(&'a EffectState);
    impl VariableResolver for PredicateScope<'_> {
        fn resolve(&self, name: &str) -> Option<FormulaValue> {
            if self.0.unresolved_variables.contains(name) {
                None
            } else {
                // raw PREVAR treats an absent (inactive) variable as zero.
                self.0.resolve(name).or(Some(FormulaValue::Int(0)))
            }
        }
    }
    let expression = bind_choices(expression, state, None);
    pcgen_formula::Formula::parse(&expression)
        .ok()?
        .eval_i32(&PredicateScope(state))
        .ok()
}

pub(super) fn seed_weapon_bonus(
    pack_index: &PackEffectIndex,
    proficiencies: &mut BTreeSet<String>,
    value: &str,
) {
    let token = normalized(value);
    if token.is_empty() {
        return;
    }
    if let Some(kind) = token
        .strip_prefix("type=")
        .or_else(|| token.strip_prefix("type."))
    {
        let kind = kind.trim().to_string();
        proficiencies.insert(format!("type.{kind}"));
        if let Some(items) = pack_index.weapon_prof_by_type.get(&kind) {
            proficiencies.extend(items.iter().cloned());
        }
    } else {
        proficiencies.insert(token);
    }
}

/// `ReachFacet.getReach`: the base reach plus `BONUS:COMBAT|REACH`.
pub(super) fn reach_value(state: &EffectState) -> i32 {
    let bonus: i32 = state
        .external_modifiers
        .iter()
        .filter(|(name, _)| name.eq_ignore_ascii_case("COMBAT.REACH"))
        .map(|(_, value)| *value)
        .sum();
    // `IntegerKey.REACH` is declared with a default of 5, and `getSafe` returns
    // that default when the race never set the key.
    state.reach_feet.unwrap_or(5) + bonus
}

/// Split a `DR:` value such as `5/Magic` into its amount and its type.
///
/// Evaluate against the preceding fixed-point state, just like the row's gate.
/// This permits class-granted formula DR without granting an unknown formula.
pub(super) fn split_damage_reduction(value: &str, state: &EffectState) -> Option<(i32, String)> {
    let (amount, kind) = value.rsplit_once('/')?;
    let amount = pcgen_formula::Formula::parse(amount.trim())
        .ok()?
        .eval_i32(state)
        .ok()?;
    let kind = kind.trim().to_ascii_lowercase();
    if kind.is_empty() || amount < 0 {
        return None;
    }
    Some((amount, kind))
}

/// `DamageReductionFacet.getDR`: the object's own reduction plus `BONUS:DR`.
pub(super) fn damage_reduction_value(state: &EffectState, kind: &str) -> i32 {
    let key = kind.trim().to_ascii_lowercase();
    let base = state.damage_reduction.get(&key).copied().unwrap_or(0);
    let target = format!("DR.{}", kind.trim());
    let bonus: i32 = state
        .external_modifiers
        .iter()
        .filter(|(name, _)| name.eq_ignore_ascii_case(&target))
        .map(|(_, value)| *value)
        .sum();
    base + bonus
}
