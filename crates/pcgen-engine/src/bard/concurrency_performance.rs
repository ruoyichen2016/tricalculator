//! `MechanismIR` + `ConcurrencySlot` lifecycle for 3.5e uses/day and PF1 rounds/day
//! Bardic Performances.
//!
//! Uses `ConcurrencySlot { group: "bardic_performance", weight: 1, on_replace: ReplacePolicy::SkipLinger }`
//! so swapping directly from one performance (e.g. *Inspire Courage*) to another
//! (e.g. *Inspire Greatness*) immediately suppresses *Lingering Performance*,
//! whereas ceasing a performance normally triggers its linger window (2 rounds in
//! PF1 with *Lingering Performance*, or 5/10 rounds in 3.5e).

use crate::{
    mechanism_vm::{
        evaluate_mechanism_card, InvocationParams, MechanismCard, MechanismEvalContext,
        MechanismVm, VmEvent, VmInvokeRequest, VmStep,
    },
    CharacterDraft, Engine, EngineError, EngineResult,
};
use pcgen_core::{
    encounter_ledger::{ClockInstanceKey, EncounterLedger, LedgerError, PoolKey},
    mechanisms::{
        ActionEconomyCost, ActorId, ChannelDelta, ClockSpec, ConcurrencyGroupId, ConcurrencySlot,
        HookTag, MechanismAtom, MechanismSpec, PoolId, PoolKind, PoolResetCadence, PoolSpec,
        ReplacePolicy, RiderHookSpec,
    },
    rule_lens::{ContestLens, RuleLens},
    CompiledRulePack,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Canonical concurrency group shared by all Bardic Performances and Skald Raging Songs.
pub const BARDIC_PERFORMANCE_GROUP: &str = "bardic_performance";
/// Open invoke hook emitted whenever a Bardic Performance begins.
pub const BARDIC_PERFORMANCE_HOOK: &str = "bardic_performance";
/// Daily rounds resource pool used by PF1 Bardic Performance.
pub const PF1_PERFORMANCE_ROUNDS_POOL: &str = "bardic_performance_rounds";
/// Daily discrete uses resource pool used by 3.5e Bardic Music.
pub const DND35_MUSIC_USES_POOL: &str = "bardic_music_uses";
/// PF1 *Lingering Performance* feat linger duration in rounds.
pub const PF1_LINGERING_PERFORMANCE_ROUNDS: u32 = 2;
/// 3.5e default post-cease linger duration (5 rounds = 30 seconds).
pub const DND35_DEFAULT_LINGER_ROUNDS: u32 = 5;
/// 3.5e *Lingering Song* feat linger duration (10 rounds = 60 seconds).
pub const DND35_LINGERING_SONG_ROUNDS: u32 = 10;

/// Rules edition governing Bardic Performance resource accounting and action economy.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BardicPerformanceEdition {
    /// D&D 3.5e: discrete uses/day (`bard_level + 4 * Extra Music`), 5-round base linger.
    Dnd35UsesPerDay,
    /// Pathfinder 1e: rounds/day (`4 + CHA + 2 * (level - 1) + 6 * Extra Performance`),
    /// scaling start action (`Standard -> Move -> Swift`), 2-round linger with feat.
    Pf1RoundsPerDay,
}

impl BardicPerformanceEdition {
    /// Derive the performance accounting edition from the character's effective [`RuleLens`].
    pub const fn from_rule_lens(lens: &RuleLens) -> Self {
        match lens.horizon.contest {
            ContestLens::Pf1CmbCmd => Self::Pf1RoundsPerDay,
            ContestLens::Dnd35Opposed => Self::Dnd35UsesPerDay,
        }
    }
}

/// Supported Bardic Performance varieties occupying the `"bardic_performance"` slot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BardicPerformanceKind {
    InspireCourage,
    InspireCompetence,
    InspireGreatness,
    InspireHeroics,
    Countersong,
    Fascinate,
    DirgeOfDoom,
    InspiredRage,
}

