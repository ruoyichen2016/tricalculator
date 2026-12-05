//! Weighted `ConcurrencySlot` multi-active groups (`cap = 1 -> 2 -> 3` with explicit
//! `ParamSpec::EvictFromGroup` when `cap >= 2`) for Inquisitor Judgments and Psionic
//! Mantles / Divine Mind Psychic Auras bridged onto [`EncounterLedger`].

use crate::{
    divine_mind::aura_engine::AuraContext,
    mechanism_vm::{
        evaluate_mechanism_card, InvocationParams, MechanismCard, MechanismEvalContext,
        MechanismVm, VmEvent, VmInvokeRequest, VmStep,
    },
    CharacterDraft, Engine, EngineError, EngineResult,
};
use pcgen_core::{
    coords::AuraSourceKey,
    encounter_ledger::{ClockInstanceKey, EncounterLedger, LedgerError, StartClockRequest},
    magic::DivineMindAura,
    mechanisms::{
        ActionEconomyCost, ActorId, AuraProjectionSpec, ChannelDelta, ClockSpec,
        ConcurrencyGroupId, ConcurrencySlot, HookTag, MechanismAtom, MechanismId, MechanismSpec,
        ParamSpec, PoolId, PoolKind, PoolResetCadence, PoolSpec, ReplacePolicy,
    },
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Canonical concurrency group for Inquisitor Judgments (`cap = 1 -> 2 -> 3`).
pub const INQUISITOR_JUDGMENT_GROUP: &str = "inquisitor_judgment";
/// Daily judgment uses pool (`1 + level / 3`).
pub const INQUISITOR_JUDGMENT_POOL: &str = "inquisitor_judgment_uses";
/// Open invoke hook emitted whenever an Inquisitor Judgment activates.
pub const INQUISITOR_JUDGMENT_HOOK: &str = "inquisitor_judgment";
/// Canonical concurrency group for Divine Mind Psychic Auras (`cap = 1 -> 2 -> 3`).
pub const DIVINE_MIND_AURA_GROUP: &str = "divine_mind_psychic_aura";
/// Canonical concurrency group for Psionic Mantle stance/focus slots.
pub const PSIONIC_MANTLE_GROUP: &str = "psionic_mantle_stance";
/// Clock ID tracking active psionic focus inside `EncounterLedger`.
pub const PSIONIC_FOCUS_CLOCK_ID: &str = "psionic_focus";

/// Canonical PF1 Inquisitor Judgment varieties occupying `"inquisitor_judgment"`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InquisitorJudgmentKind {
    Destruction,
    Healing,
    Justice,
    Piercing,
    Protection,
    Purity,
    Resiliency,
    Resistance,
    Smiting,
}

impl InquisitorJudgmentKind {
    /// Stable [`ClockSpec::clock_id`] used in `EncounterLedger.sustained_clocks`.
    pub const fn clock_id(self) -> &'static str {
        match self {
            Self::Destruction => "judgment_destruction",
            Self::Healing => "judgment_healing",
            Self::Justice => "judgment_justice",
            Self::Piercing => "judgment_piercing",
            Self::Protection => "judgment_protection",
            Self::Purity => "judgment_purity",
            Self::Resiliency => "judgment_resiliency",
            Self::Resistance => "judgment_resistance",
            Self::Smiting => "judgment_smiting",
        }
    }

    /// Stable [`MechanismSpec::id`].
    pub const fn mechanism_id(self) -> &'static str {
        match self {
            Self::Destruction => "inquisitor:judgment_destruction",
            Self::Healing => "inquisitor:judgment_healing",
            Self::Justice => "inquisitor:judgment_justice",
            Self::Piercing => "inquisitor:judgment_piercing",
            Self::Protection => "inquisitor:judgment_protection",
            Self::Purity => "inquisitor:judgment_purity",
            Self::Resiliency => "inquisitor:judgment_resiliency",
            Self::Resistance => "inquisitor:judgment_resistance",
            Self::Smiting => "inquisitor:judgment_smiting",
        }
    }

    /// Human-readable Judgment display label.
    pub const fn display_name(self) -> &'static str {
        match self {
            Self::Destruction => "Judgment: Destruction",
            Self::Healing => "Judgment: Healing",
            Self::Justice => "Judgment: Justice",
            Self::Piercing => "Judgment: Piercing",
            Self::Protection => "Judgment: Protection",
            Self::Purity => "Judgment: Purity",
            Self::Resiliency => "Judgment: Resiliency",
            Self::Resistance => "Judgment: Resistance",
            Self::Smiting => "Judgment: Smiting",
        }
    }

    /// All 9 canonical Judgments in deterministic order.
    pub const fn all() -> &'static [Self] {
        &[
            Self::Destruction,
            Self::Healing,
            Self::Justice,
            Self::Piercing,
            Self::Protection,
            Self::Purity,
            Self::Resiliency,
            Self::Resistance,
            Self::Smiting,
        ]
    }

    /// Reverse-lookup a Judgment from its `clock_id`.
    pub fn from_clock_id(clock_id: &str) -> Option<Self> {
        Self::all()
            .iter()
            .copied()
            .find(|kind| kind.clock_id() == clock_id)
    }

    /// Level-scaled sacred/profane channel deltas granted while this Judgment is active.
    pub fn granted_deltas(self, inquisitor_level: u32) -> Vec<ChannelDelta> {
        if inquisitor_level == 0 {
            return Vec::new();
        }
        let third_scale = 1 + (inquisitor_level / 3) as i32;
        let fifth_scale = 1 + (inquisitor_level / 5) as i32;
        match self {
            Self::Destruction => vec![ChannelDelta::new("combat.damage", "sacred", third_scale)],
            Self::Healing => vec![ChannelDelta::new(
                "defense.fast_healing",
                "untyped",
                third_scale,
            )],
            Self::Justice => vec![ChannelDelta::new("combat.attack", "sacred", fifth_scale)],
            Self::Piercing => vec![ChannelDelta::new(
                "magic.concentration_and_sr",
                "sacred",
                third_scale,
            )],
            Self::Protection => vec![ChannelDelta::new("ac.total", "sacred", fifth_scale)],
            Self::Purity => vec![ChannelDelta::new("save.all", "sacred", fifth_scale)],
            Self::Resiliency => vec![ChannelDelta::new(
                "defense.dr_magic",
                "untyped",
                fifth_scale,
            )],
            Self::Resistance => vec![ChannelDelta::new(
                "defense.energy_resistance",
                "untyped",
                third_scale.saturating_mul(2),
            )],
            Self::Smiting => {
                let tier = if inquisitor_level >= 10 {
                    3
                } else if inquisitor_level >= 6 {
                    2
                } else {
                    1
                };
                vec![ChannelDelta::new("combat.dr_bypass_tier", "untyped", tier)]
            }
        }
    }
}

