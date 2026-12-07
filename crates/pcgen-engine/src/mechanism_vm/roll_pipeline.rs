//! Canonical 4-Hook Roll Pipeline (deterministic, resumable, zero hidden RNG).
//!
//! Pipeline stages:
//! 1. `PreRollPool` — Fortune (`2d20` high), Misfortune (`2d20` low), cancellation, or N-die pool.
//! 2. `ConcealmentGate` — miss chance (`Improved Precise Shot` bypasses non-total; *Blind-Fight* rerolls once).
//! 3. `Roll` — resolves selected d20, modifier total, natural 1/20, and critical threat.
//! 4. `PostRollInterrupt` — once-only reroll ("never reroll a reroll"), *Opportune Parry*, *Deflect Arrows*.

use crate::{
    primitives::sla::{check_sr_target, compute_save_bonuses, SrTargetStatus},
    CharacterDraft, Engine, EngineError, EngineResult,
};
use pcgen_core::abstract_values::CritProfile;
use pcgen_core::class_play::ClassPlay;
use pcgen_core::mechanisms::RollPoolPolicy;
use pcgen_core::weapon_modes::{AttackDelivery, WeaponSpec};
use serde::{Deserialize, Serialize};

pub use crate::primitives::sla::{
    resolve_concentration_check, resolve_save_vs_dc, resolve_sr_check, save_natural_rule,
    spell_penetration_feat_bonus, validate_target_present, validate_touch_geometry,
    ConcentrationCheckRequest, ConcentrationOutcome, SaveCheckRequest, SaveOutcome, SrCheckRequest,
    SrOutcome, TouchWillingness,
};

/// Natural-1 / natural-20 policy for a d20 check resolved by the roll pipeline.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum D20NaturalRule {
    /// Natural 1 always fails and natural 20 always succeeds (standard attacks and saving throws).
    #[default]
    AutoFailOneAutoPassTwenty,
    /// Natural 20 always succeeds, while natural 1 is evaluated normally (e.g., Knight 17 *Impetuous Endurance*).
    AutoPassTwentyOnly,
    /// Neither natural 1 nor natural 20 is automatic (Concentration, Spell Resistance, Dispel, skill checks).
    TotalOnly,
}

/// Inputs for a single deterministic d20 check against a target DC.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct D20CheckSpec {
    pub die: u32,
    pub modifier: i64,
    pub dc: i64,
    pub natural_rule: D20NaturalRule,
}

/// Deterministic outcome of [`evaluate_d20_check`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct D20CheckOutcome {
    pub die: u32,
    pub modifier: i64,
    pub total: i64,
    pub dc: i64,
    pub natural_rule: D20NaturalRule,
    pub passed: bool,
}

/// Validates that a d20 die lies in `1..=20`.
pub fn validate_d20_die(die: u32, message: &str) -> EngineResult<u32> {
    if (1..=20).contains(&die) {
        Ok(die)
    } else {
        Err(EngineError::invalid_input(message))
    }
}

/// Evaluates whether a d20 roll `die` with computed `total` succeeds against `dc`
/// under `rule`.
pub const fn d20_meets_dc(die: u32, total: i64, dc: i64, rule: D20NaturalRule) -> bool {
    match rule {
        D20NaturalRule::AutoFailOneAutoPassTwenty => {
            if die == 1 {
                false
            } else if die == 20 {
                true
            } else {
                total >= dc
            }
        }
        D20NaturalRule::AutoPassTwentyOnly => die == 20 || total >= dc,
        D20NaturalRule::TotalOnly => total >= dc,
    }
}

/// Validates `spec.die`, computes `die + modifier` with checked `i64` arithmetic,
/// and evaluates pass/fail against `spec.dc` under `spec.natural_rule`.
pub fn evaluate_d20_check(
    spec: D20CheckSpec,
    invalid_die_msg: &str,
    overflow_msg: &str,
) -> EngineResult<D20CheckOutcome> {
    let die = validate_d20_die(spec.die, invalid_die_msg)?;
    let total = i64::from(die)
        .checked_add(spec.modifier)
        .ok_or_else(|| EngineError::overflow(overflow_msg))?;
    Ok(D20CheckOutcome {
        die,
        modifier: spec.modifier,
        total,
        dc: spec.dc,
        natural_rule: spec.natural_rule,
        passed: d20_meets_dc(die, total, spec.dc, spec.natural_rule),
    })
}

/// Semantic purpose of a requested die roll for UI prompts and audit logs.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "purpose", rename_all = "snake_case")]
pub enum RollPurpose {
    PreRollD20Pool {
        label: String,
    },
    ConcealmentMissChance {
        miss_chance_percent: u8,
        is_blind_fight_reroll: bool,
    },
    PostRollReroll {
        label: String,
    },
    OpportuneParryOpposed {
        effective_parry_bonus: i32,
    },
    DamageDice {
        component_index: usize,
        label: String,
    },
}

/// Deterministic roll prompt yielded whenever the VM or pipeline requires player/caller dice.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct RollRequest {
    pub request_id: String,
    pub label: String,
    pub dice_count: u32,
    pub sides: u32,
    pub purpose: RollPurpose,
}

impl RollRequest {
    /// Validate that `answer` matches this request's ID, die count, and `[1..=sides]` bounds.
    pub fn validate_answer(&self, answer: &RollAnswer) -> EngineResult<()> {
        if answer.request_id != self.request_id {
            return Err(EngineError::invalid_input(format!(
                "Roll answer request_id '{}' does not match expected '{}'",
                answer.request_id, self.request_id
            )));
        }
        if answer.dice.len() != self.dice_count as usize {
            return Err(EngineError::invalid_input(format!(
                "Expected {} dice for '{}', received {}",
                self.dice_count,
                self.label,
                answer.dice.len()
            )));
        }
        for &die in &answer.dice {
            if die < 1 || die > self.sides {
                return Err(EngineError::invalid_input(format!(
                    "Die value {die} out of range 1..={} for '{}'",
                    self.sides, self.label
                )));
            }
        }
        Ok(())
    }
}

/// Caller-supplied dice answering a [`RollRequest`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct RollAnswer {
    pub request_id: String,
    pub dice: Vec<u32>,
}

impl RollAnswer {
    pub fn new(request_id: impl Into<String>, dice: Vec<u32>) -> Self {
        Self {
            request_id: request_id.into(),
            dice,
        }
    }
}

/// Stage 1 (`PreRollPool`) configuration combining Fortune / Misfortune sources.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct PreRollPoolConfig {
    pub policies: Vec<RollPoolPolicy>,
}

