//! Thin v8 `EncounterLedger` pool adapters alongside touch-healing point-pool
//! resolution (remaining pool, clamping, half-HP thresholds, undead damage
//! branch, condition-cure exchange tables, ability-damage recovery) and shared
//! disease/poison/condition cleanup helpers.

use crate::{
    primitives::{ledger_error_to_engine_error, sla::validate_target_present},
    EngineError, EngineResult,
};
use pcgen_core::{
    class_play::{ClassPlay, TargetBody},
    combat::SpellCondition,
    encounter_ledger::{EncounterLedger, PoolKey, PoolState},
    mechanisms::{ActorId, PoolId, PoolResetCadence},
};
use std::collections::{BTreeMap, BTreeSet};

/// Snapshot of a tracked resource usage counter (`spent` vs `capacity`),
/// aligned with [`pcgen_core::encounter_ledger::PoolState`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DailyCounter {
    pub spent: u32,
    pub capacity: u32,
}

impl DailyCounter {
    /// Reads the current counter state for `key` from a legacy `daily` or `weekly` usage map.
    pub fn from_map(usage: &BTreeMap<String, u32>, key: &str, capacity: u32) -> Self {
        let spent = usage.get(key).copied().unwrap_or(0);
        Self { spent, capacity }
    }

    /// Adapts a v8 [`PoolState`] snapshot into a [`DailyCounter`].
    pub const fn from_pool_state(state: &PoolState) -> Self {
        Self {
            spent: state.spent,
            capacity: state.capacity,
        }
    }

    /// Converts this counter into a v8 [`PoolState`] for the given reset cadence.
    pub const fn to_pool_state(&self, cadence: PoolResetCadence) -> PoolState {
        PoolState {
            capacity: self.capacity,
            spent: self.spent,
            cadence,
        }
    }

    /// Reads `(actor, pool_id)` from `ledger.pools`, falling back to `0 / fallback_capacity`
    /// when the pool has not yet been registered.
    pub fn from_ledger(
        ledger: &EncounterLedger,
        actor: &ActorId,
        pool_id: &PoolId,
        fallback_capacity: u32,
    ) -> Self {
        ledger_pool_counter(ledger, actor, pool_id, fallback_capacity)
    }

    /// Remaining unspent uses or points (`0` once `spent >= capacity`),
    /// delegating directly to [`PoolState::remaining`].
    pub const fn remaining(&self) -> u32 {
        self.to_pool_state(PoolResetCadence::Daily).remaining()
    }

    /// Validates spending `amount` against `capacity` via [`EncounterLedger::spend_pool`]
    /// without mutating any caller map or ledger.
    pub fn preview_spend(&self, amount: u32, insufficient_message: &str) -> EngineResult<Self> {
        if self.spent > self.capacity {
            return Err(EngineError::rule_failure(insufficient_message));
        }
        let actor = ActorId::new("self");
        let pool_id = PoolId::new("counter");
        let mut ledger = EncounterLedger::new();
        sync_ledger_pool(
            &mut ledger,
            &actor,
            &pool_id,
            *self,
            PoolResetCadence::Daily,
        );
        ledger
            .spend_pool(&actor, &pool_id, amount, false)
            .map_err(|_| EngineError::rule_failure(insufficient_message))?;
        Ok(Self::from_ledger(&ledger, &actor, &pool_id, self.capacity))
    }

    /// Requires at least `needed` remaining uses/points in this counter.
    pub fn require_available(&self, needed: u32, insufficient_message: &str) -> EngineResult<()> {
        self.preview_spend(needed, insufficient_message).map(|_| ())
    }
}

/// Request to spend from a v8 [`EncounterLedger`] pool (registering it if absent).
#[derive(Debug, Clone, Copy)]
pub struct LedgerPoolSpendRequest<'a> {
    pub actor: &'a ActorId,
    pub pool_id: &'a PoolId,
    pub capacity: u32,
    pub amount: u32,
    pub cadence: PoolResetCadence,
    pub clamp_to_remaining: bool,
}

/// Registers or updates `(actor, pool_id)` in `ledger.pools` and synchronizes its
/// spent counter (`counter.spent.min(counter.capacity)`).
pub fn sync_ledger_pool(
    ledger: &mut EncounterLedger,
    actor: &ActorId,
    pool_id: &PoolId,
    counter: DailyCounter,
    cadence: PoolResetCadence,
) {
    ledger.register_pool(actor.clone(), pool_id.clone(), counter.capacity, cadence);
    if let Some(pool) = ledger
        .pools
        .get_mut(&PoolKey::new(actor.clone(), pool_id.clone()))
    {
        pool.spent = counter.spent.min(counter.capacity);
    }
}

/// Reads `(actor, pool_id)` from `ledger.pools` as a [`DailyCounter`].
pub fn ledger_pool_counter(
    ledger: &EncounterLedger,
    actor: &ActorId,
    pool_id: &PoolId,
    fallback_capacity: u32,
) -> DailyCounter {
    ledger
        .pools
        .get(&PoolKey::new(actor.clone(), pool_id.clone()))
        .map(DailyCounter::from_pool_state)
        .unwrap_or(DailyCounter {
            spent: 0,
            capacity: fallback_capacity,
        })
}