/// Active concurrency capacity for Inquisitor Judgments (`1` L1–7, `2` L8–15, `3` L16+).
pub const fn judgment_concurrency_cap(inquisitor_level: u32) -> u32 {
    if inquisitor_level >= 16 {
        3
    } else if inquisitor_level >= 8 {
        2
    } else if inquisitor_level >= 1 {
        1
    } else {
        0
    }
}

/// Daily Inquisitor Judgment uses (`1 + level / 3`, matching PF1 Table: Inquisitor).
pub const fn judgment_daily_uses(inquisitor_level: u32) -> u32 {
    if inquisitor_level == 0 {
        0
    } else {
        1 + inquisitor_level / 3
    }
}

/// Outcome of activating or switching an Inquisitor Judgment in [`EncounterLedger`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JudgmentActivationOutcome {
    pub ledger: EncounterLedger,
    pub clock_id: String,
    pub evicted_occupants: Vec<String>,
    pub daily_use_spent: bool,
    pub occupied_weight: u32,
    pub capacity: u32,
    pub active_judgments: Vec<InquisitorJudgmentKind>,
    pub total_deltas: Vec<ChannelDelta>,
}

/// Compile a declarative [`MechanismSpec`] for an Inquisitor Judgment with weighted concurrency.
///
/// Emits explicit [`ParamSpec::EvictFromGroup`] whenever `cap >= 2` or `weight >= 2` so
/// generic zero-JS forms render an explicit eviction selector rather than radio-replacing.
pub fn build_judgment_spec(
    kind: InquisitorJudgmentKind,
    inquisitor_level: u32,
    weight: u32,
    consumes_daily_use: bool,
) -> MechanismSpec {
    let cap = judgment_concurrency_cap(inquisitor_level);
    let mut spec = MechanismSpec::new(
        kind.mechanism_id(),
        kind.display_name(),
        ActionEconomyCost::Swift,
    );
    spec.description = format!(
        "Inquisitor {} (cap {cap}, weight {weight}, {} uses/day)",
        kind.display_name(),
        judgment_daily_uses(inquisitor_level)
    );
    spec.emits_invoke_hooks
        .push(HookTag::new(INQUISITOR_JUDGMENT_HOOK));
    if cap >= 2 || weight >= 2 {
        spec.params.push(ParamSpec::EvictFromGroup {
            name: "evict_occupants".to_string(),
            label: format!("Evict active Judgment(s) to free weight >= {weight} (cap {cap})"),
            group: ConcurrencyGroupId::new(INQUISITOR_JUDGMENT_GROUP),
            required_weight: weight,
        });
    }
    if consumes_daily_use {
        spec.atoms.push(MechanismAtom::Pool(PoolSpec {
            pool_id: PoolId::new(INQUISITOR_JUDGMENT_POOL),
            max_charges: judgment_daily_uses(inquisitor_level),
            spend_cost: 1,
            cadence: PoolResetCadence::Daily,
            kind: PoolKind::DiscreteUses,
            clamp_to_remaining: false,
        }));
    }
    spec.atoms.push(MechanismAtom::Clock(ClockSpec {
        clock_id: kind.clock_id().to_string(),
        display_name: kind.display_name().to_string(),
        max_duration_rounds: None,
        upkeep_pool: None,
        upkeep_cost_per_round: 0,
        linger_rounds: 0,
        concurrency: Some(ConcurrencySlot::new(
            INQUISITOR_JUDGMENT_GROUP,
            weight,
            ReplacePolicy::NormalCease,
        )),
        on_cease_conditions: Vec::new(),
    }));
    spec
}

/// Configure `EncounterLedger` concurrency cap for `actor`'s `"inquisitor_judgment"` group.
pub fn configure_judgment_cap(
    ledger: &mut EncounterLedger,
    actor: ActorId,
    inquisitor_level: u32,
) -> u32 {
    let cap = judgment_concurrency_cap(inquisitor_level);
    if cap > 0 {
        ledger.set_concurrency_cap(
            actor,
            ConcurrencyGroupId::new(INQUISITOR_JUDGMENT_GROUP),
            cap,
        );
    }
    cap
}

