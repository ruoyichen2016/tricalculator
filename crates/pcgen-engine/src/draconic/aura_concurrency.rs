//! Draconic Aura `ConcurrencySlot` (`cap = 1 -> 2` with *Double Draconic Aura* and explicit
//! `ParamSpec::EvictFromGroup`) and [`EncounterLedger`] bridge.

use crate::{
    bard::performance::{map_ledger_error, run_vm_complete},
    mechanism_vm::{
        evaluate_mechanism_card, InvocationParams, MechanismCard, MechanismEvalContext,
        VmInvokeRequest,
    },
    CharacterDraft, EngineError, EngineResult,
};
use pcgen_core::{
    class_play::TargetPath,
    coords::AuraSourceKey,
    dragon_aura::DraconicAura,
    encounter_ledger::{AuraConsentKey, ClockInstanceKey, EncounterLedger},
    mechanisms::{
        ActionEconomyCost, ActorId, AuraConsent, AuraProjectionSpec, ChannelDelta, ClockSpec,
        ConcurrencyGroupId, ConcurrencySlot, HookTag, MechanismAtom, MechanismSpec, ParamSpec,
        ReplacePolicy,
    },
    CompiledRulePack,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Canonical concurrency group for Dragon Shaman Draconic Auras (`cap = 1`, or `2` with feat).
pub const DRACONIC_AURA_GROUP: &str = "draconic_aura";
/// Open invoke hook emitted whenever a Draconic Aura activates.
pub const DRACONIC_AURA_HOOK: &str = "draconic_aura";
/// Canonical PHB II Draconic Aura radius in feet.
pub const DRACONIC_AURA_RADIUS_FEET: u32 = 30;

/// Stable slug for each [`DraconicAura`] variant used in `EncounterLedger` IDs.
pub const fn draconic_aura_slug(aura: DraconicAura) -> &'static str {
    match aura {
        DraconicAura::EnergyShield => "energy_shield",
        DraconicAura::Power => "power",
        DraconicAura::Presence => "presence",
        DraconicAura::Resistance => "resistance",
        DraconicAura::Senses => "senses",
        DraconicAura::Toughness => "toughness",
        DraconicAura::Vigor => "vigor",
    }
}

/// All 7 canonical PHB II Draconic Auras in deterministic order.
pub const fn all_draconic_auras() -> &'static [DraconicAura] {
    &[
        DraconicAura::EnergyShield,
        DraconicAura::Power,
        DraconicAura::Presence,
        DraconicAura::Resistance,
        DraconicAura::Senses,
        DraconicAura::Toughness,
        DraconicAura::Vigor,
    ]
}

/// Stable `clock_id` for a Draconic Aura in `EncounterLedger.sustained_clocks`.
pub fn draconic_aura_clock_id(aura: DraconicAura) -> String {
    format!("draconic_aura_{}", draconic_aura_slug(aura))
}

/// Reverse-lookup a [`DraconicAura`] from its `clock_id`.
pub fn draconic_aura_from_clock_id(clock_id: &str) -> Option<DraconicAura> {
    let slug = clock_id.strip_prefix("draconic_aura_")?;
    all_draconic_auras()
        .iter()
        .copied()
        .find(|aura| draconic_aura_slug(*aura) == slug)
}

/// Stable [`AuraSourceKey`] for a Draconic Aura in `EncounterLedger.active_auras`.
pub fn draconic_aura_source_key(aura: DraconicAura) -> AuraSourceKey {
    AuraSourceKey::new(format!("draconic_aura:{}", draconic_aura_slug(aura)))
}

/// PHB II Draconic Aura base bonus progression (`+1` at L1, `+2` L5, `+3` L10, `+4` L15, `+5` L20).
pub const fn draconic_aura_bonus_for_level(dragon_shaman_level: u32) -> u32 {
    if dragon_shaman_level == 0 {
        0
    } else {
        let raw = 1 + dragon_shaman_level / 5;
        if raw > 5 {
            5
        } else {
            raw
        }
    }
}

/// Concurrency cap for Draconic Auras (`1` base, `2` with *Double Draconic Aura* at level 12+).
pub const fn draconic_aura_concurrency_cap(
    dragon_shaman_level: u32,
    total_character_level: u32,
    has_double_draconic_aura: bool,
) -> u32 {
    if dragon_shaman_level == 0 {
        0
    } else if has_double_draconic_aura && total_character_level >= 12 {
        2
    } else {
        1
    }
}

/// Derived Dragon Shaman aura capability profile shared by `dragon_aura.rs` and `EncounterLedger`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct DraconicAuraProfile {
    pub dragon_shaman_level: u32,
    pub total_character_level: u32,
    pub has_double_draconic_aura: bool,
    pub compatible_totem: bool,
    pub conscious: bool,
    pub cap: u32,
    pub bonus: u32,
}