impl BardicPerformanceKind {
    /// Stable [`ClockSpec::clock_id`] used in `EncounterLedger.sustained_clocks`.
    pub const fn clock_id(self) -> &'static str {
        match self {
            Self::InspireCourage => "inspire_courage",
            Self::InspireCompetence => "inspire_competence",
            Self::InspireGreatness => "inspire_greatness",
            Self::InspireHeroics => "inspire_heroics",
            Self::Countersong => "countersong",
            Self::Fascinate => "fascinate",
            Self::DirgeOfDoom => "dirge_of_doom",
            Self::InspiredRage => "inspired_rage",
        }
    }

    /// Stable [`MechanismSpec::id`] for this performance.
    pub const fn mechanism_id(self) -> &'static str {
        match self {
            Self::InspireCourage => "bard:inspire_courage",
            Self::InspireCompetence => "bard:inspire_competence",
            Self::InspireGreatness => "bard:inspire_greatness",
            Self::InspireHeroics => "bard:inspire_heroics",
            Self::Countersong => "bard:countersong",
            Self::Fascinate => "bard:fascinate",
            Self::DirgeOfDoom => "bard:dirge_of_doom",
            Self::InspiredRage => "skald:inspired_rage",
        }
    }

    /// Human-readable tabletop display name.
    pub const fn display_name(self) -> &'static str {
        match self {
            Self::InspireCourage => "Inspire Courage",
            Self::InspireCompetence => "Inspire Competence",
            Self::InspireGreatness => "Inspire Greatness",
            Self::InspireHeroics => "Inspire Heroics",
            Self::Countersong => "Countersong",
            Self::Fascinate => "Fascinate",
            Self::DirgeOfDoom => "Dirge of Doom",
            Self::InspiredRage => "Inspired Rage",
        }
    }

    /// Minimum Bard/Skald progression level required to unlock this performance.
    pub const fn min_level(self) -> u32 {
        match self {
            Self::InspireCourage | Self::Countersong | Self::Fascinate | Self::InspiredRage => 1,
            Self::InspireCompetence => 3,
            Self::DirgeOfDoom => 8,
            Self::InspireGreatness => 9,
            Self::InspireHeroics => 15,
        }
    }

    /// All standard performance kinds in deterministic order.
    pub const fn all() -> &'static [Self] {
        &[
            Self::InspireCourage,
            Self::InspireCompetence,
            Self::InspireGreatness,
            Self::InspireHeroics,
            Self::Countersong,
            Self::Fascinate,
            Self::DirgeOfDoom,
            Self::InspiredRage,
        ]
    }

    /// Reverse-lookup a performance kind from its `clock_id`.
    pub fn from_clock_id(clock_id: &str) -> Option<Self> {
        Self::all()
            .iter()
            .copied()
            .find(|kind| kind.clock_id() == clock_id)
    }

    /// Edition-exact *Inspire Courage* morale/competence bonus by progression level.
    pub const fn inspire_courage_bonus(bard_level: u32, edition: BardicPerformanceEdition) -> i32 {
        match edition {
            BardicPerformanceEdition::Pf1RoundsPerDay => {
                if bard_level >= 17 {
                    4
                } else if bard_level >= 11 {
                    3
                } else if bard_level >= 5 {
                    2
                } else if bard_level >= 1 {
                    1
                } else {
                    0
                }
            }
            BardicPerformanceEdition::Dnd35UsesPerDay => {
                if bard_level >= 20 {
                    4
                } else if bard_level >= 14 {
                    3
                } else if bard_level >= 8 {
                    2
                } else if bard_level >= 1 {
                    1
                } else {
                    0
                }
            }
        }
    }

    /// Edition-exact *Inspire Competence* competence skill bonus by progression level.
    pub const fn inspire_competence_bonus(
        bard_level: u32,
        edition: BardicPerformanceEdition,
    ) -> i32 {
        if bard_level < 3 {
            return 0;
        }
        match edition {
            BardicPerformanceEdition::Pf1RoundsPerDay => {
                let raw = 2 + ((bard_level.saturating_sub(3)) / 4) as i32;
                if raw > 6 {
                    6
                } else {
                    raw
                }
            }
            BardicPerformanceEdition::Dnd35UsesPerDay => 2,
        }
    }

    /// Channel deltas granted to eligible listeners while this performance is active or lingering.
    pub fn granted_deltas(
        self,
        bard_level: u32,
        edition: BardicPerformanceEdition,
    ) -> Vec<ChannelDelta> {
        match self {
            Self::InspireCourage => {
                let bonus = Self::inspire_courage_bonus(bard_level, edition);
                if bonus <= 0 {
                    return Vec::new();
                }
                let atk_dmg_type = match edition {
                    BardicPerformanceEdition::Pf1RoundsPerDay => "competence",
                    BardicPerformanceEdition::Dnd35UsesPerDay => "morale",
                };
                vec![
                    ChannelDelta::new("combat.attack", atk_dmg_type, bonus),
                    ChannelDelta::new("combat.damage", atk_dmg_type, bonus),
                    ChannelDelta::new("save.charm_fear", "morale", bonus),
                ]
            }
            Self::InspireCompetence => {
                let bonus = Self::inspire_competence_bonus(bard_level, edition);
                if bonus <= 0 {
                    Vec::new()
                } else {
                    vec![ChannelDelta::new("skill.selected", "competence", bonus)]
                }
            }
            Self::InspireGreatness => {
                if bard_level < 9 {
                    Vec::new()
                } else {
                    vec![
                        ChannelDelta::new("combat.bonus_hd", "untyped", 2),
                        ChannelDelta::new("combat.attack", "competence", 2),
                        ChannelDelta::new("save.fort", "competence", 1),
                    ]
                }
            }
            Self::InspireHeroics => {
                if bard_level < 15 {
                    Vec::new()
                } else {
                    vec![
                        ChannelDelta::new("save.all", "morale", 4),
                        ChannelDelta::new("ac.dodge", "dodge", 4),
                    ]
                }
            }
            Self::InspiredRage => {
                let stat_bonus = if bard_level >= 16 {
                    6
                } else if bard_level >= 8 {
                    4
                } else if bard_level >= 1 {
                    2
                } else {
                    0
                };
                let will_bonus = if bard_level == 0 {
                    0
                } else {
                    1 + (bard_level / 4) as i32
                };
                if stat_bonus == 0 {
                    Vec::new()
                } else {
                    vec![
                        ChannelDelta::new("stat.str", "morale", stat_bonus),
                        ChannelDelta::new("stat.con", "morale", stat_bonus),
                        ChannelDelta::new("save.will", "morale", will_bonus),
                        ChannelDelta::new("ac.total", "penalty", -1),
                    ]
                }
            }
            Self::Countersong | Self::Fascinate | Self::DirgeOfDoom => Vec::new(),
        }
    }
}

/// Performer capability profile driving Bardic Performance `MechanismSpec` generation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BardicPerformanceProfile {
    pub edition: BardicPerformanceEdition,
    pub bard_level: u32,
    pub charisma_modifier: i32,
    pub extra_performance_feats: u32,
    pub devoted_performer_paladin_levels: u32,
    pub has_lingering_feat: bool,
}

