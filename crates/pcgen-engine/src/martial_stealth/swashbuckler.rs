//! Complete Warrior pp.11-12: native base-class defensive and critical features,
//! plus PF1 Flying Blade Swashbuckler multi-modal thrown Dagger and off-turn
//! *Opportune Parry and Riposte* via `wield_eval` + 4-hook `RollPipelineState`.
use crate::mechanism_vm::{
    ConcealmentGateConfig, InvocationParams, MechanismVm, PostRollEvent, PostRollInterruptConfig,
    PreRollPoolConfig, RollAnswer, RollOutcome, RollPipelineConfig, RollPipelineState, RollStep,
    VmInvokeRequest, VmStep,
};
use crate::rogue_strike::precision_pipeline::{
    checked_expiry, evaluate_available_checked, evaluate_class_play_insightful_strike, finish_play,
    registered_actor, validate_d20, validate_source_text, LegacyExt, OptionExt,
};
use crate::{CharacterDraft, EngineError, EngineResult};
use pcgen_core::encounter_ledger::{EncounterLedger, PoolKey};
use pcgen_core::mechanisms::{
    ActionEconomyCost, ActorId, MechanismAtom, MechanismSpec, PoolId, PoolKind, PoolResetCadence,
    PoolSpec,
};
use pcgen_core::weapon_modes::{AttackDelivery, CreatureSize, WeaponSpec, WieldTopology};
pub(crate) use pcgen_engine_core::play_queries::swashbuckler::lightly_equipped;
use pcgen_engine_core::wield_eval::{
    evaluate_weapon_modes, query_off_turn_melee_reaction, OffTurnReactionEvaluation,
    OffTurnReactionQuery, ThrownActionEconomy, WeaponEvalContext,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

pub const POOL_SWASHBUCKLER_PANACHE: &str = "panache";

/// Input request for evaluating a PF1 Flying Blade Swashbuckler thrown attack
/// on a multi-modal [`WeaponSpec`] without cloning or mutating blueprints.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FlyingBladeThrowRequest {
    pub swashbuckler: ActorId,
    pub weapon: WeaponSpec,
    pub eval_ctx: WeaponEvalContext,
    pub swashbuckler_level: u32,
    pub distance_feet: u32,
    pub current_panache: u32,
    pub has_backup_weapon_in_hand: bool,
}

/// Complete multi-modal evaluation of a Flying Blade Swashbuckler thrown attack
/// and immediate off-turn *Opportune Parry* readiness on the exact same [`WeaponSpec`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FlyingBladeThrowEvaluation {
    pub attack_ability: String,
    pub attack_ability_mod: i32,
    pub damage_ability: String,
    pub damage_ability_mod: i32,
    pub precise_strike_bonus: i32,
    pub thrown_economy: ThrownActionEconomy,
    pub off_turn_parry_readiness: OffTurnReactionEvaluation,
}

/// Evaluate a Flying Blade Swashbuckler thrown weapon profile (e.g. Dagger with
/// *Returning* vs *Blinkback Belt*, even when multiclassed with Unchained Rogue
/// *Finesse Training* so DEX-to-damage does NOT leak onto `AttackDelivery::Thrown`).
pub fn evaluate_flying_blade_throw(
    req: &FlyingBladeThrowRequest,
) -> EngineResult<FlyingBladeThrowEvaluation> {
    let eval = evaluate_weapon_modes(&req.weapon, &req.eval_ctx);
    let thrown = eval.thrown().ok_or_else(|| {
        EngineError::rule_failure(format!(
            "Weapon '{}' does not expose a Thrown usage mode",
            req.weapon.name
        ))
    })?;
    let economy = thrown.thrown_economy.ok_or_else(|| {
        EngineError::rule_failure("Thrown usage mode missing action economy metadata")
    })?;
    let precise_strike_bonus =
        if req.swashbuckler_level >= 3 && req.current_panache >= 1 && req.distance_feet <= 30 {
            i32::try_from(req.swashbuckler_level).unwrap_or(i32::MAX)
        } else {
            0
        };
    let off_turn_parry_readiness = query_off_turn_melee_reaction(
        &req.weapon,
        OffTurnReactionQuery {
            last_attack_delivery: Some(AttackDelivery::Thrown),
            last_thrown_post_state: Some(economy.post_throw_state),
            has_backup_weapon_in_hand: req.has_backup_weapon_in_hand,
            active_topology: WieldTopology::OneHanded,
        },
    );
    Ok(FlyingBladeThrowEvaluation {
        attack_ability: thrown.attack_ability.clone(),
        attack_ability_mod: thrown.attack_ability_mod,
        damage_ability: thrown.damage_ability.clone(),
        damage_ability_mod: thrown.damage_ability_bonus,
        precise_strike_bonus,
        thrown_economy: economy,
        off_turn_parry_readiness,
    })
}

/// Request to execute off-turn Swashbuckler *Opportune Parry and Riposte* against an
/// incoming melee attack using a multi-modal [`WeaponSpec`] with zero blueprint/state swap.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OpportuneParryRequest {
    pub defender: ActorId,
    pub weapon: WeaponSpec,
    pub reaction_query: OffTurnReactionQuery,
    pub defender_size: CreatureSize,
    pub attacker_size: CreatureSize,
    pub parry_attack_bonus: i32,
    pub incoming_attack_label: String,
    pub incoming_attack_bonus: i32,
    pub defender_ac: i32,
    pub remaining_aoos: u32,
    pub defender_has_immediate_action: bool,
    #[serde(default)]
    pub incoming_pre_roll: PreRollPoolConfig,
    pub incoming_concealment: Option<ConcealmentGateConfig>,
}

/// Deterministic outcome of an off-turn *Opportune Parry and Riposte* reaction.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OpportuneParryResolution {
    pub reaction_eval: OffTurnReactionEvaluation,
    pub size_diff_penalty: i32,
    pub panache_spent: u32,
    pub remaining_panache: u32,
    pub aoo_spent: bool,
    pub parried: bool,
    pub riposte_permitted: bool,
    pub roll_outcome: RollOutcome,
}