impl DraconicAuraProfile {
    /// True when the Dragon Shaman can currently project known Draconic Auras.
    pub const fn can_project(&self) -> bool {
        self.cap > 0 && self.bonus > 0 && self.conscious && self.compatible_totem
    }
}

/// Derive a [`DraconicAuraProfile`] once from `pack` and `draft` (totem alignment,
/// consciousness, PHB II bonus progression, and *Double Draconic Aura* concurrency cap).
pub fn derive_draconic_aura_profile(
    pack: &CompiledRulePack,
    draft: &CharacterDraft,
) -> DraconicAuraProfile {
    let dragon_shaman_level = draft.level_in_class("Dragon Shaman");
    let total_character_level = draft.total_level();
    let has_double_draconic_aura = draft
        .abilities
        .iter()
        .any(|(_, key)| key.trim().eq_ignore_ascii_case("Double Draconic Aura"));
    let cap = draconic_aura_concurrency_cap(
        dragon_shaman_level,
        total_character_level,
        has_double_draconic_aura,
    );
    let bonus = draconic_aura_bonus_for_level(dragon_shaman_level);
    DraconicAuraProfile {
        dragon_shaman_level,
        total_character_level,
        has_double_draconic_aura,
        compatible_totem: crate::dragon_aura::compatible_totem(pack, draft),
        conscious: crate::dragon_aura::conscious_source(&draft.class_play),
        cap,
        bonus,
    }
}

/// Channel deltas granted by `aura` at aura magnitude `bonus`.
pub fn draconic_aura_deltas(aura: DraconicAura, bonus: u32) -> Vec<ChannelDelta> {
    if bonus == 0 {
        return Vec::new();
    }
    let val = i32::try_from(bonus).unwrap_or(i32::MAX);
    match aura {
        DraconicAura::EnergyShield => vec![ChannelDelta::new(
            "defense.retaliation_energy_damage",
            "untyped",
            val.saturating_mul(2),
        )],
        DraconicAura::Power => vec![ChannelDelta::new("combat.melee_damage", "untyped", val)],
        DraconicAura::Presence => vec![
            ChannelDelta::new("skill.bluff", "untyped", val),
            ChannelDelta::new("skill.diplomacy", "untyped", val),
            ChannelDelta::new("skill.intimidate", "untyped", val),
        ],
        DraconicAura::Resistance => vec![ChannelDelta::new(
            "defense.totem_energy_resistance",
            "untyped",
            val.saturating_mul(5),
        )],
        DraconicAura::Senses => vec![
            ChannelDelta::new("skill.listen", "untyped", val),
            ChannelDelta::new("skill.spot", "untyped", val),
            ChannelDelta::new("initiative", "untyped", val),
        ],
        DraconicAura::Toughness => vec![ChannelDelta::new("defense.dr_magic", "untyped", val)],
        DraconicAura::Vigor => vec![ChannelDelta::new(
            "defense.fast_healing_half_hp",
            "untyped",
            val,
        )],
    }
}

/// Compile a declarative [`MechanismSpec`] for a Draconic Aura occupying `"draconic_aura"`.
///
/// Emits explicit [`ParamSpec::EvictFromGroup`] whenever `cap >= 2` (*Double Draconic Aura*).
pub fn build_draconic_aura_spec(aura: DraconicAura, bonus: u32, cap: u32) -> MechanismSpec {
    let slug = draconic_aura_slug(aura);
    let clock_id = draconic_aura_clock_id(aura);
    let mut spec = MechanismSpec::new(
        format!("draconic_aura:{slug}"),
        format!("Draconic Aura: {aura:?}"),
        ActionEconomyCost::Swift,
    );
    spec.description = format!(
        "Draconic Aura {aura:?} (+{bonus}, {} ft aura, concurrency cap {cap})",
        DRACONIC_AURA_RADIUS_FEET
    );
    spec.emits_invoke_hooks
        .push(HookTag::new(DRACONIC_AURA_HOOK));
    if cap >= 2 {
        spec.params.push(ParamSpec::EvictFromGroup {
            name: "evict_occupants".to_string(),
            label: format!("Evict active Draconic Aura (cap {cap})"),
            group: ConcurrencyGroupId::new(DRACONIC_AURA_GROUP),
            required_weight: 1,
        });
    }
    spec.atoms.push(MechanismAtom::Clock(ClockSpec {
        clock_id: clock_id.clone(),
        display_name: format!("Draconic Aura: {aura:?}"),
        max_duration_rounds: None,
        upkeep_pool: None,
        upkeep_cost_per_round: 0,
        linger_rounds: 0,
        concurrency: Some(ConcurrencySlot::new(
            DRACONIC_AURA_GROUP,
            1,
            ReplacePolicy::SkipLinger,
        )),
        on_cease_conditions: Vec::new(),
    }));
    spec.atoms
        .push(MechanismAtom::AuraProjection(AuraProjectionSpec {
            source_key: draconic_aura_source_key(aura),
            radius_feet: DRACONIC_AURA_RADIUS_FEET,
            affects_self: true,
            affects_allies: true,
            affects_enemies: false,
            requires_consent: false,
            own_rage_override_allowed: false,
            shared_clock_id: Some(clock_id),
            granted_deltas: draconic_aura_deltas(aura, bonus),
            shared_rider_clocks: Vec::new(),
        }));
    spec
}

