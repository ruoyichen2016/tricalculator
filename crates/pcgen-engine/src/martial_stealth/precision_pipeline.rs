//! Unified `EngineResult`-native Precision Strike & Ambush pipeline integrated with
//! `mechanism_vm::{roll_pipeline, damage_pipeline}`.
//!
//! Centralizes shared precision-strike mechanics across `martial_stealth/`:
//! - [`PrecisionSourceKind`] (`SneakAttack`, `SuddenStrike`, `Skirmish`, `SwashbucklerInsightful`)
//!   with exact RAW trigger predicates (flank/denied-Dex vs denied-Dex-only vs >=10 ft displacement,
//!   30-ft ranged cap, concealment & blindsight gates, precision/crit immunity, and anatomy checks);
//! - [`AmbushDiceCost`] & [`AmbushDicePayment`]: shared dice-sacrifice budgeting and
//!   hit-time payment preserving the RAW rule that at least 1d6 precision damage remains;
//! - Direct integration with [`crate::mechanism_vm::roll_pipeline`] (`ConcealmentGateConfig`,
//!   `RollPipelineState`, `RollPipelineConfig`) and [`crate::mechanism_vm::damage_pipeline`]
//!   (`RawDamageComponent`, `DamagePipelineRequest`, `resolve_damage_pipeline`);
//! - Shared `ClassPlay` precision/ambush validation helpers and ergonomic `EngineResult` combinators.

use crate::class_play::PlayResult;
use crate::mechanism_vm::{
    resolve_damage_pipeline, ConcealmentGateConfig, DamagePipelineReport, DamagePipelineRequest,
    RawDamageComponent, RollAnswer, RollOutcome, RollPipelineConfig, RollPipelineState, RollStep,
    TargetHpState,
};
use crate::{CharacterDraft, CharacterSnapshot, Engine, EngineError, EngineResult};
use pcgen_core::abstract_values::DiceTerm;
use pcgen_core::ambush::AmbushPrecisionPool;
use pcgen_core::class_play::{BodyImmunity, ClassPlay, SceneActor, TargetBody, TargetPath};
use pcgen_core::mechanisms::{DamageKindTag, DrRule};
use pcgen_core::rule_lens::DrClosureLens;
use pcgen_core::tactics::{NinjaSuddenStrike, RogueSneakAttack, SkirmishStrike};
use pcgen_core::weapon_modes::AttackDelivery;
use pcgen_core::EquipmentDefinition;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Standard 3.5e/PF1 maximum range in feet for ranged precision damage (30 ft).
pub const PRECISION_RANGED_MAX_FEET: u32 = 30;

/// Minimum displacement in feet from turn-start position to qualify for Scout Skirmish (10 ft).
pub const SKIRMISH_MIN_DISPLACEMENT_FEET: u32 = 10;

/// Ergonomic `Option` -> typed [`EngineResult`] combinators for `martial_stealth/`.
pub(crate) trait OptionExt<T> {
    fn or_missing(self, msg: &str) -> EngineResult<T>;
    fn or_rule(self, msg: &str) -> EngineResult<T>;
    fn or_input(self, msg: &str) -> EngineResult<T>;
    fn or_overflow(self, msg: &str) -> EngineResult<T>;
}

impl<T> OptionExt<T> for Option<T> {
    fn or_missing(self, msg: &str) -> EngineResult<T> {
        self.ok_or_else(|| EngineError::missing_evidence(msg))
    }

    fn or_rule(self, msg: &str) -> EngineResult<T> {
        self.ok_or_else(|| EngineError::rule_failure(msg))
    }

    fn or_input(self, msg: &str) -> EngineResult<T> {
        self.ok_or_else(|| EngineError::invalid_input(msg))
    }

    fn or_overflow(self, msg: &str) -> EngineResult<T> {
        self.ok_or_else(|| EngineError::overflow(msg))
    }
}

/// Bridge for calling unmigrated `Result<T, String>` helpers inside `EngineResult` cores.
pub(crate) trait LegacyExt<T> {
    fn engine(self) -> EngineResult<T>;
}

impl<T> LegacyExt<T> for Result<T, String> {
    fn engine(self) -> EngineResult<T> {
        self.map_err(EngineError::from_legacy)
    }
}

impl<T> LegacyExt<T> for EngineResult<T> {
    fn engine(self) -> EngineResult<T> {
        self
    }
}

/// Finalize a [`ClassPlay`] mutation directly into [`EngineResult<PlayResult>`].
pub(crate) fn finish_play(
    state: ClassPlay,
    success: bool,
    facts: Vec<String>,
) -> EngineResult<PlayResult> {
    crate::feature_resolution::finish(state, success, facts).engine()
}

/// Evaluate `draft` and fail with [`EngineError::RuleFailure`] if diagnostics block availability.
pub(crate) fn evaluate_available_checked(
    engine: &Engine,
    d: &CharacterDraft,
) -> EngineResult<CharacterSnapshot> {
    let snapshot = engine.evaluate(d);
    if !snapshot.is_available() {
        return Err(EngineError::rule_failure(snapshot.diagnostics.join("; ")));
    }
    Ok(snapshot)
}

/// Validate nonempty source/evidence text within `max_len` bytes.
pub(crate) fn validate_source_text<'a>(
    value: &'a str,
    max_len: usize,
    err_msg: &str,
) -> EngineResult<&'a str> {
    let trimmed = value.trim();
    if trimmed.is_empty() || value.len() > max_len {
        return Err(EngineError::invalid_input(err_msg));
    }
    Ok(trimmed)
}

/// Validate a d20 roll lies in `1..=20`.
pub(crate) fn validate_d20(die: u32, err_msg: &str) -> EngineResult<u32> {
    if !(1..=20).contains(&die) {
        return Err(EngineError::invalid_input(err_msg));
    }
    Ok(die)
}

/// Validate individual d6 precision dice results (`1..=6`) and optional exact length.
pub(crate) fn validate_d6_slice(
    dice: &[u32],
    expected_count: Option<usize>,
    err_msg: &str,
) -> EngineResult<()> {
    if expected_count.is_some_and(|expected| dice.len() != expected)
        || dice.iter().any(|die| !(1..=6).contains(die))
    {
        return Err(EngineError::invalid_input(err_msg));
    }
    Ok(())
}

/// Checked addition of an effect duration in seconds to the current encounter clock.
pub(crate) fn checked_expiry(
    now_seconds: u64,
    duration_seconds: u64,
    context: &str,
) -> EngineResult<u64> {
    now_seconds
        .checked_add(duration_seconds)
        .or_overflow(context)
}

/// Check whether a named feat in the active rule pack matches `draft`.
pub(crate) fn has_pack_feat(engine: &Engine, d: &CharacterDraft, name: &str) -> bool {
    engine.pack().entities.iter().any(|entity| {
        entity.category == pcgen_core::EntityCategory::Feat
            && entity.name.eq_ignore_ascii_case(name)
            && crate::effects::ability_matches_draft(engine.pack(), d, entity)
    })
}

/// Check whether a Dragon #344 source-specific feat key matches `draft`.
pub(crate) fn has_dragon344_feat(engine: &Engine, d: &CharacterDraft, key: &str) -> bool {
    engine.pack().entities.iter().any(|entity| {
        entity.category == pcgen_core::EntityCategory::Feat
            && entity.id.source == "dragon344_spellthief"
            && entity.id.key == key
            && crate::effects::ability_matches_draft(engine.pack(), d, entity)
    })
}

/// Shared active-window check for 1-round/same-turn Lurk augments.
pub(crate) fn lurk_augment_window_active(
    state: &ClassPlay,
    expires: u64,
    activated_turn: Option<u64>,
) -> bool {
    expires > state.scene.encounter.seconds
        && activated_turn.is_none_or(|turn| {
            state
                .combat
                .tactics
                .reactive_actions
                .as_ref()
                .is_some_and(|ledger| ledger.turn == turn)
        })
}