/// Ensures `(actor, pool_id)` is registered in `ledger` and spends `amount` via
/// [`EncounterLedger::spend_pool`], returning `(actual_spent, updated_counter)`.
pub fn spend_ledger_pool(
    ledger: &mut EncounterLedger,
    req: LedgerPoolSpendRequest<'_>,
) -> EngineResult<(u32, DailyCounter)> {
    let key = PoolKey::new(req.actor.clone(), req.pool_id.clone());
    if !ledger.pools.contains_key(&key) {
        ledger.register_pool(
            req.actor.clone(),
            req.pool_id.clone(),
            req.capacity,
            req.cadence,
        );
    }
    let spent = ledger
        .spend_pool(req.actor, req.pool_id, req.amount, req.clamp_to_remaining)
        .map_err(ledger_error_to_engine_error)?;
    let counter = ledger_pool_counter(ledger, req.actor, req.pool_id, req.capacity);
    Ok((spent, counter))
}

/// Mirrors `state.scene.health[target]` (`current`, `maximum`) onto `ledger.conditions[target]`,
/// returning `true` when an HP record was present.
pub fn sync_ledger_hp_from_play(
    ledger: &mut EncounterLedger,
    state: &ClassPlay,
    target: &str,
) -> bool {
    let Some(hp) = state.scene.health.get(target) else {
        return false;
    };
    let entry = ledger.conditions.entry(ActorId::new(target)).or_default();
    entry.max_hp = hp.maximum;
    entry.current_hp = hp.current;
    true
}

/// Validates and commits spending `amount` from `usage[key]` against `capacity`
/// via [`DailyCounter::preview_spend`], returning the updated [`DailyCounter`].
pub fn spend_daily_use(
    usage: &mut BTreeMap<String, u32>,
    key: &str,
    capacity: u32,
    amount: u32,
    insufficient_message: &str,
) -> EngineResult<DailyCounter> {
    let updated =
        DailyCounter::from_map(usage, key, capacity).preview_spend(amount, insufficient_message)?;
    usage.insert(key.into(), updated.spent);
    Ok(updated)
}

/// How a touch-healing pool interacts with undead recipients.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UndeadPoolBehavior {
    /// Undead receive no effect (e.g., Dragon Shaman Touch of Vitality).
    Unaffected,
    /// Positive energy deals damage equal to spent points to undead (e.g., Paladin Lay on Hands).
    Damages,
    /// Negative energy heals undead (e.g., negative-energy vitality pools).
    Heals,
}

/// Declarative rule specification for a touch-healing point pool.
#[derive(Debug, Clone, Copy)]
pub struct TouchHealingPoolSpec<'a> {
    pub pool_key: &'a str,
    pub daily_capacity: u32,
    pub max_single_touch: Option<u32>,
    pub clamp_to_remaining: bool,
    pub cap_half_hp: bool,
    pub undead_behavior: UndeadPoolBehavior,
    pub living_construct_half_effect: bool,
    pub condition_costs: Option<&'a BTreeMap<String, i32>>,
    pub supported_conditions: &'a [&'a str],
    pub ability_damage_point_cost: Option<i32>,
    pub negative_level_cost: Option<i32>,
    pub insufficient_points_message: &'a str,
}

/// Caller request against a touch-healing point pool.
#[derive(Debug, Clone, Copy)]
pub struct TouchHealingRequest<'a> {
    pub target: &'a str,
    pub healing_points: u32,
    pub conditions: &'a [String],
    pub ability_recovery: &'a BTreeMap<String, u32>,
    pub negative_levels: u32,
}

/// Resolved HP/undead delivery branch of a touch-healing pool spend.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TouchHealingEffect {
    HealedLiving {
        points_spent: u32,
        effective_hp: i64,
        capped_at_half_hp: bool,
    },
    DamagedUndead {
        points_spent: u32,
        damage: i64,
    },
    HealedUndead {
        points_spent: u32,
        effective_hp: i64,
        capped_at_half_hp: bool,
    },
    CuresOnly,
    UnaffectedUndead,
}

/// Typed plan produced by [`resolve_touch_healing_pool`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TouchHealingOutcome<'a> {
    pub counter_before: DailyCounter,
    pub counter_after: DailyCounter,
    pub total_points_spent: u32,
    pub healing_points_spent: u32,
    pub condition_points_spent: u32,
    pub ability_points_spent: u32,
    pub negative_level_points_spent: u32,
    pub selected_conditions: BTreeSet<&'a str>,
    pub living_construct: bool,
    pub effect: TouchHealingEffect,
}

/// Returns `true` when `name` is currently present on `target` via native
/// encounter conditions, active disease cases, or unresolved poison exposures.
pub fn condition_present_for_cure(state: &ClassPlay, target: &str, name: &str) -> bool {
    crate::combat::condition(state, target, name)
        || name == "blinded" && crate::combat::condition(state, target, "blind")
        || name == "diseased"
            && state
                .divine
                .necromancy
                .diseases
                .iter()
                .any(|case| case.target == target)
        || name == "poisoned"
            && state
                .combat
                .tactics
                .poison_exposures
                .iter()
                .enumerate()
                .any(|(index, exposure)| {
                    exposure.target == target
                        && (!state
                            .combat
                            .tactics
                            .poison_progress
                            .get(&index)
                            .is_some_and(|progress| {
                                progress.initial_resolved && progress.secondary_resolved
                            })
                            || crate::poison_use::has_temporary_effect(state, index))
                })
}

