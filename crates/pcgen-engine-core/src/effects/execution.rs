//! Fixed-point effect execution, grant closure, action application, and
//! post-closure derived formula evaluation.

use super::bonuses::{
    add_formula_target, add_target, is_typed_bonus_target, seed_weapon_bonus,
    split_damage_reduction,
};
use super::choices::{apply_choose, bind_choices};
use super::index::{
    class_progression_for, class_progression_is_populated, find_entity, PackEffectIndex,
};
use super::predicates::{effect_condition_holds, predicate_holds};
use super::seed::build_initial_effect_state;
use super::state::{normalized, EffectState, PendingFormula, TypedBonus};
use crate::draft::CharacterDraft;
use pcgen_core::{
    CompiledEntity, CompiledRulePack, Effect, EffectAction, EntityCategory, EntityId,
    ModifierOperation,
};
use std::collections::{BTreeMap, BTreeSet};

/// Apply all effects reachable from the draft.
///
/// Standalone calls build a fresh `PackEffectIndex` from `pack` so in-place
/// mutations to an unowned `CompiledRulePack` can never observe stale cached
/// index data. Callers holding an [`crate::Engine`] should prefer
/// [`crate::Engine::apply_effects`] to reuse the engine's immutable index cache.
pub fn apply_effects(pack: &CompiledRulePack, draft: &CharacterDraft) -> EffectState {
    let pack_index = PackEffectIndex::build(pack);
    apply_effects_with_index(pack, draft, &pack_index)
}

pub fn apply_effects_with_index(
    pack: &CompiledRulePack,
    draft: &CharacterDraft,
    pack_index: &PackEffectIndex,
) -> EffectState {
    if draft
        .equipment
        .iter()
        .any(|item| crate::play_queries::druid_actions::equipment_is_melded(draft, item))
    {
        let mut available = draft.clone();
        available
            .equipment
            .retain(|item| !crate::play_queries::druid_actions::equipment_is_melded(draft, item));
        available.equip_slots.retain(|item, _| {
            !crate::play_queries::druid_actions::equipment_is_melded(draft, item)
        });
        return apply_effects_with_index(pack, &available, pack_index);
    }
    if draft.build_history.is_some() {
        return match draft.materialized() {
            Ok(d) => apply_effects_with_index(pack, &d, pack_index),
            Err(error) => {
                let mut state = EffectState::default();
                state.push_diagnostic(
                    crate::snapshot::SnapshotDomain::CoreStats,
                    error.to_string(),
                );
                state
            }
        };
    }
    // Retract only this class source before seeding identity and prerequisites.
    // Independent general/Scout Skill Focus acquisitions remain in the draft.
    if !draft.dragon_skill_focus.is_empty()
        && !crate::play_queries::dragon_aura::compatible_totem(pack, draft)
    {
        let mut available = draft.clone();
        available.dragon_skill_focus.clear();
        return apply_effects_with_index(pack, &available, pack_index);
    }

    let (initial, seed) = build_initial_effect_state(pack, pack_index, draft);
    run_effect_fixed_point(pack, pack_index, draft, &initial, seed)
}

/// Conditions read the previous complete result; every round is rebuilt
/// from the same seed, so an invalidated gate retracts its effects. The
/// activation signature is finite: recurrence is a rule cycle, not a reason
/// to keep adding bonuses or impose an arbitrary iteration limit.
fn run_effect_fixed_point(
    pack: &CompiledRulePack,
    pack_index: &PackEffectIndex,
    draft: &CharacterDraft,
    initial: &[usize],
    seed: EffectState,
) -> EffectState {
    let mut previous = seed.clone();
    let mut seen = BTreeSet::new();
    let mut last = None;
    loop {
        let (mut next, signature) =
            execute_effects(pack, pack_index, draft, initial, seed.clone(), &previous);
        if last.as_ref() == Some(&signature) {
            return next;
        }
        if !seen.insert(signature.clone()) {
            next.push_diagnostic(
                crate::snapshot::SnapshotDomain::CoreStats,
                "effect activation dependency cycle; conditional effects have no stable result",
            );
            return next;
        }
        last = Some(signature);
        previous = next;
    }
}

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
struct Activation {
    entities: BTreeSet<usize>,
    effects: BTreeSet<(usize, usize)>,
    variants: BTreeSet<(String, usize)>,
    damage_reduction: BTreeMap<String, i32>,
    grants: BTreeSet<String>,
    choices: BTreeMap<String, String>,
    bindings: BTreeMap<String, Vec<String>>,
}

