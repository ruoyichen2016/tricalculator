use crate::{
    mechanism_vm::{
        resolve_damage_pipeline, DamageDefenseContext, DamagePipelineReport, DamagePipelineRequest,
        InvocationParams, MechanismVm, RawDamageComponent, RollAnswer, SaveMitigationInput,
        TargetHpState, VmEvent, VmInvokeRequest, VmStep,
    },
    CharacterDraft, Engine, EngineError, EngineResult,
};
use pcgen_core::{
    abstract_values::DiceTerm,
    class_play::*,
    encounter_ledger::{EncounterLedger, PoolKey},
    mechanisms::{
        ActionEconomyCost, ActorId, ChoiceItem, ConditionId, DamageKindTag, DamageStageHook,
        DamageTransformSpec, HookTag, MechanismAtom, MechanismSpec, ParamSpec, PoolId, PoolKind,
        PoolResetCadence, PoolSpec, RiderHookSpec, SaveDamageEffect,
    },
    rule_lens::DrClosureLens,
};
use std::collections::{BTreeMap, BTreeSet};

/// Canonical `EncounterLedger` pool ID for PF1 Cleric Channel Energy.
pub const CHANNEL_ENERGY_POOL_ID: &str = "channel_energy";
/// Canonical `EncounterLedger` pool ID for 3.5e Turn/Rebuke Undead parity.
pub const TURN_UNDEAD_POOL_ID: &str = "turn_undead";
/// Canonical open `InvokeHook` tag emitted by Channel Energy invocations.
pub const CHANNEL_ENERGY_HOOK_TAG: &str = "channel_energy";
/// Standard PF1 Channel Energy burst radius in feet.
pub const CHANNEL_ENERGY_RADIUS_FEET: u32 = 30;

/// Energy polarity channeled by a Cleric (PF1 CRB p.40).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ChannelPolarity {
    Positive,
    Negative,
}

/// Whether a Channel Energy burst heals or harms its matching creature category.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ChannelIntent {
    Heal,
    Harm,
}

/// Resolved PF1 Channel Energy scaling, daily pool, DC, and feat modifiers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChannelEnergyProfile {
    pub cleric_level: u32,
    pub polarity: ChannelPolarity,
    pub charisma_mod: i32,
    pub extra_channel_feats: u32,
    pub daily_uses: u32,
    pub dice_count: u32,
    pub save_dc: i32,
    pub has_selective_channel: bool,
    pub max_selective_exclusions: usize,
    pub has_quick_channel: bool,
}

/// One creature inside or around a PF1 Channel Energy 30-ft burst.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChannelEnergyTarget {
    pub actor_id: ActorId,
    pub body: TargetBody,
    pub distance_feet: u32,
    pub has_line_of_effect: bool,
    pub same_plane: bool,
    /// Required (`Some(true/false)`) for any non-excluded in-range creature harmed by the burst.
    pub will_save_succeeded: Option<bool>,
    /// Optional explicit 6-stage damage defense context; when `None`, derived from `EncounterLedger`.
    pub defense: Option<DamageDefenseContext>,
}

/// Caller request for PF1 Channel Energy resolved through `MechanismIR` and `MechanismVm`.
#[derive(Debug, Clone)]
pub struct ChannelEnergyRequest<'a> {
    pub polarity: ChannelPolarity,
    pub intent: ChannelIntent,
    /// When `true`, uses *Quick Channel* (Move action, spends 2 daily uses).
    pub quick_channel: bool,
    pub dice_rolls: &'a [u32],
    pub targets: &'a [ChannelEnergyTarget],
    /// Targets excluded via *Selective Channeling* (up to Charisma modifier).
    pub excluded_targets: &'a [ActorId],
    /// Independent open riders subscribing to `HookTag("channel_energy")`.
    pub open_riders: &'a [RiderHookSpec],
    pub owned_features: &'a BTreeSet<String>,
}