impl BardicPerformanceProfile {
    /// Daily pool capacity: PF1 `4 + CHA + 2 * (L - 1) + 6 * Extra Performance`, or
    /// 3.5e `L + Devoted Performer Paladin levels + 4 * Extra Music`.
    pub fn max_daily_charges(&self) -> u32 {
        if self.bard_level == 0 {
            return 0;
        }
        match self.edition {
            BardicPerformanceEdition::Pf1RoundsPerDay => {
                let base = 4i64
                    .saturating_add(i64::from(self.charisma_modifier))
                    .saturating_add(i64::from(self.bard_level.saturating_sub(1)).saturating_mul(2))
                    .saturating_add(i64::from(self.extra_performance_feats).saturating_mul(6));
                u32::try_from(base.max(0)).unwrap_or(u32::MAX)
            }
            BardicPerformanceEdition::Dnd35UsesPerDay => self
                .bard_level
                .saturating_add(self.devoted_performer_paladin_levels)
                .saturating_add(self.extra_performance_feats.saturating_mul(4)),
        }
    }

    /// Action economy cost to initiate a performance (PF1 scales Standard -> Move -> Swift).
    pub const fn start_action_cost(&self) -> ActionEconomyCost {
        match self.edition {
            BardicPerformanceEdition::Pf1RoundsPerDay => {
                if self.bard_level >= 13 {
                    ActionEconomyCost::Swift
                } else if self.bard_level >= 7 {
                    ActionEconomyCost::Move
                } else {
                    ActionEconomyCost::Standard
                }
            }
            BardicPerformanceEdition::Dnd35UsesPerDay => ActionEconomyCost::Standard,
        }
    }

    /// Number of rounds a normally-ceased performance lingers.
    pub const fn linger_rounds(&self) -> u32 {
        match self.edition {
            BardicPerformanceEdition::Pf1RoundsPerDay => {
                if self.has_lingering_feat {
                    PF1_LINGERING_PERFORMANCE_ROUNDS
                } else {
                    0
                }
            }
            BardicPerformanceEdition::Dnd35UsesPerDay => {
                if self.has_lingering_feat {
                    DND35_LINGERING_SONG_ROUNDS
                } else {
                    DND35_DEFAULT_LINGER_ROUNDS
                }
            }
        }
    }

    /// Canonical [`PoolId`] backing this edition's performance resource pool.
    pub fn pool_id(&self) -> PoolId {
        match self.edition {
            BardicPerformanceEdition::Pf1RoundsPerDay => PoolId::new(PF1_PERFORMANCE_ROUNDS_POOL),
            BardicPerformanceEdition::Dnd35UsesPerDay => PoolId::new(DND35_MUSIC_USES_POOL),
        }
    }
}

/// Outcome of starting (or radio-swapping into) a Bardic Performance through [`MechanismVm`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BardicPerformanceStartOutcome {
    pub ledger: EncounterLedger,
    pub clock_id: String,
    pub evicted_clocks: Vec<String>,
    pub cancelled_lingers: Vec<String>,
    pub triggered_riders: Vec<String>,
    pub pool_spent: u32,
}

/// Outcome of ceasing an active Bardic Performance normally (`NormalCease` linger trigger).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BardicPerformanceCeaseOutcome {
    pub ledger: EncounterLedger,
    pub clock_id: String,
    pub lingering_until_round: Option<u64>,
    pub linger_rounds_applied: u32,
}

/// Outcome of advancing one round of PF1 performance upkeep (or 3.5e no-cost continuation).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BardicPerformanceUpkeepOutcome {
    pub ledger: EncounterLedger,
    pub maintained: bool,
    pub remaining_charges: u32,
    pub lingering_until_round: Option<u64>,
}

/// Projected status of one active or lingering Bardic Performance for an actor.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BardicPerformanceStatus {
    pub kind: BardicPerformanceKind,
    pub active: bool,
    pub lingering_until_round: Option<u64>,
    pub deltas: Vec<ChannelDelta>,
}

/// Compile a declarative 9-atom [`MechanismSpec`] for `kind` under `profile`.
///
/// Every performance occupies `ConcurrencySlot { group: "bardic_performance", weight: 1,
/// on_replace: ReplacePolicy::SkipLinger }` so swapping directly to another song suppresses
/// lingering on the displaced song while ceasing normally preserves its linger window.
pub fn build_bardic_performance_spec(
    kind: BardicPerformanceKind,
    profile: &BardicPerformanceProfile,
) -> MechanismSpec {
    let pool_id = profile.pool_id();
    let (pool_kind, upkeep_pool, upkeep_cost) = match profile.edition {
        BardicPerformanceEdition::Pf1RoundsPerDay => {
            (PoolKind::RoundPool, Some(pool_id.clone()), 1)
        }
        BardicPerformanceEdition::Dnd35UsesPerDay => (PoolKind::DiscreteUses, None, 0),
    };

    let mut spec = MechanismSpec::new(
        kind.mechanism_id(),
        kind.display_name(),
        profile.start_action_cost(),
    );
    spec.description = match profile.edition {
        BardicPerformanceEdition::Pf1RoundsPerDay => format!(
            "PF1 Bardic Performance ({}, {} rounds/day, linger {} rounds on normal cease; swapping skips linger)",
            kind.display_name(),
            profile.max_daily_charges(),
            profile.linger_rounds()
        ),
        BardicPerformanceEdition::Dnd35UsesPerDay => format!(
            "3.5e Bardic Music ({}, {} uses/day, linger {} rounds on normal cease; swapping skips linger)",
            kind.display_name(),
            profile.max_daily_charges(),
            profile.linger_rounds()
        ),
    };
    spec.emits_invoke_hooks
        .push(HookTag::new(BARDIC_PERFORMANCE_HOOK));
    spec.atoms.push(MechanismAtom::Pool(PoolSpec {
        pool_id,
        max_charges: profile.max_daily_charges(),
        spend_cost: 1,
        cadence: PoolResetCadence::Daily,
        kind: pool_kind,
        clamp_to_remaining: false,
    }));
    spec.atoms.push(MechanismAtom::Clock(ClockSpec {
        clock_id: kind.clock_id().to_string(),
        display_name: kind.display_name().to_string(),
        max_duration_rounds: None,
        upkeep_pool,
        upkeep_cost_per_round: upkeep_cost,
        linger_rounds: profile.linger_rounds(),
        concurrency: Some(ConcurrencySlot::new(
            BARDIC_PERFORMANCE_GROUP,
            1,
            ReplacePolicy::SkipLinger,
        )),
        on_cease_conditions: Vec::new(),
    }));
    spec
}