struct ExecutionContext<'a> {
    pack: &'a CompiledRulePack,
    pack_index: &'a PackEffectIndex,
    draft: &'a CharacterDraft,
    state: &'a mut EffectState,
    condition_state: &'a EffectState,
    variables: &'a mut crate::variables::VariableProgram,
    pending_formulas: &'a mut Vec<PendingFormula>,
    active: &'a mut BTreeSet<usize>,
    queued: &'a mut BTreeSet<usize>,
    changed: bool,
}

fn execute_effects(
    pack: &CompiledRulePack,
    pack_index: &PackEffectIndex,
    draft: &CharacterDraft,
    initial: &[usize],
    mut state: EffectState,
    condition_state: &EffectState,
) -> (EffectState, Activation) {
    let mut applied = BTreeSet::new();
    let mut active: BTreeSet<usize> = BTreeSet::new();
    let mut queued: BTreeSet<usize> = initial.iter().copied().collect();
    let mut processed_variant_effects: BTreeSet<(String, usize)> = BTreeSet::new();

    // Formula consumers such as PowerAttackMax use the same stable BAB as
    // prerequisite predicates. Each fixed-point round reads the prior result.
    state
        .variables
        .insert("BAB".into(), condition_state.total_bab);

    state.location_facts = collect_location_facts(pack, initial);
    state.damage_reduction =
        collect_damage_reduction(pack, pack_index, draft, initial, condition_state);
    state.reach_feet = resolve_base_reach(pack, initial);

    let mut variables = crate::variables::VariableProgram::default();
    let mut pending_formulas: Vec<PendingFormula> = Vec::new();

    // Fixed-point closure over granted entities and variant effects.
    {
        let mut ctx = ExecutionContext {
            pack,
            pack_index,
            draft,
            state: &mut state,
            condition_state,
            variables: &mut variables,
            pending_formulas: &mut pending_formulas,
            active: &mut active,
            queued: &mut queued,
            changed: false,
        };
        ctx.run_closure_loop(&mut applied, &mut processed_variant_effects);
    }

    variables.evaluate(&mut state);
    evaluate_spell_resistance(pack, &active, &mut state);
    evaluate_derived_bab_and_saves(pack, draft, initial, &mut state);
    evaluate_pending_formulas(pending_formulas, &mut state);

    let signature = Activation {
        entities: active,
        effects: applied,
        variants: processed_variant_effects,
        damage_reduction: state.damage_reduction.clone(),
        grants: state.active_abilities.clone(),
        choices: state.choices.clone(),
        bindings: state.choice_bindings.clone(),
    };
    (state, signature)
}

fn collect_location_facts(
    pack: &CompiledRulePack,
    initial: &[usize],
) -> BTreeMap<String, Vec<BTreeMap<String, String>>> {
    // The same reasoning applies to `PREFACT`: it counts objects in an
    // `OutputDB` location, so the locations are filled before the loop rather
    // than as entities are reached.
    let mut location_facts: BTreeMap<String, Vec<BTreeMap<String, String>>> = BTreeMap::new();
    for index in initial {
        let Some(entity) = pack.entities.get(*index) else {
            continue;
        };
        if entity.facts.is_empty() {
            continue;
        }
        if let Some(location) = fact_location(&entity.category) {
            location_facts
                .entry(location.to_string())
                .or_default()
                .push(entity.facts.clone());
        }
    }
    location_facts
}

