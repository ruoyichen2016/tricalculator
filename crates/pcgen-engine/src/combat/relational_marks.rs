//! Multi-actor `(Source, Kind, Target)` relational marks:
//! - Pathfinder 1e *Smite Evil* & *Mark of Justice* (`max_targets_per_source: 1` per Paladin,
//!   zero multi-Paladin `UniqueBuff` collision, CHA Deflection competing via `max` against
//!   *Ring of Protection +2*, and full DR bypass on Evil targets);
//! - Witch Hexes (*Evil Eye*, *Misfortune*, *Slumber*) with per-`(Source, Kind, Target)` 24-hour
//!   lockouts in `EncounterLedger.cooldown_lockouts`, Move-action *Cackle* 1-round extension on
//!   eligible active hex marks, and Stage-1 `PreRollPool` projection for *Misfortune*.

use crate::mechanism_vm::{
    InvocationParams, MechanismVm, PreRollPoolConfig, VmInvokeRequest, VmStep,
};
use crate::{CharacterDraft, Engine, EngineError, EngineResult};
use pcgen_core::coords::ChannelId;
use pcgen_core::encounter_ledger::{
    CooldownLockout, EncounterLedger, LockoutKey, RelationalMarkKey, RelationalMarkState,
    SECONDS_PER_HOUR,
};
use pcgen_core::mechanisms::{
    ActionEconomyCost, ActorId, ChannelDelta, ConditionEffectSpec, ConditionId, ConditionOperation,
    MechanismAtom, MechanismId, MechanismSpec, PoolId, PoolKind, PoolResetCadence, PoolSpec,
    RelationalMarkSpec, RollPoolPolicy,
};
use pcgen_core::stat_dag::bonus::{BonusType, ChannelModifier, ChannelSnapshot};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

pub const MARK_KIND_SMITE_EVIL: &str = "smite_evil";
pub const MARK_KIND_MARK_OF_JUSTICE: &str = "mark_of_justice";
pub const MARK_KIND_HEX_EVIL_EYE: &str = "hex_evil_eye";
pub const MARK_KIND_HEX_MISFORTUNE: &str = "hex_misfortune";
pub const MARK_KIND_HEX_SLUMBER: &str = "hex_slumber";
pub const MARK_KIND_HEX_FORTUNE: &str = "hex_fortune";
pub const MARK_KIND_HEX_AGONY: &str = "hex_agony";
pub const MARK_KIND_HEX_CHARM: &str = "hex_charm";

pub const POOL_PALADIN_SMITE_EVIL: &str = "paladin_smite_evil";
const CHANNEL_SMITE_ATTACK: &str = "combat.attack";
const CHANNEL_SMITE_DAMAGE: &str = "combat.damage";
const CHANNEL_SMITE_FIRST_HIT_BONUS: &str = "combat.smite_first_hit_bonus";
const CHANNEL_SMITE_DEFLECTION: &str = "defense.ac";
const WITCH_HEX_LOCKOUT_HOURS: u32 = 24;

/// PF1 daily Smite Evil uses (`1` at L1, `+1` every 3 Paladin levels thereafter).
pub const fn pf1_smite_evil_daily_uses(paladin_level: u32) -> u32 {
    if paladin_level == 0 {
        0
    } else {
        1 + (paladin_level - 1) / 3
    }
}

/// Request to declare PF1 *Smite Evil* as a Swift action on `(paladin, target)`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pf1SmiteEvilRequest {
    pub paladin: ActorId,
    pub target: ActorId,
    pub paladin_level: u32,
    pub cha_mod: i32,
    pub target_is_evil: bool,
    /// True for Evil Outsiders, Evil Dragons, or Undead (grants extra `+paladin_level` on first hit).
    pub target_is_double_damage_type: bool,
}

/// Outcome of declaring PF1 *Smite Evil*.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pf1SmiteEvilOutcome {
    pub mark_applied: bool,
    pub target_was_evil: bool,
    pub attack_bonus: i32,
    pub damage_bonus: i32,
    pub first_hit_extra_damage: i32,
    pub deflection_ac_bonus: i32,
    pub bypass_dr: bool,
    pub remaining_uses: u32,
}

/// Request to invoke Paladin 11 *Mark of Justice* (Standard action, spends 2 Smite Evil uses).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MarkOfJusticeRequest {
    pub paladin: ActorId,
    pub target: ActorId,
    pub allies: Vec<ActorId>,
    pub paladin_level: u32,
    pub cha_mod: i32,
    pub target_is_evil: bool,
    pub target_is_double_damage_type: bool,
}

/// Outcome of invoking *Mark of Justice*.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MarkOfJusticeOutcome {
    pub mark_applied: bool,
    pub duration_rounds: u32,
    pub empowered_actors: Vec<ActorId>,
    pub remaining_uses: u32,
}

/// Resolved Smite Evil / Mark of Justice bonuses for `(attacker, target)` against a single attack,
/// including typed `BonusType::Deflection` competition via `max` against items like *Ring of Protection +2*.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SmiteCombatEvaluation {
    pub active: bool,
    pub source_kind: Option<String>,
    pub attack_bonus: i32,
    pub damage_bonus: i32,
    pub bypass_dr: bool,
    pub smite_deflection_raw: i32,
    pub effective_deflection_ac: i32,
    pub incremental_deflection_over_existing: i32,
}

/// Facet targeted by Witch *Evil Eye* hex.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum EvilEyeFacet {
    #[default]
    ArmorClass,
    AttackRolls,
    AbilityChecks,
    SavingThrows,
    SkillChecks,
}

impl EvilEyeFacet {
    pub const fn channel_id(self) -> &'static str {
        match self {
            Self::ArmorClass => "defense.ac",
            Self::AttackRolls => "combat.attack",
            Self::AbilityChecks => "check.ability",
            Self::SavingThrows => "save.all",
            Self::SkillChecks => "check.skill",
        }
    }
}

/// Supported Witch Hex variants.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "hex", rename_all = "snake_case")]
pub enum WitchHexKind {
    EvilEye { facet: EvilEyeFacet },
    Misfortune,
    Slumber,
}

