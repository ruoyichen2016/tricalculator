//! Canonical `EncounterLedger` ward and energy-absorption pool adapters for `spell_defenses`.
//!
//! Records active spell wards (`Shield`, `Entropic Warding`, `Aura of Unluck`,
//! `Spell Immunity`, `Absorb Spell`) in `EncounterLedger` Table 3 (`sustained_clocks`)
//! and bounded energy absorption pools in Table 2 (`pools`), keeping legacy `ClassPlay`
//! mirrors synchronized via thin adapters.

use crate::{
    class_play::PlayResult,
    mechanism_vm::damage_pipeline::{DamagePipelineReport, DamagePipelineRequest},
    primitives::{
        ledger_error_to_engine_error,
        pool::{
            ledger_pool_counter, spend_ledger_pool, sync_ledger_hp_from_play, sync_ledger_pool,
            DailyCounter, LedgerPoolSpendRequest,
        },
        timed::{is_sustained_clock_active, sync_ledger_clock_from_seconds, SECONDS_PER_ROUND},
    },
    CharacterDraft, Engine, EngineError, EngineResult,
};
use pcgen_core::{
    class_play::{ClassPlay, DefenseRequest},
    encounter_ledger::{EncounterLedger, StartClockRequest},
    mechanisms::{ActorId, DamageKindTag, MechanismId, PoolId, PoolResetCadence},
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Prefix for canonical energy-absorption pools in `EncounterLedger.pools`.
pub const ENERGY_ABSORB_POOL_PREFIX: &str = "spell_defense:absorb:";
/// Prefix for canonical active spell-ward clocks in `EncounterLedger.sustained_clocks`.
pub const SPELL_WARD_CLOCK_PREFIX: &str = "spell_defense:ward:";

/// Recognized canonical spell-defense ward categories tracked in `EncounterLedger`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SpellWardKind {
    Shield,
    EntropicWarding,
    AuraOfUnluck,
    SpellImmunity,
    AbsorbSpell,
}

impl SpellWardKind {
    /// Stable lowercase slug for `EncounterLedger` clock/mechanism IDs.
    pub const fn slug(self) -> &'static str {
        match self {
            Self::Shield => "shield",
            Self::EntropicWarding => "entropic_warding",
            Self::AuraOfUnluck => "aura_of_unluck",
            Self::SpellImmunity => "spell_immunity",
            Self::AbsorbSpell => "absorb_spell",
        }
    }

    /// Human-readable display label for the ward.
    pub const fn display_name(self) -> &'static str {
        match self {
            Self::Shield => "Shield",
            Self::EntropicWarding => "Entropic Warding",
            Self::AuraOfUnluck => "Aura of Unluck",
            Self::SpellImmunity => "Spell Immunity",
            Self::AbsorbSpell => "Absorb Spell Ward",
        }
    }
}

/// Stable `clock_id` for a spell-defense ward in `EncounterLedger.sustained_clocks`.
pub fn spell_ward_clock_id(kind: SpellWardKind) -> String {
    format!("{SPELL_WARD_CLOCK_PREFIX}{}", kind.slug())
}

const ALL_ABSORBABLE_ENERGIES: &[(DamageKindTag, &str)] = &[
    (DamageKindTag::Acid, "acid"),
    (DamageKindTag::Cold, "cold"),
    (DamageKindTag::Electricity, "electricity"),
    (DamageKindTag::Fire, "fire"),
    (DamageKindTag::Sonic, "sonic"),
    (DamageKindTag::Force, "force"),
    (DamageKindTag::Positive, "positive"),
    (DamageKindTag::Negative, "negative"),
];

fn energy_slug(kind: DamageKindTag) -> Option<&'static str> {
    ALL_ABSORBABLE_ENERGIES
        .iter()
        .find(|(tag, _)| *tag == kind)
        .map(|(_, slug)| *slug)
}

/// Canonical [`PoolId`] for an energy-absorption pool in `EncounterLedger.pools`.
pub fn energy_absorb_pool_id(kind: DamageKindTag) -> Option<PoolId> {
    energy_slug(kind).map(|slug| PoolId::new(format!("{ENERGY_ABSORB_POOL_PREFIX}{slug}")))
}

/// Register or refresh an energy-absorption pool (e.g. *Protection from Energy*) in Table 2.
pub fn register_energy_absorption_pool(
    ledger: &mut EncounterLedger,
    target: &ActorId,
    kind: DamageKindTag,
    capacity: u32,
) -> EngineResult<PoolId> {
    let pool_id = energy_absorb_pool_id(kind).ok_or_else(|| {
        EngineError::invalid_input(format!(
            "Damage kind {kind:?} does not support an energy absorption pool"
        ))
    })?;
    sync_ledger_pool(
        ledger,
        target,
        &pool_id,
        DailyCounter { spent: 0, capacity },
        PoolResetCadence::Encounter,
    );
    Ok(pool_id)
}