fn collect_damage_reduction(
    pack: &CompiledRulePack,
    pack_index: &PackEffectIndex,
    draft: &CharacterDraft,
    initial: &[usize],
    condition_state: &EffectState,
) -> BTreeMap<String, i32> {
    // `PREDR` reads the same kind of pre-loop snapshot: the character's own DR,
    // with each entry's own gate evaluated.
    let mut damage_reduction: BTreeMap<String, i32> = BTreeMap::new();
    for &index in &pack_index.dr_bearing_entities {
        let entity = &pack.entities[index];
        if !initial.contains(&index) && !condition_state.active_abilities.contains(&entity.id.key) {
            continue;
        }
        for entry in &entity.traits.damage_reduction {
            if !predicate_holds(entry.condition.as_ref(), draft, condition_state) {
                continue;
            }
            let Some((amount, kind)) = split_damage_reduction(&entry.value, condition_state) else {
                continue;
            };
            // Several `DR:` rows can name the same type; PCGen keeps one value per
            // type and the import already collapses them the same way.
            let slot = damage_reduction.entry(kind).or_insert(amount);
            *slot = (*slot).max(amount);
        }
    }
    damage_reduction
}

fn resolve_base_reach(pack: &CompiledRulePack, initial: &[usize]) -> Option<i32> {
    // `ReachFacet.getReach`, in the same pre-loop pass: the race's `REACH` (the
    // key's default is 5) with templates overriding it.  `BONUS:COMBAT|REACH` is
    // added at evaluation time, where it is order-independent.
    let mut reach_feet = None;
    for index in initial {
        let Some(entity) = pack.entities.get(*index) else {
            continue;
        };
        // The race sets the base — `None` here means the key's default — and a
        // template overrides it only when it carries a `REACH` of its own.
        if entity.category == EntityCategory::Race
            || (entity.category == EntityCategory::Template && entity.traits.reach_feet.is_some())
        {
            reach_feet = entity.traits.reach_feet;
        }
    }
    reach_feet
}