impl PreRollPoolConfig {
    /// Resolve active Fortune/Misfortune sources into a single effective [`RollPoolPolicy`].
    ///
    /// Simultaneous Fortune (`take_highest`) and Misfortune (`take_lowest`) cancel to `Normal`.
    pub fn effective_policy(&self) -> RollPoolPolicy {
        let mut max_high: u8 = 0;
        let mut max_low: u8 = 0;
        for &policy in &self.policies {
            match policy {
                RollPoolPolicy::Normal => {}
                RollPoolPolicy::RollTwiceTakeHighest => max_high = max_high.max(2),
                RollPoolPolicy::RollTwiceTakeLowest => max_low = max_low.max(2),
                RollPoolPolicy::RollMulti {
                    count,
                    take_highest,
                } => {
                    if take_highest {
                        max_high = max_high.max(count.max(1));
                    } else {
                        max_low = max_low.max(count.max(1));
                    }
                }
            }
        }
        if max_high > 1 && max_low > 1 {
            return RollPoolPolicy::Normal;
        }
        if max_high == 2 {
            RollPoolPolicy::RollTwiceTakeHighest
        } else if max_high > 2 {
            RollPoolPolicy::RollMulti {
                count: max_high,
                take_highest: true,
            }
        } else if max_low == 2 {
            RollPoolPolicy::RollTwiceTakeLowest
        } else if max_low > 2 {
            RollPoolPolicy::RollMulti {
                count: max_low,
                take_highest: false,
            }
        } else {
            RollPoolPolicy::Normal
        }
    }
}

/// Stage 2 (`ConcealmentGate`) configuration supporting *Blind-Fight* and *Improved Precise Shot*.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ConcealmentGateConfig {
    pub base_miss_chance_percent: u8,
    pub total_concealment: bool,
    /// *Improved Precise Shot*: ignores concealment strictly less than total (`< 50%`).
    pub ignore_non_total_concealment: bool,
    /// *Blind-Fight*: allows one melee reroll if the first concealment d100 misses.
    pub reroll_miss_on_fail: bool,
}

impl ConcealmentGateConfig {
    /// Effective miss chance percentage (`0..=100`) after *Improved Precise Shot* filtering.
    pub const fn effective_miss_chance(self) -> u8 {
        if self.base_miss_chance_percent == 0 {
            return 0;
        }
        if self.ignore_non_total_concealment
            && !self.total_concealment
            && self.base_miss_chance_percent < 50
        {
            return 0;
        }
        if self.base_miss_chance_percent > 100 {
            100
        } else {
            self.base_miss_chance_percent
        }
    }
}

/// Stage 4 (`PostRollInterrupt`) candidate action.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum PostRollInterruptConfig {
    OnceOnlyReroll {
        label: String,
        must_take_second: bool,
        bonus: i32,
    },
    OpportuneParry {
        parry_attack_bonus: i32,
        size_diff_penalty: i32,
        riposte_on_success: bool,
        weapon_has_melee_mode: bool,
    },
    DeflectArrows {
        requires_free_hand: bool,
        has_free_hand: bool,
        already_used_this_round: bool,
    },
}

impl PostRollInterruptConfig {
    /// Construct an *Opportune Parry* interrupt directly from a multi-modal [`WeaponSpec`]
    /// without mutating or swapping item blueprints.
    pub fn opportune_parry_from_weapon(
        weapon: &WeaponSpec,
        parry_attack_bonus: i32,
        size_diff_penalty: i32,
        riposte_on_success: bool,
    ) -> Self {
        Self::OpportuneParry {
            parry_attack_bonus,
            size_diff_penalty,
            riposte_on_success,
            weapon_has_melee_mode: weapon.melee_one_handed_mode().is_some(),
        }
    }
}

/// Complete configuration for executing the 4-hook roll pipeline.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct RollPipelineConfig {
    pub label: String,
    pub delivery: AttackDelivery,
    pub base_modifier: i32,
    pub target_dc: Option<i32>,
    pub crit_profile: Option<CritProfile>,
    pub stack_crit_doublers: bool,
    pub pre_roll: PreRollPoolConfig,
    pub concealment: Option<ConcealmentGateConfig>,
    pub post_roll_interrupts: Vec<PostRollInterruptConfig>,
}

impl RollPipelineConfig {
    /// Constructs a non-attack check configuration (saving throw, Spell Resistance,
    /// Concentration, or dispel check) with no concealment or critical threat profile.
    pub fn for_check(
        label: impl Into<String>,
        base_modifier: i32,
        target_dc: Option<i32>,
        pre_roll: PreRollPoolConfig,
        post_roll_interrupts: Vec<PostRollInterruptConfig>,
    ) -> Self {
        Self {
            label: label.into(),
            delivery: AttackDelivery::Melee,
            base_modifier,
            target_dc,
            crit_profile: None,
            stack_crit_doublers: false,
            pre_roll,
            concealment: None,
            post_roll_interrupts,
        }
    }
}

/// Trace record of a Stage 4 post-roll interrupt resolution.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "event", rename_all = "snake_case")]
pub enum PostRollEvent {
    Rerolled {
        label: String,
        previous_natural: u32,
        rerolled_natural: u32,
        selected_natural: u32,
        bonus: i32,
    },
    RerollDeniedAlreadyRerolled {
        label: String,
    },
    Parried {
        parry_die: u32,
        parry_total: i32,
        attack_total: i32,
        riposte_available: bool,
    },
    ParryFailed {
        parry_die: u32,
        parry_total: i32,
        attack_total: i32,
    },
    ParryUnavailableNoMeleeMode,
    DeflectedByArrows,
}

/// Final deterministic result of the 4-hook roll pipeline.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct RollOutcome {
    pub label: String,
    pub effective_pool_policy: RollPoolPolicy,
    pub concealment_rolls: Vec<u32>,
    pub missed_by_concealment: bool,
    pub pool_rolls: Vec<u32>,
    pub selected_natural: Option<u32>,
    pub modifier_total: i32,
    pub total: Option<i32>,
    pub crit_threat: bool,
    pub hit: bool,
    pub already_rerolled: bool,
    pub post_roll_events: Vec<PostRollEvent>,
}

/// Result of one resumable step of [`RollPipelineState`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "step", rename_all = "snake_case")]
pub enum RollStep {
    AwaitRoll(RollRequest),
    Resolved(RollOutcome),
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "phase", rename_all = "snake_case")]
enum RollPhase {
    Init,
    AwaitingConcealment {
        miss_chance: u8,
        is_reroll: bool,
    },
    AwaitingPrimaryPool {
        expected_dice: u32,
    },
    AwaitingPostRollReroll {
        interrupt_index: usize,
        label: String,
        must_take_second: bool,
        bonus: i32,
    },
    AwaitingParryOpposed {
        interrupt_index: usize,
        effective_parry_bonus: i32,
        riposte_on_success: bool,
    },
    Done,
}