/// Per-target resolution outcome for a Channel Energy burst.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChannelTargetDisposition {
    ExcludedBySelectiveChannel,
    OutOfRangeOrBlocked,
    UnaffectedBodyType,
    Healed {
        amount: i64,
    },
    Harmed {
        save_succeeded: bool,
        raw_damage: i64,
        applied_damage: i64,
        report: DamagePipelineReport,
    },
}

/// Recorded effect of Channel Energy on one actor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChannelTargetOutcome {
    pub actor_id: ActorId,
    pub disposition: ChannelTargetDisposition,
}

/// Deterministic outcome of PF1 Channel Energy through `MechanismVm`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChannelEnergyOutcome {
    pub ledger: EncounterLedger,
    pub polarity: ChannelPolarity,
    pub intent: ChannelIntent,
    pub action_cost: ActionEconomyCost,
    pub uses_spent: u32,
    pub uses_remaining: u32,
    pub uses_capacity: u32,
    pub dice_count: u32,
    pub dice_sum: i64,
    pub save_dc: i32,
    pub excluded_targets: Vec<ActorId>,
    pub target_outcomes: Vec<ChannelTargetOutcome>,
    pub triggered_riders: Vec<String>,
    pub events: Vec<VmEvent>,
}

fn has_channel_feat(d: &CharacterDraft, owned_features: &BTreeSet<String>, names: &[&str]) -> bool {
    d.abilities.iter().any(|(_, ability)| {
        let trimmed = ability.trim();
        names.iter().any(|n| trimmed.eq_ignore_ascii_case(n))
    }) || owned_features.iter().any(|feat| {
        let trimmed = feat.trim();
        names.iter().any(|n| trimmed.eq_ignore_ascii_case(n))
    })
}

fn extra_channel_count(d: &CharacterDraft) -> u32 {
    d.abilities
        .iter()
        .filter(|(_, name)| {
            let trimmed = name.trim();
            trimmed.eq_ignore_ascii_case("Extra Channel")
                || trimmed.eq_ignore_ascii_case("extra_channel")
        })
        .count() as u32
}

/// Build a declarative `MechanismIR` spec for PF1 Channel Energy.
///
/// - Standard Channel: `ActionEconomyCost::Standard`, `spend_cost: 1`
/// - Quick Channel: `ActionEconomyCost::Move`, `spend_cost: 2`
/// - Emits open `InvokeHook("channel_energy")` so feats/archetype riders attach declaratively.
pub fn pf1_channel_energy_spec(
    profile: &ChannelEnergyProfile,
    intent: ChannelIntent,
    quick_channel: bool,
) -> MechanismSpec {
    let action_cost = if quick_channel {
        ActionEconomyCost::Move
    } else {
        ActionEconomyCost::Standard
    };
    let spend_cost = if quick_channel { 2 } else { 1 };
    let label = match (profile.polarity, intent) {
        (ChannelPolarity::Positive, ChannelIntent::Heal) => "Channel Positive Energy (Heal Living)",
        (ChannelPolarity::Positive, ChannelIntent::Harm) => "Channel Positive Energy (Harm Undead)",
        (ChannelPolarity::Negative, ChannelIntent::Heal) => "Channel Negative Energy (Heal Undead)",
        (ChannelPolarity::Negative, ChannelIntent::Harm) => "Channel Negative Energy (Harm Living)",
    };
    let mut spec = MechanismSpec::new("cleric_channel_energy", label, action_cost);
    spec.emits_invoke_hooks
        .push(HookTag::new(CHANNEL_ENERGY_HOOK_TAG));
    spec.params.push(ParamSpec::Select {
        name: "intent".to_string(),
        label: "Channel Mode".to_string(),
        options: vec![
            ChoiceItem::new("heal", "Heal"),
            ChoiceItem::new("harm", "Harm (Will half)"),
        ],
        required: true,
    });
    spec.params.push(ParamSpec::Boolean {
        name: "quick_channel".to_string(),
        label: "Quick Channel (Move action, 2 uses)".to_string(),
        default_checked: quick_channel,
    });
    if profile.has_selective_channel {
        spec.params.push(ParamSpec::Integer {
            name: "selective_exclusions".to_string(),
            label: "Selective Channel Exclusions".to_string(),
            min: 0,
            max: i32::try_from(profile.max_selective_exclusions).unwrap_or(i32::MAX),
            default_value: 0,
        });
    }
    spec.atoms.push(MechanismAtom::Pool(PoolSpec {
        pool_id: PoolId::new(CHANNEL_ENERGY_POOL_ID),
        max_charges: profile.daily_uses,
        spend_cost,
        cadence: PoolResetCadence::Daily,
        kind: PoolKind::DiscreteUses,
        clamp_to_remaining: false,
    }));
    if intent == ChannelIntent::Harm && profile.dice_count > 0 {
        let damage_kind = match profile.polarity {
            ChannelPolarity::Positive => DamageKindTag::Positive,
            ChannelPolarity::Negative => DamageKindTag::Negative,
        };
        spec.atoms
            .push(MechanismAtom::DamageTransform(DamageTransformSpec {
                transform_id: "channel_energy_burst".to_string(),
                stage: DamageStageHook::RawDice {
                    term: DiceTerm::dice_only(profile.dice_count, 6),
                    empowered: false,
                    maximized: false,
                    damage_kind,
                    bypass_traits: BTreeSet::new(),
                    weapon_enhancement: 0,
                },
            }));
    }
    spec
}

