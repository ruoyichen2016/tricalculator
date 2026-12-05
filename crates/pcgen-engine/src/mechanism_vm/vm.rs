//! Resumable `MechanismVM` (`VmStep::AwaitRoll | VmStep::Complete`) with
//! serializable continuations and zero hidden RNG.

use super::damage_pipeline::{
    resolve_damage_pipeline, DamagePipelineReport, DamagePipelineRequest, DamageSplitRule,
    RawDamageComponent, SaveMitigationInput, TargetHpState,
};
use super::roll_pipeline::{
    ConcealmentGateConfig, PostRollInterruptConfig, PreRollPoolConfig, RollAnswer, RollOutcome,
    RollPipelineConfig, RollPipelineState, RollPurpose, RollRequest, RollStep,
};
use crate::{EngineError, EngineResult};
use pcgen_core::abstract_values::DiceTerm;
use pcgen_core::coords::{AuraSourceKey, LeaseId};
use pcgen_core::encounter_ledger::{
    AcquireLeaseRequest, ActiveAuraState, ApplyMarkRequest, EncounterLedger, LedgerError,
    RelationalMarkKey, StartClockRequest, TempHpEntry,
};
use pcgen_core::mechanisms::{
    ActorId, AuraConsent, ConditionId, ConditionOperation, DamageKindTag, DamageStageHook, DrRule,
    HookTrigger, MechanismAtom, MechanismSpec, PoolId, PostRollInterruptKind, RiderHookSpec,
    RiderPayload, RollHookStage,
};
use pcgen_core::rule_lens::DrClosureLens;
use pcgen_core::weapon_modes::AttackDelivery;
use pcgen_engine_core::mechanism_eval::{validate_flex_chain, FlexChoiceOption};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Target defense parameters supplied when invoking a damaging mechanism.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DamageDefenseContext {
    pub save: Option<SaveMitigationInput>,
    #[serde(default)]
    pub vulnerabilities: BTreeSet<DamageKindTag>,
    #[serde(default)]
    pub immunities: BTreeSet<DamageKindTag>,
    #[serde(default)]
    pub absorb_pools: BTreeMap<DamageKindTag, u32>,
    #[serde(default)]
    pub dr_entries: Vec<DrRule>,
    #[serde(default)]
    pub energy_resistances: BTreeMap<DamageKindTag, u32>,
    #[serde(default)]
    pub splits: Vec<DamageSplitRule>,
    pub target_hp: TargetHpState,
    #[serde(default)]
    pub dr_closure: DrClosureLens,
}

/// Unrolled damage dice component awaiting caller-provided dice via [`VmStep::AwaitRoll`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct PendingDamageSpec {
    pub label: String,
    pub dice: DiceTerm,
    pub empowered: bool,
    pub maximized: bool,
    pub kind: DamageKindTag,
    pub bypass_traits: BTreeSet<String>,
    pub weapon_enhancement: i32,
    pub dr_closure: DrClosureLens,
}

/// Caller-supplied invocation arguments (mirrors generic zero-JS `FormSpec` submissions).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct InvocationParams {
    pub target: Option<ActorId>,
    #[serde(default)]
    pub evict_ids: Vec<String>,
    #[serde(default)]
    pub flex_choices: Vec<String>,
    pub aura_consent: Option<AuraConsent>,
    #[serde(default)]
    pub integers: BTreeMap<String, i32>,
    #[serde(default)]
    pub booleans: BTreeMap<String, bool>,
    #[serde(default)]
    pub selects: BTreeMap<String, String>,
    pub roll_config: Option<RollPipelineConfig>,
    pub damage_defense: Option<DamageDefenseContext>,
}

/// Top-level request to invoke a [`MechanismSpec`] on an [`EncounterLedger`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VmInvokeRequest {
    pub actor: ActorId,
    pub spec: MechanismSpec,
    #[serde(default)]
    pub open_riders: Vec<RiderHookSpec>,
    #[serde(default)]
    pub owned_features: BTreeSet<String>,
    #[serde(default)]
    pub flex_catalog: Vec<FlexChoiceOption>,
    #[serde(default)]
    pub params: InvocationParams,
}

/// Structured audit event emitted during VM execution.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "event", rename_all = "snake_case")]
pub enum VmEvent {
    PoolSpent {
        pool_id: PoolId,
        amount: u32,
    },
    ClockStarted {
        clock_id: String,
        evicted: Vec<String>,
    },
    RelationalMarkApplied {
        source: ActorId,
        kind: String,
        target: ActorId,
    },
    TimedOverlayLeased {
        lease_id: LeaseId,
        choices: Vec<String>,
        evicted: Vec<String>,
    },
    AuraProjected {
        source_key: AuraSourceKey,
        requires_consent: bool,
    },
    ConditionApplied {
        target: ActorId,
        condition: ConditionId,
    },
    ConditionRemoved {
        target: ActorId,
        condition: ConditionId,
        count: usize,
    },
    SuppressionMaskApplied {
        target: ActorId,
        mask_id: String,
        conditions: BTreeSet<ConditionId>,
    },
    OpenRiderTriggered {
        rider_id: String,
        label: String,
    },
    RollResolved(RollOutcome),
    DamageResolved(DamagePipelineReport),
}

/// Completed outcome returned by [`VmStep::Complete`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VmOutcome {
    pub ledger: EncounterLedger,
    pub events: Vec<VmEvent>,
    pub roll_outcome: Option<RollOutcome>,
    pub damage_report: Option<DamagePipelineReport>,
    pub allocated_lease: Option<LeaseId>,
    pub evicted_occupants: Vec<String>,
    pub triggered_riders: Vec<String>,
}

/// Serializable continuation suspended while awaiting caller dice.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VmContinuation {
    pub ledger: EncounterLedger,
    pub actor: ActorId,
    pub target: ActorId,
    pub events: Vec<VmEvent>,
    pub allocated_lease: Option<LeaseId>,
    pub evicted_occupants: Vec<String>,
    pub triggered_riders: Vec<String>,
    pub roll_pipeline: Option<RollPipelineState>,
    pub roll_outcome: Option<RollOutcome>,
    pub pending_damage: Vec<PendingDamageSpec>,
    pub resolved_damage: Vec<RawDamageComponent>,
    pub damage_defense: Option<DamageDefenseContext>,
    pub pending_request: Option<RollRequest>,
}

