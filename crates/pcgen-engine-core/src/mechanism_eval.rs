//! Static mechanism availability, concurrency occupancy, open-rider projection,
//! and generic `FormSpec` parameter schema evaluation.
//!
//! Lives strictly in `pcgen-engine-core` with zero dependency on `pcgen-engine`
//! or PCGen tag syntax.

use crate::{EngineError, EngineResult};
use pcgen_core::coords::{AuraSourceKey, LeaseId};
use pcgen_core::encounter_ledger::{
    ClockInstanceKey, ConcurrencyOccupant, DailyChoiceLockKey, EncounterLedger, LockoutKey, PoolKey,
};
use pcgen_core::mechanisms::{
    ActionEconomyCost, ActorId, AuraConsent, ConcurrencyGroupId, ConcurrencySlot, ConditionId,
    HookTrigger, MechanismAtom, MechanismId, MechanismSpec, ParamSpec, PoolId, PoolKind,
    PoolResetCadence, ReplacePolicy, RiderHookSpec, RiderPayload,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Candidate feat/option available for sequential dynamic choice chains
/// (e.g. Brawler *Martial Flexibility* or *Paragon Surge*).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct FlexChoiceOption {
    pub id: String,
    pub label: String,
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub prerequisites: Vec<String>,
}

impl FlexChoiceOption {
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            summary: String::new(),
            prerequisites: Vec::new(),
        }
    }

    pub fn with_prerequisites(mut self, prerequisites: Vec<String>) -> Self {
        self.prerequisites = prerequisites;
        self
    }
}

/// Evaluation inputs for projecting static [`MechanismCard`]s and [`MechanismDeskView`]s.
pub struct MechanismEvalContext<'a> {
    pub actor: &'a ActorId,
    pub mechanisms: &'a [MechanismSpec],
    pub ledger: &'a EncounterLedger,
    pub known_actors: &'a [ActorId],
    pub owned_features: &'a BTreeSet<String>,
    pub flex_catalogs: &'a BTreeMap<String, Vec<FlexChoiceOption>>,
}

/// Computed availability state of a mechanism card.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum MechanismAvailability {
    Ready,
    Active,
    Lingering { until_round: u64 },
    Unavailable { reasons: Vec<String> },
}

impl MechanismAvailability {
    pub fn is_invocable(&self) -> bool {
        !matches!(self, Self::Unavailable { .. })
    }
}

/// Projected charge status of a mechanism's primary resource pool.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct PoolStatusView {
    pub pool_id: PoolId,
    pub remaining: u32,
    pub capacity: u32,
    pub spend_cost: u32,
    pub cadence: PoolResetCadence,
    pub kind: PoolKind,
}

/// Concurrency slot resolution mode derived from `ConcurrencyCap(group)` and current occupancy.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "snake_case")]
pub enum ConcurrencyResolutionMode {
    FitsDirectly,
    RadioAutoReplace {
        replaced_id: String,
        replaced_label: String,
        on_replace: ReplacePolicy,
    },
    RequiresExplicitEviction {
        weight_to_free: u32,
    },
}

/// Projected concurrency occupancy for a mechanism carrying a [`ConcurrencySlot`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ConcurrencyStatusView {
    pub group: ConcurrencyGroupId,
    pub slot_weight: u32,
    pub occupied_weight: u32,
    pub capacity: u32,
    pub occupants: Vec<ConcurrencyOccupant>,
    pub resolution: ConcurrencyResolutionMode,
}

/// Projected open-hook rider attached to a mechanism card.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ProjectedRiderView {
    pub rider_id: String,
    pub label: String,
    pub trigger_summary: String,
    pub payload_summary: String,
}

/// Evaluated choice option for select / target widgets.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct SelectChoiceView {
    pub value: String,
    pub label: String,
    pub disabled: bool,
    pub note: Option<String>,
}