impl WitchHexKind {
    pub const fn mark_kind(self) -> &'static str {
        match self {
            Self::EvilEye { .. } => MARK_KIND_HEX_EVIL_EYE,
            Self::Misfortune => MARK_KIND_HEX_MISFORTUNE,
            Self::Slumber => MARK_KIND_HEX_SLUMBER,
        }
    }

    pub const fn is_cackle_extendable(self) -> bool {
        matches!(self, Self::EvilEye { .. } | Self::Misfortune)
    }
}

/// Request to invoke a Witch Hex against `target`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WitchHexRequest {
    pub witch: ActorId,
    pub target: ActorId,
    pub witch_level: u32,
    pub int_mod: i32,
    pub hex: WitchHexKind,
    /// Target's actual Will d20 roll (`1..=20`).
    pub target_will_die: u32,
    pub target_will_bonus: i32,
    pub target_mind_affecting_immune: bool,
    pub target_sleep_immune: bool,
}

/// Outcome of invoking a Witch Hex.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WitchHexOutcome {
    pub save_dc: i32,
    pub target_saved: bool,
    pub immune: bool,
    pub mark_applied: bool,
    pub duration_rounds: u32,
    pub penalty_amount: i32,
    pub lockout_expires_seconds: u64,
    pub cackle_extendable: bool,
}

/// Outcome of a Witch Move-action *Cackle* extending active hex marks within 30 feet.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CackleOutcome {
    pub action_cost: ActionEconomyCost,
    pub extended_marks: Vec<(RelationalMarkKey, Option<u64>)>,
    pub skipped_ineligible_marks: Vec<RelationalMarkKey>,
}

fn is_cackle_eligible_kind(kind: &str) -> bool {
    matches!(
        kind,
        MARK_KIND_HEX_EVIL_EYE
            | MARK_KIND_HEX_MISFORTUNE
            | MARK_KIND_HEX_FORTUNE
            | MARK_KIND_HEX_AGONY
            | MARK_KIND_HEX_CHARM
    )
}

fn build_smite_deltas(
    paladin_level: u32,
    cha_mod: i32,
    double_first_hit: bool,
) -> (i32, i32, i32, i32, Vec<ChannelDelta>) {
    let atk = cha_mod.max(0);
    let dmg = i32::try_from(paladin_level).unwrap_or(i32::MAX);
    let first_hit_extra = if double_first_hit { dmg } else { 0 };
    let defl = cha_mod.max(0);
    let mut deltas = vec![
        ChannelDelta::new(CHANNEL_SMITE_ATTACK, "untyped", atk),
        ChannelDelta::new(CHANNEL_SMITE_DAMAGE, "untyped", dmg),
        ChannelDelta::new(CHANNEL_SMITE_DEFLECTION, "deflection", defl),
    ];
    if first_hit_extra > 0 {
        deltas.push(ChannelDelta::new(
            CHANNEL_SMITE_FIRST_HIT_BONUS,
            "untyped",
            first_hit_extra,
        ));
    }
    (atk, dmg, first_hit_extra, defl, deltas)
}

/// Build the canonical 9-atom [`MechanismSpec`] for PF1 *Smite Evil*.
pub fn build_pf1_smite_evil_mechanism(req: &Pf1SmiteEvilRequest) -> MechanismSpec {
    let max_uses = pf1_smite_evil_daily_uses(req.paladin_level);
    let mut spec = MechanismSpec::new(
        "pf1_paladin_smite_evil",
        "Smite Evil (PF1)",
        ActionEconomyCost::Swift,
    );
    spec.atoms.push(MechanismAtom::Pool(PoolSpec {
        pool_id: PoolId::new(POOL_PALADIN_SMITE_EVIL),
        max_charges: max_uses,
        spend_cost: 1,
        cadence: PoolResetCadence::Daily,
        kind: PoolKind::DiscreteUses,
        clamp_to_remaining: false,
    }));
    if req.target_is_evil {
        let (_, _, _, _, deltas) = build_smite_deltas(
            req.paladin_level,
            req.cha_mod,
            req.target_is_double_damage_type,
        );
        spec.atoms
            .push(MechanismAtom::RelationalMark(RelationalMarkSpec {
                kind: MARK_KIND_SMITE_EVIL.to_string(),
                duration_rounds: None,
                max_targets_per_source: 1,
                replace_oldest_on_exceed: true,
                bypass_dr: true,
                channel_deltas: deltas,
                target_cooldown_hours: None,
            }));
    }
    spec
}

/// Execute PF1 *Smite Evil* via `MechanismVm`, strictly keying the mark by
/// `(paladin, "smite_evil", target)` with `max_targets_per_source: 1`.
pub fn apply_pf1_smite_evil(
    ledger: &mut EncounterLedger,
    req: &Pf1SmiteEvilRequest,
) -> EngineResult<Pf1SmiteEvilOutcome> {
    if req.paladin_level == 0 {
        return Err(EngineError::rule_failure(
            "Smite Evil requires at least 1 Paladin level",
        ));
    }
    if req.paladin == req.target {
        return Err(EngineError::invalid_input(
            "Smite Evil requires a distinct target actor",
        ));
    }
    let spec = build_pf1_smite_evil_mechanism(req);
    let step = MechanismVm::start(
        ledger,
        VmInvokeRequest {
            actor: req.paladin.clone(),
            spec,
            open_riders: Vec::new(),
            owned_features: BTreeSet::new(),
            flex_catalog: Vec::new(),
            params: InvocationParams {
                target: Some(req.target.clone()),
                ..InvocationParams::default()
            },
        },
    )?;
    let outcome = match step {
        VmStep::Complete(out) => *out,
        VmStep::AwaitRoll { .. } => {
            return Err(EngineError::rule_failure(
                "Smite Evil activation must complete without pending dice",
            ))
        }
    };
    *ledger = outcome.ledger;
    let pool_key = pcgen_core::encounter_ledger::PoolKey::new(
        req.paladin.clone(),
        PoolId::new(POOL_PALADIN_SMITE_EVIL),
    );
    let remaining_uses = ledger.pools.get(&pool_key).map_or(0, |p| p.remaining());
    if !req.target_is_evil {
        return Ok(Pf1SmiteEvilOutcome {
            mark_applied: false,
            target_was_evil: false,
            attack_bonus: 0,
            damage_bonus: 0,
            first_hit_extra_damage: 0,
            deflection_ac_bonus: 0,
            bypass_dr: false,
            remaining_uses,
        });
    }
    let (atk, dmg, first_hit_extra, defl, _) = build_smite_deltas(
        req.paladin_level,
        req.cha_mod,
        req.target_is_double_damage_type,
    );
    Ok(Pf1SmiteEvilOutcome {
        mark_applied: true,
        target_was_evil: true,
        attack_bonus: atk,
        damage_bonus: dmg,
        first_hit_extra_damage: first_hit_extra,
        deflection_ac_bonus: defl,
        bypass_dr: true,
        remaining_uses,
    })
}