/// Start (or radio-swap into) `kind` on `ledger` via [`MechanismVm::start`].
///
/// Direct swapping from an active performance uses `ReplacePolicy::SkipLinger` (no linger
/// rounds on the displaced song). Any previously lingering song in `"bardic_performance"`
/// also ends immediately as required by PF1 *Lingering Performance*.
pub fn start_bardic_performance(
    ledger: &EncounterLedger,
    actor: &ActorId,
    kind: BardicPerformanceKind,
    profile: &BardicPerformanceProfile,
    open_riders: &[RiderHookSpec],
    owned_features: &BTreeSet<String>,
) -> EngineResult<BardicPerformanceStartOutcome> {
    if profile.bard_level < kind.min_level() {
        return Err(EngineError::rule_failure(format!(
            "{} requires Bard/Skald progression level {}",
            kind.display_name(),
            kind.min_level()
        )));
    }
    if profile.max_daily_charges() == 0 {
        return Err(EngineError::rule_failure(
            "No daily Bardic Performance pool is available",
        ));
    }

    let spec = build_bardic_performance_spec(kind, profile);
    let step = MechanismVm::start(
        ledger,
        VmInvokeRequest {
            actor: actor.clone(),
            spec,
            open_riders: open_riders.to_vec(),
            owned_features: owned_features.clone(),
            flex_catalog: Vec::new(),
            params: InvocationParams::default(),
        },
    )?;

    let mut outcome = match step {
        VmStep::Complete(done) => *done,
        VmStep::AwaitRoll { request, .. } => {
            return Err(EngineError::rule_failure(format!(
                "Unexpected roll pause '{}' while starting Bardic Performance",
                request.request_id
            )));
        }
    };

    // Starting any new performance immediately ends any lingering performance in the same group.
    let target_group = ConcurrencyGroupId::new(BARDIC_PERFORMANCE_GROUP);
    let new_clock_id = kind.clock_id();
    let mut cancelled_lingers = Vec::new();
    for (key, state) in &mut outcome.ledger.sustained_clocks {
        if &key.actor == actor
            && key.clock_id != new_clock_id
            && state
                .concurrency
                .as_ref()
                .is_some_and(|slot| slot.group == target_group)
            && state.lingering_until_round.is_some()
        {
            state.lingering_until_round = None;
            cancelled_lingers.push(key.clock_id.clone());
        }
    }

    // Deactivate any projected aura whose owning performance clock was evicted or cancelled.
    for evicted in outcome
        .evicted_occupants
        .iter()
        .filter_map(|id| id.strip_prefix("clock:"))
        .chain(cancelled_lingers.iter().map(String::as_str))
    {
        deactivate_performance_aura(&mut outcome.ledger, actor, evicted);
    }

    let pool_spent = outcome
        .events
        .iter()
        .find_map(|ev| match ev {
            VmEvent::PoolSpent { amount, .. } => Some(*amount),
            _ => None,
        })
        .unwrap_or(0);

    Ok(BardicPerformanceStartOutcome {
        ledger: outcome.ledger,
        clock_id: new_clock_id.to_string(),
        evicted_clocks: outcome.evicted_occupants,
        cancelled_lingers,
        triggered_riders: outcome.triggered_riders,
        pool_spent,
    })
}

/// Cease an active Bardic Performance normally, triggering `linger_rounds` when configured
/// (e.g. 2 rounds under PF1 *Lingering Performance*).
pub fn cease_bardic_performance(
    ledger: &EncounterLedger,
    actor: &ActorId,
    kind: BardicPerformanceKind,
) -> EngineResult<BardicPerformanceCeaseOutcome> {
    let clock_id = kind.clock_id();
    let key = ClockInstanceKey::new(actor.clone(), clock_id);
    let Some(existing) = ledger.sustained_clocks.get(&key) else {
        return Err(EngineError::rule_failure(format!(
            "No active '{}' performance to cease",
            kind.display_name()
        )));
    };
    if !existing.active {
        return Err(EngineError::rule_failure(format!(
            "Performance '{}' is not currently active",
            kind.display_name()
        )));
    }
    let linger_rounds_applied = existing.linger_rounds;
    let mut updated = ledger.clone();
    updated
        .cease_clock(actor, clock_id)
        .map_err(map_ledger_error)?;
    let lingering_until_round = updated
        .sustained_clocks
        .get(&key)
        .and_then(|state| state.lingering_until_round);
    if lingering_until_round.is_none() {
        deactivate_performance_aura(&mut updated, actor, clock_id);
    }

    Ok(BardicPerformanceCeaseOutcome {
        ledger: updated,
        clock_id: clock_id.to_string(),
        lingering_until_round,
        linger_rounds_applied,
    })
}