/// Look up a registered scene actor, returning [`EngineError::MissingEvidence`] if absent.
pub(crate) fn registered_actor<'a>(
    state: &'a ClassPlay,
    actor_id: &str,
    missing_msg: &str,
) -> EngineResult<&'a SceneActor> {
    state.scene.actors.get(actor_id).or_missing(missing_msg)
}

/// Declarative source of precision damage with exact RAW trigger semantics.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PrecisionSourceKind {
    /// Rogue / Spellthief / Lurk Sneak Attack: flank OR denied Dex (melee), denied Dex only
    /// (ranged <= 30 ft); nonlethal allowed only on Sap/Unarmed.
    SneakAttack,
    /// Ninja Sudden Strike: denied Dex ONLY (flanking NEVER qualifies!), lethal only,
    /// ranged <= 30 ft.
    SuddenStrike,
    /// Scout Skirmish: >= 10 ft displacement from turn start during own open turn, unmounted,
    /// light/no armor + light load, ranged <= 30 ft.
    Skirmish,
    /// Swashbuckler Insightful Strike (L3+): flat positive INT modifier with finesseable weapon
    /// while lightly equipped; gated by precision/crit immunity (no flank/denied-Dex required).
    SwashbucklerInsightful,
}

impl PrecisionSourceKind {
    pub const fn from_ambush_pool(pool: AmbushPrecisionPool) -> Self {
        match pool {
            AmbushPrecisionPool::SneakAttack => Self::SneakAttack,
            AmbushPrecisionPool::SuddenStrike => Self::SuddenStrike,
            AmbushPrecisionPool::Skirmish => Self::Skirmish,
        }
    }

    pub const fn requires_dice_pool(self) -> bool {
        !matches!(self, Self::SwashbucklerInsightful)
    }

    pub const fn display_name(self) -> &'static str {
        match self {
            Self::SneakAttack => "Sneak Attack",
            Self::SuddenStrike => "Sudden Strike",
            Self::Skirmish => "Skirmish",
            Self::SwashbucklerInsightful => "Insightful Strike",
        }
    }
}

/// Delivery geometry entering the precision trigger gate.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "snake_case")]
pub enum PrecisionDelivery {
    Melee,
    Ranged { distance_feet: u32 },
}

impl PrecisionDelivery {
    pub const fn from_attack_delivery(delivery: AttackDelivery, distance_feet: u32) -> Self {
        match delivery {
            AttackDelivery::Melee => Self::Melee,
            AttackDelivery::Thrown | AttackDelivery::Projectile => Self::Ranged { distance_feet },
        }
    }

    pub const fn is_ranged(self) -> bool {
        matches!(self, Self::Ranged { .. })
    }

    pub const fn within_precision_range(self) -> bool {
        match self {
            Self::Melee => true,
            Self::Ranged { distance_feet } => distance_feet <= PRECISION_RANGED_MAX_FEET,
        }
    }
}

/// Concealment and sensory state entering the precision gate, directly composable with
/// [`ConcealmentGateConfig`] from `mechanism_vm::roll_pipeline`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct PrecisionConcealmentState {
    /// Optional 4-hook roll-pipeline concealment configuration (*Improved Precise Shot*
    /// automatically clears non-total `< 50%` concealment via `effective_miss_chance()`).
    pub concealment_gate: Option<ConcealmentGateConfig>,
    /// Legacy boolean flag for target concealment when no explicit [`ConcealmentGateConfig`] is set.
    pub target_has_concealment: bool,
    pub attacker_blinded: bool,
    pub attacker_has_blindsight: bool,
}

impl PrecisionConcealmentState {
    /// Returns `true` when concealment or blindness blocks precision damage delivery.
    pub const fn blocks_precision(self) -> bool {
        if self.attacker_has_blindsight {
            return false;
        }
        let concealed = match self.concealment_gate {
            Some(gate) => gate.effective_miss_chance() > 0 || self.target_has_concealment,
            None => self.target_has_concealment,
        };
        concealed || self.attacker_blinded
    }
}

/// Target anatomy, immunity, and line-of-effect facts entering the precision gate.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PrecisionTargetGate {
    pub crit_or_precision_immune: bool,
    pub incorporeal: bool,
    pub ghost_touch_or_strike: bool,
    pub discernible_anatomy: bool,
    pub vitals_reachable: bool,
    pub target_path: TargetPath,
    pub target_dead: bool,
    pub nonlethal_immune: bool,
}

impl Default for PrecisionTargetGate {
    fn default() -> Self {
        Self {
            crit_or_precision_immune: false,
            incorporeal: false,
            ghost_touch_or_strike: false,
            discernible_anatomy: true,
            vitals_reachable: true,
            target_path: TargetPath::Clear,
            target_dead: false,
            nonlethal_immune: false,
        }
    }
}

/// Declarative context for evaluating any of the 4 precision strike kinds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PrecisionTriggerContext {
    pub source: PrecisionSourceKind,
    pub delivery: PrecisionDelivery,
    pub target_denied_dex: bool,
    pub qualifying_flank: bool,
    pub moved_feet_from_turn_start: u32,
    pub own_turn_open: bool,
    pub unmounted: bool,
    pub lightly_equipped: bool,
    pub finesse_weapon: bool,
    pub swashbuckler_level: u32,
    pub int_modifier: i32,
    pub lethal_attack: bool,
    pub supported_nonlethal_sneak: bool,
    pub concealment: PrecisionConcealmentState,
    pub target: PrecisionTargetGate,
}

/// Structured reason why precision damage did not apply on an attack.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PrecisionGateBlockReason {
    OutOfRangedCap,
    TargetDead,
    TargetPrecisionImmune,
    TargetIncorporeal,
    NotDeniedDexterity,
    NotDeniedDexOrFlanking,
    SkirmishStanceOrMovementUnmet,
    SwashbucklerRequirementUnmet,
    VitalsUnreachableOrNoAnatomy,
    ConcealmentOrBlindness,
    ObstructedPath,
    NonlethalDisallowed,
}

/// Deterministic outcome of evaluating a precision-strike trigger against RAW gates.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct PrecisionEvaluation {
    pub source: PrecisionSourceKind,
    pub qualified: bool,
    pub block_reason: Option<PrecisionGateBlockReason>,
    pub dice: Vec<u32>,
    pub flat_bonus: i32,
    pub total_damage: i64,
}

impl PrecisionEvaluation {
    fn blocked(source: PrecisionSourceKind, reason: PrecisionGateBlockReason) -> Self {
        Self {
            source,
            qualified: false,
            block_reason: Some(reason),
            dice: Vec::new(),
            flat_bonus: 0,
            total_damage: 0,
        }
    }

    /// Project this precision evaluation into a [`RawDamageComponent`] for the
    /// canonical 6-stage [`resolve_damage_pipeline`].
    pub fn to_damage_component(
        &self,
        label: impl Into<String>,
        kind: DamageKindTag,
        bypass_traits: BTreeSet<String>,
        weapon_enhancement: i32,
        dr_closure: DrClosureLens,
    ) -> RawDamageComponent {
        let rolled_sum = i32::try_from(
            self.dice
                .iter()
                .map(|die| i64::from(*die))
                .sum::<i64>()
                .max(0),
        )
        .unwrap_or(i32::MAX);
        let dice_count = u32::try_from(self.dice.len()).unwrap_or(u32::MAX);
        RawDamageComponent {
            label: label.into(),
            dice: if self.qualified {
                DiceTerm::new(
                    dice_count,
                    if dice_count > 0 { 6 } else { 0 },
                    self.flat_bonus,
                )
            } else {
                DiceTerm::new(0, 0, 0)
            },
            rolled_dice_sum: if self.qualified { rolled_sum } else { 0 },
            empowered: false,
            maximized: false,
            kind,
            bypass_traits,
            weapon_enhancement,
            dr_closure,
        }
    }
}