/// Generic parameter schema consumed by zero-JS `FormSpec` renderers in `pcgen-web`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum CardParamSchema {
    TargetSelect {
        name: String,
        label: String,
        candidates: Vec<SelectChoiceView>,
        required: bool,
    },
    EvictFromGroup {
        name: String,
        label: String,
        group: ConcurrencyGroupId,
        weight_to_free: u32,
        occupants: Vec<ConcurrencyOccupant>,
    },
    AuraConsentSelect {
        name: String,
        label: String,
        source_key: AuraSourceKey,
        allow_own_rage_stats: bool,
        current: AuraConsent,
    },
    FlexFeatChain {
        name: String,
        label: String,
        max_slots: u32,
        locked_choices: Option<Vec<String>>,
        options: Vec<FlexChoiceOption>,
    },
    NumberInput {
        name: String,
        label: String,
        min: i32,
        max: i32,
        default_value: i32,
    },
    BooleanToggle {
        name: String,
        label: String,
        default_checked: bool,
    },
    EnumSelect {
        name: String,
        label: String,
        options: Vec<SelectChoiceView>,
        required: bool,
    },
}

/// Static evaluated play card for a single [`MechanismSpec`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct MechanismCard {
    pub mechanism_id: MechanismId,
    pub name: String,
    pub description: String,
    pub action_cost: ActionEconomyCost,
    pub availability: MechanismAvailability,
    pub pool_status: Option<PoolStatusView>,
    pub concurrency_status: Option<ConcurrencyStatusView>,
    pub active_riders: Vec<ProjectedRiderView>,
    pub params: Vec<CardParamSchema>,
    pub locked_out_targets: BTreeSet<ActorId>,
}

/// Projected recipient consent prompt for an active consent-gated aura (e.g. Skald *Inspired Rage*).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct AuraConsentCard {
    pub source_key: AuraSourceKey,
    pub projector: ActorId,
    pub label: String,
    pub radius_feet: u32,
    pub own_rage_override_allowed: bool,
    pub current_consent: AuraConsent,
}

/// Summary of an active encounter-timed lease keyed by monotonic [`LeaseId`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ActiveLeaseSummary {
    pub lease_id: LeaseId,
    pub mechanism_id: MechanismId,
    pub overlay_kind: String,
    pub granted_choices: Vec<String>,
    pub expires_round: u64,
    pub remaining_rounds: u64,
    pub action_cost: ActionEconomyCost,
}

/// Effective vs. suppressed condition projection for an actor.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ConditionStatusView {
    pub condition: ConditionId,
    pub source: String,
    pub remaining_rounds: Option<u64>,
    pub suppressed_by: Vec<String>,
    pub effective: bool,
}

/// Full evaluated encounter desk view for one actor.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct MechanismDeskView {
    pub actor: ActorId,
    pub round: u64,
    pub elapsed_seconds: u64,
    pub cards: Vec<MechanismCard>,
    pub aura_consents: Vec<AuraConsentCard>,
    pub active_leases: Vec<ActiveLeaseSummary>,
    pub conditions: Vec<ConditionStatusView>,
}

/// Evaluate concurrency occupancy and whether radio auto-replace or explicit eviction applies.
pub fn evaluate_concurrency_status(
    ledger: &EncounterLedger,
    actor: &ActorId,
    slot: &ConcurrencySlot,
) -> ConcurrencyStatusView {
    let capacity = ledger.concurrency_cap(actor, &slot.group);
    let occupants = ledger.group_occupants(actor, &slot.group);
    let occupied_weight = occupants
        .iter()
        .fold(0u32, |acc, occ| acc.saturating_add(occ.weight));
    let needed_total = occupied_weight.saturating_add(slot.weight);

    let resolution = if needed_total <= capacity {
        ConcurrencyResolutionMode::FitsDirectly
    } else if capacity == 1 && slot.weight == 1 && occupants.len() == 1 {
        ConcurrencyResolutionMode::RadioAutoReplace {
            replaced_id: occupants[0].occupant_id.clone(),
            replaced_label: occupants[0].label.clone(),
            on_replace: slot.on_replace,
        }
    } else {
        ConcurrencyResolutionMode::RequiresExplicitEviction {
            weight_to_free: needed_total.saturating_sub(capacity),
        }
    };

    ConcurrencyStatusView {
        group: slot.group.clone(),
        slot_weight: slot.weight,
        occupied_weight,
        capacity,
        occupants,
        resolution,
    }
}