/// Execute PF1 Paladin 11 *Mark of Justice* (Standard action, spends 2 Smite Evil uses,
/// projects independent `(ally, "mark_of_justice", target)` marks for `10 * paladin_level` rounds).
pub fn apply_mark_of_justice(
    ledger: &mut EncounterLedger,
    req: &MarkOfJusticeRequest,
) -> EngineResult<MarkOfJusticeOutcome> {
    if req.paladin_level < 11 {
        return Err(EngineError::rule_failure(
            "Mark of Justice requires Paladin level 11",
        ));
    }
    if req.paladin == req.target {
        return Err(EngineError::invalid_input(
            "Mark of Justice requires a distinct target actor",
        ));
    }
    let duration_rounds = req
        .paladin_level
        .checked_mul(10)
        .ok_or_else(|| EngineError::overflow("Mark of Justice duration overflow"))?;
    let max_uses = pf1_smite_evil_daily_uses(req.paladin_level);
    let mut spec = MechanismSpec::new(
        "pf1_paladin_mark_of_justice",
        "Mark of Justice",
        ActionEconomyCost::Standard,
    );
    spec.atoms.push(MechanismAtom::Pool(PoolSpec {
        pool_id: PoolId::new(POOL_PALADIN_SMITE_EVIL),
        max_charges: max_uses,
        spend_cost: 2,
        cadence: PoolResetCadence::Daily,
        kind: PoolKind::DiscreteUses,
        clamp_to_remaining: false,
    }));
    let (_, _, _, _, deltas) = build_smite_deltas(
        req.paladin_level,
        req.cha_mod,
        req.target_is_double_damage_type,
    );
    if req.target_is_evil {
        spec.atoms
            .push(MechanismAtom::RelationalMark(RelationalMarkSpec {
                kind: MARK_KIND_MARK_OF_JUSTICE.to_string(),
                duration_rounds: Some(duration_rounds),
                max_targets_per_source: 1,
                replace_oldest_on_exceed: true,
                bypass_dr: true,
                channel_deltas: deltas.clone(),
                target_cooldown_hours: None,
            }));
    }

    let step = MechanismVm::start(
        ledger,
        VmInvokeRequest {
            actor: req.paladin.clone(),
            spec,
            open_riders: Vec::new(),
            owned_features: BTreeSet::new(),
            flex_catalog: Vec::new(),
            params: InvocationParams {
                target: Some(req.target.clone()),
                ..InvocationParams::default()
            },
        },
    )?;
    let mut staged = match step {
        VmStep::Complete(out) => out.ledger,
        VmStep::AwaitRoll { .. } => {
            return Err(EngineError::rule_failure(
                "Mark of Justice activation must complete without pending dice",
            ))
        }
    };

    let mut empowered_actors = Vec::new();
    if req.target_is_evil {
        empowered_actors.push(req.paladin.clone());
        for ally in &req.allies {
            if ally == &req.target || empowered_actors.contains(ally) {
                continue;
            }
            staged
                .apply_relational_mark(pcgen_core::encounter_ledger::ApplyMarkRequest {
                    source: ally.clone(),
                    kind: MARK_KIND_MARK_OF_JUSTICE.to_string(),
                    target: req.target.clone(),
                    mechanism_id: MechanismId::new("pf1_paladin_mark_of_justice"),
                    duration_rounds: Some(duration_rounds),
                    max_targets_per_source: 0,
                    replace_oldest_on_exceed: false,
                    bypass_dr: true,
                    channel_deltas: deltas.clone(),
                    target_cooldown_hours: None,
                })
                .map_err(|err| EngineError::rule_failure(err.to_string()))?;
            empowered_actors.push(ally.clone());
        }
    }

    *ledger = staged;
    let pool_key = pcgen_core::encounter_ledger::PoolKey::new(
        req.paladin.clone(),
        PoolId::new(POOL_PALADIN_SMITE_EVIL),
    );
    let remaining_uses = ledger.pools.get(&pool_key).map_or(0, |p| p.remaining());
    Ok(MarkOfJusticeOutcome {
        mark_applied: req.target_is_evil,
        duration_rounds: if req.target_is_evil {
            duration_rounds
        } else {
            0
        },
        empowered_actors,
        remaining_uses,
    })
}

fn active_mark<'a>(
    ledger: &'a EncounterLedger,
    source: &ActorId,
    kind: &str,
    target: &ActorId,
) -> Option<&'a RelationalMarkState> {
    let key = RelationalMarkKey::new(source.clone(), kind.to_string(), target.clone());
    ledger
        .relational_marks
        .get(&key)
        .filter(|m| m.active && m.expires_round.is_none_or(|exp| exp > ledger.clock.round))
}

fn mark_delta_for_channel(mark: &RelationalMarkState, channel: &str) -> i32 {
    mark.channel_deltas
        .iter()
        .filter(|d| d.channel.as_str() == channel)
        .map(|d| d.amount)
        .sum()
}