/// Pay 1 round of upkeep for an active PF1 Bardic Performance (or continue free in 3.5e).
///
/// If a PF1 Bard has 0 rounds remaining, the performance ceases normally and still triggers
/// *Lingering Performance* if owned.
pub fn maintain_bardic_performance_round(
    ledger: &EncounterLedger,
    actor: &ActorId,
    kind: BardicPerformanceKind,
    profile: &BardicPerformanceProfile,
) -> EngineResult<BardicPerformanceUpkeepOutcome> {
    let clock_id = kind.clock_id();
    let clock_key = ClockInstanceKey::new(actor.clone(), clock_id);
    if !ledger
        .sustained_clocks
        .get(&clock_key)
        .is_some_and(|state| state.active)
    {
        return Err(EngineError::rule_failure(format!(
            "Performance '{}' is not active and cannot be maintained",
            kind.display_name()
        )));
    }

    let mut updated = ledger.clone();
    let pool_id = profile.pool_id();
    let pool_key = PoolKey::new(actor.clone(), pool_id.clone());

    match profile.edition {
        BardicPerformanceEdition::Dnd35UsesPerDay => {
            let remaining = updated
                .pools
                .get(&pool_key)
                .map_or(profile.max_daily_charges(), |p| p.remaining());
            Ok(BardicPerformanceUpkeepOutcome {
                ledger: updated,
                maintained: true,
                remaining_charges: remaining,
                lingering_until_round: None,
            })
        }
        BardicPerformanceEdition::Pf1RoundsPerDay => {
            let remaining_before = updated.pools.get(&pool_key).map_or(0, |p| p.remaining());
            if remaining_before == 0 {
                updated
                    .cease_clock(actor, clock_id)
                    .map_err(map_ledger_error)?;
                let lingering_until_round = updated
                    .sustained_clocks
                    .get(&clock_key)
                    .and_then(|state| state.lingering_until_round);
                if lingering_until_round.is_none() {
                    deactivate_performance_aura(&mut updated, actor, clock_id);
                }
                return Ok(BardicPerformanceUpkeepOutcome {
                    ledger: updated,
                    maintained: false,
                    remaining_charges: 0,
                    lingering_until_round,
                });
            }
            updated
                .spend_pool(actor, &pool_id, 1, false)
                .map_err(map_ledger_error)?;
            let remaining_after = updated.pools.get(&pool_key).map_or(0, |p| p.remaining());
            Ok(BardicPerformanceUpkeepOutcome {
                ledger: updated,
                maintained: true,
                remaining_charges: remaining_after,
                lingering_until_round: None,
            })
        }
    }
}

/// Query all currently active or lingering Bardic Performances for `actor` at the current round.
pub fn active_or_lingering_performances(
    ledger: &EncounterLedger,
    actor: &ActorId,
    profile: &BardicPerformanceProfile,
) -> Vec<BardicPerformanceStatus> {
    let group = ConcurrencyGroupId::new(BARDIC_PERFORMANCE_GROUP);
    let now_round = ledger.clock.round;
    let mut results = Vec::new();
    for (key, state) in &ledger.sustained_clocks {
        if &key.actor != actor {
            continue;
        }
        let in_group = state
            .concurrency
            .as_ref()
            .is_some_and(|slot| slot.group == group);
        if !in_group {
            continue;
        }
        let lingering = state
            .lingering_until_round
            .filter(|&until| until > now_round);
        if !state.active && lingering.is_none() {
            continue;
        }
        if let Some(kind) = BardicPerformanceKind::from_clock_id(&key.clock_id) {
            results.push(BardicPerformanceStatus {
                kind,
                active: state.active,
                lingering_until_round: lingering,
                deltas: kind.granted_deltas(profile.bard_level, profile.edition),
            });
        }
    }
    results
}

/// Evaluate static [`MechanismCard`]s for a set of Bardic Performances against `ledger`.
pub fn evaluate_bardic_performance_cards(
    ledger: &EncounterLedger,
    actor: &ActorId,
    profile: &BardicPerformanceProfile,
    kinds: &[BardicPerformanceKind],
    owned_features: &BTreeSet<String>,
) -> Vec<MechanismCard> {
    let specs: Vec<MechanismSpec> = kinds
        .iter()
        .map(|&kind| build_bardic_performance_spec(kind, profile))
        .collect();
    let known_actors = vec![actor.clone()];
    let empty_catalogs = BTreeMap::new();
    let ctx = MechanismEvalContext {
        actor,
        mechanisms: &specs,
        ledger,
        known_actors: &known_actors,
        owned_features,
        flex_catalogs: &empty_catalogs,
    };
    specs
        .iter()
        .map(|spec| evaluate_mechanism_card(&ctx, spec))
        .collect()
}

/// Resolve the effective [`RuleLens`] directly from `pack` and `draft` without compatibility shims.
pub(crate) fn resolve_effective_rule_lens(
    pack: &CompiledRulePack,
    draft: &CharacterDraft,
) -> RuleLens {
    let base = draft
        .active_lens_id
        .as_ref()
        .and_then(|id| pack.rule_lenses.get(id).cloned())
        .unwrap_or_else(|| pack.active_rule_lens());
    let horizon = draft.effective_horizon_lens(&base.horizon).clone();
    RuleLens {
        id: base.id,
        frame: base.frame,
        horizon,
    }
}

fn deactivate_performance_aura(ledger: &mut EncounterLedger, actor: &ActorId, clock_id: &str) {
    for aura in ledger.active_auras.values_mut() {
        if &aura.projector == actor
            && (aura.source_key.as_str().ends_with(&format!(":{clock_id}"))
                || aura
                    .mechanism_id
                    .as_str()
                    .ends_with(&format!(":{clock_id}")))
        {
            aura.active = false;
        }
    }
}