impl ExecutionContext<'_> {
    fn run_closure_loop(
        &mut self,
        applied: &mut BTreeSet<(usize, usize)>,
        processed_variant_effects: &mut BTreeSet<(String, usize)>,
    ) {
        loop {
            let current: Vec<usize> = self.queued.iter().copied().collect();
            self.queued.clear();
            self.changed = false;

            self.apply_queued_entities(&current, applied);
            self.apply_variant_effects(processed_variant_effects);

            if !self.changed {
                break;
            }
        }
    }

    fn apply_queued_entities(&mut self, current: &[usize], applied: &mut BTreeSet<(usize, usize)>) {
        for &index in current {
            if !self.active.insert(index) {
                continue;
            }
            let Some(entity) = self.pack.entities.get(index) else {
                continue;
            };
            if unavailable_class_source(self.pack, self.draft, &entity.id.key) {
                continue;
            }
            for (effect_index, effect) in entity.effects.iter().enumerate() {
                if !effect_condition_holds(effect, self.draft, self.condition_state, self.state) {
                    continue;
                }
                applied.insert((index, effect_index));
                self.state.applied_effects += 1;
                self.apply_action(effect, entity.category.clone(), Some(&entity.id));
            }
        }
    }

    fn apply_variant_effects(&mut self, processed_variant_effects: &mut BTreeSet<(String, usize)>) {
        for frame in &self.draft.advancement {
            for lane in &frame.lanes {
                let mut variant_ids: Vec<&str> = Vec::new();
                if let Some(id) = lane.archetype.as_deref() {
                    variant_ids.push(id);
                }
                if let Some(id) = lane.substitution_level.as_deref() {
                    if !variant_ids
                        .iter()
                        .any(|existing| existing.eq_ignore_ascii_case(id))
                    {
                        variant_ids.push(id);
                    }
                }
                for variant_id in variant_ids {
                    let Some(variant) = self.pack.variants.get(variant_id).or_else(|| {
                        self.pack
                            .variants
                            .iter()
                            .find(|(key, _)| key.eq_ignore_ascii_case(variant_id))
                            .map(|(_, variant)| variant)
                    }) else {
                        continue;
                    };
                    for (index, effect) in variant.effects.iter().enumerate() {
                        if processed_variant_effects.contains(&(variant.id.clone(), index)) {
                            continue;
                        }
                        if !effect_condition_holds(
                            effect,
                            self.draft,
                            self.condition_state,
                            self.state,
                        ) {
                            continue;
                        }
                        processed_variant_effects.insert((variant.id.clone(), index));
                        self.state.applied_effects += 1;
                        self.apply_action(effect, EntityCategory::Class, None);
                    }
                }
            }
        }
    }

    fn apply_action(
        &mut self,
        effect: &Effect,
        source_category: EntityCategory,
        source_entity: Option<&EntityId>,
    ) {
        if source_entity
            .is_some_and(|source| unavailable_class_source(self.pack, self.draft, &source.key))
        {
            return;
        }
        if source_entity.is_some_and(|source| {
            crate::native_overrides::domain_entity_retracted(self.pack, self.draft, source)
        }) {
            return;
        }
        if crate::native_overrides::action_suppressed(
            self.pack,
            self.draft,
            source_entity,
            &effect.action,
        ) {
            return;
        }
        match &effect.action {
            EffectAction::DefineVariable { name, expression } => {
                self.variables.define(
                    name,
                    expression.clone(),
                    source_entity.map(|e| normalized(&e.key)),
                );
            }
            EffectAction::DeclareVariable { name, initial } => {
                self.variables.declare(name, initial.floor() as i32);
            }
            EffectAction::SetVariable { name, value } => {
                self.variables.set(name, value.floor() as i32);
            }
            EffectAction::Modify { modifier } => {
                self.apply_modify(modifier, source_category, source_entity);
            }
            EffectAction::ModifyVariable {
                names,
                expression,
                bonus_type,
                stack_key,
                ..
            } => {
                for name in names {
                    if crate::native_overrides::variable_target_suppressed(
                        self.pack,
                        self.draft,
                        source_entity,
                        name,
                    ) {
                        continue;
                    }
                    self.variables.bonus(
                        name,
                        expression.clone(),
                        source_entity.map(|e| normalized(&e.key)),
                        bonus_type.clone(),
                        stack_key.clone(),
                    );
                }
            }
            EffectAction::ModifyFormula {
                target,
                expression,
                bonus_type,
                stack_key,
                ..
            } => {
                if structural_effect_skipped(source_category, source_entity, self.pack, target) {
                    self.state.structural_effects_skipped += 1;
                } else {
                    self.pending_formulas.push(PendingFormula {
                        target: target.clone(),
                        expression: expression.clone(),
                        bonus_type: bonus_type.clone(),
                        stack_key: stack_key.clone(),
                        source_key: source_entity.map(|entity| normalized(&entity.key)),
                    });
                }
            }
            EffectAction::Grant {
                entity,
                ignore_prerequisites,
            } => {
                self.apply_grant(entity, *ignore_prerequisites, source_entity);
            }
            EffectAction::GrantByType { category, type_tag } => {
                self.apply_grant_by_type(category, type_tag, source_entity);
            }
            EffectAction::GrantTag { tag } => {
                self.apply_grant_tag(tag);
            }
            EffectAction::Choose { spec } => {
                apply_choose(spec, self.draft, self.state, source_entity, self.pack);
            }
            // Special abilities share the same activation pass as every effect.
            EffectAction::GrantSpecialAbility { name } => {
                self.state.special_abilities.insert(name.clone());
            }
        }
    }

    fn apply_modify(
        &mut self,
        modifier: &pcgen_core::Modifier,
        source_category: EntityCategory,
        source_entity: Option<&EntityId>,
    ) {
        if modifier.operation != ModifierOperation::Add {
            return;
        }
        if structural_effect_skipped(source_category, source_entity, self.pack, &modifier.target) {
            self.state.structural_effects_skipped += 1;
        } else if modifier.target.to_ascii_uppercase().starts_with("DC.")
            || modifier.target.contains("%LIST")
            || modifier.target.contains("%CHOICE")
        {
            self.pending_formulas.push(PendingFormula {
                target: modifier.target.clone(),
                expression: modifier.value.to_string(),
                bonus_type: modifier.bonus_type.clone(),
                stack_key: modifier.stack_key.clone(),
                source_key: source_entity.map(|entity| normalized(&entity.key)),
            });
        } else if is_typed_bonus_target(&modifier.target) {
            let source = source_entity.map(|entity| {
                find_entity(self.pack, self.pack_index, entity)
                    .map(|idx| self.pack.entities[idx].name.clone())
                    .unwrap_or_else(|| entity.key.clone())
            });
            self.state.typed_bonuses.push(TypedBonus {
                target: modifier.target.clone(),
                value: modifier.value.floor() as i32,
                bonus_type: modifier.bonus_type.clone(),
                stack_key: modifier.stack_key.clone(),
                source,
            });
        } else {
            add_target(self.state, &modifier.target, modifier.value.floor() as i32);
        }
    }

    fn apply_grant(
        &mut self,
        entity: &EntityId,
        ignore_prerequisites: bool,
        source_entity: Option<&EntityId>,
    ) {
        let source_key = source_entity.map(|entity| normalized(&entity.key));
        let resolved = EntityId {
            key: bind_choices(&entity.key, self.condition_state, source_key.as_deref()),
            ..entity.clone()
        };
        if resolved.key.contains("%CHOICE%")
            || resolved.key.contains("%choice%")
            || resolved.key.contains("%LIST%")
            || resolved.key.contains("%list%")
        {
            self.state.push_diagnostic(
                crate::snapshot::SnapshotDomain::General,
                format!("unresolved grant choice `{}`", resolved.key),
            );
            return;
        }
        if unavailable_cleric_grant(self.draft, source_entity, &resolved) {
            return;
        }
        if unavailable_class_source(self.pack, self.draft, &resolved.key) {
            return;
        }
        if resolved.entity_type.eq_ignore_ascii_case("weaponprof") {
            seed_weapon_bonus(
                self.pack_index,
                &mut self.state.weapon_proficiencies,
                &resolved.key,
            );
        } else if resolved.entity_type.eq_ignore_ascii_case("lang")
            || resolved.entity_type.eq_ignore_ascii_case("language")
        {
            self.state.languages.insert(normalized(&resolved.key));
        }
        if let Some(target) = find_entity(self.pack, self.pack_index, &resolved) {
            if !ignore_prerequisites
                && !grant_allowed(
                    &self.pack.entities[target],
                    self.draft,
                    self.condition_state,
                )
            {
                self.state.push_diagnostic(
                    crate::snapshot::SnapshotDomain::General,
                    format!("grant `{}` failed embedded prerequisites", resolved.key),
                );
                return;
            }
            if !self.active.contains(&target) && self.queued.insert(target) {
                self.changed = true;
            }
            self.state.granted_entity_indices.insert(target);
            self.state.active_abilities.insert(resolved.key.clone());
        } else {
            self.state.active_abilities.insert(resolved.key.clone());
        }
    }

    fn apply_grant_by_type(
        &mut self,
        category: &str,
        type_tag: &str,
        source_entity: Option<&EntityId>,
    ) {
        if type_tag.is_empty() {
            return;
        }
        let key = (category.to_ascii_lowercase(), type_tag.to_ascii_lowercase());
        if let Some(indices) = self.pack_index.grant_by_type_candidates.get(&key) {
            for &index in indices {
                let candidate = &self.pack.entities[index];
                if unavailable_cleric_grant(self.draft, source_entity, &candidate.id) {
                    continue;
                }
                if unavailable_class_source(self.pack, self.draft, &candidate.id.key) {
                    continue;
                }
                if grant_allowed(candidate, self.draft, self.condition_state) {
                    if !self.active.contains(&index) && self.queued.insert(index) {
                        self.changed = true;
                    }
                    self.state.granted_entity_indices.insert(index);
                    self.state.active_abilities.insert(candidate.id.key.clone());
                }
            }
        }
    }

    fn apply_grant_tag(&mut self, tag: &str) {
        self.state.active_abilities.insert(tag.to_string());
        let mut parts = tag.split('|');
        let category = parts.next().unwrap_or_default();
        if category.eq_ignore_ascii_case("WEAPONPROF") {
            for value in parts {
                seed_weapon_bonus(self.pack_index, &mut self.state.weapon_proficiencies, value);
            }
        } else if category.eq_ignore_ascii_case("LANG")
            || category.eq_ignore_ascii_case("LANGBONUS")
        {
            for value in parts {
                self.state.languages.insert(normalized(value));
            }
        }
    }
}