fn compute_condition_cure_cost<'a>(
    state: &ClassPlay,
    spec: &TouchHealingPoolSpec<'_>,
    req: &TouchHealingRequest<'a>,
) -> EngineResult<(BTreeSet<&'a str>, u32)> {
    let mut selected = BTreeSet::new();
    let mut cost = 0u32;
    for name in req.conditions {
        if !spec.supported_conditions.contains(&name.as_str()) || !selected.insert(name.as_str()) {
            return Err(EngineError::invalid_input(
                "Select each supported named condition once; negative levels require their separate cure logic",
            ));
        }
        if !condition_present_for_cure(state, req.target, name) {
            return Err(EngineError::rule_failure(format!(
                "No current native {name} condition on {}",
                req.target
            )));
        }
        let points = spec
            .condition_costs
            .and_then(|values| {
                values
                    .get(&format!("{name}_cost"))
                    .or_else(|| values.get(name.as_str()))
            })
            .copied()
            .ok_or_else(|| EngineError::rule_data("Condition cure cost unavailable"))?;
        let points =
            u32::try_from(points).map_err(|_| EngineError::rule_data("Invalid cure cost"))?;
        cost = cost
            .checked_add(points)
            .ok_or_else(|| EngineError::overflow("Vitality cost overflow"))?;
    }
    Ok((selected, cost))
}

fn compute_ability_recovery_cost(
    state: &ClassPlay,
    spec: &TouchHealingPoolSpec<'_>,
    req: &TouchHealingRequest<'_>,
    living_construct: bool,
) -> EngineResult<u32> {
    if req.ability_recovery.is_empty() {
        return Ok(0);
    }
    let raw_cost = spec
        .ability_damage_point_cost
        .ok_or_else(|| EngineError::rule_data("Ability recovery cost unavailable"))?;
    let multiplier = if living_construct && spec.living_construct_half_effect {
        2
    } else {
        1
    };
    let point_cost = u32::try_from(raw_cost)
        .map_err(|_| EngineError::rule_data("Invalid ability recovery cost"))?
        .checked_mul(multiplier)
        .ok_or_else(|| EngineError::overflow("Ability recovery cost overflow"))?;
    let actor = state
        .divine
        .necromancy
        .actors
        .get(req.target)
        .ok_or_else(|| EngineError::missing_evidence("Record recipient ability scores"))?;
    let mut cost = 0u32;
    for (ability, amount) in req.ability_recovery {
        if !matches!(
            ability.as_str(),
            "STR" | "DEX" | "CON" | "INT" | "WIS" | "CHA"
        ) || *amount == 0
            || *amount > actor.damage.get(ability).copied().unwrap_or(0)
        {
            return Err(EngineError::invalid_input(
                "Recovery must select positive existing ability damage; permanent drain cannot be healed",
            ));
        }
        cost = amount
            .checked_mul(point_cost)
            .and_then(|points| cost.checked_add(points))
            .ok_or_else(|| EngineError::overflow("Vitality ability recovery cost overflow"))?;
    }
    Ok(cost)
}

fn compute_negative_level_cost(
    state: &ClassPlay,
    spec: &TouchHealingPoolSpec<'_>,
    req: &TouchHealingRequest<'_>,
) -> EngineResult<u32> {
    if req.negative_levels == 0 {
        return Ok(0);
    }
    let available = crate::necromancy::negative_levels(state, req.target);
    if i64::from(req.negative_levels) > i64::from(available) {
        return Err(EngineError::rule_failure(
            "Removal exceeds current negative levels; permanent experience-level loss cannot be restored",
        ));
    }
    let per_level = spec
        .negative_level_cost
        .ok_or_else(|| EngineError::rule_data("Negative-level cure cost unavailable"))?;
    let per_level = u32::try_from(per_level)
        .map_err(|_| EngineError::rule_data("Invalid negative-level cure cost"))?;
    req.negative_levels
        .checked_mul(per_level)
        .ok_or_else(|| EngineError::overflow("Negative-level cure cost overflow"))
}

fn compute_effective_hp(
    state: &ClassPlay,
    target: &str,
    raw_hp: i64,
    cap_half_hp: bool,
) -> (i64, bool) {
    if !cap_half_hp {
        return (raw_hp, false);
    }
    let Some(hp) = state.scene.health.get(target) else {
        return (raw_hp, false);
    };
    let half_cap = hp.maximum / 2;
    let headroom = (half_cap - hp.current).max(0);
    let effective = raw_hp.min(headroom);
    (effective, effective < raw_hp || hp.current >= half_cap)
}

