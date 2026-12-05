//! Skald *Inspired Rage* (`AuraProjection` + 3-way per-ally `EncounterLedger.aura_consents`)
//! and 3.5e / PF1 Core (`ConBonusLethalDrop`) / PF1 Unchained (`UnchainedTempHp`) Rage clocks
//! with open `HookTrigger::SustainedActive` Rage Power riders.
//!
//! Zero monolithic `If-HasFact` chains: every Rage Power attaches declaratively via
//! [`RiderHookSpec`] subscribing to `HookTrigger::SustainedActive { clock_id: "rage" }`.

use crate::{
    bard::concurrency_performance::{
        cease_bardic_performance, BardicPerformanceCeaseOutcome, BardicPerformanceEdition,
        BardicPerformanceKind, BARDIC_PERFORMANCE_GROUP, BARDIC_PERFORMANCE_HOOK,
        PF1_LINGERING_PERFORMANCE_ROUNDS,
    },
    mechanism_vm::{
        resolve_rage_end_hp, InvocationParams, MechanismVm, RageEndHpOutcome, TargetHpState,
        VmInvokeRequest, VmStep,
    },
    EngineError, EngineResult,
};
use pcgen_core::{
    coords::AuraSourceKey,
    encounter_ledger::{ClockInstanceKey, EncounterLedger, LedgerError, TempHpEntry},
    mechanisms::{
        ActionEconomyCost, ActorId, AuraConsent, AuraProjectionSpec, ChannelDelta, ClockSpec,
        ConcurrencyGroupId, ConcurrencySlot, ConditionId, DamageStageHook, DamageTransformSpec,
        HookTag, HookTrigger, MechanismAtom, MechanismSpec, ParamSpec, PoolId, PoolKind,
        PoolResetCadence, PoolSpec, RageHpMode, ReplacePolicy, RiderHookSpec, RiderPayload,
    },
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// Concurrency group for personal Rage clocks (`cap = 1`).
pub const RAGE_STATE_GROUP: &str = "rage_state";
/// Canonical sustained clock ID for personal Barbarian Rage.
pub const RAGE_CLOCK_ID: &str = "rage";
/// Canonical sustained clock ID for Skald *Inspired Rage*.
pub const INSPIRED_RAGE_CLOCK_ID: &str = "inspired_rage";
/// Canonical [`AuraSourceKey`] for Skald *Inspired Rage* consent lookup.
pub const SKALD_INSPIRED_RAGE_AURA_KEY: &str = "skald:inspired_rage";
/// Daily rounds pool for PF1 Core & Unchained Barbarian Rage.
pub const RAGE_ROUNDS_POOL: &str = "rage_rounds";
/// Daily uses pool for 3.5e Barbarian Rage.
pub const RAGE_USES_POOL: &str = "rage_uses";
/// Daily rounds pool for Skald Raging Song.
pub const RAGING_SONG_ROUNDS_POOL: &str = "raging_song_rounds";
/// Named temporary HP pool stored in `EncounterLedger` for Unchained Barbarian Rage.
pub const UNCHAINED_RAGE_TEMP_HP_POOL: &str = "rage_temp_hp";

/// Rules edition governing personal Barbarian Rage resource and HP semantics.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RageEdition {
    /// D&D 3.5e Core Barbarian: uses/day, fixed `3 + new CON mod` round cap, CON HP lethal drop.
    Dnd35Core,
    /// Pathfinder 1e Core Barbarian: rounds/day, CON HP lethal drop on cease.
    Pf1Core,
    /// Pathfinder 1e Unchained Barbarian: rounds/day, melee attack/damage + Temp HP buffer
    /// (zero sudden-death HP drop on cease).
    Pf1Unchained,
}

/// Barbarian character configuration driving Rage `MechanismSpec` compilation and HP transitions.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RageProfile {
    pub edition: RageEdition,
    pub barbarian_level: u32,
    pub hit_dice: u32,
    pub base_con_score: i32,
    pub extra_rage_feats: u32,
    pub tireless_override: bool,
}

impl RageProfile {
    /// Rage tier (`1` = Rage L1–10, `2` = Greater Rage L11–19, `3` = Mighty Rage L20+).
    pub const fn tier(&self) -> i32 {
        if self.barbarian_level >= 20 {
            3
        } else if self.barbarian_level >= 11 {
            2
        } else if self.barbarian_level >= 1 {
            1
        } else {
            0
        }
    }

    /// True if ceasing Rage does not inflict `fatigued` (L17+ *Tireless Rage* or explicit override).
    pub const fn is_tireless(&self) -> bool {
        self.tireless_override || self.barbarian_level >= 17
    }

    /// Edition-exact Rage HP buffer policy (`ConBonusLethalDrop` vs `UnchainedTempHp`).
    pub fn rage_hp_mode(&self) -> RageHpMode {
        let tier = self.tier();
        let hd = i32::try_from(self.hit_dice).unwrap_or(i32::MAX);
        match self.edition {
            RageEdition::Dnd35Core | RageEdition::Pf1Core => {
                // +4 / +6 / +8 CON => +2 / +3 / +4 HP per Hit Die.
                let per_hd = if tier == 0 { 0 } else { tier + 1 };
                RageHpMode::ConBonusLethalDrop {
                    con_hp_bonus: per_hd.saturating_mul(hd),
                }
            }
            RageEdition::Pf1Unchained => {
                // +2 / +3 / +4 Temporary HP per Hit Die.
                let per_hd = if tier == 0 { 0 } else { tier + 1 };
                RageHpMode::UnchainedTempHp {
                    temp_hp_grant: per_hd.saturating_mul(hd),
                }
            }
        }
    }

    /// Daily Rage pool capacity (3.5e uses/day vs PF1/Unchained rounds/day).
    pub fn max_daily_charges(&self) -> u32 {
        if self.barbarian_level == 0 {
            return 0;
        }
        let base_con_mod = (self.base_con_score - 10).div_euclid(2);
        match self.edition {
            RageEdition::Dnd35Core => 1u32
                .saturating_add(self.barbarian_level / 4)
                .saturating_add(self.extra_rage_feats.saturating_mul(2)),
            RageEdition::Pf1Core | RageEdition::Pf1Unchained => {
                let rounds = 4i64
                    .saturating_add(i64::from(base_con_mod))
                    .saturating_add(
                        i64::from(self.barbarian_level.saturating_sub(1)).saturating_mul(2),
                    )
                    .saturating_add(i64::from(self.extra_rage_feats).saturating_mul(6));
                u32::try_from(rounds.max(0)).unwrap_or(u32::MAX)
            }
        }
    }