/// Resolve off-turn *Opportune Parry and Riposte* directly via `wield_eval::query_off_turn_melee_reaction`,
/// `EncounterLedger` Panache pool (`MechanismVm`), and the canonical 4-hook `RollPipelineState`.
pub fn resolve_opportune_parry_and_riposte(
    ledger: &mut EncounterLedger,
    req: &OpportuneParryRequest,
    incoming_d20_rolls: Vec<u32>,
    parry_d20_roll: Option<u32>,
    concealment_d100_roll: Option<u32>,
) -> EngineResult<OpportuneParryResolution> {
    let reaction_eval = query_off_turn_melee_reaction(&req.weapon, req.reaction_query);
    if !reaction_eval.can_parry_or_react_melee {
        return Err(EngineError::rule_failure(format!(
            "Opportune Parry unavailable with '{}': {:?}",
            req.weapon.name, reaction_eval.denied_reason
        )));
    }
    if req.remaining_aoos == 0 {
        return Err(EngineError::rule_failure(
            "Opportune Parry requires at least one remaining Attack of Opportunity",
        ));
    }

    // Spend 1 Panache through MechanismVm (validates pool existence & remaining charges).
    let pool_key = PoolKey::new(req.defender.clone(), PoolId::new(POOL_SWASHBUCKLER_PANACHE));
    let current_cap = ledger
        .pools
        .get(&pool_key)
        .map_or(0, |state| state.capacity);
    if current_cap == 0 {
        return Err(EngineError::rule_failure(
            "Defender has no registered Panache pool for Opportune Parry",
        ));
    }
    let mut parry_spec = MechanismSpec::new(
        "swashbuckler_opportune_parry",
        "Opportune Parry and Riposte",
        ActionEconomyCost::NonAction,
    );
    parry_spec.atoms.push(MechanismAtom::Pool(PoolSpec {
        pool_id: PoolId::new(POOL_SWASHBUCKLER_PANACHE),
        max_charges: current_cap,
        spend_cost: 1,
        cadence: PoolResetCadence::Daily,
        kind: PoolKind::DiscreteUses,
        clamp_to_remaining: false,
    }));
    let vm_step = MechanismVm::start(
        ledger,
        VmInvokeRequest {
            actor: req.defender.clone(),
            spec: parry_spec,
            open_riders: Vec::new(),
            owned_features: BTreeSet::new(),
            flex_catalog: Vec::new(),
            params: InvocationParams::default(),
        },
    )?;
    let staged_ledger = match vm_step {
        VmStep::Complete(out) => out.ledger,
        VmStep::AwaitRoll { .. } => {
            return Err(EngineError::rule_failure(
                "Panache pool deduction must complete immediately",
            ))
        }
    };

    let size_diff_penalty = req
        .attacker_size
        .step_index()
        .saturating_sub(req.defender_size.step_index())
        .max(0)
        .saturating_mul(2);
    let parry_interrupt = PostRollInterruptConfig::opportune_parry_from_weapon(
        &req.weapon,
        req.parry_attack_bonus,
        size_diff_penalty,
        true,
    );
    let mut pipe = RollPipelineState::new(RollPipelineConfig {
        label: req.incoming_attack_label.clone(),
        delivery: AttackDelivery::Melee,
        base_modifier: req.incoming_attack_bonus,
        target_dc: Some(req.defender_ac),
        crit_profile: None,
        stack_crit_doublers: false,
        pre_roll: req.incoming_pre_roll.clone(),
        concealment: req.incoming_concealment,
        post_roll_interrupts: vec![parry_interrupt],
    });

    let mut step = pipe.step(None)?;
    let mut used_primary = false;
    let mut used_parry = false;
    let mut used_concealment = false;

    let roll_outcome = loop {
        match step {
            RollStep::Resolved(outcome) => break outcome,
            RollStep::AwaitRoll(roll_req) => {
                let dice = match &roll_req.purpose {
                    crate::mechanism_vm::RollPurpose::ConcealmentMissChance { .. } => {
                        if used_concealment {
                            return Err(EngineError::invalid_input(
                                "Unexpected second concealment roll request",
                            ));
                        }
                        used_concealment = true;
                        let die = concealment_d100_roll.ok_or_else(|| {
                            EngineError::invalid_input(
                                "Supply concealment d100 roll for incoming attack",
                            )
                        })?;
                        vec![die]
                    }
                    crate::mechanism_vm::RollPurpose::PreRollD20Pool { .. } => {
                        if used_primary {
                            return Err(EngineError::invalid_input(
                                "Primary attack d20 pool already consumed",
                            ));
                        }
                        used_primary = true;
                        incoming_d20_rolls.clone()
                    }
                    crate::mechanism_vm::RollPurpose::OpportuneParryOpposed { .. } => {
                        if used_parry {
                            return Err(EngineError::invalid_input(
                                "Parry opposed d20 roll already consumed",
                            ));
                        }
                        used_parry = true;
                        let die = parry_d20_roll.ok_or_else(|| {
                            EngineError::invalid_input(
                                "Supply defender's Opportune Parry opposed d20 roll",
                            )
                        })?;
                        vec![die]
                    }
                    other => {
                        return Err(EngineError::rule_failure(format!(
                            "Unexpected roll request in Opportune Parry pipeline: {other:?}"
                        )));
                    }
                };
                step = pipe.step(Some(RollAnswer::new(roll_req.request_id, dice)))?;
            }
        }
    };

    *ledger = staged_ledger;
    let remaining_panache = ledger.pools.get(&pool_key).map_or(0, |p| p.remaining());
    let parried = roll_outcome
        .post_roll_events
        .iter()
        .any(|evt| matches!(evt, PostRollEvent::Parried { .. }));
    let riposte_available = roll_outcome.post_roll_events.iter().any(|evt| {
        matches!(
            evt,
            PostRollEvent::Parried {
                riposte_available: true,
                ..
            }
        )
    });
    let riposte_permitted =
        riposte_available && remaining_panache >= 1 && req.defender_has_immediate_action;

    Ok(OpportuneParryResolution {
        reaction_eval,
        size_diff_penalty,
        panache_spent: 1,
        remaining_panache,
        aoo_spent: true,
        parried,
        riposte_permitted,
        roll_outcome,
    })
}

pub(crate) fn insightful_strike(
    d: &CharacterDraft,
    snapshot: &crate::CharacterSnapshot,
    weapon: &pcgen_core::EquipmentDefinition,
    natural: bool,
    target: &str,
) -> EngineResult<i32> {
    evaluate_class_play_insightful_strike(d, snapshot, weapon, natural, target)
}

pub(crate) fn acrobatic_mastery(d: &CharacterDraft, skill: &str) -> bool {
    d.level_in_class("Swashbuckler") >= 13
        && ["Jump", "Tumble"]
            .iter()
            .any(|name| skill.eq_ignore_ascii_case(name))
}

fn require_flankable(d: &CharacterDraft, target: &str) -> EngineResult<()> {
    let actor = registered_actor(&d.class_play, target, "Register the flanked creature")?;
    if ["elemental", "ooze"]
        .iter()
        .any(|kind| actor.creature_type.eq_ignore_ascii_case(kind))
    {
        return Err(EngineError::rule_failure(
            "Elementals and oozes cannot be flanked; Improved Flanking and Phantom Threat do not remove that type trait",
        ));
    }
    Ok(())
}