/// Result of a single deterministic VM execution step.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "step", rename_all = "snake_case")]
pub enum VmStep {
    AwaitRoll {
        request: RollRequest,
        continuation: Box<VmContinuation>,
    },
    Complete(Box<VmOutcome>),
}

/// Resumable, deterministic Mechanism Virtual Machine.
pub struct MechanismVm;

impl MechanismVm {
    /// Start executing `req` against a cloned copy of `ledger`.
    ///
    /// Mutates only the staged ledger inside the returned [`VmStep`], keeping failures
    /// and suspended continuations atomic.
    pub fn start(ledger: &EncounterLedger, req: VmInvokeRequest) -> EngineResult<VmStep> {
        for feature in &req.spec.required_features {
            if !req.owned_features.contains(feature) {
                return Err(EngineError::rule_failure(format!(
                    "Actor '{}' lacks required feature '{feature}' for '{}'",
                    req.actor, req.spec.name
                )));
            }
        }

        let target = req
            .params
            .target
            .clone()
            .unwrap_or_else(|| req.actor.clone());
        let mut cont = VmContinuation {
            ledger: ledger.clone(),
            actor: req.actor.clone(),
            target,
            events: Vec::new(),
            allocated_lease: None,
            evicted_occupants: Vec::new(),
            triggered_riders: Vec::new(),
            roll_pipeline: None,
            roll_outcome: None,
            pending_damage: Vec::new(),
            resolved_damage: Vec::new(),
            damage_defense: req.params.damage_defense.clone(),
            pending_request: None,
        };

        let mut synthesized_roll_modifiers = Vec::new();
        let mut active_clock_ids = Vec::new();

        for atom in &req.spec.atoms {
            execute_atom(
                &mut cont,
                &req,
                atom,
                &mut synthesized_roll_modifiers,
                &mut active_clock_ids,
            )?;
        }

        apply_matching_riders(
            &mut cont,
            &req,
            &active_clock_ids,
            &mut synthesized_roll_modifiers,
        )?;

        if let Some(config) = resolve_roll_config(&req, &synthesized_roll_modifiers) {
            cont.roll_pipeline = Some(RollPipelineState::new(config));
        }

        drive_continuation(cont, None)
    }

    /// Resume a suspended [`VmContinuation`] with caller-provided dice in `answer`.
    pub fn resume(continuation: VmContinuation, answer: RollAnswer) -> EngineResult<VmStep> {
        drive_continuation(continuation, Some(answer))
    }
}

fn map_ledger_err(err: LedgerError) -> EngineError {
    match err {
        LedgerError::Overflow(msg) => EngineError::overflow(msg),
        LedgerError::InvalidEvictionTarget { .. } => EngineError::invalid_input(err.to_string()),
        LedgerError::InsufficientPool { .. }
        | LedgerError::ConcurrencyEvictionRequired { .. }
        | LedgerError::LockedOut { .. }
        | LedgerError::DailyChoiceLocked { .. }
        | LedgerError::ConsentOverrideDisallowed { .. }
        | LedgerError::MarkNotFound { .. }
        | LedgerError::MarkTargetCapExceeded { .. } => EngineError::rule_failure(err.to_string()),
    }
}

fn execute_atom(
    cont: &mut VmContinuation,
    req: &VmInvokeRequest,
    atom: &MechanismAtom,
    roll_mods: &mut Vec<RollHookStage>,
    active_clock_ids: &mut Vec<String>,
) -> EngineResult<()> {
    match atom {
        MechanismAtom::Pool(pool) => {
            if !cont
                .ledger
                .pools
                .contains_key(&pcgen_core::encounter_ledger::PoolKey::new(
                    req.actor.clone(),
                    pool.pool_id.clone(),
                ))
            {
                cont.ledger.register_pool(
                    req.actor.clone(),
                    pool.pool_id.clone(),
                    pool.max_charges,
                    pool.cadence,
                );
            }
            let spent = cont
                .ledger
                .spend_pool(
                    &req.actor,
                    &pool.pool_id,
                    pool.spend_cost,
                    pool.clamp_to_remaining,
                )
                .map_err(map_ledger_err)?;
            cont.events.push(VmEvent::PoolSpent {
                pool_id: pool.pool_id.clone(),
                amount: spent,
            });
        }
        MechanismAtom::Clock(clock) => {
            let evicted = cont
                .ledger
                .start_clock(StartClockRequest {
                    actor: req.actor.clone(),
                    clock_id: clock.clock_id.clone(),
                    mechanism_id: req.spec.id.clone(),
                    display_name: clock.display_name.clone(),
                    concurrency: clock.concurrency.clone(),
                    max_duration_rounds: clock.max_duration_rounds,
                    linger_rounds: clock.linger_rounds,
                    on_cease_conditions: clock.on_cease_conditions.clone(),
                    evict_ids: req.params.evict_ids.clone(),
                })
                .map_err(map_ledger_err)?;
            active_clock_ids.push(clock.clock_id.clone());
            cont.evicted_occupants.extend(evicted.iter().cloned());
            cont.events.push(VmEvent::ClockStarted {
                clock_id: clock.clock_id.clone(),
                evicted,
            });
        }
        MechanismAtom::RelationalMark(mark) => {
            cont.ledger
                .apply_relational_mark(ApplyMarkRequest {
                    source: req.actor.clone(),
                    kind: mark.kind.clone(),
                    target: cont.target.clone(),
                    mechanism_id: req.spec.id.clone(),
                    duration_rounds: mark.duration_rounds,
                    max_targets_per_source: mark.max_targets_per_source,
                    replace_oldest_on_exceed: mark.replace_oldest_on_exceed,
                    bypass_dr: mark.bypass_dr,
                    channel_deltas: mark.channel_deltas.clone(),
                    target_cooldown_hours: mark.target_cooldown_hours,
                })
                .map_err(map_ledger_err)?;
            cont.events.push(VmEvent::RelationalMarkApplied {
                source: req.actor.clone(),
                kind: mark.kind.clone(),
                target: cont.target.clone(),
            });
        }
        MechanismAtom::OpenRider(_) => {}
        MechanismAtom::AuraProjection(aura) => {
            cont.ledger.set_active_aura(ActiveAuraState {
                source_key: aura.source_key.clone(),
                projector: req.actor.clone(),
                mechanism_id: req.spec.id.clone(),
                label: req.spec.name.clone(),
                radius_feet: aura.radius_feet,
                requires_consent: aura.requires_consent,
                own_rage_override_allowed: aura.own_rage_override_allowed,
                active: true,
            });
            if let Some(consent) = req.params.aura_consent {
                cont.ledger
                    .set_aura_consent(cont.target.clone(), aura.source_key.clone(), consent)
                    .map_err(map_ledger_err)?;
            }
            cont.events.push(VmEvent::AuraProjected {
                source_key: aura.source_key.clone(),
                requires_consent: aura.requires_consent,
            });
        }
        MechanismAtom::TimedOverlay(overlay) => {
            if !req.flex_catalog.is_empty() {
                validate_flex_chain(
                    &req.params.flex_choices,
                    &req.owned_features,
                    &req.flex_catalog,
                    overlay.max_chain_len,
                )?;
            } else if req.params.flex_choices.len() > overlay.max_chain_len as usize {
                return Err(EngineError::rule_failure(format!(
                    "Selected {} choices, exceeding max chain length {}",
                    req.params.flex_choices.len(),
                    overlay.max_chain_len
                )));
            }
            let (lease_id, evicted) = cont
                .ledger
                .acquire_timed_overlay(AcquireLeaseRequest {
                    actor: req.actor.clone(),
                    mechanism_id: req.spec.id.clone(),
                    overlay_kind: overlay.overlay_kind.clone(),
                    concurrency: overlay.concurrency.clone(),
                    granted_choices: req.params.flex_choices.clone(),
                    duration_rounds: overlay.duration_rounds,
                    action_cost: overlay.action_cost,
                    daily_lock_key: overlay.daily_choice_lock_key.clone(),
                    evict_ids: req.params.evict_ids.clone(),
                })
                .map_err(map_ledger_err)?;
            cont.allocated_lease = Some(lease_id);
            cont.evicted_occupants.extend(evicted.iter().cloned());
            cont.events.push(VmEvent::TimedOverlayLeased {
                lease_id,
                choices: req.params.flex_choices.clone(),
                evicted,
            });
        }
        MechanismAtom::ConditionEffect(effect) => {
            let recipient = if effect.applies_to_target {
                cont.target.clone()
            } else {
                req.actor.clone()
            };
            apply_condition_operation(cont, recipient, &effect.operation)?;
        }
        MechanismAtom::RollModifier(modifier) => {
            roll_mods.push(modifier.stage.clone());
        }
        MechanismAtom::DamageTransform(transform) => {
            enqueue_damage_transform(cont, &req.spec.name, &transform.stage);
        }
    }
    Ok(())
}