/// Serializable resumable state machine for the canonical 4-hook roll pipeline.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct RollPipelineState {
    config: RollPipelineConfig,
    #[serde(default)]
    natural_rule: D20NaturalRule,
    phase: RollPhase,
    effective_policy: RollPoolPolicy,
    concealment_rolls: Vec<u32>,
    missed_by_concealment: bool,
    pool_rolls: Vec<u32>,
    selected_natural: Option<u32>,
    bonus_from_reroll: i32,
    hit: bool,
    crit_threat: bool,
    already_rerolled: bool,
    post_roll_events: Vec<PostRollEvent>,
    next_interrupt_index: usize,
    pending_request: Option<RollRequest>,
}

impl RollPipelineState {
    /// Start a new 4-hook roll pipeline from `config` using standard attack/save
    /// natural 1/20 rules ([`D20NaturalRule::AutoFailOneAutoPassTwenty`]).
    pub fn new(config: RollPipelineConfig) -> Self {
        Self::with_natural_rule(config, D20NaturalRule::AutoFailOneAutoPassTwenty)
    }

    /// Start a new 4-hook roll pipeline from `config` with an explicit [`D20NaturalRule`]
    /// (e.g., [`D20NaturalRule::TotalOnly`] for Concentration, Spell Resistance, and Dispel).
    pub fn with_natural_rule(config: RollPipelineConfig, natural_rule: D20NaturalRule) -> Self {
        let effective_policy = config.pre_roll.effective_policy();
        Self {
            config,
            natural_rule,
            phase: RollPhase::Init,
            effective_policy,
            concealment_rolls: Vec::new(),
            missed_by_concealment: false,
            pool_rolls: Vec::new(),
            selected_natural: None,
            bonus_from_reroll: 0,
            hit: false,
            crit_threat: false,
            already_rerolled: false,
            post_roll_events: Vec::new(),
            next_interrupt_index: 0,
            pending_request: None,
        }
    }

    /// Advance the pipeline deterministically, consuming `answer` if a roll was pending.
    pub fn step(&mut self, answer: Option<RollAnswer>) -> EngineResult<RollStep> {
        if let Some(pending) = self.pending_request.clone() {
            let provided = answer.ok_or_else(|| {
                EngineError::invalid_input(format!(
                    "Pipeline is awaiting roll '{}'",
                    pending.request_id
                ))
            })?;
            pending.validate_answer(&provided)?;
            self.pending_request = None;
            if let Some(step) = self.apply_answer(provided)? {
                return Ok(step);
            }
        } else if answer.is_some() {
            return Err(EngineError::invalid_input(
                "Unexpected roll answer when no roll request is pending",
            ));
        }

        self.advance_until_pause()
    }

    fn apply_answer(&mut self, answer: RollAnswer) -> EngineResult<Option<RollStep>> {
        match self.phase.clone() {
            RollPhase::AwaitingConcealment {
                miss_chance,
                is_reroll,
            } => {
                let d100 = answer.dice[0];
                self.concealment_rolls.push(d100);
                if d100 <= u32::from(miss_chance) {
                    let can_blind_fight = !is_reroll
                        && self.config.delivery == AttackDelivery::Melee
                        && self
                            .config
                            .concealment
                            .is_some_and(|c| c.reroll_miss_on_fail);
                    if can_blind_fight {
                        let req = RollRequest {
                            request_id: "concealment_blind_fight_reroll".to_string(),
                            label: format!("{} concealment Blind-Fight reroll", self.config.label),
                            dice_count: 1,
                            sides: 100,
                            purpose: RollPurpose::ConcealmentMissChance {
                                miss_chance_percent: miss_chance,
                                is_blind_fight_reroll: true,
                            },
                        };
                        self.phase = RollPhase::AwaitingConcealment {
                            miss_chance,
                            is_reroll: true,
                        };
                        self.pending_request = Some(req.clone());
                        return Ok(Some(RollStep::AwaitRoll(req)));
                    }
                    self.missed_by_concealment = true;
                    self.hit = false;
                    self.phase = RollPhase::Done;
                    return Ok(Some(RollStep::Resolved(self.build_outcome())));
                }
                Ok(self.request_primary_pool())
            }
            RollPhase::AwaitingPrimaryPool { .. } => {
                self.pool_rolls = answer.dice;
                let natural = select_pool_die(&self.pool_rolls, self.effective_policy)?;
                self.selected_natural = Some(natural);
                self.recompute_hit_and_crit();
                Ok(None)
            }
            RollPhase::AwaitingPostRollReroll {
                interrupt_index,
                label,
                must_take_second,
                bonus,
            } => {
                let rerolled = answer.dice[0];
                let prev = self.selected_natural.unwrap_or(rerolled);
                let chosen = if must_take_second {
                    rerolled
                } else {
                    prev.max(rerolled)
                };
                self.already_rerolled = true;
                self.selected_natural = Some(chosen);
                self.bonus_from_reroll = self.bonus_from_reroll.saturating_add(bonus);
                self.recompute_hit_and_crit();
                self.post_roll_events.push(PostRollEvent::Rerolled {
                    label,
                    previous_natural: prev,
                    rerolled_natural: rerolled,
                    selected_natural: chosen,
                    bonus,
                });
                self.next_interrupt_index = interrupt_index.saturating_add(1);
                Ok(None)
            }
            RollPhase::AwaitingParryOpposed {
                interrupt_index,
                effective_parry_bonus,
                riposte_on_success,
            } => {
                let parry_die = answer.dice[0];
                let parry_total = (parry_die as i32).saturating_add(effective_parry_bonus);
                let attack_total = self.current_total().unwrap_or(0);
                if parry_total >= attack_total {
                    self.hit = false;
                    self.crit_threat = false;
                    self.post_roll_events.push(PostRollEvent::Parried {
                        parry_die,
                        parry_total,
                        attack_total,
                        riposte_available: riposte_on_success,
                    });
                } else {
                    self.post_roll_events.push(PostRollEvent::ParryFailed {
                        parry_die,
                        parry_total,
                        attack_total,
                    });
                }
                self.next_interrupt_index = interrupt_index.saturating_add(1);
                Ok(None)
            }
            RollPhase::Init | RollPhase::Done => Err(EngineError::rule_failure(
                "Roll pipeline is not awaiting an answer",
            )),
        }
    }

