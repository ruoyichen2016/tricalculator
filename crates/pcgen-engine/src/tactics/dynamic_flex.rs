//! Dynamic `LeaseId` encounter overlays and `DailyRest` rebinds:
//! - Brawler *Martial Flexibility* (`EncounterTimed`, monotonic `LeaseId(u64)`,
//!   sequential prerequisite chain `[Power Attack -> Cleave -> Great Cleave]`,
//!   and independent Swift-action 10-round leases);
//! - *Paragon Surge* (`EncounterTimed` with `daily_choice_lock`);
//! - Shaman *Wandering Spirit* & *Wandering Hex* (`DailyRest` rebind with `distinct_from`).

use crate::primitives::ledger_error_to_engine_error;
use crate::{CharacterDraft, Engine, EngineError, EngineResult};
use pcgen_core::coords::{LeaseId, SlotPath};
use pcgen_core::decisions::{DecisionBinding, DecisionRecord, RebindCadence};
use pcgen_core::encounter_ledger::AcquireLeaseRequest;
use pcgen_core::mechanisms::{
    ActionEconomyCost, ActorId, ConcurrencyGroupId, ConcurrencySlot, MechanismId, PoolId,
    PoolResetCadence, ReplacePolicy,
};
use pcgen_engine_core::mechanism_eval::{validate_flex_chain, FlexChoiceOption};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Canonical concurrency group for Brawler *Martial Flexibility* leases.
pub const MARTIAL_FLEX_GROUP: &str = "martial_flexibility";
/// Canonical daily lock key for *Paragon Surge*.
pub const PARAGON_SURGE_LOCK_KEY: &str = "paragon_surge";
/// Canonical decision slot path for a Shaman's permanent Primary Spirit.
pub const SHAMAN_PRIMARY_SPIRIT_SLOT: &str = "features.shaman.spirit";
/// Canonical decision slot path for a Shaman's `DailyRest` Wandering Spirit.
pub const SHAMAN_WANDERING_SPIRIT_SLOT: &str = "features.shaman.wandering_spirit";
/// Canonical decision slot path for a Shaman's `DailyRest` Wandering Hex.
pub const SHAMAN_WANDERING_HEX_SLOT: &str = "features.shaman.wandering_hex";

/// Request to activate Brawler *Martial Flexibility* (`EncounterTimed` lease).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MartialFlexibilityRequest {
    pub actor: String,
    /// Effective Brawler level governing daily pool (`3 + level / 2`) and concurrency cap.
    pub brawler_level: u32,
    /// Ordered combat feat chain (e.g. `["power_attack", "cleave", "great_cleave"]`).
    pub feat_chain: Vec<String>,
    /// Action cost (`Move` for 1-3 feats, `Swift` for independent 10-round leases at L6+).
    pub action_cost: ActionEconomyCost,
    /// Optional explicit occupant IDs (`"lease:<u64>"`) to evict when concurrency cap is full.
    pub evict_ids: Vec<String>,
    /// Optional override for the concurrency cap (defaults to Brawler level progression: 1/2/3).
    pub concurrency_cap_override: Option<u32>,
}

/// Outcome of a Brawler *Martial Flexibility* activation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MartialFlexibilityOutcome {
    pub draft: CharacterDraft,
    pub lease_id: LeaseId,
    pub granted_feats: Vec<String>,
    pub expires_round: u64,
    pub evicted_ids: Vec<String>,
    pub remaining_daily_uses: u32,
}

/// Request to cast *Paragon Surge* (`EncounterTimed` with `daily_choice_lock`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ParagonSurgeRequest {
    pub actor: String,
    pub caster_level: u32,
    pub chosen_feat: String,
}

/// Outcome of casting *Paragon Surge*.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ParagonSurgeOutcome {
    pub draft: CharacterDraft,
    pub lease_id: LeaseId,
    pub locked_feat: String,
    pub expires_round: u64,
}

/// Request to rebind a Shaman's *Wandering Spirit* and optional *Wandering Hex* on `DailyRest`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WanderingSpiritRebindRequest {
    /// Must be `true` to confirm this rebind occurs during daily rest / morning preparation.
    pub during_daily_rest: bool,
    pub shaman_level: u32,
    pub wandering_spirit: String,
    pub wandering_hex: Option<String>,
    /// Map of spirit ID -> allowed spirit hex IDs for validating `wandering_hex`.
    pub spirit_hex_catalog: BTreeMap<String, Vec<String>>,
}

/// Snapshot of a Shaman's currently active Primary Spirit, Wandering Spirit, and Wandering Hex.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShamanSpiritBindingView {
    pub primary_spirit: Option<String>,
    pub wandering_spirit: Option<String>,
    pub wandering_hex: Option<String>,
    pub cadence: RebindCadence,
}

/// Canonical concurrency cap for Brawler *Martial Flexibility* by Brawler level.
pub const fn brawler_flex_concurrency_cap(brawler_level: u32) -> u32 {
    if brawler_level >= 10 {
        3
    } else if brawler_level >= 6 {
        2
    } else if brawler_level >= 1 {
        1
    } else {
        0
    }
}