/// Outcome of activating a Draconic Aura inside [`EncounterLedger`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DraconicAuraLedgerOutcome {
    pub ledger: EncounterLedger,
    pub clock_id: String,
    pub evicted_occupants: Vec<String>,
    pub occupied_weight: u32,
    pub capacity: u32,
    pub active_auras: Vec<DraconicAura>,
    pub total_deltas: Vec<ChannelDelta>,
}

/// Activate `aura` via [`MechanismVm::start`], supporting `cap == 1` radio auto-replace and
/// `cap >= 2` (*Double Draconic Aura*) explicit eviction via `evict_ids`.
pub fn activate_draconic_aura_in_ledger(
    ledger: &EncounterLedger,
    actor: &ActorId,
    aura: DraconicAura,
    bonus: u32,
    cap: u32,
    evict_ids: &[String],
) -> EngineResult<DraconicAuraLedgerOutcome> {
    if cap == 0 || bonus == 0 {
        return Err(EngineError::rule_failure(
            "Draconic Aura requires positive aura bonus and concurrency capacity",
        ));
    }
    let clock_id = draconic_aura_clock_id(aura);
    let key = ClockInstanceKey::new(actor.clone(), clock_id.clone());
    if ledger
        .sustained_clocks
        .get(&key)
        .is_some_and(|state| state.active)
    {
        return Err(EngineError::rule_failure(format!(
            "Draconic Aura {aura:?} is already active"
        )));
    }

    let group = ConcurrencyGroupId::new(DRACONIC_AURA_GROUP);
    let mut staged = ledger.clone();
    staged.set_concurrency_cap(actor.clone(), group.clone(), cap);
    let spec = build_draconic_aura_spec(aura, bonus, cap);

    let mut outcome = run_vm_complete(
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
        "activating Draconic Aura",
    )?;

    for evicted in &outcome.evicted_occupants {
        if let Some(evicted_clock) = evicted.strip_prefix("clock:") {
            deactivate_aura_clock_entry(&mut outcome.ledger, evicted_clock);
        }
    }

    let active_auras = collect_active_draconic_auras(&outcome.ledger, actor);
    let total_deltas = active_auras
        .iter()
        .flat_map(|a| draconic_aura_deltas(*a, bonus))
        .collect();
    let occupied_weight = outcome.ledger.group_occupancy(actor, &group);

    Ok(DraconicAuraLedgerOutcome {
        ledger: outcome.ledger,
        clock_id,
        evicted_occupants: outcome.evicted_occupants,
        occupied_weight,
        capacity: cap,
        active_auras,
        total_deltas,
    })
}

/// Dismiss a specific active Draconic Aura from `ledger` (ceasing clock and deactivating Table 6).
pub fn dismiss_draconic_aura_in_ledger(
    ledger: &EncounterLedger,
    actor: &ActorId,
    aura: DraconicAura,
) -> EngineResult<EncounterLedger> {
    let clock_id = draconic_aura_clock_id(aura);
    let key = ClockInstanceKey::new(actor.clone(), clock_id.clone());
    if !ledger
        .sustained_clocks
        .get(&key)
        .is_some_and(|state| state.active)
    {
        return Err(EngineError::rule_failure(format!(
            "Draconic Aura {aura:?} is not currently active"
        )));
    }
    let mut updated = ledger.clone();
    updated
        .cease_clock(actor, &clock_id)
        .map_err(map_ledger_error)?;
    deactivate_aura_entry(&mut updated, aura);
    Ok(updated)
}

/// Record a recipient's consent (`AcceptExternal` or `Decline`) toward a projected Draconic Aura.
pub fn set_draconic_aura_consent(
    ledger: &mut EncounterLedger,
    recipient: ActorId,
    aura: DraconicAura,
    consent: AuraConsent,
) -> EngineResult<()> {
    if consent == AuraConsent::UseOwnRageStats {
        return Err(EngineError::rule_failure(
            "Draconic Auras do not support UseOwnRageStats consent override",
        ));
    }
    ledger
        .set_aura_consent(recipient, draconic_aura_source_key(aura), consent)
        .map_err(map_ledger_error)
}