/// Evaluate exact RAW precision-strike eligibility and total precision damage across all 4
/// [`PrecisionSourceKind`] variants.
pub fn evaluate_precision_trigger(
    ctx: &PrecisionTriggerContext,
    rolled_dice: &[u32],
) -> EngineResult<PrecisionEvaluation> {
    if ctx.source.requires_dice_pool() {
        validate_d6_slice(
            rolled_dice,
            None,
            "Precision damage dice must be individual d6 results from 1 to 6",
        )?;
    }

    if !ctx.delivery.within_precision_range() {
        return Ok(PrecisionEvaluation::blocked(
            ctx.source,
            PrecisionGateBlockReason::OutOfRangedCap,
        ));
    }
    if ctx.target.target_dead {
        return Ok(PrecisionEvaluation::blocked(
            ctx.source,
            PrecisionGateBlockReason::TargetDead,
        ));
    }
    if ctx.target.crit_or_precision_immune {
        return Ok(PrecisionEvaluation::blocked(
            ctx.source,
            PrecisionGateBlockReason::TargetPrecisionImmune,
        ));
    }
    if ctx.target.incorporeal && (ctx.delivery.is_ranged() || !ctx.target.ghost_touch_or_strike) {
        return Ok(PrecisionEvaluation::blocked(
            ctx.source,
            PrecisionGateBlockReason::TargetIncorporeal,
        ));
    }

    match ctx.source {
        PrecisionSourceKind::SwashbucklerInsightful => {
            if ctx.swashbuckler_level < 3 || !ctx.lightly_equipped || !ctx.finesse_weapon {
                return Ok(PrecisionEvaluation::blocked(
                    ctx.source,
                    PrecisionGateBlockReason::SwashbucklerRequirementUnmet,
                ));
            }
            let flat = ctx.int_modifier.max(0);
            return Ok(PrecisionEvaluation {
                source: ctx.source,
                qualified: flat > 0,
                block_reason: None,
                dice: Vec::new(),
                flat_bonus: flat,
                total_damage: i64::from(flat),
            });
        }
        PrecisionSourceKind::SneakAttack => {
            if !ctx.lethal_attack && (!ctx.supported_nonlethal_sneak || ctx.target.nonlethal_immune)
            {
                return Ok(PrecisionEvaluation::blocked(
                    ctx.source,
                    PrecisionGateBlockReason::NonlethalDisallowed,
                ));
            }
            let flanked = !ctx.delivery.is_ranged() && ctx.qualifying_flank;
            if !ctx.target_denied_dex && !flanked {
                return Ok(PrecisionEvaluation::blocked(
                    ctx.source,
                    PrecisionGateBlockReason::NotDeniedDexOrFlanking,
                ));
            }
        }
        PrecisionSourceKind::SuddenStrike => {
            if !ctx.lethal_attack {
                return Ok(PrecisionEvaluation::blocked(
                    ctx.source,
                    PrecisionGateBlockReason::NonlethalDisallowed,
                ));
            }
            if !ctx.target_denied_dex {
                return Ok(PrecisionEvaluation::blocked(
                    ctx.source,
                    PrecisionGateBlockReason::NotDeniedDexterity,
                ));
            }
        }
        PrecisionSourceKind::Skirmish => {
            if !ctx.lightly_equipped
                || !ctx.unmounted
                || !ctx.own_turn_open
                || ctx.moved_feet_from_turn_start < SKIRMISH_MIN_DISPLACEMENT_FEET
            {
                return Ok(PrecisionEvaluation::blocked(
                    ctx.source,
                    PrecisionGateBlockReason::SkirmishStanceOrMovementUnmet,
                ));
            }
        }
    }

    if !ctx.target.discernible_anatomy || !ctx.target.vitals_reachable {
        return Ok(PrecisionEvaluation::blocked(
            ctx.source,
            PrecisionGateBlockReason::VitalsUnreachableOrNoAnatomy,
        ));
    }
    if ctx.concealment.blocks_precision() {
        return Ok(PrecisionEvaluation::blocked(
            ctx.source,
            PrecisionGateBlockReason::ConcealmentOrBlindness,
        ));
    }
    let path_ok = ctx.target.target_path == TargetPath::Clear
        || (ctx.concealment.attacker_has_blindsight
            && ctx.target.target_path == TargetPath::Obscured);
    if !path_ok {
        return Ok(PrecisionEvaluation::blocked(
            ctx.source,
            PrecisionGateBlockReason::ObstructedPath,
        ));
    }

    let total: i64 = rolled_dice.iter().map(|die| i64::from(*die)).sum();
    Ok(PrecisionEvaluation {
        source: ctx.source,
        qualified: total > 0,
        block_reason: None,
        dice: rolled_dice.to_vec(),
        flat_bonus: 0,
        total_damage: total,
    })
}

/// Request bridging a [`PrecisionEvaluation`] (and optional base weapon strike) directly into
/// [`crate::mechanism_vm::damage_pipeline::resolve_damage_pipeline`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PrecisionDamageResolutionRequest {
    /// Optional base physical weapon component. When present and target is not immune to
    /// `DamageKindTag::Precision`, precision damage pools with physical weapon damage so DR applies once.
    pub base_weapon: Option<RawDamageComponent>,
    pub evaluation: PrecisionEvaluation,
    #[serde(default)]
    pub bypass_traits: BTreeSet<String>,
    pub weapon_enhancement: i32,
    #[serde(default)]
    pub dr_closure: DrClosureLens,
    #[serde(default)]
    pub immunities: BTreeSet<DamageKindTag>,
    #[serde(default)]
    pub dr_entries: Vec<DrRule>,
    pub target_hp: TargetHpState,
}

/// Resolve precision damage (standalone or pooled with a physical weapon strike) through the
/// canonical 6-stage [`resolve_damage_pipeline`].
pub fn resolve_precision_damage_pipeline(
    req: &PrecisionDamageResolutionRequest,
) -> EngineResult<DamagePipelineReport> {
    let precision_immune = req.immunities.contains(&DamageKindTag::Precision);
    let precision_amt = if req.evaluation.qualified && !precision_immune {
        req.evaluation.total_damage.max(0)
    } else {
        0
    };

    let components = match &req.base_weapon {
        Some(weapon) => {
            let weapon_raw = weapon
                .dice
                .resolve_empower_maximize(
                    weapon.rolled_dice_sum,
                    weapon.empowered,
                    weapon.maximized,
                )
                .max(0);
            let combined =
                i32::try_from(weapon_raw.saturating_add(precision_amt)).unwrap_or(i32::MAX);
            vec![RawDamageComponent {
                label: if precision_amt > 0 {
                    format!(
                        "{} (+{})",
                        weapon.label,
                        req.evaluation.source.display_name()
                    )
                } else {
                    weapon.label.clone()
                },
                dice: DiceTerm::new(0, 0, combined),
                rolled_dice_sum: 0,
                empowered: false,
                maximized: false,
                kind: weapon.kind,
                bypass_traits: weapon.bypass_traits.clone(),
                weapon_enhancement: weapon.weapon_enhancement,
                dr_closure: weapon.dr_closure,
            }]
        }
        None => vec![req.evaluation.to_damage_component(
            req.evaluation.source.display_name(),
            DamageKindTag::Precision,
            req.bypass_traits.clone(),
            req.weapon_enhancement,
            req.dr_closure,
        )],
    };

    resolve_damage_pipeline(&DamagePipelineRequest {
        components,
        save: None,
        vulnerabilities: BTreeSet::new(),
        immunities: req.immunities.clone(),
        absorb_pools: BTreeMap::new(),
        dr_entries: req.dr_entries.clone(),
        energy_resistances: BTreeMap::new(),
        splits: Vec::new(),
        target_hp: req.target_hp,
    })
}