/// Canonical daily uses for Brawler *Martial Flexibility* (`3 + floor(brawler_level / 2)`).
pub const fn brawler_flex_daily_uses(brawler_level: u32) -> u32 {
    if brawler_level == 0 {
        0
    } else {
        3 + brawler_level / 2
    }
}

/// Built-in core combat feat chain catalog used for *Martial Flexibility* and *Paragon Surge*.
pub fn default_combat_flex_catalog() -> Vec<FlexChoiceOption> {
    vec![
        FlexChoiceOption::new("power_attack", "Power Attack"),
        FlexChoiceOption::new("cleave", "Cleave").with_prerequisites(vec!["power_attack".into()]),
        FlexChoiceOption::new("great_cleave", "Great Cleave")
            .with_prerequisites(vec!["power_attack".into(), "cleave".into()]),
        FlexChoiceOption::new("combat_expertise", "Combat Expertise"),
        FlexChoiceOption::new("improved_trip", "Improved Trip")
            .with_prerequisites(vec!["combat_expertise".into()]),
        FlexChoiceOption::new("greater_trip", "Greater Trip")
            .with_prerequisites(vec!["combat_expertise".into(), "improved_trip".into()]),
        FlexChoiceOption::new("improved_disarm", "Improved Disarm")
            .with_prerequisites(vec!["combat_expertise".into()]),
        FlexChoiceOption::new("improved_sunder", "Improved Sunder")
            .with_prerequisites(vec!["power_attack".into()]),
        FlexChoiceOption::new("greater_sunder", "Greater Sunder")
            .with_prerequisites(vec!["power_attack".into(), "improved_sunder".into()]),
        FlexChoiceOption::new("improved_grapple", "Improved Grapple"),
        FlexChoiceOption::new("greater_grapple", "Greater Grapple")
            .with_prerequisites(vec!["improved_grapple".into()]),
        FlexChoiceOption::new("dedicated_adversary", "Dedicated Adversary"),
        FlexChoiceOption::new("blind_fight", "Blind-Fight"),
        FlexChoiceOption::new("dodge", "Dodge"),
        FlexChoiceOption::new("mobility", "Mobility").with_prerequisites(vec!["dodge".into()]),
        FlexChoiceOption::new("spring_attack", "Spring Attack")
            .with_prerequisites(vec!["dodge".into(), "mobility".into()]),
        FlexChoiceOption::new("outflank", "Outflank"),
        FlexChoiceOption::new("precise_strike", "Precise Strike"),
    ]
}

fn normalize_choice_id(raw: &str) -> String {
    let mut out = String::new();
    let mut prev_sep = false;
    for ch in raw.trim().chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            prev_sep = false;
        } else if !prev_sep && !out.is_empty() {
            out.push('_');
            prev_sep = true;
        }
    }
    while out.ends_with('_') {
        out.pop();
    }
    out
}

fn parse_lease_occupant_id(occupant_id: &str) -> Option<LeaseId> {
    occupant_id
        .strip_prefix("lease:")
        .and_then(|raw| raw.parse::<u64>().ok())
        .map(LeaseId::new)
}

fn predicted_evicted_lease_ids(
    draft: &CharacterDraft,
    actor_id: &ActorId,
    group_id: &ConcurrencyGroupId,
    cap: u32,
    incoming_weight: u32,
    evict_ids: &[String],
) -> BTreeSet<LeaseId> {
    let mut evicted = BTreeSet::new();
    let occupants = draft.encounter_ledger.group_occupants(actor_id, group_id);
    let occupied = occupants
        .iter()
        .fold(0u32, |acc, item| acc.saturating_add(item.weight));
    let needed_total = occupied.saturating_add(incoming_weight);
    if needed_total <= cap {
        return evicted;
    }
    if cap == 1 && incoming_weight == 1 && occupants.len() == 1 {
        if let Some(id) = parse_lease_occupant_id(&occupants[0].occupant_id) {
            evicted.insert(id);
        }
        return evicted;
    }
    for target_id in evict_ids {
        if let Some(id) = parse_lease_occupant_id(target_id) {
            evicted.insert(id);
        }
    }
    evicted
}

fn collect_owned_and_leased_choices(
    draft: &CharacterDraft,
    actor: &str,
    excluded_leases: &BTreeSet<LeaseId>,
) -> BTreeSet<String> {
    let mut owned = BTreeSet::new();
    if actor.eq_ignore_ascii_case("self") {
        for (cat, key) in &draft.abilities {
            if cat.eq_ignore_ascii_case("FEAT") || cat.eq_ignore_ascii_case("ABILITY") {
                owned.insert(normalize_choice_id(key));
            }
        }
        for rec in &draft.decisions {
            if rec.cadence != RebindCadence::EncounterTimed {
                for val in rec.binding.values() {
                    owned.insert(normalize_choice_id(val));
                }
            }
        }
    }
    let actor_id = ActorId::new(actor);
    let now_round = draft.encounter_ledger.clock.round;
    for (&lease_id, lease) in &draft.encounter_ledger.timed_overlays {
        if excluded_leases.contains(&lease_id) {
            continue;
        }
        if lease.actor == actor_id && lease.expires_round > now_round {
            for choice in &lease.granted_choices {
                owned.insert(normalize_choice_id(choice));
            }
        }
    }
    owned
}