    /// Maximum single-use duration in rounds (3.5e `3 + new CON mod`; `None` for PF1 round pools).
    pub fn max_duration_rounds(&self) -> Option<u32> {
        let tier = self.tier();
        if tier == 0 {
            return Some(0);
        }
        match self.edition {
            RageEdition::Dnd35Core => {
                let con_increase = 2 * (tier + 1);
                let new_con_mod = (self.base_con_score + con_increase - 10).div_euclid(2);
                Some(u32::try_from((3 + new_con_mod).max(1)).unwrap_or(1))
            }
            RageEdition::Pf1Core | RageEdition::Pf1Unchained => None,
        }
    }

    /// Base channel deltas applied while this Barbarian's personal Rage is active.
    pub fn base_deltas(&self) -> Vec<ChannelDelta> {
        let tier = self.tier();
        if tier == 0 {
            return Vec::new();
        }
        let stat_or_will = tier + 1; // +2 / +3 / +4
        match self.edition {
            RageEdition::Dnd35Core | RageEdition::Pf1Core => {
                let ability = 2 * stat_or_will; // +4 / +6 / +8 STR & CON
                vec![
                    ChannelDelta::new("stat.str", "morale", ability),
                    ChannelDelta::new("stat.con", "morale", ability),
                    ChannelDelta::new("save.will", "morale", stat_or_will),
                    ChannelDelta::new("ac.total", "penalty", -2),
                ]
            }
            RageEdition::Pf1Unchained => {
                vec![
                    ChannelDelta::new("combat.melee_attack", "untyped", stat_or_will),
                    ChannelDelta::new("combat.melee_damage", "untyped", stat_or_will),
                    ChannelDelta::new("combat.thrown_damage", "untyped", stat_or_will),
                    ChannelDelta::new("save.will", "morale", stat_or_will),
                    ChannelDelta::new("ac.total", "penalty", -2),
                ]
            }
        }
    }
}

/// Outcome of activating personal Barbarian Rage via [`MechanismVm`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RageStartOutcome {
    pub ledger: EncounterLedger,
    pub resulting_hp: TargetHpState,
    pub active_deltas: Vec<ChannelDelta>,
    pub triggered_riders: Vec<String>,
}

/// Outcome of ceasing personal Barbarian Rage (including lethal drop vs Unchained Temp HP).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RageCeaseOutcome {
    pub ledger: EncounterLedger,
    pub hp_outcome: RageEndHpOutcome,
    pub applied_conditions: Vec<ConditionId>,
}

/// Skald *Inspired Rage* configuration and shared open Rage Power riders.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkaldInspiredRageProfile {
    pub skald_level: u32,
    pub charisma_modifier: i32,
    pub extra_performance_feats: u32,
    pub has_lingering_performance: bool,
    pub radius_feet: u32,
    pub shared_rage_powers: Vec<RiderHookSpec>,
    pub skald_owned_features: BTreeSet<String>,
}

impl SkaldInspiredRageProfile {
    /// Daily Raging Song rounds (`4 + CHA + 2 * (level - 1) + 6 * Extra Performance`).
    pub fn max_daily_rounds(&self) -> u32 {
        if self.skald_level == 0 {
            return 0;
        }
        let rounds = 4i64
            .saturating_add(i64::from(self.charisma_modifier))
            .saturating_add(i64::from(self.skald_level.saturating_sub(1)).saturating_mul(2))
            .saturating_add(i64::from(self.extra_performance_feats).saturating_mul(6));
        u32::try_from(rounds.max(0)).unwrap_or(u32::MAX)
    }

    /// Skald Raging Song start action cost (`Standard` L1–6, `Move` L7–12, `Swift` L13+).
    pub const fn start_action_cost(&self) -> ActionEconomyCost {
        if self.skald_level >= 13 {
            ActionEconomyCost::Swift
        } else if self.skald_level >= 7 {
            ActionEconomyCost::Move
        } else {
            ActionEconomyCost::Standard
        }
    }

    /// Base *Inspired Rage* deltas granted to `AcceptExternal` allies.
    pub fn granted_deltas(&self) -> Vec<ChannelDelta> {
        BardicPerformanceKind::InspiredRage
            .granted_deltas(self.skald_level, BardicPerformanceEdition::Pf1RoundsPerDay)
    }

    /// CON bonus granted to `AcceptExternal` allies (+2 / +4 / +6).
    pub const fn external_con_bonus(&self) -> i32 {
        if self.skald_level >= 16 {
            6
        } else if self.skald_level >= 8 {
            4
        } else if self.skald_level >= 1 {
            2
        } else {
            0
        }
    }
}

/// Per-ally descriptor used when resolving Skald *Inspired Rage* across a party.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AllyRageProfile {
    pub actor: ActorId,
    pub hit_dice: u32,
    pub own_rage: Option<RageProfile>,
    pub own_rage_powers: Vec<RiderHookSpec>,
    pub own_features: BTreeSet<String>,
    pub can_cast_while_raging: bool,
}

/// Resolved effect of Skald *Inspired Rage* on one party member under their `AuraConsent`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AllyInspiredRageResolution {
    pub actor: ActorId,
    pub consent: AuraConsent,
    pub affected: bool,
    pub using_own_rage_stats: bool,
    pub consumes_own_rage_rounds: bool,
    pub blocks_spellcasting: bool,
    pub fatigued_on_song_end: bool,
    pub rage_hp_mode: Option<RageHpMode>,
    pub applied_deltas: Vec<ChannelDelta>,
    pub applied_riders: Vec<String>,
}

/// Outcome of starting Skald *Inspired Rage* through [`MechanismVm`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkaldSongStartOutcome {
    pub ledger: EncounterLedger,
    pub evicted_clocks: Vec<String>,
    pub cancelled_lingers: Vec<String>,
    pub triggered_riders: Vec<String>,
}

/// Build an open `SustainedActive` Rage Power rider contributing channel deltas.
pub fn rage_power_rider_deltas(
    rider_id: impl Into<String>,
    label: impl Into<String>,
    required_feature: impl Into<String>,
    deltas: Vec<ChannelDelta>,
) -> RiderHookSpec {
    RiderHookSpec {
        rider_id: rider_id.into(),
        label: label.into(),
        trigger: HookTrigger::SustainedActive {
            clock_id: RAGE_CLOCK_ID.to_string(),
        },
        required_features: vec![required_feature.into()],
        payload: RiderPayload::AddChannelDeltas { deltas },
    }
}

/// Build an open `SustainedActive` Rage Power rider granting a named Temp HP buffer.
pub fn rage_power_rider_temp_hp(
    rider_id: impl Into<String>,
    label: impl Into<String>,
    required_feature: impl Into<String>,
    pool_name: impl Into<String>,
    amount: i32,
) -> RiderHookSpec {
    RiderHookSpec {
        rider_id: rider_id.into(),
        label: label.into(),
        trigger: HookTrigger::SustainedActive {
            clock_id: RAGE_CLOCK_ID.to_string(),
        },
        required_features: vec![required_feature.into()],
        payload: RiderPayload::GrantTempHp {
            pool_name: pool_name.into(),
            amount,
        },
    }
}

