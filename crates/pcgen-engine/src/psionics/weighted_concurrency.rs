//! Weighted `ConcurrencySlot` multi-active groups (`cap = 1 -> 2 -> 3` with explicit
//! `ParamSpec::EvictFromGroup` when `cap >= 2`) for Inquisitor Judgments, plus public
//! re-exports of the unified [`EncounterLedger`]-backed Psionic Mantle / Divine Mind
//! Psychic Aura core in [`super::aura_engine`].

pub use super::aura_engine::{
    activate_divine_mind_aura_in_ledger, build_divine_mind_aura_spec,
    cease_all_divine_mind_auras_in_ledger, collect_active_divine_mind_auras,
    divine_mind_aura_clock_id, divine_mind_aura_from_slug, divine_mind_aura_slug,
    divine_mind_aura_source_key, evaluate_divine_mind_aura_cards, is_ledger_aura_active_for,
    set_divine_mind_aura_suppression_in_ledger, sync_psionics_to_ledger,
    DivineMindAuraLedgerOutcome, PsionicLedgerSyncSummary, DIVINE_MIND_AURA_GROUP,
    PSIONIC_FOCUS_CLOCK_ID, PSIONIC_MANTLE_GROUP, PSIONIC_RESERVE_POOL,
};
use super::aura_engine::{
    evaluate_concurrency_cards, group_clock_ids, invoke_concurrency_vm, map_ledger_error,
};
use crate::{
    mechanism_vm::{MechanismCard, VmEvent},
    EngineError, EngineResult,
};
use pcgen_core::{
    encounter_ledger::{ClockInstanceKey, EncounterLedger},
    mechanisms::{
        ActionEconomyCost, ActorId, ChannelDelta, ClockSpec, ConcurrencyGroupId, ConcurrencySlot,
        HookTag, MechanismAtom, MechanismSpec, ParamSpec, PoolId, PoolKind, PoolResetCadence,
        PoolSpec, ReplacePolicy,
    },
};
use serde::{Deserialize, Serialize};

/// Canonical concurrency group for Inquisitor Judgments (`cap = 1 -> 2 -> 3`).
pub const INQUISITOR_JUDGMENT_GROUP: &str = "inquisitor_judgment";
/// Daily judgment uses pool (`1 + level / 3`).
pub const INQUISITOR_JUDGMENT_POOL: &str = "inquisitor_judgment_uses";
/// Open invoke hook emitted whenever an Inquisitor Judgment activates.
pub const INQUISITOR_JUDGMENT_HOOK: &str = "inquisitor_judgment";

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

    let outcome = invoke_concurrency_vm(&staged, actor, spec, evict_ids, "Judgment activation")?;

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
    for clock_id in group_clock_ids(&updated, actor, INQUISITOR_JUDGMENT_GROUP) {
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
    group_clock_ids(ledger, actor, INQUISITOR_JUDGMENT_GROUP)
        .into_iter()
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
    evaluate_concurrency_cards(ledger, actor, &specs)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mechanism_vm::{CardParamSchema, ConcurrencyResolutionMode};
    use crate::CharacterDraft;
    use pcgen_core::{
        advancement::AdvancementFrame,
        ardent::{ArdentLearningLevel, ArdentMantle},
        character::{DivineMindMantle, DivineMindPatron},
        class_play::{SceneActor, TargetBody, TargetPath},
        magic::{DivineMindAura, DivineMindAuraState, PsionicFocus, PsionicReserve},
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