/// Validates and plans a touch-healing pool spend (remaining pool calculation,
/// single-touch bounds/clamping, half-HP threshold rules, undead damage branch,
/// condition-cure point-exchange tables, ability-damage recovery, and negative
/// levels) without mutating `state`.
pub fn resolve_touch_healing_pool<'a>(
    state: &ClassPlay,
    spec: &TouchHealingPoolSpec<'_>,
    req: &TouchHealingRequest<'a>,
) -> EngineResult<TouchHealingOutcome<'a>> {
    if req.conditions.len() > 10
        || req.ability_recovery.len() > 6
        || spec
            .max_single_touch
            .is_some_and(|max| req.healing_points > max)
        || req.healing_points == 0
            && req.conditions.is_empty()
            && req.ability_recovery.is_empty()
            && req.negative_levels == 0
    {
        return Err(EngineError::invalid_input(
            "Choose positive healing and/or bounded cures",
        ));
    }
    let actor = validate_target_present(state, req.target, "Register recipient")?;
    if actor.dead {
        return Err(EngineError::rule_failure("Target is dead or destroyed"));
    }
    let living_construct = actor.body == TargetBody::LivingConstruct;
    let is_undead =
        actor.body == TargetBody::Undead || actor.creature_type.eq_ignore_ascii_case("undead");

    let (selected_conditions, condition_points_spent) =
        compute_condition_cure_cost(state, spec, req)?;
    let ability_points_spent = compute_ability_recovery_cost(state, spec, req, living_construct)?;
    let negative_level_points_spent = compute_negative_level_cost(state, spec, req)?;
    let cure_cost = condition_points_spent
        .checked_add(ability_points_spent)
        .and_then(|value| value.checked_add(negative_level_points_spent))
        .ok_or_else(|| EngineError::overflow("Vitality cost overflow"))?;

    let counter_before = DailyCounter::from_map(
        &state.scene.resources.daily,
        spec.pool_key,
        spec.daily_capacity,
    );
    if is_undead && spec.undead_behavior == UndeadPoolBehavior::Unaffected && cure_cost == 0 {
        return Ok(TouchHealingOutcome {
            counter_before,
            counter_after: counter_before,
            total_points_spent: 0,
            healing_points_spent: 0,
            condition_points_spent: 0,
            ability_points_spent: 0,
            negative_level_points_spent: 0,
            selected_conditions,
            living_construct,
            effect: TouchHealingEffect::UnaffectedUndead,
        });
    }

    let requested_hp = if is_undead && spec.undead_behavior == UndeadPoolBehavior::Unaffected {
        0
    } else {
        req.healing_points
    };
    if counter_before.spent > counter_before.capacity {
        return Err(EngineError::rule_failure(spec.insufficient_points_message));
    }
    let actor_id = ActorId::new("self");
    let pool_id = PoolId::new(spec.pool_key);
    let mut staged_ledger = EncounterLedger::new();
    sync_ledger_pool(
        &mut staged_ledger,
        &actor_id,
        &pool_id,
        counter_before,
        PoolResetCadence::Daily,
    );
    if cure_cost > 0 {
        staged_ledger
            .spend_pool(&actor_id, &pool_id, cure_cost, false)
            .map_err(|_| EngineError::rule_failure(spec.insufficient_points_message))?;
    }
    let healing_points_spent = if requested_hp > 0 {
        let spent = staged_ledger
            .spend_pool(&actor_id, &pool_id, requested_hp, spec.clamp_to_remaining)
            .map_err(|_| EngineError::rule_failure(spec.insufficient_points_message))?;
        if spent == 0 {
            return Err(EngineError::rule_failure(spec.insufficient_points_message));
        }
        spent
    } else {
        0
    };
    let total_points_spent = cure_cost
        .checked_add(healing_points_spent)
        .ok_or_else(|| EngineError::overflow("Vitality cost overflow"))?;
    let counter_after =
        DailyCounter::from_ledger(&staged_ledger, &actor_id, &pool_id, spec.daily_capacity);

    let effect = if healing_points_spent == 0 {
        TouchHealingEffect::CuresOnly
    } else if is_undead {
        match spec.undead_behavior {
            UndeadPoolBehavior::Damages => TouchHealingEffect::DamagedUndead {
                points_spent: healing_points_spent,
                damage: i64::from(healing_points_spent),
            },
            UndeadPoolBehavior::Heals => {
                let (effective_hp, capped_at_half_hp) = compute_effective_hp(
                    state,
                    req.target,
                    i64::from(healing_points_spent),
                    spec.cap_half_hp,
                );
                TouchHealingEffect::HealedUndead {
                    points_spent: healing_points_spent,
                    effective_hp,
                    capped_at_half_hp,
                }
            }
            UndeadPoolBehavior::Unaffected => TouchHealingEffect::UnaffectedUndead,
        }
    } else {
        let raw_hp = i64::from(if living_construct && spec.living_construct_half_effect {
            healing_points_spent / 2
        } else {
            healing_points_spent
        });
        let (effective_hp, capped_at_half_hp) =
            compute_effective_hp(state, req.target, raw_hp, spec.cap_half_hp);
        TouchHealingEffect::HealedLiving {
            points_spent: healing_points_spent,
            effective_hp,
            capped_at_half_hp,
        }
    };

    Ok(TouchHealingOutcome {
        counter_before,
        counter_after,
        total_points_spent,
        healing_points_spent,
        condition_points_spent,
        ability_points_spent,
        negative_level_points_spent,
        selected_conditions,
        living_construct,
        effect,
    })
}

/// Returns `true` when `target` has any active disease case blocked by a
/// special cure restriction in `state.scene.disease_cure_blocks`.
pub fn has_blocked_disease(state: &ClassPlay, target: &str) -> bool {
    state.divine.necromancy.diseases.iter().any(|case| {
        case.target == target
            && state
                .scene
                .disease_cure_blocks
                .get(target)
                .is_some_and(|blocked| {
                    blocked
                        .iter()
                        .any(|name| name.eq_ignore_ascii_case(&case.rule.name))
                })
    })
}