/// Declarative `MechanismIR` spec for 3.5e Turn / Rebuke Undead pool parity.
pub fn dnd35_turning_mechanism_spec(max_uses: u32, rebuke: bool) -> MechanismSpec {
    let (id, name) = if rebuke {
        ("cleric_rebuke_undead", "Rebuke Undead")
    } else {
        ("cleric_turn_undead", "Turn Undead")
    };
    let mut spec = MechanismSpec::new(id, name, ActionEconomyCost::Standard);
    spec.atoms.push(MechanismAtom::Pool(PoolSpec {
        pool_id: PoolId::new(TURN_UNDEAD_POOL_ID),
        max_charges: max_uses,
        spend_cost: 1,
        cadence: PoolResetCadence::Daily,
        kind: PoolKind::DiscreteUses,
        clamp_to_remaining: false,
    }));
    spec
}

fn channel_body_matches(
    polarity: ChannelPolarity,
    intent: ChannelIntent,
    body: TargetBody,
) -> bool {
    match (polarity, intent) {
        (ChannelPolarity::Positive, ChannelIntent::Heal)
        | (ChannelPolarity::Negative, ChannelIntent::Harm) => matches!(body, TargetBody::Living),
        (ChannelPolarity::Positive, ChannelIntent::Harm)
        | (ChannelPolarity::Negative, ChannelIntent::Heal) => matches!(body, TargetBody::Undead),
    }
}

fn require_capable_channeler(d: &CharacterDraft, ledger: &EncounterLedger) -> EngineResult<()> {
    if d.class_play
        .scene
        .actors
        .get("self")
        .is_some_and(|a| a.dead || a.unconscious)
    {
        return Err(EngineError::rule_failure(
            "An unconscious or dead Cleric cannot Channel Energy",
        ));
    }
    let actor = ActorId::new("self");
    for cond in ["unconscious", "paralyzed", "dazed", "stunned"] {
        if ledger.has_effective_condition(&actor, &ConditionId::new(cond)) {
            return Err(EngineError::rule_failure(format!(
                "Cannot Channel Energy while {cond}"
            )));
        }
    }
    Ok(())
}