fn evaluate_spell_resistance(
    pack: &CompiledRulePack,
    active: &BTreeSet<usize>,
    state: &mut EffectState,
) {
    for index in active {
        let entity = &pack.entities[*index];
        if let Some(raw) = &entity.traits.spell_resistance {
            let result = pcgen_formula::Formula::parse(raw)
                .and_then(|formula| formula.eval_i32(state))
                .map_err(|error| {
                    crate::derived::context(error, &format!("creature `{}` SR", entity.id.key), raw)
                });
            match state.report_formula(crate::snapshot::SnapshotDomain::Combat, result) {
                Some(value) => {
                    state.spell_resistance =
                        Some(state.spell_resistance.map_or(value, |old| old.max(value)))
                }
                None => {
                    state.unresolved_derived.insert("SR".into());
                }
            }
        }
    }
}

fn evaluate_derived_bab_and_saves(
    pack: &CompiledRulePack,
    draft: &CharacterDraft,
    initial: &[usize],
    state: &mut EffectState,
) {
    for (key, result) in [
        (
            "BAB",
            crate::bab::derive_prereq_bab(pack, draft, initial, &state.variables),
        ),
        (
            "MAX_BAB",
            crate::bab::max_class_bab(pack, draft, &state.variables),
        ),
    ] {
        match state.report_formula(crate::snapshot::SnapshotDomain::Combat, result) {
            Some(value) if key == "BAB" => state.total_bab = value,
            Some(value) => state.highest_class_bab = value,
            None => {
                state.unresolved_derived.insert(key.into());
            }
        }
    }
    match state.report_formula(
        crate::snapshot::SnapshotDomain::Combat,
        crate::bab::derive_base_saves(pack, draft, &state.variables),
    ) {
        Some(saves) => {
            state.base_saves = saves;
            state.total_saves = state
                .base_saves
                .iter()
                .map(|(kind, value)| {
                    (
                        *kind,
                        value
                            + crate::engine::save_ability_modifier(&state.ability_modifiers, *kind),
                    )
                })
                .collect();
        }
        None => {
            state.unresolved_derived.insert("SAVES".into());
        }
    }
}