/// Activate (or switch into) an Inquisitor Judgment via [`MechanismVm::start`].
///
/// - When no judgments are currently active in the encounter, consumes 1 daily use.
/// - While judgments are already active, adding a Second/Third Judgment or swapping as a
///   Swift action consumes 0 additional daily uses (PF1 RAW).
/// - When `cap == 1 && weight == 1`: radio auto-replaces without requiring `evict_ids`.
/// - When `cap >= 2` (or weighted overflow): requires explicit `evict_ids` whose weights
///   cover the overflow, failing with `ConcurrencyEvictionRequired` otherwise.
pub fn activate_inquisitor_judgment(
    ledger: &EncounterLedger,
    actor: &ActorId,
    kind: InquisitorJudgmentKind,
    inquisitor_level: u32,
    weight: u32,
    evict_ids: &[String],
) -> EngineResult<JudgmentActivationOutcome> {
    let cap = judgment_concurrency_cap(inquisitor_level);
    if cap == 0 || weight == 0 {
        return Err(EngineError::rule_failure(
            "Inquisitor Judgment requires at least Inquisitor level 1 and positive slot weight",
        ));
    }
    if weight > cap {
        return Err(EngineError::rule_failure(format!(
            "Judgment weight {weight} exceeds concurrency cap {cap}"
        )));
    }
    let clock_id = kind.clock_id();
    let existing_key = ClockInstanceKey::new(actor.clone(), clock_id);
    if ledger
        .sustained_clocks
        .get(&existing_key)
        .is_some_and(|state| state.active)
    {
        return Err(EngineError::rule_failure(format!(
            "{} is already active; each concurrent Judgment must be distinct",
            kind.display_name()
        )));
    }

    let mut staged = ledger.clone();
    let group = ConcurrencyGroupId::new(INQUISITOR_JUDGMENT_GROUP);
    staged.set_concurrency_cap(actor.clone(), group.clone(), cap);
    let consumes_daily_use = staged.group_occupancy(actor, &group) == 0;
    let spec = build_judgment_spec(kind, inquisitor_level, weight, consumes_daily_use);

    let step = MechanismVm::start(
        &staged,
        VmInvokeRequest {
            actor: actor.clone(),
            spec,
            open_riders: Vec::new(),
            owned_features: BTreeSet::new(),
            flex_catalog: Vec::new(),
            params: InvocationParams {
                evict_ids: evict_ids.to_vec(),
                ..InvocationParams::default()
            },
        },
    )?;

    let outcome = match step {
        VmStep::Complete(done) => *done,
        VmStep::AwaitRoll { request, .. } => {
            return Err(EngineError::rule_failure(format!(
                "Unexpected roll pause '{}' during Judgment activation",
                request.request_id
            )));
        }
    };

    let daily_use_spent = outcome
        .events
        .iter()
        .any(|ev| matches!(ev, VmEvent::PoolSpent { amount, .. } if *amount > 0));
    let active_judgments = collect_active_judgments(&outcome.ledger, actor);
    let total_deltas = active_judgments
        .iter()
        .flat_map(|j| j.granted_deltas(inquisitor_level))
        .collect();
    let occupied_weight = outcome.ledger.group_occupancy(actor, &group);

    Ok(JudgmentActivationOutcome {
        ledger: outcome.ledger,
        clock_id: clock_id.to_string(),
        evicted_occupants: outcome.evicted_occupants,
        daily_use_spent,
        occupied_weight,
        capacity: cap,
        active_judgments,
        total_deltas,
    })
}

/// Cease all active Inquisitor Judgments for `actor` (e.g. at end of combat).
pub fn end_all_inquisitor_judgments(
    ledger: &EncounterLedger,
    actor: &ActorId,
) -> EngineResult<EncounterLedger> {
    let mut updated = ledger.clone();
    let group = ConcurrencyGroupId::new(INQUISITOR_JUDGMENT_GROUP);
    let clock_ids: Vec<String> = updated
        .group_occupants(actor, &group)
        .into_iter()
        .filter_map(|occ| occ.occupant_id.strip_prefix("clock:").map(str::to_string))
        .collect();
    for clock_id in clock_ids {
        updated
            .cease_clock(actor, &clock_id)
            .map_err(map_ledger_error)?;
    }
    Ok(updated)
}

/// List all currently active [`InquisitorJudgmentKind`]s for `actor`.
pub fn collect_active_judgments(
    ledger: &EncounterLedger,
    actor: &ActorId,
) -> Vec<InquisitorJudgmentKind> {
    let group = ConcurrencyGroupId::new(INQUISITOR_JUDGMENT_GROUP);
    ledger
        .group_occupants(actor, &group)
        .into_iter()
        .filter_map(|occ| occ.occupant_id.strip_prefix("clock:").map(str::to_string))
        .filter_map(|cid| InquisitorJudgmentKind::from_clock_id(&cid))
        .collect()
}