    fn advance_until_pause(&mut self) -> EngineResult<RollStep> {
        if matches!(self.phase, RollPhase::Init) {
            if let Some(conceal) = self.config.concealment {
                let miss_chance = conceal.effective_miss_chance();
                if miss_chance > 0 {
                    let req = RollRequest {
                        request_id: "concealment_gate".to_string(),
                        label: format!("{} concealment check ({miss_chance}%)", self.config.label),
                        dice_count: 1,
                        sides: 100,
                        purpose: RollPurpose::ConcealmentMissChance {
                            miss_chance_percent: miss_chance,
                            is_blind_fight_reroll: false,
                        },
                    };
                    self.phase = RollPhase::AwaitingConcealment {
                        miss_chance,
                        is_reroll: false,
                    };
                    self.pending_request = Some(req.clone());
                    return Ok(RollStep::AwaitRoll(req));
                }
            }
            if let Some(step) = self.request_primary_pool() {
                return Ok(step);
            }
        }

        while self.next_interrupt_index < self.config.post_roll_interrupts.len() {
            let idx = self.next_interrupt_index;
            let interrupt = self.config.post_roll_interrupts[idx].clone();
            match interrupt {
                PostRollInterruptConfig::OnceOnlyReroll {
                    label,
                    must_take_second,
                    bonus,
                } => {
                    if self.already_rerolled {
                        self.post_roll_events
                            .push(PostRollEvent::RerollDeniedAlreadyRerolled { label });
                        self.next_interrupt_index = idx.saturating_add(1);
                        continue;
                    }
                    let req = RollRequest {
                        request_id: format!("post_roll_reroll_{idx}"),
                        label: format!("{} reroll ({label})", self.config.label),
                        dice_count: 1,
                        sides: 20,
                        purpose: RollPurpose::PostRollReroll {
                            label: label.clone(),
                        },
                    };
                    self.phase = RollPhase::AwaitingPostRollReroll {
                        interrupt_index: idx,
                        label,
                        must_take_second,
                        bonus,
                    };
                    self.pending_request = Some(req.clone());
                    return Ok(RollStep::AwaitRoll(req));
                }
                PostRollInterruptConfig::DeflectArrows {
                    requires_free_hand,
                    has_free_hand,
                    already_used_this_round,
                } => {
                    let is_ranged = matches!(
                        self.config.delivery,
                        AttackDelivery::Thrown | AttackDelivery::Projectile
                    );
                    let hand_ok = !requires_free_hand || has_free_hand;
                    if self.hit && is_ranged && hand_ok && !already_used_this_round {
                        self.hit = false;
                        self.crit_threat = false;
                        self.post_roll_events.push(PostRollEvent::DeflectedByArrows);
                    }
                    self.next_interrupt_index = idx.saturating_add(1);
                }
                PostRollInterruptConfig::OpportuneParry {
                    parry_attack_bonus,
                    size_diff_penalty,
                    riposte_on_success,
                    weapon_has_melee_mode,
                } => {
                    if !weapon_has_melee_mode {
                        self.post_roll_events
                            .push(PostRollEvent::ParryUnavailableNoMeleeMode);
                        self.next_interrupt_index = idx.saturating_add(1);
                        continue;
                    }
                    if !self.hit {
                        self.next_interrupt_index = idx.saturating_add(1);
                        continue;
                    }
                    let effective_parry_bonus =
                        parry_attack_bonus.saturating_sub(size_diff_penalty);
                    let req = RollRequest {
                        request_id: format!("opportune_parry_{idx}"),
                        label: format!("Opportune Parry vs {}", self.config.label),
                        dice_count: 1,
                        sides: 20,
                        purpose: RollPurpose::OpportuneParryOpposed {
                            effective_parry_bonus,
                        },
                    };
                    self.phase = RollPhase::AwaitingParryOpposed {
                        interrupt_index: idx,
                        effective_parry_bonus,
                        riposte_on_success,
                    };
                    self.pending_request = Some(req.clone());
                    return Ok(RollStep::AwaitRoll(req));
                }
            }
        }

        self.phase = RollPhase::Done;
        Ok(RollStep::Resolved(self.build_outcome()))
    }

    fn request_primary_pool(&mut self) -> Option<RollStep> {
        let dice_count = pool_dice_count(self.effective_policy);
        let req = RollRequest {
            request_id: "primary_d20_pool".to_string(),
            label: self.config.label.clone(),
            dice_count,
            sides: 20,
            purpose: RollPurpose::PreRollD20Pool {
                label: self.config.label.clone(),
            },
        };
        self.phase = RollPhase::AwaitingPrimaryPool {
            expected_dice: dice_count,
        };
        self.pending_request = Some(req.clone());
        Some(RollStep::AwaitRoll(req))
    }

    fn current_total(&self) -> Option<i32> {
        self.selected_natural.map(|nat| {
            (nat as i32)
                .saturating_add(self.config.base_modifier)
                .saturating_add(self.bonus_from_reroll)
        })
    }

    fn recompute_hit_and_crit(&mut self) {
        let Some(natural) = self.selected_natural else {
            self.hit = false;
            self.crit_threat = false;
            return;
        };
        let total = self.current_total().unwrap_or(0);
        self.hit = match self.config.target_dc {
            Some(dc) => d20_meets_dc(natural, i64::from(total), i64::from(dc), self.natural_rule),
            None => true,
        };
        self.crit_threat = self.hit
            && self
                .config
                .crit_profile
                .and_then(|p| p.min_threat_roll(self.config.stack_crit_doublers))
                .is_some_and(|min_roll| natural >= min_roll);
    }

    fn build_outcome(&self) -> RollOutcome {
        RollOutcome {
            label: self.config.label.clone(),
            effective_pool_policy: self.effective_policy,
            concealment_rolls: self.concealment_rolls.clone(),
            missed_by_concealment: self.missed_by_concealment,
            pool_rolls: self.pool_rolls.clone(),
            selected_natural: self.selected_natural,
            modifier_total: self
                .config
                .base_modifier
                .saturating_add(self.bonus_from_reroll),
            total: self.current_total(),
            crit_threat: self.crit_threat,
            hit: self.hit,
            already_rerolled: self.already_rerolled,
            post_roll_events: self.post_roll_events.clone(),
        }
    }
}

/// Imperative guard enforcing "never reroll a reroll" on an already-resolved [`RollOutcome`].
pub fn enforce_once_only_reroll(outcome: &RollOutcome) -> EngineResult<()> {
    if outcome.already_rerolled {
        Err(EngineError::rule_failure(
            "Cannot reroll an already rerolled die (d20 never-reroll-a-reroll invariant)",
        ))
    } else {
        Ok(())
    }
}