/// Evaluate active Smite Evil / Mark of Justice combat bonuses for `(attacker, target)`
/// and compute exact typed `BonusType::Deflection` AC competition via `max` against
/// existing Deflection bonuses (e.g. *Ring of Protection +2*).
pub fn evaluate_smite_combat_bonus(
    ledger: &EncounterLedger,
    attacker: &ActorId,
    target: &ActorId,
    first_hit: bool,
    existing_deflection_modifiers: &[ChannelModifier],
) -> SmiteCombatEvaluation {
    let baseline = ChannelSnapshot::evaluate(
        ChannelId::new(CHANNEL_SMITE_DEFLECTION),
        0,
        existing_deflection_modifiers,
        &[],
    );
    let baseline_deflection = baseline.total;

    let smite = active_mark(ledger, attacker, MARK_KIND_SMITE_EVIL, target);
    let justice = active_mark(ledger, attacker, MARK_KIND_MARK_OF_JUSTICE, target);
    let (source_kind, chosen) = match (smite, justice) {
        (Some(s), Some(j)) => {
            let s_score = mark_delta_for_channel(s, CHANNEL_SMITE_DAMAGE)
                .saturating_add(mark_delta_for_channel(s, CHANNEL_SMITE_ATTACK));
            let j_score = mark_delta_for_channel(j, CHANNEL_SMITE_DAMAGE)
                .saturating_add(mark_delta_for_channel(j, CHANNEL_SMITE_ATTACK));
            if j_score > s_score {
                (Some(MARK_KIND_MARK_OF_JUSTICE.to_string()), Some(j))
            } else {
                (Some(MARK_KIND_SMITE_EVIL.to_string()), Some(s))
            }
        }
        (Some(s), None) => (Some(MARK_KIND_SMITE_EVIL.to_string()), Some(s)),
        (None, Some(j)) => (Some(MARK_KIND_MARK_OF_JUSTICE.to_string()), Some(j)),
        (None, None) => (None, None),
    };

    let Some(mark) = chosen else {
        return SmiteCombatEvaluation {
            active: false,
            source_kind: None,
            attack_bonus: 0,
            damage_bonus: 0,
            bypass_dr: false,
            smite_deflection_raw: 0,
            effective_deflection_ac: baseline_deflection,
            incremental_deflection_over_existing: 0,
        };
    };

    let attack_bonus = mark_delta_for_channel(mark, CHANNEL_SMITE_ATTACK);
    let base_damage = mark_delta_for_channel(mark, CHANNEL_SMITE_DAMAGE);
    let first_hit_bonus = if first_hit {
        mark_delta_for_channel(mark, CHANNEL_SMITE_FIRST_HIT_BONUS)
    } else {
        0
    };
    let smite_deflection_raw = mark_delta_for_channel(mark, CHANNEL_SMITE_DEFLECTION);

    let mut combined_mods = existing_deflection_modifiers.to_vec();
    if smite_deflection_raw > 0 {
        combined_mods.push(ChannelModifier::new(
            format!("smite:{attacker}:{target}"),
            "Smite Evil CHA Deflection",
            BonusType::Deflection,
            smite_deflection_raw,
        ));
    }
    let with_smite = ChannelSnapshot::evaluate(
        ChannelId::new(CHANNEL_SMITE_DEFLECTION),
        0,
        &combined_mods,
        &[],
    );

    SmiteCombatEvaluation {
        active: true,
        source_kind,
        attack_bonus,
        damage_bonus: base_damage.saturating_add(first_hit_bonus),
        bypass_dr: mark.bypass_dr,
        smite_deflection_raw,
        effective_deflection_ac: with_smite.total,
        incremental_deflection_over_existing: with_smite.total.saturating_sub(baseline_deflection),
    }
}

struct ResolvedHexPayload {
    duration_rounds: u32,
    penalty_amount: i32,
    deltas: Vec<ChannelDelta>,
    extra_conditions: Vec<ConditionId>,
}

fn resolve_hex_payload(req: &WitchHexRequest, target_saved: bool) -> ResolvedHexPayload {
    match req.hex {
        WitchHexKind::EvilEye { facet } => {
            let penalty = if req.witch_level >= 8 { -4 } else { -2 };
            let rounds = if target_saved {
                1
            } else {
                3u32.saturating_add(req.int_mod.max(0) as u32)
            };
            ResolvedHexPayload {
                duration_rounds: rounds,
                penalty_amount: penalty,
                deltas: vec![ChannelDelta::new(facet.channel_id(), "penalty", penalty)],
                extra_conditions: Vec::new(),
            }
        }
        WitchHexKind::Misfortune => {
            let rounds = if target_saved {
                0
            } else if req.witch_level >= 16 {
                3
            } else if req.witch_level >= 8 {
                2
            } else {
                1
            };
            ResolvedHexPayload {
                duration_rounds: rounds,
                penalty_amount: 0,
                deltas: Vec::new(),
                extra_conditions: Vec::new(),
            }
        }
        WitchHexKind::Slumber => {
            if target_saved {
                ResolvedHexPayload {
                    duration_rounds: 0,
                    penalty_amount: 0,
                    deltas: Vec::new(),
                    extra_conditions: Vec::new(),
                }
            } else {
                ResolvedHexPayload {
                    duration_rounds: req.witch_level,
                    penalty_amount: 0,
                    deltas: Vec::new(),
                    extra_conditions: vec![
                        ConditionId::new("asleep"),
                        ConditionId::new("helpless"),
                    ],
                }
            }
        }
    }
}

fn record_hex_lockout(
    ledger: &mut EncounterLedger,
    lockout_key: LockoutKey,
    lockout_expires_seconds: u64,
    reason: String,
) {
    ledger.cooldown_lockouts.insert(
        lockout_key,
        CooldownLockout {
            started_seconds: ledger.clock.elapsed_seconds,
            expires_seconds: lockout_expires_seconds,
            reason,
        },
    );
}