pub(crate) fn melee_flank_delta(d: &CharacterDraft, target: &str) -> EngineResult<i32> {
    let Some(flank) = d
        .class_play
        .combat
        .tactics
        .next_melee_flank
        .as_ref()
        .filter(|flank| flank.target == target)
    else {
        return Ok(0);
    };
    require_flankable(d, target)?;
    if let Some(key) = &flank.phantom_threat_effect {
        if !d
            .class_play
            .combat
            .combat_state
            .effects
            .get(key)
            .is_some_and(|effect| {
                effect.target == target
                    && effect.expires > d.class_play.scene.encounter.seconds
                    && matches!(
                        effect.condition,
                        pcgen_core::combat::SpellCondition::PhantomThreat
                    )
                    && crate::animal_companion::shared_delivery_active(
                        &d.class_play,
                        &effect.casting,
                    )
            })
        {
            return Err(EngineError::rule_failure(
                "The bound Phantom Threat expired, was dispelled or is suppressed; clear and record a current qualifying flank",
            ));
        }
    }
    let origin = registered_actor(&d.class_play, "self", "Register self")?;
    let victim = registered_actor(&d.class_play, target, "Register the flanked target")?;
    if flank.seconds != d.class_play.scene.encounter.seconds
        || (origin.x, origin.y) != (flank.origin_x, flank.origin_y)
        || (victim.x, victim.y) != (flank.target_x, flank.target_y)
        || origin.touch_reach_feet == 0
        || origin.space != flank.origin_space
        || victim.space != flank.target_space
        || origin.touch_reach_feet != flank.reach_feet
        || crate::monk_actions::actor_plane(&d.class_play, "self") != flank.plane
        || crate::monk_actions::actor_plane(&d.class_play, target) != flank.plane
    {
        return Err(EngineError::rule_failure(
            "Flanking facts are stale after time, position or reach changes; clear and record the current flank",
        ));
    }
    let bonus = if d.level_in_class("Swashbuckler") >= 8 {
        4
    } else {
        2
    };
    Ok(bonus.max(flank.included_bonus) as i32 - flank.included_bonus as i32)
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct LuckyAttackRoll<'a> {
    pub(crate) queued: Option<&'a pcgen_core::tactics::NativeLuckyAttack>,
    pub(crate) target: &'a str,
    pub(crate) phase: pcgen_core::tactics::LuckyAttackPhase,
    pub(crate) original: u32,
    pub(crate) bonus: i32,
    pub(crate) ac: i32,
}

pub(crate) fn lucky_attack_roll(
    d: &CharacterDraft,
    state: &mut pcgen_core::class_play::ClassPlay,
    roll: LuckyAttackRoll<'_>,
    facts: &mut Vec<String>,
) -> EngineResult<u32> {
    let LuckyAttackRoll {
        queued,
        target,
        phase,
        original,
        bonus,
        ac,
    } = roll;
    let Some(lucky) = queued.filter(|lucky| {
        lucky.target == target
            && lucky.phase == phase
            && lucky.seconds == state.scene.encounter.seconds
    }) else {
        return Ok(original);
    };
    if original == 20 || (original != 1 && original as i64 + i64::from(bonus) >= i64::from(ac)) {
        facts.push(format!(
            "Lucky {phase:?}: original roll succeeded; no reroll or daily expenditure"
        ));
        return Ok(original);
    }
    validate_d20(lucky.reroll, "Lucky requires a replacement d20")?;
    spend_lucky(d, state)?;
    facts.push(format!(
        "Lucky {phase:?}: failed d20 {original} replaced by {}; the new result is mandatory even if worse. One shared daily Lucky use spent.",
        lucky.reroll
    ));
    Ok(lucky.reroll)
}

fn spend_lucky(
    d: &CharacterDraft,
    state: &mut pcgen_core::class_play::ClassPlay,
) -> EngineResult<()> {
    if d.level_in_class("Swashbuckler") < 11
        || state
            .scene
            .resources
            .daily
            .get("swashbuckler_lucky")
            .copied()
            .unwrap_or(0)
            >= 1
    {
        return Err(EngineError::rule_failure(
            "Lucky requires Swashbuckler 11 and its single unspent daily use across all check kinds",
        ));
    }
    state
        .scene
        .resources
        .daily
        .insert("swashbuckler_lucky".into(), 1);
    Ok(())
}

pub(crate) fn lucky_save_roll(
    d: &CharacterDraft,
    state: &mut pcgen_core::class_play::ClassPlay,
    casting: &str,
    save: pcgen_core::magic::SaveKind,
    original: u32,
    already_saved: bool,
    facts: &mut Vec<String>,
) -> EngineResult<u32> {
    let matches = state
        .combat
        .tactics
        .next_lucky_save
        .as_ref()
        .is_some_and(|queued| {
            queued.source == casting
                && queued.save == save
                && queued.seconds == state.scene.encounter.seconds
        });
    if !matches {
        return Ok(original);
    }
    let queued = state
        .combat
        .tactics
        .next_lucky_save
        .take()
        .or_rule("Lucky save queue unavailable")?;
    if already_saved {
        facts.push(
            "Lucky save: the original save already succeeded, including any Countersong substitution; no daily use spent"
                .into(),
        );
        return Ok(original);
    }
    validate_d20(queued.reroll, "Lucky requires a replacement save d20")?;
    spend_lucky(d, state)?;
    facts.push(format!(
        "Lucky {save:?}: failed save d20 {original} replaced by {}; the new die is mandatory even if worse. One shared daily Lucky use spent.",
        queued.reroll
    ));
    Ok(queued.reroll)
}

pub(crate) fn slippery_lucky_source(
    key: &str,
    retry: &pcgen_core::rogue::SlipperyMindRetry,
) -> String {
    format!("slippery:{key}:{}:{}", retry.casting, retry.due_seconds)
}

pub(crate) fn critical_abilities(
    d: &CharacterDraft,
    state: &mut pcgen_core::class_play::ClassPlay,
    target: &str,
    critical: bool,
    facts: &mut Vec<String>,
) -> EngineResult<()> {
    let level = d.level_in_class("Swashbuckler");
    if !critical
        || level < 14
        || crate::combat::immune(
            state,
            target,
            pcgen_core::class_play::BodyImmunity::CriticalHits,
        )
        || state
            .scene
            .actors
            .get(target)
            .is_none_or(|actor| actor.body == pcgen_core::class_play::TargetBody::Object)
    {
        return Ok(());
    }
    crate::ability_damage::apply(d, state, target, "STR", 2, facts).engine()?;
    facts.push(
        "Swashbuckler Weakening Critical: two Strength damage from the confirmed critical; no save and no multiplication by critical multiplier"
            .into(),
    );
    if level >= 19 {
        crate::ability_damage::apply(d, state, target, "CON", 2, facts).engine()?;
        facts.push(
            "Swashbuckler Wounding Critical: two Constitution damage in addition to Weakening Critical; no save and no multiplication by critical multiplier"
                .into(),
        );
    }
    Ok(())
}

/// One actual weaponlike-spell attack impact; later attached damage is not a hit.
pub(crate) fn spell_critical_abilities(
    d: &CharacterDraft,
    state: &mut pcgen_core::class_play::ClassPlay,
    casting: &str,
    target: &str,
    critical: bool,
    facts: &mut Vec<String>,
) -> EngineResult<()> {
    if !critical || d.level_in_class("Swashbuckler") < 14 {
        return Ok(());
    }
    let event = state
        .scene
        .cast_effects
        .get(casting)
        .or_missing("Critical spell event unavailable")?;
    let key = if event.requires_touch {
        format!("touch-{}:{target}", event.contact_sequence)
    } else {
        format!("0:{target}")
    };
    let outcome = event
        .resolved
        .get(&key)
        .or_missing("Critical spell impact outcome unavailable")?;
    // Whole-spell interception/negation is distinct from an energy defense
    // reducing HP damage after the critical attack has actually connected.
    if outcome.resisted
        || matches!(
            outcome.effect.as_str(),
            "resisted" | "negated" | "absorbed" | "missed" | "incorporeal"
        )
        || (outcome.effect == "immune"
            && !(event.energy.is_some() && event.hit_point_damage == Some(true)))
    {
        facts.push(
            "Swashbuckler critical riders not applied: the weaponlike spell was intercepted, resisted, negated or wholly ineligible."
                .into(),
        );
        return Ok(());
    }
    critical_abilities(d, state, target, true, facts)
}