/// Validate an ordered sequential flex-choice chain (e.g. `[power_attack, cleave, great_cleave]`).
///
/// Each choice `choices[i]` must exist in `catalog`, must not duplicate an already-owned or earlier
/// choice in the chain, and must have all its prerequisites satisfied by `owned_features U choices[0..i]`.
pub fn validate_flex_chain(
    choices: &[String],
    owned_features: &BTreeSet<String>,
    catalog: &[FlexChoiceOption],
    max_len: u32,
) -> EngineResult<()> {
    if choices.is_empty() {
        return Err(EngineError::invalid_input(
            "Select at least one choice for the flex chain",
        ));
    }
    if choices.len() > max_len as usize {
        return Err(EngineError::rule_failure(format!(
            "Flex chain length {} exceeds maximum allowed {}",
            choices.len(),
            max_len
        )));
    }
    let mut granted = owned_features.clone();
    for choice_id in choices {
        let Some(option) = catalog.iter().find(|entry| &entry.id == choice_id) else {
            return Err(EngineError::invalid_input(format!(
                "Unknown flex choice '{choice_id}'"
            )));
        };
        if granted.contains(choice_id) {
            return Err(EngineError::rule_failure(format!(
                "Flex choice '{choice_id}' is already possessed or selected earlier in the chain"
            )));
        }
        for prereq in &option.prerequisites {
            if !granted.contains(prereq) {
                return Err(EngineError::rule_failure(format!(
                    "Flex choice '{choice_id}' requires missing prerequisite '{prereq}'"
                )));
            }
        }
        granted.insert(choice_id.clone());
    }
    Ok(())
}

fn summarize_rider_payload(payload: &RiderPayload) -> String {
    match payload {
        RiderPayload::CureConditions { conditions } => {
            let names: Vec<&str> = conditions.iter().map(ConditionId::as_str).collect();
            format!("Cure conditions: {}", names.join(", "))
        }
        RiderPayload::ApplyCondition {
            condition,
            duration_rounds,
        } => match duration_rounds {
            Some(rounds) => format!("Apply {condition} ({rounds} rounds)"),
            None => format!("Apply {condition}"),
        },
        RiderPayload::AddChannelDeltas { deltas } => {
            let parts: Vec<String> = deltas
                .iter()
                .map(|d| format!("{} {:+} ({})", d.channel, d.amount, d.bonus_type))
                .collect();
            parts.join(", ")
        }
        RiderPayload::GrantTempHp { pool_name, amount } => {
            format!("Grant {amount} temp HP ({pool_name})")
        }
        RiderPayload::ExtendMarkRounds {
            mark_kind,
            extra_rounds,
        } => format!("Extend '{mark_kind}' by +{extra_rounds} rounds"),
        RiderPayload::AddDamageTransform { transform } => {
            format!("Damage transform: {}", transform.transform_id)
        }
        RiderPayload::AddRollModifier { modifier } => {
            format!("Roll modifier: {}", modifier.modifier_id)
        }
    }
}

fn rider_matches_spec(rider: &RiderHookSpec, spec: &MechanismSpec) -> Option<String> {
    match &rider.trigger {
        HookTrigger::InvokeHook { hook_tag } => {
            if spec.emits_invoke_hooks.contains(hook_tag) {
                Some(format!("On invoke hook '{hook_tag}'"))
            } else {
                None
            }
        }
        HookTrigger::SustainedActive { clock_id } => {
            let has_clock = spec.atoms.iter().any(|atom| match atom {
                MechanismAtom::Clock(clock) => &clock.clock_id == clock_id,
                _ => false,
            });
            if has_clock {
                Some(format!("While sustaining '{clock_id}'"))
            } else {
                None
            }
        }
    }
}

/// Project all unlocked open riders matching `spec`'s invoke hooks or sustained clocks.
pub fn collect_open_riders(
    spec: &MechanismSpec,
    all_mechanisms: &[MechanismSpec],
    owned_features: &BTreeSet<String>,
) -> Vec<ProjectedRiderView> {
    let mut riders = Vec::new();
    let mut seen = BTreeSet::new();
    for candidate in all_mechanisms {
        for atom in &candidate.atoms {
            if let MechanismAtom::OpenRider(rider) = atom {
                let unlocked = rider
                    .required_features
                    .iter()
                    .all(|feat| owned_features.contains(feat));
                if !unlocked {
                    continue;
                }
                if let Some(trigger_summary) = rider_matches_spec(rider, spec) {
                    if seen.insert(rider.rider_id.clone()) {
                        riders.push(ProjectedRiderView {
                            rider_id: rider.rider_id.clone(),
                            label: rider.label.clone(),
                            trigger_summary,
                            payload_summary: summarize_rider_payload(&rider.payload),
                        });
                    }
                }
            }
        }
    }
    riders
}