fn validate_brawler_action_and_chain_size(
    brawler_level: u32,
    action_cost: ActionEconomyCost,
    chain_len: usize,
) -> EngineResult<()> {
    if brawler_level == 0 {
        return Err(EngineError::rule_failure(
            "Martial Flexibility requires at least 1 Brawler level",
        ));
    }
    let max_per_action = match action_cost {
        ActionEconomyCost::Move => {
            if brawler_level >= 10 {
                3
            } else if brawler_level >= 6 {
                2
            } else {
                1
            }
        }
        ActionEconomyCost::Swift => {
            if brawler_level >= 10 {
                2
            } else if brawler_level >= 6 {
                1
            } else {
                return Err(EngineError::rule_failure(
                    "Swift-action Martial Flexibility requires Brawler level 6",
                ));
            }
        }
        ActionEconomyCost::Free => {
            if brawler_level >= 12 {
                1
            } else {
                return Err(EngineError::rule_failure(
                    "Free-action Martial Flexibility requires Brawler level 12",
                ));
            }
        }
        ActionEconomyCost::Immediate => {
            if brawler_level >= 20 {
                3
            } else {
                return Err(EngineError::rule_failure(
                    "Immediate-action Martial Flexibility requires Brawler level 20",
                ));
            }
        }
        _ => {
            return Err(EngineError::invalid_input(
                "Martial Flexibility uses a Move, Swift (L6+), Free (L12+), or Immediate (L20) action",
            ));
        }
    };
    if chain_len == 0 || chain_len > max_per_action {
        return Err(EngineError::invalid_input(format!(
            "Brawler level {brawler_level} {action_cost:?} Martial Flexibility supports 1..={max_per_action} feats, got {chain_len}"
        )));
    }
    Ok(())
}

impl Engine {
    /// Return all currently active, non-expired encounter-leased choices for `actor`.
    pub fn active_flex_feats(&self, draft: &CharacterDraft, actor: &str) -> BTreeSet<String> {
        let actor_id = ActorId::new(actor);
        let now_round = draft.encounter_ledger.clock.round;
        let mut active = BTreeSet::new();
        for lease in draft.encounter_ledger.timed_overlays.values() {
            if lease.actor == actor_id && lease.expires_round > now_round {
                for choice in &lease.granted_choices {
                    active.insert(choice.clone());
                }
            }
        }
        active
    }

    /// Activate Brawler *Martial Flexibility* (`EncounterTimed` monotonic `LeaseId(u64)`),
    /// validating sequential feat prerequisite chains (`[Power Attack -> Cleave -> Great Cleave]`),
    /// concurrency slot caps, independent Swift-action 10-round leases, and daily pool spend.
    pub fn activate_martial_flexibility(
        &self,
        draft: &CharacterDraft,
        req: &MartialFlexibilityRequest,
        catalog: &[FlexChoiceOption],
    ) -> EngineResult<MartialFlexibilityOutcome> {
        validate_brawler_action_and_chain_size(
            req.brawler_level,
            req.action_cost,
            req.feat_chain.len(),
        )?;

        let normalized_chain: Vec<String> = req
            .feat_chain
            .iter()
            .map(|item| normalize_choice_id(item))
            .collect();
        let cap = req
            .concurrency_cap_override
            .unwrap_or_else(|| brawler_flex_concurrency_cap(req.brawler_level));
        let actor_id = ActorId::new(req.actor.clone());
        let group_id = ConcurrencyGroupId::new(MARTIAL_FLEX_GROUP);
        let weight = normalized_chain.len() as u32;
        let evicted_leases =
            predicted_evicted_lease_ids(draft, &actor_id, &group_id, cap, weight, &req.evict_ids);
        let owned_and_leased = collect_owned_and_leased_choices(draft, &req.actor, &evicted_leases);

        validate_flex_chain(&normalized_chain, &owned_and_leased, catalog, cap)?;

        let mut next = draft.clone();
        next.encounter_ledger
            .set_concurrency_cap(actor_id.clone(), group_id.clone(), cap);

        let pool_id = PoolId::new(MARTIAL_FLEX_GROUP);
        let daily_cap = brawler_flex_daily_uses(req.brawler_level);
        next.encounter_ledger.register_pool(
            actor_id.clone(),
            pool_id.clone(),
            daily_cap,
            PoolResetCadence::Daily,
        );
        next.encounter_ledger
            .spend_pool(&actor_id, &pool_id, 1, false)
            .map_err(ledger_error_to_engine_error)?;

        let slot = ConcurrencySlot::new(group_id, weight, ReplacePolicy::SkipLinger);
        let (lease_id, evicted_ids) = next
            .encounter_ledger
            .acquire_timed_overlay(AcquireLeaseRequest {
                actor: actor_id.clone(),
                mechanism_id: MechanismId::new("brawler:martial_flexibility"),
                overlay_kind: MARTIAL_FLEX_GROUP.to_string(),
                concurrency: Some(slot),
                granted_choices: normalized_chain.clone(),
                duration_rounds: 10,
                action_cost: req.action_cost,
                daily_lock_key: None,
                evict_ids: req.evict_ids.clone(),
            })
            .map_err(ledger_error_to_engine_error)?;

        let expires_round = next
            .encounter_ledger
            .timed_overlays
            .get(&lease_id)
            .map(|lease| lease.expires_round)
            .unwrap_or(next.encounter_ledger.clock.round.saturating_add(10));

        // Mirror active encounter lease onto `draft.decisions` and prune expired/evicted leases.
        next.decisions.retain(|rec| {
            rec.cadence != RebindCadence::EncounterTimed
                || rec
                    .lease_id
                    .is_some_and(|id| next.encounter_ledger.timed_overlays.contains_key(&id))
        });
        next.decisions.push(
            DecisionRecord::encounter_lease(
                SlotPath::new(format!(
                    "features.brawler.martial_flexibility.{}",
                    lease_id.as_u64()
                )),
                req.brawler_level,
                lease_id,
                normalized_chain.clone(),
            )
            .with_owner_class("Brawler"),
        );

        let remaining_daily_uses = next
            .encounter_ledger
            .pools
            .get(&pcgen_core::encounter_ledger::PoolKey::new(
                actor_id, pool_id,
            ))
            .map(|p| p.remaining())
            .unwrap_or(0);

        Ok(MartialFlexibilityOutcome {
            draft: next,
            lease_id,
            granted_feats: normalized_chain,
            expires_round,
            evicted_ids,
            remaining_daily_uses,
        })
    }