fn apply_condition_operation(
    cont: &mut VmContinuation,
    recipient: ActorId,
    operation: &ConditionOperation,
) -> EngineResult<()> {
    match operation {
        ConditionOperation::Apply {
            condition,
            duration_rounds,
            source,
            stack_escalation,
        } => {
            let applied_cond = if let Some(escalated) = stack_escalation {
                if cont.ledger.has_effective_condition(&recipient, condition) {
                    escalated.clone()
                } else {
                    condition.clone()
                }
            } else {
                condition.clone()
            };
            let inst_id = format!("{source}:{applied_cond}:{}", cont.ledger.clock.round);
            cont.ledger
                .apply_condition(
                    recipient.clone(),
                    inst_id,
                    applied_cond.clone(),
                    source.clone(),
                    *duration_rounds,
                )
                .map_err(map_ledger_err)?;
            cont.events.push(VmEvent::ConditionApplied {
                target: recipient,
                condition: applied_cond,
            });
        }
        ConditionOperation::Remove { conditions } => {
            for cond in conditions {
                let count = cont.ledger.remove_condition(&recipient, cond);
                cont.events.push(VmEvent::ConditionRemoved {
                    target: recipient.clone(),
                    condition: cond.clone(),
                    count,
                });
            }
        }
        ConditionOperation::SuppressMask {
            mask_id,
            suppressed_conditions,
            duration_rounds,
            source,
        } => {
            cont.ledger
                .add_suppression_mask(
                    recipient.clone(),
                    mask_id.clone(),
                    suppressed_conditions.clone(),
                    source.clone(),
                    *duration_rounds,
                )
                .map_err(map_ledger_err)?;
            cont.events.push(VmEvent::SuppressionMaskApplied {
                target: recipient,
                mask_id: mask_id.clone(),
                conditions: suppressed_conditions.clone(),
            });
        }
    }
    Ok(())
}

fn enqueue_damage_transform(cont: &mut VmContinuation, label: &str, stage: &DamageStageHook) {
    let closure = cont
        .damage_defense
        .as_ref()
        .map_or(DrClosureLens::Dnd35Strict, |d| d.dr_closure);
    match stage {
        DamageStageHook::RawDice {
            term,
            empowered,
            maximized,
            damage_kind,
            bypass_traits,
            weapon_enhancement,
        } => {
            cont.pending_damage.push(PendingDamageSpec {
                label: label.to_string(),
                dice: *term,
                empowered: *empowered,
                maximized: *maximized,
                kind: *damage_kind,
                bypass_traits: bypass_traits.clone(),
                weapon_enhancement: *weapon_enhancement,
                dr_closure: closure,
            });
        }
        DamageStageHook::Vulnerability { damage_kind } => {
            if let Some(defense) = &mut cont.damage_defense {
                defense.vulnerabilities.insert(*damage_kind);
            }
        }
        DamageStageHook::ImmunityOrAbsorb {
            damage_kind,
            immune,
            absorb_pool,
        } => {
            if let Some(defense) = &mut cont.damage_defense {
                if *immune {
                    defense.immunities.insert(*damage_kind);
                } else if *absorb_pool > 0 {
                    defense.absorb_pools.insert(*damage_kind, *absorb_pool);
                }
            }
        }
        DamageStageHook::DrOrEnergyResist { dr, energy_resist } => {
            if let Some(defense) = &mut cont.damage_defense {
                if let Some(rule) = dr {
                    defense.dr_entries.push(rule.clone());
                }
                if let Some(res) = energy_resist {
                    defense
                        .energy_resistances
                        .entry(res.energy)
                        .and_modify(|cur| *cur = (*cur).max(res.amount))
                        .or_insert(res.amount);
                }
            }
        }
        DamageStageHook::DamageSplit {
            linked_actor_id,
            fraction_numerator,
            fraction_denominator,
            label: split_label,
        } => {
            if let Some(defense) = &mut cont.damage_defense {
                defense.splits.push(DamageSplitRule {
                    linked_actor: ActorId::new(linked_actor_id.clone()),
                    fraction_numerator: *fraction_numerator,
                    fraction_denominator: *fraction_denominator,
                    label: split_label.clone(),
                });
            }
        }
        DamageStageHook::SaveMitigation { .. } | DamageStageHook::HpBufferPolicy { .. } => {}
    }
}