pub(crate) fn slippery_mind(d: &CharacterDraft, abilities: &[String]) -> bool {
    d.level_in_class("Swashbuckler") >= 17
        || d.level_in_class("Lurk") >= 15
        || abilities
            .iter()
            .any(|id| id == "rogue_special_ability_~_slippery_mind")
}

impl crate::Engine {
    pub fn queue_swashbuckler_lucky_slippery(
        &self,
        d: &CharacterDraft,
        key: &str,
        reroll: u32,
    ) -> EngineResult<crate::class_play::PlayResult> {
        let retry = d
            .class_play
            .martial_stealth
            .slippery_mind
            .get(key)
            .or_missing("Unknown Slippery Mind retry")?;
        if d.level_in_class("Swashbuckler") < 11
            || d.class_play
                .scene
                .resources
                .daily
                .get("swashbuckler_lucky")
                .copied()
                .unwrap_or(0)
                >= 1
            || validate_d20(reroll, "invalid d20").is_err()
            || retry.resolved
            || d.class_play.scene.encounter.seconds != retry.due_seconds
            || d.class_play.combat.tactics.next_lucky_save.is_some()
            || d.class_play
                .scene
                .actors
                .get("self")
                .is_none_or(|actor| actor.dead)
            || !d
                .class_play
                .combat
                .combat_state
                .effects
                .values()
                .any(|effect| {
                    effect.casting == retry.casting
                        && effect.target == "self"
                        && effect.expires > d.class_play.scene.encounter.seconds
                })
        {
            return Err(EngineError::rule_failure(
                "Queue Lucky for a due, unresolved Slippery Mind save with a surviving self, an ongoing source and one unspent daily use",
            ));
        }
        let mut state = d.class_play.clone();
        state.combat.tactics.next_lucky_save = Some(pcgen_core::tactics::NativeLuckySave {
            source: slippery_lucky_source(key, retry),
            save: retry.save,
            seconds: state.scene.encounter.seconds,
            reroll,
        });
        finish_play(
            state,
            true,
            vec![format!(
                "Conditional Lucky replacement {reroll} queued for Slippery Mind retry {key}. It can replace a failed retry roll, not create a second Slippery Mind chance."
            )],
        )
    }

    pub fn queue_swashbuckler_lucky_poison(
        &self,
        d: &CharacterDraft,
        index: usize,
        secondary: bool,
        reroll: u32,
    ) -> EngineResult<crate::class_play::PlayResult> {
        let exposure = d
            .class_play
            .combat
            .tactics
            .poison_exposures
            .get(index)
            .or_missing("Unknown poison exposure")?;
        let progress = d
            .class_play
            .combat
            .tactics
            .poison_progress
            .get(&index)
            .cloned()
            .unwrap_or_default();
        if exposure.target != "self"
            || d.level_in_class("Swashbuckler") < 11
            || d.class_play
                .scene
                .resources
                .daily
                .get("swashbuckler_lucky")
                .copied()
                .unwrap_or(0)
                >= 1
            || validate_d20(reroll, "invalid d20").is_err()
            || d.class_play.combat.tactics.next_lucky_save.is_some()
            || (!secondary && progress.initial_resolved)
            || (secondary && (!progress.initial_resolved || progress.secondary_resolved))
        {
            return Err(EngineError::rule_failure(
                "Queue Lucky for an unresolved poison stage on self, with Swashbuckler 11 and an unspent shared daily use",
            ));
        }
        if secondary
            && d.class_play.scene.encounter.seconds
                < checked_expiry(exposure.seconds, 60, "Poison stage time overflow")?
        {
            return Err(EngineError::rule_failure(
                "The secondary poison stage is not due yet",
            ));
        }
        let source = crate::poison_damage::lucky_source(index, exposure, secondary);
        let mut state = d.class_play.clone();
        state.combat.tactics.next_lucky_save = Some(pcgen_core::tactics::NativeLuckySave {
            source,
            save: pcgen_core::magic::SaveKind::Fortitude,
            seconds: state.scene.encounter.seconds,
            reroll,
        });
        finish_play(
            state,
            true,
            vec![format!(
                "Conditional Lucky poison {} Fortitude replacement {reroll} queued for exposure {index} on self. Native poison immunity and the actual failed stage save still determine whether a use is spent.",
                if secondary { "secondary" } else { "initial" }
            )],
        )
    }

    pub fn queue_swashbuckler_lucky_save(
        &self,
        d: &CharacterDraft,
        casting: &str,
        save: pcgen_core::magic::SaveKind,
        reroll: u32,
    ) -> EngineResult<crate::class_play::PlayResult> {
        let cast = d
            .class_play
            .scene
            .cast_effects
            .get(casting)
            .or_missing("Register the incoming casting before selecting its Lucky save")?;
        if d.level_in_class("Swashbuckler") < 11
            || d.class_play
                .scene
                .resources
                .daily
                .get("swashbuckler_lucky")
                .copied()
                .unwrap_or(0)
                >= 1
            || validate_d20(reroll, "invalid d20").is_err()
            || save == pcgen_core::magic::SaveKind::None
            || !cast.defense.as_ref().is_some_and(|rule| rule.save == save)
            || cast.ended
            || cast.resolved.contains_key(&format!("{}:self", cast.round))
            || d.class_play.combat.tactics.next_lucky_save.is_some()
        {
            return Err(EngineError::rule_failure(
                "Queue one Lucky reroll for an unresolved native spell save with Swashbuckler 11 and one unspent shared daily use",
            ));
        }
        let mut state = d.class_play.clone();
        state.combat.tactics.next_lucky_save = Some(pcgen_core::tactics::NativeLuckySave {
            source: casting.into(),
            save,
            seconds: state.scene.encounter.seconds,
            reroll,
        });
        finish_play(
            state,
            true,
            vec![format!(
                "Conditional Lucky {save:?} replacement d20 {reroll} queued for self against {casting}. Only a failed actual matching spell save spends Lucky; SR, immunity, waived saves and other checks do not trigger it."
            )],
        )
    }

    pub fn clear_swashbuckler_lucky_save(
        &self,
        d: &CharacterDraft,
    ) -> EngineResult<crate::class_play::PlayResult> {
        let mut state = d.class_play.clone();
        state.combat.tactics.next_lucky_save = None;
        finish_play(
            state,
            true,
            vec!["Unused conditional Lucky save queue cleared".into()],
        )
    }