/// True when `ledger` already tracks Draconic Aura state (`active_auras` or `"draconic_aura"` clocks).
pub fn has_draconic_aura_ledger_state(ledger: &EncounterLedger, actor: &ActorId) -> bool {
    let group = ConcurrencyGroupId::new(DRACONIC_AURA_GROUP);
    !ledger.group_occupants(actor, &group).is_empty()
        || ledger.active_auras.values().any(|entry| {
            &entry.projector == actor && entry.source_key.as_str().starts_with("draconic_aura:")
        })
}

/// True when `aura` is actively projected by `actor` inside `ledger`.
pub fn is_draconic_aura_active_in_ledger(
    ledger: &EncounterLedger,
    actor: &ActorId,
    aura: DraconicAura,
) -> bool {
    let key = ClockInstanceKey::new(actor.clone(), draconic_aura_clock_id(aura));
    let clock_active = ledger
        .sustained_clocks
        .get(&key)
        .is_some_and(|state| state.active);
    let aura_active = ledger
        .active_auras
        .get(&draconic_aura_source_key(aura))
        .is_none_or(|entry| entry.active && &entry.projector == actor);
    clock_active && aura_active
}

/// Unified Dragon Shaman aura concurrency, consent, range, line-of-effect, and bonus evaluator.
///
/// When `draft.encounter_ledger` holds Draconic Aura state (including *Double Draconic Aura*
/// `cap = 2` simultaneous auras), active membership and dynamic radius are read from
/// `EncounterLedger` (`sustained_clocks`, `active_auras`, `aura_consents`, `concurrency_caps`);
/// otherwise falls back cleanly to legacy `draft.class_play.draconic.draconic_aura`.
pub fn evaluate_draconic_aura_bonus(
    pack: &CompiledRulePack,
    draft: &CharacterDraft,
    target: &str,
    aura: DraconicAura,
) -> u32 {
    let profile = derive_draconic_aura_profile(pack, draft);
    if !profile.can_project() || !draft.draconic_auras.contains(&aura) {
        return 0;
    }

    let self_actor = ActorId::new("self");
    let source_key = draconic_aura_source_key(aura);
    let aura_active = if has_draconic_aura_ledger_state(&draft.encounter_ledger, &self_actor) {
        is_draconic_aura_active_in_ledger(&draft.encounter_ledger, &self_actor, aura)
    } else {
        draft.class_play.draconic.draconic_aura == Some(aura)
    };
    if !aura_active {
        return 0;
    }

    let Some(origin) = draft.class_play.scene.actors.get("self") else {
        return 0;
    };
    let Some(recipient) = draft.class_play.scene.actors.get(target) else {
        return 0;
    };
    if recipient.dead {
        return 0;
    }

    if target != "self" {
        let consent_key = AuraConsentKey::new(ActorId::new(target), source_key.clone());
        if draft.encounter_ledger.aura_consents.get(&consent_key) == Some(&AuraConsent::Decline) {
            return 0;
        }
        let radius = draft
            .encounter_ledger
            .active_auras
            .get(&source_key)
            .map_or(DRACONIC_AURA_RADIUS_FEET, |entry| entry.radius_feet);
        if !recipient.allied
            || crate::targeting::distance(origin, recipient) > radius
            || !matches!(recipient.path, TargetPath::Clear | TargetPath::Obscured)
            || crate::monk_actions::actor_plane(&draft.class_play, "self")
                != crate::monk_actions::actor_plane(&draft.class_play, target)
        {
            return 0;
        }
    }

    profile.bonus
}

/// Activate `aura` directly inside `draft.encounter_ledger` using [`derive_draconic_aura_profile`].
pub fn activate_draconic_aura_for_draft(
    pack: &CompiledRulePack,
    draft: &CharacterDraft,
    aura: DraconicAura,
    evict_ids: &[String],
) -> EngineResult<DraconicAuraLedgerOutcome> {
    let profile = derive_draconic_aura_profile(pack, draft);
    if !profile.conscious {
        return Err(EngineError::rule_failure(
            "A conscious Dragon Shaman is required",
        ));
    }
    if profile.dragon_shaman_level == 0
        || !draft.draconic_auras.contains(&aura)
        || !profile.compatible_totem
    {
        return Err(EngineError::rule_failure(
            "Acquire this Draconic Aura and select an alignment-compatible totem",
        ));
    }
    activate_draconic_aura_in_ledger(
        &draft.encounter_ledger,
        &ActorId::new("self"),
        aura,
        profile.bonus,
        profile.cap,
        evict_ids,
    )
}

/// List all currently active [`DraconicAura`]s for `actor` in `ledger`.
pub fn collect_active_draconic_auras(
    ledger: &EncounterLedger,
    actor: &ActorId,
) -> Vec<DraconicAura> {
    let group = ConcurrencyGroupId::new(DRACONIC_AURA_GROUP);
    ledger
        .group_occupants(actor, &group)
        .into_iter()
        .filter_map(|occ| occ.occupant_id.strip_prefix("clock:").map(str::to_string))
        .filter_map(|cid| draconic_aura_from_clock_id(&cid))
        .collect()
}