fn apply_matching_riders(
    cont: &mut VmContinuation,
    req: &VmInvokeRequest,
    active_clock_ids: &[String],
    roll_mods: &mut Vec<RollHookStage>,
) -> EngineResult<()> {
    for rider in &req.open_riders {
        let unlocked = rider
            .required_features
            .iter()
            .all(|feat| req.owned_features.contains(feat));
        if !unlocked {
            continue;
        }
        let matches = match &rider.trigger {
            HookTrigger::InvokeHook { hook_tag } => req.spec.emits_invoke_hooks.contains(hook_tag),
            HookTrigger::SustainedActive { clock_id } => active_clock_ids.contains(clock_id),
        };
        if !matches {
            continue;
        }
        cont.triggered_riders.push(rider.rider_id.clone());
        cont.events.push(VmEvent::OpenRiderTriggered {
            rider_id: rider.rider_id.clone(),
            label: rider.label.clone(),
        });
        match &rider.payload {
            RiderPayload::CureConditions { conditions } => {
                for cond in conditions {
                    let count = cont.ledger.remove_condition(&cont.target, cond);
                    cont.events.push(VmEvent::ConditionRemoved {
                        target: cont.target.clone(),
                        condition: cond.clone(),
                        count,
                    });
                }
            }
            RiderPayload::ApplyCondition {
                condition,
                duration_rounds,
            } => {
                let op = ConditionOperation::Apply {
                    condition: condition.clone(),
                    duration_rounds: *duration_rounds,
                    source: rider.label.clone(),
                    stack_escalation: None,
                };
                apply_condition_operation(cont, cont.target.clone(), &op)?;
            }
            RiderPayload::AddChannelDeltas { .. } => {}
            RiderPayload::GrantTempHp { pool_name, amount } => {
                let entry = cont
                    .ledger
                    .conditions
                    .entry(cont.target.clone())
                    .or_default();
                entry.temp_hp_pools.insert(
                    pool_name.clone(),
                    TempHpEntry {
                        remaining: i64::from(*amount),
                        expires_round: None,
                    },
                );
            }
            RiderPayload::ExtendMarkRounds {
                mark_kind,
                extra_rounds,
            } => {
                let key = RelationalMarkKey::new(
                    req.actor.clone(),
                    mark_kind.clone(),
                    cont.target.clone(),
                );
                cont.ledger
                    .extend_relational_mark(&key, *extra_rounds)
                    .map_err(map_ledger_err)?;
            }
            RiderPayload::AddDamageTransform { transform } => {
                enqueue_damage_transform(cont, &rider.label, &transform.stage);
            }
            RiderPayload::AddRollModifier { modifier } => {
                roll_mods.push(modifier.stage.clone());
            }
        }
    }
    Ok(())
}

fn resolve_roll_config(
    req: &VmInvokeRequest,
    roll_mods: &[RollHookStage],
) -> Option<RollPipelineConfig> {
    if req.params.roll_config.is_none() && roll_mods.is_empty() {
        return None;
    }
    let mut cfg = req
        .params
        .roll_config
        .clone()
        .unwrap_or(RollPipelineConfig {
            label: req.spec.name.clone(),
            delivery: AttackDelivery::Melee,
            base_modifier: 0,
            target_dc: None,
            crit_profile: None,
            stack_crit_doublers: false,
            pre_roll: PreRollPoolConfig::default(),
            concealment: None,
            post_roll_interrupts: Vec::new(),
        });
    for stage in roll_mods {
        match stage {
            RollHookStage::PreRollPool { policy } => cfg.pre_roll.policies.push(*policy),
            RollHookStage::ConcealmentGate {
                base_miss_chance_percent,
                reroll_miss_on_fail,
                ignore_non_total_concealment,
                total_concealment,
            } => {
                cfg.concealment = Some(ConcealmentGateConfig {
                    base_miss_chance_percent: *base_miss_chance_percent,
                    total_concealment: *total_concealment,
                    ignore_non_total_concealment: *ignore_non_total_concealment,
                    reroll_miss_on_fail: *reroll_miss_on_fail,
                });
            }
            RollHookStage::RollDelta { delta, .. } => {
                cfg.base_modifier = cfg.base_modifier.saturating_add(*delta);
            }
            RollHookStage::PostRollInterrupt { kind } => match kind {
                PostRollInterruptKind::OnceOnlyReroll {
                    must_take_second,
                    bonus,
                } => cfg
                    .post_roll_interrupts
                    .push(PostRollInterruptConfig::OnceOnlyReroll {
                        label: req.spec.name.clone(),
                        must_take_second: *must_take_second,
                        bonus: *bonus,
                    }),
                PostRollInterruptKind::OpportuneParry {
                    parry_attack_bonus,
                    size_diff_penalty,
                    riposte_on_success,
                } => cfg
                    .post_roll_interrupts
                    .push(PostRollInterruptConfig::OpportuneParry {
                        parry_attack_bonus: *parry_attack_bonus,
                        size_diff_penalty: *size_diff_penalty,
                        riposte_on_success: *riposte_on_success,
                        weapon_has_melee_mode: true,
                    }),
                PostRollInterruptKind::DeflectArrows { requires_free_hand } => {
                    let has_free_hand = req
                        .params
                        .booleans
                        .get("has_free_hand")
                        .copied()
                        .unwrap_or(false);
                    cfg.post_roll_interrupts
                        .push(PostRollInterruptConfig::DeflectArrows {
                            requires_free_hand: *requires_free_hand,
                            has_free_hand,
                            already_used_this_round: false,
                        });
                }
            },
        }
    }
    Some(cfg)
}