fn extract_pool_status(
    ledger: &EncounterLedger,
    actor: &ActorId,
    spec: &MechanismSpec,
) -> Option<PoolStatusView> {
    for atom in &spec.atoms {
        if let MechanismAtom::Pool(pool) = atom {
            let key = PoolKey::new(actor.clone(), pool.pool_id.clone());
            let (remaining, capacity) = match ledger.pools.get(&key) {
                Some(state) => (state.remaining(), state.capacity),
                None => (pool.max_charges, pool.max_charges),
            };
            return Some(PoolStatusView {
                pool_id: pool.pool_id.clone(),
                remaining,
                capacity,
                spend_cost: pool.spend_cost,
                cadence: pool.cadence,
                kind: pool.kind,
            });
        }
    }
    None
}

fn extract_concurrency_slot(spec: &MechanismSpec) -> Option<&ConcurrencySlot> {
    for atom in &spec.atoms {
        match atom {
            MechanismAtom::Clock(clock) => {
                if let Some(slot) = &clock.concurrency {
                    return Some(slot);
                }
            }
            MechanismAtom::TimedOverlay(overlay) => {
                if let Some(slot) = &overlay.concurrency {
                    return Some(slot);
                }
            }
            _ => {}
        }
    }
    None
}

fn collect_locked_out_targets(
    ctx: &MechanismEvalContext<'_>,
    spec: &MechanismSpec,
) -> BTreeSet<ActorId> {
    let mut locked = BTreeSet::new();
    for atom in &spec.atoms {
        if let MechanismAtom::RelationalMark(mark) = atom {
            for target in ctx.known_actors {
                let key =
                    LockoutKey::per_target(ctx.actor.clone(), mark.kind.clone(), target.clone());
                if ctx.ledger.active_lockout(&key).is_some() {
                    locked.insert(target.clone());
                }
            }
        }
    }
    locked
}