/// Removes unblocked disease cases on `target` (also honoring
/// `remove_disease_minimum` when `min_caster_level` is `Some(cl)`).
/// Returns `(removed_count, remaining_count)`.
pub fn cure_unblocked_diseases(
    state: &mut ClassPlay,
    target: &str,
    min_caster_level: Option<i32>,
) -> (usize, usize) {
    let blocked = state
        .scene
        .disease_cure_blocks
        .get(target)
        .cloned()
        .unwrap_or_default();
    let before = state.divine.necromancy.diseases.len();
    state.divine.necromancy.diseases.retain(|case| {
        case.target != target
            || blocked
                .iter()
                .any(|name| name.eq_ignore_ascii_case(&case.rule.name))
            || min_caster_level.is_some_and(|cl| {
                case.remove_disease_minimum
                    .as_ref()
                    .is_some_and(|minimum| i64::from(cl) < i64::from(minimum.caster_level))
            })
    });
    let removed = before - state.divine.necromancy.diseases.len();
    let remaining = state
        .divine
        .necromancy
        .diseases
        .iter()
        .filter(|case| case.target == target)
        .count();
    (removed, remaining)
}

/// Closes all unresolved recorded poison exposures on `target` and ends any
/// exposure-bound temporary poison effects. Returns `(closed_exposures, ended_temp_effects)`.
pub fn close_poison_exposures(state: &mut ClassPlay, target: &str) -> (usize, usize) {
    let mut closed = 0;
    let tactics = &mut state.combat.tactics;
    for (index, exposure) in tactics.poison_exposures.iter().enumerate() {
        if exposure.target != target {
            continue;
        }
        let progress = tactics.poison_progress.entry(index).or_default();
        if !progress.initial_resolved || !progress.secondary_resolved {
            closed += 1;
        }
        progress.initial_resolved = true;
        progress.secondary_resolved = true;
    }
    let ended = crate::poison_use::end_temporary_effects(state, target);
    (closed, ended)
}

/// Specification for clearing stunned/dazed/fatigued condition timers & riders.
#[derive(Debug, Clone, Copy)]
pub struct ConditionTimerCleanup<'a> {
    pub clear_stunned: bool,
    pub clear_dazed: bool,
    pub clear_fatigued: bool,
    pub stunned_reason: &'a str,
    pub dazed_reason: &'a str,
}

/// Clears native stunned/dazed/fatigued timers and source-bound monk/devoted riders.
pub fn clear_condition_timers(
    state: &mut ClassPlay,
    target: &str,
    cleanup: ConditionTimerCleanup<'_>,
) {
    if cleanup.clear_stunned {
        state.combat.tactics.stunned_until.remove(target);
        crate::monk_actions::end_stunning_fist_stuns(state, target, cleanup.stunned_reason);
    }
    if cleanup.clear_dazed {
        state.combat.tactics.dazed_until.remove(target);
        crate::class_actions::end_devoted_dazes(state, target, cleanup.dazed_reason);
    }
    if target == "self" && cleanup.clear_fatigued {
        state.scene.encounter.fatigued = false;
    }
}