    pub fn resolve_swashbuckler_lucky_check(
        &self,
        d: &CharacterDraft,
        r: &pcgen_core::tactics::LuckyCheckRequest,
    ) -> EngineResult<crate::class_play::PlayResult> {
        if validate_source_text(&r.event, 200, "invalid event").is_err()
            || d.class_play
                .combat
                .tactics
                .swashbuckler_lucky_checks
                .contains_key(&r.event)
            || validate_d20(r.original, "invalid original d20").is_err()
            || validate_d20(r.reroll, "invalid reroll d20").is_err()
            || !(-10000..=10000).contains(&r.dc)
        {
            return Err(EngineError::invalid_input(
                "Supply a new actual check identity, two d20 results and a bounded DC",
            ));
        }
        let (original_total, reroll_total) = match r.kind {
            pcgen_core::tactics::LuckyCheckKind::Skill => (
                self.skill_check_total(d, &r.subject, Some(r.original), true)
                    .engine()?,
                self.skill_check_total(d, &r.subject, Some(r.reroll), true)
                    .engine()?,
            ),
            pcgen_core::tactics::LuckyCheckKind::Ability => {
                let key = r.subject.trim().to_ascii_uppercase();
                if !["STR", "DEX", "CON", "INT", "WIS", "CHA"].contains(&key.as_str()) {
                    return Err(EngineError::invalid_input(
                        "Choose one of the six ability abbreviations",
                    ));
                }
                if key == "CON"
                    && d.class_play.scene.actors.get("self").is_some_and(|actor| {
                        matches!(
                            actor.body,
                            pcgen_core::class_play::TargetBody::Undead
                                | pcgen_core::class_play::TargetBody::Construct
                        )
                    })
                {
                    return Err(EngineError::rule_failure(
                        "An absent Constitution score cannot be turned into a rolled check through Lucky",
                    ));
                }
                let snapshot = evaluate_available_checked(self, d)?;
                let score = *snapshot
                    .stats
                    .get(&key)
                    .or_missing("Ability score unavailable")?;
                if score <= 0 {
                    return Err(EngineError::rule_failure(
                        "An absent or zero ability cannot use this ordinary rolled-check operation",
                    ));
                }
                let bonus = i64::from((score - 10).div_euclid(2))
                    - i64::from(crate::necromancy::negative_levels(&d.class_play, "self"))
                    - i64::from(crate::combat::ability_check_condition_penalty(
                        &d.class_play,
                        "self",
                    ));
                (i64::from(r.original) + bonus, i64::from(r.reroll) + bonus)
            }
        };
        if original_total >= i64::from(r.dc) {
            return Err(EngineError::rule_failure(
                "Lucky can replace only a failed original check",
            ));
        }
        let mut state = d.class_play.clone();
        spend_lucky(d, &mut state)?;
        let success = reroll_total >= i64::from(r.dc);
        state.combat.tactics.swashbuckler_lucky_checks.insert(
            r.event.clone(),
            pcgen_core::tactics::LuckyCheckResult {
                request: r.clone(),
                original_total,
                reroll_total,
                success,
                seconds: state.scene.encounter.seconds,
            },
        );
        finish_play(
            state,
            success,
            vec![format!(
                "Lucky {:?} {}: original d20 {} total {original_total} failed DC {}; mandatory replacement d20 {} total {reroll_total}, success {success}. One shared daily Lucky use spent. Natural 1/20 do not automatically decide ordinary skill or ability checks. Apply the check's task consequences separately; an already committed task is not replayed.",
                r.kind, r.subject, r.original, r.dc, r.reroll
            )],
        )
    }

    pub fn queue_swashbuckler_lucky_attack(
        &self,
        d: &CharacterDraft,
        target: &str,
        phase: pcgen_core::tactics::LuckyAttackPhase,
        reroll: u32,
    ) -> EngineResult<crate::class_play::PlayResult> {
        if d.level_in_class("Swashbuckler") < 11
            || d.class_play
                .scene
                .resources
                .daily
                .get("swashbuckler_lucky")
                .copied()
                .unwrap_or(0)
                >= 1
            || validate_d20(reroll, "invalid d20").is_err()
            || !d.class_play.scene.actors.contains_key(target)
            || d.class_play.combat.tactics.next_lucky_attack.is_some()
        {
            return Err(EngineError::rule_failure(
                "Queue one conditional Lucky reroll for a registered target with Swashbuckler 11 and an unspent daily use",
            ));
        }
        let mut state = d.class_play.clone();
        state.combat.tactics.next_lucky_attack = Some(pcgen_core::tactics::NativeLuckyAttack {
            target: target.into(),
            seconds: state.scene.encounter.seconds,
            phase,
            reroll,
        });
        finish_play(
            state,
            true,
            vec![format!(
                "Lucky replacement d20 {reroll} queued for the next supported native weapon, touch or ray attack's {phase:?} roll against {target}, in this encounter second. It is used and charged only if the original roll fails; concealment is not an attack-roll failure."
            )],
        )
    }

    pub fn clear_swashbuckler_lucky_attack(
        &self,
        d: &CharacterDraft,
    ) -> EngineResult<crate::class_play::PlayResult> {
        let mut state = d.class_play.clone();
        state.combat.tactics.next_lucky_attack = None;
        finish_play(
            state,
            true,
            vec!["Pending conditional Lucky attack reroll cleared without spending a use".into()],
        )
    }

    pub fn queue_native_melee_flank(
        &self,
        d: &CharacterDraft,
        target: &str,
        qualifying_flank: bool,
        included_bonus: u32,
    ) -> EngineResult<crate::class_play::PlayResult> {
        require_flankable(d, target)?;
        if !qualifying_flank
            || ![0, 2, 4].contains(&included_bonus)
            || target == "self"
            || d.class_play.combat.tactics.next_melee_flank.is_some()
        {
            return Err(EngineError::rule_failure(
                "Confirm a qualifying flank after threatening/opposite-side/anti-flanking rules, supply included flanking bonus 0, 2 or 4, and resolve/clear any earlier queue",
            ));
        }
        let origin = registered_actor(&d.class_play, "self", "Register self")?;
        let victim = registered_actor(&d.class_play, target, "Register the flanked creature")?;
        if origin.dead
            || origin.unconscious
            || origin.touch_reach_feet == 0
            || victim.dead
            || victim.body == pcgen_core::class_play::TargetBody::Object
        {
            return Err(EngineError::rule_failure(
                "Require a capable flanker with positive reach and another creature",
            ));
        }
        crate::monk_actions::require_same_plane(&d.class_play, "self", target)?;
        let mut state = d.class_play.clone();
        state.combat.tactics.next_melee_flank = Some(pcgen_core::tactics::NativeMeleeFlank {
            phantom_threat_effect: None,
            target: target.into(),
            seconds: state.scene.encounter.seconds,
            origin_x: origin.x,
            origin_y: origin.y,
            target_x: victim.x,
            target_y: victim.y,
            included_bonus,
            origin_space: origin.space,
            target_space: victim.space,
            reach_feet: origin.touch_reach_feet,
            plane: crate::monk_actions::actor_plane(&d.class_play, "self"),
        });
        finish_play(
            state,
            true,
            vec![format!(
                "Current qualifying flank against {target} queued for one native melee attack, including a miss; included flanking bonus {included_bonus}. Ordinary flank gives +2; Swashbuckler 8 Improved Flanking replaces it with +4 for self only. Partner geometry and anti-flanking defenses must already be resolved."
            )],
        )
    }