    /// Cast *Paragon Surge*, acquiring a 1 min/level (`10 * caster_level` rounds)
    /// `EncounterTimed` lease with `daily_choice_lock` enforcing the same feat choice
    /// across all castings in a day until a daily rest resets the lock.
    pub fn cast_paragon_surge(
        &self,
        draft: &CharacterDraft,
        req: &ParagonSurgeRequest,
        catalog: &[FlexChoiceOption],
    ) -> EngineResult<ParagonSurgeOutcome> {
        if req.caster_level == 0 {
            return Err(EngineError::rule_failure(
                "Paragon Surge requires a positive caster level",
            ));
        }
        let feat_id = normalize_choice_id(&req.chosen_feat);
        if feat_id.is_empty() {
            return Err(EngineError::invalid_input(
                "Paragon Surge requires a valid feat choice",
            ));
        }
        let owned = collect_owned_and_leased_choices(draft, &req.actor, &BTreeSet::new());
        // Validate choice exists and meets prerequisites (allowing re-casting the already-locked
        // choice after a previous Paragon Surge expired, while rejecting unowned prerequisites).
        validate_flex_chain(std::slice::from_ref(&feat_id), &owned, catalog, 1)?;

        let duration_rounds = req
            .caster_level
            .checked_mul(10)
            .ok_or_else(|| EngineError::overflow("Paragon Surge duration overflow"))?;
        let mut next = draft.clone();
        let (lease_id, _) = next
            .encounter_ledger
            .acquire_timed_overlay(AcquireLeaseRequest {
                actor: ActorId::new(req.actor.clone()),
                mechanism_id: MechanismId::new("spell:paragon_surge"),
                overlay_kind: PARAGON_SURGE_LOCK_KEY.to_string(),
                concurrency: None,
                granted_choices: vec![feat_id.clone()],
                duration_rounds,
                action_cost: ActionEconomyCost::Standard,
                daily_lock_key: Some(PARAGON_SURGE_LOCK_KEY.to_string()),
                evict_ids: Vec::new(),
            })
            .map_err(ledger_error_to_engine_error)?;

        let expires_round = next
            .encounter_ledger
            .timed_overlays
            .get(&lease_id)
            .map(|lease| lease.expires_round)
            .unwrap_or(
                next.encounter_ledger
                    .clock
                    .round
                    .saturating_add(u64::from(duration_rounds)),
            );

        Ok(ParagonSurgeOutcome {
            draft: next,
            lease_id,
            locked_feat: feat_id,
            expires_round,
        })
    }

    /// Advance encounter rounds on `draft.encounter_ledger` and prune expired encounter-timed
    /// `DecisionRecord`s so staggered Swift-action leases expire independently on schedule.
    pub fn advance_flex_encounter_rounds(
        &self,
        draft: &CharacterDraft,
        rounds: u64,
    ) -> EngineResult<CharacterDraft> {
        let mut next = draft.clone();
        next.encounter_ledger
            .advance_rounds(rounds)
            .map_err(ledger_error_to_engine_error)?;
        next.decisions.retain(|rec| {
            rec.cadence != RebindCadence::EncounterTimed
                || rec
                    .lease_id
                    .is_some_and(|id| next.encounter_ledger.timed_overlays.contains_key(&id))
        });
        Ok(next)
    }