/// Caller-supplied roll hooks and dice for resolving a saving throw, SR check,
/// or Concentration check through the canonical 4-hook [`RollPipelineState`].
#[derive(Debug, Clone)]
pub struct HookedRollInput<'a> {
    pub label: &'a str,
    pub pre_roll: PreRollPoolConfig,
    pub post_roll_interrupts: Vec<PostRollInterruptConfig>,
    pub primary_dice: &'a [u32],
    pub reroll_die: Option<u32>,
}

/// Drives a non-concealment [`RollPipelineState`] check to completion with
/// caller-supplied `primary_dice` and optional single post-roll `reroll_die`.
pub fn resolve_check_through_pipeline(
    config: RollPipelineConfig,
    natural_rule: D20NaturalRule,
    primary_dice: &[u32],
    reroll_die: Option<u32>,
) -> EngineResult<RollOutcome> {
    let mut pipe = RollPipelineState::with_natural_rule(config, natural_rule);
    let mut step = pipe.step(None)?;
    let mut primary_consumed = false;
    let mut reroll_consumed = false;
    for _ in 0..8 {
        match step {
            RollStep::Resolved(outcome) => return Ok(outcome),
            RollStep::AwaitRoll(req) => {
                let dice = match &req.purpose {
                    RollPurpose::PreRollD20Pool { .. } => {
                        if primary_consumed {
                            return Err(EngineError::rule_failure(
                                "Primary d20 pool already consumed in check pipeline",
                            ));
                        }
                        primary_consumed = true;
                        primary_dice.to_vec()
                    }
                    RollPurpose::PostRollReroll { .. } => {
                        if reroll_consumed {
                            return Err(EngineError::rule_failure(
                                "Post-roll reroll already consumed in check pipeline",
                            ));
                        }
                        reroll_consumed = true;
                        let die = reroll_die.ok_or_else(|| {
                            EngineError::invalid_input("Supply a post-roll reroll d20 from 1 to 20")
                        })?;
                        vec![die]
                    }
                    other => {
                        return Err(EngineError::rule_failure(format!(
                            "Unexpected roll prompt '{other:?}' in check pipeline"
                        )));
                    }
                };
                step = pipe.step(Some(RollAnswer::new(req.request_id, dice)))?;
            }
        }
    }
    Err(EngineError::rule_failure(
        "Check roll pipeline exceeded deterministic step bound",
    ))
}

/// Executes a single-die d20 attack or save roll directly through [`RollPipelineState`].
pub fn resolve_single_d20_pipeline(
    config: RollPipelineConfig,
    die: u32,
) -> EngineResult<RollOutcome> {
    resolve_check_through_pipeline(
        config,
        D20NaturalRule::AutoFailOneAutoPassTwenty,
        &[die],
        None,
    )
}

/// Resolves a saving throw combining `Engine::effective_save_bonus` +
/// `SpellSaveAdjustments` with 4-hook roll modifiers (Fortune/Misfortune
/// pools and once-only rerolls) through [`RollPipelineState`].
pub fn resolve_save_with_roll_hooks(
    engine: &Engine,
    d: &CharacterDraft,
    request: SaveCheckRequest<'_>,
    hooks: &HookedRollInput<'_>,
) -> EngineResult<(SaveOutcome, RollOutcome)> {
    let (base_bonus, conditional_bonus, base_total_bonus) =
        compute_save_bonuses(engine, d, request.target, request.kind, request.adjustments)?;
    let natural_rule = save_natural_rule(d, request.target);
    let config = RollPipelineConfig::for_check(
        hooks.label,
        base_total_bonus,
        i32::try_from(request.dc).ok(),
        hooks.pre_roll.clone(),
        hooks.post_roll_interrupts.clone(),
    );
    let roll_outcome =
        resolve_check_through_pipeline(config, natural_rule, hooks.primary_dice, hooks.reroll_die)?;
    let die = roll_outcome.selected_natural.ok_or_else(|| {
        EngineError::rule_failure("Saving throw pipeline produced no natural die")
    })?;
    let total = i64::from(die)
        .checked_add(i64::from(roll_outcome.modifier_total))
        .ok_or_else(|| EngineError::overflow("Saving throw total overflow"))?;
    let saved = d20_meets_dc(die, total, request.dc, natural_rule);
    let save_outcome = SaveOutcome {
        die,
        base_bonus,
        conditional_bonus,
        total_bonus: roll_outcome.modifier_total,
        dc: request.dc,
        saved,
    };
    Ok((save_outcome, roll_outcome))
}

/// Resolves an SR-style Spell Immunity / Spell Resistance check with 4-hook
/// roll modifiers (`D20NaturalRule::TotalOnly`) through [`RollPipelineState`].
pub fn resolve_sr_with_roll_hooks(
    engine: &Engine,
    d: &CharacterDraft,
    request: SrCheckRequest<'_>,
    hooks: &HookedRollInput<'_>,
) -> EngineResult<(SrOutcome, Option<RollOutcome>)> {
    let target_sr = match check_sr_target(engine, d, request.target, request.resistance_lowered)? {
        SrTargetStatus::NotApplicable => return Ok((SrOutcome::NotApplicable, None)),
        SrTargetStatus::BlockedBySpellImmunity => {
            return Ok((SrOutcome::BlockedBySpellImmunity, None));
        }
        SrTargetStatus::Active(sr) => sr,
    };
    let base_modifier = request
        .caster_level
        .checked_add(request.penetration_bonus)
        .ok_or_else(|| EngineError::overflow("Spell resistance modifier overflow"))?;
    let config = RollPipelineConfig::for_check(
        hooks.label,
        base_modifier,
        i32::try_from(target_sr).ok(),
        hooks.pre_roll.clone(),
        hooks.post_roll_interrupts.clone(),
    );
    let roll_outcome = resolve_check_through_pipeline(
        config,
        D20NaturalRule::TotalOnly,
        hooks.primary_dice,
        hooks.reroll_die,
    )?;
    let die = roll_outcome
        .selected_natural
        .ok_or_else(|| EngineError::rule_failure("SR pipeline produced no natural die"))?;
    let total = i64::from(die)
        .checked_add(i64::from(roll_outcome.modifier_total))
        .ok_or_else(|| EngineError::overflow("Spell resistance check total overflow"))?;
    let sr_outcome = SrOutcome::Checked {
        die,
        caster_level: request.caster_level,
        penetration_bonus: request.penetration_bonus,
        total,
        target_sr,
        penetrated: d20_meets_dc(die, total, i64::from(target_sr), D20NaturalRule::TotalOnly),
    };
    Ok((sr_outcome, Some(roll_outcome)))
}