fn drive_continuation(
    mut cont: VmContinuation,
    mut incoming_answer: Option<RollAnswer>,
) -> EngineResult<VmStep> {
    // Phase 1: Advance the 4-hook roll pipeline if present and unfinished.
    if let Some(mut pipe) = cont.roll_pipeline.take() {
        let step = pipe.step(incoming_answer.take())?;
        match step {
            RollStep::AwaitRoll(request) => {
                cont.roll_pipeline = Some(pipe);
                cont.pending_request = Some(request.clone());
                return Ok(VmStep::AwaitRoll {
                    request,
                    continuation: Box::new(cont),
                });
            }
            RollStep::Resolved(outcome) => {
                cont.pending_request = None;
                let missed = !outcome.hit;
                cont.events.push(VmEvent::RollResolved(outcome.clone()));
                cont.roll_outcome = Some(outcome);
                if missed {
                    cont.pending_damage.clear();
                }
            }
        }
    }

    // Phase 2: Consume an incoming damage-dice answer if one was pending.
    if let Some(pending_req) = cont.pending_request.take() {
        let answer = incoming_answer.take().ok_or_else(|| {
            EngineError::invalid_input(format!(
                "Continuation requires answer for '{}'",
                pending_req.request_id
            ))
        })?;
        pending_req.validate_answer(&answer)?;
        if let RollPurpose::DamageDice {
            component_index, ..
        } = pending_req.purpose
        {
            if let Some(spec) = cont.pending_damage.get(component_index).cloned() {
                let sum: i32 = answer
                    .dice
                    .iter()
                    .fold(0i32, |acc, &d| acc.saturating_add(d as i32));
                cont.resolved_damage.push(RawDamageComponent {
                    label: spec.label,
                    dice: spec.dice,
                    rolled_dice_sum: sum,
                    empowered: spec.empowered,
                    maximized: spec.maximized,
                    kind: spec.kind,
                    bypass_traits: spec.bypass_traits,
                    weapon_enhancement: spec.weapon_enhancement,
                    dr_closure: spec.dr_closure,
                });
            }
        }
    } else if incoming_answer.is_some() {
        return Err(EngineError::invalid_input(
            "Unexpected roll answer for continuation with no pending request",
        ));
    }

    // Phase 3: Request dice for any remaining pending damage components.
    while cont.resolved_damage.len() < cont.pending_damage.len() {
        let idx = cont.resolved_damage.len();
        let spec = cont.pending_damage[idx].clone();
        // Pure Maximize without Empower or 0-count dice needs zero dice rolls!
        // Empower + Maximize STILL needs rolled dice for floor((roll + flat) / 2)!
        let needs_roll =
            spec.dice.count > 0 && spec.dice.sides > 0 && (!spec.maximized || spec.empowered);
        if needs_roll {
            let request = RollRequest {
                request_id: format!("damage_dice_{idx}"),
                label: format!("{} ({}d{})", spec.label, spec.dice.count, spec.dice.sides),
                dice_count: spec.dice.count,
                sides: spec.dice.sides,
                purpose: RollPurpose::DamageDice {
                    component_index: idx,
                    label: spec.label.clone(),
                },
            };
            cont.pending_request = Some(request.clone());
            return Ok(VmStep::AwaitRoll {
                request,
                continuation: Box::new(cont),
            });
        }
        cont.resolved_damage.push(RawDamageComponent {
            label: spec.label,
            dice: spec.dice,
            rolled_dice_sum: 0,
            empowered: spec.empowered,
            maximized: spec.maximized,
            kind: spec.kind,
            bypass_traits: spec.bypass_traits,
            weapon_enhancement: spec.weapon_enhancement,
            dr_closure: spec.dr_closure,
        });
    }

    // Phase 4: Execute the 6-stage damage pipeline when damage components exist.
    let mut damage_report = None;
    if !cont.resolved_damage.is_empty() {
        let defense = cont.damage_defense.clone().unwrap_or(DamageDefenseContext {
            save: None,
            vulnerabilities: BTreeSet::new(),
            immunities: BTreeSet::new(),
            absorb_pools: BTreeMap::new(),
            dr_entries: Vec::new(),
            energy_resistances: BTreeMap::new(),
            splits: Vec::new(),
            target_hp: TargetHpState {
                max_hp: 100,
                current_hp: 100,
                current_temp_hp: 0,
                con_score: 10,
                rage_hp_mode: None,
            },
            dr_closure: DrClosureLens::Dnd35Strict,
        });
        let report = resolve_damage_pipeline(&DamagePipelineRequest {
            components: cont.resolved_damage.clone(),
            save: defense.save,
            vulnerabilities: defense.vulnerabilities,
            immunities: defense.immunities,
            absorb_pools: defense.absorb_pools,
            dr_entries: defense.dr_entries,
            energy_resistances: defense.energy_resistances,
            splits: defense.splits,
            target_hp: defense.target_hp,
        })?;
        cont.events.push(VmEvent::DamageResolved(report.clone()));
        damage_report = Some(report);
    }

    Ok(VmStep::Complete(Box::new(VmOutcome {
        ledger: cont.ledger,
        events: cont.events,
        roll_outcome: cont.roll_outcome,
        damage_report,
        allocated_lease: cont.allocated_lease,
        evicted_occupants: cont.evicted_occupants,
        triggered_riders: cont.triggered_riders,
    })))
}

#[cfg(test)]
mod tests {
    use super::super::roll_pipeline::PostRollEvent;
    use super::*;
    use pcgen_core::mechanisms::{
        ActionEconomyCost, ConditionId, DamageTransformSpec, HookTag, PoolKind, PoolResetCadence,
        PoolSpec, RollModifierSpec, RollPoolPolicy,
    };