/// Evaluate static [`MechanismCard`]s for a set of Inquisitor Judgments against `ledger`.
pub fn evaluate_judgment_cards(
    ledger: &EncounterLedger,
    actor: &ActorId,
    inquisitor_level: u32,
    kinds: &[InquisitorJudgmentKind],
) -> Vec<MechanismCard> {
    let group = ConcurrencyGroupId::new(INQUISITOR_JUDGMENT_GROUP);
    let consumes_daily_use = ledger.group_occupancy(actor, &group) == 0;
    let specs: Vec<MechanismSpec> = kinds
        .iter()
        .map(|&kind| build_judgment_spec(kind, inquisitor_level, 1, consumes_daily_use))
        .collect();
    let known_actors = vec![actor.clone()];
    let owned = BTreeSet::new();
    let catalogs = BTreeMap::new();
    let ctx = MechanismEvalContext {
        actor,
        mechanisms: &specs,
        ledger,
        known_actors: &known_actors,
        owned_features: &owned,
        flex_catalogs: &catalogs,
    };
    specs
        .iter()
        .map(|spec| evaluate_mechanism_card(&ctx, spec))
        .collect()
}

/// Stable slug for each [`DivineMindAura`] variant used in `EncounterLedger` IDs.
pub const fn divine_mind_aura_slug(aura: DivineMindAura) -> &'static str {
    match aura {
        DivineMindAura::Attack => "attack",
        DivineMindAura::Defense => "defense",
        DivineMindAura::Perception => "perception",
        DivineMindAura::Conflict => "conflict",
        DivineMindAura::Time => "time",
        DivineMindAura::Good => "good",
        DivineMindAura::Evil => "evil",
        DivineMindAura::Magic => "magic",
        DivineMindAura::Law => "law",
        DivineMindAura::Chaos => "chaos",
        DivineMindAura::Guardian => "guardian",
        DivineMindAura::Knowledge => "knowledge",
        DivineMindAura::Deception => "deception",
        DivineMindAura::PainAndSuffering => "pain_and_suffering",
        DivineMindAura::PhysicalPower => "physical_power",
        DivineMindAura::Freedom => "freedom",
        DivineMindAura::Life => "life",
        DivineMindAura::MentalPower => "mental_power",
        DivineMindAura::Communication => "communication",
        DivineMindAura::Death => "death",
        DivineMindAura::ThePlanes => "the_planes",
        DivineMindAura::Justice => "justice",
        DivineMindAura::Energy => "energy",
        DivineMindAura::Creation => "creation",
        DivineMindAura::NaturalWorld => "natural_world",
        DivineMindAura::Repose => "repose",
        DivineMindAura::Force => "force",
        DivineMindAura::Elements => "elements",
        DivineMindAura::LightAndDarkness => "light_and_darkness",
        DivineMindAura::CorruptionAndMadness => "corruption_and_madness",
        DivineMindAura::Destruction => "destruction",
        DivineMindAura::Fate => "fate",
        DivineMindAura::Consumption => "consumption",
    }
}

/// Stable `clock_id` for a Divine Mind Psychic Aura inside `EncounterLedger`.
pub fn divine_mind_aura_clock_id(aura: DivineMindAura) -> String {
    format!("divine_mind_aura_{}", divine_mind_aura_slug(aura))
}

/// Stable [`AuraSourceKey`] for a Divine Mind Psychic Aura inside `EncounterLedger`.
pub fn divine_mind_aura_source_key(aura: DivineMindAura) -> AuraSourceKey {
    AuraSourceKey::new(format!("divine_mind:{}", divine_mind_aura_slug(aura)))
}

/// Compile a declarative [`MechanismSpec`] for a Divine Mind Psychic Aura bridged onto
/// `ConcurrencySlot { group: "divine_mind_psychic_aura", weight: 1 }` (`cap = 1 -> 2 -> 3`).
pub fn build_divine_mind_aura_spec(
    aura: DivineMindAura,
    divine_mind_level: u32,
    action_cost: ActionEconomyCost,
) -> MechanismSpec {
    let cap = AuraContext::capacity_for_level(divine_mind_level) as u32;
    let radius = AuraContext::radius_for_level(divine_mind_level);
    let slug = divine_mind_aura_slug(aura);
    let clock_id = divine_mind_aura_clock_id(aura);
    let hostile = aura == DivineMindAura::CorruptionAndMadness;
    let basic_bonus = 1 + (divine_mind_level.min(20) / 5) as i32;

    let granted_deltas = match aura {
        DivineMindAura::Attack => vec![
            ChannelDelta::new("combat.attack", "morale", basic_bonus),
            ChannelDelta::new("combat.damage", "morale", basic_bonus),
        ],
        DivineMindAura::Defense => vec![ChannelDelta::new("ac.total", "morale", basic_bonus)],
        DivineMindAura::Perception => vec![
            ChannelDelta::new("initiative", "morale", basic_bonus),
            ChannelDelta::new("skill.perception", "morale", basic_bonus),
        ],
        DivineMindAura::Time => vec![
            ChannelDelta::new("initiative", "untyped", 1),
            ChannelDelta::new("save.reflex", "untyped", 1),
        ],
        _ => Vec::new(),
    };

    let mut spec = MechanismSpec::new(
        format!("divine_mind:{slug}"),
        format!("Psychic Aura: {aura:?}"),
        action_cost,
    );
    spec.description =
        format!("Divine Mind Psychic Aura ({aura:?}, radius {radius} ft, concurrency cap {cap})");
    if cap >= 2 {
        spec.params.push(ParamSpec::EvictFromGroup {
            name: "evict_occupants".to_string(),
            label: format!("Evict active Psychic Aura (cap {cap})"),
            group: ConcurrencyGroupId::new(DIVINE_MIND_AURA_GROUP),
            required_weight: 1,
        });
    }
    spec.atoms.push(MechanismAtom::Clock(ClockSpec {
        clock_id: clock_id.clone(),
        display_name: format!("Psychic Aura: {aura:?}"),
        max_duration_rounds: None,
        upkeep_pool: None,
        upkeep_cost_per_round: 0,
        linger_rounds: 0,
        concurrency: Some(ConcurrencySlot::new(
            DIVINE_MIND_AURA_GROUP,
            1,
            ReplacePolicy::NormalCease,
        )),
        on_cease_conditions: Vec::new(),
    }));
    spec.atoms
        .push(MechanismAtom::AuraProjection(AuraProjectionSpec {
            source_key: divine_mind_aura_source_key(aura),
            radius_feet: radius,
            affects_self: !hostile,
            affects_allies: !hostile,
            affects_enemies: hostile,
            requires_consent: false,
            own_rage_override_allowed: false,
            shared_clock_id: Some(clock_id),
            granted_deltas,
            shared_rider_clocks: Vec::new(),
        }));
    spec
}