fn map_ledger_error(err: LedgerError) -> EngineError {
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

fn count_named_feat(draft: &CharacterDraft, feat_name: &str) -> u32 {
    let normalized = feat_name.trim().to_ascii_lowercase();
    let count = draft
        .abilities
        .iter()
        .filter(|(category, key)| {
            category.eq_ignore_ascii_case("FEAT") && key.trim().to_ascii_lowercase() == normalized
        })
        .count();
    u32::try_from(count).unwrap_or(u32::MAX)
}

impl Engine {
    /// Derive a [`BardicPerformanceProfile`] directly from `draft` and the active [`RuleLens`].
    pub fn bardic_performance_profile(
        &self,
        draft: &CharacterDraft,
    ) -> EngineResult<BardicPerformanceProfile> {
        let lens = resolve_effective_rule_lens(self.pack(), draft);
        let edition = BardicPerformanceEdition::from_rule_lens(&lens);
        let bard_level = self
            .bardic_music_progression_level(draft)
            .saturating_add(draft.level_in_class("Skald"));
        let snapshot = self.evaluate(draft);
        let cha_score = snapshot.stats.get("CHA").copied().unwrap_or(10);
        let charisma_modifier = (cha_score - 10).div_euclid(2);

        let (extra_performance_feats, has_lingering_feat, devoted_performer_paladin_levels) =
            match edition {
                BardicPerformanceEdition::Pf1RoundsPerDay => (
                    count_named_feat(draft, "Extra Performance"),
                    count_named_feat(draft, "Lingering Performance") > 0,
                    0,
                ),
                BardicPerformanceEdition::Dnd35UsesPerDay => {
                    let extra_music = count_named_feat(draft, "Extra Music");
                    let lingering = self.selected_class_pair_feat(draft, "Lingering Song")
                        || count_named_feat(draft, "Lingering Song") > 0;
                    let paladin_stack = if self.selected_class_pair_feat(draft, "Devoted Performer")
                    {
                        draft.level_in_class("Paladin")
                    } else {
                        0
                    };
                    (extra_music, lingering, paladin_stack)
                }
            };

        Ok(BardicPerformanceProfile {
            edition,
            bard_level,
            charisma_modifier,
            extra_performance_feats,
            devoted_performer_paladin_levels,
            has_lingering_feat,
        })
    }

    /// Execute a Bardic Performance start/swap against `draft.encounter_ledger` via [`MechanismVm`].
    pub fn start_bardic_performance_ledger(
        &self,
        draft: &CharacterDraft,
        kind: BardicPerformanceKind,
        open_riders: &[RiderHookSpec],
    ) -> EngineResult<BardicPerformanceStartOutcome> {
        let profile = self.bardic_performance_profile(draft)?;
        let owned_features: BTreeSet<String> = draft
            .abilities
            .iter()
            .map(|(_, key)| key.trim().to_ascii_lowercase())
            .collect();
        start_bardic_performance(
            &draft.encounter_ledger,
            &ActorId::new("self"),
            kind,
            &profile,
            open_riders,
            &owned_features,
        )
    }

    /// Cease an active Bardic Performance in `draft.encounter_ledger`, triggering its linger window.
    pub fn cease_bardic_performance_ledger(
        &self,
        draft: &CharacterDraft,
        kind: BardicPerformanceKind,
    ) -> EngineResult<BardicPerformanceCeaseOutcome> {
        cease_bardic_performance(&draft.encounter_ledger, &ActorId::new("self"), kind)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mechanism_vm::{ConcurrencyResolutionMode, MechanismAvailability};
    use pcgen_core::{
        advancement::AdvancementFrame,
        coords::LensId,
        mechanisms::{HookTrigger, RiderPayload},
    };

    fn pf1_bard_profile(level: u32, cha_mod: i32, lingering: bool) -> BardicPerformanceProfile {
        BardicPerformanceProfile {
            edition: BardicPerformanceEdition::Pf1RoundsPerDay,
            bard_level: level,
            charisma_modifier: cha_mod,
            extra_performance_feats: 0,
            devoted_performer_paladin_levels: 0,
            has_lingering_feat: lingering,
        }
    }

    #[test]
    fn direct_swap_skips_lingering_performance_while_normal_cease_triggers_two_rounds() {
        let bard = ActorId::new("bard");
        let profile = pf1_bard_profile(10, 4, true);
        // L10 PF1 Bard, CHA +4 => 4 + 4 + 2*9 = 26 rounds/day, Move start action, 2 linger rounds.
        assert_eq!(profile.max_daily_charges(), 26);
        assert_eq!(profile.start_action_cost(), ActionEconomyCost::Move);
        assert_eq!(profile.linger_rounds(), 2);

        let ledger = EncounterLedger::new();
        let owned = BTreeSet::new();

        // Round 1: Start Inspire Courage.
        let s1 = match start_bardic_performance(
            &ledger,
            &bard,
            BardicPerformanceKind::InspireCourage,
            &profile,
            &[],
            &owned,
        ) {
            Ok(v) => v,
            Err(err) => panic!("start Inspire Courage failed: {err}"),
        };
        assert_eq!(s1.pool_spent, 1);
        assert!(s1.evicted_clocks.is_empty());

        // Cards at Round 1: Inspire Greatness shows RadioAutoReplace with SkipLinger!
        let cards_r1 = evaluate_bardic_performance_cards(
            &s1.ledger,
            &bard,
            &profile,
            &[
                BardicPerformanceKind::InspireCourage,
                BardicPerformanceKind::InspireGreatness,
            ],
            &owned,
        );
        assert_eq!(cards_r1[0].availability, MechanismAvailability::Active);
        assert_eq!(
            cards_r1[1]
                .concurrency_status
                .as_ref()
                .map(|c| &c.resolution),
            Some(&ConcurrencyResolutionMode::RadioAutoReplace {
                replaced_id: "clock:inspire_courage".to_string(),
                replaced_label: "Inspire Courage".to_string(),
                on_replace: ReplacePolicy::SkipLinger,
            })
        );

        // Round 2: Swap DIRECTLY from Inspire Courage -> Inspire Greatness.
        // SkipLinger must immediately end Inspire Courage with NO lingering window!
        let mut r2_ledger = s1.ledger;
        assert!(r2_ledger.advance_rounds(1).is_ok());
        let s2 = match start_bardic_performance(
            &r2_ledger,
            &bard,
            BardicPerformanceKind::InspireGreatness,
            &profile,
            &[],
            &owned,
        ) {
            Ok(v) => v,
            Err(err) => panic!("swap to Inspire Greatness failed: {err}"),
        };
        assert_eq!(s2.evicted_clocks, vec!["clock:inspire_courage".to_string()]);
        let courage_state = s2
            .ledger
            .sustained_clocks
            .get(&ClockInstanceKey::new(bard.clone(), "inspire_courage"));
        assert_eq!(
            courage_state.map(|c| (c.active, c.lingering_until_round)),
            Some((false, None))
        );

        // Only Inspire Greatness is active; Inspire Courage is NOT lingering.
        let statuses_r2 = active_or_lingering_performances(&s2.ledger, &bard, &profile);
        assert_eq!(statuses_r2.len(), 1);
        assert_eq!(statuses_r2[0].kind, BardicPerformanceKind::InspireGreatness);
        assert!(statuses_r2[0].active);

        // Cease Inspire Greatness NORMALLY at round 2 -> triggers Lingering Performance for 2 rounds (until round 4)!
        let ceased = match cease_bardic_performance(
            &s2.ledger,
            &bard,
            BardicPerformanceKind::InspireGreatness,
        ) {
            Ok(v) => v,
            Err(err) => panic!("cease Inspire Greatness failed: {err}"),
        };
        assert_eq!(ceased.linger_rounds_applied, 2);
        assert_eq!(ceased.lingering_until_round, Some(4));

        // Round 3 (+1 round): still lingering!
        let mut r3_ledger = ceased.ledger;
        assert!(r3_ledger.advance_rounds(1).is_ok());
        let cards_r3 = evaluate_bardic_performance_cards(
            &r3_ledger,
            &bard,
            &profile,
            &[BardicPerformanceKind::InspireGreatness],
            &owned,
        );
        assert_eq!(
            cards_r3[0].availability,
            MechanismAvailability::Lingering { until_round: 4 }
        );
        let statuses_r3 = active_or_lingering_performances(&r3_ledger, &bard, &profile);
        assert_eq!(statuses_r3.len(), 1);
        assert!(!statuses_r3[0].active);
        assert_eq!(statuses_r3[0].lingering_until_round, Some(4));
        assert!(statuses_r3[0].deltas.contains(&ChannelDelta::new(
            "combat.attack",
            "competence",
            2
        )));

        // Round 4 (+2 rounds total): lingering expired cleanly!
        assert!(r3_ledger.advance_rounds(1).is_ok());
        let cards_r4 = evaluate_bardic_performance_cards(
            &r3_ledger,
            &bard,
            &profile,
            &[BardicPerformanceKind::InspireGreatness],
            &owned,
        );
        assert_eq!(cards_r4[0].availability, MechanismAvailability::Ready);
        assert!(active_or_lingering_performances(&r3_ledger, &bard, &profile).is_empty());
    }

    #[test]
    fn starting_new_performance_during_linger_cancels_lingering_song_and_pf1_upkeep_exhaustion_lingers(
    ) {
        let bard = ActorId::new("bard");
        let profile = BardicPerformanceProfile {
            edition: BardicPerformanceEdition::Pf1RoundsPerDay,
            bard_level: 1,
            charisma_modifier: -2, // 4 - 2 = 2 rounds/day
            extra_performance_feats: 0,
            devoted_performer_paladin_levels: 0,
            has_lingering_feat: true,
        };
        assert_eq!(profile.max_daily_charges(), 2);

        let ledger = EncounterLedger::new();
        let owned = BTreeSet::new();

        // Start Inspire Courage (spends round 1 of 2), cease normally -> lingers until round 3.
        let s1 = match start_bardic_performance(
            &ledger,
            &bard,
            BardicPerformanceKind::InspireCourage,
            &profile,
            &[],
            &owned,
        ) {
            Ok(v) => v,
            Err(err) => panic!("start failed: {err}"),
        };
        let ceased = match cease_bardic_performance(
            &s1.ledger,
            &bard,
            BardicPerformanceKind::InspireCourage,
        ) {
            Ok(v) => v,
            Err(err) => panic!("cease failed: {err}"),
        };
        assert_eq!(ceased.lingering_until_round, Some(3));

        // Round 2: Start Countersong while Inspire Courage is still lingering -> cancels Courage linger!
        let mut r2 = ceased.ledger;
        assert!(r2.advance_rounds(1).is_ok());
        let s2 = match start_bardic_performance(
            &r2,
            &bard,
            BardicPerformanceKind::Countersong,
            &profile,
            &[],
            &owned,
        ) {
            Ok(v) => v,
            Err(err) => panic!("start Countersong failed: {err}"),
        };
        assert_eq!(s2.cancelled_lingers, vec!["inspire_courage".to_string()]);
        assert_eq!(
            s2.ledger
                .sustained_clocks
                .get(&ClockInstanceKey::new(bard.clone(), "inspire_courage"))
                .and_then(|c| c.lingering_until_round),
            None
        );

        // Pool now has 0 rounds left; maintaining Countersong on next round auto-ceases with 2-round linger.
        let mut r3 = s2.ledger;
        assert!(r3.advance_rounds(1).is_ok());
        let upkeep = match maintain_bardic_performance_round(
            &r3,
            &bard,
            BardicPerformanceKind::Countersong,
            &profile,
        ) {
            Ok(v) => v,
            Err(err) => panic!("maintain failed: {err}"),
        };
        assert!(!upkeep.maintained);
        assert_eq!(upkeep.remaining_charges, 0);
        assert_eq!(upkeep.lingering_until_round, Some(5));
    }

    #[test]
    fn dnd35_vs_pf1_engine_profiles_and_open_performance_riders_work_via_rule_lens() {
        let mut pack = CompiledRulePack {
            default_lens_id: Some(LensId::new("dnd35")),
            ..Default::default()
        };
        pack.rule_lenses
            .insert(LensId::new("dnd35"), RuleLens::dnd35());
        pack.rule_lenses
            .insert(LensId::new("pf1_core"), RuleLens::pf1_core());
        let engine = Engine::new(pack);

        let mut draft = CharacterDraft::default();
        draft.stats.insert("CHA".into(), 18); // +4 mod
        for lvl in 1..=13 {
            draft
                .advancement
                .push(AdvancementFrame::single(lvl, "Bard", lvl, 6, 0));
        }
        draft
            .abilities
            .push(("FEAT".into(), "Lingering Performance".into()));
        draft
            .abilities
            .push(("FEAT".into(), "Extra Performance".into()));
        draft.abilities.push(("FEAT".into(), "Extra Music".into()));
        draft
            .abilities
            .push(("FEAT".into(), "Discordant Voice".into()));

        // Under default Dnd35 lens: 13 + 4 = 17 uses/day, Standard action, 5-round base linger.
        let d35 = match engine.bardic_performance_profile(&draft) {
            Ok(p) => p,
            Err(err) => panic!("3.5e profile failed: {err}"),
        };
        assert_eq!(d35.edition, BardicPerformanceEdition::Dnd35UsesPerDay);
        assert_eq!(d35.max_daily_charges(), 17);
        assert_eq!(d35.start_action_cost(), ActionEconomyCost::Standard);
        assert_eq!(d35.linger_rounds(), 5);
        assert_eq!(
            BardicPerformanceKind::InspireCourage.granted_deltas(13, d35.edition)[0],
            ChannelDelta::new("combat.attack", "morale", 2)
        );

        // Under PF1 Core lens: 4 + 4 + 2*12 + 6 = 38 rounds/day, Swift action (L13+), 2-round linger.
        draft.active_lens_id = Some(LensId::new("pf1_core"));
        let pf1 = match engine.bardic_performance_profile(&draft) {
            Ok(p) => p,
            Err(err) => panic!("PF1 profile failed: {err}"),
        };
        assert_eq!(pf1.edition, BardicPerformanceEdition::Pf1RoundsPerDay);
        assert_eq!(pf1.max_daily_charges(), 38);
        assert_eq!(pf1.start_action_cost(), ActionEconomyCost::Swift);
        assert_eq!(pf1.linger_rounds(), 2);
        assert_eq!(
            BardicPerformanceKind::InspireCourage.granted_deltas(13, pf1.edition)[0],
            ChannelDelta::new("combat.attack", "competence", 3)
        );

        // Open InvokeHook rider (Discordant Voice) attaches declaratively with zero edits to base performance!
        let discordant_voice = RiderHookSpec {
            rider_id: "discordant_voice".to_string(),
            label: "Discordant Voice (+1d6 sonic)".to_string(),
            trigger: HookTrigger::InvokeHook {
                hook_tag: HookTag::new(BARDIC_PERFORMANCE_HOOK),
            },
            required_features: vec!["discordant voice".to_string()],
            payload: RiderPayload::AddChannelDeltas {
                deltas: vec![ChannelDelta::new("combat.damage.sonic_d6", "untyped", 1)],
            },
        };
        let started = match engine.start_bardic_performance_ledger(
            &draft,
            BardicPerformanceKind::InspireCourage,
            &[discordant_voice],
        ) {
            Ok(v) => v,
            Err(err) => panic!("engine start performance failed: {err}"),
        };
        assert_eq!(
            started.triggered_riders,
            vec!["discordant_voice".to_string()]
        );
    }

    #[test]
    fn skald_inspired_rage_will_and_stat_scaling_matches_pf1_acg_progression() {
        // PF1 ACG p. 51: STR/CON +2 (L1), +4 (L8), +6 (L16); Will +1 (L1) +1 per 4 levels (L4=+2, L8=+3, L12=+4, L16=+5, L20=+6).
        for (level, expected_stat, expected_will) in [
            (1, 2, 1),
            (4, 2, 2),
            (8, 4, 3),
            (12, 4, 4),
            (16, 6, 5),
            (20, 6, 6),
        ] {
            let deltas = BardicPerformanceKind::InspiredRage
                .granted_deltas(level, BardicPerformanceEdition::Pf1RoundsPerDay);
            assert!(
                deltas.contains(&ChannelDelta::new("stat.str", "morale", expected_stat)),
                "level {level} expected STR +{expected_stat}, got {deltas:?}"
            );
            assert!(
                deltas.contains(&ChannelDelta::new("stat.con", "morale", expected_stat)),
                "level {level} expected CON +{expected_stat}, got {deltas:?}"
            );
            assert!(
                deltas.contains(&ChannelDelta::new("save.will", "morale", expected_will)),
                "level {level} expected Will +{expected_will}, got {deltas:?}"
            );
            assert!(deltas.contains(&ChannelDelta::new("ac.total", "penalty", -1)));
        }
        assert!(BardicPerformanceKind::InspiredRage
            .granted_deltas(0, BardicPerformanceEdition::Pf1RoundsPerDay)
            .is_empty());
    }
}