    #[test]
    fn resumable_vm_serializes_await_roll_continuation_and_runs_empower_maximize() {
        let mut spec = MechanismSpec::new(
            "empowered_maximized_ray",
            "Scorching Ray (Empowered, Maximized)",
            ActionEconomyCost::Standard,
        );
        spec.atoms
            .push(MechanismAtom::RollModifier(RollModifierSpec {
                modifier_id: "fortune".to_string(),
                stage: RollHookStage::PreRollPool {
                    policy: RollPoolPolicy::RollTwiceTakeHighest,
                },
            }));
        spec.atoms
            .push(MechanismAtom::DamageTransform(DamageTransformSpec {
                transform_id: "ray_fire".to_string(),
                stage: DamageStageHook::RawDice {
                    term: DiceTerm::new(2, 8, 10),
                    empowered: true,
                    maximized: true,
                    damage_kind: DamageKindTag::Fire,
                    bypass_traits: BTreeSet::new(),
                    weapon_enhancement: 0,
                },
            }));

        let ledger = EncounterLedger::new();
        let req = VmInvokeRequest {
            actor: ActorId::new("wizard"),
            spec,
            open_riders: Vec::new(),
            owned_features: BTreeSet::new(),
            flex_catalog: Vec::new(),
            params: InvocationParams {
                target: Some(ActorId::new("troll")),
                roll_config: Some(RollPipelineConfig {
                    label: "Ranged Touch Attack".to_string(),
                    delivery: AttackDelivery::Projectile,
                    base_modifier: 7,
                    target_dc: Some(14),
                    crit_profile: None,
                    stack_crit_doublers: false,
                    pre_roll: PreRollPoolConfig::default(),
                    concealment: None,
                    post_roll_interrupts: Vec::new(),
                }),
                damage_defense: Some(DamageDefenseContext {
                    save: None,
                    vulnerabilities: BTreeSet::from([DamageKindTag::Fire]),
                    immunities: BTreeSet::new(),
                    absorb_pools: BTreeMap::new(),
                    dr_entries: Vec::new(),
                    energy_resistances: BTreeMap::new(),
                    splits: Vec::new(),
                    target_hp: TargetHpState {
                        max_hp: 63,
                        current_hp: 63,
                        current_temp_hp: 0,
                        con_score: 20,
                        rage_hp_mode: None,
                    },
                    dr_closure: DrClosureLens::Pf1EnhancementClosure,
                }),
                ..InvocationParams::default()
            },
        };

        // Step 1: pauses for Fortune 2d20 attack roll.
        let (req1, cont1) = match MechanismVm::start(&ledger, req) {
            Ok(VmStep::AwaitRoll {
                request,
                continuation,
            }) => (request, *continuation),
            other => panic!("expected AwaitRoll for attack, got {other:?}"),
        };
        assert_eq!(req1.dice_count, 2);
        assert_eq!(req1.sides, 20);

        // Verify continuation serializes & deserializes losslessly (zero hidden RNG!).
        let saved = match serde_json::to_string(&cont1) {
            Ok(s) => s,
            Err(err) => panic!("serialize continuation failed: {err}"),
        };
        let restored: VmContinuation = match serde_json::from_str(&saved) {
            Ok(v) => v,
            Err(err) => panic!("deserialize continuation failed: {err}"),
        };

        // Step 2: supply 2d20 = [3, 15] -> hits AC 14 -> pauses for Empower+Maximize 2d8 damage roll!
        let (req2, cont2) =
            match MechanismVm::resume(restored, RollAnswer::new(req1.request_id, vec![3, 15])) {
                Ok(VmStep::AwaitRoll {
                    request,
                    continuation,
                }) => (request, *continuation),
                other => panic!("expected AwaitRoll for damage dice, got {other:?}"),
            };
        assert_eq!(req2.dice_count, 2);
        assert_eq!(req2.sides, 8);

        // Step 3: supply 2d8 = [4, 5] (sum 9):
        // Empower + Maximize on 2d8+10 => 26 + floor((9+10)/2) = 35
        // Troll Fire Vulnerability x1.5 => 35 + 17 = 52!
        let outcome = match MechanismVm::resume(cont2, RollAnswer::new(req2.request_id, vec![4, 5]))
        {
            Ok(VmStep::Complete(o)) => *o,
            other => panic!("expected Complete, got {other:?}"),
        };
        let report = match outcome.damage_report {
            Some(r) => r,
            None => panic!("expected damage report"),
        };
        assert_eq!(report.component_traces[0].stage_1_raw, 35);
        assert_eq!(report.component_traces[0].stage_3_after_vulnerability, 52);
        assert_eq!(report.resulting_hp.current_hp, 11);
    }

    #[test]
    fn open_hook_mercy_cures_condition_on_lay_on_hands_invocation() {
        let paladin = ActorId::new("paladin");
        let ally = ActorId::new("fighter");
        let mut ledger = EncounterLedger::new();
        assert!(ledger
            .apply_condition(
                ally.clone(),
                "fatigue_1".to_string(),
                ConditionId::new("fatigued"),
                "Rage".to_string(),
                None,
            )
            .is_ok());

        let mut loh =
            MechanismSpec::new("lay_on_hands", "Lay on Hands", ActionEconomyCost::Standard);
        loh.emits_invoke_hooks.push(HookTag::new("lay_on_hands"));
        loh.atoms.push(MechanismAtom::Pool(PoolSpec {
            pool_id: PoolId::new("lay_on_hands"),
            max_charges: 4,
            spend_cost: 1,
            cadence: PoolResetCadence::Daily,
            kind: PoolKind::DiscreteUses,
            clamp_to_remaining: false,
        }));

        let mercy = RiderHookSpec {
            rider_id: "mercy_fatigued".to_string(),
            label: "Mercy: Fatigued".to_string(),
            trigger: HookTrigger::InvokeHook {
                hook_tag: HookTag::new("lay_on_hands"),
            },
            required_features: vec!["mercy_fatigued".to_string()],
            payload: RiderPayload::CureConditions {
                conditions: vec![ConditionId::new("fatigued")],
            },
        };

        let step = MechanismVm::start(
            &ledger,
            VmInvokeRequest {
                actor: paladin,
                spec: loh,
                open_riders: vec![mercy],
                owned_features: BTreeSet::from(["mercy_fatigued".to_string()]),
                flex_catalog: Vec::new(),
                params: InvocationParams {
                    target: Some(ally.clone()),
                    ..InvocationParams::default()
                },
            },
        );
        let outcome = match step {
            Ok(VmStep::Complete(o)) => *o,
            other => panic!("expected Complete, got {other:?}"),
        };
        assert_eq!(outcome.triggered_riders, vec!["mercy_fatigued".to_string()]);
        assert!(!outcome
            .ledger
            .has_effective_condition(&ally, &ConditionId::new("fatigued")));
    }