/// Declarative *Beast Totem* Rage Power rider (`+2 + level/4` Natural Armor Increase while raging).
pub fn beast_totem_rider(effective_level: u32) -> RiderHookSpec {
    let na_bonus = (2 + (effective_level / 4) as i32).min(6);
    rage_power_rider_deltas(
        "rage_power:beast_totem",
        format!("Beast Totem (+{na_bonus} Natural Armor)"),
        "rage_power:beast_totem",
        vec![ChannelDelta::new(
            "ac.natural_armor_increase",
            "natural_armor_increase",
            na_bonus,
        )],
    )
}

/// Declarative *Superstition* Rage Power rider (`+2 + level/4` morale save vs spells/SLA/Su).
pub fn superstition_rider(effective_level: u32) -> RiderHookSpec {
    let save_bonus = 2 + (effective_level / 4) as i32;
    rage_power_rider_deltas(
        "rage_power:superstition",
        format!("Superstition (+{save_bonus} morale vs spells/SLA/Su)"),
        "rage_power:superstition",
        vec![ChannelDelta::new("save.vs_magic", "morale", save_bonus)],
    )
}

/// Declarative *Reckless Abandon* Rage Power rider (`+1 + level/4` attack, matching AC penalty).
pub fn reckless_abandon_rider(effective_level: u32) -> RiderHookSpec {
    let shift = 1 + (effective_level / 4) as i32;
    rage_power_rider_deltas(
        "rage_power:reckless_abandon",
        format!("Reckless Abandon (+{shift} atk / -{shift} AC)"),
        "rage_power:reckless_abandon",
        vec![
            ChannelDelta::new("combat.attack", "untyped", shift),
            ChannelDelta::new("ac.total", "penalty", -shift),
        ],
    )
}

/// Declarative *Lethal Stance* Unchained Rage Power rider (`+1 + level/4` competence melee attack).
pub fn lethal_stance_rider(effective_level: u32) -> RiderHookSpec {
    let bonus = 1 + (effective_level / 4) as i32;
    rage_power_rider_deltas(
        "rage_power:lethal_stance",
        format!("Lethal Stance (+{bonus} competence melee attack)"),
        "rage_power:lethal_stance",
        vec![ChannelDelta::new(
            "combat.melee_attack",
            "competence",
            bonus,
        )],
    )
}

/// Collect unlocked open `SustainedActive` riders matching `active_clocks` as per-rider
/// `(rider_id, deltas)` entries so callers can deduplicate riders without double-applying deltas.
pub fn collect_sustained_rider_entries(
    active_clocks: &[&str],
    riders: &[RiderHookSpec],
    owned_features: &BTreeSet<String>,
) -> Vec<(String, Vec<ChannelDelta>)> {
    let mut entries = Vec::new();
    let mut seen = BTreeSet::new();
    for rider in riders {
        let unlocked = rider
            .required_features
            .iter()
            .all(|feat| owned_features.contains(feat));
        if !unlocked {
            continue;
        }
        let triggers = match &rider.trigger {
            HookTrigger::SustainedActive { clock_id } => active_clocks.contains(&clock_id.as_str()),
            HookTrigger::InvokeHook { .. } => false,
        };
        if !triggers || !seen.insert(rider.rider_id.clone()) {
            continue;
        }
        let rider_deltas = match &rider.payload {
            RiderPayload::AddChannelDeltas { deltas } => deltas.clone(),
            _ => Vec::new(),
        };
        entries.push((rider.rider_id.clone(), rider_deltas));
    }
    entries
}

/// Collect unlocked open `SustainedActive` riders whose trigger clock matches `active_clocks`.
pub fn collect_sustained_rider_deltas(
    active_clocks: &[&str],
    riders: &[RiderHookSpec],
    owned_features: &BTreeSet<String>,
) -> (Vec<String>, Vec<ChannelDelta>) {
    let entries = collect_sustained_rider_entries(active_clocks, riders, owned_features);
    let mut matched_ids = Vec::with_capacity(entries.len());
    let mut deltas = Vec::new();
    for (id, rider_deltas) in entries {
        matched_ids.push(id);
        deltas.extend(rider_deltas);
    }
    (matched_ids, deltas)
}

/// Compile a declarative 9-atom [`MechanismSpec`] for personal Barbarian Rage.
pub fn build_rage_spec(profile: &RageProfile) -> MechanismSpec {
    let (id, name, pool_id, pool_kind, upkeep_pool, upkeep_cost) = match profile.edition {
        RageEdition::Dnd35Core => (
            "barbarian:rage_35e",
            "Barbarian Rage (3.5e)",
            PoolId::new(RAGE_USES_POOL),
            PoolKind::DiscreteUses,
            None,
            0,
        ),
        RageEdition::Pf1Core => (
            "barbarian:rage_pf1_core",
            "Barbarian Rage (PF1 Core)",
            PoolId::new(RAGE_ROUNDS_POOL),
            PoolKind::RoundPool,
            Some(PoolId::new(RAGE_ROUNDS_POOL)),
            1,
        ),
        RageEdition::Pf1Unchained => (
            "barbarian:rage_pf1_unchained",
            "Unchained Barbarian Rage",
            PoolId::new(RAGE_ROUNDS_POOL),
            PoolKind::RoundPool,
            Some(PoolId::new(RAGE_ROUNDS_POOL)),
            1,
        ),
    };

    let on_cease_conditions = if profile.is_tireless() {
        Vec::new()
    } else {
        vec![ConditionId::new("fatigued")]
    };

    let mut spec = MechanismSpec::new(id, name, ActionEconomyCost::Free);
    spec.emits_invoke_hooks.push(HookTag::new("rage"));
    spec.atoms.push(MechanismAtom::Pool(PoolSpec {
        pool_id,
        max_charges: profile.max_daily_charges(),
        spend_cost: 1,
        cadence: PoolResetCadence::Daily,
        kind: pool_kind,
        clamp_to_remaining: false,
    }));
    spec.atoms.push(MechanismAtom::Clock(ClockSpec {
        clock_id: RAGE_CLOCK_ID.to_string(),
        display_name: name.to_string(),
        max_duration_rounds: profile.max_duration_rounds(),
        upkeep_pool,
        upkeep_cost_per_round: upkeep_cost,
        linger_rounds: 0,
        concurrency: Some(ConcurrencySlot::new(
            RAGE_STATE_GROUP,
            1,
            ReplacePolicy::NormalCease,
        )),
        on_cease_conditions,
    }));
    spec.atoms
        .push(MechanismAtom::DamageTransform(DamageTransformSpec {
            transform_id: "rage_hp_buffer".to_string(),
            stage: DamageStageHook::HpBufferPolicy {
                rage_hp_mode: profile.rage_hp_mode(),
            },
        }));
    spec
}