/// Combined output of executing [`RollPipelineState`] and [`evaluate_precision_trigger`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PrecisionRollResolution {
    pub roll_outcome: RollOutcome,
    pub precision: PrecisionEvaluation,
    pub applied_precision_damage: i64,
}

/// Drive the canonical 4-hook [`RollPipelineState`] with caller-supplied [`RollAnswer`]s and
/// resolve precision damage against the roll's hit outcome and [`ConcealmentGateConfig`].
pub fn resolve_precision_attack_roll(
    roll_config: RollPipelineConfig,
    trigger_ctx: &PrecisionTriggerContext,
    rolled_precision_dice: &[u32],
    roll_answers: &[RollAnswer],
) -> EngineResult<PrecisionRollResolution> {
    let concealment_from_roll = roll_config.concealment;
    let mut pipe = RollPipelineState::new(roll_config);
    let mut step = pipe.step(None)?;
    let mut answer_idx = 0usize;

    let roll_outcome = loop {
        match step {
            RollStep::Resolved(outcome) => break outcome,
            RollStep::AwaitRoll(req) => {
                let answer = roll_answers.get(answer_idx).ok_or_else(|| {
                    EngineError::missing_evidence(format!(
                        "Missing roll answer for '{}' ({})",
                        req.label, req.request_id
                    ))
                })?;
                answer_idx += 1;
                step = pipe.step(Some(answer.clone()))?;
            }
        }
    };

    let mut effective_ctx = trigger_ctx.clone();
    if effective_ctx.concealment.concealment_gate.is_none() {
        effective_ctx.concealment.concealment_gate = concealment_from_roll;
    }
    let precision = evaluate_precision_trigger(&effective_ctx, rolled_precision_dice)?;
    let applied_precision_damage = if roll_outcome.hit && precision.qualified {
        precision.total_damage
    } else {
        0
    };

    Ok(PrecisionRollResolution {
        roll_outcome,
        precision,
        applied_precision_damage,
    })
}

/// Declarative dice-sacrifice budget for an Ambush feat or precision rider.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct AmbushDiceCost {
    /// Distinct precision d6 dice sacrificed for this rider.
    pub dice_to_sacrifice: usize,
    /// Minimum precision d6 dice that must remain in the same pool after all substitutions
    /// (RAW Ambush rule: at least 1d6 precision damage must remain).
    pub min_retained_dice: usize,
}

/// Settled dice payment extracted from remaining precision dice at hit time.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct AmbushDicePayment {
    pub forgone_dice: Vec<u32>,
    pub forgone_damage: i64,
    pub retained_dice: usize,
}

impl AmbushDiceCost {
    pub fn new(dice_to_sacrifice: usize, min_retained_dice: usize) -> EngineResult<Self> {
        if dice_to_sacrifice == 0 {
            return Err(EngineError::invalid_input(
                "Ambush dice sacrifice cost must be at least 1 die",
            ));
        }
        Ok(Self {
            dice_to_sacrifice,
            min_retained_dice,
        })
    }

    /// Standard RAW Ambush feat cost requiring `dice_to_sacrifice >= 1` and at least `1d6` retained.
    pub fn standard_ambush(dice_to_sacrifice: usize) -> EngineResult<Self> {
        Self::new(dice_to_sacrifice, 1)
    }

    /// Minimum total pool dice required when `already_committed` dice are already reserved.
    pub fn required_total_dice(self, already_committed: usize) -> EngineResult<usize> {
        already_committed
            .checked_add(self.dice_to_sacrifice)
            .and_then(|n| n.checked_add(self.min_retained_dice))
            .or_overflow("Ambush precision dice budget overflow")
    }

    /// Validate queue-time dice budgeting before storing a pending ambush declaration.
    pub fn validate_queue_budget(
        self,
        total_pool_dice: usize,
        already_committed: usize,
        qualified_damage: i64,
        err_msg: &str,
    ) -> EngineResult<usize> {
        let required = self.required_total_dice(already_committed)?;
        if qualified_damage <= 0 || total_pool_dice < required {
            return Err(EngineError::rule_failure(err_msg));
        }
        Ok(total_pool_dice - already_committed - self.dice_to_sacrifice)
    }

    /// Pay `self.dice_to_sacrifice` dice from `remaining_dice` at hit resolution, ensuring
    /// all dice are valid `1..=6` and at least `self.min_retained_dice` remain unspent.
    pub fn pay_from_remaining(
        self,
        remaining_dice: &[u32],
        err_msg: &str,
    ) -> EngineResult<AmbushDicePayment> {
        let min_required = self
            .dice_to_sacrifice
            .checked_add(self.min_retained_dice)
            .or_overflow("Ambush payment dice overflow")?;
        if remaining_dice.iter().any(|die| !(1..=6).contains(die)) {
            return Err(EngineError::invalid_input(err_msg));
        }
        if remaining_dice.len() < min_required {
            return Err(EngineError::rule_failure(err_msg));
        }
        let forgone_dice = remaining_dice[..self.dice_to_sacrifice].to_vec();
        let forgone_damage = forgone_dice.iter().map(|die| i64::from(*die)).sum();
        Ok(AmbushDicePayment {
            forgone_dice,
            forgone_damage,
            retained_dice: remaining_dice.len() - self.dice_to_sacrifice,
        })
    }
}

/// Queue-time accounting of already-declared Ambush dice costs against `(target, pool)`.
pub(crate) fn pending_ambush_precision_cost(
    state: &ClassPlay,
    target: &str,
    pool: AmbushPrecisionPool,
) -> usize {
    let ms = &state.martial_stealth;
    let erosion = ms
        .eldritch_erosion_attack
        .as_ref()
        .filter(|attack| attack.target == target && attack.precision == pool)
        .map_or(0, |_| 2);
    let hinder = ms
        .hinder_attack
        .as_ref()
        .filter(|attack| attack.target == target && attack.precision == pool)
        .map_or(0, |_| 1);
    let dazzling = ms
        .dazzling_strike_attack
        .as_ref()
        .filter(|attack| attack.target == target && attack.precision == pool)
        .map_or(0, |attack| attack.dice_forgone as usize);
    let ring = ms
        .ring_the_ear_attack
        .as_ref()
        .filter(|attack| attack.target == target && attack.precision == pool)
        .map_or(0, |_| 1);
    let painful = ms
        .painful_strike_attack
        .as_ref()
        .filter(|attack| attack.target == target && attack.precision == pool)
        .map_or(0, |_| 2);
    let weaken = ms
        .weaken_heart_attack
        .as_ref()
        .filter(|attack| attack.target == target && attack.precision == pool)
        .map_or(0, |_| 2);
    erosion + hinder + dazzling + ring + painful + weaken
}

/// Shared lookup for queued precision pool `(dice_count, qualified_damage)` across all Ambush feats.
pub(crate) fn queued_ambush_pool_checked(
    engine: &Engine,
    d: &CharacterDraft,
    target: &str,
    pool: AmbushPrecisionPool,
) -> EngineResult<(usize, i64)> {
    if target == "self" {
        return Err(EngineError::rule_failure(
            "Choose another creature for this native precision attack",
        ));
    }
    match pool {
        AmbushPrecisionPool::SneakAttack => {
            let attack = d
                .class_play
                .combat
                .tactics
                .rogue_sneak_attack
                .as_ref()
                .filter(|attack| attack.target == target)
                .or_rule("Queue qualified native Sneak Attack for this target first")?;
            Ok((
                attack.dice.len(),
                crate::rogue_strike::sneak_damage(d, attack)?,
            ))
        }
        AmbushPrecisionPool::SuddenStrike => {
            let attack = d
                .class_play
                .combat
                .tactics
                .sudden_strike
                .as_ref()
                .filter(|attack| attack.target == target)
                .or_rule("Queue qualified native Sudden Strike for this target first")?;
            Ok((
                attack.dice.len(),
                crate::ninja::sudden_strike_damage(d, attack)?,
            ))
        }
        AmbushPrecisionPool::Skirmish => {
            let attack = d
                .class_play
                .combat
                .tactics
                .skirmish_strike
                .as_ref()
                .filter(|attack| attack.target == target)
                .or_rule("Queue qualified native Skirmish for this target first")?;
            let snapshot = evaluate_available_checked(engine, d)?;
            Ok((
                attack.dice.len(),
                crate::scout::skirmish_damage(d, &snapshot.equipment, attack)?,
            ))
        }
    }
}