fn validate_channel_request(
    profile: &ChannelEnergyProfile,
    req: &ChannelEnergyRequest<'_>,
) -> EngineResult<BTreeSet<ActorId>> {
    if req.quick_channel && !profile.has_quick_channel {
        return Err(EngineError::rule_failure(
            "Quick Channel feat is required to channel energy as a move action",
        ));
    }
    let mut excluded_set = BTreeSet::new();
    let mut selective_count = 0usize;
    for id in req.excluded_targets {
        if id.is_empty() || !excluded_set.insert(id.clone()) {
            return Err(EngineError::invalid_input(
                "Selective Channeling exclusions must contain distinct non-empty actor IDs",
            ));
        }
        // PF1 CRB p.40: a Cleric may always choose whether to include herself without Selective Channeling.
        if id.as_str() != "self" {
            selective_count += 1;
        }
    }
    if selective_count > 0 {
        if !profile.has_selective_channel {
            return Err(EngineError::rule_failure(
                "Selective Channeling feat is required to exclude targets from Channel Energy",
            ));
        }
        if selective_count > profile.max_selective_exclusions {
            return Err(EngineError::rule_failure(format!(
                "Selective Channeling allows excluding at most {} target(s) (Charisma modifier), requested {}",
                profile.max_selective_exclusions,
                selective_count
            )));
        }
    }
    if req.dice_rolls.len() != profile.dice_count as usize
        || req.dice_rolls.iter().any(|&die| !(1..=6).contains(&die))
    {
        return Err(EngineError::invalid_input(format!(
            "Channel Energy requires {} d6 roll(s) in 1..=6",
            profile.dice_count
        )));
    }
    let mut seen_targets = BTreeSet::new();
    for target in req.targets {
        if target.actor_id.is_empty() || !seen_targets.insert(target.actor_id.clone()) {
            return Err(EngineError::invalid_input(
                "Channel Energy targets must have distinct non-empty actor IDs",
            ));
        }
        let in_burst = target.distance_feet <= CHANNEL_ENERGY_RADIUS_FEET
            && target.has_line_of_effect
            && target.same_plane;
        if req.intent == ChannelIntent::Harm
            && in_burst
            && !excluded_set.contains(&target.actor_id)
            && channel_body_matches(req.polarity, req.intent, target.body)
            && target.will_save_succeeded.is_none()
        {
            return Err(EngineError::missing_evidence(format!(
                "Record Will save outcome (DC {}) for harmed target '{}'",
                profile.save_dc, target.actor_id
            )));
        }
    }
    Ok(excluded_set)
}