/// Start personal Barbarian Rage via [`MechanismVm::start`], applying edition-exact HP grants
/// and firing all unlocked `SustainedActive { clock_id: "rage" }` open Rage Power riders.
pub fn start_rage(
    ledger: &EncounterLedger,
    actor: &ActorId,
    profile: &RageProfile,
    hp_state: TargetHpState,
    open_riders: &[RiderHookSpec],
    owned_features: &BTreeSet<String>,
) -> EngineResult<RageStartOutcome> {
    if profile.barbarian_level == 0 || profile.max_daily_charges() == 0 {
        return Err(EngineError::rule_failure(
            "Actor has no Barbarian Rage capacity available",
        ));
    }
    if ledger.has_effective_condition(actor, &ConditionId::new("fatigued"))
        || ledger.has_effective_condition(actor, &ConditionId::new("exhausted"))
    {
        return Err(EngineError::rule_failure(
            "Cannot enter Rage while fatigued or exhausted",
        ));
    }

    let spec = build_rage_spec(profile);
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
                "Unexpected roll pause '{}' while entering Rage",
                request.request_id
            )));
        }
    };

    let mode = profile.rage_hp_mode();
    let resulting_hp = match mode {
        RageHpMode::ConBonusLethalDrop { con_hp_bonus } => {
            let bonus = i64::from(con_hp_bonus.max(0));
            let next_max = hp_state.max_hp.saturating_add(bonus);
            let next_cur = hp_state.current_hp.saturating_add(bonus);
            let entry = outcome.ledger.conditions.entry(actor.clone()).or_default();
            entry.max_hp = next_max;
            entry.current_hp = next_cur;
            TargetHpState {
                max_hp: next_max,
                current_hp: next_cur,
                current_temp_hp: hp_state.current_temp_hp,
                con_score: hp_state.con_score,
                rage_hp_mode: Some(mode),
            }
        }
        RageHpMode::UnchainedTempHp { temp_hp_grant } => {
            let grant = i64::from(temp_hp_grant.max(0));
            let next_temp = hp_state.current_temp_hp.max(0).saturating_add(grant);
            let entry = outcome.ledger.conditions.entry(actor.clone()).or_default();
            entry.max_hp = hp_state.max_hp;
            entry.current_hp = hp_state.current_hp;
            entry.temp_hp_pools.insert(
                UNCHAINED_RAGE_TEMP_HP_POOL.to_string(),
                TempHpEntry {
                    remaining: grant,
                    expires_round: None,
                },
            );
            TargetHpState {
                max_hp: hp_state.max_hp,
                current_hp: hp_state.current_hp,
                current_temp_hp: next_temp,
                con_score: hp_state.con_score,
                rage_hp_mode: Some(mode),
            }
        }
    };

    let mut active_deltas = profile.base_deltas();
    let (_, rider_deltas) =
        collect_sustained_rider_deltas(&[RAGE_CLOCK_ID], open_riders, owned_features);
    active_deltas.extend(rider_deltas);

    Ok(RageStartOutcome {
        ledger: outcome.ledger,
        resulting_hp,
        active_deltas,
        triggered_riders: outcome.triggered_riders,
    })
}

/// Cease personal Barbarian Rage, applying `ConBonusLethalDrop` vs `UnchainedTempHp` via
/// [`resolve_rage_end_hp`] and applying `fatigued` unless *Tireless Rage* applies.
pub fn cease_rage(
    ledger: &EncounterLedger,
    actor: &ActorId,
    profile: &RageProfile,
    current_hp: TargetHpState,
) -> EngineResult<RageCeaseOutcome> {
    let key = ClockInstanceKey::new(actor.clone(), RAGE_CLOCK_ID);
    if !ledger
        .sustained_clocks
        .get(&key)
        .is_some_and(|state| state.active)
    {
        return Err(EngineError::rule_failure("No active Rage clock to cease"));
    }

    let mut updated = ledger.clone();
    let applied_conditions = updated
        .cease_clock(actor, RAGE_CLOCK_ID)
        .map_err(map_ledger_error)?;
    let mode = profile.rage_hp_mode();
    let hp_outcome = resolve_rage_end_hp(current_hp, mode);

    let cond_state = updated.conditions.entry(actor.clone()).or_default();
    cond_state.max_hp = hp_outcome.resulting_hp.max_hp;
    cond_state.current_hp = hp_outcome.resulting_hp.current_hp;
    if matches!(mode, RageHpMode::UnchainedTempHp { .. }) {
        cond_state.temp_hp_pools.remove(UNCHAINED_RAGE_TEMP_HP_POOL);
    }

    Ok(RageCeaseOutcome {
        ledger: updated,
        hp_outcome,
        applied_conditions,
    })
}

/// Compile a declarative 9-atom [`MechanismSpec`] for Skald *Inspired Rage*.
///
/// Shares the `"bardic_performance"` `ConcurrencySlot` (`ReplacePolicy::SkipLinger`),
/// projects a consent-gated [`AuraProjectionSpec`] with `own_rage_override_allowed: true`,
/// and emits `ParamSpec::AuraConsent`.
pub fn build_skald_inspired_rage_spec(profile: &SkaldInspiredRageProfile) -> MechanismSpec {
    let mut spec = MechanismSpec::new(
        BardicPerformanceKind::InspiredRage.mechanism_id(),
        "Inspired Rage",
        profile.start_action_cost(),
    );
    spec.description = format!(
        "Skald Inspired Rage ({} rounds/day, {} ft consent aura; allies may AcceptExternal, UseOwnRageStats, or Decline)",
        profile.max_daily_rounds(),
        profile.radius_feet
    );
    spec.emits_invoke_hooks
        .push(HookTag::new(BARDIC_PERFORMANCE_HOOK));
    spec.emits_invoke_hooks.push(HookTag::new("inspired_rage"));
    spec.params.push(ParamSpec::AuraConsent {
        name: "aura_consent".to_string(),
        label: "Inspired Rage Consent".to_string(),
        source_key: AuraSourceKey::new(SKALD_INSPIRED_RAGE_AURA_KEY),
        allow_own_rage_stats: true,
    });
    spec.atoms.push(MechanismAtom::Pool(PoolSpec {
        pool_id: PoolId::new(RAGING_SONG_ROUNDS_POOL),
        max_charges: profile.max_daily_rounds(),
        spend_cost: 1,
        cadence: PoolResetCadence::Daily,
        kind: PoolKind::RoundPool,
        clamp_to_remaining: false,
    }));
    spec.atoms.push(MechanismAtom::Clock(ClockSpec {
        clock_id: INSPIRED_RAGE_CLOCK_ID.to_string(),
        display_name: "Inspired Rage".to_string(),
        max_duration_rounds: None,
        upkeep_pool: Some(PoolId::new(RAGING_SONG_ROUNDS_POOL)),
        upkeep_cost_per_round: 1,
        linger_rounds: if profile.has_lingering_performance {
            PF1_LINGERING_PERFORMANCE_ROUNDS
        } else {
            0
        },
        concurrency: Some(ConcurrencySlot::new(
            BARDIC_PERFORMANCE_GROUP,
            1,
            ReplacePolicy::SkipLinger,
        )),
        on_cease_conditions: Vec::new(),
    }));
    spec.atoms
        .push(MechanismAtom::AuraProjection(AuraProjectionSpec {
            source_key: AuraSourceKey::new(SKALD_INSPIRED_RAGE_AURA_KEY),
            radius_feet: profile.radius_feet,
            affects_self: true,
            affects_allies: true,
            affects_enemies: false,
            requires_consent: true,
            own_rage_override_allowed: true,
            shared_clock_id: Some(INSPIRED_RAGE_CLOCK_ID.to_string()),
            granted_deltas: profile.granted_deltas(),
            shared_rider_clocks: vec![
                RAGE_CLOCK_ID.to_string(),
                INSPIRED_RAGE_CLOCK_ID.to_string(),
            ],
        }));
    spec
}