    #[test]
    fn sustained_rage_triggers_open_rage_power_rider_and_martial_flex_vm_leases() {
        let barb = ActorId::new("barbarian");
        let ledger = EncounterLedger::new();

        let mut rage = MechanismSpec::new("unchained_rage", "Rage", ActionEconomyCost::Free);
        rage.atoms
            .push(MechanismAtom::Clock(pcgen_core::mechanisms::ClockSpec {
                clock_id: "rage".to_string(),
                display_name: "Unchained Rage".to_string(),
                max_duration_rounds: Some(10),
                upkeep_pool: Some(PoolId::new("rage_rounds")),
                upkeep_cost_per_round: 1,
                linger_rounds: 0,
                concurrency: Some(pcgen_core::mechanisms::ConcurrencySlot::new(
                    "rage_state",
                    1,
                    pcgen_core::mechanisms::ReplacePolicy::NormalCease,
                )),
                on_cease_conditions: vec![ConditionId::new("fatigued")],
            }));
        let temp_hp_power = RiderHookSpec {
            rider_id: "unchained_rage_temp_hp".to_string(),
            label: "Unchained Rage Temp HP".to_string(),
            trigger: HookTrigger::SustainedActive {
                clock_id: "rage".to_string(),
            },
            required_features: vec!["unchained_rage".to_string()],
            payload: RiderPayload::GrantTempHp {
                pool_name: "rage_temp_hp".to_string(),
                amount: 16,
            },
        };

        let res = MechanismVm::start(
            &ledger,
            VmInvokeRequest {
                actor: barb.clone(),
                spec: rage,
                open_riders: vec![temp_hp_power],
                owned_features: BTreeSet::from(["unchained_rage".to_string()]),
                flex_catalog: Vec::new(),
                params: InvocationParams::default(),
            },
        );
        let outcome = match res {
            Ok(VmStep::Complete(o)) => *o,
            other => panic!("expected Complete for Rage, got {other:?}"),
        };
        assert_eq!(
            outcome.triggered_riders,
            vec!["unchained_rage_temp_hp".to_string()]
        );
        assert_eq!(
            outcome
                .ledger
                .conditions
                .get(&barb)
                .and_then(|s| s.temp_hp_pools.get("rage_temp_hp"))
                .map(|t| t.remaining),
            Some(16)
        );

        // Martial Flexibility via VM allocates monotonic LeaseId and validates sequential chain.
        let mut flex = MechanismSpec::new(
            "martial_flexibility",
            "Martial Flexibility",
            ActionEconomyCost::Move,
        );
        flex.atoms.push(MechanismAtom::TimedOverlay(
            pcgen_core::mechanisms::TimedOverlaySpec {
                overlay_kind: "combat_feats".to_string(),
                duration_rounds: 10,
                concurrency: Some(pcgen_core::mechanisms::ConcurrencySlot::new(
                    "martial_flexibility",
                    2,
                    pcgen_core::mechanisms::ReplacePolicy::SkipLinger,
                )),
                max_chain_len: 2,
                allow_independent_lease: true,
                daily_choice_lock_key: None,
                action_cost: ActionEconomyCost::Move,
                catalog_key: "combat_feats".to_string(),
            },
        ));
        let mut flex_ledger = EncounterLedger::new();
        flex_ledger.set_concurrency_cap(
            barb.clone(),
            pcgen_core::mechanisms::ConcurrencyGroupId::new("martial_flexibility"),
            3,
        );
        let catalog = vec![
            FlexChoiceOption::new("power_attack", "Power Attack"),
            FlexChoiceOption::new("cleave", "Cleave")
                .with_prerequisites(vec!["power_attack".to_string()]),
        ];
        let flex_res = MechanismVm::start(
            &flex_ledger,
            VmInvokeRequest {
                actor: barb,
                spec: flex,
                open_riders: Vec::new(),
                owned_features: BTreeSet::new(),
                flex_catalog: catalog,
                params: InvocationParams {
                    flex_choices: vec!["power_attack".to_string(), "cleave".to_string()],
                    ..InvocationParams::default()
                },
            },
        );
        let flex_out = match flex_res {
            Ok(VmStep::Complete(o)) => *o,
            other => panic!("expected Complete for Martial Flexibility, got {other:?}"),
        };
        assert_eq!(flex_out.allocated_lease, Some(LeaseId::new(1)));
        assert_eq!(flex_out.ledger.timed_overlays.len(), 1);
    }