fn resolve_channel_target(
    ledger: &mut EncounterLedger,
    profile: &ChannelEnergyProfile,
    req: &ChannelEnergyRequest<'_>,
    excluded: &BTreeSet<ActorId>,
    dice_sum: i64,
    target: &ChannelEnergyTarget,
) -> EngineResult<ChannelTargetOutcome> {
    if excluded.contains(&target.actor_id) {
        return Ok(ChannelTargetOutcome {
            actor_id: target.actor_id.clone(),
            disposition: ChannelTargetDisposition::ExcludedBySelectiveChannel,
        });
    }
    if target.distance_feet > CHANNEL_ENERGY_RADIUS_FEET
        || !target.has_line_of_effect
        || !target.same_plane
    {
        return Ok(ChannelTargetOutcome {
            actor_id: target.actor_id.clone(),
            disposition: ChannelTargetDisposition::OutOfRangeOrBlocked,
        });
    }
    if !channel_body_matches(req.polarity, req.intent, target.body) {
        return Ok(ChannelTargetOutcome {
            actor_id: target.actor_id.clone(),
            disposition: ChannelTargetDisposition::UnaffectedBodyType,
        });
    }
    if req.intent == ChannelIntent::Heal {
        let healed = crate::heal::apply_ledger_healing(ledger, &target.actor_id, dice_sum);
        return Ok(ChannelTargetOutcome {
            actor_id: target.actor_id.clone(),
            disposition: ChannelTargetDisposition::Healed { amount: healed },
        });
    }
    let saved = target.will_save_succeeded.ok_or_else(|| {
        EngineError::missing_evidence(format!(
            "Missing Will save outcome for target '{}'",
            target.actor_id
        ))
    })?;
    let damage_kind = match req.polarity {
        ChannelPolarity::Positive => DamageKindTag::Positive,
        ChannelPolarity::Negative => DamageKindTag::Negative,
    };
    let defense = target.defense.clone().unwrap_or_else(|| {
        let existing = ledger
            .conditions
            .get(&target.actor_id)
            .cloned()
            .unwrap_or_default();
        let current_temp: i64 = existing
            .temp_hp_pools
            .values()
            .fold(0i64, |acc, p| acc.saturating_add(p.remaining.max(0)));
        DamageDefenseContext {
            save: Some(SaveMitigationInput {
                saved,
                effect: SaveDamageEffect::Half,
            }),
            vulnerabilities: BTreeSet::new(),
            immunities: BTreeSet::new(),
            absorb_pools: BTreeMap::new(),
            dr_entries: Vec::new(),
            energy_resistances: BTreeMap::new(),
            splits: Vec::new(),
            target_hp: TargetHpState {
                max_hp: existing.max_hp,
                current_hp: existing.current_hp,
                current_temp_hp: current_temp,
                con_score: 10,
                rage_hp_mode: None,
            },
            dr_closure: DrClosureLens::Pf1EnhancementClosure,
        }
    });
    let save_input = defense.save.or(Some(SaveMitigationInput {
        saved,
        effect: SaveDamageEffect::Half,
    }));
    let report = resolve_damage_pipeline(&DamagePipelineRequest {
        components: vec![RawDamageComponent {
            label: "Channel Energy".to_string(),
            dice: DiceTerm::dice_only(profile.dice_count, 6),
            rolled_dice_sum: i32::try_from(dice_sum).unwrap_or(i32::MAX),
            empowered: false,
            maximized: false,
            kind: damage_kind,
            bypass_traits: BTreeSet::new(),
            weapon_enhancement: 0,
            dr_closure: defense.dr_closure,
        }],
        save: save_input,
        vulnerabilities: defense.vulnerabilities,
        immunities: defense.immunities,
        absorb_pools: defense.absorb_pools,
        dr_entries: defense.dr_entries,
        energy_resistances: defense.energy_resistances,
        splits: defense.splits,
        target_hp: defense.target_hp,
    })?;
    crate::heal::apply_ledger_damage_report(ledger, &target.actor_id, &report);
    Ok(ChannelTargetOutcome {
        actor_id: target.actor_id.clone(),
        disposition: ChannelTargetDisposition::Harmed {
            save_succeeded: saved,
            raw_damage: dice_sum,
            applied_damage: report.pre_split_total,
            report,
        },
    })
}