/// Validate queue-time Ambush dice budget against the currently queued pool for `(target, pool)`.
pub(crate) fn validate_ambush_queue_budget(
    engine: &Engine,
    d: &CharacterDraft,
    target: &str,
    pool: AmbushPrecisionPool,
    cost: AmbushDiceCost,
    err_msg: &str,
) -> EngineResult<()> {
    let (count, damage) = queued_ambush_pool_checked(engine, d, target, pool)?;
    let existing = pending_ambush_precision_cost(&d.class_play, target, pool);
    cost.validate_queue_budget(count, existing, damage, err_msg)?;
    Ok(())
}

/// Shared hit-time eligibility check before paying an Ambush feat's dice cost.
pub(crate) fn ambush_hit_eligible(
    declaration_target: &str,
    state: &ClassPlay,
    ctx: crate::ambush::AmbushPrecisionContext<'_>,
) -> bool {
    declaration_target == ctx.target
        && ctx.qualified_damage > 0
        && !crate::combat::precision_damage_immune(state, ctx.target)
}

/// Shared `ClassPlay` denied-Dexterity evaluation used by both Rogue Sneak Attack and Ninja Sudden Strike.
pub(crate) fn target_denied_dex_from_play(
    d: &CharacterDraft,
    target: &str,
    explicit_denied: bool,
    ranged: bool,
    include_lurk_deceptive: bool,
) -> EngineResult<bool> {
    let actor = registered_actor(&d.class_play, target, "Register the precision target")?;
    let invisible = if crate::ninja_ghost::invisible(&d.class_play) {
        if ranged {
            crate::ninja_ghost::invisible_ranged_terms(d, target)
                .engine()?
                .2
        } else {
            crate::ninja_ghost::invisible_melee_terms(d, target)
                .engine()?
                .2
        }
    } else {
        false
    };
    let deceptive = if include_lurk_deceptive {
        crate::rogue_strike::lurk_deceptive_denies(d, target)?
    } else {
        false
    };
    Ok(deceptive
        || explicit_denied
        || invisible
        || (!ranged && crate::feature_resolution::feint_applies(d, target))
        || actor.unconscious
        || crate::confusion_movement::running_denies_dex(&d.class_play, target)
        || ["helpless", "paralyzed", "stunned", "blind", "blinded"]
            .iter()
            .any(|name| crate::combat::condition(&d.class_play, target, name)))
}

/// Evaluate Rogue / Spellthief / Lurk Sneak Attack from live [`ClassPlay`] state via [`evaluate_precision_trigger`].
pub(crate) fn evaluate_class_play_sneak(
    d: &CharacterDraft,
    r: &RogueSneakAttack,
    ranged: bool,
) -> EngineResult<i64> {
    let delivery = if ranged {
        let origin = registered_actor(&d.class_play, "self", "Register self")?;
        let target = registered_actor(&d.class_play, &r.target, "Register precision target")?;
        let dist = crate::targeting::distance(origin, target);
        if dist > PRECISION_RANGED_MAX_FEET {
            return Ok(0);
        }
        PrecisionDelivery::Ranged {
            distance_feet: dist,
        }
    } else {
        PrecisionDelivery::Melee
    };

    let level = d.level_in_class("Rogue");
    let spellthief = d.level_in_class("Spellthief");
    let lurk = pcgen_engine_core::play_queries::rogue_strike::lurk_sneak_dice(d);
    if level == 0
        && spellthief == 0
        && lurk == 0
        && crate::rogue_strike::extra_sneak_dice(&d.class_play) == 0
    {
        return Err(EngineError::rule_failure(
            "Native Sneak Attack requires Rogue, Spellthief or Lurk precision levels",
        ));
    }
    let ordinary = (if level == 0 {
        0
    } else {
        1 + (level.min(20) - 1) / 2
    }) + crate::spellthief::sneak_attack_dice(d)
        + crate::rogue_strike::extra_sneak_dice(&d.class_play);
    let maximum = ordinary + lurk;
    if (r.dice.len() != ordinary as usize && r.dice.len() != maximum as usize)
        || r.dice.iter().any(|die| !(1..=6).contains(die))
    {
        return Err(EngineError::invalid_input(
            "Sneak Attack dice must retain their combined ordinary-first, Lurk-last source allocation",
        ));
    }

    let target = registered_actor(&d.class_play, &r.target, "Register the Sneak Attack target")?;
    let denied = target_denied_dex_from_play(d, &r.target, r.denied_dexterity, ranged, true)?;

    let undead_exception = crate::rogue_strike::lurk_sneak_undead_active(&d.class_play)
        && target.body == TargetBody::Undead
        && target.creature_type.eq_ignore_ascii_case("undead")
        && !target.dead;
    let construct_exception = crate::rogue_strike::lurk_sneak_constructs_active(&d.class_play)
        && matches!(
            target.body,
            TargetBody::Construct | TargetBody::LivingConstruct
        )
        && target.creature_type.eq_ignore_ascii_case("construct")
        && !target.dead;
    let incorporeal = crate::spirit_form::incorporeal(&d.class_play, &r.target);
    let ghost_strike = crate::ninja_ghost::strike_active(&d.class_play);
    let crit_or_precision_immune = if undead_exception || construct_exception {
        d.class_play
            .combat
            .combat_state
            .immunities
            .get(&r.target)
            .is_some_and(|immunities| {
                immunities.contains(&BodyImmunity::CriticalHits)
                    || immunities.contains(&BodyImmunity::PrecisionDamage)
            })
            || (incorporeal && !ghost_strike)
    } else {
        crate::combat::precision_damage_immune(&d.class_play, &r.target)
    };

    let phantom_flank = !ranged
        && d.class_play
            .combat
            .tactics
            .next_melee_flank
            .as_ref()
            .is_some_and(|flank| flank.target == r.target && flank.phantom_threat_effect.is_some());
    if phantom_flank {
        crate::swashbuckler::melee_flank_delta(d, &r.target)?;
    }

    let blindsight = crate::scout::attack_blindsight(d, &r.target);
    let usable = if crate::psionic_focus::focused(&d.class_play) {
        r.dice.len()
    } else {
        ordinary as usize
    };
    let usable_dice = &r.dice[..usable.min(r.dice.len())];

    let eval = evaluate_precision_trigger(
        &PrecisionTriggerContext {
            source: PrecisionSourceKind::SneakAttack,
            delivery,
            target_denied_dex: denied,
            qualifying_flank: r.qualifying_flank || phantom_flank,
            moved_feet_from_turn_start: 0,
            own_turn_open: true,
            unmounted: true,
            lightly_equipped: true,
            finesse_weapon: false,
            swashbuckler_level: 0,
            int_modifier: 0,
            lethal_attack: true,
            supported_nonlethal_sneak: true,
            concealment: PrecisionConcealmentState {
                concealment_gate: None,
                target_has_concealment: r.target_has_concealment,
                attacker_blinded: crate::combat::blinded(&d.class_play, "self"),
                attacker_has_blindsight: blindsight,
            },
            target: PrecisionTargetGate {
                crit_or_precision_immune,
                incorporeal: ranged && incorporeal,
                ghost_touch_or_strike: !ranged && ghost_strike,
                discernible_anatomy: r.discernible_anatomy,
                vitals_reachable: r.vitals_reachable,
                target_path: target.path,
                target_dead: false,
                nonlethal_immune: false,
            },
        },
        usable_dice,
    )?;
    Ok(eval.total_damage)
}