fn evaluate_pending_formulas(pending_formulas: Vec<PendingFormula>, state: &mut EffectState) {
    for pending in pending_formulas {
        let normalized_expr =
            bind_choices(&pending.expression, state, pending.source_key.as_deref());
        match pcgen_formula::Formula::parse(&normalized_expr)
            .and_then(|formula| formula.eval_i32(state))
        {
            Ok(value) => {
                let targets =
                    if pending.target.contains("%LIST") || pending.target.contains("%CHOICE") {
                        pending
                            .source_key
                            .as_ref()
                            .and_then(|key| state.choice_bindings.get(key))
                            .map(|choices| {
                                choices
                                    .iter()
                                    .map(|choice| {
                                        pending
                                            .target
                                            .replace("%LIST%", choice)
                                            .replace("%LIST", choice)
                                            .replace("%CHOICE%", choice)
                                            .replace("%CHOICE", choice)
                                    })
                                    .collect::<Vec<_>>()
                            })
                            .unwrap_or_default()
                    } else {
                        vec![pending.target.clone()]
                    };
                if targets.is_empty() {
                    state.push_diagnostic(
                        crate::snapshot::SnapshotDomain::for_bonus_target(&pending.target),
                        format!("Unresolved bonus target choice: {}", pending.target),
                    );
                }
                for target in targets {
                    let resolved = PendingFormula {
                        target,
                        ..pending.clone()
                    };
                    add_formula_target(state, &resolved, value);
                }
            }
            Err(error) => state.push_diagnostic(
                crate::snapshot::SnapshotDomain::for_bonus_target(&pending.target),
                format!(
                    "unresolved formula `{}` for target `{}`: {}",
                    pending.expression, pending.target, error.message
                ),
            ),
        }
    }
}