    pub fn queue_phantom_threat_flank(
        &self,
        d: &CharacterDraft,
        target: &str,
        anti_flanking_resolved: bool,
        included_bonus: u32,
    ) -> EngineResult<crate::class_play::PlayResult> {
        if !anti_flanking_resolved {
            return Err(EngineError::rule_failure(
                "Resolve Improved Uncanny Dodge and other anti-flanking defenses before using Phantom Threat",
            ));
        }
        let key = d
            .class_play
            .combat
            .combat_state
            .effects
            .iter()
            .find(|(_, effect)| {
                effect.target == target
                    && effect.expires > d.class_play.scene.encounter.seconds
                    && matches!(
                        effect.condition,
                        pcgen_core::combat::SpellCondition::PhantomThreat
                    )
                    && crate::animal_companion::shared_delivery_active(
                        &d.class_play,
                        &effect.casting,
                    )
            })
            .map(|(key, _)| key.clone())
            .or_rule("No active unsuppressed Phantom Threat affects this creature")?;
        let mut result = self.queue_native_melee_flank(d, target, true, included_bonus)?;
        result
            .state
            .combat
            .tactics
            .next_melee_flank
            .as_mut()
            .or_rule("Flank queue unavailable")?
            .phantom_threat_effect = Some(key);
        result.facts = vec![format!(
            "Phantom Threat flank against {target} queued for one native melee attack. No partner or opposite-side geometry is required; anti-flanking restrictions were resolved. No additional creature or attack is created. Included flanking bonus {included_bonus}."
        )];
        Ok(result)
    }

    pub fn clear_native_melee_flank(
        &self,
        d: &CharacterDraft,
    ) -> EngineResult<crate::class_play::PlayResult> {
        let mut state = d.class_play.clone();
        state.combat.tactics.next_melee_flank = None;
        finish_play(
            state,
            true,
            vec!["Pending native melee flank cleared".into()],
        )
    }

    pub fn designate_swashbuckler_dodge(
        &self,
        d: &CharacterDraft,
        target: &str,
        during_action: bool,
    ) -> EngineResult<crate::class_play::PlayResult> {
        crate::monk_actions::require_action_available(d).engine()?;
        let actor = registered_actor(&d.class_play, "self", "Register self")?;
        if d.level_in_class("Swashbuckler") < 5
            || !during_action
            || actor.dead
            || actor.unconscious
            || ["paralyzed", "panicked", "dazed", "fascinated"]
                .iter()
                .any(|name| crate::combat::condition(&d.class_play, "self", name))
        {
            return Err(EngineError::rule_failure(
                "Designate the Swashbuckler Dodge opponent during a capable actor's actual action at class level 5 or higher",
            ));
        }
        if target == "self"
            || !d.class_play.scene.actors.get(target).is_some_and(|actor| {
                !actor.dead && actor.body != pcgen_core::class_play::TargetBody::Object
            })
        {
            return Err(EngineError::invalid_input(
                "Choose another registered creature as the Dodge opponent",
            ));
        }
        let mut state = d.class_play.clone();
        state.combat.tactics.swashbuckler_dodge_target = Some(target.into());
        finish_play(
            state,
            true,
            vec![format!(
                "Swashbuckler Dodge opponent set to {target} during an existing action; no additional action or daily use. Only this class designation changes; a separate Dodge feat target remains independent. Armor/load and attack-specific Dexterity eligibility are checked when defending."
            )],
        )
    }

    pub fn swashbuckler_dodge_bonus(
        &self,
        d: &CharacterDraft,
        attacker: &str,
        melee: bool,
        denied_dexterity: bool,
    ) -> EngineResult<i32> {
        let level = d.level_in_class("Swashbuckler");
        if level < 5
            || !melee
            || denied_dexterity
            || d.class_play
                .combat
                .tactics
                .swashbuckler_dodge_target
                .as_deref()
                != Some(attacker)
        {
            return Ok(0);
        }
        if !d.class_play.scene.actors.contains_key(attacker) {
            return Err(EngineError::missing_evidence(
                "Register the selected attacking opponent",
            ));
        }
        let actor = registered_actor(&d.class_play, "self", "Register self")?;
        if actor.dead
            || actor.unconscious
            || crate::confusion_movement::running_denies_dex(&d.class_play, "self")
            || [
                "helpless",
                "paralyzed",
                "stunned",
                "bound",
                "immobilized",
                "blind",
                "blinded",
            ]
            .iter()
            .any(|name| crate::combat::condition(&d.class_play, "self", name))
            || d.class_play
                .scene
                .protections
                .get("self")
                .is_some_and(|protection| protection.helpless)
        {
            return Ok(0);
        }
        let snapshot = evaluate_available_checked(self, d)?;
        if !lightly_equipped(d, &snapshot.equipment) {
            return Ok(0);
        }
        let uncanny = d.level_in_class("Barbarian") >= 2
            || d.level_in_class("Rogue") >= 4
            || d.level_in_class("Scout") >= 2
            || snapshot.active_abilities.iter().any(|name| {
                let key = name.to_ascii_lowercase();
                key.contains("uncanny_dodge") || key.contains("retain_dex")
            });
        if crate::combat::condition(&d.class_play, "self", "flat-footed") && !uncanny {
            return Ok(0);
        }
        let effective = level.saturating_sub(
            crate::necromancy::negative_levels(&d.class_play, "self").max(0) as u32,
        );
        Ok((effective.min(20) / 5) as i32)
    }