fn build_card_params(
    ctx: &MechanismEvalContext<'_>,
    spec: &MechanismSpec,
    concurrency_status: Option<&ConcurrencyStatusView>,
    locked_out_targets: &BTreeSet<ActorId>,
) -> Vec<CardParamSchema> {
    let mut params = Vec::new();
    let mut has_explicit_evict_param = false;

    for param in &spec.params {
        match param {
            ParamSpec::TargetActor {
                name,
                label,
                required,
                allow_self,
            } => {
                let candidates = ctx
                    .known_actors
                    .iter()
                    .filter(|candidate| *allow_self || *candidate != ctx.actor)
                    .map(|candidate| {
                        let is_locked = locked_out_targets.contains(candidate);
                        SelectChoiceView {
                            value: candidate.as_str().to_string(),
                            label: candidate.as_str().to_string(),
                            disabled: is_locked,
                            note: if is_locked {
                                Some("24h lockout active".to_string())
                            } else {
                                None
                            },
                        }
                    })
                    .collect();
                params.push(CardParamSchema::TargetSelect {
                    name: name.clone(),
                    label: label.clone(),
                    candidates,
                    required: *required,
                });
            }
            ParamSpec::EvictFromGroup {
                name,
                label,
                group,
                required_weight,
            } => {
                has_explicit_evict_param = true;
                let occupants = ctx.ledger.group_occupants(ctx.actor, group);
                params.push(CardParamSchema::EvictFromGroup {
                    name: name.clone(),
                    label: label.clone(),
                    group: group.clone(),
                    weight_to_free: *required_weight,
                    occupants,
                });
            }
            ParamSpec::AuraConsent {
                name,
                label,
                source_key,
                allow_own_rage_stats,
            } => {
                let current = ctx.ledger.aura_consent(ctx.actor, source_key);
                params.push(CardParamSchema::AuraConsentSelect {
                    name: name.clone(),
                    label: label.clone(),
                    source_key: source_key.clone(),
                    allow_own_rage_stats: *allow_own_rage_stats,
                    current,
                });
            }
            ParamSpec::FlexChoiceChain {
                name,
                label,
                catalog_key,
                max_choices,
                daily_lock_key,
            } => {
                let locked_choices = daily_lock_key.as_ref().and_then(|key| {
                    ctx.ledger
                        .daily_choice_locks
                        .get(&DailyChoiceLockKey::new(ctx.actor.clone(), key.clone()))
                        .cloned()
                });
                let options = ctx
                    .flex_catalogs
                    .get(catalog_key)
                    .cloned()
                    .unwrap_or_default();
                params.push(CardParamSchema::FlexFeatChain {
                    name: name.clone(),
                    label: label.clone(),
                    max_slots: *max_choices,
                    locked_choices,
                    options,
                });
            }
            ParamSpec::Integer {
                name,
                label,
                min,
                max,
                default_value,
            } => {
                params.push(CardParamSchema::NumberInput {
                    name: name.clone(),
                    label: label.clone(),
                    min: *min,
                    max: *max,
                    default_value: *default_value,
                });
            }
            ParamSpec::Boolean {
                name,
                label,
                default_checked,
            } => {
                params.push(CardParamSchema::BooleanToggle {
                    name: name.clone(),
                    label: label.clone(),
                    default_checked: *default_checked,
                });
            }
            ParamSpec::Select {
                name,
                label,
                options,
                required,
            } => {
                let views = options
                    .iter()
                    .map(|opt| SelectChoiceView {
                        value: opt.value.clone(),
                        label: opt.label.clone(),
                        disabled: false,
                        note: if opt.summary.is_empty() {
                            None
                        } else {
                            Some(opt.summary.clone())
                        },
                    })
                    .collect();
                params.push(CardParamSchema::EnumSelect {
                    name: name.clone(),
                    label: label.clone(),
                    options: views,
                    required: *required,
                });
            }
        }
    }

    // Automatically synthesize EvictFromGroup when cap >= 2 requires explicit eviction.
    if !has_explicit_evict_param {
        if let Some(status) = concurrency_status {
            if let ConcurrencyResolutionMode::RequiresExplicitEviction { weight_to_free } =
                status.resolution
            {
                params.push(CardParamSchema::EvictFromGroup {
                    name: "evict_occupants".to_string(),
                    label: format!(
                        "Evict from '{}' (free weight >= {weight_to_free})",
                        status.group
                    ),
                    group: status.group.clone(),
                    weight_to_free,
                    occupants: status.occupants.clone(),
                });
            }
        }
    }

    params
}

/// Evaluate a single [`MechanismSpec`] into a static [`MechanismCard`].
pub fn evaluate_mechanism_card(
    ctx: &MechanismEvalContext<'_>,
    spec: &MechanismSpec,
) -> MechanismCard {
    let mut reasons = Vec::new();
    for required in &spec.required_features {
        if !ctx.owned_features.contains(required) {
            reasons.push(format!("Missing required feature '{required}'"));
        }
    }

    let pool_status = extract_pool_status(ctx.ledger, ctx.actor, spec);
    if let Some(pool) = &pool_status {
        if pool.remaining < pool.spend_cost {
            reasons.push(format!(
                "Insufficient '{}' charges ({}/{})",
                pool.pool_id, pool.remaining, pool.spend_cost
            ));
        }
    }

    let mut active_clock = false;
    let mut lingering_until = None;
    for atom in &spec.atoms {
        if let MechanismAtom::Clock(clock) = atom {
            let key = ClockInstanceKey::new(ctx.actor.clone(), clock.clock_id.clone());
            if let Some(state) = ctx.ledger.sustained_clocks.get(&key) {
                if state.active {
                    active_clock = true;
                } else if let Some(until) = state.lingering_until_round {
                    if until > ctx.ledger.clock.round {
                        lingering_until = Some(until);
                    }
                }
            }
        }
    }

    let availability = if !reasons.is_empty() {
        MechanismAvailability::Unavailable { reasons }
    } else if active_clock {
        MechanismAvailability::Active
    } else if let Some(until_round) = lingering_until {
        MechanismAvailability::Lingering { until_round }
    } else {
        MechanismAvailability::Ready
    };

    let concurrency_status = extract_concurrency_slot(spec)
        .map(|slot| evaluate_concurrency_status(ctx.ledger, ctx.actor, slot));
    let locked_out_targets = collect_locked_out_targets(ctx, spec);
    let active_riders = collect_open_riders(spec, ctx.mechanisms, ctx.owned_features);
    let params = build_card_params(ctx, spec, concurrency_status.as_ref(), &locked_out_targets);

    MechanismCard {
        mechanism_id: spec.id.clone(),
        name: spec.name.clone(),
        description: spec.description.clone(),
        action_cost: spec.action_cost,
        availability,
        pool_status,
        concurrency_status,
        active_riders,
        params,
        locked_out_targets,
    }
}