/// Evaluate Ninja Sudden Strike from live [`ClassPlay`] state via [`evaluate_precision_trigger`].
pub(crate) fn evaluate_class_play_sudden_strike(
    d: &CharacterDraft,
    r: &NinjaSuddenStrike,
    ranged: bool,
) -> EngineResult<i64> {
    let level = d.level_in_class("Ninja");
    if level == 0 {
        return Err(EngineError::rule_failure(
            "Sudden Strike requires Ninja levels",
        ));
    }
    let count = 1 + (level.min(20) - 1) / 2;
    validate_d6_slice(
        &r.dice,
        Some(count as usize),
        &format!("Sudden Strike requires exactly {count} individual d6 results"),
    )?;
    let target = registered_actor(
        &d.class_play,
        &r.target,
        "Register the Sudden Strike target",
    )?;
    let delivery = if ranged {
        let origin = registered_actor(
            &d.class_play,
            "self",
            "Register the ranged Sudden Strike attacker",
        )?;
        let dist = crate::targeting::distance(origin, target);
        if r.target == "self"
            || origin.dead
            || origin.unconscious
            || target.dead
            || dist > PRECISION_RANGED_MAX_FEET
            || crate::monk_actions::actor_plane(&d.class_play, "self")
                != crate::monk_actions::actor_plane(&d.class_play, &r.target)
        {
            return Ok(0);
        }
        PrecisionDelivery::Ranged {
            distance_feet: dist,
        }
    } else {
        PrecisionDelivery::Melee
    };

    let denied = target_denied_dex_from_play(d, &r.target, r.denied_dexterity, ranged, false)?;
    let immune = crate::combat::precision_damage_immune(&d.class_play, &r.target);
    let blindsight = crate::scout::attack_blindsight(d, &r.target);

    let eval = evaluate_precision_trigger(
        &PrecisionTriggerContext {
            source: PrecisionSourceKind::SuddenStrike,
            delivery,
            target_denied_dex: denied,
            qualifying_flank: false,
            moved_feet_from_turn_start: 0,
            own_turn_open: true,
            unmounted: true,
            lightly_equipped: true,
            finesse_weapon: false,
            swashbuckler_level: 0,
            int_modifier: 0,
            lethal_attack: r.lethal_attack,
            supported_nonlethal_sneak: false,
            concealment: PrecisionConcealmentState {
                concealment_gate: None,
                target_has_concealment: r.target_has_concealment,
                attacker_blinded: crate::combat::blinded(&d.class_play, "self"),
                attacker_has_blindsight: blindsight,
            },
            target: PrecisionTargetGate {
                crit_or_precision_immune: immune,
                incorporeal: false,
                ghost_touch_or_strike: true,
                discernible_anatomy: r.discernible_anatomy,
                vitals_reachable: r.vitals_reachable,
                target_path: target.path,
                target_dead: false,
                nonlethal_immune: false,
            },
        },
        &r.dice,
    )?;
    Ok(eval.total_damage)
}

/// Evaluate Scout Skirmish from live [`ClassPlay`] state via [`evaluate_precision_trigger`].
pub(crate) fn evaluate_class_play_skirmish(
    d: &CharacterDraft,
    equipment: &[EquipmentDefinition],
    r: &SkirmishStrike,
) -> EngineResult<i64> {
    let level = crate::scout::effective_skirmish_level(d);
    if level == 0 {
        return Err(EngineError::rule_failure("Skirmish requires Scout levels"));
    }
    let count = 1 + (level.min(20) - 1) / 4;
    validate_d6_slice(
        &r.dice,
        Some(count as usize),
        &format!("Scout Skirmish requires exactly {count} individual d6 results"),
    )?;
    registered_actor(&d.class_play, &r.target, "Unknown Skirmish target")?;
    let turn_qualified = d
        .class_play
        .combat
        .tactics
        .scout_turn
        .as_ref()
        .is_some_and(|turn| {
            turn.own_turn_open
                && turn.qualifying_movement
                && turn.expires > d.class_play.scene.encounter.seconds
                && turn.plane == crate::monk_actions::actor_plane(&d.class_play, "self")
        });
    let immune = crate::combat::precision_damage_immune(&d.class_play, &r.target);
    let blindsight = crate::scout::attack_blindsight(d, &r.target);

    let eval = evaluate_precision_trigger(
        &PrecisionTriggerContext {
            source: PrecisionSourceKind::Skirmish,
            delivery: PrecisionDelivery::Melee,
            target_denied_dex: false,
            qualifying_flank: false,
            moved_feet_from_turn_start: if turn_qualified {
                SKIRMISH_MIN_DISPLACEMENT_FEET
            } else {
                0
            },
            own_turn_open: turn_qualified,
            unmounted: d.class_play.combat.tactics.riding_mount.is_none(),
            lightly_equipped: crate::scout::lightly_equipped(d, equipment),
            finesse_weapon: false,
            swashbuckler_level: 0,
            int_modifier: 0,
            lethal_attack: true,
            supported_nonlethal_sneak: false,
            concealment: PrecisionConcealmentState {
                concealment_gate: None,
                target_has_concealment: false,
                attacker_blinded: crate::combat::blinded(&d.class_play, "self"),
                attacker_has_blindsight: blindsight,
            },
            target: PrecisionTargetGate {
                crit_or_precision_immune: immune,
                incorporeal: false,
                ghost_touch_or_strike: true,
                discernible_anatomy: r.anatomy_visible,
                vitals_reachable: r.vital_spot_reachable,
                target_path: TargetPath::Clear,
                target_dead: false,
                nonlethal_immune: false,
            },
        },
        &r.dice,
    )?;
    Ok(eval.total_damage)
}

/// Evaluate Swashbuckler Insightful Strike from live [`ClassPlay`] state via [`evaluate_precision_trigger`].
pub(crate) fn evaluate_class_play_insightful_strike(
    d: &CharacterDraft,
    snapshot: &CharacterSnapshot,
    weapon: &EquipmentDefinition,
    natural: bool,
    target: &str,
) -> EngineResult<i32> {
    let swash_level = d.level_in_class("Swashbuckler");
    let lightly = crate::swashbuckler::lightly_equipped(d, &snapshot.equipment);
    let finesse = crate::weapon_finesse::eligible(weapon, natural);
    if swash_level < 3 || !lightly || !finesse {
        return Ok(0);
    }
    registered_actor(
        &d.class_play,
        target,
        "Register the Insightful Strike target",
    )?;
    let immune = crate::combat::precision_damage_immune(&d.class_play, target);
    if immune {
        return Ok(0);
    }
    let int_score = *snapshot
        .stats
        .get("INT")
        .or_missing("Intelligence unavailable for Insightful Strike")?;
    let int_mod = (int_score - 10).div_euclid(2);
    let eval = evaluate_precision_trigger(
        &PrecisionTriggerContext {
            source: PrecisionSourceKind::SwashbucklerInsightful,
            delivery: PrecisionDelivery::Melee,
            target_denied_dex: false,
            qualifying_flank: false,
            moved_feet_from_turn_start: 0,
            own_turn_open: true,
            unmounted: true,
            lightly_equipped: lightly,
            finesse_weapon: finesse,
            swashbuckler_level: swash_level,
            int_modifier: int_mod,
            lethal_attack: true,
            supported_nonlethal_sneak: false,
            concealment: PrecisionConcealmentState::default(),
            target: PrecisionTargetGate {
                crit_or_precision_immune: immune,
                ..PrecisionTargetGate::default()
            },
        },
        &[],
    )?;
    Ok(eval.flat_bonus)
}

impl Engine {
    /// Evaluate declarative RAW precision-strike eligibility and total damage across all 4
    /// [`PrecisionSourceKind`] variants.
    pub fn evaluate_precision_trigger(
        &self,
        ctx: &PrecisionTriggerContext,
        rolled_dice: &[u32],
    ) -> EngineResult<PrecisionEvaluation> {
        evaluate_precision_trigger(ctx, rolled_dice)
    }