/// Evaluate static [`MechanismCard`]s for a set of Draconic Auras against `ledger`.
pub fn evaluate_draconic_aura_cards(
    ledger: &EncounterLedger,
    actor: &ActorId,
    bonus: u32,
    cap: u32,
    auras: &[DraconicAura],
) -> Vec<MechanismCard> {
    let specs: Vec<MechanismSpec> = auras
        .iter()
        .map(|&aura| build_draconic_aura_spec(aura, bonus, cap))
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

/// Summary produced when bridging `CharacterDraft`'s Draconic Aura state onto `EncounterLedger`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DraconicAuraLedgerSync {
    pub cap: u32,
    pub bonus: u32,
    pub active_auras: Vec<DraconicAura>,
}

/// Bridge `draft.class_play.draconic.draconic_aura` and Dragon Shaman level / *Double Draconic
/// Aura* feat onto `ledger`'s `"draconic_aura"` concurrency group and `active_auras` table.
pub fn sync_draconic_aura_to_ledger(
    pack: &CompiledRulePack,
    draft: &CharacterDraft,
    ledger: &mut EncounterLedger,
) -> EngineResult<DraconicAuraLedgerSync> {
    let actor = ActorId::new("self");
    let profile = derive_draconic_aura_profile(pack, draft);
    let group = ConcurrencyGroupId::new(DRACONIC_AURA_GROUP);

    if profile.cap > 0 {
        ledger.set_concurrency_cap(actor.clone(), group.clone(), profile.cap);
    }

    let previous_clocks: Vec<String> = ledger
        .group_occupants(&actor, &group)
        .into_iter()
        .filter_map(|occ| occ.occupant_id.strip_prefix("clock:").map(str::to_string))
        .collect();
    for cid in previous_clocks {
        ledger.cease_clock(&actor, &cid).map_err(map_ledger_error)?;
        deactivate_aura_clock_entry(ledger, &cid);
    }

    if profile.can_project() {
        if let Some(active_aura) = draft.class_play.draconic.draconic_aura {
            if draft.draconic_auras.contains(&active_aura) {
                let res = activate_draconic_aura_in_ledger(
                    ledger,
                    &actor,
                    active_aura,
                    profile.bonus,
                    profile.cap,
                    &[],
                )?;
                *ledger = res.ledger;
            }
        }
    }

    let active_auras = collect_active_draconic_auras(ledger, &actor);
    Ok(DraconicAuraLedgerSync {
        cap: profile.cap,
        bonus: profile.bonus,
        active_auras,
    })
}

fn deactivate_aura_entry(ledger: &mut EncounterLedger, aura: DraconicAura) {
    if let Some(entry) = ledger.active_auras.get_mut(&draconic_aura_source_key(aura)) {
        entry.active = false;
    }
}