/// Resolves a Concentration check through `Engine::actual_concentration_total`
/// composed with 4-hook roll modifiers (`D20NaturalRule::TotalOnly`).
pub fn resolve_concentration_with_roll_hooks(
    engine: &Engine,
    d: &CharacterDraft,
    state: &mut ClassPlay,
    ledger: &mut pcgen_core::encounter_ledger::EncounterLedger,
    request: ConcentrationCheckRequest<'_>,
    hooks: &HookedRollInput<'_>,
    facts: &mut Vec<String>,
) -> EngineResult<(ConcentrationOutcome, RollOutcome)> {
    let pre_only =
        RollPipelineConfig::for_check(hooks.label, 0, None, hooks.pre_roll.clone(), Vec::new());
    let pre_outcome = resolve_check_through_pipeline(
        pre_only,
        D20NaturalRule::TotalOnly,
        hooks.primary_dice,
        None,
    )?;
    let primary_die = pre_outcome.selected_natural.ok_or_else(|| {
        EngineError::rule_failure("Concentration pre-roll pool produced no natural die")
    })?;
    let actual_total = engine.actual_concentration_total(
        d,
        state,
        ledger,
        crate::concentration::ConcentrationRoll {
            die: primary_die,
            event: request.event,
            source: request.source,
            combat_casting: request.combat_casting,
        },
        facts,
    )?;
    let modifier_i64 = actual_total
        .checked_sub(i64::from(primary_die))
        .ok_or_else(|| EngineError::overflow("Concentration modifier overflow"))?;
    let modifier_i32 = i32::try_from(modifier_i64).unwrap_or_else(|_| {
        if modifier_i64.is_negative() {
            i32::MIN
        } else {
            i32::MAX
        }
    });
    let full_config = RollPipelineConfig::for_check(
        hooks.label,
        modifier_i32,
        i32::try_from(request.dc).ok(),
        hooks.pre_roll.clone(),
        hooks.post_roll_interrupts.clone(),
    );
    let roll_outcome = resolve_check_through_pipeline(
        full_config,
        D20NaturalRule::TotalOnly,
        hooks.primary_dice,
        hooks.reroll_die,
    )?;
    let final_die = roll_outcome.selected_natural.ok_or_else(|| {
        EngineError::rule_failure("Concentration roll pipeline produced no natural die")
    })?;
    let reroll_delta = i64::from(roll_outcome.modifier_total) - i64::from(modifier_i32);
    let final_total = modifier_i64
        .checked_add(i64::from(final_die))
        .and_then(|v| v.checked_add(reroll_delta))
        .ok_or_else(|| EngineError::overflow("Concentration total overflow"))?;
    let conc_outcome = ConcentrationOutcome {
        die: final_die,
        total: final_total,
        dc: request.dc,
        passed: d20_meets_dc(
            final_die,
            final_total,
            request.dc,
            D20NaturalRule::TotalOnly,
        ),
    };
    Ok((conc_outcome, roll_outcome))
}

const fn pool_dice_count(policy: RollPoolPolicy) -> u32 {
    match policy {
        RollPoolPolicy::Normal => 1,
        RollPoolPolicy::RollTwiceTakeHighest | RollPoolPolicy::RollTwiceTakeLowest => 2,
        RollPoolPolicy::RollMulti { count, .. } => {
            if count == 0 {
                1
            } else {
                count as u32
            }
        }
    }
}

fn select_pool_die(rolls: &[u32], policy: RollPoolPolicy) -> EngineResult<u32> {
    if rolls.is_empty() {
        return Err(EngineError::invalid_input("Roll pool cannot be empty"));
    }
    let selected = match policy {
        RollPoolPolicy::Normal => rolls[0],
        RollPoolPolicy::RollTwiceTakeHighest => rolls.iter().copied().max().unwrap_or(rolls[0]),
        RollPoolPolicy::RollTwiceTakeLowest => rolls.iter().copied().min().unwrap_or(rolls[0]),
        RollPoolPolicy::RollMulti { take_highest, .. } => {
            if take_highest {
                rolls.iter().copied().max().unwrap_or(rolls[0])
            } else {
                rolls.iter().copied().min().unwrap_or(rolls[0])
            }
        }
    };
    Ok(selected)
}

#[cfg(test)]
mod tests {
    use super::*;
    use pcgen_core::abstract_values::{D20Mult, DiceTerm};
    use pcgen_core::weapon_modes::{CreatureSize, DrawAction, PostThrowState, WeaponUsageMode};

    #[test]
    fn fortune_misfortune_cancel_and_pre_roll_pool_selects_high_or_low() {
        let fortune = PreRollPoolConfig {
            policies: vec![RollPoolPolicy::RollTwiceTakeHighest],
        };
        assert_eq!(
            fortune.effective_policy(),
            RollPoolPolicy::RollTwiceTakeHighest
        );

        let cancelled = PreRollPoolConfig {
            policies: vec![
                RollPoolPolicy::RollTwiceTakeHighest,
                RollPoolPolicy::RollTwiceTakeLowest,
            ],
        };
        assert_eq!(cancelled.effective_policy(), RollPoolPolicy::Normal);

        let mut pipe = RollPipelineState::new(RollPipelineConfig {
            label: "Longsword Attack".to_string(),
            delivery: AttackDelivery::Melee,
            base_modifier: 8,
            target_dc: Some(20),
            crit_profile: Some(CritProfile::new(2, 0, 0)),
            stack_crit_doublers: false,
            pre_roll: fortune,
            concealment: None,
            post_roll_interrupts: Vec::new(),
        });
        let req = match pipe.step(None) {
            Ok(RollStep::AwaitRoll(r)) => r,
            other => panic!("expected AwaitRoll, got {other:?}"),
        };
        assert_eq!(req.dice_count, 2);
        let outcome = match pipe.step(Some(RollAnswer::new(req.request_id, vec![4, 19]))) {
            Ok(RollStep::Resolved(o)) => o,
            other => panic!("expected Resolved, got {other:?}"),
        };
        assert_eq!(outcome.selected_natural, Some(19));
        assert_eq!(outcome.total, Some(27));
        assert!(outcome.hit);
        assert!(outcome.crit_threat);
    }