/// Outcome of activating a Divine Mind Psychic Aura inside [`EncounterLedger`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DivineMindAuraLedgerOutcome {
    pub ledger: EncounterLedger,
    pub clock_id: String,
    pub evicted_occupants: Vec<String>,
    pub occupied_weight: u32,
    pub capacity: u32,
}

/// Activate a Divine Mind Psychic Aura through [`MechanismVm::start`], enforcing `cap = 1 -> 2 -> 3`
/// (`1` L1–9, `2` L10–19, `3` L20+) and deactivating evicted auras in Table 6 (`active_auras`).
pub fn activate_divine_mind_aura_in_ledger(
    ledger: &EncounterLedger,
    actor: &ActorId,
    aura: DivineMindAura,
    divine_mind_level: u32,
    action_cost: ActionEconomyCost,
    evict_ids: &[String],
) -> EngineResult<DivineMindAuraLedgerOutcome> {
    if divine_mind_level == 0 {
        return Err(EngineError::rule_failure(
            "Divine Mind Psychic Aura requires at least 1 Divine Mind level",
        ));
    }
    let clock_id = divine_mind_aura_clock_id(aura);
    let existing_key = ClockInstanceKey::new(actor.clone(), clock_id.clone());
    if ledger
        .sustained_clocks
        .get(&existing_key)
        .is_some_and(|state| state.active)
    {
        return Err(EngineError::rule_failure(format!(
            "Psychic Aura {aura:?} is already active"
        )));
    }

    let cap = AuraContext::capacity_for_level(divine_mind_level) as u32;
    let group = ConcurrencyGroupId::new(DIVINE_MIND_AURA_GROUP);
    let mut staged = ledger.clone();
    staged.set_concurrency_cap(actor.clone(), group.clone(), cap);
    let spec = build_divine_mind_aura_spec(aura, divine_mind_level, action_cost);

    let step = MechanismVm::start(
        &staged,
        VmInvokeRequest {
            actor: actor.clone(),
            spec,
            open_riders: Vec::new(),
            owned_features: BTreeSet::new(),
            flex_catalog: Vec::new(),
            params: InvocationParams {
                evict_ids: evict_ids.to_vec(),
                ..InvocationParams::default()
            },
        },
    )?;

    let mut outcome = match step {
        VmStep::Complete(done) => *done,
        VmStep::AwaitRoll { request, .. } => {
            return Err(EngineError::rule_failure(format!(
                "Unexpected roll pause '{}' activating Psychic Aura",
                request.request_id
            )));
        }
    };

    for evicted in &outcome.evicted_occupants {
        if let Some(evicted_clock) = evicted.strip_prefix("clock:") {
            if let Some(slug) = evicted_clock.strip_prefix("divine_mind_aura_") {
                let source_key = AuraSourceKey::new(format!("divine_mind:{slug}"));
                if let Some(active_aura) = outcome.ledger.active_auras.get_mut(&source_key) {
                    active_aura.active = false;
                }
            }
        }
    }

    let occupied_weight = outcome.ledger.group_occupancy(actor, &group);
    Ok(DivineMindAuraLedgerOutcome {
        ledger: outcome.ledger,
        clock_id,
        evicted_occupants: outcome.evicted_occupants,
        occupied_weight,
        capacity: cap,
    })
}

/// Summary produced when bridging `CharacterDraft`'s legacy psionic mantle & aura state onto
/// `EncounterLedger` concurrency groups.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PsionicLedgerSyncSummary {
    pub divine_mind_cap: u32,
    pub active_divine_mind_auras: Vec<DivineMindAura>,
    pub mantle_stance_cap: u32,
    pub acquired_mantles: Vec<String>,
    pub psionic_focus_active: bool,
}