    /// Resolve a [`PrecisionEvaluation`] (standalone or pooled with a base physical weapon hit)
    /// through the canonical 6-stage [`crate::mechanism_vm::damage_pipeline`].
    pub fn resolve_precision_damage_pipeline(
        &self,
        req: &PrecisionDamageResolutionRequest,
    ) -> EngineResult<DamagePipelineReport> {
        resolve_precision_damage_pipeline(req)
    }

    /// Execute the canonical 4-hook [`crate::mechanism_vm::roll_pipeline`] with precision
    /// strike gating and [`ConcealmentGateConfig`] propagation.
    pub fn resolve_precision_attack_roll(
        &self,
        roll_config: RollPipelineConfig,
        trigger_ctx: &PrecisionTriggerContext,
        rolled_precision_dice: &[u32],
        roll_answers: &[RollAnswer],
    ) -> EngineResult<PrecisionRollResolution> {
        resolve_precision_attack_roll(
            roll_config,
            trigger_ctx,
            rolled_precision_dice,
            roll_answers,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mechanism_vm::PreRollPoolConfig;
    use pcgen_core::abstract_values::BypassFormula;
    use pcgen_core::build::DecisionStatus;

    fn base_ctx(source: PrecisionSourceKind) -> PrecisionTriggerContext {
        PrecisionTriggerContext {
            source,
            delivery: PrecisionDelivery::Melee,
            target_denied_dex: false,
            qualifying_flank: false,
            moved_feet_from_turn_start: 0,
            own_turn_open: true,
            unmounted: true,
            lightly_equipped: true,
            finesse_weapon: true,
            swashbuckler_level: 5,
            int_modifier: 4,
            lethal_attack: true,
            supported_nonlethal_sneak: false,
            concealment: PrecisionConcealmentState::default(),
            target: PrecisionTargetGate::default(),
        }
    }

    #[test]
    fn all_four_precision_kinds_enforce_exact_raw_triggers() {
        // 1. Sneak Attack qualifies from melee flanking OR denied Dex, NEVER ranged flanking.
        let mut sneak_flank = base_ctx(PrecisionSourceKind::SneakAttack);
        sneak_flank.qualifying_flank = true;
        let res = match evaluate_precision_trigger(&sneak_flank, &[4, 5, 6]) {
            Ok(v) => v,
            Err(err) => panic!("melee flank sneak failed: {err}"),
        };
        assert!(res.qualified);
        assert_eq!(res.total_damage, 15);

        sneak_flank.delivery = PrecisionDelivery::Ranged { distance_feet: 25 };
        let ranged_flank = match evaluate_precision_trigger(&sneak_flank, &[4, 5, 6]) {
            Ok(v) => v,
            Err(err) => panic!("ranged flank sneak failed: {err}"),
        };
        assert!(!ranged_flank.qualified);
        assert_eq!(
            ranged_flank.block_reason,
            Some(PrecisionGateBlockReason::NotDeniedDexOrFlanking)
        );

        sneak_flank.target_denied_dex = true;
        let ranged_denied = match evaluate_precision_trigger(&sneak_flank, &[4, 5, 6]) {
            Ok(v) => v,
            Err(err) => panic!("ranged denied sneak failed: {err}"),
        };
        assert!(ranged_denied.qualified);
        assert_eq!(ranged_denied.total_damage, 15);

        // 30-ft ranged cap: 35 ft blocks precision!
        sneak_flank.delivery = PrecisionDelivery::Ranged { distance_feet: 35 };
        let out_of_range = match evaluate_precision_trigger(&sneak_flank, &[4, 5, 6]) {
            Ok(v) => v,
            Err(err) => panic!("out-of-range sneak failed: {err}"),
        };
        assert!(!out_of_range.qualified);
        assert_eq!(
            out_of_range.block_reason,
            Some(PrecisionGateBlockReason::OutOfRangedCap)
        );

        // 2. Sudden Strike requires denied Dex ONLY — flanking alone NEVER qualifies!
        let mut sudden = base_ctx(PrecisionSourceKind::SuddenStrike);
        sudden.qualifying_flank = true;
        let sudden_flank = match evaluate_precision_trigger(&sudden, &[3, 6]) {
            Ok(v) => v,
            Err(err) => panic!("sudden flank check failed: {err}"),
        };
        assert!(!sudden_flank.qualified);
        assert_eq!(
            sudden_flank.block_reason,
            Some(PrecisionGateBlockReason::NotDeniedDexterity)
        );

        sudden.target_denied_dex = true;
        sudden.lethal_attack = false;
        let sudden_nonlethal = match evaluate_precision_trigger(&sudden, &[3, 6]) {
            Ok(v) => v,
            Err(err) => panic!("sudden nonlethal check failed: {err}"),
        };
        assert!(!sudden_nonlethal.qualified);
        assert_eq!(
            sudden_nonlethal.block_reason,
            Some(PrecisionGateBlockReason::NonlethalDisallowed)
        );

        sudden.lethal_attack = true;
        let sudden_ok = match evaluate_precision_trigger(&sudden, &[3, 6]) {
            Ok(v) => v,
            Err(err) => panic!("sudden ok check failed: {err}"),
        };
        assert!(sudden_ok.qualified);
        assert_eq!(sudden_ok.total_damage, 9);

        // 3. Scout Skirmish requires >= 10 ft displacement, own open turn, unmounted, lightly equipped.
        let mut skirmish = base_ctx(PrecisionSourceKind::Skirmish);
        skirmish.moved_feet_from_turn_start = 5;
        let sk_short = match evaluate_precision_trigger(&skirmish, &[2, 5]) {
            Ok(v) => v,
            Err(err) => panic!("skirmish 5ft check failed: {err}"),
        };
        assert!(!sk_short.qualified);
        assert_eq!(
            sk_short.block_reason,
            Some(PrecisionGateBlockReason::SkirmishStanceOrMovementUnmet)
        );

        skirmish.moved_feet_from_turn_start = 10;
        let sk_ok = match evaluate_precision_trigger(&skirmish, &[2, 5]) {
            Ok(v) => v,
            Err(err) => panic!("skirmish 10ft check failed: {err}"),
        };
        assert!(sk_ok.qualified);
        assert_eq!(sk_ok.total_damage, 7);

        // 4. Swashbuckler Insightful Strike grants positive INT modifier on finesse weapons when lightly equipped.
        let mut insightful = base_ctx(PrecisionSourceKind::SwashbucklerInsightful);
        let ins_ok = match evaluate_precision_trigger(&insightful, &[]) {
            Ok(v) => v,
            Err(err) => panic!("insightful ok check failed: {err}"),
        };
        assert!(ins_ok.qualified);
        assert_eq!(ins_ok.flat_bonus, 4);
        assert_eq!(ins_ok.total_damage, 4);

        insightful.finesse_weapon = false;
        let ins_no_finesse = match evaluate_precision_trigger(&insightful, &[]) {
            Ok(v) => v,
            Err(err) => panic!("insightful non-finesse failed: {err}"),
        };
        assert!(!ins_no_finesse.qualified);
        assert_eq!(
            ins_no_finesse.block_reason,
            Some(PrecisionGateBlockReason::SwashbucklerRequirementUnmet)
        );
    }

    #[test]
    fn concealment_blindsight_and_immunity_gates_integrate_with_v8_roll_and_damage_pipelines() {
        let mut ctx = base_ctx(PrecisionSourceKind::SneakAttack);
        ctx.target_denied_dex = true;
        ctx.delivery = PrecisionDelivery::Ranged { distance_feet: 20 };

        // 20% concealment WITHOUT Improved Precise Shot blocks precision damage.
        let fog_gate = ConcealmentGateConfig {
            base_miss_chance_percent: 20,
            total_concealment: false,
            ignore_non_total_concealment: false,
            reroll_miss_on_fail: false,
        };
        let roll_cfg = RollPipelineConfig {
            label: "Shortbow Sneak".into(),
            delivery: AttackDelivery::Projectile,
            base_modifier: 10,
            target_dc: Some(15),
            crit_profile: None,
            stack_crit_doublers: false,
            pre_roll: PreRollPoolConfig::default(),
            concealment: Some(fog_gate),
            post_roll_interrupts: Vec::new(),
        };
        let blocked_roll = match resolve_precision_attack_roll(
            roll_cfg.clone(),
            &ctx,
            &[4, 5],
            &[
                RollAnswer::new("concealment_gate", vec![75]),
                RollAnswer::new("primary_d20_pool", vec![12]),
            ],
        ) {
            Ok(v) => v,
            Err(err) => panic!("blocked concealment roll failed: {err}"),
        };
        assert!(blocked_roll.roll_outcome.hit);
        assert!(!blocked_roll.precision.qualified);
        assert_eq!(
            blocked_roll.precision.block_reason,
            Some(PrecisionGateBlockReason::ConcealmentOrBlindness)
        );
        assert_eq!(blocked_roll.applied_precision_damage, 0);

        // With Improved Precise Shot (`ignore_non_total_concealment: true`), 20% concealment is bypassed!
        let mut ips_cfg = roll_cfg;
        ips_cfg.concealment = Some(ConcealmentGateConfig {
            ignore_non_total_concealment: true,
            ..fog_gate
        });
        let missed_roll = match resolve_precision_attack_roll(
            ips_cfg.clone(),
            &ctx,
            &[4, 5],
            &[RollAnswer::new("primary_d20_pool", vec![2])],
        ) {
            Ok(v) => v,
            Err(err) => panic!("missed roll failed: {err}"),
        };
        assert!(!missed_roll.roll_outcome.hit);
        assert!(missed_roll.precision.qualified);
        assert_eq!(missed_roll.applied_precision_damage, 0);

        let ips_roll = match resolve_precision_attack_roll(
            ips_cfg,
            &ctx,
            &[4, 5],
            &[RollAnswer::new("primary_d20_pool", vec![12])],
        ) {
            Ok(v) => v,
            Err(err) => panic!("ips roll failed: {err}"),
        };
        assert!(ips_roll.roll_outcome.hit);
        assert!(ips_roll.precision.qualified);
        assert_eq!(ips_roll.applied_precision_damage, 9);

        // Pipe weapon (1d6+2 rolled 5 -> 7) + precision (9) into 6-stage damage pipeline against DR 5/magic:
        // Combined physical = 16 -> DR 5 reduces to 11 lethal!
        let hp = TargetHpState {
            max_hp: 40,
            current_hp: 40,
            current_temp_hp: 0,
            con_score: 12,
            rage_hp_mode: None,
        };
        let dmg_report =
            match resolve_precision_damage_pipeline(&PrecisionDamageResolutionRequest {
                base_weapon: Some(RawDamageComponent {
                    label: "Shortbow".into(),
                    dice: DiceTerm::new(1, 6, 2),
                    rolled_dice_sum: 5,
                    empowered: false,
                    maximized: false,
                    kind: DamageKindTag::Physical,
                    bypass_traits: BTreeSet::new(),
                    weapon_enhancement: 0,
                    dr_closure: DrClosureLens::Dnd35Strict,
                }),
                evaluation: ips_roll.precision.clone(),
                bypass_traits: BTreeSet::new(),
                weapon_enhancement: 0,
                dr_closure: DrClosureLens::Dnd35Strict,
                immunities: BTreeSet::new(),
                dr_entries: vec![DrRule::new(5, BypassFormula::atom("magic"))],
                target_hp: hp,
            }) {
                Ok(v) => v,
                Err(err) => panic!("damage pipeline failed: {err}"),
            };
        assert_eq!(dmg_report.component_traces[0].stage_1_raw, 16);
        assert_eq!(dmg_report.component_traces[0].dr_reduced, 5);
        assert_eq!(dmg_report.lethal_hp_applied, 11);

        // When target has DamageKindTag::Precision immunity, ONLY base weapon damage (7 - 5 DR = 2) applies!
        let immune_report =
            match resolve_precision_damage_pipeline(&PrecisionDamageResolutionRequest {
                base_weapon: Some(RawDamageComponent {
                    label: "Shortbow".into(),
                    dice: DiceTerm::new(1, 6, 2),
                    rolled_dice_sum: 5,
                    empowered: false,
                    maximized: false,
                    kind: DamageKindTag::Physical,
                    bypass_traits: BTreeSet::new(),
                    weapon_enhancement: 0,
                    dr_closure: DrClosureLens::Dnd35Strict,
                }),
                evaluation: ips_roll.precision,
                bypass_traits: BTreeSet::new(),
                weapon_enhancement: 0,
                dr_closure: DrClosureLens::Dnd35Strict,
                immunities: BTreeSet::from([DamageKindTag::Precision]),
                dr_entries: vec![DrRule::new(5, BypassFormula::atom("magic"))],
                target_hp: hp,
            }) {
                Ok(v) => v,
                Err(err) => panic!("immune damage pipeline failed: {err}"),
            };
        assert_eq!(immune_report.component_traces[0].stage_1_raw, 7);
        assert_eq!(immune_report.lethal_hp_applied, 2);
    }

    #[test]
    fn ambush_dice_cost_enforces_one_die_retention_and_typed_engine_errors() {
        // Zero sacrifice rejected with InvalidInput -> DecisionStatus::Failed.
        let zero_err = match AmbushDiceCost::standard_ambush(0) {
            Ok(_) => panic!("zero sacrifice must fail"),
            Err(err) => err,
        };
        assert!(matches!(zero_err, EngineError::InvalidInput(_)));
        assert_eq!(zero_err.decision_status(), DecisionStatus::Failed);

        // Standard 2-die Ambush feat requires 3 total dice (2 sacrificed + 1 retained).
        let cost2 = match AmbushDiceCost::standard_ambush(2) {
            Ok(c) => c,
            Err(err) => panic!("cost2 failed: {err}"),
        };
        let too_few = cost2.validate_queue_budget(2, 0, 8, "need 1 retained die");
        assert!(matches!(too_few, Err(EngineError::RuleFailure(_))));

        // Stacking a 2-die rider with 1 already committed die on a 4d6 pool leaves 1d6 retained -> OK!
        let remaining = match cost2.validate_queue_budget(4, 1, 16, "budget check") {
            Ok(r) => r,
            Err(err) => panic!("stacked 4d6 budget failed: {err}"),
        };
        assert_eq!(remaining, 1);

        // Hit-time payment deducts the first 2 dice and leaves 2 remaining from 4d6.
        let payment = match cost2.pay_from_remaining(&[6, 3, 4, 2], "payment failed") {
            Ok(p) => p,
            Err(err) => panic!("payment failed: {err}"),
        };
        assert_eq!(payment.forgone_dice, vec![6, 3]);
        assert_eq!(payment.forgone_damage, 9);
        assert_eq!(payment.retained_dice, 2);

        // Invalid die face (7) produces InvalidInput.
        let bad_die = cost2.pay_from_remaining(&[7, 3, 4], "invalid die");
        assert!(matches!(bad_die, Err(EngineError::InvalidInput(_))));

        // Missing actor produces MissingEvidence -> DecisionStatus::MissingEvidence.
        let empty_play = ClassPlay::default();
        let missing = registered_actor(&empty_play, "ghost", "Register ghost");
        let missing_err = match missing {
            Ok(_) => panic!("missing actor must fail"),
            Err(err) => err,
        };
        assert!(matches!(missing_err, EngineError::MissingEvidence(_)));
        assert_eq!(
            missing_err.decision_status(),
            DecisionStatus::MissingEvidence
        );
    }
}