fn deactivate_aura_clock_entry(ledger: &mut EncounterLedger, clock_id: &str) {
    if let Some(aura) = draconic_aura_from_clock_id(clock_id) {
        deactivate_aura_entry(ledger, aura);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mechanism_vm::{CardParamSchema, ConcurrencyResolutionMode};

    #[test]
    fn draconic_aura_radio_cap_1_and_double_draconic_aura_cap_2_evict_from_group() {
        let shaman = ActorId::new("dragon_shaman");
        let ledger = EncounterLedger::new();

        // 1) Level 5 Dragon Shaman (cap == 1, bonus +2): Power -> Vigor radio auto-replace!
        let cap_l5 = draconic_aura_concurrency_cap(5, 5, false);
        let bonus_l5 = draconic_aura_bonus_for_level(5);
        assert_eq!(cap_l5, 1);
        assert_eq!(bonus_l5, 2);

        let p1 = match activate_draconic_aura_in_ledger(
            &ledger,
            &shaman,
            DraconicAura::Power,
            bonus_l5,
            cap_l5,
            &[],
        ) {
            Ok(v) => v,
            Err(err) => panic!("activate Power failed: {err}"),
        };
        assert_eq!(p1.active_auras, vec![DraconicAura::Power]);

        // Direct swap to Vigor at cap == 1 auto-replaces Power and deactivates Power's active_auras entry!
        let p2 = match activate_draconic_aura_in_ledger(
            &p1.ledger,
            &shaman,
            DraconicAura::Vigor,
            bonus_l5,
            cap_l5,
            &[],
        ) {
            Ok(v) => v,
            Err(err) => panic!("swap to Vigor failed: {err}"),
        };
        assert_eq!(
            p2.evicted_occupants,
            vec!["clock:draconic_aura_power".to_string()]
        );
        assert_eq!(p2.active_auras, vec![DraconicAura::Vigor]);
        assert_eq!(
            p2.ledger
                .active_auras
                .get(&draconic_aura_source_key(DraconicAura::Power))
                .map(|a| a.active),
            Some(false)
        );

        // 2) Level 12 Dragon Shaman with Double Draconic Aura (cap == 2, bonus +3):
        // Power + Vigor coexist; adding Senses without evict_ids MUST fail; explicit eviction succeeds!
        let cap_l12 = draconic_aura_concurrency_cap(12, 12, true);
        let bonus_l12 = draconic_aura_bonus_for_level(12);
        assert_eq!(cap_l12, 2);
        assert_eq!(bonus_l12, 3);

        let d1 = match activate_draconic_aura_in_ledger(
            &EncounterLedger::new(),
            &shaman,
            DraconicAura::Power,
            bonus_l12,
            cap_l12,
            &[],
        ) {
            Ok(v) => v,
            Err(err) => panic!("dual aura 1 failed: {err}"),
        };
        let d2 = match activate_draconic_aura_in_ledger(
            &d1.ledger,
            &shaman,
            DraconicAura::Vigor,
            bonus_l12,
            cap_l12,
            &[],
        ) {
            Ok(v) => v,
            Err(err) => panic!("dual aura 2 failed: {err}"),
        };
        assert_eq!(d2.occupied_weight, 2);
        assert_eq!(
            d2.active_auras,
            vec![DraconicAura::Power, DraconicAura::Vigor]
        );

        // Card projection for Senses at 2/2 shows RequiresExplicitEviction + EvictFromGroup with 2 occupants!
        let cards = evaluate_draconic_aura_cards(
            &d2.ledger,
            &shaman,
            bonus_l12,
            cap_l12,
            &[DraconicAura::Senses],
        );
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

        // Blocked without explicit eviction.
        assert!(activate_draconic_aura_in_ledger(
            &d2.ledger,
            &shaman,
            DraconicAura::Senses,
            bonus_l12,
            cap_l12,
            &[]
        )
        .is_err());

        // Succeeds with explicit eviction of Power.
        let d3 = match activate_draconic_aura_in_ledger(
            &d2.ledger,
            &shaman,
            DraconicAura::Senses,
            bonus_l12,
            cap_l12,
            &["clock:draconic_aura_power".to_string()],
        ) {
            Ok(v) => v,
            Err(err) => panic!("dual aura explicit eviction failed: {err}"),
        };
        assert_eq!(d3.occupied_weight, 2);
        assert_eq!(
            d3.active_auras,
            vec![DraconicAura::Senses, DraconicAura::Vigor]
        );
        assert!(d3
            .total_deltas
            .contains(&ChannelDelta::new("initiative", "untyped", 3)));
        assert!(d3.total_deltas.contains(&ChannelDelta::new(
            "defense.fast_healing_half_hp",
            "untyped",
            3
        )));

        // Dismissing Vigor drops occupancy 2 -> 1 and marks active_auras[Vigor].active = false.
        let dismissed =
            match dismiss_draconic_aura_in_ledger(&d3.ledger, &shaman, DraconicAura::Vigor) {
                Ok(l) => l,
                Err(err) => panic!("dismiss Vigor failed: {err}"),
            };
        assert_eq!(
            collect_active_draconic_auras(&dismissed, &shaman),
            vec![DraconicAura::Senses]
        );
        assert_eq!(
            dismissed
                .active_auras
                .get(&draconic_aura_source_key(DraconicAura::Vigor))
                .map(|a| a.active),
            Some(false)
        );
    }

    #[test]
    fn engine_draconic_aura_ledger_bridge_syncs_totem_consciousness_and_dual_cap() {
        use crate::Engine;
        use pcgen_core::{
            advancement::AdvancementFrame,
            class_play::{SceneActor, TargetBody, TargetPath},
            identity::EntityId,
            magic::{BreathRule, ClassChoiceOption, ClassChoiceRule, ClassMagic, Energy},
            rules::{CompiledEntity, EntityMetadata},
            vocab::EntityCategory,
        };

        let mut pack = CompiledRulePack::default();
        let metadata = EntityMetadata {
            class_magic: Some(ClassMagic {
                choices: vec![ClassChoiceRule {
                    key: "Dragon Shaman.Totem".to_string(),
                    label: "Totem Dragon".to_string(),
                    at_level: 1,
                    options: vec![ClassChoiceOption {
                        value: "Gold".to_string(),
                        alignments: vec!["LG".to_string()],
                        class_skills: vec!["Heal".to_string()],
                        breath: Some(BreathRule {
                            energy: Energy::Fire,
                            cone: true,
                        }),
                    }],
                }],
                ..Default::default()
            }),
            ..Default::default()
        };
        pack.entities.push(CompiledEntity {
            id: EntityId::new("dnd35", "test", "class", "Dragon Shaman"),
            category: EntityCategory::Class,
            name: "Dragon Shaman".to_string(),
            type_tags: Vec::new(),
            effects: Vec::new(),
            requirements: Vec::new(),
            legacy_tags: Vec::new(),
            unsupported_tags: Vec::new(),
            source: "test".to_string(),
            ability_category: None,
            temporary_value: None,
            facts: BTreeMap::new(),
            traits: Default::default(),
            metadata,
        });
        let engine = Engine::new(pack);

        let mut draft = CharacterDraft {
            alignment: "LG".to_string(),
            ..Default::default()
        };
        for lvl in 1..=12 {
            draft
                .advancement
                .push(AdvancementFrame::single(lvl, "Dragon Shaman", lvl, 10, 0));
        }
        draft
            .choices
            .insert("Dragon Shaman.Totem".to_string(), "Gold".to_string());
        draft
            .abilities
            .push(("FEAT".to_string(), "Double Draconic Aura".to_string()));
        draft.draconic_auras.insert(DraconicAura::Power);
        draft.draconic_auras.insert(DraconicAura::Vigor);
        draft.draconic_auras.insert(DraconicAura::Senses);
        draft.class_play.draconic.draconic_aura = Some(DraconicAura::Power);
        draft.class_play.scene.actors.insert(
            "self".to_string(),
            SceneActor {
                body: TargetBody::Living,
                creature_type: "Humanoid".to_string(),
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

        let (synced_ledger, summary) = match engine.sync_draconic_aura_encounter_ledger(&draft) {
            Ok(v) => v,
            Err(err) => panic!("sync_draconic_aura_encounter_ledger failed: {err}"),
        };
        assert_eq!(summary.cap, 2);
        assert_eq!(summary.bonus, 3);
        assert_eq!(summary.active_auras, vec![DraconicAura::Power]);

        // Add Vigor alongside Power directly through Engine::activate_draconic_aura_ledger.
        draft.encounter_ledger = synced_ledger;
        let dual = match engine.activate_draconic_aura_ledger(&draft, DraconicAura::Vigor, &[]) {
            Ok(v) => v,
            Err(err) => panic!("engine activate dual aura failed: {err}"),
        };
        assert_eq!(
            dual.active_auras,
            vec![DraconicAura::Power, DraconicAura::Vigor]
        );

        // Unconscious Dragon Shaman syncs with 0 active auras and cannot activate a new aura!
        if let Some(self_actor) = draft.class_play.scene.actors.get_mut("self") {
            self_actor.unconscious = true;
        }
        assert!(engine
            .activate_draconic_aura_ledger(
                &draft,
                DraconicAura::Senses,
                &["clock:draconic_aura_power".to_string()],
            )
            .is_err());
        let (_, unconscious_sync) = match engine.sync_draconic_aura_encounter_ledger(&draft) {
            Ok(v) => v,
            Err(err) => panic!("unconscious sync failed: {err}"),
        };
        assert!(unconscious_sync.active_auras.is_empty());
    }

    #[test]
    fn unified_draconic_aura_evaluator_honors_double_aura_range_consent_and_typed_errors() {
        use crate::Engine;
        use pcgen_core::{
            advancement::AdvancementFrame,
            class_play::{SceneActor, TargetBody, TargetPath},
            identity::EntityId,
            magic::{BreathRule, ClassChoiceOption, ClassChoiceRule, ClassMagic, Energy},
            rules::{CompiledEntity, EntityMetadata},
            vocab::EntityCategory,
        };

        let mut pack = CompiledRulePack::default();
        pack.entities.push(CompiledEntity {
            id: EntityId::new("dnd35", "test", "class", "Dragon Shaman"),
            category: EntityCategory::Class,
            name: "Dragon Shaman".to_string(),
            type_tags: Vec::new(),
            effects: Vec::new(),
            requirements: Vec::new(),
            legacy_tags: Vec::new(),
            unsupported_tags: Vec::new(),
            source: "test".to_string(),
            ability_category: None,
            temporary_value: None,
            facts: BTreeMap::new(),
            traits: Default::default(),
            metadata: EntityMetadata {
                class_magic: Some(ClassMagic {
                    choices: vec![ClassChoiceRule {
                        key: "Dragon Shaman.Totem".to_string(),
                        label: "Totem Dragon".to_string(),
                        at_level: 1,
                        options: vec![ClassChoiceOption {
                            value: "Gold".to_string(),
                            alignments: vec!["LG".to_string()],
                            class_skills: vec!["Heal".to_string()],
                            breath: Some(BreathRule {
                                energy: Energy::Fire,
                                cone: true,
                            }),
                        }],
                    }],
                    ..Default::default()
                }),
                ..Default::default()
            },
        });
        let engine = Engine::new(pack);

        let make_actor = |x: i32, allied: bool| SceneActor {
            body: TargetBody::Living,
            creature_type: "Humanoid".to_string(),
            dead: false,
            allied,
            willing: allied,
            unconscious: false,
            x,
            y: 0,
            space: 1,
            touch_reach_feet: 5,
            path: TargetPath::Clear,
        };

        let mut draft = CharacterDraft {
            alignment: "LG".to_string(),
            ..Default::default()
        };
        for lvl in 1..=12 {
            draft
                .advancement
                .push(AdvancementFrame::single(lvl, "Dragon Shaman", lvl, 10, 0));
        }
        draft
            .choices
            .insert("Dragon Shaman.Totem".to_string(), "Gold".to_string());
        draft
            .abilities
            .push(("FEAT".to_string(), "Double Draconic Aura".to_string()));
        draft.draconic_auras.insert(DraconicAura::Power);
        draft.draconic_auras.insert(DraconicAura::Vigor);
        draft.class_play.draconic.draconic_aura = Some(DraconicAura::Power);
        draft
            .class_play
            .scene
            .actors
            .insert("self".to_string(), make_actor(0, true));
        draft
            .class_play
            .scene
            .actors
            .insert("ally_near".to_string(), make_actor(4, true));
        draft
            .class_play
            .scene
            .actors
            .insert("ally_far".to_string(), make_actor(8, true));

        // Sync Power + activate Vigor concurrently (cap = 2).
        let (synced, _) = match engine.sync_draconic_aura_encounter_ledger(&draft) {
            Ok(v) => v,
            Err(err) => panic!("sync failed: {err}"),
        };
        draft.encounter_ledger = synced;
        let dual = match engine.activate_draconic_aura_ledger(&draft, DraconicAura::Vigor, &[]) {
            Ok(v) => v,
            Err(err) => panic!("activate Vigor failed: {err}"),
        };
        draft.encounter_ledger = dual.ledger;

        // Unified Engine::draconic_aura_bonus evaluates BOTH concurrent auras (+3 each) from EncounterLedger!
        assert_eq!(
            engine.draconic_aura_bonus(&draft, "ally_near", DraconicAura::Power),
            3
        );
        assert_eq!(
            engine.draconic_aura_bonus(&draft, "ally_near", DraconicAura::Vigor),
            3
        );
        // Out-of-range (> 30 ft) ally gets 0.
        assert_eq!(
            engine.draconic_aura_bonus(&draft, "ally_far", DraconicAura::Power),
            0
        );

        // Recording AuraConsent::Decline for Power drops ally_near's Power bonus to 0 while keeping Vigor at +3.
        assert!(set_draconic_aura_consent(
            &mut draft.encounter_ledger,
            ActorId::new("ally_near"),
            DraconicAura::Power,
            AuraConsent::Decline,
        )
        .is_ok());
        assert_eq!(
            engine.draconic_aura_bonus(&draft, "ally_near", DraconicAura::Power),
            0
        );
        assert_eq!(
            engine.draconic_aura_bonus(&draft, "ally_near", DraconicAura::Vigor),
            3
        );
        // UseOwnRageStats is rejected for Draconic Auras.
        assert!(matches!(
            set_draconic_aura_consent(
                &mut draft.encounter_ledger,
                ActorId::new("ally_near"),
                DraconicAura::Vigor,
                AuraConsent::UseOwnRageStats,
            ),
            Err(EngineError::RuleFailure(_))
        ));

        // Dismissing Vigor via Engine::dismiss_draconic_aura_ledger drops Vigor to 0 while Power remains active for self.
        draft.encounter_ledger =
            match engine.dismiss_draconic_aura_ledger(&draft, DraconicAura::Vigor) {
                Ok(l) => l,
                Err(err) => panic!("dismiss Vigor failed: {err}"),
            };
        assert_eq!(
            engine.draconic_aura_bonus(&draft, "self", DraconicAura::Vigor),
            0
        );
        assert_eq!(
            engine.draconic_aura_bonus(&draft, "self", DraconicAura::Power),
            3
        );

        // Newly migrated *_checked cores return typed EngineError variants across draconic/.
        assert!(matches!(
            engine.dismiss_draconic_aura(&draft),
            Err(EngineError::RuleFailure(_))
        ));
        assert!(matches!(
            engine.record_draconic_adaptation_suppression_source(&draft, "missing", "amf", true),
            Err(EngineError::InvalidInput(_))
        ));
        assert!(matches!(
            engine.record_ventriloquism_suppression(&draft, "none", " ", true),
            Err(EngineError::InvalidInput(_))
        ));
        assert!(matches!(
            engine.end_dragon_totem_ritual(&draft, "cancelled"),
            Err(EngineError::RuleFailure(_))
        ));
    }
}