/// Start Skald *Inspired Rage* through [`MechanismVm::start`], projecting `"skald:inspired_rage"`
/// and occupying `"bardic_performance"` with `ReplacePolicy::SkipLinger`.
pub fn start_skald_inspired_rage(
    ledger: &EncounterLedger,
    skald: &ActorId,
    profile: &SkaldInspiredRageProfile,
) -> EngineResult<SkaldSongStartOutcome> {
    if profile.skald_level == 0 || profile.max_daily_rounds() == 0 {
        return Err(EngineError::rule_failure(
            "Skald has no Raging Song rounds available",
        ));
    }
    let spec = build_skald_inspired_rage_spec(profile);
    let step = MechanismVm::start(
        ledger,
        VmInvokeRequest {
            actor: skald.clone(),
            spec,
            open_riders: profile.shared_rage_powers.clone(),
            owned_features: profile.skald_owned_features.clone(),
            flex_catalog: Vec::new(),
            params: InvocationParams::default(),
        },
    )?;

    let mut outcome = match step {
        VmStep::Complete(done) => *done,
        VmStep::AwaitRoll { request, .. } => {
            return Err(EngineError::rule_failure(format!(
                "Unexpected roll pause '{}' while starting Inspired Rage",
                request.request_id
            )));
        }
    };

    // Cancel any lingering performance in `"bardic_performance"` when starting Inspired Rage.
    let group = ConcurrencyGroupId::new(BARDIC_PERFORMANCE_GROUP);
    let mut cancelled_lingers = Vec::new();
    for (key, state) in &mut outcome.ledger.sustained_clocks {
        if &key.actor == skald
            && key.clock_id != INSPIRED_RAGE_CLOCK_ID
            && state
                .concurrency
                .as_ref()
                .is_some_and(|slot| slot.group == group)
            && state.lingering_until_round.is_some()
        {
            state.lingering_until_round = None;
            cancelled_lingers.push(key.clock_id.clone());
        }
    }

    Ok(SkaldSongStartOutcome {
        ledger: outcome.ledger,
        evicted_clocks: outcome.evicted_occupants,
        cancelled_lingers,
        triggered_riders: outcome.triggered_riders,
    })
}

/// Cease Skald *Inspired Rage* normally (triggering 2-round linger if *Lingering Performance*
/// is owned, otherwise deactivating the projected aura immediately).
pub fn cease_skald_inspired_rage(
    ledger: &EncounterLedger,
    skald: &ActorId,
) -> EngineResult<BardicPerformanceCeaseOutcome> {
    cease_bardic_performance(ledger, skald, BardicPerformanceKind::InspiredRage)
}

/// Record one party member's `AuraConsent` toward Skald *Inspired Rage*.
///
/// Rejects `AuraConsent::UseOwnRageStats` if `recipient_has_own_rage` is `false`.
pub fn set_inspired_rage_consent(
    ledger: &mut EncounterLedger,
    recipient: ActorId,
    consent: AuraConsent,
    recipient_has_own_rage: bool,
) -> EngineResult<()> {
    if consent == AuraConsent::UseOwnRageStats && !recipient_has_own_rage {
        return Err(EngineError::rule_failure(format!(
            "Actor '{recipient}' cannot select UseOwnRageStats without their own Rage feature"
        )));
    }
    ledger
        .set_aura_consent(
            recipient,
            AuraSourceKey::new(SKALD_INSPIRED_RAGE_AURA_KEY),
            consent,
        )
        .map_err(map_ledger_error)
}

/// True if `skald`'s *Inspired Rage* clock is currently active or lingering in `ledger`.
pub fn is_inspired_rage_effect_live(ledger: &EncounterLedger, skald: &ActorId) -> bool {
    let key = ClockInstanceKey::new(skald.clone(), INSPIRED_RAGE_CLOCK_ID);
    let now_round = ledger.clock.round;
    let clock_live = ledger.sustained_clocks.get(&key).is_some_and(|state| {
        state.active || state.lingering_until_round.is_some_and(|u| u > now_round)
    });
    let aura_live = ledger
        .active_auras
        .get(&AuraSourceKey::new(SKALD_INSPIRED_RAGE_AURA_KEY))
        .is_some_and(|aura| aura.active && &aura.projector == skald);
    clock_live && aura_live
}