/// Bridge `draft`'s Psionic Mantles, Divine Mind Psychic Auras, and Psionic Focus onto
/// `ledger`'s concurrency groups (`"divine_mind_psychic_aura"` and `"psionic_mantle_stance"`).
pub fn sync_psionics_to_ledger(
    draft: &CharacterDraft,
    ledger: &mut EncounterLedger,
) -> EngineResult<PsionicLedgerSyncSummary> {
    let actor = ActorId::new("self");
    let dm_level = draft.level_in_class("Divine Mind");
    let dm_cap = if dm_level > 0 {
        AuraContext::capacity_for_level(dm_level) as u32
    } else {
        0
    };

    // 1) Bridge Divine Mind Psychic Auras (cap = 1 -> 2 -> 3)
    let dm_group = ConcurrencyGroupId::new(DIVINE_MIND_AURA_GROUP);
    if dm_cap > 0 {
        ledger.set_concurrency_cap(actor.clone(), dm_group.clone(), dm_cap);
    }
    let old_dm_clocks: Vec<String> = ledger
        .group_occupants(&actor, &dm_group)
        .into_iter()
        .filter_map(|occ| occ.occupant_id.strip_prefix("clock:").map(str::to_string))
        .collect();
    for cid in old_dm_clocks {
        ledger.cease_clock(&actor, &cid).map_err(map_ledger_error)?;
        if let Some(slug) = cid.strip_prefix("divine_mind_aura_") {
            let source_key = AuraSourceKey::new(format!("divine_mind:{slug}"));
            if let Some(active_aura) = ledger.active_auras.get_mut(&source_key) {
                active_aura.active = false;
            }
        }
    }

    let suppressed = draft
        .class_play
        .psionics
        .divine_mind_aura_suppression
        .is_some();
    let mut synced_auras = Vec::new();
    if dm_cap > 0 && !suppressed {
        if let Some(state) = &draft.class_play.psionics.divine_mind_auras {
            let action = if dm_level >= 18 {
                ActionEconomyCost::Swift
            } else if dm_level >= 14 {
                ActionEconomyCost::Move
            } else {
                ActionEconomyCost::Standard
            };
            for &aura in &state.active {
                let res = activate_divine_mind_aura_in_ledger(
                    ledger,
                    &actor,
                    aura,
                    dm_level,
                    action,
                    &[],
                )?;
                *ledger = res.ledger;
                synced_auras.push(aura);
            }
        }
    }

    // 2) Bridge Psionic Mantles (Ardent + Divine Mind) and Psionic Focus clock
    let mut mantles = BTreeSet::new();
    for rec in draft.ardent_mantles.values() {
        mantles.insert(rec.mantle.clone());
    }
    for rec in draft.divine_mind_mantles.values() {
        mantles.insert(rec.mantle.clone());
    }
    let mantle_cap = if draft.level_in_class("Ardent") > 0 {
        2
    } else if !mantles.is_empty() {
        1
    } else {
        0
    };
    let mantle_group = ConcurrencyGroupId::new(PSIONIC_MANTLE_GROUP);
    if mantle_cap > 0 {
        ledger.set_concurrency_cap(actor.clone(), mantle_group, mantle_cap);
    }

    let psionic_focus_active = crate::psionic_focus::focused(&draft.class_play);
    if psionic_focus_active {
        ledger
            .start_clock(StartClockRequest {
                actor: actor.clone(),
                clock_id: PSIONIC_FOCUS_CLOCK_ID.to_string(),
                mechanism_id: MechanismId::new("psionics:focus"),
                display_name: "Psionic Focus".to_string(),
                concurrency: None,
                max_duration_rounds: None,
                linger_rounds: 0,
                on_cease_conditions: Vec::new(),
                evict_ids: Vec::new(),
            })
            .map_err(map_ledger_error)?;
    } else {
        ledger
            .cease_clock(&actor, PSIONIC_FOCUS_CLOCK_ID)
            .map_err(map_ledger_error)?;
    }

    Ok(PsionicLedgerSyncSummary {
        divine_mind_cap: dm_cap,
        active_divine_mind_auras: synced_auras,
        mantle_stance_cap: mantle_cap,
        acquired_mantles: mantles.into_iter().collect(),
        psionic_focus_active,
    })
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

impl Engine {
    /// Bridge `draft`'s Psionic Mantles, Divine Mind Psychic Auras, and Psionic Focus into
    /// a cloned [`EncounterLedger`].
    pub fn sync_psionics_encounter_ledger(
        &self,
        draft: &CharacterDraft,
    ) -> EngineResult<(EncounterLedger, PsionicLedgerSyncSummary)> {
        let mut ledger = draft.encounter_ledger.clone();
        let summary = sync_psionics_to_ledger(draft, &mut ledger)?;
        Ok((ledger, summary))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mechanism_vm::{CardParamSchema, ConcurrencyResolutionMode};
    use pcgen_core::{
        advancement::AdvancementFrame,
        ardent::{ArdentLearningLevel, ArdentMantle},
        character::{DivineMindMantle, DivineMindPatron},
        class_play::{SceneActor, TargetBody, TargetPath},
        magic::{DivineMindAuraState, PsionicFocus, PsionicReserve},
    };

    #[test]
    fn inquisitor_judgment_cap_1_radio_and_cap_2_second_judgment_eviction() {
        let inq = ActorId::new("inquisitor");

        // 1) Level 5 Inquisitor (cap == 1): radio auto-replaces without evict_ids.
        assert_eq!(judgment_concurrency_cap(5), 1);
        assert_eq!(judgment_daily_uses(5), 2);
        let j1 = match activate_inquisitor_judgment(
            &EncounterLedger::new(),
            &inq,
            InquisitorJudgmentKind::Destruction,
            5,
            1,
            &[],
        ) {
            Ok(v) => v,
            Err(err) => panic!("L5 Judgment 1 failed: {err}"),
        };
        assert!(j1.daily_use_spent);
        assert_eq!(j1.occupied_weight, 1);

        let j2 = match activate_inquisitor_judgment(
            &j1.ledger,
            &inq,
            InquisitorJudgmentKind::Justice,
            5,
            1,
            &[],
        ) {
            Ok(v) => v,
            Err(err) => panic!("L5 radio swap failed: {err}"),
        };
        assert!(!j2.daily_use_spent);
        assert_eq!(
            j2.evicted_occupants,
            vec!["clock:judgment_destruction".to_string()]
        );
        assert_eq!(j2.active_judgments, vec![InquisitorJudgmentKind::Justice]);

        // 2) Level 8 Inquisitor (Second Judgment, cap == 2): explicit EvictFromGroup on 3rd.
        let mut l8_ledger = EncounterLedger::new();
        configure_judgment_cap(&mut l8_ledger, inq.clone(), 8);
        let a1 = match activate_inquisitor_judgment(
            &l8_ledger,
            &inq,
            InquisitorJudgmentKind::Destruction,
            8,
            1,
            &[],
        ) {
            Ok(v) => v,
            Err(err) => panic!("L8 J1 failed: {err}"),
        };
        let a2 = match activate_inquisitor_judgment(
            &a1.ledger,
            &inq,
            InquisitorJudgmentKind::Justice,
            8,
            1,
            &[],
        ) {
            Ok(v) => v,
            Err(err) => panic!("L8 J2 failed: {err}"),
        };
        assert!(a1.daily_use_spent && !a2.daily_use_spent);
        assert_eq!(a2.occupied_weight, 2);

        let cards =
            evaluate_judgment_cards(&a2.ledger, &inq, 8, &[InquisitorJudgmentKind::Protection]);
        assert_eq!(
            cards[0].concurrency_status.as_ref().map(|c| &c.resolution),
            Some(&ConcurrencyResolutionMode::RequiresExplicitEviction { weight_to_free: 1 })
        );
        assert!(cards[0].params.iter().any(|p| matches!(
            p,
            CardParamSchema::EvictFromGroup {
                weight_to_free: 1,
                occupants,
                ..
            } if occupants.len() == 2
        )));

        assert!(activate_inquisitor_judgment(
            &a2.ledger,
            &inq,
            InquisitorJudgmentKind::Protection,
            8,
            1,
            &[]
        )
        .is_err());

        let a3 = match activate_inquisitor_judgment(
            &a2.ledger,
            &inq,
            InquisitorJudgmentKind::Protection,
            8,
            1,
            &["clock:judgment_destruction".to_string()],
        ) {
            Ok(v) => v,
            Err(err) => panic!("L8 explicit eviction failed: {err}"),
        };
        assert_eq!(
            a3.evicted_occupants,
            vec!["clock:judgment_destruction".to_string()]
        );
        assert_eq!(a3.occupied_weight, 2);
        assert_eq!(
            a3.active_judgments,
            vec![
                InquisitorJudgmentKind::Justice,
                InquisitorJudgmentKind::Protection
            ]
        );
    }

    #[test]
    fn inquisitor_third_judgment_cap_3_and_weighted_multi_eviction() {
        let inq = ActorId::new("inquisitor");
        let mut l16_ledger = EncounterLedger::new();
        configure_judgment_cap(&mut l16_ledger, inq.clone(), 16);

        let b1 = match activate_inquisitor_judgment(
            &l16_ledger,
            &inq,
            InquisitorJudgmentKind::Destruction,
            16,
            1,
            &[],
        ) {
            Ok(v) => v,
            Err(err) => panic!("L16 J1 failed: {err}"),
        };
        let b2 = match activate_inquisitor_judgment(
            &b1.ledger,
            &inq,
            InquisitorJudgmentKind::Justice,
            16,
            1,
            &[],
        ) {
            Ok(v) => v,
            Err(err) => panic!("L16 J2 failed: {err}"),
        };
        let b3 = match activate_inquisitor_judgment(
            &b2.ledger,
            &inq,
            InquisitorJudgmentKind::Purity,
            16,
            1,
            &[],
        ) {
            Ok(v) => v,
            Err(err) => panic!("L16 J3 failed: {err}"),
        };
        assert_eq!(b3.occupied_weight, 3);
        assert_eq!(b3.capacity, 3);

        // Weighted dual-slot stance/judgment (weight == 2) at 3/3 requires freeing weight >= 2.
        assert!(activate_inquisitor_judgment(
            &b3.ledger,
            &inq,
            InquisitorJudgmentKind::Protection,
            16,
            2,
            &["clock:judgment_destruction".to_string()]
        )
        .is_err());

        let weighted = match activate_inquisitor_judgment(
            &b3.ledger,
            &inq,
            InquisitorJudgmentKind::Protection,
            16,
            2,
            &[
                "clock:judgment_destruction".to_string(),
                "clock:judgment_purity".to_string(),
            ],
        ) {
            Ok(v) => v,
            Err(err) => panic!("L16 weight-2 eviction failed: {err}"),
        };
        assert_eq!(weighted.occupied_weight, 3);
        assert_eq!(weighted.evicted_occupants.len(), 2);

        let ended = match end_all_inquisitor_judgments(&weighted.ledger, &inq) {
            Ok(l) => l,
            Err(err) => panic!("end_all_inquisitor_judgments failed: {err}"),
        };
        assert_eq!(
            ended.group_occupancy(&inq, &ConcurrencyGroupId::new(INQUISITOR_JUDGMENT_GROUP)),
            0
        );
    }

    #[test]
    fn divine_mind_psychic_auras_and_psionic_mantles_bridge_onto_encounter_ledger() {
        let actor = ActorId::new("self");

        // Level 10 Divine Mind (cap == 2) enforces explicit EvictFromGroup when adding a 3rd aura!
        let l10_base = EncounterLedger::new();
        let r1 = match activate_divine_mind_aura_in_ledger(
            &l10_base,
            &actor,
            DivineMindAura::Attack,
            10,
            ActionEconomyCost::Standard,
            &[],
        ) {
            Ok(v) => v,
            Err(err) => panic!("DM aura 1 failed: {err}"),
        };
        let r2 = match activate_divine_mind_aura_in_ledger(
            &r1.ledger,
            &actor,
            DivineMindAura::Defense,
            10,
            ActionEconomyCost::Standard,
            &[],
        ) {
            Ok(v) => v,
            Err(err) => panic!("DM aura 2 failed: {err}"),
        };
        assert_eq!(r2.occupied_weight, 2);
        assert_eq!(r2.capacity, 2);
        assert!(activate_divine_mind_aura_in_ledger(
            &r2.ledger,
            &actor,
            DivineMindAura::Perception,
            10,
            ActionEconomyCost::Standard,
            &[]
        )
        .is_err());

        let r3 = match activate_divine_mind_aura_in_ledger(
            &r2.ledger,
            &actor,
            DivineMindAura::Perception,
            10,
            ActionEconomyCost::Standard,
            &["clock:divine_mind_aura_attack".to_string()],
        ) {
            Ok(v) => v,
            Err(err) => panic!("DM aura explicit eviction failed: {err}"),
        };
        assert_eq!(r3.occupied_weight, 2);
        assert_eq!(
            r3.ledger
                .active_auras
                .get(&divine_mind_aura_source_key(DivineMindAura::Attack))
                .map(|a| a.active),
            Some(false)
        );
        assert_eq!(
            r3.ledger
                .active_auras
                .get(&divine_mind_aura_source_key(DivineMindAura::Perception))
                .map(|a| a.active),
            Some(true)
        );

        // Bridge a multiclass Divine Mind 20 / Ardent 1 draft onto EncounterLedger!
        let mut draft = CharacterDraft {
            alignment: "LG".into(),
            ..Default::default()
        };
        for lvl in 1..=20 {
            draft
                .advancement
                .push(AdvancementFrame::single(lvl, "Divine Mind", lvl, 10, 0));
        }
        draft
            .advancement
            .push(AdvancementFrame::single(21, "Ardent", 1, 6, 0));
        draft.divine_mind_patron = Some(DivineMindPatron {
            deity: "Pelor".into(),
            deity_alignment: "NG".into(),
            character_alignment: "LG".into(),
            character_level: 1,
            source: "Patron".into(),
        });
        draft.divine_mind_mantles.insert(
            1,
            DivineMindMantle {
                mantle: "Good".into(),
                deity: "Pelor".into(),
                character_level: 1,
                source: "DM1".into(),
            },
        );
        draft.ardent_learning.insert(
            1,
            ArdentLearningLevel {
                class_level: 1,
                character_level: 21,
                wisdom: 16,
                manifester_level: 1,
                historical: false,
                source: "Ardent 1".into(),
            },
        );
        draft.ardent_mantles.insert(
            1,
            ArdentMantle {
                mantle: "Freedom".into(),
                acquisition_class_level: 1,
                character_level: 21,
                source: "Ardent slot 1".into(),
            },
        );
        draft.class_play.scene.actors.insert(
            "self".into(),
            SceneActor {
                body: TargetBody::Living,
                creature_type: "Humanoid".into(),
                dead: false,
                allied: true,
                willing: true,
                unconscious: false,
                x: 0,
                y: 0,
                space: 1,
                touch_reach_feet: 5,
                path: TargetPath::Clear,
            },
        );
        draft.class_play.psionics.psionic_reserve = Some(PsionicReserve {
            available: 10,
            seconds: 0,
            source: "Daily PP".into(),
        });
        draft.class_play.psionics.psionic_focus = Some(PsionicFocus {
            element: None,
            seconds: 0,
            source: "Meditation".into(),
        });
        draft.class_play.psionics.divine_mind_auras = Some(DivineMindAuraState {
            element: None,
            element_source: None,
            energy: None,
            energy_source: None,
            active: vec![
                DivineMindAura::Attack,
                DivineMindAura::Defense,
                DivineMindAura::Perception,
            ],
            seconds: 0,
            source: "Meditation".into(),
            meditation_started: None,
        });

        let mut synced = EncounterLedger::new();
        let summary = match sync_psionics_to_ledger(&draft, &mut synced) {
            Ok(s) => s,
            Err(err) => panic!("sync_psionics_to_ledger failed: {err}"),
        };
        assert_eq!(summary.divine_mind_cap, 3);
        assert_eq!(summary.active_divine_mind_auras.len(), 3);
        assert_eq!(summary.mantle_stance_cap, 2);
        assert!(summary.psionic_focus_active);
        assert_eq!(
            synced.group_occupancy(&actor, &ConcurrencyGroupId::new(DIVINE_MIND_AURA_GROUP)),
            3
        );
        assert!(synced
            .sustained_clocks
            .get(&ClockInstanceKey::new(actor, PSIONIC_FOCUS_CLOCK_ID))
            .is_some_and(|c| c.active));
    }
}