    /// Perform a daily rest: resets `PoolResetCadence::Daily` pools and clears
    /// `daily_choice_locks` (such as *Paragon Surge*).
    pub fn rest_daily_tactics(&self, draft: &CharacterDraft) -> CharacterDraft {
        let mut next = draft.clone();
        next.encounter_ledger.reset_cadence(PoolResetCadence::Daily);
        next
    }

    /// Rebind a Shaman's *Wandering Spirit* (L4+) and optional *Wandering Hex* (L6+)
    /// under `RebindCadence::DailyRest`, enforcing `distinct_from` against the Shaman's
    /// permanent Primary Spirit.
    pub fn rebind_shaman_wandering_spirit(
        &self,
        draft: &CharacterDraft,
        req: &WanderingSpiritRebindRequest,
    ) -> EngineResult<CharacterDraft> {
        if !req.during_daily_rest {
            return Err(EngineError::rule_failure(
                "Shaman Wandering Spirit and Wandering Hex can only be rebound during DailyRest preparation",
            ));
        }
        if req.shaman_level < 4 {
            return Err(EngineError::rule_failure(
                "Wandering Spirit requires Shaman level 4",
            ));
        }
        let spirit = normalize_choice_id(&req.wandering_spirit);
        if spirit.is_empty() {
            return Err(EngineError::invalid_input(
                "Choose a valid Wandering Spirit",
            ));
        }

        let primary_slot = SlotPath::new(SHAMAN_PRIMARY_SPIRIT_SLOT);
        let primary_spirit = draft
            .decisions
            .iter()
            .find(|rec| rec.slot_path == primary_slot)
            .and_then(|rec| rec.binding.primary_value())
            .map(normalize_choice_id);

        if primary_spirit.as_deref() == Some(spirit.as_str()) {
            return Err(EngineError::rule_failure(format!(
                "Wandering Spirit '{spirit}' must be distinct_from Primary Spirit '{spirit}'"
            )));
        }

        let normalized_hex = match &req.wandering_hex {
            Some(hex_raw) => {
                if req.shaman_level < 6 {
                    return Err(EngineError::rule_failure(
                        "Wandering Hex requires Shaman level 6",
                    ));
                }
                let hex = normalize_choice_id(hex_raw);
                if let Some(allowed) = req.spirit_hex_catalog.get(&spirit) {
                    let allowed_norm: BTreeSet<String> =
                        allowed.iter().map(|h| normalize_choice_id(h)).collect();
                    if !allowed_norm.contains(&hex) {
                        return Err(EngineError::rule_failure(format!(
                            "Wandering Hex '{hex}' is not offered by Wandering Spirit '{spirit}'"
                        )));
                    }
                }
                Some(hex)
            }
            None => None,
        };

        let mut next = draft.clone();
        let ws_slot = SlotPath::new(SHAMAN_WANDERING_SPIRIT_SLOT);
        let wh_slot = SlotPath::new(SHAMAN_WANDERING_HEX_SLOT);

        next.decisions
            .retain(|rec| rec.slot_path != ws_slot && rec.slot_path != wh_slot);

        let ws_record = DecisionRecord::permanent(ws_slot, req.shaman_level, spirit)
            .with_owner_class("Shaman")
            .with_cadence(RebindCadence::DailyRest)
            .with_distinct_from(primary_slot);
        next.decisions.push(ws_record);

        if let Some(hex) = normalized_hex {
            let wh_record = DecisionRecord::permanent(wh_slot, req.shaman_level, hex)
                .with_owner_class("Shaman")
                .with_cadence(RebindCadence::DailyRest);
            next.decisions.push(wh_record);
        }

        Ok(next)
    }