/// Spend up to `incoming_damage` from `(target, kind)`'s canonical energy-absorption pool.
///
/// Returns `(absorbed, remaining_damage, pool_remaining)`.
pub fn consume_energy_absorption_pool(
    ledger: &mut EncounterLedger,
    target: &ActorId,
    kind: DamageKindTag,
    incoming_damage: u32,
) -> EngineResult<(u32, u32, u32)> {
    let Some(pool_id) = energy_absorb_pool_id(kind) else {
        return Ok((0, incoming_damage, 0));
    };
    let current = ledger_pool_counter(ledger, target, &pool_id, 0);
    if current.remaining() == 0 || incoming_damage == 0 {
        return Ok((0, incoming_damage, current.remaining()));
    }
    let (absorbed, after) = spend_ledger_pool(
        ledger,
        LedgerPoolSpendRequest {
            actor: target,
            pool_id: &pool_id,
            capacity: current.capacity,
            amount: incoming_damage,
            cadence: PoolResetCadence::Encounter,
            clamp_to_remaining: true,
        },
    )?;
    Ok((
        absorbed,
        incoming_damage.saturating_sub(absorbed),
        after.remaining(),
    ))
}

/// Read all active (> 0 remaining) energy-absorption pools for `target` from `EncounterLedger`.
pub fn active_energy_absorption_pools(
    ledger: &EncounterLedger,
    target: &ActorId,
) -> BTreeMap<DamageKindTag, u32> {
    let mut pools = BTreeMap::new();
    for &(tag, _) in ALL_ABSORBABLE_ENERGIES {
        if let Some(pool_id) = energy_absorb_pool_id(tag) {
            let rem = ledger_pool_counter(ledger, target, &pool_id, 0).remaining();
            if rem > 0 {
                pools.insert(tag, rem);
            }
        }
    }
    pools
}

/// Record an active spell-defense ward in `EncounterLedger` Table 3 (`sustained_clocks`).
pub fn record_spell_ward_in_ledger(
    ledger: &mut EncounterLedger,
    target: &ActorId,
    kind: SpellWardKind,
    label: Option<&str>,
    duration_rounds: Option<u32>,
) -> EngineResult<()> {
    let clock_id = spell_ward_clock_id(kind);
    ledger
        .start_clock(StartClockRequest {
            actor: target.clone(),
            clock_id,
            mechanism_id: MechanismId::new(format!("spell_defense:{}", kind.slug())),
            display_name: label.unwrap_or(kind.display_name()).to_string(),
            concurrency: None,
            max_duration_rounds: duration_rounds,
            linger_rounds: 0,
            on_cease_conditions: Vec::new(),
            evict_ids: Vec::new(),
        })
        .map_err(ledger_error_to_engine_error)?;
    Ok(())
}

/// Cease an active spell-defense ward in `EncounterLedger` Table 3.
pub fn end_spell_ward_in_ledger(
    ledger: &mut EncounterLedger,
    target: &ActorId,
    kind: SpellWardKind,
) -> EngineResult<()> {
    let clock_id = spell_ward_clock_id(kind);
    ledger
        .cease_clock(target, &clock_id)
        .map_err(ledger_error_to_engine_error)?;
    Ok(())
}

/// Return `true` when `kind` is currently active and unexpired on `target` in `EncounterLedger`.
pub fn is_spell_ward_active_in_ledger(
    ledger: &EncounterLedger,
    target: &ActorId,
    kind: SpellWardKind,
) -> bool {
    is_sustained_clock_active(ledger, target, &spell_ward_clock_id(kind))
}