/// Matches a [`SpellCondition`] against its lowercase condition string key.
pub fn spell_condition_matches_name(condition: &SpellCondition, name: &str) -> bool {
    matches!(
        (condition, name),
        (SpellCondition::Nauseated, "nauseated")
            | (SpellCondition::Blinded, "blinded")
            | (SpellCondition::Confused, "confused")
            | (SpellCondition::Fatigued, "fatigued")
            | (SpellCondition::Sickened, "sickened")
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use pcgen_core::{
        class_play::{EncounterCondition, HitPoints, SceneActor},
        necromancy::AfflictedActor,
    };

    fn test_actor(body: TargetBody, creature_type: &str, allied: bool) -> SceneActor {
        SceneActor {
            body,
            creature_type: creature_type.into(),
            dead: false,
            allied,
            willing: allied,
            unconscious: false,
            x: 0,
            y: 0,
            space: 5,
            touch_reach_feet: 5,
            path: pcgen_core::class_play::TargetPath::Clear,
        }
    }

    fn test_state() -> ClassPlay {
        let mut state = ClassPlay::default();
        state.scene.actors.insert(
            "ally".into(),
            test_actor(TargetBody::Living, "humanoid", true),
        );
        state.scene.health.insert(
            "ally".into(),
            HitPoints {
                current: 20,
                maximum: 60,
                temporary: 0,
                stable: true,
            },
        );
        state.scene.actors.insert(
            "undead".into(),
            test_actor(TargetBody::Undead, "undead", false),
        );
        state.scene.actors.insert(
            "warforged".into(),
            test_actor(TargetBody::LivingConstruct, "construct", true),
        );
        state.scene.health.insert(
            "warforged".into(),
            HitPoints {
                current: 10,
                maximum: 50,
                temporary: 0,
                stable: true,
            },
        );
        state
    }

    #[test]
    fn daily_counter_tracks_remaining_spend_and_overflow() {
        let mut usage = BTreeMap::new();
        let initial = DailyCounter::from_map(&usage, "pool", 20);
        assert_eq!(initial.spent, 0);
        assert_eq!(initial.remaining(), 20);

        let after_first = spend_daily_use(&mut usage, "pool", 20, 12, "insufficient")
            .expect("first spend succeeds");
        assert_eq!(after_first.spent, 12);
        assert_eq!(after_first.remaining(), 8);

        let overspend = spend_daily_use(&mut usage, "pool", 20, 9, "insufficient")
            .expect_err("overspend must fail");
        assert_eq!(overspend, EngineError::rule_failure("insufficient"));
        assert_eq!(usage["pool"], 12);

        let overflow = DailyCounter {
            spent: u32::MAX,
            capacity: u32::MAX,
        }
        .preview_spend(1, "overflow")
        .expect_err("u32::MAX + 1 must fail");
        assert_eq!(overflow, EngineError::rule_failure("overflow"));
    }

    #[test]
    fn touch_pool_supports_clamping_half_hp_threshold_and_undead_damage() {
        let mut state = test_state();
        state
            .scene
            .resources
            .daily
            .insert("Paladin: Lay on Hands".into(), 15);
        let spec = TouchHealingPoolSpec {
            pool_key: "Paladin: Lay on Hands",
            daily_capacity: 20,
            max_single_touch: None,
            clamp_to_remaining: true,
            cap_half_hp: true,
            undead_behavior: UndeadPoolBehavior::Damages,
            living_construct_half_effect: false,
            condition_costs: None,
            supported_conditions: &[],
            ability_damage_point_cost: None,
            negative_level_cost: None,
            insufficient_points_message: "Insufficient Lay on Hands points",
        };
        let empty_ability = BTreeMap::new();

        // Requested 12 with 5 remaining clamps to 5; HP 20/60 half-cap is 30 -> heals 5 uncapped.
        let clamped = resolve_touch_healing_pool(
            &state,
            &spec,
            &TouchHealingRequest {
                target: "ally",
                healing_points: 12,
                conditions: &[],
                ability_recovery: &empty_ability,
                negative_levels: 0,
            },
        )
        .expect("clamped spend resolves");
        assert_eq!(clamped.healing_points_spent, 5);
        assert_eq!(clamped.counter_after.remaining(), 0);
        assert_eq!(
            clamped.effect,
            TouchHealingEffect::HealedLiving {
                points_spent: 5,
                effective_hp: 5,
                capped_at_half_hp: false,
            }
        );

        // At HP 28/60, half-HP threshold (30) caps effective HP to 2 even when 5 points are spent.
        if let Some(hp) = state.scene.health.get_mut("ally") {
            hp.current = 28;
        }
        let capped = resolve_touch_healing_pool(
            &state,
            &spec,
            &TouchHealingRequest {
                target: "ally",
                healing_points: 5,
                conditions: &[],
                ability_recovery: &empty_ability,
                negative_levels: 0,
            },
        )
        .expect("half-HP threshold resolves");
        assert_eq!(
            capped.effect,
            TouchHealingEffect::HealedLiving {
                points_spent: 5,
                effective_hp: 2,
                capped_at_half_hp: true,
            }
        );

        // Undead branch deals damage equal to spent points.
        let undead = resolve_touch_healing_pool(
            &state,
            &spec,
            &TouchHealingRequest {
                target: "undead",
                healing_points: 10,
                conditions: &[],
                ability_recovery: &empty_ability,
                negative_levels: 0,
            },
        )
        .expect("undead damage branch resolves");
        assert_eq!(
            undead.effect,
            TouchHealingEffect::DamagedUndead {
                points_spent: 5,
                damage: 5,
            }
        );

        // Exhausted pool rejects further healing even with clamping enabled.
        state
            .scene
            .resources
            .daily
            .insert("Paladin: Lay on Hands".into(), 20);
        let empty_err = resolve_touch_healing_pool(
            &state,
            &spec,
            &TouchHealingRequest {
                target: "ally",
                healing_points: 3,
                conditions: &[],
                ability_recovery: &empty_ability,
                negative_levels: 0,
            },
        )
        .expect_err("exhausted pool must fail");
        assert_eq!(
            empty_err,
            EngineError::rule_failure("Insufficient Lay on Hands points")
        );
    }

    #[test]
    fn touch_pool_condition_exchange_ability_recovery_and_living_construct_rules() {
        let mut state = test_state();
        state.scene.encounter.conditions.push(EncounterCondition {
            source: "Trap".into(),
            target: "warforged".into(),
            name: "stunned".into(),
            remaining_seconds: Some(6),
            aura_radius_feet: None,
        });
        state.divine.necromancy.actors.insert(
            "warforged".into(),
            AfflictedActor {
                scores: BTreeMap::from([("STR".into(), 16)]),
                damage: BTreeMap::from([("STR".into(), 3)]),
                ..AfflictedActor::default()
            },
        );
        let cure_table = BTreeMap::from([
            ("stunned_cost".into(), 10),
            ("dazed_cost".into(), 5),
            ("ability_damage_point_cost".into(), 5),
        ]);
        let spec = TouchHealingPoolSpec {
            pool_key: "Dragon Shaman: Touch of Vitality",
            daily_capacity: 60,
            max_single_touch: Some(1_000_000),
            clamp_to_remaining: false,
            cap_half_hp: false,
            undead_behavior: UndeadPoolBehavior::Unaffected,
            living_construct_half_effect: true,
            condition_costs: Some(&cure_table),
            supported_conditions: &["dazed", "stunned"],
            ability_damage_point_cost: Some(5),
            negative_level_cost: Some(20),
            insufficient_points_message: "Insufficient Touch of Vitality points",
        };
        let ability_req = BTreeMap::from([("STR".into(), 2u32)]);
        let conds = vec!["stunned".to_string()];

        // Living construct: 9 healing points -> 4 HP; stunned -> 10 pts; 2 STR dmg -> 2*5*2 = 20 pts; total 39.
        let outcome = resolve_touch_healing_pool(
            &state,
            &spec,
            &TouchHealingRequest {
                target: "warforged",
                healing_points: 9,
                conditions: &conds,
                ability_recovery: &ability_req,
                negative_levels: 0,
            },
        )
        .expect("living construct combined touch resolves");
        assert_eq!(outcome.healing_points_spent, 9);
        assert_eq!(outcome.condition_points_spent, 10);
        assert_eq!(outcome.ability_points_spent, 20);
        assert_eq!(outcome.total_points_spent, 39);
        assert_eq!(outcome.counter_after.remaining(), 21);
        assert_eq!(
            outcome.effect,
            TouchHealingEffect::HealedLiving {
                points_spent: 9,
                effective_hp: 4,
                capped_at_half_hp: false,
            }
        );

        // Undead target under Unaffected spends 0 points.
        let empty_ability = BTreeMap::new();
        let unaffected = resolve_touch_healing_pool(
            &state,
            &spec,
            &TouchHealingRequest {
                target: "undead",
                healing_points: 10,
                conditions: &[],
                ability_recovery: &empty_ability,
                negative_levels: 0,
            },
        )
        .expect("unaffected undead resolves without spending points");
        assert_eq!(unaffected.total_points_spent, 0);
        assert_eq!(unaffected.effect, TouchHealingEffect::UnaffectedUndead);

        // Duplicate condition or missing native condition rejected cleanly.
        let dup_conds = vec!["stunned".to_string(), "stunned".to_string()];
        assert!(matches!(
            resolve_touch_healing_pool(
                &state,
                &spec,
                &TouchHealingRequest {
                    target: "warforged",
                    healing_points: 0,
                    conditions: &dup_conds,
                    ability_recovery: &empty_ability,
                    negative_levels: 0,
                }
            ),
            Err(EngineError::InvalidInput(_))
        ));
        let missing_conds = vec!["dazed".to_string()];
        assert!(matches!(
            resolve_touch_healing_pool(
                &state,
                &spec,
                &TouchHealingRequest {
                    target: "warforged",
                    healing_points: 0,
                    conditions: &missing_conds,
                    ability_recovery: &empty_ability,
                    negative_levels: 0,
                }
            ),
            Err(EngineError::RuleFailure(_))
        ));

        // Exceeding existing ability damage rejected as InvalidInput.
        let too_much_str = BTreeMap::from([("STR".into(), 4u32)]);
        assert!(matches!(
            resolve_touch_healing_pool(
                &state,
                &spec,
                &TouchHealingRequest {
                    target: "warforged",
                    healing_points: 0,
                    conditions: &[],
                    ability_recovery: &too_much_str,
                    negative_levels: 0,
                }
            ),
            Err(EngineError::InvalidInput(_))
        ));
    }

    #[test]
    fn shared_disease_poison_timer_and_undead_heal_helpers_work() {
        let mut state = test_state();
        state.scene.health.insert(
            "undead".into(),
            HitPoints {
                current: 10,
                maximum: 40,
                temporary: 0,
                stable: true,
            },
        );
        let empty_ability = BTreeMap::new();
        let neg_spec = TouchHealingPoolSpec {
            pool_key: "NegativePool",
            daily_capacity: 30,
            max_single_touch: None,
            clamp_to_remaining: false,
            cap_half_hp: true,
            undead_behavior: UndeadPoolBehavior::Heals,
            living_construct_half_effect: false,
            condition_costs: None,
            supported_conditions: &[],
            ability_damage_point_cost: None,
            negative_level_cost: Some(20),
            insufficient_points_message: "Insufficient pool",
        };
        let undead_heal = resolve_touch_healing_pool(
            &state,
            &neg_spec,
            &TouchHealingRequest {
                target: "undead",
                healing_points: 15,
                conditions: &[],
                ability_recovery: &empty_ability,
                negative_levels: 0,
            },
        )
        .expect("negative pool heals undead with half-HP cap");
        assert_eq!(
            undead_heal.effect,
            TouchHealingEffect::HealedUndead {
                points_spent: 15,
                effective_hp: 10,
                capped_at_half_hp: true,
            }
        );

        // Negative level removal exceeds available (0) -> RuleFailure.
        assert!(matches!(
            resolve_touch_healing_pool(
                &state,
                &neg_spec,
                &TouchHealingRequest {
                    target: "ally",
                    healing_points: 0,
                    conditions: &[],
                    ability_recovery: &empty_ability,
                    negative_levels: 1,
                }
            ),
            Err(EngineError::RuleFailure(_))
        ));

        // Disease blocking & CL minimum filtering.
        let mut restricted = pcgen_core::necromancy::DiseaseCase {
            remove_disease_minimum: Some(pcgen_core::necromancy::DiseaseCureMinimum {
                caster_level: 10,
                source: "SRD".into(),
            }),
            origin: pcgen_core::necromancy::AfflictionOrigin::default(),
            origin_source: "SRD".into(),
            target: "ally".into(),
            rule: pcgen_core::necromancy::DiseaseRule {
                name: "Mummy Rot".into(),
                dc: 16,
                damage: BTreeMap::new(),
                blindness: false,
                drain: false,
            },
            due: 0,
            successes: 0,
        };
        let ordinary = pcgen_core::necromancy::DiseaseCase {
            remove_disease_minimum: None,
            origin: pcgen_core::necromancy::AfflictionOrigin::default(),
            origin_source: "SRD".into(),
            target: "ally".into(),
            rule: pcgen_core::necromancy::DiseaseRule {
                name: "Filth Fever".into(),
                dc: 12,
                damage: BTreeMap::new(),
                blindness: false,
                drain: false,
            },
            due: 0,
            successes: 0,
        };
        state.divine.necromancy.diseases.push(restricted.clone());
        state.divine.necromancy.diseases.push(ordinary);
        state
            .scene
            .disease_cure_blocks
            .insert("ally".into(), vec!["Mummy Rot".into()]);
        assert!(has_blocked_disease(&state, "ally"));
        assert!(condition_present_for_cure(&state, "ally", "diseased"));
        let (removed, remaining) = cure_unblocked_diseases(&mut state, "ally", Some(8));
        assert_eq!((removed, remaining), (1, 1));
        state.scene.disease_cure_blocks.clear();
        assert!(!has_blocked_disease(&state, "ally"));
        // Still blocked by CL 10 minimum at CL 8, cured at CL 10.
        assert_eq!(cure_unblocked_diseases(&mut state, "ally", Some(8)), (0, 1));
        assert_eq!(
            cure_unblocked_diseases(&mut state, "ally", Some(10)),
            (1, 0)
        );
        restricted.remove_disease_minimum = None;
        state.divine.necromancy.diseases.push(restricted);
        assert_eq!(cure_unblocked_diseases(&mut state, "ally", None), (1, 0));

        // Poison closure, timers, and spell condition matcher.
        state
            .combat
            .tactics
            .poison_exposures
            .push(pcgen_core::tactics::PoisonExposure {
                origin: pcgen_core::necromancy::AfflictionOrigin::default(),
                origin_source: "trap".into(),
                poison: pcgen_core::tactics::WeaponPoison {
                    dose_id: "d1".into(),
                    name: "Blue Whinnis".into(),
                    source: "SRD".into(),
                    kind: pcgen_core::tactics::WeaponPoisonKind::Injury,
                },
                target: "ally".into(),
                seconds: 0,
                circumstance: "dart trap".into(),
            });
        assert!(condition_present_for_cure(&state, "ally", "poisoned"));
        let (closed, ended) = close_poison_exposures(&mut state, "ally");
        assert_eq!((closed, ended), (1, 0));
        assert!(!condition_present_for_cure(&state, "ally", "poisoned"));

        state.combat.tactics.stunned_until.insert("self".into(), 30);
        state.combat.tactics.dazed_until.insert("self".into(), 30);
        state.scene.encounter.fatigued = true;
        clear_condition_timers(
            &mut state,
            "self",
            ConditionTimerCleanup {
                clear_stunned: true,
                clear_dazed: true,
                clear_fatigued: true,
                stunned_reason: "test",
                dazed_reason: "test",
            },
        );
        assert!(!state.combat.tactics.stunned_until.contains_key("self"));
        assert!(!state.combat.tactics.dazed_until.contains_key("self"));
        assert!(!state.scene.encounter.fatigued);
        assert!(spell_condition_matches_name(
            &SpellCondition::Confused,
            "confused"
        ));
        assert!(!spell_condition_matches_name(
            &SpellCondition::Blinded,
            "dazed"
        ));
    }

    #[test]
    fn ledger_pool_adapters_delegate_spend_clamp_and_hp_sync() {
        let state = test_state();
        let mut ledger = EncounterLedger::new();
        let actor = ActorId::new("self");
        let pool_id = PoolId::new("lay_on_hands");

        let (spent, after) = spend_ledger_pool(
            &mut ledger,
            LedgerPoolSpendRequest {
                actor: &actor,
                pool_id: &pool_id,
                capacity: 10,
                amount: 6,
                cadence: PoolResetCadence::Daily,
                clamp_to_remaining: false,
            },
        )
        .expect("ledger pool spend succeeds");
        assert_eq!(spent, 6);
        assert_eq!(after.remaining(), 4);

        let (clamped, final_counter) = spend_ledger_pool(
            &mut ledger,
            LedgerPoolSpendRequest {
                actor: &actor,
                pool_id: &pool_id,
                capacity: 10,
                amount: 9,
                cadence: PoolResetCadence::Daily,
                clamp_to_remaining: true,
            },
        )
        .expect("clamped ledger spend succeeds");
        assert_eq!(clamped, 4);
        assert_eq!(final_counter.remaining(), 0);
        assert_eq!(
            DailyCounter::from_ledger(&ledger, &actor, &pool_id, 10),
            DailyCounter {
                spent: 10,
                capacity: 10
            }
        );

        assert!(sync_ledger_hp_from_play(&mut ledger, &state, "ally"));
        assert_eq!(
            ledger
                .conditions
                .get(&ActorId::new("ally"))
                .map(|c| (c.current_hp, c.max_hp)),
            Some((20, 60))
        );
    }
}