/// Resolve Skald *Inspired Rage* for one ally under their recorded `EncounterLedger.aura_consents`:
/// - `AcceptExternal`: receives Skald deltas + Skald shared Rage Powers; spellcasting blocked.
/// - `UseOwnRageStats`: substitutes Barbarian ally's own Rage deltas & `RageHpMode`, STILL
///   receives Skald shared Rage Powers, and spends zero personal Rage rounds!
/// - `Decline`: zero Rage effects, full spellcasting preserved (e.g. Wizard).
pub fn resolve_inspired_rage_for_actor(
    ledger: &EncounterLedger,
    skald: &ActorId,
    profile: &SkaldInspiredRageProfile,
    ally: &AllyRageProfile,
) -> EngineResult<AllyInspiredRageResolution> {
    let source_key = AuraSourceKey::new(SKALD_INSPIRED_RAGE_AURA_KEY);
    let consent = ledger.aura_consent(&ally.actor, &source_key);

    if !is_inspired_rage_effect_live(ledger, skald) || consent == AuraConsent::Decline {
        return Ok(AllyInspiredRageResolution {
            actor: ally.actor.clone(),
            consent,
            affected: false,
            using_own_rage_stats: false,
            consumes_own_rage_rounds: false,
            blocks_spellcasting: false,
            fatigued_on_song_end: false,
            rage_hp_mode: None,
            applied_deltas: Vec::new(),
            applied_riders: Vec::new(),
        });
    }

    let shared_entries = collect_sustained_rider_entries(
        &[RAGE_CLOCK_ID, INSPIRED_RAGE_CLOCK_ID],
        &profile.shared_rage_powers,
        &profile.skald_owned_features,
    );

    match consent {
        AuraConsent::AcceptExternal => {
            let mut deltas = profile.granted_deltas();
            let mut applied_riders = Vec::with_capacity(shared_entries.len());
            for (id, rider_deltas) in shared_entries {
                applied_riders.push(id);
                deltas.extend(rider_deltas);
            }
            let con_hp_bonus = (profile.external_con_bonus() / 2)
                .saturating_mul(i32::try_from(ally.hit_dice).unwrap_or(i32::MAX));
            Ok(AllyInspiredRageResolution {
                actor: ally.actor.clone(),
                consent,
                affected: true,
                using_own_rage_stats: false,
                consumes_own_rage_rounds: false,
                blocks_spellcasting: !ally.can_cast_while_raging,
                fatigued_on_song_end: false,
                rage_hp_mode: Some(RageHpMode::ConBonusLethalDrop { con_hp_bonus }),
                applied_deltas: deltas,
                applied_riders,
            })
        }
        AuraConsent::UseOwnRageStats => {
            let Some(own_rage) = &ally.own_rage else {
                return Err(EngineError::rule_failure(format!(
                    "Actor '{}' selected UseOwnRageStats without an own RageProfile",
                    ally.actor
                )));
            };
            let mut deltas = own_rage.base_deltas();
            let mut applied_riders = Vec::new();
            let mut seen = BTreeSet::new();

            let own_entries = collect_sustained_rider_entries(
                &[RAGE_CLOCK_ID, INSPIRED_RAGE_CLOCK_ID],
                &ally.own_rage_powers,
                &ally.own_features,
            );
            for (id, rider_deltas) in own_entries {
                if seen.insert(id.clone()) {
                    applied_riders.push(id);
                    deltas.extend(rider_deltas);
                }
            }

            // Only emit shared Skald rider deltas for powers the Barbarian does not already apply.
            for (id, rider_deltas) in shared_entries {
                if seen.insert(id.clone()) {
                    applied_riders.push(id);
                    deltas.extend(rider_deltas);
                }
            }

            Ok(AllyInspiredRageResolution {
                actor: ally.actor.clone(),
                consent,
                affected: true,
                using_own_rage_stats: true,
                consumes_own_rage_rounds: false,
                blocks_spellcasting: !ally.can_cast_while_raging,
                fatigued_on_song_end: false,
                rage_hp_mode: Some(own_rage.rage_hp_mode()),
                applied_deltas: deltas,
                applied_riders,
            })
        }
        AuraConsent::Decline => Ok(AllyInspiredRageResolution {
            actor: ally.actor.clone(),
            consent,
            affected: false,
            using_own_rage_stats: false,
            consumes_own_rage_rounds: false,
            blocks_spellcasting: false,
            fatigued_on_song_end: false,
            rage_hp_mode: None,
            applied_deltas: Vec::new(),
            applied_riders: Vec::new(),
        }),
    }
}