/// Synchronize active `ClassPlay` spell-defense wards, HP records, and spell-immunity flags
/// onto `EncounterLedger` without erasing unrelated ledger entries.
pub fn sync_spell_defenses_to_ledger(
    state: &ClassPlay,
    ledger: &mut EncounterLedger,
) -> EngineResult<()> {
    let now = state.scene.encounter.seconds;
    sync_ledger_clock_from_seconds(ledger, now)?;

    for (actor_id, prot) in &state.scene.protections {
        let actor = ActorId::new(actor_id.as_str());
        if prot.spell_immunity {
            record_spell_ward_in_ledger(ledger, &actor, SpellWardKind::SpellImmunity, None, None)?;
        } else {
            end_spell_ward_in_ledger(ledger, &actor, SpellWardKind::SpellImmunity)?;
        }
    }

    let mut shielded_targets = std::collections::BTreeMap::<String, u64>::new();
    for effect in state.combat.combat_state.effects.values() {
        if effect.expires > now
            && matches!(effect.condition, pcgen_core::combat::SpellCondition::Shield)
        {
            shielded_targets
                .entry(effect.target.clone())
                .and_modify(|exp| *exp = (*exp).max(effect.expires))
                .or_insert(effect.expires);
        }
    }
    for (target_id, expires) in shielded_targets {
        let actor = ActorId::new(target_id.as_str());
        let rem_rounds = u32::try_from(expires.saturating_sub(now).div_ceil(SECONDS_PER_ROUND))
            .unwrap_or(u32::MAX);
        record_spell_ward_in_ledger(
            ledger,
            &actor,
            SpellWardKind::Shield,
            Some("Shield (+4 shield AC, blocks Magic Missile)"),
            Some(rem_rounds.max(1)),
        )?;
    }

    let self_actor = ActorId::new("self");
    if !state.arcane.hexblade_supernatural_suppressed
        && state
            .arcane
            .hexblade_unluck_until
            .is_some_and(|until| until > now)
    {
        if let Some(until) = state.arcane.hexblade_unluck_until {
            let rem_rounds = u32::try_from(until.saturating_sub(now).div_ceil(SECONDS_PER_ROUND))
                .unwrap_or(u32::MAX)
                .max(1);
            record_spell_ward_in_ledger(
                ledger,
                &self_actor,
                SpellWardKind::AuraOfUnluck,
                None,
                Some(rem_rounds),
            )?;
        }
    } else {
        end_spell_ward_in_ledger(ledger, &self_actor, SpellWardKind::AuraOfUnluck)?;
    }

    if let Some(entropic) = state
        .combat
        .tactics
        .warlock_skill_invocations
        .get("Entropic Warding")
        .filter(|effect| effect.expires > now)
    {
        let rem_rounds = u32::try_from(
            entropic
                .expires
                .saturating_sub(now)
                .div_ceil(SECONDS_PER_ROUND),
        )
        .unwrap_or(u32::MAX)
        .max(1);
        record_spell_ward_in_ledger(
            ledger,
            &self_actor,
            SpellWardKind::EntropicWarding,
            None,
            Some(rem_rounds),
        )?;
    } else {
        end_spell_ward_in_ledger(ledger, &self_actor, SpellWardKind::EntropicWarding)?;
    }

    for target_id in state.scene.health.keys() {
        sync_ledger_hp_from_play(ledger, state, target_id);
    }

    Ok(())
}

/// Paired `ClassPlay` + canonical `EncounterLedger` result for delivered spell defenses.
#[derive(Debug)]
pub struct SpellDefenseLedgerOutcome {
    pub play: PlayResult,
    pub ledger: EncounterLedger,
    pub active_absorb_pools: BTreeMap<DamageKindTag, u32>,
}

impl Engine {
    /// Project active spell-defense wards and HP records from `d.class_play` onto `d.encounter_ledger`.
    pub fn sync_spell_defenses_encounter_ledger(
        &self,
        d: &CharacterDraft,
    ) -> EngineResult<EncounterLedger> {
        let mut ledger = d.encounter_ledger.clone();
        sync_spell_defenses_to_ledger(&d.class_play, &mut ledger)?;
        Ok(ledger)
    }

    /// Resolve delivered spell defenses while keeping canonical `EncounterLedger` wards,
    /// HP buffers, and absorption pools synchronized alongside the `ClassPlay` mirror.
    pub fn resolve_spell_defenses_with_ledger(
        &self,
        d: &CharacterDraft,
        ledger: &EncounterLedger,
        casting: &str,
        r: &DefenseRequest,
    ) -> EngineResult<SpellDefenseLedgerOutcome> {
        let play = self.resolve_spell_defenses(d, casting, r)?;
        let mut next_ledger = ledger.clone();
        sync_spell_defenses_to_ledger(&play.state, &mut next_ledger)?;
        let target_id = ActorId::new(r.target.as_str());
        let active_absorb_pools = active_energy_absorption_pools(&next_ledger, &target_id);
        Ok(SpellDefenseLedgerOutcome {
            play,
            ledger: next_ledger,
            active_absorb_pools,
        })
    }

    /// Run the 6-stage spell damage pipeline reading authoritative energy-absorption pools
    /// from `ledger.pools`, then debiting spent absorption capacity and syncing resulting HP
    /// back into the returned `EncounterLedger`.
    pub fn resolve_spell_damage_pipeline_with_ledger(
        &self,
        draft: &CharacterDraft,
        ledger: &EncounterLedger,
        target: &ActorId,
        request: &DamagePipelineRequest,
    ) -> EngineResult<(DamagePipelineReport, EncounterLedger)> {
        let mut merged = request.clone();
        for (kind, rem) in active_energy_absorption_pools(ledger, target) {
            merged.absorb_pools.entry(kind).or_insert(rem);
        }
        let report = self.resolve_spell_damage_pipeline_for_draft(draft, &merged)?;
        let mut next_ledger = ledger.clone();
        for (comp, trace) in merged.components.iter().zip(&report.component_traces) {
            let absorbed = u32::try_from(trace.absorbed_amount.max(0))
                .map_err(|_| EngineError::overflow("Energy absorption spend overflow"))?;
            if absorbed > 0 {
                let _ =
                    consume_energy_absorption_pool(&mut next_ledger, target, comp.kind, absorbed)?;
            }
        }
        let cond_entry = next_ledger.conditions.entry(target.clone()).or_default();
        cond_entry.max_hp = report.resulting_hp.max_hp;
        cond_entry.current_hp = report.resulting_hp.current_hp;
        Ok((report, next_ledger))
    }
}