    /// Inspect a Shaman's current Primary Spirit, `DailyRest` Wandering Spirit, and Wandering Hex.
    pub fn shaman_spirit_binding_view(&self, draft: &CharacterDraft) -> ShamanSpiritBindingView {
        let find_slot = |path: &str| -> Option<String> {
            let slot = SlotPath::new(path);
            draft
                .decisions
                .iter()
                .find(|rec| rec.slot_path == slot)
                .and_then(|rec| match &rec.binding {
                    DecisionBinding::Bound(val) => Some(val.clone()),
                    _ => None,
                })
        };
        ShamanSpiritBindingView {
            primary_spirit: find_slot(SHAMAN_PRIMARY_SPIRIT_SLOT),
            wandering_spirit: find_slot(SHAMAN_WANDERING_SPIRIT_SLOT),
            wandering_hex: find_slot(SHAMAN_WANDERING_HEX_SLOT),
            cadence: RebindCadence::DailyRest,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pcgen_core::CompiledRulePack;

    fn test_engine() -> Engine {
        Engine::new(CompiledRulePack::default())
    }

    #[test]
    fn brawler_martial_flexibility_sequential_chain_and_independent_swift_leases() {
        let engine = test_engine();
        let catalog = default_combat_flex_catalog();
        let draft = CharacterDraft::default();

        // 1. Out-of-order chain [cleave, power_attack] must fail prerequisite validation!
        let bad = engine.activate_martial_flexibility(
            &draft,
            &MartialFlexibilityRequest {
                actor: "self".into(),
                brawler_level: 10,
                feat_chain: vec!["Cleave".into(), "Power Attack".into()],
                action_cost: ActionEconomyCost::Move,
                evict_ids: Vec::new(),
                concurrency_cap_override: None,
            },
            &catalog,
        );
        assert!(bad.is_err());

        // 2. Valid 3-feat Move-action chain [Power Attack -> Cleave -> Great Cleave] at Brawler 10!
        let chain = match engine.activate_martial_flexibility(
            &draft,
            &MartialFlexibilityRequest {
                actor: "self".into(),
                brawler_level: 10,
                feat_chain: vec![
                    "Power Attack".into(),
                    "Cleave".into(),
                    "Great Cleave".into(),
                ],
                action_cost: ActionEconomyCost::Move,
                evict_ids: Vec::new(),
                concurrency_cap_override: None,
            },
            &catalog,
        ) {
            Ok(v) => v,
            Err(err) => panic!("3-feat chain failed: {err}"),
        };
        assert_eq!(chain.lease_id, LeaseId::new(1));
        assert_eq!(
            chain.granted_feats,
            vec!["power_attack", "cleave", "great_cleave"]
        );
        assert_eq!(chain.expires_round, 11);
        assert_eq!(chain.remaining_daily_uses, 7); // 3 + 10/2 = 8 -> 7 remaining

        // 3. Independent Swift-action 10-round leases at Brawler 6 (cap = 2):
        // Round 1: Swift lease #1 (Power Attack, expires round 11)
        let swift1 = match engine.activate_martial_flexibility(
            &draft,
            &MartialFlexibilityRequest {
                actor: "self".into(),
                brawler_level: 6,
                feat_chain: vec!["Power Attack".into()],
                action_cost: ActionEconomyCost::Swift,
                evict_ids: Vec::new(),
                concurrency_cap_override: None,
            },
            &catalog,
        ) {
            Ok(v) => v,
            Err(err) => panic!("swift1 failed: {err}"),
        };
        assert_eq!(swift1.lease_id, LeaseId::new(1));
        assert_eq!(swift1.expires_round, 11);

        // Advance 4 rounds to round 5 -> Swift lease #2 (Cleave, using leased Power Attack prereq, expires round 15!)
        let round5 = match engine.advance_flex_encounter_rounds(&swift1.draft, 4) {
            Ok(d) => d,
            Err(err) => panic!("advance 4 rounds failed: {err}"),
        };
        let swift2 = match engine.activate_martial_flexibility(
            &round5,
            &MartialFlexibilityRequest {
                actor: "self".into(),
                brawler_level: 6,
                feat_chain: vec!["Cleave".into()],
                action_cost: ActionEconomyCost::Swift,
                evict_ids: Vec::new(),
                concurrency_cap_override: None,
            },
            &catalog,
        ) {
            Ok(v) => v,
            Err(err) => panic!("swift2 failed: {err}"),
        };
        assert_eq!(swift2.lease_id, LeaseId::new(2));
        assert_eq!(swift2.expires_round, 15);
        assert!(engine
            .active_flex_feats(&swift2.draft, "self")
            .contains("power_attack"));
        assert!(engine
            .active_flex_feats(&swift2.draft, "self")
            .contains("cleave"));

        // Capacity is now full (2/2): acquiring a 3rd Swift lease without explicit eviction fails!
        let overflow = engine.activate_martial_flexibility(
            &swift2.draft,
            &MartialFlexibilityRequest {
                actor: "self".into(),
                brawler_level: 6,
                feat_chain: vec!["Dodge".into()],
                action_cost: ActionEconomyCost::Swift,
                evict_ids: Vec::new(),
                concurrency_cap_override: None,
            },
            &catalog,
        );
        assert!(overflow.is_err());

        // Advance 6 rounds (round 5 -> round 11): Lease #1 expires while Lease #2 stays active until round 15!
        let round11 = match engine.advance_flex_encounter_rounds(&swift2.draft, 6) {
            Ok(d) => d,
            Err(err) => panic!("advance to round 11 failed: {err}"),
        };
        let active_at_11 = engine.active_flex_feats(&round11, "self");
        assert!(!active_at_11.contains("power_attack"));
        assert!(active_at_11.contains("cleave"));
    }

    #[test]
    fn evicted_and_radio_replaced_flex_leases_never_satisfy_prerequisites() {
        let engine = test_engine();
        let catalog = default_combat_flex_catalog();
        let draft = CharacterDraft::default();

        // (a) Brawler 1 (cap = 1 radio-replace): holding Power Attack cannot flex Cleave (loses PA!).
        let l1_pa = match engine.activate_martial_flexibility(
            &draft,
            &MartialFlexibilityRequest {
                actor: "self".into(),
                brawler_level: 1,
                feat_chain: vec!["Power Attack".into()],
                action_cost: ActionEconomyCost::Move,
                evict_ids: Vec::new(),
                concurrency_cap_override: None,
            },
            &catalog,
        ) {
            Ok(v) => v,
            Err(err) => panic!("l1 power attack failed: {err}"),
        };
        let l1_radio_cleave = engine.activate_martial_flexibility(
            &l1_pa.draft,
            &MartialFlexibilityRequest {
                actor: "self".into(),
                brawler_level: 1,
                feat_chain: vec!["Cleave".into()],
                action_cost: ActionEconomyCost::Move,
                evict_ids: Vec::new(),
                concurrency_cap_override: None,
            },
            &catalog,
        );
        assert!(
            l1_radio_cleave.is_err(),
            "L1 radio-replacing Power Attack must not satisfy Cleave prerequisite"
        );

        // (b) Brawler 6 (cap = 2): holding lease:1 (Power Attack) + lease:2 (Dodge),
        //     explicitly evicting lease:1 cannot flex Cleave, while evicting lease:2 succeeds!
        let l6_pa = match engine.activate_martial_flexibility(
            &draft,
            &MartialFlexibilityRequest {
                actor: "self".into(),
                brawler_level: 6,
                feat_chain: vec!["Power Attack".into()],
                action_cost: ActionEconomyCost::Swift,
                evict_ids: Vec::new(),
                concurrency_cap_override: None,
            },
            &catalog,
        ) {
            Ok(v) => v,
            Err(err) => panic!("l6 power attack failed: {err}"),
        };
        let l6_dodge = match engine.activate_martial_flexibility(
            &l6_pa.draft,
            &MartialFlexibilityRequest {
                actor: "self".into(),
                brawler_level: 6,
                feat_chain: vec!["Dodge".into()],
                action_cost: ActionEconomyCost::Swift,
                evict_ids: Vec::new(),
                concurrency_cap_override: None,
            },
            &catalog,
        ) {
            Ok(v) => v,
            Err(err) => panic!("l6 dodge failed: {err}"),
        };
        let bad_evict = engine.activate_martial_flexibility(
            &l6_dodge.draft,
            &MartialFlexibilityRequest {
                actor: "self".into(),
                brawler_level: 6,
                feat_chain: vec!["Cleave".into()],
                action_cost: ActionEconomyCost::Swift,
                evict_ids: vec![format!("lease:{}", l6_pa.lease_id.as_u64())],
                concurrency_cap_override: None,
            },
            &catalog,
        );
        assert!(
            bad_evict.is_err(),
            "evicting Power Attack lease must not satisfy Cleave prerequisite"
        );
        let good_evict = match engine.activate_martial_flexibility(
            &l6_dodge.draft,
            &MartialFlexibilityRequest {
                actor: "self".into(),
                brawler_level: 6,
                feat_chain: vec!["Cleave".into()],
                action_cost: ActionEconomyCost::Swift,
                evict_ids: vec![format!("lease:{}", l6_dodge.lease_id.as_u64())],
                concurrency_cap_override: None,
            },
            &catalog,
        ) {
            Ok(v) => v,
            Err(err) => panic!("evicting Dodge while retaining Power Attack should succeed: {err}"),
        };
        let active_after_good_evict = engine.active_flex_feats(&good_evict.draft, "self");
        assert!(active_after_good_evict.contains("power_attack"));
        assert!(active_after_good_evict.contains("cleave"));
        assert!(!active_after_good_evict.contains("dodge"));
    }

    #[test]
    fn paragon_surge_daily_choice_lock_and_shaman_wandering_spirit_daily_rest() {
        let engine = test_engine();
        let catalog = default_combat_flex_catalog();
        let mut draft = CharacterDraft::default();
        draft
            .abilities
            .push(("FEAT".into(), "Combat Expertise".into()));

        // 1. Paragon Surge locks first choice of the day ("improved_trip")
        let cast1 = match engine.cast_paragon_surge(
            &draft,
            &ParagonSurgeRequest {
                actor: "self".into(),
                caster_level: 6,
                chosen_feat: "Improved Trip".into(),
            },
            &catalog,
        ) {
            Ok(v) => v,
            Err(err) => panic!("paragon surge cast1 failed: {err}"),
        };
        assert_eq!(cast1.locked_feat, "improved_trip");
        assert_eq!(cast1.expires_round, 61);

        // Expire first casting (60 rounds), then try a DIFFERENT feat on same day -> MUST FAIL!
        let after_exp = match engine.advance_flex_encounter_rounds(&cast1.draft, 60) {
            Ok(d) => d,
            Err(err) => panic!("advance 60 rounds failed: {err}"),
        };
        let different = engine.cast_paragon_surge(
            &after_exp,
            &ParagonSurgeRequest {
                actor: "self".into(),
                caster_level: 6,
                chosen_feat: "Improved Disarm".into(),
            },
            &catalog,
        );
        assert!(different.is_err());

        // Recasting the SAME locked feat succeeds with next monotonic LeaseId!
        let same_day_recast = match engine.cast_paragon_surge(
            &after_exp,
            &ParagonSurgeRequest {
                actor: "self".into(),
                caster_level: 6,
                chosen_feat: "Improved Trip".into(),
            },
            &catalog,
        ) {
            Ok(v) => v,
            Err(err) => panic!("same-day locked recast failed: {err}"),
        };
        assert_eq!(same_day_recast.lease_id, LeaseId::new(2));

        // After DailyRest, daily_choice_lock clears and Improved Disarm succeeds!
        let rested = engine.rest_daily_tactics(&after_exp);
        let next_day = match engine.cast_paragon_surge(
            &rested,
            &ParagonSurgeRequest {
                actor: "self".into(),
                caster_level: 6,
                chosen_feat: "Improved Disarm".into(),
            },
            &catalog,
        ) {
            Ok(v) => v,
            Err(err) => panic!("next-day paragon surge failed: {err}"),
        };
        assert_eq!(next_day.locked_feat, "improved_disarm");

        // 2. Shaman Wandering Spirit & Wandering Hex (DailyRest + distinct_from primary spirit)
        let mut shaman = CharacterDraft::default();
        shaman.decisions.push(
            DecisionRecord::permanent(SHAMAN_PRIMARY_SPIRIT_SLOT, 1, "lore")
                .with_owner_class("Shaman"),
        );
        let spirit_hex_catalog = BTreeMap::from([
            (
                "life".into(),
                vec!["life_link".into(), "enhanced_cures".into()],
            ),
            (
                "battle".into(),
                vec!["battle_ward".into(), "hampering_hex".into()],
            ),
        ]);

        // Mid-encounter rebind (during_daily_rest = false) MUST fail!
        assert!(engine
            .rebind_shaman_wandering_spirit(
                &shaman,
                &WanderingSpiritRebindRequest {
                    during_daily_rest: false,
                    shaman_level: 6,
                    wandering_spirit: "life".into(),
                    wandering_hex: Some("life_link".into()),
                    spirit_hex_catalog: spirit_hex_catalog.clone(),
                },
            )
            .is_err());

        // Choosing Primary Spirit ("lore") violates distinct_from!
        assert!(engine
            .rebind_shaman_wandering_spirit(
                &shaman,
                &WanderingSpiritRebindRequest {
                    during_daily_rest: true,
                    shaman_level: 6,
                    wandering_spirit: "lore".into(),
                    wandering_hex: None,
                    spirit_hex_catalog: spirit_hex_catalog.clone(),
                },
            )
            .is_err());

        // Valid DailyRest binding to Life + Life Link
        let day1 = match engine.rebind_shaman_wandering_spirit(
            &shaman,
            &WanderingSpiritRebindRequest {
                during_daily_rest: true,
                shaman_level: 6,
                wandering_spirit: "life".into(),
                wandering_hex: Some("life_link".into()),
                spirit_hex_catalog: spirit_hex_catalog.clone(),
            },
        ) {
            Ok(d) => d,
            Err(err) => panic!("day1 wandering spirit failed: {err}"),
        };
        let view1 = engine.shaman_spirit_binding_view(&day1);
        assert_eq!(view1.primary_spirit.as_deref(), Some("lore"));
        assert_eq!(view1.wandering_spirit.as_deref(), Some("life"));
        assert_eq!(view1.wandering_hex.as_deref(), Some("life_link"));

        // Mismatched hex ("life_link" on "battle") MUST fail!
        assert!(engine
            .rebind_shaman_wandering_spirit(
                &day1,
                &WanderingSpiritRebindRequest {
                    during_daily_rest: true,
                    shaman_level: 6,
                    wandering_spirit: "battle".into(),
                    wandering_hex: Some("life_link".into()),
                    spirit_hex_catalog: spirit_hex_catalog.clone(),
                },
            )
            .is_err());

        // Rebinding to Battle + Battle Ward cleanly replaces previous DailyRest slot!
        let day2 = match engine.rebind_shaman_wandering_spirit(
            &day1,
            &WanderingSpiritRebindRequest {
                during_daily_rest: true,
                shaman_level: 6,
                wandering_spirit: "battle".into(),
                wandering_hex: Some("battle_ward".into()),
                spirit_hex_catalog,
            },
        ) {
            Ok(d) => d,
            Err(err) => panic!("day2 wandering spirit failed: {err}"),
        };
        let view2 = engine.shaman_spirit_binding_view(&day2);
        assert_eq!(view2.wandering_spirit.as_deref(), Some("battle"));
        assert_eq!(view2.wandering_hex.as_deref(), Some("battle_ward"));
    }
}