impl Engine {
    /// Resolve a Cleric's PF1 Channel Energy profile (daily uses, dice, Will DC,
    /// Selective Channeling exclusion cap, and Quick Channel availability).
    pub fn pf1_channel_energy_profile_checked(
        &self,
        d: &CharacterDraft,
        polarity: ChannelPolarity,
        owned_features: &BTreeSet<String>,
    ) -> EngineResult<ChannelEnergyProfile> {
        let cleric_level = crate::cleric_faith::validate_cleric_channel_faith(d, polarity)?;
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(EngineError::rule_failure(snapshot.diagnostics.join("; ")));
        }
        let cha = snapshot.stats.get("CHA").copied().unwrap_or(10);
        let charisma_mod = (cha - 10).div_euclid(2);
        let extra_channel_feats = extra_channel_count(d);
        let base_uses = (3i32.saturating_add(charisma_mod)).max(0) as u32;
        let daily_uses = base_uses.saturating_add(extra_channel_feats.saturating_mul(2));
        let dice_count = cleric_level.saturating_add(1) / 2;
        let save_dc = 10i32
            .saturating_add(i32::try_from(cleric_level / 2).unwrap_or(i32::MAX))
            .saturating_add(charisma_mod);
        let has_selective_channel = has_channel_feat(
            d,
            owned_features,
            &[
                "Selective Channeling",
                "Selective Channel",
                "selective_channeling",
                "selective_channel",
            ],
        );
        let has_quick_channel =
            has_channel_feat(d, owned_features, &["Quick Channel", "quick_channel"]);
        let max_selective_exclusions = if has_selective_channel {
            usize::try_from(charisma_mod.max(0)).unwrap_or(0)
        } else {
            0
        };
        Ok(ChannelEnergyProfile {
            cleric_level,
            polarity,
            charisma_mod,
            extra_channel_feats,
            daily_uses,
            dice_count,
            save_dc,
            has_selective_channel,
            max_selective_exclusions,
            has_quick_channel,
        })
    }

    /// Execute PF1 Positive/Negative Channel Energy through `MechanismIR` and `MechanismVm`,
    /// enforcing faith/alignment gates, Selective Channeling exclusion limits (<= CHA mod),
    /// and Quick Channel (Move action, 2 uses).
    pub fn pf1_channel_energy_checked(
        &self,
        d: &CharacterDraft,
        ledger: &EncounterLedger,
        req: ChannelEnergyRequest<'_>,
    ) -> EngineResult<ChannelEnergyOutcome> {
        require_capable_channeler(d, ledger)?;
        let profile =
            self.pf1_channel_energy_profile_checked(d, req.polarity, req.owned_features)?;
        let excluded_set = validate_channel_request(&profile, &req)?;
        let spec = pf1_channel_energy_spec(&profile, req.intent, req.quick_channel);
        let action_cost = spec.action_cost;
        let uses_spent = if req.quick_channel { 2 } else { 1 };
        let actor_id = ActorId::new("self");
        let mut owned = req.owned_features.clone();
        for (_, name) in &d.abilities {
            owned.insert(name.trim().to_string());
            owned.insert(name.trim().to_ascii_lowercase().replace(' ', "_"));
        }
        let step = MechanismVm::start(
            ledger,
            VmInvokeRequest {
                actor: actor_id.clone(),
                spec,
                open_riders: req.open_riders.to_vec(),
                owned_features: owned,
                flex_catalog: Vec::new(),
                params: InvocationParams {
                    booleans: BTreeMap::from([("quick_channel".to_string(), req.quick_channel)]),
                    ..InvocationParams::default()
                },
            },
        )?;
        let mut vm_outcome = match step {
            VmStep::Complete(out) => *out,
            VmStep::AwaitRoll {
                request,
                continuation,
            } => {
                let resumed = MechanismVm::resume(
                    *continuation,
                    RollAnswer::new(request.request_id, req.dice_rolls.to_vec()),
                )?;
                match resumed {
                    VmStep::Complete(out) => *out,
                    VmStep::AwaitRoll { request: extra, .. } => {
                        return Err(EngineError::rule_failure(format!(
                            "Unexpected extra roll prompt '{}' during Channel Energy",
                            extra.request_id
                        )));
                    }
                }
            }
        };
        let dice_sum: i64 = req
            .dice_rolls
            .iter()
            .fold(0i64, |acc, &die| acc.saturating_add(i64::from(die)));
        let mut target_outcomes = Vec::with_capacity(req.targets.len());
        for target in req.targets {
            let outcome = resolve_channel_target(
                &mut vm_outcome.ledger,
                &profile,
                &req,
                &excluded_set,
                dice_sum,
                target,
            )?;
            target_outcomes.push(outcome);
        }
        let pool_key = PoolKey::new(actor_id, PoolId::new(CHANNEL_ENERGY_POOL_ID));
        let (uses_remaining, uses_capacity) = vm_outcome
            .ledger
            .pools
            .get(&pool_key)
            .map(|p| (p.remaining(), p.capacity))
            .unwrap_or((0, profile.daily_uses));
        Ok(ChannelEnergyOutcome {
            ledger: vm_outcome.ledger,
            polarity: req.polarity,
            intent: req.intent,
            action_cost,
            uses_spent,
            uses_remaining,
            uses_capacity,
            dice_count: profile.dice_count,
            dice_sum,
            save_dc: profile.save_dc,
            excluded_targets: excluded_set.into_iter().collect(),
            target_outcomes,
            triggered_riders: vm_outcome.triggered_riders,
            events: vm_outcome.events,
        })
    }
}