    /// Resolve one actual physical melee weapon attack, before damage/reactions.
    pub fn resolve_swashbuckler_melee_defense(
        &self,
        d: &CharacterDraft,
        r: &pcgen_core::tactics::SwashbucklerDefenseRequest,
    ) -> EngineResult<crate::class_play::PlayResult> {
        if d.level_in_class("Swashbuckler") < 5
            || !r.actual_attack_and_defenses
            || validate_d20(r.die, "invalid d20").is_err()
            || validate_source_text(&r.event, 200, "invalid event").is_err()
            || validate_source_text(&r.source, 4000, "invalid source").is_err()
            || !(-500..=500).contains(&r.attack_bonus)
            || !(-500..=500).contains(&r.supplied_ac)
            || !(0..=4).contains(&r.included_class_bonus)
            || r.attacker == "self"
            || d.class_play
                .combat
                .tactics
                .swashbuckler_defenses
                .contains_key(&r.event)
            || d.class_play
                .combat
                .tactics
                .incoming_weapon_hits
                .contains_key(&r.event)
            || d.class_play
                .combat
                .tactics
                .deflected_attacks
                .contains(&r.event)
        {
            return Err(EngineError::invalid_input(
                "Supply a unique actual melee-weapon attack, bounded complete attack/AC totals, the included class dodge contribution and current source evidence",
            ));
        }
        let attacker = registered_actor(
            &d.class_play,
            &r.attacker,
            "Register the attacking creature",
        )?;
        let defender = registered_actor(&d.class_play, "self", "Register self")?;
        if attacker.dead || attacker.unconscious || defender.dead {
            return Err(EngineError::rule_failure(
                "The actual attacker must be alive/conscious and the defender alive",
            ));
        }
        crate::monk_actions::require_same_plane(&d.class_play, &r.attacker, "self")?;
        if !r.traits.iter().any(|kind| {
            matches!(
                kind,
                pcgen_core::combat::WeaponTrait::Bludgeoning
                    | pcgen_core::combat::WeaponTrait::Piercing
                    | pcgen_core::combat::WeaponTrait::Slashing
            )
        }) {
            return Err(EngineError::invalid_input(
                "Record the physical melee weapon's damage types",
            ));
        }
        let bonus = self.swashbuckler_dodge_bonus(d, &r.attacker, true, r.denied_dexterity)?;
        let ac = r
            .supplied_ac
            .checked_sub(r.included_class_bonus)
            .and_then(|ac| ac.checked_add(bonus))
            .or_overflow("Defense AC overflow")?;
        let total = r
            .attack_bonus
            .checked_add(r.die as i32)
            .or_overflow("Attack total overflow")?;
        let hit = r.die == 20 || (r.die != 1 && total >= ac);
        let mut state = d.class_play.clone();
        let mut facts = Vec::new();
        if hit {
            let recorded = self
                .record_incoming_weapon_hit(
                    d,
                    crate::mounted_combat::IncomingWeaponHitRequest {
                        id: &r.event,
                        attacker: &r.attacker,
                        target: "self",
                        attack_total: total,
                        source: pcgen_core::tactics::PhysicalWeaponSource::Melee,
                        traits: r.traits.clone(),
                    },
                )
                .engine()?;
            state = recorded.state;
            facts.extend(recorded.facts);
            // The enclosing resolution commits exactly one revision.
            state.revision = d.class_play.revision;
        } else {
            crate::combat::note_confusion_attack(d, &mut state, &r.attacker, "self");
        }
        state.combat.tactics.swashbuckler_defenses.insert(
            r.event.clone(),
            pcgen_core::tactics::SwashbucklerMeleeDefense {
                attacker: r.attacker.clone(),
                seconds: d.class_play.scene.encounter.seconds,
                die: r.die,
                attack_bonus: r.attack_bonus,
                supplied_ac: r.supplied_ac,
                included_class_bonus: r.included_class_bonus,
                actual_class_bonus: bonus,
                resolved_ac: ac,
                hit,
                source: r.source.trim().into(),
            },
        );
        facts.push(format!(
            "Melee defense {}: d20 {} + {} against AC {} (supplied {}, included class dodge {}, current class dodge {}), hit {}. Natural 1 misses and natural 20 hits. A hit enters native incoming-weapon reactions and damage; a miss creates no hit. Critical confirmation, attacker action cost, reach, concealment and other complete attack/defense facts were resolved separately. Source: {}",
            r.event, r.die, r.attack_bonus, ac, r.supplied_ac, r.included_class_bonus, bonus, hit, r.source
        ));
        finish_play(state, hit, facts)
    }

    pub fn resolve_swashbuckler_dodge_defense(
        &self,
        d: &CharacterDraft,
        attacker: &str,
        melee: bool,
        denied_dexterity: bool,
    ) -> EngineResult<crate::class_play::PlayResult> {
        let bonus = self.swashbuckler_dodge_bonus(d, attacker, melee, denied_dexterity)?;
        finish_play(
            d.class_play.clone(),
            true,
            vec![format!(
                "Swashbuckler Dodge against {attacker}: +{bonus} dodge AC for this attack; melee {melee}, attack-specific Dexterity denial {denied_dexterity}. Applies to qualifying melee touch attacks as well. Add once to the corresponding AC; this is not a global AC increase or an attack-roll resolution. Other dodge sources stack independently."
            )],
        )
    }

    /// Evaluate a PF1 Flying Blade Swashbuckler thrown attack and off-turn *Opportune Parry*
    /// readiness directly from a multi-modal [`WeaponSpec`] with zero blueprint mutation.
    pub fn evaluate_flying_blade_throw(
        &self,
        req: &FlyingBladeThrowRequest,
    ) -> EngineResult<FlyingBladeThrowEvaluation> {
        evaluate_flying_blade_throw(req)
    }

    /// Execute PF1 Swashbuckler off-turn *Opportune Parry and Riposte* via `wield_eval`,
    /// `EncounterLedger` Panache pool, and the 4-hook `RollPipelineState`.
    pub fn resolve_opportune_parry_and_riposte(
        &self,
        ledger: &mut EncounterLedger,
        req: &OpportuneParryRequest,
        incoming_d20_rolls: Vec<u32>,
        parry_d20_roll: Option<u32>,
        concealment_d100_roll: Option<u32>,
    ) -> EngineResult<OpportuneParryResolution> {
        resolve_opportune_parry_and_riposte(
            ledger,
            req,
            incoming_d20_rolls,
            parry_d20_roll,
            concealment_d100_roll,
        )
    }
}

#[cfg(test)]
mod flying_blade_parry_tests {
    use super::*;
    use pcgen_core::abstract_values::{CritProfile, D20Mult, DiceTerm};
    use pcgen_core::weapon_modes::{DrawAction, PostThrowState, WeaponUsageMode};
    use pcgen_engine_core::wield_eval::{
        try_switch_grip, OffTurnReactionDenied, WieldTopologyState, WieldTransitionError,
    };
    use std::collections::BTreeMap;

    fn multi_modal_dagger(post_throw_state: PostThrowState) -> WeaponSpec {
        WeaponSpec {
            id: "dagger".to_string(),
            name: "Dagger".to_string(),
            base_damage: DiceTerm::dice_only(1, 4),
            base_size: CreatureSize::Medium,
            crit_profile: CritProfile::new(2, 0, 0),
            crit_multiplier: D20Mult::DOUBLE,
            is_light: true,
            is_finesseable: true,
            damage_types: vec!["piercing".to_string(), "slashing".to_string()],
            modes: vec![
                WeaponUsageMode::MeleeOneHanded,
                WeaponUsageMode::MeleeTwoHanded {
                    two_hand_power_eligible: false,
                },
                WeaponUsageMode::Thrown {
                    range_increment: 10,
                    draw_action: DrawAction::MoveUnlessQuickDraw,
                    post_throw_state,
                },
            ],
        }
    }