fn unavailable_cleric_grant(
    draft: &CharacterDraft,
    source: Option<&EntityId>,
    target: &EntityId,
) -> bool {
    crate::native_overrides::grant_edge_retracted(draft, source, target)
}

pub(super) fn unavailable_class_source(
    pack: &CompiledRulePack,
    draft: &CharacterDraft,
    key: &str,
) -> bool {
    crate::native_overrides::source_retracted(pack, draft, key)
}

/// Which `OutputDB` location an entity's facts are visible in, if any.
///
/// `PreFactParser` validates the location against `OutputDB`, whose names are the
/// facet-backed iterables: `abilities` is `GrantedAbilityFacet` and `race` is
/// `RaceFacet`.  These are the two the third-party data uses and the two the
/// lowering accepts, so an entity outside them contributes nowhere.
fn fact_location(category: &EntityCategory) -> Option<&'static str> {
    match category {
        EntityCategory::Race => Some("race"),
        category if category.is_ability_like() => Some("abilities"),
        _ => None,
    }
}

fn grant_allowed(entity: &CompiledEntity, draft: &CharacterDraft, state: &EffectState) -> bool {
    entity
        .requirements
        .iter()
        .all(|predicate| predicate_holds(Some(predicate), draft, state))
}

fn structural_effect_skipped(
    category: EntityCategory,
    source_entity: Option<&EntityId>,
    pack: &CompiledRulePack,
    target: &str,
) -> bool {
    if crate::native_overrides::structural_target_suppressed(source_entity, target) {
        return true;
    }
    let target = target.to_ascii_uppercase();
    match category {
        EntityCategory::Race => target.starts_with("STAT."),
        EntityCategory::Class | EntityCategory::ClassLevel => {
            if target.starts_with("STAT.") || target == "HP" {
                return true;
            }
            // Class BASEAB/BASE.SAVE is normally represented by the typed
            // progression table, so skip the raw BONUS to avoid double
            // counting.  Monster classes (Giant, Monstrous humanoid, ...)
            // have *no* progression table: their BAB/saves come only from
            // these formula BONUS tags, so they must be applied.
            let has_progression = source_entity
                .and_then(|id| class_progression_for(pack, &id.key))
                .is_some_and(class_progression_is_populated);
            (target.contains("BASEAB") || target.contains("BASE.")) && has_progression
        }
        // Equipment armor/shield AC is already represented by
        // EquipmentDefinition.armor_bonus; do not apply the raw BONUS twice.
        EntityCategory::Equipment => target.contains("AC") || target.contains("ARMOR"),
        _ => false,
    }
}