/// Apply a Witch Hex (*Evil Eye*, *Misfortune*, or *Slumber*) with per-`(Source, Kind, Target)`
/// 24-hour lockout in `EncounterLedger.cooldown_lockouts`.
pub fn apply_witch_hex(
    ledger: &mut EncounterLedger,
    req: &WitchHexRequest,
) -> EngineResult<WitchHexOutcome> {
    if req.witch_level == 0 {
        return Err(EngineError::rule_failure(
            "Witch hex requires at least 1 Witch level",
        ));
    }
    if !(1..=20).contains(&req.target_will_die) {
        return Err(EngineError::invalid_input(
            "Supply a valid target Will saving throw d20 (1..=20)",
        ));
    }

    let kind = req.hex.mark_kind();
    let lockout_key = LockoutKey::per_target(req.witch.clone(), kind, req.target.clone());
    if let Some(active) = ledger.active_lockout(&lockout_key) {
        return Err(EngineError::rule_failure(format!(
            "Target '{}' is immune to '{}' from '{}' until second {} (24h hex lockout)",
            req.target, kind, req.witch, active.expires_seconds
        )));
    }

    let save_dc = 10i32
        .saturating_add((req.witch_level / 2) as i32)
        .saturating_add(req.int_mod);
    let lockout_secs = u64::from(WITCH_HEX_LOCKOUT_HOURS)
        .checked_mul(SECONDS_PER_HOUR)
        .ok_or_else(|| EngineError::overflow("Hex lockout duration overflow"))?;
    let lockout_expires_seconds = ledger
        .clock
        .elapsed_seconds
        .checked_add(lockout_secs)
        .ok_or_else(|| EngineError::overflow("Hex lockout expiry overflow"))?;

    let is_immune = match req.hex {
        WitchHexKind::EvilEye { .. } => req.target_mind_affecting_immune,
        WitchHexKind::Misfortune => false,
        WitchHexKind::Slumber => req.target_mind_affecting_immune || req.target_sleep_immune,
    };
    if is_immune {
        record_hex_lockout(
            ledger,
            lockout_key,
            lockout_expires_seconds,
            format!("{kind} immunity lockout (24h)"),
        );
        return Ok(WitchHexOutcome {
            save_dc,
            target_saved: false,
            immune: true,
            mark_applied: false,
            duration_rounds: 0,
            penalty_amount: 0,
            lockout_expires_seconds,
            cackle_extendable: req.hex.is_cackle_extendable(),
        });
    }

    let save_total = (req.target_will_die as i32).saturating_add(req.target_will_bonus);
    let target_saved =
        req.target_will_die == 20 || (req.target_will_die != 1 && save_total >= save_dc);
    let payload = resolve_hex_payload(req, target_saved);

    if payload.duration_rounds == 0 {
        record_hex_lockout(
            ledger,
            lockout_key,
            lockout_expires_seconds,
            format!("{kind} saved lockout (24h)"),
        );
        return Ok(WitchHexOutcome {
            save_dc,
            target_saved,
            immune: false,
            mark_applied: false,
            duration_rounds: 0,
            penalty_amount: 0,
            lockout_expires_seconds,
            cackle_extendable: req.hex.is_cackle_extendable(),
        });
    }

    let mut spec = MechanismSpec::new(
        format!("witch_{kind}"),
        format!("Witch Hex: {kind}"),
        ActionEconomyCost::Standard,
    );
    spec.atoms
        .push(MechanismAtom::RelationalMark(RelationalMarkSpec {
            kind: kind.to_string(),
            duration_rounds: Some(payload.duration_rounds),
            max_targets_per_source: 0,
            replace_oldest_on_exceed: false,
            bypass_dr: false,
            channel_deltas: payload.deltas,
            target_cooldown_hours: Some(WITCH_HEX_LOCKOUT_HOURS),
        }));
    for cond in payload.extra_conditions {
        spec.atoms
            .push(MechanismAtom::ConditionEffect(ConditionEffectSpec {
                operation: ConditionOperation::Apply {
                    condition: cond,
                    duration_rounds: Some(payload.duration_rounds),
                    source: "Slumber Hex".to_string(),
                    stack_escalation: None,
                },
                applies_to_target: true,
            }));
    }

    let step = MechanismVm::start(
        ledger,
        VmInvokeRequest {
            actor: req.witch.clone(),
            spec,
            open_riders: Vec::new(),
            owned_features: BTreeSet::new(),
            flex_catalog: Vec::new(),
            params: InvocationParams {
                target: Some(req.target.clone()),
                ..InvocationParams::default()
            },
        },
    )?;
    match step {
        VmStep::Complete(out) => {
            *ledger = out.ledger;
        }
        VmStep::AwaitRoll { .. } => {
            return Err(EngineError::rule_failure(
                "Witch hex resolution must complete without extra pending dice",
            ))
        }
    }

    Ok(WitchHexOutcome {
        save_dc,
        target_saved,
        immune: false,
        mark_applied: true,
        duration_rounds: payload.duration_rounds,
        penalty_amount: payload.penalty_amount,
        lockout_expires_seconds,
        cackle_extendable: req.hex.is_cackle_extendable(),
    })
}

/// Move-action Witch *Cackle*: extends every active cackle-eligible hex mark (`Evil Eye`,
/// `Misfortune`, `Fortune`, `Agony`, `Charm`) owned by `witch` on `targets_within_30ft`
/// by `+1` round. Never extends *Slumber*, expired marks, or another Witch's hexes.
pub fn cackle_extend_hexes(
    ledger: &mut EncounterLedger,
    witch: &ActorId,
    targets_within_30ft: &BTreeSet<ActorId>,
) -> EngineResult<CackleOutcome> {
    let now_round = ledger.clock.round;
    let candidate_keys: Vec<RelationalMarkKey> = ledger
        .relational_marks
        .iter()
        .filter(|(k, m)| {
            k.source == *witch
                && targets_within_30ft.contains(&k.target)
                && m.active
                && m.expires_round.is_some_and(|exp| exp > now_round)
        })
        .map(|(k, _)| k.clone())
        .collect();

    let mut extended_marks = Vec::new();
    let mut skipped_ineligible_marks = Vec::new();

    for key in candidate_keys {
        if is_cackle_eligible_kind(&key.kind) {
            let new_exp = ledger
                .extend_relational_mark(&key, 1)
                .map_err(|err| EngineError::rule_failure(err.to_string()))?;
            extended_marks.push((key, new_exp));
        } else {
            skipped_ineligible_marks.push(key);
        }
    }

    Ok(CackleOutcome {
        action_cost: ActionEconomyCost::Move,
        extended_marks,
        skipped_ineligible_marks,
    })
}