    #[test]
    fn concealment_gate_handles_improved_precise_shot_and_blind_fight_reroll() {
        // Improved Precise Shot bypasses 20% non-total concealment with zero miss roll.
        let ips = ConcealmentGateConfig {
            base_miss_chance_percent: 20,
            total_concealment: false,
            ignore_non_total_concealment: true,
            reroll_miss_on_fail: false,
        };
        assert_eq!(ips.effective_miss_chance(), 0);

        // Blind-Fight rerolls failed melee 50% total concealment once.
        let mut pipe = RollPipelineState::new(RollPipelineConfig {
            label: "Blind-Fight Swing".to_string(),
            delivery: AttackDelivery::Melee,
            base_modifier: 10,
            target_dc: Some(15),
            crit_profile: None,
            stack_crit_doublers: false,
            pre_roll: PreRollPoolConfig::default(),
            concealment: Some(ConcealmentGateConfig {
                base_miss_chance_percent: 50,
                total_concealment: true,
                ignore_non_total_concealment: true,
                reroll_miss_on_fail: true,
            }),
            post_roll_interrupts: Vec::new(),
        });
        let r1 = match pipe.step(None) {
            Ok(RollStep::AwaitRoll(r)) => r,
            other => panic!("expected concealment roll, got {other:?}"),
        };
        assert_eq!(r1.sides, 100);
        // First d100 = 25 <= 50 -> triggers Blind-Fight reroll!
        let r2 = match pipe.step(Some(RollAnswer::new(r1.request_id, vec![25]))) {
            Ok(RollStep::AwaitRoll(r)) => r,
            other => panic!("expected Blind-Fight reroll, got {other:?}"),
        };
        assert_eq!(r2.request_id, "concealment_blind_fight_reroll");
        // Second d100 = 78 > 50 -> clears concealment, advances to primary d20!
        let r3 = match pipe.step(Some(RollAnswer::new(r2.request_id, vec![78]))) {
            Ok(RollStep::AwaitRoll(r)) => r,
            other => panic!("expected primary d20, got {other:?}"),
        };
        assert_eq!(r3.sides, 20);
        let outcome = match pipe.step(Some(RollAnswer::new(r3.request_id, vec![12]))) {
            Ok(RollStep::Resolved(o)) => o,
            other => panic!("expected Resolved, got {other:?}"),
        };
        assert!(!outcome.missed_by_concealment);
        assert_eq!(outcome.concealment_rolls, vec![25, 78]);
        assert!(outcome.hit);
    }

    #[test]
    fn post_roll_enforces_never_reroll_a_reroll_and_multi_modal_opportune_parry() {
        // Multi-modal dagger supports MeleeOneHanded directly for off-turn Opportune Parry.
        let dagger = WeaponSpec {
            id: "dagger".to_string(),
            name: "Dagger".to_string(),
            base_damage: DiceTerm::dice_only(1, 4),
            base_size: CreatureSize::Medium,
            crit_profile: CritProfile::new(2, 0, 0),
            crit_multiplier: D20Mult::DOUBLE,
            is_light: true,
            is_finesseable: true,
            damage_types: vec!["piercing".to_string()],
            modes: vec![
                WeaponUsageMode::MeleeOneHanded,
                WeaponUsageMode::Thrown {
                    range_increment: 10,
                    draw_action: DrawAction::MoveUnlessQuickDraw,
                    post_throw_state: PostThrowState::ImmediateReturn,
                },
            ],
        };

        let mut pipe = RollPipelineState::new(RollPipelineConfig {
            label: "Enemy Swing".to_string(),
            delivery: AttackDelivery::Melee,
            base_modifier: 9,
            target_dc: Some(18),
            crit_profile: None,
            stack_crit_doublers: false,
            pre_roll: PreRollPoolConfig::default(),
            concealment: None,
            post_roll_interrupts: vec![
                PostRollInterruptConfig::OnceOnlyReroll {
                    label: "Heroic Luck".to_string(),
                    must_take_second: true,
                    bonus: 0,
                },
                PostRollInterruptConfig::OnceOnlyReroll {
                    label: "Second Illegal Reroll".to_string(),
                    must_take_second: true,
                    bonus: 0,
                },
                PostRollInterruptConfig::opportune_parry_from_weapon(&dagger, 12, 0, true),
            ],
        });

        let r1 = match pipe.step(None) {
            Ok(RollStep::AwaitRoll(r)) => r,
            other => panic!("expected primary roll, got {other:?}"),
        };
        let r2 = match pipe.step(Some(RollAnswer::new(r1.request_id, vec![5]))) {
            Ok(RollStep::AwaitRoll(r)) => r,
            other => panic!("expected first reroll, got {other:?}"),
        };
        // First reroll rolls 12 -> total 21 (hits AC 18). Second reroll is denied automatically,
        // so the pipeline advances straight to Opportune Parry!
        let r3 = match pipe.step(Some(RollAnswer::new(r2.request_id, vec![12]))) {
            Ok(RollStep::AwaitRoll(r)) => r,
            other => panic!("expected Opportune Parry roll, got {other:?}"),
        };
        assert!(r3.request_id.starts_with("opportune_parry_"));
        // Parry rolls 11 + 12 = 23 >= 21 -> Parried with riposte!
        let outcome = match pipe.step(Some(RollAnswer::new(r3.request_id, vec![11]))) {
            Ok(RollStep::Resolved(o)) => o,
            other => panic!("expected Resolved, got {other:?}"),
        };
        assert!(!outcome.hit);
        assert!(outcome.already_rerolled);
        assert!(enforce_once_only_reroll(&outcome).is_err());
        assert!(outcome
            .post_roll_events
            .iter()
            .any(|e| matches!(e, PostRollEvent::RerollDeniedAlreadyRerolled { .. })));
        assert!(outcome.post_roll_events.iter().any(|e| matches!(
            e,
            PostRollEvent::Parried {
                riposte_available: true,
                ..
            }
        )));
    }

    #[test]
    fn deflect_arrows_negates_ranged_hit_and_concealment_miss_short_circuits() {
        // Deflect Arrows automatically negates a ranged attack when a hand is free.
        let mut ranged = RollPipelineState::new(RollPipelineConfig {
            label: "Longbow Shot".to_string(),
            delivery: AttackDelivery::Projectile,
            base_modifier: 12,
            target_dc: Some(15),
            crit_profile: None,
            stack_crit_doublers: false,
            pre_roll: PreRollPoolConfig::default(),
            concealment: None,
            post_roll_interrupts: vec![PostRollInterruptConfig::DeflectArrows {
                requires_free_hand: true,
                has_free_hand: true,
                already_used_this_round: false,
            }],
        });
        let req = match ranged.step(None) {
            Ok(RollStep::AwaitRoll(r)) => r,
            other => panic!("expected primary d20, got {other:?}"),
        };
        let outcome = match ranged.step(Some(RollAnswer::new(req.request_id, vec![18]))) {
            Ok(RollStep::Resolved(o)) => o,
            other => panic!("expected Resolved, got {other:?}"),
        };
        assert!(!outcome.hit);
        assert!(outcome
            .post_roll_events
            .contains(&PostRollEvent::DeflectedByArrows));

        // Failed concealment without Blind-Fight short-circuits before requesting d20.
        let mut concealed = RollPipelineState::new(RollPipelineConfig {
            label: "Shot into Fog".to_string(),
            delivery: AttackDelivery::Projectile,
            base_modifier: 10,
            target_dc: Some(12),
            crit_profile: None,
            stack_crit_doublers: false,
            pre_roll: PreRollPoolConfig::default(),
            concealment: Some(ConcealmentGateConfig {
                base_miss_chance_percent: 50,
                total_concealment: true,
                ignore_non_total_concealment: true,
                reroll_miss_on_fail: false,
            }),
            post_roll_interrupts: Vec::new(),
        });
        let creq = match concealed.step(None) {
            Ok(RollStep::AwaitRoll(r)) => r,
            other => panic!("expected concealment d100, got {other:?}"),
        };
        let cout = match concealed.step(Some(RollAnswer::new(creq.request_id, vec![12]))) {
            Ok(RollStep::Resolved(o)) => o,
            other => panic!("expected ConcealmentMiss resolution, got {other:?}"),
        };
        assert!(cout.missed_by_concealment);
        assert!(!cout.hit);
        assert!(cout.pool_rolls.is_empty());
    }