/// Resolve Skald *Inspired Rage* across an entire party under each member's recorded `AuraConsent`.
pub fn resolve_inspired_rage_for_party(
    ledger: &EncounterLedger,
    skald: &ActorId,
    profile: &SkaldInspiredRageProfile,
    party: &[AllyRageProfile],
) -> EngineResult<Vec<AllyInspiredRageResolution>> {
    party
        .iter()
        .map(|ally| resolve_inspired_rage_for_actor(ledger, skald, profile, ally))
        .collect()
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mechanism_vm::{evaluate_mechanism_desk, MechanismEvalContext};
    use std::collections::BTreeMap;

    fn sample_skald_profile() -> SkaldInspiredRageProfile {
        SkaldInspiredRageProfile {
            skald_level: 8, // +4 STR/CON, +3 Will, -1 AC
            charisma_modifier: 4,
            extra_performance_feats: 0,
            has_lingering_performance: true,
            radius_feet: 30,
            shared_rage_powers: vec![beast_totem_rider(8), superstition_rider(8)],
            skald_owned_features: BTreeSet::from([
                "rage_power:beast_totem".to_string(),
                "rage_power:superstition".to_string(),
            ]),
        }
    }

    #[test]
    fn skald_inspired_rage_three_way_party_aura_consent_resolution() {
        let skald = ActorId::new("skald");
        let fighter = ActorId::new("fighter");
        let barbarian = ActorId::new("barbarian");
        let wizard = ActorId::new("wizard");
        let skald_profile = sample_skald_profile();

        let started =
            match start_skald_inspired_rage(&EncounterLedger::new(), &skald, &skald_profile) {
                Ok(v) => v,
                Err(err) => panic!("start Skald Inspired Rage failed: {err}"),
            };
        let mut ledger = started.ledger;

        // 1) Fighter chooses AcceptExternal (and cannot select UseOwnRageStats without Rage).
        assert!(set_inspired_rage_consent(
            &mut ledger,
            fighter.clone(),
            AuraConsent::AcceptExternal,
            false
        )
        .is_ok());
        assert!(set_inspired_rage_consent(
            &mut ledger,
            fighter.clone(),
            AuraConsent::UseOwnRageStats,
            false
        )
        .is_err());

        // 2) Level-11 Unchained Barbarian ally selects UseOwnRageStats.
        assert!(set_inspired_rage_consent(
            &mut ledger,
            barbarian.clone(),
            AuraConsent::UseOwnRageStats,
            true
        )
        .is_ok());

        // 3) Wizard chooses Decline so spellcasting and concentration remain uninterrupted.
        assert!(set_inspired_rage_consent(
            &mut ledger,
            wizard.clone(),
            AuraConsent::Decline,
            false
        )
        .is_ok());

        let party = vec![
            AllyRageProfile {
                actor: fighter,
                hit_dice: 8,
                own_rage: None,
                own_rage_powers: Vec::new(),
                own_features: BTreeSet::new(),
                can_cast_while_raging: false,
            },
            AllyRageProfile {
                actor: barbarian,
                hit_dice: 11,
                own_rage: Some(RageProfile {
                    edition: RageEdition::Pf1Unchained,
                    barbarian_level: 11,
                    hit_dice: 11,
                    base_con_score: 16,
                    extra_rage_feats: 0,
                    tireless_override: false,
                }),
                own_rage_powers: vec![lethal_stance_rider(11)],
                own_features: BTreeSet::from(["rage_power:lethal_stance".to_string()]),
                can_cast_while_raging: false,
            },
            AllyRageProfile {
                actor: wizard,
                hit_dice: 8,
                own_rage: None,
                own_rage_powers: Vec::new(),
                own_features: BTreeSet::new(),
                can_cast_while_raging: false,
            },
        ];

        let party_res =
            match resolve_inspired_rage_for_party(&ledger, &skald, &skald_profile, &party) {
                Ok(v) => v,
                Err(err) => panic!("resolve_inspired_rage_for_party failed: {err}"),
            };
        assert_eq!(party_res.len(), 3);

        // Fighter (AcceptExternal): Skald +4 STR/CON, +2 Will, -1 AC + shared Beast Totem & Superstition.
        let f_res = &party_res[0];
        assert!(f_res.affected && !f_res.using_own_rage_stats && f_res.blocks_spellcasting);
        assert!(!f_res.fatigued_on_song_end);
        assert!(f_res
            .applied_deltas
            .contains(&ChannelDelta::new("stat.str", "morale", 4)));
        assert!(f_res.applied_deltas.contains(&ChannelDelta::new(
            "ac.natural_armor_increase",
            "natural_armor_increase",
            4
        )));
        assert_eq!(
            f_res.applied_riders,
            vec![
                "rage_power:beast_totem".to_string(),
                "rage_power:superstition".to_string()
            ]
        );

        // Barbarian (UseOwnRageStats): own Unchained +3 melee & +33 Temp HP + own & Skald riders.
        let b_res = &party_res[1];
        assert!(b_res.affected && b_res.using_own_rage_stats && !b_res.consumes_own_rage_rounds);
        assert!(!b_res.fatigued_on_song_end);
        assert_eq!(
            b_res.rage_hp_mode,
            Some(RageHpMode::UnchainedTempHp { temp_hp_grant: 33 })
        );
        assert!(b_res.applied_deltas.contains(&ChannelDelta::new(
            "combat.melee_attack",
            "untyped",
            3
        )));
        assert!(b_res.applied_deltas.contains(&ChannelDelta::new(
            "combat.melee_attack",
            "competence",
            3
        )));
        assert_eq!(
            b_res.applied_riders,
            vec![
                "rage_power:lethal_stance".to_string(),
                "rage_power:beast_totem".to_string(),
                "rage_power:superstition".to_string()
            ]
        );

        // Wizard (Decline): unaffected, zero deltas, spellcasting NOT blocked.
        let w_res = &party_res[2];
        assert!(!w_res.affected && !w_res.blocks_spellcasting);
        assert!(w_res.applied_deltas.is_empty() && w_res.applied_riders.is_empty());
    }

    #[test]
    fn skald_inspired_rage_projects_desk_consent_card_and_lingers_two_rounds() {
        let skald = ActorId::new("skald");
        let wizard = ActorId::new("wizard");
        let skald_profile = sample_skald_profile();

        let started =
            match start_skald_inspired_rage(&EncounterLedger::new(), &skald, &skald_profile) {
                Ok(v) => v,
                Err(err) => panic!("start Skald Inspired Rage failed: {err}"),
            };
        let mut ledger = started.ledger;
        assert!(set_inspired_rage_consent(
            &mut ledger,
            wizard.clone(),
            AuraConsent::Decline,
            false
        )
        .is_ok());

        let desk_actors = vec![skald.clone(), wizard.clone()];
        let empty_feats = BTreeSet::new();
        let empty_catalogs = BTreeMap::new();
        let wizard_desk = evaluate_mechanism_desk(&MechanismEvalContext {
            actor: &wizard,
            mechanisms: &[],
            ledger: &ledger,
            known_actors: &desk_actors,
            owned_features: &empty_feats,
            flex_catalogs: &empty_catalogs,
        });
        assert_eq!(wizard_desk.aura_consents.len(), 1);
        assert_eq!(
            wizard_desk.aura_consents[0].current_consent,
            AuraConsent::Decline
        );
        assert!(wizard_desk.aura_consents[0].own_rage_override_allowed);

        let ceased = match cease_skald_inspired_rage(&ledger, &skald) {
            Ok(v) => v,
            Err(err) => panic!("cease Skald Inspired Rage failed: {err}"),
        };
        assert_eq!(ceased.lingering_until_round, Some(3));
        let mut after_cease = ceased.ledger;
        assert!(after_cease.advance_rounds(1).is_ok());
        assert!(is_inspired_rage_effect_live(&after_cease, &skald));
        assert!(after_cease.advance_rounds(1).is_ok());
        assert!(!is_inspired_rage_effect_live(&after_cease, &skald));
    }

    #[test]
    fn rage_clocks_contrast_35e_pf1_core_lethal_hp_drop_vs_unchained_temp_hp_and_open_riders() {
        let barb = ActorId::new("barbarian");

        // Open SustainedActive Rage Power riders (including a brand-new custom rider
        // attached purely declaratively with zero edits to base Rage logic!).
        let custom_spirit_totem = rage_power_rider_deltas(
            "rage_power:custom_spirit_ward",
            "Custom Spirit Ward (+2 deflection vs non-adjacent)",
            "rage_power:custom_spirit_ward",
            vec![ChannelDelta::new("ac.deflection", "deflection", 2)],
        );
        let riders = vec![
            beast_totem_rider(10),
            reckless_abandon_rider(10),
            custom_spirit_totem,
        ];
        let owned_features = BTreeSet::from([
            "rage_power:beast_totem".to_string(),
            "rage_power:custom_spirit_ward".to_string(),
        ]);

        // 1) 3.5e Core Rage: uses/day, fixed 3 + new_con_mod duration, ConBonusLethalDrop!
        let d35_profile = RageProfile {
            edition: RageEdition::Dnd35Core,
            barbarian_level: 10,
            hit_dice: 10,
            base_con_score: 14,  // +2 base, +4 while raging => 3 + 4 = 7 rounds
            extra_rage_feats: 1, // 1 + 2 + 2 = 5 uses/day
            tireless_override: false,
        };
        assert_eq!(d35_profile.max_daily_charges(), 5);
        assert_eq!(d35_profile.max_duration_rounds(), Some(7));

        let base_hp = TargetHpState {
            max_hp: 80,
            current_hp: 80,
            current_temp_hp: 0,
            con_score: 14,
            rage_hp_mode: None,
        };
        let d35_start = match start_rage(
            &EncounterLedger::new(),
            &barb,
            &d35_profile,
            base_hp,
            &riders,
            &owned_features,
        ) {
            Ok(v) => v,
            Err(err) => panic!("3.5e start_rage failed: {err}"),
        };
        assert_eq!(d35_start.resulting_hp.max_hp, 100);
        assert_eq!(d35_start.resulting_hp.current_hp, 100);
        // Only owned open riders triggered (Reckless Abandon was NOT owned, custom Spirit Ward WAS!).
        assert_eq!(
            d35_start.triggered_riders,
            vec![
                "rage_power:beast_totem".to_string(),
                "rage_power:custom_spirit_ward".to_string()
            ]
        );
        assert!(d35_start.active_deltas.contains(&ChannelDelta::new(
            "ac.deflection",
            "deflection",
            2
        )));

        // Barbarian takes 95 damage -> current_hp = 5; ending 3.5e/PF1 Core Rage drops HP by 20 -> -15 (DEAD!).
        let mut wounded_core = d35_start.resulting_hp;
        wounded_core.current_hp = 5;
        let d35_end = match cease_rage(&d35_start.ledger, &barb, &d35_profile, wounded_core) {
            Ok(v) => v,
            Err(err) => panic!("3.5e cease_rage failed: {err}"),
        };
        assert_eq!(d35_end.hp_outcome.resulting_hp.current_hp, -15);
        assert_eq!(d35_end.hp_outcome.resulting_hp.max_hp, 80);
        assert!(d35_end.hp_outcome.unconscious);
        assert!(d35_end.hp_outcome.dead);
        assert!(d35_end
            .ledger
            .has_effective_condition(&barb, &ConditionId::new("fatigued")));
        // Cannot re-enter Rage while fatigued!
        assert!(start_rage(
            &d35_end.ledger,
            &barb,
            &d35_profile,
            base_hp,
            &riders,
            &owned_features
        )
        .is_err());

        // 2) PF1 Core Rage: rounds/day (4 + 2 + 18 = 24 rounds), same ConBonusLethalDrop on cease.
        let pf1_core = RageProfile {
            edition: RageEdition::Pf1Core,
            barbarian_level: 10,
            hit_dice: 10,
            base_con_score: 14,
            extra_rage_feats: 0,
            tireless_override: false,
        };
        assert_eq!(pf1_core.max_daily_charges(), 24);
        assert_eq!(pf1_core.max_duration_rounds(), None);
        assert_eq!(
            pf1_core.rage_hp_mode(),
            RageHpMode::ConBonusLethalDrop { con_hp_bonus: 20 }
        );

        // 3) PF1 Unchained Rage: +20 Temp HP buffer, ZERO lethal drop on cease!
        let unchained = RageProfile {
            edition: RageEdition::Pf1Unchained,
            barbarian_level: 10,
            hit_dice: 10,
            base_con_score: 14,
            extra_rage_feats: 0,
            tireless_override: false,
        };
        let u_start = match start_rage(
            &EncounterLedger::new(),
            &barb,
            &unchained,
            base_hp,
            &riders,
            &owned_features,
        ) {
            Ok(v) => v,
            Err(err) => panic!("Unchained start_rage failed: {err}"),
        };
        assert_eq!(u_start.resulting_hp.max_hp, 80);
        assert_eq!(u_start.resulting_hp.current_hp, 80);
        assert_eq!(u_start.resulting_hp.current_temp_hp, 20);
        assert_eq!(
            u_start
                .ledger
                .conditions
                .get(&barb)
                .and_then(|s| s.temp_hp_pools.get(UNCHAINED_RAGE_TEMP_HP_POOL))
                .map(|p| p.remaining),
            Some(20)
        );

        // Take 91 damage: 20 absorbed by temp HP, 71 lethal -> current_hp = 9, temp_hp = 0 (or say 4 temp left, 5 cur).
        let mut wounded_unchained = u_start.resulting_hp;
        wounded_unchained.current_hp = 5;
        wounded_unchained.current_temp_hp = 4;
        let u_end = match cease_rage(&u_start.ledger, &barb, &unchained, wounded_unchained) {
            Ok(v) => v,
            Err(err) => panic!("Unchained cease_rage failed: {err}"),
        };
        assert_eq!(u_end.hp_outcome.resulting_hp.current_hp, 5);
        assert_eq!(u_end.hp_outcome.resulting_hp.current_temp_hp, 0);
        assert_eq!(u_end.hp_outcome.temp_hp_removed, 4);
        assert!(!u_end.hp_outcome.unconscious);
        assert!(!u_end.hp_outcome.dead);
        assert!(u_end
            .ledger
            .conditions
            .get(&barb)
            .and_then(|s| s.temp_hp_pools.get(UNCHAINED_RAGE_TEMP_HP_POOL))
            .is_none());
    }

    #[test]
    fn skald_use_own_rage_stats_deduplicates_shared_rage_power_deltas() {
        let skald = ActorId::new("skald");
        let barb = ActorId::new("barbarian");
        // Skald 4 shares Beast Totem (+3 NA) + Reckless Abandon (+2/-2) + Superstition (+3).
        let skald_profile = SkaldInspiredRageProfile {
            skald_level: 4,
            charisma_modifier: 3,
            extra_performance_feats: 0,
            has_lingering_performance: false,
            radius_feet: 30,
            shared_rage_powers: vec![
                beast_totem_rider(4),
                reckless_abandon_rider(4),
                superstition_rider(4),
            ],
            skald_owned_features: BTreeSet::from([
                "rage_power:beast_totem".to_string(),
                "rage_power:reckless_abandon".to_string(),
                "rage_power:superstition".to_string(),
            ]),
        };

        let started =
            match start_skald_inspired_rage(&EncounterLedger::new(), &skald, &skald_profile) {
                Ok(v) => v,
                Err(err) => panic!("start Skald Inspired Rage failed: {err}"),
            };
        let mut ledger = started.ledger;
        assert!(set_inspired_rage_consent(
            &mut ledger,
            barb.clone(),
            AuraConsent::UseOwnRageStats,
            true
        )
        .is_ok());

        // Barbarian 12 ALSO owns Beast Totem (+5 NA) and Reckless Abandon (+4/-4), but NOT Superstition.
        let barb_ally = AllyRageProfile {
            actor: barb,
            hit_dice: 12,
            own_rage: Some(RageProfile {
                edition: RageEdition::Pf1Core,
                barbarian_level: 12,
                hit_dice: 12,
                base_con_score: 16,
                extra_rage_feats: 0,
                tireless_override: false,
            }),
            own_rage_powers: vec![beast_totem_rider(12), reckless_abandon_rider(12)],
            own_features: BTreeSet::from([
                "rage_power:beast_totem".to_string(),
                "rage_power:reckless_abandon".to_string(),
            ]),
            can_cast_while_raging: false,
        };

        let resolved =
            match resolve_inspired_rage_for_actor(&ledger, &skald, &skald_profile, &barb_ally) {
                Ok(v) => v,
                Err(err) => panic!("resolve_inspired_rage_for_actor failed: {err}"),
            };

        assert_eq!(
            resolved.applied_riders,
            vec![
                "rage_power:beast_totem".to_string(),
                "rage_power:reckless_abandon".to_string(),
                "rage_power:superstition".to_string(),
            ]
        );
        // Zero double-stacking: only the Barbarian's own Beast Totem (+5 NA) and Reckless Abandon (+4/-4) appear!
        let na_deltas: Vec<i32> = resolved
            .applied_deltas
            .iter()
            .filter(|d| d.channel.as_str() == "ac.natural_armor_increase")
            .map(|d| d.amount)
            .collect();
        assert_eq!(na_deltas, vec![5]);

        let ra_atk_deltas: Vec<i32> = resolved
            .applied_deltas
            .iter()
            .filter(|d| d.channel.as_str() == "combat.attack")
            .map(|d| d.amount)
            .collect();
        assert_eq!(ra_atk_deltas, vec![4]);

        // Unowned Superstition (+3) from Skald is still inherited cleanly.
        assert!(resolved
            .applied_deltas
            .contains(&ChannelDelta::new("save.vs_magic", "morale", 3)));
    }
}