/// Project active Witch *Misfortune* / *Fortune* marks affecting `actor` into a Stage-1
/// [`PreRollPoolConfig`] for the 4-hook roll pipeline (`RollTwiceTakeLowest` / `RollTwiceTakeHighest`).
pub fn pre_roll_pool_for_actor(ledger: &EncounterLedger, actor: &ActorId) -> PreRollPoolConfig {
    let now_round = ledger.clock.round;
    let mut policies = Vec::new();
    for (key, mark) in &ledger.relational_marks {
        if key.target != *actor
            || !mark.active
            || mark.expires_round.is_some_and(|exp| exp <= now_round)
        {
            continue;
        }
        if key.kind == MARK_KIND_HEX_MISFORTUNE {
            policies.push(RollPoolPolicy::RollTwiceTakeLowest);
        } else if key.kind == MARK_KIND_HEX_FORTUNE {
            policies.push(RollPoolPolicy::RollTwiceTakeHighest);
        }
    }
    PreRollPoolConfig { policies }
}

/// Query active *Evil Eye* penalty on `actor` for a specific [`EvilEyeFacet`].
/// Multiple Evil Eye marks targeting the same facet take the worst penalty (no stacking).
pub fn active_evil_eye_penalty(
    ledger: &EncounterLedger,
    actor: &ActorId,
    facet: EvilEyeFacet,
) -> i32 {
    let now_round = ledger.clock.round;
    let channel = facet.channel_id();
    ledger
        .relational_marks
        .iter()
        .filter(|(k, m)| {
            k.target == *actor
                && k.kind == MARK_KIND_HEX_EVIL_EYE
                && m.active
                && m.expires_round.is_some_and(|exp| exp > now_round)
        })
        .map(|(_, m)| mark_delta_for_channel(m, channel))
        .min()
        .unwrap_or(0)
}

/// Query active Smite Evil / Mark of Justice relational mark for `("self", target)`
/// inside `draft.encounter_ledger`, used by the weapon combat pipeline.
pub(crate) fn draft_active_smite_against(
    draft: &CharacterDraft,
    target: &str,
) -> SmiteCombatEvaluation {
    evaluate_smite_combat_bonus(
        &draft.encounter_ledger,
        &ActorId::new("self"),
        &ActorId::new(target),
        false,
        &[],
    )
}

impl Engine {
    /// Declare PF1 *Smite Evil* on `ledger` via `(Source, Kind, Target)` `RelationalMark`.
    pub fn apply_pf1_smite_evil(
        &self,
        ledger: &mut EncounterLedger,
        req: &Pf1SmiteEvilRequest,
    ) -> EngineResult<Pf1SmiteEvilOutcome> {
        apply_pf1_smite_evil(ledger, req)
    }

    /// Invoke PF1 Paladin 11 *Mark of Justice* on `ledger`.
    pub fn apply_mark_of_justice(
        &self,
        ledger: &mut EncounterLedger,
        req: &MarkOfJusticeRequest,
    ) -> EngineResult<MarkOfJusticeOutcome> {
        apply_mark_of_justice(ledger, req)
    }

    /// Evaluate active Smite Evil / Mark of Justice bonuses & Deflection AC `max` competition.
    pub fn evaluate_smite_combat_bonus(
        &self,
        ledger: &EncounterLedger,
        attacker: &ActorId,
        target: &ActorId,
        first_hit: bool,
        existing_deflection_modifiers: &[ChannelModifier],
    ) -> SmiteCombatEvaluation {
        evaluate_smite_combat_bonus(
            ledger,
            attacker,
            target,
            first_hit,
            existing_deflection_modifiers,
        )
    }

    /// Invoke a Witch Hex (*Evil Eye*, *Misfortune*, or *Slumber*) with 24h per-`(Source, Kind, Target)` lockout.
    pub fn apply_witch_hex(
        &self,
        ledger: &mut EncounterLedger,
        req: &WitchHexRequest,
    ) -> EngineResult<WitchHexOutcome> {
        apply_witch_hex(ledger, req)
    }