/// Evaluate all mechanism cards, consent-gated auras, active leases, and condition statuses
/// for `ctx.actor`.
pub fn evaluate_mechanism_desk(ctx: &MechanismEvalContext<'_>) -> MechanismDeskView {
    let cards = ctx
        .mechanisms
        .iter()
        .filter(|spec| {
            // Pure rider-only specs are projected onto their host mechanisms rather than standalone cards.
            !spec.atoms.is_empty()
                && !spec
                    .atoms
                    .iter()
                    .all(|atom| matches!(atom, MechanismAtom::OpenRider(_)))
        })
        .map(|spec| evaluate_mechanism_card(ctx, spec))
        .collect();

    let aura_consents = ctx
        .ledger
        .active_auras
        .values()
        .filter(|aura| aura.active && aura.requires_consent)
        .map(|aura| AuraConsentCard {
            source_key: aura.source_key.clone(),
            projector: aura.projector.clone(),
            label: aura.label.clone(),
            radius_feet: aura.radius_feet,
            own_rage_override_allowed: aura.own_rage_override_allowed,
            current_consent: ctx.ledger.aura_consent(ctx.actor, &aura.source_key),
        })
        .collect();

    let now_round = ctx.ledger.clock.round;
    let active_leases = ctx
        .ledger
        .timed_overlays
        .values()
        .filter(|lease| &lease.actor == ctx.actor && lease.expires_round > now_round)
        .map(|lease| ActiveLeaseSummary {
            lease_id: lease.lease_id,
            mechanism_id: lease.mechanism_id.clone(),
            overlay_kind: lease.overlay_kind.clone(),
            granted_choices: lease.granted_choices.clone(),
            expires_round: lease.expires_round,
            remaining_rounds: lease.expires_round.saturating_sub(now_round),
            action_cost: lease.action_cost,
        })
        .collect();

    let conditions = ctx
        .ledger
        .conditions
        .get(ctx.actor)
        .map(|state| {
            state
                .active_conditions
                .iter()
                .filter(|c| c.expires_round.is_none_or(|exp| exp > now_round))
                .map(|c| {
                    let suppressed_by: Vec<String> = state
                        .suppression_masks
                        .iter()
                        .filter(|mask| {
                            mask.expires_round.is_none_or(|exp| exp > now_round)
                                && mask.suppressed_conditions.contains(&c.condition)
                        })
                        .map(|mask| mask.source.clone())
                        .collect();
                    let effective = suppressed_by.is_empty();
                    ConditionStatusView {
                        condition: c.condition.clone(),
                        source: c.source.clone(),
                        remaining_rounds: c.expires_round.map(|exp| exp.saturating_sub(now_round)),
                        suppressed_by,
                        effective,
                    }
                })
                .collect()
        })
        .unwrap_or_default();

    MechanismDeskView {
        actor: ctx.actor.clone(),
        round: now_round,
        elapsed_seconds: ctx.ledger.clock.elapsed_seconds,
        cards,
        aura_consents,
        active_leases,
        conditions,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pcgen_core::encounter_ledger::{ActiveAuraState, StartClockRequest};
    use pcgen_core::mechanisms::{
        ClockSpec, ConditionId, HookTag, PoolSpec, RiderPayload, TimedOverlaySpec,
    };

    #[test]
    fn open_hook_mercy_projects_onto_lay_on_hands_card_automatically() {
        let paladin = ActorId::new("paladin");
        let mut ledger = EncounterLedger::new();
        ledger.register_pool(
            paladin.clone(),
            PoolId::new("lay_on_hands"),
            5,
            PoolResetCadence::Daily,
        );

        let mut loh =
            MechanismSpec::new("lay_on_hands", "Lay on Hands", ActionEconomyCost::Standard);
        loh.emits_invoke_hooks.push(HookTag::new("lay_on_hands"));
        loh.params.push(ParamSpec::TargetActor {
            name: "target".to_string(),
            label: "Target".to_string(),
            required: true,
            allow_self: true,
        });
        loh.atoms.push(MechanismAtom::Pool(PoolSpec {
            pool_id: PoolId::new("lay_on_hands"),
            max_charges: 5,
            spend_cost: 1,
            cadence: PoolResetCadence::Daily,
            kind: PoolKind::DiscreteUses,
            clamp_to_remaining: false,
        }));

        let mut mercy = MechanismSpec::new(
            "mercy_fatigued",
            "Mercy: Fatigued",
            ActionEconomyCost::NonAction,
        );
        mercy.atoms.push(MechanismAtom::OpenRider(RiderHookSpec {
            rider_id: "mercy_fatigued".to_string(),
            label: "Mercy (Fatigued)".to_string(),
            trigger: HookTrigger::InvokeHook {
                hook_tag: HookTag::new("lay_on_hands"),
            },
            required_features: vec!["mercy_fatigued".to_string()],
            payload: RiderPayload::CureConditions {
                conditions: vec![ConditionId::new("fatigued")],
            },
        }));

        let mechanisms = vec![loh, mercy];
        let known = vec![paladin.clone(), ActorId::new("fighter")];
        let owned = BTreeSet::from(["mercy_fatigued".to_string()]);
        let catalogs = BTreeMap::new();

        let desk = evaluate_mechanism_desk(&MechanismEvalContext {
            actor: &paladin,
            mechanisms: &mechanisms,
            ledger: &ledger,
            known_actors: &known,
            owned_features: &owned,
            flex_catalogs: &catalogs,
        });

        // Standalone rider spec is folded into host card, not emitted as a duplicate card.
        assert_eq!(desk.cards.len(), 1);
        let card = &desk.cards[0];
        assert_eq!(card.availability, MechanismAvailability::Ready);
        assert_eq!(card.active_riders.len(), 1);
        assert_eq!(card.active_riders[0].rider_id, "mercy_fatigued");
    }

    #[test]
    fn second_judgment_emits_evict_from_group_param_and_flex_chain_validates_prereqs() {
        let inq = ActorId::new("inquisitor");
        let group = ConcurrencyGroupId::new("judgment");
        let mut ledger = EncounterLedger::new();
        ledger.set_concurrency_cap(inq.clone(), group.clone(), 2);

        for name in ["justice", "destruction"] {
            assert!(ledger
                .start_clock(StartClockRequest {
                    actor: inq.clone(),
                    clock_id: name.to_string(),
                    mechanism_id: MechanismId::new(format!("judgment_{name}")),
                    display_name: format!("Judgment: {name}"),
                    concurrency: Some(ConcurrencySlot::new(
                        group.clone(),
                        1,
                        ReplacePolicy::NormalCease,
                    )),
                    max_duration_rounds: None,
                    linger_rounds: 0,
                    on_cease_conditions: Vec::new(),
                    evict_ids: Vec::new(),
                })
                .is_ok());
        }

        let mut protection = MechanismSpec::new(
            "judgment_protection",
            "Judgment: Protection",
            ActionEconomyCost::Swift,
        );
        protection.atoms.push(MechanismAtom::Clock(ClockSpec {
            clock_id: "protection".to_string(),
            display_name: "Judgment: Protection".to_string(),
            max_duration_rounds: None,
            upkeep_pool: None,
            upkeep_cost_per_round: 0,
            linger_rounds: 0,
            concurrency: Some(ConcurrencySlot::new(
                group.clone(),
                1,
                ReplacePolicy::NormalCease,
            )),
            on_cease_conditions: Vec::new(),
        }));

        let mechanisms = vec![protection];
        let known = vec![inq.clone()];
        let owned = BTreeSet::new();
        let catalogs = BTreeMap::new();
        let card = evaluate_mechanism_card(
            &MechanismEvalContext {
                actor: &inq,
                mechanisms: &mechanisms,
                ledger: &ledger,
                known_actors: &known,
                owned_features: &owned,
                flex_catalogs: &catalogs,
            },
            &mechanisms[0],
        );

        let status = match &card.concurrency_status {
            Some(s) => s,
            None => panic!("expected concurrency status on Judgment card"),
        };
        assert_eq!(
            status.resolution,
            ConcurrencyResolutionMode::RequiresExplicitEviction { weight_to_free: 1 }
        );
        assert!(card.params.iter().any(|p| matches!(
            p,
            CardParamSchema::EvictFromGroup {
                weight_to_free: 1,
                ..
            }
        )));

        // Sequential Martial Flexibility chain prerequisite check:
        // [power_attack, cleave, great_cleave] is valid; [cleave, power_attack] is rejected.
        let catalog = vec![
            FlexChoiceOption::new("power_attack", "Power Attack"),
            FlexChoiceOption::new("cleave", "Cleave")
                .with_prerequisites(vec!["power_attack".to_string()]),
            FlexChoiceOption::new("great_cleave", "Great Cleave")
                .with_prerequisites(vec!["power_attack".to_string(), "cleave".to_string()]),
        ];
        assert!(validate_flex_chain(
            &[
                "power_attack".to_string(),
                "cleave".to_string(),
                "great_cleave".to_string()
            ],
            &owned,
            &catalog,
            3
        )
        .is_ok());
        assert!(validate_flex_chain(
            &["cleave".to_string(), "power_attack".to_string()],
            &owned,
            &catalog,
            3
        )
        .is_err());
    }

    #[test]
    fn desk_projects_aura_consents_suppressed_conditions_and_timed_leases() {
        let actor = ActorId::new("barbarian");
        let mut ledger = EncounterLedger::new();
        let aura_key = AuraSourceKey::new("skald:inspired_rage");
        ledger.set_active_aura(ActiveAuraState {
            source_key: aura_key.clone(),
            projector: ActorId::new("skald"),
            mechanism_id: MechanismId::new("inspired_rage"),
            label: "Inspired Rage".to_string(),
            radius_feet: 30,
            requires_consent: true,
            own_rage_override_allowed: true,
            active: true,
        });
        assert!(ledger
            .apply_condition(
                actor.clone(),
                "fear_1".to_string(),
                ConditionId::new("shaken"),
                "Intimidate".to_string(),
                Some(4),
            )
            .is_ok());
        assert!(ledger
            .add_suppression_mask(
                actor.clone(),
                "remove_fear".to_string(),
                BTreeSet::from([ConditionId::new("shaken")]),
                "Remove Fear".to_string(),
                Some(10),
            )
            .is_ok());

        let mut flex = MechanismSpec::new(
            "martial_flex",
            "Martial Flexibility",
            ActionEconomyCost::Move,
        );
        flex.atoms
            .push(MechanismAtom::TimedOverlay(TimedOverlaySpec {
                overlay_kind: "combat_feat".to_string(),
                duration_rounds: 10,
                concurrency: None,
                max_chain_len: 2,
                allow_independent_lease: true,
                daily_choice_lock_key: None,
                action_cost: ActionEconomyCost::Move,
                catalog_key: "combat_feats".to_string(),
            }));
        flex.params.push(ParamSpec::FlexChoiceChain {
            name: "flex_chain".to_string(),
            label: "Combat Feats".to_string(),
            catalog_key: "combat_feats".to_string(),
            max_choices: 2,
            daily_lock_key: None,
        });

        let mechanisms = vec![flex];
        let known = vec![actor.clone()];
        let owned = BTreeSet::new();
        let catalogs = BTreeMap::from([(
            "combat_feats".to_string(),
            vec![FlexChoiceOption::new("power_attack", "Power Attack")],
        )]);

        let desk = evaluate_mechanism_desk(&MechanismEvalContext {
            actor: &actor,
            mechanisms: &mechanisms,
            ledger: &ledger,
            known_actors: &known,
            owned_features: &owned,
            flex_catalogs: &catalogs,
        });

        assert_eq!(desk.aura_consents.len(), 1);
        assert_eq!(desk.aura_consents[0].source_key, aura_key);
        assert_eq!(desk.conditions.len(), 1);
        assert!(!desk.conditions[0].effective);
        assert_eq!(
            desk.conditions[0].suppressed_by,
            vec!["Remove Fear".to_string()]
        );
    }
}