    #[test]
    fn unified_sla_save_sr_and_concentration_hooks_share_roll_pipeline() {
        use crate::spell_saves::SpellSaveAdjustments;
        use pcgen_core::{
            class_play::{Protections, SceneActor, SpellDefenses, TargetBody, TargetPath},
            magic::SaveKind,
            AdvancementFrame,
        };

        let mut pack = pcgen_core::CompiledRulePack::default();
        let mut conc = pcgen_core::domain::SkillDefinition::new("Concentration", "Concentration");
        conc.key_stat = Some("CON".into());
        pack.skills.insert("Concentration".into(), conc);
        let engine = Engine::new(pack);

        let mut d = CharacterDraft::default();
        d.stats.insert("CON".into(), 14);
        d.skills.insert("Concentration".into(), 5.0);
        let actor = SceneActor {
            body: TargetBody::Living,
            creature_type: "humanoid".into(),
            dead: false,
            allied: true,
            willing: true,
            unconscious: false,
            x: 0,
            y: 0,
            space: 5,
            touch_reach_feet: 5,
            path: TargetPath::Clear,
        };
        d.class_play
            .scene
            .actors
            .insert("self".into(), actor.clone());
        d.class_play.scene.actors.insert("ally".into(), actor);
        d.class_play.scene.defenses.insert(
            "ally".into(),
            SpellDefenses {
                fortitude: 6,
                reflex: 4,
                will: 5,
                spell_resistance: 25,
            },
        );
        d.class_play
            .scene
            .protections
            .insert("ally".into(), Protections::default());

        // 1. Saving throw with Misfortune (2d20 low = 3) rescued by OnceOnlyReroll (+2 bonus, roll 12):
        //    base Fort 6 + conditional 2 + reroll bonus 2 = +10; 12 + 10 = 22 vs DC 20 -> saved!
        let (save, save_roll) = resolve_save_with_roll_hooks(
            &engine,
            &d,
            SaveCheckRequest {
                target: "ally",
                kind: SaveKind::Fortitude,
                dc: 20,
                die: None,
                adjustments: SpellSaveAdjustments {
                    spirit_resistance: 2,
                    ..Default::default()
                },
                missing_die_message: "need save die",
            },
            &HookedRollInput {
                label: "Fortitude Save",
                pre_roll: PreRollPoolConfig {
                    policies: vec![RollPoolPolicy::RollTwiceTakeLowest],
                },
                post_roll_interrupts: vec![PostRollInterruptConfig::OnceOnlyReroll {
                    label: "Heroic Luck".into(),
                    must_take_second: false,
                    bonus: 2,
                }],
                primary_dice: &[14, 3],
                reroll_die: Some(12),
            },
        )
        .expect("hooked save resolves");
        assert_eq!(save.die, 12);
        assert_eq!(save.total_bonus, 10);
        assert!(save.saved);
        assert!(save_roll.already_rerolled);

        // 2. SR check uses D20NaturalRule::TotalOnly: natural 20 + CL 4 = 24 < SR 25 -> fails!
        let (sr, sr_roll) = resolve_sr_with_roll_hooks(
            &engine,
            &d,
            SrCheckRequest {
                target: "ally",
                caster_level: 4,
                penetration_bonus: 0,
                sr_die: None,
                resistance_lowered: false,
                missing_die_message: "need SR die",
            },
            &HookedRollInput {
                label: "SR Penetration",
                pre_roll: PreRollPoolConfig {
                    policies: vec![RollPoolPolicy::RollTwiceTakeHighest],
                },
                post_roll_interrupts: Vec::new(),
                primary_dice: &[5, 20],
                reroll_die: None,
            },
        )
        .expect("hooked SR resolves");
        assert_eq!(
            sr,
            SrOutcome::Checked {
                die: 20,
                caster_level: 4,
                penetration_bonus: 0,
                total: 24,
                target_sr: 25,
                penetrated: false,
            }
        );
        assert!(sr_roll.is_some_and(|r| !r.hit && r.selected_natural == Some(20)));

        // 3. Concentration check uses TotalOnly: nat 1 + 7 = 8 vs DC 8 -> passes!
        let mut state = d.class_play.clone();
        let mut ledger = d.encounter_ledger.clone();
        let mut facts = Vec::new();
        let (conc_out, conc_roll) = resolve_concentration_with_roll_hooks(
            &engine,
            &d,
            &mut state,
            &mut ledger,
            ConcentrationCheckRequest {
                die: 1,
                dc: 8,
                event: "hooked:conc",
                source: "Test SLA",
                combat_casting: false,
            },
            &HookedRollInput {
                label: "Concentration",
                pre_roll: PreRollPoolConfig::default(),
                post_roll_interrupts: Vec::new(),
                primary_dice: &[1],
                reroll_die: None,
            },
            &mut facts,
        )
        .expect("hooked concentration resolves");
        assert_eq!(conc_out.total, 8);
        assert!(conc_out.passed);
        assert!(conc_roll.hit);

        // 4. Knight 17 save uses AutoPassTwentyOnly (natural 1 does NOT auto-fail!).
        for lvl in 1..=17 {
            d.advancement
                .push(AdvancementFrame::single(lvl, "Knight", lvl, 12, 0));
        }
        assert_eq!(
            save_natural_rule(&d, "self"),
            D20NaturalRule::AutoPassTwentyOnly
        );
        assert!(d20_meets_dc(1, 16, 15, D20NaturalRule::AutoPassTwentyOnly));
        assert!(!d20_meets_dc(
            1,
            16,
            15,
            D20NaturalRule::AutoFailOneAutoPassTwenty
        ));
    }
}