    /// Execute Witch Move-action *Cackle* extending eligible active hexes within 30 feet by `+1` round.
    pub fn cackle_extend_hexes(
        &self,
        ledger: &mut EncounterLedger,
        witch: &ActorId,
        targets_within_30ft: &BTreeSet<ActorId>,
    ) -> EngineResult<CackleOutcome> {
        cackle_extend_hexes(ledger, witch, targets_within_30ft)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mechanism_vm::{RollAnswer, RollPipelineConfig, RollPipelineState, RollStep};
    use pcgen_core::weapon_modes::AttackDelivery;

    #[test]
    fn multi_paladin_smite_evil_zero_collision_and_cha_deflection_max_vs_ring() {
        let mut ledger = EncounterLedger::new();
        let paladin_a = ActorId::new("paladin_seelah");
        let paladin_b = ActorId::new("paladin_galfrey");
        let dragon = ActorId::new("ancient_red_dragon");
        let cultist = ActorId::new("evil_cultist");

        // Paladin A (L7, CHA +4) smites the Evil Dragon (Evil Dragon -> double first-hit damage!)
        let out_a = match apply_pf1_smite_evil(
            &mut ledger,
            &Pf1SmiteEvilRequest {
                paladin: paladin_a.clone(),
                target: dragon.clone(),
                paladin_level: 7,
                cha_mod: 4,
                target_is_evil: true,
                target_is_double_damage_type: true,
            },
        ) {
            Ok(v) => v,
            Err(err) => panic!("paladin A smite failed: {err}"),
        };
        assert!(out_a.mark_applied);
        assert_eq!(out_a.attack_bonus, 4);
        assert_eq!(out_a.damage_bonus, 7);
        assert_eq!(out_a.first_hit_extra_damage, 7);
        assert_eq!(out_a.deflection_ac_bonus, 4);
        assert!(out_a.bypass_dr);
        assert_eq!(out_a.remaining_uses, 2); // L7 PF1 = 3/day, spent 1

        // Paladin B (L5, CHA +1) ALSO smites the SAME Evil Dragon -> ZERO UniqueBuff collision!
        let out_b = match apply_pf1_smite_evil(
            &mut ledger,
            &Pf1SmiteEvilRequest {
                paladin: paladin_b.clone(),
                target: dragon.clone(),
                paladin_level: 5,
                cha_mod: 1,
                target_is_evil: true,
                target_is_double_damage_type: true,
            },
        ) {
            Ok(v) => v,
            Err(err) => panic!("paladin B smite failed: {err}"),
        };
        assert!(out_b.mark_applied);
        assert_eq!(ledger.relational_marks.len(), 2);

        // Ring of Protection +2 competes via `max` against Paladin CHA Deflection!
        let ring_of_protection_2 = vec![ChannelModifier::new(
            "item:ring_of_protection_2",
            "Ring of Protection +2",
            BonusType::Deflection,
            2,
        )];

        // Paladin A (CHA +4 vs Ring +2) => effective Deflection +4 (incremental +2, NOT +6!)
        let eval_a_first =
            evaluate_smite_combat_bonus(&ledger, &paladin_a, &dragon, true, &ring_of_protection_2);
        assert!(eval_a_first.active);
        assert_eq!(eval_a_first.attack_bonus, 4);
        assert_eq!(eval_a_first.damage_bonus, 14); // 7 + 7 first hit vs Evil Dragon
        assert!(eval_a_first.bypass_dr);
        assert_eq!(eval_a_first.effective_deflection_ac, 4);
        assert_eq!(eval_a_first.incremental_deflection_over_existing, 2);

        // Paladin B (CHA +1 vs Ring +2) => Ring wins via `max`, effective Deflection +2 (incremental 0!)
        let eval_b_subsequent =
            evaluate_smite_combat_bonus(&ledger, &paladin_b, &dragon, false, &ring_of_protection_2);
        assert!(eval_b_subsequent.active);
        assert_eq!(eval_b_subsequent.attack_bonus, 1);
        assert_eq!(eval_b_subsequent.damage_bonus, 5);
        assert!(eval_b_subsequent.bypass_dr);
        assert_eq!(eval_b_subsequent.effective_deflection_ac, 2);
        assert_eq!(eval_b_subsequent.incremental_deflection_over_existing, 0);

        // Paladin A switches Smite Evil to cultist (`max_targets_per_source: 1` replaces ONLY Paladin A's mark;
        // Paladin B's mark on dragon stays 100% active!).
        assert!(apply_pf1_smite_evil(
            &mut ledger,
            &Pf1SmiteEvilRequest {
                paladin: paladin_a.clone(),
                target: cultist.clone(),
                paladin_level: 7,
                cha_mod: 4,
                target_is_evil: true,
                target_is_double_damage_type: false,
            },
        )
        .is_ok());
        assert!(!evaluate_smite_combat_bonus(&ledger, &paladin_a, &dragon, false, &[]).active);
        assert!(evaluate_smite_combat_bonus(&ledger, &paladin_a, &cultist, false, &[]).active);
        assert!(evaluate_smite_combat_bonus(&ledger, &paladin_b, &dragon, false, &[]).active);
    }

    #[test]
    fn mark_of_justice_spends_two_uses_and_empowers_allies_independently() {
        let mut ledger = EncounterLedger::new();
        let paladin = ActorId::new("paladin_11");
        let fighter = ActorId::new("ally_fighter");
        let rogue = ActorId::new("ally_rogue");
        let balor = ActorId::new("balor_lord");

        let out = match apply_mark_of_justice(
            &mut ledger,
            &MarkOfJusticeRequest {
                paladin: paladin.clone(),
                target: balor.clone(),
                allies: vec![fighter.clone(), rogue.clone()],
                paladin_level: 11,
                cha_mod: 5,
                target_is_evil: true,
                target_is_double_damage_type: true,
            },
        ) {
            Ok(v) => v,
            Err(err) => panic!("mark of justice failed: {err}"),
        };
        assert!(out.mark_applied);
        assert_eq!(out.duration_rounds, 110); // 1 min/level = 10 rounds/level
        assert_eq!(out.remaining_uses, 2); // L11 PF1 = 4/day, spent 2
        assert_eq!(out.empowered_actors.len(), 3);

        let ring_2 = vec![ChannelModifier::new(
            "ring",
            "Ring of Protection +2",
            BonusType::Deflection,
            2,
        )];
        let fighter_eval = evaluate_smite_combat_bonus(&ledger, &fighter, &balor, true, &ring_2);
        assert!(fighter_eval.active);
        assert_eq!(fighter_eval.attack_bonus, 5);
        assert_eq!(fighter_eval.damage_bonus, 22); // 11 + 11 first hit vs Evil Outsider
        assert!(fighter_eval.bypass_dr);
        assert_eq!(fighter_eval.effective_deflection_ac, 5);
        assert_eq!(fighter_eval.incremental_deflection_over_existing, 3);
    }

    fn hex_req(
        witch: &ActorId,
        target: &ActorId,
        witch_level: u32,
        int_mod: i32,
        hex: WitchHexKind,
        will_die: u32,
    ) -> WitchHexRequest {
        WitchHexRequest {
            witch: witch.clone(),
            target: target.clone(),
            witch_level,
            int_mod,
            hex,
            target_will_die: will_die,
            target_will_bonus: 2,
            target_mind_affecting_immune: false,
            target_sleep_immune: false,
        }
    }

    #[test]
    fn witch_hexes_enforce_per_source_kind_target_24h_lockout_and_cackle() {
        let mut ledger = EncounterLedger::new();
        let witch_a = ActorId::new("witch_ember");
        let witch_b = ActorId::new("witch_camellia");
        let ogre = ActorId::new("ogre_brute");
        let goblin = ActorId::new("goblin_scout");

        // 1. Evil Eye (L8 -> -4, DC 19): Ogre saves (18+2=20 >= 19) -> still lasts 1 round!
        let ee_saved = match apply_witch_hex(
            &mut ledger,
            &hex_req(
                &witch_a,
                &ogre,
                8,
                5,
                WitchHexKind::EvilEye {
                    facet: EvilEyeFacet::ArmorClass,
                },
                18,
            ),
        ) {
            Ok(v) => v,
            Err(err) => panic!("evil eye failed: {err}"),
        };
        assert_eq!(ee_saved.save_dc, 19);
        assert!(ee_saved.target_saved);
        assert!(ee_saved.mark_applied);
        assert_eq!(ee_saved.duration_rounds, 1);
        assert_eq!(ee_saved.penalty_amount, -4);
        assert_eq!(
            active_evil_eye_penalty(&ledger, &ogre, EvilEyeFacet::ArmorClass),
            -4
        );

        // 2. Witch A blocked from re-casting Evil Eye on Ogre for 24h, yet can cast Misfortune/Slumber
        //    on Ogre and Evil Eye on Goblin, while Witch B can cast Evil Eye on Ogre!
        assert!(apply_witch_hex(
            &mut ledger,
            &hex_req(
                &witch_a,
                &ogre,
                8,
                5,
                WitchHexKind::EvilEye {
                    facet: EvilEyeFacet::AttackRolls,
                },
                5,
            ),
        )
        .is_err());

        let misf = match apply_witch_hex(
            &mut ledger,
            &hex_req(&witch_a, &ogre, 8, 5, WitchHexKind::Misfortune, 4),
        ) {
            Ok(v) => v,
            Err(err) => panic!("misfortune failed: {err}"),
        };
        assert!(misf.mark_applied);
        assert_eq!(misf.duration_rounds, 2);

        let slumb = match apply_witch_hex(
            &mut ledger,
            &hex_req(&witch_a, &ogre, 8, 5, WitchHexKind::Slumber, 3),
        ) {
            Ok(v) => v,
            Err(err) => panic!("slumber failed: {err}"),
        };
        assert!(slumb.mark_applied);
        assert_eq!(slumb.duration_rounds, 8);
        assert!(!slumb.cackle_extendable);
        assert!(ledger.has_effective_condition(&ogre, &ConditionId::new("asleep")));

        assert!(apply_witch_hex(
            &mut ledger,
            &hex_req(
                &witch_b,
                &ogre,
                4,
                4,
                WitchHexKind::EvilEye {
                    facet: EvilEyeFacet::SavingThrows,
                },
                2,
            ),
        )
        .is_ok());
        assert!(apply_witch_hex(
            &mut ledger,
            &hex_req(
                &witch_a,
                &goblin,
                8,
                5,
                WitchHexKind::EvilEye {
                    facet: EvilEyeFacet::ArmorClass,
                },
                5,
            ),
        )
        .is_ok());

        // 3. Move-action Cackle extends Witch A's Evil Eye (1->2r) & Misfortune (2->3r), skips Slumber!
        let cackle =
            match cackle_extend_hexes(&mut ledger, &witch_a, &BTreeSet::from([ogre.clone()])) {
                Ok(v) => v,
                Err(err) => panic!("cackle failed: {err}"),
            };
        assert_eq!(cackle.action_cost, ActionEconomyCost::Move);
        assert_eq!(cackle.extended_marks.len(), 2);
        assert_eq!(cackle.skipped_ineligible_marks.len(), 1);
        assert_eq!(
            cackle.skipped_ineligible_marks[0].kind,
            MARK_KIND_HEX_SLUMBER
        );

        // Advance 1 round: Cackle kept saved Evil Eye alive!
        assert!(ledger.advance_rounds(1).is_ok());
        assert_eq!(
            active_evil_eye_penalty(&ledger, &ogre, EvilEyeFacet::ArmorClass),
            -4
        );

        // Advance 24 hours: lockout expires so Witch A can cast Evil Eye on Ogre again!
        assert!(ledger.advance_seconds(24 * SECONDS_PER_HOUR).is_ok());
        assert!(apply_witch_hex(
            &mut ledger,
            &hex_req(
                &witch_a,
                &ogre,
                8,
                5,
                WitchHexKind::EvilEye {
                    facet: EvilEyeFacet::ArmorClass,
                },
                5,
            ),
        )
        .is_ok());
    }

    #[test]
    fn witch_misfortune_projects_into_roll_pipeline_and_saved_hex_still_locks_out_24h() {
        let mut ledger = EncounterLedger::new();
        let witch = ActorId::new("witch_ember");
        let ogre = ActorId::new("ogre_brute");
        let goblin = ActorId::new("goblin_scout");

        assert!(apply_witch_hex(
            &mut ledger,
            &hex_req(&witch, &ogre, 8, 5, WitchHexKind::Misfortune, 4),
        )
        .is_ok());

        // Active Misfortune projects RollTwiceTakeLowest into the 4-hook RollPipeline!
        let pool_cfg = pre_roll_pool_for_actor(&ledger, &ogre);
        assert_eq!(
            pool_cfg.effective_policy(),
            RollPoolPolicy::RollTwiceTakeLowest
        );
        let mut pipe = RollPipelineState::new(RollPipelineConfig {
            label: "Ogre Greatclub Attack".to_string(),
            delivery: AttackDelivery::Melee,
            base_modifier: 7,
            target_dc: Some(18),
            crit_profile: None,
            stack_crit_doublers: false,
            pre_roll: pool_cfg,
            concealment: None,
            post_roll_interrupts: Vec::new(),
        });
        let req1 = match pipe.step(None) {
            Ok(RollStep::AwaitRoll(r)) => r,
            other => panic!("expected 2d20 misfortune roll request, got {other:?}"),
        };
        assert_eq!(req1.dice_count, 2);
        let roll_out = match pipe.step(Some(RollAnswer::new(req1.request_id, vec![17, 4]))) {
            Ok(RollStep::Resolved(o)) => o,
            other => panic!("expected resolved roll, got {other:?}"),
        };
        assert_eq!(roll_out.selected_natural, Some(4));
        assert!(!roll_out.hit);

        // Saved Misfortune on Goblin still records 24h lockout even with mark_applied == false!
        let saved_misf = match apply_witch_hex(
            &mut ledger,
            &hex_req(&witch, &goblin, 8, 5, WitchHexKind::Misfortune, 20),
        ) {
            Ok(v) => v,
            Err(err) => panic!("saved misfortune failed: {err}"),
        };
        assert!(saved_misf.target_saved);
        assert!(!saved_misf.mark_applied);
        assert!(apply_witch_hex(
            &mut ledger,
            &hex_req(&witch, &goblin, 8, 5, WitchHexKind::Misfortune, 2),
        )
        .is_err());
    }
}