    #[test]
    fn flying_blade_blinkback_dagger_throws_without_finesse_leak_and_parries_off_turn_zero_swap() {
        let swash = ActorId::new("flying_blade_swashbuckler");
        let dagger = multi_modal_dagger(PostThrowState::ImmediateReturn);
        let original_dagger = dagger.clone();

        // Multiclassed Flying Blade Swashbuckler 5 / Unchained Rogue 3 with Finesse Training (Dagger):
        // STR +1, DEX +5. Thrown Dagger must NOT leak Rogue Finesse Training DEX-to-damage!
        let eval_ctx = WeaponEvalContext {
            ability_mods: BTreeMap::from([("STR".to_string(), 1), ("DEX".to_string(), 5)]),
            has_weapon_finesse: true,
            has_quick_draw: true,
            stat_replacements: vec![crate::rogue::finesse_training_rule("dagger")],
            ..WeaponEvalContext::default()
        };

        let throw_eval = match evaluate_flying_blade_throw(&FlyingBladeThrowRequest {
            swashbuckler: swash.clone(),
            weapon: dagger.clone(),
            eval_ctx,
            swashbuckler_level: 5,
            distance_feet: 20,
            current_panache: 3,
            has_backup_weapon_in_hand: false,
        }) {
            Ok(v) => v,
            Err(err) => panic!("flying blade throw eval failed: {err}"),
        };

        // Thrown delivery: DEX +5 attack, STR +1 damage (ZERO DEX-to-damage leak!), +5 Precise Strike!
        assert_eq!(throw_eval.attack_ability, "DEX");
        assert_eq!(throw_eval.attack_ability_mod, 5);
        assert_eq!(throw_eval.damage_ability, "STR");
        assert_eq!(throw_eval.damage_ability_mod, 1);
        assert_eq!(throw_eval.precise_strike_bonus, 5);
        // Blinkback Belt ImmediateReturn: ready for iteratives AND immediately in hand off-turn!
        assert!(throw_eval.thrown_economy.same_weapon_ready_for_iteratives);
        assert!(throw_eval.thrown_economy.weapon_in_hand_after_throw);
        assert!(throw_eval.off_turn_parry_readiness.can_parry_or_react_melee);
        assert!(!throw_eval.off_turn_parry_readiness.required_state_swap);

        // Immediately off-turn, a Large Ogre attacks in melee (+12 vs AC 20, rolls 14 -> total 26 hits).
        // Swashbuckler executes Opportune Parry & Riposte via MeleeOneHanded query (ZERO blueprint swap!).
        let mut ledger = EncounterLedger::new();
        ledger.register_pool(
            swash.clone(),
            PoolId::new(POOL_SWASHBUCKLER_PANACHE),
            3,
            PoolResetCadence::Daily,
        );
        let parry_req = OpportuneParryRequest {
            defender: swash,
            weapon: dagger.clone(),
            reaction_query: OffTurnReactionQuery {
                last_attack_delivery: Some(AttackDelivery::Thrown),
                last_thrown_post_state: Some(PostThrowState::ImmediateReturn),
                has_backup_weapon_in_hand: false,
                active_topology: WieldTopology::OneHanded,
            },
            defender_size: CreatureSize::Medium,
            attacker_size: CreatureSize::Large, // 1 size larger -> -2 parry penalty!
            parry_attack_bonus: 13,
            incoming_attack_label: "Ogre Greatclub".to_string(),
            incoming_attack_bonus: 12,
            defender_ac: 20,
            remaining_aoos: 2,
            defender_has_immediate_action: true,
            incoming_pre_roll: PreRollPoolConfig::default(),
            incoming_concealment: None,
        };
        // Parry die 16 + (13 - 2) = 27 >= incoming 14 + 12 = 26 -> PARRIED & RIPOSTE PERMITTED!
        let parry_res = match resolve_opportune_parry_and_riposte(
            &mut ledger,
            &parry_req,
            vec![14],
            Some(16),
            None,
        ) {
            Ok(v) => v,
            Err(err) => panic!("opportune parry failed: {err}"),
        };
        assert!(parry_res.parried);
        assert!(parry_res.riposte_permitted);
        assert!(!parry_res.roll_outcome.hit);
        assert_eq!(parry_res.size_diff_penalty, 2);
        assert_eq!(parry_res.panache_spent, 1);
        assert_eq!(parry_res.remaining_panache, 2);
        assert!(!parry_res.reaction_eval.required_state_swap);
        assert_eq!(
            parry_res.reaction_eval.reaction_mode,
            Some(WeaponUsageMode::MeleeOneHanded)
        );
        // Zero weapon blueprint mutation!
        assert_eq!(dagger, original_dagger);

        // Grip switch off-turn is strictly blocked (free action on own turn only).
        assert_eq!(
            try_switch_grip(
                WieldTopologyState::new(WieldTopology::OneHanded),
                &dagger,
                WieldTopology::TwoHanded,
                false,
            ),
            Err(WieldTransitionError::GripSwitchNotOwnTurn)
        );
    }

    #[test]
    fn returning_dagger_is_once_per_round_and_blocks_parry_without_backup_weapon() {
        let swash = ActorId::new("flying_blade_returning");
        let returning_dagger = multi_modal_dagger(PostThrowState::ReturnNextTurnStart);
        let eval_ctx = WeaponEvalContext {
            ability_mods: BTreeMap::from([("STR".to_string(), 2), ("DEX".to_string(), 4)]),
            has_weapon_finesse: true,
            ..WeaponEvalContext::default()
        };

        let throw_eval = match evaluate_flying_blade_throw(&FlyingBladeThrowRequest {
            swashbuckler: swash.clone(),
            weapon: returning_dagger.clone(),
            eval_ctx,
            swashbuckler_level: 5,
            distance_feet: 15,
            current_panache: 2,
            has_backup_weapon_in_hand: false,
        }) {
            Ok(v) => v,
            Err(err) => panic!("returning throw eval failed: {err}"),
        };
        // Returning returns only at next turn start -> NOT ready for iteratives and NOT in hand off-turn!
        assert!(!throw_eval.thrown_economy.same_weapon_ready_for_iteratives);
        assert!(throw_eval.thrown_economy.returns_at_next_turn_start);
        assert!(!throw_eval.thrown_economy.weapon_in_hand_after_throw);
        assert!(!throw_eval.off_turn_parry_readiness.can_parry_or_react_melee);
        assert_eq!(
            throw_eval.off_turn_parry_readiness.denied_reason,
            Some(OffTurnReactionDenied::WeaponNotInHand)
        );

        let mut ledger = EncounterLedger::new();
        ledger.register_pool(
            swash.clone(),
            PoolId::new(POOL_SWASHBUCKLER_PANACHE),
            2,
            PoolResetCadence::Daily,
        );
        let denied = resolve_opportune_parry_and_riposte(
            &mut ledger,
            &OpportuneParryRequest {
                defender: swash,
                weapon: returning_dagger,
                reaction_query: OffTurnReactionQuery {
                    last_attack_delivery: Some(AttackDelivery::Thrown),
                    last_thrown_post_state: Some(PostThrowState::ReturnNextTurnStart),
                    has_backup_weapon_in_hand: false,
                    active_topology: WieldTopology::OneHanded,
                },
                defender_size: CreatureSize::Medium,
                attacker_size: CreatureSize::Medium,
                parry_attack_bonus: 11,
                incoming_attack_label: "Bandit Rapier".to_string(),
                incoming_attack_bonus: 9,
                defender_ac: 18,
                remaining_aoos: 1,
                defender_has_immediate_action: true,
                incoming_pre_roll: PreRollPoolConfig::default(),
                incoming_concealment: None,
            },
            vec![15],
            Some(18),
            None,
        );
        assert!(matches!(denied, Err(EngineError::RuleFailure(_))));
        // Failed parry must NOT spend Panache!
        let remaining = ledger
            .pools
            .get(&PoolKey::new(
                ActorId::new("flying_blade_returning"),
                PoolId::new(POOL_SWASHBUCKLER_PANACHE),
            ))
            .map(|p| p.remaining());
        assert_eq!(remaining, Some(2));
    }
}