    #[test]
    fn vm_deflect_arrows_honors_requires_free_hand() {
        let defender = ActorId::new("monk");
        let ledger = EncounterLedger::new();

        // 1. requires_free_hand == false must deflect even when has_free_hand is false.
        let mut deflect_no_hand_req = MechanismSpec::new(
            "missile_shield",
            "Missile Shield",
            ActionEconomyCost::Immediate,
        );
        deflect_no_hand_req
            .atoms
            .push(MechanismAtom::RollModifier(RollModifierSpec {
                modifier_id: "missile_shield".to_string(),
                stage: RollHookStage::PostRollInterrupt {
                    kind: PostRollInterruptKind::DeflectArrows {
                        requires_free_hand: false,
                    },
                },
            }));
        let base_roll = RollPipelineConfig {
            label: "Arrow Attack".to_string(),
            delivery: AttackDelivery::Projectile,
            base_modifier: 10,
            target_dc: Some(15),
            crit_profile: None,
            stack_crit_doublers: false,
            pre_roll: PreRollPoolConfig::default(),
            concealment: None,
            post_roll_interrupts: Vec::new(),
        };
        let (r1, c1) = match MechanismVm::start(
            &ledger,
            VmInvokeRequest {
                actor: defender.clone(),
                spec: deflect_no_hand_req,
                open_riders: Vec::new(),
                owned_features: BTreeSet::new(),
                flex_catalog: Vec::new(),
                params: InvocationParams {
                    roll_config: Some(base_roll.clone()),
                    ..InvocationParams::default()
                },
            },
        ) {
            Ok(VmStep::AwaitRoll {
                request,
                continuation,
            }) => (request, *continuation),
            other => panic!("expected AwaitRoll, got {other:?}"),
        };
        let o1 = match MechanismVm::resume(c1, RollAnswer::new(r1.request_id, vec![16])) {
            Ok(VmStep::Complete(o)) => *o,
            other => panic!("expected Complete, got {other:?}"),
        };
        assert_eq!(o1.roll_outcome.as_ref().map(|r| r.hit), Some(false));
        assert!(o1.roll_outcome.as_ref().is_some_and(|r| r
            .post_roll_events
            .contains(&PostRollEvent::DeflectedByArrows)));

        // 2. requires_free_hand == true does NOT deflect when has_free_hand is false,
        //    and DOES deflect when has_free_hand is true.
        let mut deflect_req_hand = MechanismSpec::new(
            "deflect_arrows",
            "Deflect Arrows",
            ActionEconomyCost::Immediate,
        );
        deflect_req_hand
            .atoms
            .push(MechanismAtom::RollModifier(RollModifierSpec {
                modifier_id: "deflect_arrows".to_string(),
                stage: RollHookStage::PostRollInterrupt {
                    kind: PostRollInterruptKind::DeflectArrows {
                        requires_free_hand: true,
                    },
                },
            }));

        let (r2, c2) = match MechanismVm::start(
            &ledger,
            VmInvokeRequest {
                actor: defender.clone(),
                spec: deflect_req_hand.clone(),
                open_riders: Vec::new(),
                owned_features: BTreeSet::new(),
                flex_catalog: Vec::new(),
                params: InvocationParams {
                    roll_config: Some(base_roll.clone()),
                    ..InvocationParams::default()
                },
            },
        ) {
            Ok(VmStep::AwaitRoll {
                request,
                continuation,
            }) => (request, *continuation),
            other => panic!("expected AwaitRoll, got {other:?}"),
        };
        let o2 = match MechanismVm::resume(c2, RollAnswer::new(r2.request_id, vec![16])) {
            Ok(VmStep::Complete(o)) => *o,
            other => panic!("expected Complete, got {other:?}"),
        };
        assert_eq!(o2.roll_outcome.as_ref().map(|r| r.hit), Some(true));
        assert!(o2.roll_outcome.as_ref().is_some_and(|r| !r
            .post_roll_events
            .contains(&PostRollEvent::DeflectedByArrows)));

        let (r3, c3) = match MechanismVm::start(
            &ledger,
            VmInvokeRequest {
                actor: defender,
                spec: deflect_req_hand,
                open_riders: Vec::new(),
                owned_features: BTreeSet::new(),
                flex_catalog: Vec::new(),
                params: InvocationParams {
                    booleans: BTreeMap::from([("has_free_hand".to_string(), true)]),
                    roll_config: Some(base_roll),
                    ..InvocationParams::default()
                },
            },
        ) {
            Ok(VmStep::AwaitRoll {
                request,
                continuation,
            }) => (request, *continuation),
            other => panic!("expected AwaitRoll, got {other:?}"),
        };
        let o3 = match MechanismVm::resume(c3, RollAnswer::new(r3.request_id, vec![16])) {
            Ok(VmStep::Complete(o)) => *o,
            other => panic!("expected Complete, got {other:?}"),
        };
        assert_eq!(o3.roll_outcome.as_ref().map(|r| r.hit), Some(false));
        assert!(o3.roll_outcome.as_ref().is_some_and(|r| r
            .post_roll_events
            .contains(&PostRollEvent::DeflectedByArrows)));
    }

    #[test]
    fn vm_relational_mark_enforces_target_cap() {
        let ledger = EncounterLedger::new();
        let mut smite = MechanismSpec::new("smite_evil", "Smite Evil", ActionEconomyCost::Swift);
        smite.atoms.push(MechanismAtom::RelationalMark(
            pcgen_core::mechanisms::RelationalMarkSpec {
                kind: "smite_evil".to_string(),
                duration_rounds: None,
                max_targets_per_source: 1,
                replace_oldest_on_exceed: true,
                bypass_dr: true,
                channel_deltas: Vec::new(),
                target_cooldown_hours: None,
            },
        ));
        let pal = ActorId::new("paladin");
        let after_first = match MechanismVm::start(
            &ledger,
            VmInvokeRequest {
                actor: pal.clone(),
                spec: smite.clone(),
                open_riders: Vec::new(),
                owned_features: BTreeSet::new(),
                flex_catalog: Vec::new(),
                params: InvocationParams {
                    target: Some(ActorId::new("demon_1")),
                    ..InvocationParams::default()
                },
            },
        ) {
            Ok(VmStep::Complete(o)) => o.ledger,
            other => panic!("expected Complete, got {other:?}"),
        };
        let after_second = match MechanismVm::start(
            &after_first,
            VmInvokeRequest {
                actor: pal.clone(),
                spec: smite,
                open_riders: Vec::new(),
                owned_features: BTreeSet::new(),
                flex_catalog: Vec::new(),
                params: InvocationParams {
                    target: Some(ActorId::new("demon_2")),
                    ..InvocationParams::default()
                },
            },
        ) {
            Ok(VmStep::Complete(o)) => o.ledger,
            other => panic!("expected Complete, got {other:?}"),
        };
        assert_eq!(after_second.relational_marks.len(), 1);
        assert!(after_second
            .relational_marks
            .contains_key(&RelationalMarkKey::new(
                pal.clone(),
                "smite_evil",
                "demon_2",
            )));

        // Strict cap (replace_oldest_on_exceed = false) rejects a second target via MechanismVm.
        let mut strict_smite =
            MechanismSpec::new("smite_strict", "Strict Smite", ActionEconomyCost::Swift);
        strict_smite.atoms.push(MechanismAtom::RelationalMark(
            pcgen_core::mechanisms::RelationalMarkSpec {
                kind: "smite_evil".to_string(),
                duration_rounds: None,
                max_targets_per_source: 1,
                replace_oldest_on_exceed: false,
                bypass_dr: true,
                channel_deltas: Vec::new(),
                target_cooldown_hours: None,
            },
        ));
        let denied = MechanismVm::start(
            &after_second,
            VmInvokeRequest {
                actor: pal,
                spec: strict_smite,
                open_riders: Vec::new(),
                owned_features: BTreeSet::new(),
                flex_catalog: Vec::new(),
                params: InvocationParams {
                    target: Some(ActorId::new("demon_3")),
                    ..InvocationParams::default()
                },
            },
        );
        assert!(denied.is_err());
    }
}
